//! Making a ZIP or a 7z of files and folders, in one file or in several, and changing what is in a
//! ZIP. Nothing of theirs is changed, and the archive has its name only once it is whole: until then
//! it is a temporary file beside it.

use std::collections::HashSet;
use std::fs::File;
use std::io::{self, BufWriter, Read, Seek as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::SystemTime;

use anyhow::{Context as _, anyhow, bail};
use chrono::{Datelike as _, Timelike as _};
use flowzip_engine::disk;
use zip::write::SimpleFileOptions;
use zip::{AesMode, CompressionMethod, DateTime, ZipWriter};

use crate::unpack::{End, Shared, Unpacking};

/// Added to the ZIP's name while it is written. As long as the engine's own.
const PART: &str = ".fzp.part";

/// How many bytes are written between two looks at the free disk space.
const LOOK_EVERY: u64 = 64 << 20;

/// How hard to press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Press {
    /// Not at all: quick, and as large as the files.
    Store,
    Fast,
    #[default]
    Normal,
}

/// How to make an archive.
#[derive(Default)]
pub struct How {
    /// A 7z, not a ZIP: smaller, and slower to make.
    pub seven: bool,
    /// Cut it into files of at most so many bytes: `a.zip.001`, `a.zip.002`...
    pub split: Option<u64>,
    pub press: Press,
    /// Encrypts the files with AES-256. In a ZIP their names stay readable.
    pub password: Option<String>,
    /// Leaves files and folders of these names out.
    pub skip: Option<fn(&str) -> bool>,
}

/// Something to put into the ZIP.
#[derive(Debug)]
struct Entry {
    path: PathBuf,
    /// In the ZIP, with `/` between folders.
    name: String,
    /// None: a folder.
    size: Option<u64>,
}

/// What files and folders come to.
#[derive(Debug, Default)]
pub struct Survey {
    entries: Vec<Entry>,
    pub files: u64,
    pub bytes: u64,
    /// What can't go into a ZIP, and why.
    pub left_out: Vec<String>,
}

/// Look at everything in `sources`. Each goes in under its own name; of two with the same name
/// the second gets a number. Links are left out: they can lead anywhere.
pub fn survey(sources: &[PathBuf], skip: Option<fn(&str) -> bool>) -> anyhow::Result<Survey> {
    let mut all = Survey::default();
    let mut taken = HashSet::new();
    for source in sources {
        let name = source
            .file_name()
            .with_context(|| format!("{} can't be put into a ZIP", source.display()))?;
        let name = name.to_string_lossy();
        // Systems differ in whether A and a are the same name.
        let free = |n: &String| !taken.contains(&n.to_lowercase());
        let (stem, ext) = match name.rfind('.') {
            Some(i) if i > 0 && !source.is_dir() => name.split_at(i),
            _ => (&*name, ""),
        };
        let mut names = std::iter::once(name.to_string())
            .chain((1..).map(|n| format!("{stem} ({n}){ext}")))
            .filter(free);
        let name = names.next().expect("a free name");
        taken.insert(name.to_lowercase());
        // What was asked for by name goes in, whatever it is called.
        all.add(source, name, None)?;
        all.walk(source, skip)?;
    }
    Ok(all)
}

impl Survey {
    /// Take in `path` as `name`; a folder without what is in it.
    fn add(
        &mut self,
        path: &Path,
        name: String,
        skip: Option<fn(&str) -> bool>,
    ) -> anyhow::Result<()> {
        if skip.is_some_and(|skip| skip(&name)) {
            return Ok(());
        }
        let meta = std::fs::symlink_metadata(path);
        let meta = meta.with_context(|| format!("{}", path.display()))?;
        let kind = meta.file_type();
        if !kind.is_dir() && !kind.is_file() {
            let what = if kind.is_symlink() {
                "a link"
            } else {
                "not a file"
            };
            self.left_out.push(format!("{name}: {what}"));
            return Ok(());
        }
        let size = kind.is_file().then_some(meta.len());
        if let Some(size) = size {
            self.files += 1;
            self.bytes += size;
        }
        self.entries.push(Entry {
            path: path.to_owned(),
            name,
            size,
        });
        Ok(())
    }

