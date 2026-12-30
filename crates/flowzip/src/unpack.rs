//! RAR and 7z archives, which can't be extracted as they download: their files come out once the
//! archive is there. A 7z made of several blocks gives their room back as each is out
//! (`hatchzip_core`); one of a single block, and any RAR (`rar_reader`), needs room for both, and
//! goes afterwards.
//!
//! Each archive goes into a folder of its own. Stopped, it goes on when it is started again.
//!
//! An archive the user has already ([`How::local`]) is only read: ZIPs and tars too, some of its
//! files or all, with a password where it has one.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use anyhow::{Context as _, anyhow, bail};
use chrono::TimeZone as _;
use flowzip_engine::disk::{self, human};
use flowzip_extract::{Limits, Policy, Subfolder, safe};
use hatchzip_core::archive::storage::{self, Reads};
use hatchzip_core::archive::{Kind, PasswordNeeded, WrongPassword};
use hatchzip_core::engine::{self, Outcome, Progress, Run};
use hatchzip_core::journal::{Journal, Paths};
use hatchzip_core::replace;
use hatchzip_core::session::{self, Output, State};
use rar_reader::{Archive, Entry, Error as RarError, Unsupported};

const NEEDS_PASSWORD: &str = "it needs a password: open the archive in FlowZip to type it";
const WRONG_PASSWORD: &str = "that password is wrong";
const RAR_PASSWORD: &str =
    "FlowZip can't open a RAR with a password by itself. Install 7-Zip and try again";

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

/// The types of archives that can be opened ([`list`]), as their names end. A volume of several
/// has more after it.
pub const TYPES: [&str; 12] = [
    "zip", "rar", "7z", "tar", "gz", "tgz", "xz", "txz", "bz2", "tbz2", "zst", "tzst",
];

/// Whether `name` is that of an archive, or of a volume of one.
pub fn is_archive(name: &str) -> bool {
    let name = name.to_lowercase();
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let split = digits(ext) && (stem.ends_with(".7z") || stem.ends_with(".zip"));
    let volume = ext.strip_prefix(['r', 'z']).is_some_and(digits);
    !stem.is_empty() && (TYPES.contains(&ext) || split || volume)
}

/// The volume to start from, when `archive` is another one of its set.
pub fn first_volume(archive: &Path) -> PathBuf {
    let name = archive.file_name().unwrap_or_default().to_string_lossy();
    let lower = name.to_lowercase();
    let old = lower
        .rsplit_once(".r")
        .filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    let first = if let Some((stem, _)) = old {
        Some(format!("{}.rar", &name[..stem.len()]))
    } else {
        let part = lower
            .strip_suffix(".rar")
            .and_then(|s| s.rsplit_once(".part"));
        part.filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            .map(|(stem, n)| {
                let (before, width) = (stem.len() + ".part".len(), n.len());
                format!(
                    "{}{:0width$}{}",
                    &name[..before],
                    1,
                    &name[before + width..]
                )
            })
    };
    match first.map(|n| archive.with_file_name(n)) {
        Some(first) if first.is_file() => first,
        _ => storage::first_volume(archive),
    }
}

/// A file in an archive: its path there, its size, and why it can't be extracted.
pub type Listed = (String, u64, Option<String>);

/// What is in an archive.
#[derive(Clone, Debug, Default)]
pub struct Listing {
    /// None: it doesn't say before it is extracted.
    pub files: Option<Vec<Listed>>,
    /// A password is needed, and the right one wasn't given.
    pub locked: bool,
}

