//! A ZIP extracted while it downloads, for FlowZip's command line and its app. The work is the
//! engine's (`flowzip_engine::remotezip`) and the extraction's writer (`flowzip_extract::put_file`).
//!
//! A run that stopped goes on when it is started again, with nothing kept beside the files: each
//! gets its name only once it is whole and checked, so one that is there with the archive's size
//! and CRC-32 is done.

pub mod care;
pub mod pack;
pub mod unpack;

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use chrono::TimeZone as _;
use flowzip_engine::Options;
use flowzip_engine::remotezip::{Entry, Fetch, Pick, Sink, Wanted};
use flowzip_extract::{
    Limits,
    safe::{is_staging, rel_path},
};
use reqwest::header::HeaderMap;

/// A ZIP being extracted into a folder as it downloads.
pub struct Extraction {
    pub fetch: Fetch,
    counts: Arc<Counts>,
}

#[derive(Default)]
struct Counts {
    matched: AtomicU64,
    here: AtomicU64,
    here_bytes: AtomicU64,
}

impl Extraction {
    /// Extract what `select` takes of the ZIP at `url`, asked for with `headers`, into `dir`, whatever is there already
    /// left as it is. With `force`, even when it doesn't fit on the disk. Must be called inside a
    /// Tokio runtime. What a killed run left half-written in `dir` can be removed first
    /// ([`flowzip_extract::clear_staging`]), when `dir` is this extraction's alone.
    pub fn start(
        url: url::Url,
        headers: HeaderMap,
        dir: &Path,
        opts: Options,
        force: bool,
        select: impl Fn(&Entry) -> bool + Send + Sync + 'static,
    ) -> io::Result<Extraction> {
        std::fs::create_dir_all(dir)?;
        let counts = Arc::new(Counts::default());
        let (to, c) = (dir.to_owned(), counts.clone());
        let wanted = Wanted(Arc::new(move |e| {
            if !select(e) {
                return false;
            }
            c.matched.fetch_add(1, Relaxed);
            let done = is_done(&to, e);
            if done {
                c.here.fetch_add(1, Relaxed);
                c.here_bytes.fetch_add(e.size, Relaxed);
            }
            !done
        }));
        let pick = Pick {
            all: Some(wanted),
            folder: dir.to_owned(),
            ignore_space: force,
            ..Pick::default()
        };
        let fetch = Fetch::start(url, headers, opts, pick, sink(dir.to_owned()));
        Ok(Extraction { fetch, counts })
    }

    /// Entries `select` took so far.
    pub fn matched(&self) -> u64 {
        self.counts.matched.load(Relaxed)
    }

    /// The files that were there already, whole, and their bytes.
    pub fn here(&self) -> (u64, u64) {
        let c = &self.counts;
        (c.here.load(Relaxed), c.here_bytes.load(Relaxed))
    }
}

/// The files an extraction into `dir` has finished, with their sizes, by name. For a folder that is
/// the extraction's alone: each file in it got its name once it was whole and checked, and what
/// isn't yet lies in a staging folder.
pub fn ready(dir: &Path) -> io::Result<Vec<(String, u64)>> {
    let (mut files, mut todo) = (Vec::new(), vec![(dir.to_owned(), String::new())]);
    while let Some((folder, within)) = todo.pop() {
        for e in std::fs::read_dir(folder)? {
            let e = e?;
            let (kind, name) = (e.file_type()?, e.file_name());
            let path = format!("{within}{}", name.to_string_lossy());
            if kind.is_dir() && !is_staging(&name) {
                todo.push((e.path(), format!("{path}/")));
            } else if kind.is_file() {
                files.push((path, e.metadata()?.len()));
            }
        }
    }
    files.sort_unstable();
    Ok(files)
}

/// Writes each file below `dir`, dated as the archive has it.
fn sink(dir: PathBuf) -> Sink {
    let io = |e| match e {
        flowzip_extract::Error::Io(e) => e,
        e => io::Error::other(e.to_string()),
    };
    Box::new(move |e, data| {
        if e.dir {
            return flowzip_extract::put_folder(&dir, &e.name).map_err(io);
        }
        let path = flowzip_extract::put_file(&dir, &e.name, e.size, data).map_err(io)?;
        // A file whose size wasn't known beforehand couldn't be told to be here already.
        let meant = place(&dir, e).filter(|m| *m != path && e.size == u64::MAX);
        if let Some(meant) = meant
            && same(&meant, &path)?
        {
            std::fs::remove_file(&path)?;
            return Ok(meant);
        }
        if let Some(time) = modified(e) {
            // Nice to have: a file system that can't is no reason to fail.
            let _ = File::options()
                .write(true)
                .open(&path)
                .and_then(|f| f.set_modified(time));
        }
        Ok(path)
    })
}

/// Where `e` goes below `dir`.
fn place(dir: &Path, e: &Entry) -> Option<PathBuf> {
    Some(dir.join(rel_path(&e.name, Limits::default().depth).ok()?))
}

/// Whether `e` is below `dir` already, whole.
fn is_done(dir: &Path, e: &Entry) -> bool {
    let whole = |path: &Path| -> io::Result<bool> {
        let meta = std::fs::symlink_metadata(path)?;
        if !meta.is_file() || meta.len() != e.size {
            return Ok(false);
        }
        let mut crc = crc32fast::Hasher::new();
        read_all(&mut File::open(path)?, |part| crc.update(part))?;
        Ok(crc.finalize() == e.crc32)
    };
    e.is_file() && place(dir, e).is_some_and(|p| whole(&p).unwrap_or(false))
}

/// Whether two files hold the same bytes.
fn same(a: &Path, b: &Path) -> io::Result<bool> {
    if std::fs::metadata(a)?.len() != std::fs::metadata(b)?.len() {
        return Ok(false);
    }
    let (mut b, mut equal) = (File::open(b)?, true);
    let mut other = Vec::new();
    let mut failed = Ok(());
    read_all(&mut File::open(a)?, |part| {
        other.resize(part.len(), 0);
        if failed.is_ok() {
            failed = b.read_exact(&mut other);
        }
        equal &= other == part;
    })?;
    failed.map(|()| equal)
}

fn read_all(from: &mut impl Read, mut each: impl FnMut(&[u8])) -> io::Result<()> {
    let mut buf = vec![0; 1 << 20];
    loop {
        match from.read(&mut buf)? {
            0 => return Ok(()),
            n => each(&buf[..n]),
        }
    }
}

/// When `e` was last changed: the archive says it in local time, without a zone.
fn modified(e: &Entry) -> Option<std::time::SystemTime> {
    let (year, month, day, hour, minute, second) = e.modified()?;
    let time = chrono::Local.with_ymd_and_hms(
        year.into(),
        month.into(),
        day.into(),
        hour.into(),
        minute.into(),
        second.into(),
    );
    Some(time.earliest()?.into())
}
