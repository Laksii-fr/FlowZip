//! RAR and 7z archives, which can't be extracted as they download: their files come out once the
//! archive is there. A 7z made of several blocks gives their room back as each is out
//! (`hatchzip_core`); one of a single block, and any RAR (`rar_reader`), needs room for both, and
//! goes afterwards.
//!
//! Each archive goes into a folder of its own. Stopped, it goes on when it is started again.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use anyhow::{Context as _, anyhow, bail};
use chrono::TimeZone as _;
use hatchzip_core::archive::{PasswordNeeded, WrongPassword, storage::Reads};
use hatchzip_core::engine::{self, Outcome, Progress, Run};
use hatchzip_core::session::{self, Output, State};
use mdm_engine::disk::{self, human};
use mdm_extract::{Limits, Policy, Subfolder, safe};
use rar_reader::{Archive, Entry, Error as RarError, Unsupported};

const NEEDS_PASSWORD: &str = "it needs a password, which FlowZip can't ask for yet";

/// Whether the archive `name` can be extracted once it is there: a RAR or a 7z, but not one
/// volume of several.
pub fn can_unpack(name: &str) -> bool {
    let name = name.to_lowercase();
    let volume = |stem: &str| {
        stem.rsplit_once(".part")
            .is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    match name.rsplit_once('.') {
        Some((stem, "rar")) => !volume(stem),
        Some((_, ext)) => ext == "7z",
        None => false,
    }
}

/// Told each file that came out.
pub type OnFile = Box<dyn Fn(&Path) + Send>;

/// How an extraction ended.
#[derive(Clone, Debug)]
pub enum End {
    /// With what was left out, and why.
    Done(Vec<String>),
    /// Asked to.
    Stopped,
    Failed(String),
}

/// An archive being extracted on a thread of its own.
pub struct Unpacking(Arc<Shared>);

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    total: AtomicU64,
    done: AtomicU64,
    files: AtomicU64,
    end: Mutex<Option<End>>,
}

impl Unpacking {
    /// Extract `archive` into `dir`, which is this archive's alone. It is gone afterwards unless
    /// `keep`, or something in it couldn't be extracted.
    pub fn start(archive: PathBuf, dir: PathBuf, keep: bool, on_file: OnFile) -> Unpacking {
        let shared = Arc::new(Shared::default());
        let s = shared.clone();
        std::thread::spawn(move || {
            let run = std::panic::AssertUnwindSafe(|| unpack(&archive, &dir, keep, &on_file, &s));
            let out = std::panic::catch_unwind(run)
                .unwrap_or_else(|_| Err(anyhow!("the archive couldn't be read")));
            let end = match out {
                Ok(left_out) => End::Done(left_out),
                Err(_) if s.stop.load(Relaxed) => End::Stopped,
                Err(e) => End::Failed(format!("{e:#}. The archive is kept: {}", archive.display())),
            };
            *s.end.lock().unwrap_or_else(|e| e.into_inner()) = Some(end);
        });
        Unpacking(shared)
    }

    pub fn stop(&self) {
        self.0.stop.store(true, Relaxed);
    }

    /// Bytes extracted, and how many there will be once that is known.
    pub fn progress(&self) -> (u64, Option<u64>) {
        let total = self.0.total.load(Relaxed);
        (self.0.done.load(Relaxed), (total > 0).then_some(total))
    }

    pub fn files(&self) -> u64 {
        self.0.files.load(Relaxed)
    }