/// Look into `archive` without changing anything.
pub fn list(archive: &Path, password: Option<&str>) -> anyhow::Result<Listing> {
    let archive = &first_volume(archive);
    if is_rar(archive)? {
        return list_rar(archive, password);
    }
    let reads = Arc::new(Reads::default());
    let locked = |e: &anyhow::Error| e.is::<PasswordNeeded>() || e.is::<WrongPassword>();
    let wrong = || match password {
        Some(_) => Err(anyhow!("That password is wrong")),
        None => Ok(Listing {
            files: None,
            locked: true,
        }),
    };
    let job = match engine::Job::open(archive, false, password, reads) {
        Ok(job) => job,
        Err(e) if locked(&e) => return wrong(),
        // Another way may still extract it ([`other_program`]).
        Err(_) if flowzip_extract::Format::detect(archive)?.is_some() => {
            return Ok(Listing::default());
        }
        Err(_) => bail!("This isn't an archive FlowZip can open, or it is damaged"),
    };
    if password.is_some() && job.check_password().is_err() {
        return wrong();
    }
    let items = job.units.iter().rev().flat_map(|u| &u.items);
    let files = items.filter_map(|i| {
        let why = match i.kind {
            Kind::Dir => return None,
            Kind::File => None,
            Kind::Symlink | Kind::HardLink(_) => Some("a link".to_owned()),
        };
        Some((shown(&i.path), i.size, why))
    });
    Ok(Listing {
        files: Some(files.collect()),
        locked: job.encrypted() && password.is_none(),
    })
}

fn list_rar(archive: &Path, password: Option<&str>) -> anyhow::Result<Listing> {
    let tool = flowzip_extract::find_7zip().is_some();
    let rar = match Archive::open_path(archive, rar_limits()) {
        Ok(rar) => rar,
        Err(RarError::Unsupported(what)) => {
            let hidden = matches!(what, Unsupported::EncryptedHeaders);
            if hidden && !tool {
                bail!(RAR_PASSWORD);
            }
            return Ok(Listing {
                files: None,
                locked: hidden && password.is_none(),
            });
        }
        Err(e) => return Err(anyhow!("This RAR can't be read: {e}")),
    };
    let encrypted = rar.entries().iter().any(|e| e.encrypted);
    let files = rar.entries().iter().filter(|e| !e.is_dir()).map(|e| {
        let why = match () {
            () if e.is_link() => Some("a link".to_owned()),
            () if e.encrypted && !tool => Some(RAR_PASSWORD.to_owned()),
            () => None,
        };
        (e.name.replace('\\', "/"), e.size, why)
    });
    Ok(Listing {
        files: Some(files.collect()),
        locked: encrypted && tool && password.is_none(),
    })
}

/// A path in an archive, the same on every system.
fn shown(path: &Path) -> String {
    let parts = path.iter().map(|p| p.to_string_lossy());
    parts.collect::<Vec<_>>().join("/")
}

/// How to extract an archive.
#[derive(Clone, Debug, Default)]
pub struct How {
    /// The archive stays.
    pub keep: bool,
    /// It is the user's own, and is only read. It stays too, unless it is to go ([`How::remove`]).
    pub local: bool,
    /// The user's own archive goes once every file in it is out, with all of its volumes. A 7z in
    /// one file and without a password is taken apart as it is read, so that its room comes back
    /// as it goes; the others are deleted at the end. Nothing goes when only some files are
    /// wanted ([`How::picked`]), or something couldn't be extracted.
    pub remove: bool,
    pub password: Option<String>,
    /// Only these of its files, as [`list`] names them. For those that stay.
    pub picked: Option<Vec<String>>,
    /// At the end, put what came out beside its folder, which goes. Nothing there is replaced.
    pub spill: bool,
}