    /// Take in what is in the folder that was added last, if it was one.
    fn walk(&mut self, source: &Path, skip: Option<fn(&str) -> bool>) -> anyhow::Result<()> {
        let mut at = match self.entries.last() {
            Some(e) if e.path == source && e.size.is_none() => self.entries.len() - 1,
            _ => return Ok(()),
        };
        // Those added on the way are gone through too.
        while at < self.entries.len() {
            let Entry { path, name, size } = &self.entries[at];
            at += 1;
            if size.is_some() {
                continue;
            }
            let (path, name) = (path.clone(), name.clone());
            let inside = std::fs::read_dir(&path).and_then(|d| d.collect::<io::Result<Vec<_>>>());
            let mut inside = match inside {
                Ok(inside) => inside,
                Err(e) => {
                    self.left_out.push(format!("{name}: {e}"));
                    continue;
                }
            };
            inside.sort_by_key(|e| e.file_name());
            for e in inside {
                let name = format!("{name}/{}", e.file_name().to_string_lossy());
                self.add(&e.path(), name, skip)?;
            }
        }
        Ok(())
    }
}

/// Make the ZIP `archive`, where there is nothing yet, of `sources`.
pub fn start(sources: Vec<PathBuf>, archive: PathBuf, how: How) -> Unpacking {
    let shared = Arc::new(Shared::default());
    let s = shared.clone();
    std::thread::spawn(move || {
        let mut part = archive.as_os_str().to_owned();
        part.push(PART);
        let part = PathBuf::from(part);
        let run = std::panic::AssertUnwindSafe(|| make(&sources, &archive, &part, &how, &s));
        let out = std::panic::catch_unwind(run)
            .unwrap_or_else(|_| Err(anyhow!("the ZIP couldn't be made")));
        let end = match out {
            Ok(left_out) => End::Done(left_out),
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                match s.stop.load(Relaxed) {
                    true => End::Stopped,
                    false => End::Failed(format!("{e:#}")),
                }
            }
        };
        *s.end.lock().unwrap_or_else(|e| e.into_inner()) = Some(end);
    });
    Unpacking(shared)
}

fn make(
    sources: &[PathBuf],
    archive: &Path,
    part: &Path,
    how: &How,
    shared: &Shared,
) -> anyhow::Result<Vec<String>> {
    let Survey {
        entries,
        bytes,
        mut left_out,
        ..
    } = survey(sources, how.skip)?;
    shared.total.store(bytes, Relaxed);
    let folder = archive.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder).with_context(|| format!("{}", folder.display()))?;
    let room = || disk::volume_of(folder).is_none_or(|v| v.free > disk::MARGIN);
    if how.press == Press::Store
        && let Some(volume) = disk::volume_of(folder)
        && volume.free < bytes.saturating_add(disk::MARGIN)
    {
        bail!(
            "not enough disk space: {} needed, {} free",
            disk::human(bytes + disk::MARGIN),
            disk::human(volume.free)
        );
    }
    let file = File::create(part).with_context(|| format!("{}", folder.display()))?;
    if how.seven {
        let entries = entries
            .iter()
            .filter(|e| e.path != part && e.path != archive);
        seven(entries.collect(), file, how, shared, &mut left_out, &room)?;
        put(part, archive, how, shared)?;
        return Ok(left_out);
    }
    let mut zip = ZipWriter::new(BufWriter::with_capacity(1 << 20, file));
    let mut buffer = vec![0; 256 * 1024];
    let mut files = 0;
    // Asked for now and then only: it takes longer than a small file.
    let mut unasked = LOOK_EVERY;
    for e in &entries {
        if shared.stop.load(Relaxed) {
            bail!("stopped");
        }
        // The ZIP itself, when it goes into a folder that goes into it.
        if e.path == part || e.path == archive {
            continue;
        }
        let Some(size) = e.size else {
            zip.add_directory(e.name.as_str(), SimpleFileOptions::default())?;
            continue;
        };
        let mut from = match File::open(&e.path) {
            Ok(from) => from,
            // One that is in use or not the user's to read is no reason to leave the others.
            Err(why) => {
                left_out.push(format!("{}: {why}", e.name));
                shared.done.fetch_add(size, Relaxed);
                continue;
            }
        };
        zip.start_file(e.name.as_str(), options(e, size, &from, how))?;
        loop {
            let n = match from.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => n,
                Err(why) if why.kind() == io::ErrorKind::Interrupted => continue,
                Err(why) => return Err(why).with_context(|| e.path.display().to_string()),
            };
            zip.write_all(&buffer[..n])
                .context("the ZIP can't be written")?;
            shared.done.fetch_add(n as u64, Relaxed);
            unasked += n as u64;
            if unasked >= LOOK_EVERY {
                unasked = 0;
                if !room() {
                    bail!("not enough disk space for the ZIP");
                }
            }
            if shared.stop.load(Relaxed) {
                bail!("stopped");
            }
        }
        files += 1;
        shared.files.store(files, Relaxed);
    }
    if files == 0 && !entries.iter().any(|e| e.size.is_none()) {
        match left_out.first() {
            Some(why) => bail!("none of the files could be put into a ZIP ({why})"),
            None => bail!("there is nothing to put into a ZIP"),
        }
    }
    let file = zip.finish()?.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    drop(file);
    put(part, archive, how, shared)?;
    Ok(left_out)
}