    /// None while it runs.
    pub fn end(&self) -> Option<End> {
        self.0.end.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

fn unpack(
    archive: &Path,
    dir: &Path,
    keep: bool,
    on_file: &OnFile,
    shared: &Arc<Shared>,
) -> anyhow::Result<Vec<String>> {
    std::fs::create_dir_all(dir).with_context(|| format!("{}", dir.display()))?;
    mdm_extract::clear_staging(dir)?;
    let mut head = [0; 6];
    let rar = match std::fs::File::open(archive) {
        Ok(mut f) => f.read_exact(&mut head).is_ok() && head.starts_with(b"Rar!"),
        // Every file is out and only the end is left to do: HatchZip knows.
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => return Err(e).context("it can't be opened"),
    };
    if !rar {
        return seven_zip(archive, dir, keep, on_file, shared);
    }
    let left_out = match Rar::new(dir, on_file, shared).extract(archive) {
        Err(RarEnd::Unsupported(what)) => other_program(archive, dir, &what, on_file, shared)?,
        Err(RarEnd::Failed(e)) => return Err(e),
        Ok(left_out) => left_out,
    };
    if !keep && left_out.is_empty() {
        std::fs::remove_file(archive).context("the archive can't be deleted")?;
    }
    Ok(left_out)
}

// ---- 7z

fn seven_zip(
    archive: &Path,
    dir: &Path,
    keep: bool,
    on_file: &OnFile,
    shared: &Arc<Shared>,
) -> anyhow::Result<Vec<String>> {
    let (primary, paths) = session::locate(archive)?;
    let reads = Arc::new(Reads::default());
    let to = Output::Named(dir.to_owned());
    let state = match session::open(&primary, &paths, to, None, true, None, &reads) {
        Ok(state) => state,
        Err(e) if e.is::<PasswordNeeded>() || e.is::<WrongPassword>() => bail!(NEEDS_PASSWORD),
        // Refused before anything was touched: 7-Zip may know better.
        Err(e) if !paths.exists() && mdm_extract::find_7zip().is_some() => {
            let left_out = other_program(archive, dir, &e.to_string(), on_file, shared)?;
            if !keep && left_out.is_empty() {
                std::fs::remove_file(archive).context("the archive can't be deleted")?;
            }
            return Ok(left_out);
        }
        Err(e) => return Err(e),
    };
    // Not every archive can be taken apart as it is read: those are deleted at the end.
    let mut delete = false;
    let (job, journal) = match state {
        State::Orphan(mut journal) => {
            engine::finish_orphaned(&mut journal, &paths)?;
            return finish(dir, on_file, shared);
        }
        State::Resume(job, journal) => {
            fits(&job, dir, true, journal.keep)?;
            session::clear_uncommitted(&job, &journal.output)?;
            delete = journal.keep && !keep;
            (job, journal)
        }
        State::Fresh(job, out) => {
            let whole = keep || job.in_place_refusal().is_some();
            fits(&job, &out, false, whole)?;
            delete |= whole && !keep;
            let journal = session::begin(&job, &paths, out, whole, None)?;
            (job, journal)
        }
    };
    let total = journal.total_size;
    shared.total.store(total, Relaxed);
    let before = total.saturating_sub(job.remaining_size());
    shared.done.store(before, Relaxed);
    let counts = shared.clone();
    let run = Run {
        job,
        journal,
        paths,
        stop: &shared.stop,
        progress: Progress {
            on_bytes: Box::new(move |n| {
                counts.done.fetch_add(n, Relaxed);
            }),
            on_commit: Box::new(|_| {}),
        },
        keep_free: disk::MARGIN,
    };
    match run.execute()? {
        Outcome::Paused => bail!("stopped"),
        Outcome::Finished(_) => {}
    }
    let left_out = finish(dir, on_file, shared)?;
    if delete && left_out.is_empty() {
        std::fs::remove_file(archive).context("the archive can't be deleted")?;
    }
    Ok(left_out)
}

/// Whether `job` has the room it needs.
fn fits(job: &engine::Job, out: &Path, resuming: bool, keep: bool) -> anyhow::Result<()> {
    let plan = session::plan(job, out, resuming, disk::MARGIN, keep)?;
    if !plan.fits {
        no_room(plan.needed + plan.keep_free, plan.free)?;
    }
    Ok(())
}

fn no_room(needed: u64, free: u64) -> anyhow::Result<()> {
    bail!(
        "not enough disk space to extract it: {} needed, {} free",
        human(needed),
        human(free)
    )
}

/// What another's code wrote into `dir`, held to the rules for our own files: links and unsafe
/// names go, and are said.
fn finish(dir: &Path, on_file: &OnFile, shared: &Shared) -> anyhow::Result<Vec<String>> {
    let left_out = safe::check_tree(dir, Limits::default().depth)?;
    let (mut todo, mut files) = (vec![dir.to_owned()], 0);
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(d)? {
            let e = e?;
            if e.file_type()?.is_dir() {
                todo.push(e.path());
            } else {
                on_file(&e.path());
                files += 1;
            }
        }
    }
    shared.files.store(files, Relaxed);
    let said = left_out
        .into_iter()
        .map(|(name, why)| format!("{name}: {why}"));
    Ok(said.collect())
}

// ---- RAR

enum RarEnd {
    /// The archive is fine, but this is more than `rar_reader` reads.
    Unsupported(String),
    Failed(anyhow::Error),
}

impl<E: Into<anyhow::Error>> From<E> for RarEnd {
    fn from(e: E) -> Self {
        RarEnd::Failed(e.into())
    }
}

struct Rar<'a> {
    dir: &'a Path,
    on_file: &'a OnFile,
    shared: &'a Shared,
    /// What came out in this run.
    written: Vec<PathBuf>,
}