impl How {
    fn wants(&self, name: &str) -> bool {
        let name = name.replace('\\', "/");
        self.picked.as_ref().is_none_or(|p| p.contains(&name))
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

/// An archive being extracted, or made ([`crate::pack`]), on a thread of its own.
pub struct Unpacking(pub(crate) Arc<Shared>);

#[derive(Default)]
pub(crate) struct Shared {
    pub stop: AtomicBool,
    pub total: AtomicU64,
    pub done: AtomicU64,
    pub files: AtomicU64,
    pub end: Mutex<Option<End>>,
}

impl Unpacking {
    /// Extract `archive` into `dir`, which is this archive's alone. It is gone afterwards unless
    /// it is to stay ([`How`]), or something in it couldn't be extracted.
    pub fn start(archive: PathBuf, dir: PathBuf, how: How, on_file: OnFile) -> Unpacking {
        let shared = Arc::new(Shared::default());
        let s = shared.clone();
        std::thread::spawn(move || {
            let run = std::panic::AssertUnwindSafe(|| {
                let left_out = unpack(&archive, &dir, &how, &on_file, &s)?;
                if how.spill {
                    spill(&dir)?;
                }
                Ok(left_out)
            });
            let out = std::panic::catch_unwind(run)
                .unwrap_or_else(|_| Err(anyhow!("the archive couldn't be read")));
            let end = match out {
                Ok(left_out) => End::Done(left_out),
                Err(_) if s.stop.load(Relaxed) => End::Stopped,
                Err(e) if how.local => End::Failed(format!("{e:#}")),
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
    how: &How,
    on_file: &OnFile,
    shared: &Arc<Shared>,
) -> anyhow::Result<Vec<String>> {
    let keep = how.keep || how.local;
    std::fs::create_dir_all(dir).with_context(|| format!("{}", dir.display()))?;
    flowzip_extract::clear_staging(dir)?;
    let first = how.local.then(|| first_volume(archive));
    let archive = first.as_deref().unwrap_or(archive);
    let remove = how.local && how.remove && how.picked.is_none();
    let parts = match remove {
        true => volumes(archive),
        false => Vec::new(),
    };
    if remove && how.password.is_none() && parts.len() <= 1 && taken_apart(archive, dir)? {
        return seven_zip(archive, dir, false, on_file, shared);
    }
    let left_out = if !is_rar(archive)? {
        match how.local {
            true => only_read(archive, dir, how, on_file, shared)?,
            false => return seven_zip(archive, dir, keep, on_file, shared),
        }
    } else {
        let left_out = match Rar::new(dir, how, on_file, shared).extract(archive) {
            Err(RarEnd::Unsupported(what)) => {
                other_program(archive, dir, &what, how, on_file, shared)?
            }
            Err(RarEnd::Failed(e)) => return Err(e),
            Ok(left_out) => left_out,
        };
        if !keep && left_out.is_empty() {
            std::fs::remove_file(archive).context("the archive can't be deleted")?;
        }
        left_out
    };
    if remove && left_out.is_empty() {
        for part in &parts {
            std::fs::remove_file(part).with_context(|| {
                format!(
                    "every file is out, but {} can't be deleted",
                    part.file_name().unwrap_or_default().to_string_lossy()
                )
            })?;
        }
    }
    Ok(left_out)
}

/// Whether the user's own `archive`, which is to go, is a 7z that HatchZip can take apart as it
/// reads it into `dir`: when it was being taken apart already, or `dir` is empty, as HatchZip
/// replaces nothing there.
fn taken_apart(archive: &Path, dir: &Path) -> anyhow::Result<bool> {
    if session::locate(archive).is_ok_and(|(_, paths)| paths.exists()) {
        return Ok(true);
    }
    let empty = std::fs::read_dir(dir).is_ok_and(|mut d| d.next().is_none());
    let mut head = [0; 6];
    match std::fs::File::open(archive) {
        Ok(mut f) => Ok(empty && f.read_exact(&mut head).is_ok() && head == *b"7z\xBC\xAF\x27\x1C"),
        Err(e) => Err(e).context("it can't be opened"),
    }
}

/// Every volume of the set that `first` begins, itself among them, as they are named beside it:
/// `a.part1.rar` and `a.part2.rar`; `a.rar` and `a.r00`; `a.zip` and `a.z01`; `a.7z.001` and
/// `a.7z.002`. Only `first` for an archive in one file.
pub fn volumes(first: &Path) -> Vec<PathBuf> {
    let name = first
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let part = name
        .strip_suffix(".rar")
        .and_then(|s| s.rsplit_once(".part"))
        .filter(|(_, n)| digits(n))
        .map(|(stem, _)| format!("{stem}.part"));
    let split = name
        .rsplit_once('.')
        .filter(|(s, n)| digits(n) && (s.ends_with(".7z") || s.ends_with(".zip")))
        .map(|(stem, _)| format!("{stem}."));
    let same = |other: &str| -> bool {
        if other == name {
            return true;
        }
        if let Some(stem) = &part {
            let n = other
                .strip_suffix(".rar")
                .and_then(|s| s.strip_prefix(stem.as_str()));
            return n.is_some_and(digits);
        }
        if let Some(stem) = &split {
            return other.strip_prefix(stem.as_str()).is_some_and(digits);
        }
        for (whole, next) in [(".rar", ".r"), (".zip", ".z")] {
            if let Some(stem) = name.strip_suffix(whole) {
                let n = other.strip_prefix(stem).and_then(|s| s.strip_prefix(next));
                return n.is_some_and(digits);
            }
        }
        false
    };
    let dir = first.parent().filter(|d| !d.as_os_str().is_empty());
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir.unwrap_or(Path::new(".")))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter(|e| same(&e.file_name().to_string_lossy().to_lowercase()))
        .map(|e| first.with_file_name(e.file_name()))
        .collect();
    if all.is_empty() {
        all.push(first.to_owned());
    }
    all.sort();
    all
}

/// Move what is in `dir` to where that is itself, under another name where its own is taken.
fn spill(dir: &Path) -> anyhow::Result<()> {
    // Two that end together don't see each other's names.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let to = dir.parent().context("there is nothing around it")?;
    let free = |name: &Path, whole: bool| {
        let (stem, ext) = match name.extension() {
            Some(ext) if !whole => (name.file_stem(), format!(".{}", ext.to_string_lossy())),
            _ => (name.file_name(), String::new()),
        };
        let stem = stem.unwrap_or_default().to_string_lossy();
        std::iter::once(to.join(name))
            .chain((1..).map(|n| to.join(format!("{stem} ({n}){ext}"))))
            .find(|p| p.symlink_metadata().is_err())
            .expect("a free name")
    };
    // Windows' virus scanner may be reading what is new.
    let put = |from: &Path, to: &Path| {
        let mut tries = 0;
        loop {
            match std::fs::rename(from, to) {
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied && tries < 20 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(100));
                }
                out => return out.with_context(|| format!("{}", to.display())),
            }
        }
    };
    // Out of the way first: what is in it may have its name.
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    let aside = free(Path::new(&format!("{name} (extracting)")), true);
    put(dir, &aside)?;
    for e in std::fs::read_dir(&aside)? {
        let e = e?;
        let folder = e.file_type()?.is_dir();
        put(&e.path(), &free(Path::new(&e.file_name()), folder))?;
    }
    Ok(std::fs::remove_dir(&aside)?)
}

fn is_rar(archive: &Path) -> anyhow::Result<bool> {
    let mut head = [0; 6];
    match std::fs::File::open(archive) {
        Ok(mut f) => Ok(f.read_exact(&mut head).is_ok() && head.starts_with(b"Rar!")),
        // Every file is out and only the end is left to do: HatchZip knows.
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e).context("it can't be opened"),
    }
}

// ---- The user's own

/// Where HatchZip keeps its notes on an archive that is only read: not beside it, where the user
/// would find them. Gone with this.
struct Notes(PathBuf);

impl Notes {
    fn new() -> io::Result<Notes> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let name = format!(
            "flowzip-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Relaxed)
        );
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir(&dir)?;
        Ok(Notes(dir))
    }
}

impl Drop for Notes {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Extract a ZIP, 7z or tar that stays as it is.
fn only_read(
    archive: &Path,
    dir: &Path,
    how: &How,
    on_file: &OnFile,
    shared: &Arc<Shared>,
) -> anyhow::Result<Vec<String>> {
    let notes = Notes::new()?;
    let paths = Paths {
        archive: archive.to_owned(),
        journal: notes.0.join("journal"),
        tail: notes.0.join("tail"),
        folders: notes.0.join("folders"),
        stub: None,
    };
    let picked: Option<Vec<PathBuf>> = how
        .picked
        .as_ref()
        .map(|p| p.iter().map(PathBuf::from).collect());
    let password = how.password.as_deref();
    let open = || {
        session::open(
            archive,
            &paths,
            Output::Named(dir.to_owned()),
            picked.as_deref(),
            false,
            password,
            &Arc::new(Reads::default()),
        )
    };
    let (job, out) = match open() {
        Ok(State::Fresh(job, out)) => (job, out),
        Ok(_) => bail!("it is being extracted already"),
        Err(e) if e.is::<PasswordNeeded>() => bail!(NEEDS_PASSWORD),
        Err(e) if e.is::<WrongPassword>() => bail!(WRONG_PASSWORD),
        Err(e) => return other_program(archive, dir, &e.to_string(), how, on_file, shared),
    };
    if job.encrypted() {
        match password {
            None => bail!(NEEDS_PASSWORD),
            Some(_) => job.check_password().map_err(|_| anyhow!(WRONG_PASSWORD))?,
        }
    }
    fits(&job, &out, false, true)?;
    // What an earlier, stopped run left is written again.
    let again = replace::Choices::default();
    let journal = session::begin(&job, &paths, out, true, Some(&again))?;
    execute(job, journal, paths, shared)?;
    finish(dir, on_file, shared)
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
        Err(e) if !paths.exists() && flowzip_extract::find_7zip().is_some() => {
            let left_out = other_program(
                archive,
                dir,
                &e.to_string(),
                &How::default(),
                on_file,
                shared,
            )?;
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
    execute(job, journal, paths, shared)?;
    let left_out = finish(dir, on_file, shared)?;
    if delete && left_out.is_empty() {
        std::fs::remove_file(archive).context("the archive can't be deleted")?;
    }
    Ok(left_out)
}

/// Have HatchZip do `job`.
fn execute(
    job: engine::Job,
    journal: Journal,
    paths: Paths,
    shared: &Arc<Shared>,
) -> anyhow::Result<()> {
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
        Outcome::Finished(_) => Ok(()),
    }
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
    let files = files_in(dir)?;
    files.iter().for_each(|path| on_file(path));
    shared.files.store(files.len() as u64, Relaxed);
    let said = left_out
        .into_iter()
        .map(|(name, why)| format!("{name}: {why}"));
    Ok(said.collect())
}

/// Every file below `dir`.
fn files_in(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let (mut todo, mut files) = (vec![dir.to_owned()], Vec::new());
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(d)? {
            let e = e?;
            match e.file_type()?.is_dir() {
                true => todo.push(e.path()),
                false => files.push(e.path()),
            }
        }
    }
    Ok(files)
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

pub(crate) fn rar_limits() -> rar_reader::Limits {
    // Each file's own size is kept to, and all of them together to the disk's room.
    let mut limits = rar_reader::Limits::default();
    limits.max_memory = 1088 << 20;
    limits.max_entry_size = u64::MAX;
    limits.max_total_size = u64::MAX;
    limits.max_ratio = u64::MAX;
    limits
}

struct Rar<'a> {
    dir: &'a Path,
    how: &'a How,
    on_file: &'a OnFile,
    shared: &'a Shared,
    /// What came out in this run.
    written: Vec<PathBuf>,
}

impl<'a> Rar<'a> {
    fn new(dir: &'a Path, how: &'a How, on_file: &'a OnFile, shared: &'a Shared) -> Self {
        Rar {
            dir,
            how,
            on_file,
            shared,
            written: Vec::new(),
        }
    }