/// The archive at `part` is whole: give it its name, or cut it up.
fn put(part: &Path, archive: &Path, how: &How, shared: &Shared) -> anyhow::Result<()> {
    if let Some(most) = how.split.filter(|n| *n > 0)
        && std::fs::metadata(part)?.len() > most
    {
        return cut(part, archive, most, shared);
    }
    if archive.exists() {
        bail!("{} is there already", archive.display());
    }
    std::fs::rename(part, archive).context("the archive can't be given its name")
}

/// The name of the archive's volume `n`, from 1 on.
pub fn volume(archive: &Path, n: u64) -> PathBuf {
    let mut name = archive.as_os_str().to_owned();
    name.push(format!(".{n:03}"));
    PathBuf::from(name)
}

/// Cut `part` into volumes of `most` bytes. From its end on, each cut off once it is copied: there
/// need only be room for one of them more.
fn cut(part: &Path, archive: &Path, most: u64, shared: &Shared) -> anyhow::Result<()> {
    let mut from = File::options().read(true).write(true).open(part)?;
    let mut left = from.metadata()?.len();
    let count = left.div_ceil(most);
    if count > 999 {
        bail!("that would be {count} parts: choose larger ones");
    }
    if let Some(there) = (1..=count).map(|n| volume(archive, n)).find(|p| p.exists()) {
        bail!("{} is there already", there.display());
    }
    let mut made = Vec::new();
    let mut all = || -> anyhow::Result<()> {
        for n in (1..=count).rev() {
            if shared.stop.load(Relaxed) {
                bail!("stopped");
            }
            let at = (n - 1) * most;
            let path = volume(archive, n);
            from.seek(io::SeekFrom::Start(at))?;
            let mut to = File::create_new(&path)?;
            made.push(path);
            io::copy(&mut (&from).take(left - at), &mut to)?;
            to.sync_all()?;
            from.set_len(at)?;
            left = at;
        }
        Ok(())
    };
    let out = all().context("it can't be cut into parts");
    if out.is_err() {
        for path in made {
            let _ = std::fs::remove_file(path);
        }
    }
    let _ = std::fs::remove_file(part);
    out
}

/// A file on its way into an archive: counted, and at its end when the user wants no more.
struct Counted<'a> {
    from: File,
    shared: &'a Shared,
    /// Whether there is still room.
    room: &'a dyn Fn() -> bool,
    unasked: u64,
}