impl<'a> Rar<'a> {
    fn new(dir: &'a Path, on_file: &'a OnFile, shared: &'a Shared) -> Self {
        Rar {
            dir,
            on_file,
            shared,
            written: Vec::new(),
        }
    }

    fn extract(mut self, archive: &Path) -> Result<Vec<String>, RarEnd> {
        // Each file's own size is kept to, and all of them together to the disk's room.
        let mut limits = rar_reader::Limits::default();
        limits.max_memory = 1088 << 20;
        limits.max_entry_size = u64::MAX;
        limits.max_total_size = u64::MAX;
        limits.max_ratio = u64::MAX;
        let mut rar = match Archive::open_path(archive, limits) {
            Ok(rar) => rar,
            Err(RarError::Unsupported(Unsupported::EncryptedHeaders)) => {
                return Err(anyhow!(NEEDS_PASSWORD).into());
            }
            Err(RarError::Unsupported(what)) => return Err(RarEnd::Unsupported(what.to_string())),
            Err(e) => return Err(e.into()),
        };
        let entries = rar.entries().to_vec();
        let files: Vec<&Entry> = entries.iter().filter(|e| e.is_file()).collect();
        if !files.is_empty() && files.iter().all(|e| e.encrypted) {
            return Err(anyhow!(NEEDS_PASSWORD).into());
        }
        let total = files.iter().fold(0, |n: u64, e| n.saturating_add(e.size));
        self.shared.total.store(total, Relaxed);
        let here: u64 = files
            .iter()
            .filter(|e| self.is_here(e))
            .map(|e| e.size)
            .sum();
        if let Some(volume) = disk::volume_of(self.dir) {
            let needed = (total - here).saturating_add(disk::MARGIN);
            if needed > volume.free {
                no_room(needed, volume.free)?;
            }
        }
        let (mut left_out, mut failed) = (Vec::new(), 0);
        for (index, e) in entries.iter().enumerate() {
            if self.shared.stop.load(Relaxed) {
                return Err(anyhow!("stopped").into());
            }
            if e.is_dir() {
                if let Err(why) = mdm_extract::put_folder(self.dir, &e.name) {
                    left_out.push(why.to_string());
                }
            } else if e.is_link() {
                left_out.push(format!("{}: link", e.name));
            } else if e.encrypted {
                left_out.push(format!("{}: {NEEDS_PASSWORD}", e.name));
            } else if self.is_here(e) {
                self.shared.done.fetch_add(e.size, Relaxed);
                self.shared.files.fetch_add(1, Relaxed);
            } else {
                match self.file(&mut rar, index, e) {
                    Ok(()) => {}
                    Err(RarError::Unsupported(what)) => {
                        // Another program starts over, beside nothing of ours.
                        for path in &self.written {
                            std::fs::remove_file(path)?;
                        }
                        return Err(RarEnd::Unsupported(what.to_string()));
                    }
                    Err(RarError::Output(why)) => return Err(why.into()),
                    Err(why) => {
                        failed += 1;
                        left_out.push(format!("{}: {why}", e.name));
                    }
                }
            }
        }
        if failed > 0 && failed == files.len() {
            return Err(anyhow!("none of its files could be extracted ({})", left_out[0]).into());
        }
        Ok(left_out)
    }

    /// Whether `e` came out before: a file has its name only once it is whole, and nothing else
    /// is put into its folder.
    fn is_here(&self, e: &Entry) -> bool {
        let path = safe::rel_path(&e.name, Limits::default().depth);
        let meta = path.map(|p| std::fs::symlink_metadata(self.dir.join(p)));
        matches!(meta, Ok(Ok(m)) if m.is_file() && m.len() == e.size)
    }

