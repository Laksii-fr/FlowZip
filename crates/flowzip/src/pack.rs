//! Making a ZIP of files and folders. Nothing of theirs is changed, and the ZIP has its name only
//! once it is whole: until then it is a temporary file beside it.

use std::collections::HashSet;
use std::fs::File;
use std::io::{self, BufWriter, Read, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::SystemTime;

use anyhow::{Context as _, anyhow, bail};
use chrono::{Datelike as _, Timelike as _};
use mdm_engine::disk;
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

/// How to make a ZIP.
#[derive(Default)]
pub struct How {
    pub press: Press,
    /// Encrypts the files with AES-256. Their names stay readable.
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
    if archive.exists() {
        bail!("{} is there already", archive.display());
    }
    std::fs::rename(part, archive).context("the ZIP can't be given its name")?;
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
}