impl Read for Counted<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.shared.stop.load(Relaxed) {
            return Err(io::Error::other("stopped"));
        }
        let n = self.from.read(buf)?;
        self.shared.done.fetch_add(n as u64, Relaxed);
        self.unasked += n as u64;
        if self.unasked >= LOOK_EVERY {
            self.unasked = 0;
            if !(self.room)() {
                return Err(io::Error::other("not enough disk space for the archive"));
            }
        }
        Ok(n)
    }
}

/// So many bytes of files are pressed together, which makes many small ones much smaller.
const TOGETHER: u64 = 64 << 20;

/// Write a 7z of `entries` into `file`.
fn seven(
    entries: Vec<&Entry>,
    file: File,
    how: &How,
    shared: &Shared,
    left_out: &mut Vec<String>,
    room: &dyn Fn() -> bool,
) -> anyhow::Result<()> {
    use sevenz_rust2::encoder_options::{AesEncoderOptions, Lzma2Options};
    use sevenz_rust2::{
        ArchiveEntry, ArchiveWriter, EncoderConfiguration, EncoderMethod, SourceReader,
    };
    let mut to = ArchiveWriter::new(BufWriter::with_capacity(1 << 20, file))?;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8)) as u32;
    let set = |to: &mut ArchiveWriter<_>, store: bool| {
        let mut methods: Vec<EncoderConfiguration> = Vec::new();
        if let Some(p) = &how.password {
            methods.push(AesEncoderOptions::new(p.as_str().into()).into());
        }
        methods.push(match store {
            true => EncoderMethod::COPY.into(),
            false => {
                let level = if how.press == Press::Fast { 2 } else { 6 };
                Lzma2Options::from_level_mt(level, threads, 32 << 20).into()
            }
        });
        to.set_content_methods(methods);
    };
    // Without the password not even the names are to be seen.
    to.set_encrypt_header(how.password.is_some());
    let mut files = 0;
    let mut bundle: Vec<&Entry> = Vec::new();
    let mut size = 0;
    let mut write =
        |to: &mut ArchiveWriter<_>, bundle: &mut Vec<&Entry>, store: bool| -> anyhow::Result<()> {
            let (mut heads, mut readers) = (Vec::new(), Vec::new());
            for e in bundle.drain(..) {
                match File::open(&e.path) {
                    Ok(from) => {
                        heads.push(ArchiveEntry::from_path(&e.path, e.name.clone()));
                        readers.push(SourceReader::from(Counted {
                            from,
                            shared,
                            room,
                            unasked: 0,
                        }));
                    }
                    Err(why) => {
                        left_out.push(format!("{}: {why}", e.name));
                        shared.done.fetch_add(e.size.unwrap_or(0), Relaxed);
                    }
                }
            }
            files += heads.len() as u64;
            if !heads.is_empty() {
                set(to, store);
                to.push_archive_entries(heads, readers)
                    .map_err(|e| anyhow!("the 7z can't be written: {e}"))?;
            }
            shared.files.store(files, Relaxed);
            Ok(())
        };
    let store = |e: &&&Entry| how.press == Press::Store || pressed(&e.name);
    for e in &entries {
        match e.size {
            // One that is empty is only a name, and doesn't go with others.
            Some(0) => {
                to.push_archive_entry::<&[u8]>(
                    ArchiveEntry::from_path(&e.path, e.name.clone()),
                    None,
                )?;
            }
            None => {
                to.push_archive_entry::<&[u8]>(ArchiveEntry::new_directory(&e.name), None)?;
            }
            Some(_) => {}
        }
    }
    let empty = entries.iter().filter(|e| e.size == Some(0)).count() as u64;
    for wanted in [true, false] {
        for e in entries
            .iter()
            .filter(|e| e.size.is_some_and(|n| n > 0) && store(e) == wanted)
        {
            bundle.push(e);
            size += e.size.unwrap_or(0);
            if size >= TOGETHER || wanted {
                write(&mut to, &mut bundle, wanted)?;
                size = 0;
            }
        }
        write(&mut to, &mut bundle, wanted)?;
        size = 0;
    }
    if files + empty == 0 && !entries.iter().any(|e| e.size.is_none()) {
        match left_out.first() {
            Some(why) => bail!("none of the files could be put into a 7z ({why})"),
            None => bail!("there is nothing to put into a 7z"),
        }
    }
    shared.files.store(files + empty, Relaxed);
    let file = to.finish()?.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    Ok(())
}