    /// Write the entry `e`, number `index`, through MDM's own writer, which reads where
    /// `rar_reader` writes: they meet in a channel.
    fn file<R: Read + io::Seek + Send>(
        &mut self,
        rar: &mut Archive<R>,
        index: usize,
        e: &Entry,
    ) -> Result<(), RarError> {
        let (to, from) = sync_channel(4);
        let (dir, shared) = (self.dir, self.shared);
        let put = std::thread::scope(|s| {
            let decoder = s.spawn(move || {
                let mut pipe = Pipe { to, shared };
                let out = rar.extract(index, &mut pipe).map(|_| ());
                // The checksum is known last: without this, the file isn't given its name.
                let _ = pipe.to.send(match &out {
                    Ok(()) => Part::End,
                    Err(_) => Part::Broken,
                });
                out
            });
            let mut data = Parts {
                from,
                part: Vec::new(),
                at: 0,
                ended: false,
            };
            let put = mdm_extract::put_file(dir, &e.name, e.size, &mut data);
            // A decoder that still writes is told that nobody reads.
            drop(data);
            let decoded = decoder
                .join()
                .unwrap_or(Err(RarError::Corrupt("it can't be read")));
            match (put, decoded) {
                (Ok(path), Ok(())) => Ok(path),
                // The disk's own complaint, not the decoder's about nobody reading.
                (Err(mdm_extract::Error::Io(e)), Ok(()) | Err(RarError::Output(_))) => {
                    Err(RarError::Output(e))
                }
                (_, Err(e)) => Err(e),
                (Err(e), Ok(())) => Err(RarError::Output(io::Error::other(e.to_string()))),
            }
        })?;
        if let Some(time) = modified(e) {
            let file = std::fs::File::options().write(true).open(&put);
            let _ = file.and_then(|f| f.set_modified(time));
        }
        (self.on_file)(&put);
        self.written.push(put);
        self.shared.files.fetch_add(1, Relaxed);
        Ok(())
    }
}

enum Part {
    Data(Vec<u8>),
    /// All of it, and its checksum is right.
    End,
    Broken,
}

struct Pipe<'a> {
    to: SyncSender<Part>,
    shared: &'a Shared,
}

impl Write for Pipe<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.shared.stop.load(Relaxed) {
            return Err(io::Error::other("stopped"));
        }
        let gone = |_| io::Error::from(io::ErrorKind::BrokenPipe);
        self.to.send(Part::Data(data.to_vec())).map_err(gone)?;
        self.shared.done.fetch_add(data.len() as u64, Relaxed);
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Parts {
    from: Receiver<Part>,
    part: Vec<u8>,
    at: usize,
    ended: bool,
}

impl Read for Parts {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.at == self.part.len() && !self.ended {
            match self.from.recv() {
                Ok(Part::Data(part)) => (self.part, self.at) = (part, 0),
                Ok(Part::End) => self.ended = true,
                Ok(Part::Broken) | Err(_) => return Err(io::ErrorKind::InvalidData.into()),
            }
        }
        let n = (&self.part[self.at..]).read(buf)?;
        self.at += n;
        Ok(n)
    }
}

/// When `e` was last changed: RAR 4 says it in local time, without a zone.
fn modified(e: &Entry) -> Option<SystemTime> {
    let time = e.modified.as_ref()?;
    let seconds = match time.utc {
        true => time.unix_seconds(),
        false => {
            let local = chrono::DateTime::from_timestamp(time.unix_seconds(), 0)?.naive_utc();
            chrono::Local
                .from_local_datetime(&local)
                .earliest()?
                .timestamp()
        }
    };
    let seconds = u64::try_from(seconds).ok()?;
    Some(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
}

/// Have 7-Zip extract what can't be here, for the reason `what`, where it is installed.
fn other_program(
    archive: &Path,
    dir: &Path,
    what: &str,
    on_file: &OnFile,
    shared: &Shared,
) -> anyhow::Result<Vec<String>> {
    let Some(tool) = mdm_extract::find_7zip() else {
        bail!(
            "FlowZip can't read this kind of archive by itself ({what}). Install 7-Zip and try again"
        );
    };
    let room = disk::volume_of(dir).map_or(u64::MAX, |v| v.free.saturating_sub(disk::MARGIN));
    let mut policy = Policy {
        dest: dir.to_owned(),
        subfolder: Subfolder::Never,
        password: None,
        limits: Limits {
            total: room,
            ..Limits::default()
        },
        tool: Some(tool),
        hatchzip: None,
        in_place: false,
        runs: None,
        on_file: &mut |path| on_file(path),
        cancel: Some(&shared.stop),
    };
    let report = mdm_extract::extract(archive, &mut policy).map_err(|e| anyhow!("{e}"))?;
    shared.files.store(report.files, Relaxed);
    shared.done.store(report.bytes, Relaxed);
    shared.total.store(report.bytes, Relaxed);
    let said = report
        .skipped
        .into_iter()
        .map(|(name, why)| format!("{name}: {why}"));
    Ok(said.collect())
}

#[cfg(test)]
mod tests;