    fn extract(mut self, archive: &Path) -> Result<Vec<String>, RarEnd> {
        let password = self.how.password.is_some();
        let mut rar = match Archive::open_path(archive, rar_limits()) {
            Ok(rar) => rar,
            // Only another program has the ciphers.
            Err(RarError::Unsupported(Unsupported::EncryptedHeaders)) if password => {
                return Err(RarEnd::Unsupported("it has a password".into()));
            }
            Err(RarError::Unsupported(Unsupported::EncryptedHeaders)) => {
                return Err(anyhow!(NEEDS_PASSWORD).into());
            }
            Err(RarError::Unsupported(what)) => return Err(RarEnd::Unsupported(what.to_string())),
            Err(e) => return Err(e.into()),
        };
        let entries = rar.entries().to_vec();
        if password && entries.iter().any(|e| e.encrypted) {
            return Err(RarEnd::Unsupported("it has a password".into()));
        }
        let files: Vec<&Entry> = entries
            .iter()
            .filter(|e| e.is_file() && self.how.wants(&e.name))
            .collect();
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
            if !e.is_dir() && !self.how.wants(&e.name) {
                continue;
            }
            if e.is_dir() {
                if self.how.picked.is_none()
                    && let Err(why) = flowzip_extract::put_folder(self.dir, &e.name)
                {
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

    /// Write the entry `e`, number `index`, through FlowZip's own writer, which reads where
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
            let put = flowzip_extract::put_file(dir, &e.name, e.size, &mut data);
            // A decoder that still writes is told that nobody reads.
            drop(data);
            let decoded = decoder
                .join()
                .unwrap_or(Err(RarError::Corrupt("it can't be read")));
            match (put, decoded) {
                (Ok(path), Ok(())) => Ok(path),
                // The disk's own complaint, not the decoder's about nobody reading.
                (Err(flowzip_extract::Error::Io(e)), Ok(()) | Err(RarError::Output(_))) => {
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

/// Have 7-Zip extract what can't be here, for the reason `what`, where it is installed. FlowZip's own
/// code goes before it for ZIPs, tars and single files.
fn other_program(
    archive: &Path,
    dir: &Path,
    what: &str,
    how: &How,
    on_file: &OnFile,
    shared: &Shared,
) -> anyhow::Result<Vec<String>> {
    use flowzip_extract::Format::{Rar, SevenZip};
    let tool = flowzip_extract::find_7zip();
    let format = flowzip_extract::Format::detect(archive)?;
    if tool.is_none() && matches!(format, None | Some(Rar | SevenZip)) {
        if how.password.is_some() && format == Some(Rar) {
            bail!(RAR_PASSWORD);
        }
        bail!(
            "FlowZip can't read this kind of archive by itself ({what}). Install 7-Zip and try again"
        );
    }
    let room = disk::volume_of(dir).map_or(u64::MAX, |v| v.free.saturating_sub(disk::MARGIN));
    let mut policy = Policy {
        dest: dir.to_owned(),
        subfolder: Subfolder::Never,
        password: how.password.clone(),
        limits: Limits {
            total: room,
            ..Limits::default()
        },
        tool,
        hatchzip: None,
        in_place: false,
        runs: None,
        on_file: &mut |path| on_file(path),
        cancel: Some(&shared.stop),
    };
    let report = flowzip_extract::extract(archive, &mut policy).map_err(|e| match e {
        flowzip_extract::Error::NeedsPassword => anyhow!(NEEDS_PASSWORD),
        flowzip_extract::Error::WrongPassword => anyhow!(WRONG_PASSWORD),
        e => anyhow!("{e}"),
    })?;
    if how.picked.is_some() {
        // It takes everything out.
        for path in files_in(dir)? {
            if !how.wants(&shown(path.strip_prefix(dir)?)) {
                std::fs::remove_file(path)?;
            }
        }
    }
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