/// Change the ZIP `archive`: take the files and folders `without` out of it, and put `sources` in.
/// One that is there already is replaced. What stays is copied as it is, not pressed again, and the
/// ZIP is only replaced once the new one is whole.
pub fn change(
    archive: PathBuf,
    without: Vec<String>,
    sources: Vec<PathBuf>,
    how: How,
) -> Unpacking {
    let shared = Arc::new(Shared::default());
    let s = shared.clone();
    std::thread::spawn(move || {
        let mut part = archive.as_os_str().to_owned();
        part.push(PART);
        let part = PathBuf::from(part);
        let run =
            std::panic::AssertUnwindSafe(|| changed(&archive, &part, &without, &sources, &how, &s));
        let out = std::panic::catch_unwind(run)
            .unwrap_or_else(|_| Err(anyhow!("the ZIP couldn't be changed")));
        let end = match out {
            Ok(left_out) => End::Done(left_out),
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                match s.stop.load(Relaxed) {
                    true => End::Stopped,
                    false => End::Failed(format!("{e:#}. It is as it was")),
                }
            }
        };
        *s.end.lock().unwrap_or_else(|e| e.into_inner()) = Some(end);
    });
    Unpacking(shared)
}

fn changed(
    archive: &Path,
    part: &Path,
    without: &[String],
    sources: &[PathBuf],
    how: &How,
    shared: &Shared,
) -> anyhow::Result<Vec<String>> {
    let Survey {
        entries,
        bytes,
        mut left_out,
        ..
    } = survey(sources, how.skip)?;
    let mut old = zip::ZipArchive::new(io::BufReader::new(File::open(archive)?))
        .context("only a ZIP in one file can be changed")?;
    let size = std::fs::metadata(archive)?.len();
    shared.total.store(size + bytes, Relaxed);
    let folder = archive.parent().unwrap_or(Path::new("."));
    if let Some(volume) = disk::volume_of(folder)
        && volume.free < (size + bytes).saturating_add(disk::MARGIN)
    {
        bail!(
            "not enough disk space: {} needed",
            disk::human(size + bytes + disk::MARGIN)
        );
    }
    let new: HashSet<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    let mut to = ZipWriter::new(BufWriter::with_capacity(1 << 20, File::create(part)?));
    to.set_raw_comment(old.comment().into())?;
    let mut files = 0;
    // Those in it that others are to replace.
    let mut had = HashSet::new();
    for n in 0..old.len() {
        if shared.stop.load(Relaxed) {
            bail!("stopped");
        }
        let e = old.by_index_raw(n)?;
        let name = e.name()?.replace('\\', "/");
        let plain = name.trim_end_matches('/');
        let is_out = without.iter().any(|w| {
            plain == w
                || plain
                    .strip_prefix(w.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
        });
        shared.done.fetch_add(e.compressed_size(), Relaxed);
        if is_out || new.contains(plain) {
            if !is_out {
                had.insert(plain.to_owned());
            }
            continue;
        }
        files += u64::from(!e.is_dir());
        to.raw_copy_file(e)?;
    }
    let mut buffer = vec![0; 256 * 1024];
    for e in &entries {
        let Some(size) = e.size else {
            to.add_directory(e.name.as_str(), SimpleFileOptions::default())?;
            continue;
        };
        let mut from = match File::open(&e.path) {
            Ok(from) => from,
            // The one that is there was left out for it.
            Err(why) if had.contains(&e.name) => {
                bail!(
                    "{} can't be read, which was to replace the one in it: {why}",
                    e.name
                )
            }
            Err(why) => {
                left_out.push(format!("{}: {why}", e.name));
                continue;
            }
        };
        to.start_file(e.name.as_str(), options(e, size, &from, how))?;
        loop {
            if shared.stop.load(Relaxed) {
                bail!("stopped");
            }
            let n = from.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            to.write_all(&buffer[..n])?;
            shared.done.fetch_add(n as u64, Relaxed);
        }
        files += 1;
    }
    if files == 0 {
        bail!("nothing would be left in it");
    }
    shared.files.store(files, Relaxed);
    let file = to.finish()?.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    drop(file);
    drop(old);
    std::fs::rename(part, archive).context("the ZIP can't be replaced")?;
    Ok(left_out)
}

fn options<'a>(
    e: &Entry,
    size: u64,
    from: &File,
    how: &'a How,
) -> zip::write::FileOptions<'a, 'static, ()> {
    // What is compressed already only costs time.
    let store = how.press == Press::Store || pressed(&e.name);
    let mut options = SimpleFileOptions::default()
        .compression_method(match store {
            true => CompressionMethod::Stored,
            false => CompressionMethod::Deflated,
        })
        .compression_level(match (store, how.press) {
            (true, _) => None,
            (false, Press::Fast) => Some(1),
            (false, _) => Some(6),
        })
        // It may grow meanwhile, or not be made smaller at all.
        .large_file(size > 0xF000_0000);
    let meta = from.metadata().ok();
    if let Some(time) = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(local)
    {
        options = options.last_modified_time(time);
    }
    #[cfg(unix)]
    if let Some(meta) = &meta {
        use std::os::unix::fs::PermissionsExt as _;
        options = options.unix_permissions(meta.permissions().mode() & 0o777);
    }
    match &how.password {
        Some(p) => options.with_aes_encryption(AesMode::Aes256, p),
        None => options,
    }
}

/// Whether a file of this name is compressed as it is.
fn pressed(name: &str) -> bool {
    const TYPES: &[&str] = &[
        "zip", "rar", "7z", "gz", "tgz", "xz", "bz2", "zst", "jpg", "jpeg", "png", "gif", "webp",
        "heic", "avif", "mp4", "m4v", "mov", "mkv", "webm", "avi", "mp3", "m4a", "aac", "ogg",
        "opus", "flac", "docx", "xlsx", "pptx", "epub", "apk", "jar", "dmg", "msi", "appimage",
    ];
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase());
    ext.is_some_and(|e| TYPES.contains(&e.as_str()))
}

/// A ZIP's times are local ones, from 1980 on.
fn local(time: SystemTime) -> Option<DateTime> {
    let t = chrono::DateTime::<chrono::Local>::from(time);
    let (month, day) = (t.month() as u8, t.day() as u8);
    let (hour, minute, second) = (t.hour() as u8, t.minute() as u8, t.second() as u8);
    DateTime::from_date_and_time(
        u16::try_from(t.year()).ok()?,
        month,
        day,
        hour,
        minute,
        second,
    )
    .ok()
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::unpack;

    fn wait(u: &Unpacking) -> End {
        let began = Instant::now();
        loop {
            if let Some(end) = u.end() {
                return end;
            }
            assert!(began.elapsed() < Duration::from_secs(60));
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn write(dir: &Path, files: &[(&str, &[u8])]) {
        for (name, data) in files {
            let path = dir.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, data).unwrap();
        }
    }

    const FILES: [(&str, &[u8]); 5] = [
        ("trip/plan é.txt", &[b'a'; 200_000]),
        ("trip/photos/one.jpg", &[7; 5000]),
        ("trip/.DS_Store", b"junk"),
        ("notes.txt", b"hello"),
        ("other/notes.txt", b"another"),
    ];

    /// Extract `zip` again with the app's own extractor: its files, by name.
    fn back(zip: &Path, password: Option<&str>) -> Vec<(String, Vec<u8>)> {
        let out = tempfile::tempdir().unwrap();
        let how = unpack::How {
            local: true,
            password: password.map(Into::into),
            ..Default::default()
        };
        let u = Unpacking::start(zip.into(), out.path().into(), how, Box::new(|_| {}));
        let end = wait(&u);
        assert!(matches!(&end, End::Done(l) if l.is_empty()), "{end:?}");
        let listing = unpack::list(zip, password).unwrap().files.unwrap();
        let mut all: Vec<_> = listing
            .into_iter()
            .map(|(n, ..)| (n.clone(), std::fs::read(out.path().join(&n)).unwrap()))
            .collect();
        all.sort();
        all
    }

    #[test]
    fn files_and_folders_come_back_as_they_were() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        write(dir, &FILES);
        std::fs::create_dir(dir.join("trip/empty")).unwrap();
        let sources = ["trip", "notes.txt", "other/notes.txt"].map(|s| dir.join(s));
        let junk: fn(&str) -> bool = |n| n.ends_with(".DS_Store");
        let looked = survey(&sources, Some(junk)).unwrap();
        assert_eq!((looked.files, looked.bytes), (4, 205_012));
        for (n, (press, password)) in [
            (Press::Normal, None),
            (Press::Fast, Some("sesame")),
            (Press::Store, None),
        ]
        .into_iter()
        .enumerate()
        {
            let zip = dir.join(format!("{n}.zip"));
            let how = How {
                press,
                password: password.map(Into::into),
                skip: Some(junk),
                ..How::default()
            };
            let u = start(sources.to_vec(), zip.clone(), how);
            let end = wait(&u);
            assert!(matches!(&end, End::Done(l) if l.is_empty()), "{end:?}");
            assert_eq!((u.files(), u.progress()), (4, (205_012, Some(205_012))));
            let want = [
                ("notes (1).txt", FILES[4].1),
                ("notes.txt", FILES[3].1),
                ("trip/photos/one.jpg", FILES[1].1),
                ("trip/plan é.txt", FILES[0].1),
            ];
            let got = back(&zip, password);
            assert_eq!(got.len(), 4);
            for ((name, data), (n, d)) in got.iter().zip(want) {
                assert!(name == n && data == d, "{name}");
            }
            let size = std::fs::metadata(&zip).unwrap().len();
            assert_eq!(size < 20_000, press != Press::Store, "{press:?}: {size}");
            assert_eq!(unpack::list(&zip, None).unwrap().locked, password.is_some());
        }
        // The files are as they were, and nothing is left beside them.
        for (name, data) in FILES {
            assert!(std::fs::read(dir.join(name)).unwrap() == data);
        }
        assert_eq!(std::fs::read_dir(dir).unwrap().count(), 6);
    }

    #[test]
    fn a_zip_in_its_own_folder_and_links_stay_out() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), &[("in/a.txt", b"a")]);
        let dir = tmp.path().join("in");
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc", dir.join("link")).unwrap();
        let zip = dir.join("in.zip");
        let end = wait(&start(vec![dir.clone()], zip.clone(), How::default()));
        let End::Done(left_out) = end else {
            panic!("{end:?}")
        };
        assert_eq!(left_out.len(), usize::from(cfg!(unix)), "{left_out:?}");
        assert_eq!(back(&zip, None), [("in/a.txt".into(), b"a".to_vec())]);
        // One that is there is never written over.
        let before = std::fs::read(&zip).unwrap();
        let again = wait(&start(vec![dir.join("a.txt")], zip.clone(), How::default()));
        assert!(matches!(again, End::Failed(_)));
        assert!(std::fs::read(&zip).unwrap() == before);
        let gone = wait(&start(
            vec![dir.join("gone")],
            dir.join("b.zip"),
            How::default(),
        ));
        assert!(matches!(gone, End::Failed(_)));
        assert!(!dir.join("b.zip").exists() && !dir.join("b.zip.fzp.part").exists());
    }

    #[test]
    fn stopped_it_leaves_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let big = tmp.path().join("big.bin");
        File::create(&big).unwrap().set_len(3 << 30).unwrap();
        let u = start(vec![big], tmp.path().join("big.zip"), How::default());
        while u.progress().0 == 0 && u.end().is_none() {
            std::thread::sleep(Duration::from_millis(1));
        }
        u.stop();
        assert!(matches!(wait(&u), End::Stopped));
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
    }

    /// Bytes that can't be made smaller.
    fn noise(n: usize) -> Vec<u8> {
        let mut x = 1u32;
        std::iter::repeat_with(|| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .take(n)
        .collect()
    }

    #[test]
    fn a_7z_and_its_parts_come_back_as_they_were() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        write(dir, &FILES);
        let noise = noise(700_000);
        write(
            dir,
            &[("trip/noise.bin", &noise), ("trip/nothing.txt", b"")],
        );
        let sources: Vec<_> = ["trip", "notes.txt"].map(|s| dir.join(s)).into();
        for (n, (password, split, seven)) in [
            (None, None, true),
            (Some("sesame"), None, true),
            (Some("sesame"), Some(200_000), true),
            (None, Some(300_000), false),
        ]
        .into_iter()
        .enumerate()
        {
            let archive = dir.join(format!("{n}.{}", if seven { "7z" } else { "zip" }));
            let how = How {
                seven,
                split,
                password: password.map(Into::into),
                ..How::default()
            };
            let u = start(sources.clone(), archive.clone(), how);
            let end = wait(&u);
            assert!(matches!(&end, End::Done(l) if l.is_empty()), "{n}: {end:?}");
            let first = if split.is_some() {
                volume(&archive, 1)
            } else {
                archive.clone()
            };
            assert_eq!(archive.exists(), split.is_none());
            if let Some(most) = split {
                assert_eq!(std::fs::metadata(&first).unwrap().len(), most);
                assert!(volume(&archive, 3).exists());
            }
            let got = back(&first, password);
            let find = |name: &str| got.iter().find(|f| f.0 == name).map(|f| f.1.as_slice());
            assert_eq!(find("trip/noise.bin"), Some(noise.as_slice()), "{n}");
            assert_eq!(find("trip/plan é.txt").map(<[u8]>::len), Some(200_000));
            assert_eq!(find("trip/nothing.txt").map(<[u8]>::len), Some(0));
            assert_eq!(find("notes.txt"), Some(&b"hello"[..]));
            if password.is_some() && seven {
                assert!(unpack::list(&first, None).unwrap().locked);
            }
        }
        let left: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(PART))
            .collect();
        assert!(left.is_empty());
    }

    #[test]
    fn a_zip_is_changed_in_place() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        write(dir, &FILES);
        let zip = dir.join("a.zip");
        wait(&start(
            vec![dir.join("trip"), dir.join("notes.txt")],
            zip.clone(),
            How::default(),
        ));
        // Another file of a name that is there, one that is new, and a folder gone.
        write(
            dir,
            &[("new/notes.txt", b"changed"), ("new/more.txt", b"more")],
        );
        let u = change(
            zip.clone(),
            vec!["trip/photos".into()],
            vec![dir.join("new/notes.txt"), dir.join("new/more.txt")],
            How::default(),
        );
        assert!(matches!(wait(&u), End::Done(l) if l.is_empty()));
        let got = back(&zip, None);
        let names: Vec<_> = got.iter().map(|f| f.0.as_str()).collect();
        assert_eq!(
            names,
            ["more.txt", "notes.txt", "trip/.DS_Store", "trip/plan é.txt"]
        );
        assert_eq!(got[1].1, b"changed");
        // It isn't emptied, nor harmed when something goes wrong.
        let before = std::fs::read(&zip).unwrap();
        let all = names.iter().map(|n| n.to_string()).collect();
        assert!(matches!(
            wait(&change(zip.clone(), all, vec![], How::default())),
            End::Failed(_)
        ));
        assert!(std::fs::read(&zip).unwrap() == before);
    }
}
