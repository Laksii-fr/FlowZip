//! Whether an archive is whole, and what can still be had of a ZIP that isn't.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

use anyhow::{Context as _, anyhow, bail};
use flate2::read::DeflateDecoder;
use flowzip_extract::{Format, volumes::MultiFile, volumes::split_parts};

use crate::unpack::{self, End, Shared, Unpacking};

/// Read all of `archive` without writing anything. What is damaged in it: none, if it is whole.
pub fn test(archive: PathBuf, password: Option<String>) -> Unpacking {
    run(move |shared| tested(&archive, password.as_deref(), shared))
}

/// Get what can still be had of the damaged ZIP `archive` into `dir`. What can't is said at the end.
pub fn rescue(archive: PathBuf, dir: PathBuf) -> Unpacking {
    run(move |shared| rescued(&archive, &dir, shared))
}

fn run(what: impl FnOnce(&Shared) -> anyhow::Result<Vec<String>> + Send + 'static) -> Unpacking {
    let shared = Arc::new(Shared::default());
    let s = shared.clone();
    std::thread::spawn(move || {
        let run = std::panic::AssertUnwindSafe(|| what(&s));
        let out = std::panic::catch_unwind(run)
            .unwrap_or_else(|_| Err(anyhow!("the archive couldn't be read")));
        let end = match out {
            Ok(bad) => End::Done(bad),
            Err(_) if s.stop.load(Relaxed) => End::Stopped,
            Err(e) => End::Failed(format!("{e:#}")),
        };
        *s.end.lock().unwrap_or_else(|e| e.into_inner()) = Some(end);
    });
    Unpacking(shared)
}

/// Takes everything and counts it.
struct Nowhere<'a>(&'a Shared);

impl Write for Nowhere<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.0.stop.load(Relaxed) {
            return Err(io::Error::other("stopped"));
        }
        self.0.done.fetch_add(buf.len() as u64, Relaxed);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

trait Source: Read + Seek + Send {}
impl<T: Read + Seek + Send> Source for T {}

/// The archive's bytes, also of one that was cut into `a.zip.001` and so on.
fn open(first: &Path) -> anyhow::Result<Box<dyn Source>> {
    let parts = split_parts(first);
    if parts.len() > 1 {
        return match MultiFile::of(&parts)? {
            Ok(all) => Ok(Box::new(BufReader::new(all))),
            Err(n) => bail!("its part {n} is missing"),
        };
    }
    let file = File::open(first).context("it can't be opened")?;
    Ok(Box::new(BufReader::new(file)))
}

fn tested(archive: &Path, password: Option<&str>, shared: &Shared) -> anyhow::Result<Vec<String>> {
    let first = unpack::first_volume(archive);
    let count = |n: u64| shared.total.store(n, Relaxed);
    let mut bad = Vec::new();
    match Format::detect(&first)? {
        Some(Format::Zip) => {
            let mut zip = zip::ZipArchive::new(open(&first)?).map_err(|_| {
                anyhow!("Its list of files can't be read: it is damaged or not all here")
            })?;
            count(
                (0..zip.len())
                    .filter_map(|n| zip.by_index_raw(n).ok().map(|e| e.size()))
                    .sum(),
            );
            for n in 0..zip.len() {
                let name = zip.name_for_index(n).and_then(Result::ok);
                let name = name.map_or_else(|| format!("file {}", n + 1), |n| n.into_owned());
                if name.ends_with('/') {
                    continue;
                }
                let encrypted = zip.by_index_raw(n).is_ok_and(|e| e.encrypted());
                let read = match (encrypted, password) {
                    (true, None) => bail!("It needs its password to be tested"),
                    (true, Some(p)) => match zip.by_index_decrypt(n, p.as_bytes()) {
                        Err(zip::result::ZipError::InvalidPassword) => {
                            bail!("That password is wrong")
                        }
                        entry => entry
                            .map_err(io::Error::other)
                            .and_then(|mut e| io::copy(&mut e, &mut Nowhere(shared))),
                    },
                    _ => zip
                        .by_index(n)
                        .map_err(io::Error::other)
                        .and_then(|mut e| io::copy(&mut e, &mut Nowhere(shared))),
                };
                if shared.stop.load(Relaxed) {
                    bail!("stopped");
                }
                match read {
                    Ok(_) => drop(shared.files.fetch_add(1, Relaxed)),
                    Err(_) => bad.push(name),
                }
            }
        }
        Some(Format::SevenZip) => {
            let password = password.map_or_else(sevenz_rust2::Password::empty, Into::into);
            let mut seven =
                sevenz_rust2::ArchiveReader::new(open(&first)?, password).map_err(|e| match e {
                    sevenz_rust2::Error::PasswordRequired => {
                        anyhow!("It needs its password to be tested")
                    }
                    sevenz_rust2::Error::MaybeBadPassword(_) => anyhow!("That password is wrong"),
                    _ => anyhow!("Its list of files can't be read: it is damaged or not all here"),
                })?;
            count(seven.archive().files.iter().map(|f| f.size()).sum());
            let read = seven.for_each_entries(|e, from| {
                if e.is_directory() {
                    return Ok(true);
                }
                match io::copy(from, &mut Nowhere(shared)) {
                    Ok(_) => drop(shared.files.fetch_add(1, Relaxed)),
                    // What comes after it in the same block can't be read either.
                    Err(_) => bad.push(e.name().to_owned()),
                }
                Ok(!shared.stop.load(Relaxed))
            });
            if shared.stop.load(Relaxed) {
                bail!("stopped");
            }
            if let Err(e) = read
                && bad.is_empty()
            {
                match e {
                    sevenz_rust2::Error::PasswordRequired => {
                        bail!("It needs its password to be tested")
                    }
                    _ => bad.push("what comes after the first damaged file".into()),
                }
            }
        }
        Some(Format::Rar) => {
            let mut rar = rar_reader::Archive::open_path(&first, unpack::rar_limits())
                .map_err(|e| anyhow!("This RAR can't be tested: {e}"))?;
            let entries = rar.entries().to_vec();
            count(entries.iter().map(|e| e.size).sum());
            for (n, e) in entries
                .iter()
                .enumerate()
                .filter(|(_, e)| !e.is_dir() && !e.is_link())
            {
                if e.encrypted {
                    bail!("A RAR with a password can't be tested");
                }
                match rar.extract(n, &mut Nowhere(shared)) {
                    Ok(_) => drop(shared.files.fetch_add(1, Relaxed)),
                    Err(rar_reader::Error::Unsupported(what)) => {
                        bail!("This RAR can't be tested: {what:?}")
                    }
                    Err(_) if shared.stop.load(Relaxed) => bail!("stopped"),
                    Err(_) => bad.push(e.name.clone()),
                }
            }
        }
        _ => bail!("Only ZIP, 7z and RAR archives can be tested"),
    }
    Ok(bad)
}

/// What each file in a ZIP begins with.
const HEAD: [u8; 4] = *b"PK\x03\x04";

/// Go through all of the ZIP for files, whatever its list of them says, and keep those that are whole.
fn rescued(archive: &Path, dir: &Path, shared: &Shared) -> anyhow::Result<Vec<String>> {
    let mut from = open(&unpack::first_volume(archive))?;
    let size = from.seek(SeekFrom::End(0))?;
    shared.total.store(size, Relaxed);
    std::fs::create_dir_all(dir)?;
    flowzip_extract::clear_staging(dir)?;
    let mut bad = Vec::new();
    let (mut at, mut files) = (0, 0u64);
    while let Some(head) = next_head(&mut from, at, size)? {
        if shared.stop.load(Relaxed) {
            bail!("stopped");
        }
        shared.done.store(head, Relaxed);
        at = match one(&mut from, head, size, dir)? {
            One::Kept(end) => {
                files += 1;
                shared.files.store(files, Relaxed);
                end
            }
            One::Folder(end) => end,
            One::Bad(name) => {
                bad.push(format!("{name}: damaged"));
                head + 4
            }
            // Those bytes only happened to be there.
            One::Nothing => head + 4,
        };
    }
    shared.done.store(size, Relaxed);
    if files == 0 {
        bail!("Nothing in it can be rescued");
    }
    Ok(bad)
}

/// Where the next file may begin, from `at` on.
fn next_head(from: &mut dyn Source, mut at: u64, size: u64) -> io::Result<Option<u64>> {
    let mut buf = vec![0; 1 << 20];
    while at + 4 <= size {
        from.seek(SeekFrom::Start(at))?;
        let mut n = 0;
        while n < buf.len() {
            match from.read(&mut buf[n..])? {
                0 => break,
                more => n += more,
            }
        }
        if let Some(i) = buf[..n].windows(4).position(|w| w == HEAD) {
            return Ok(Some(at + i as u64));
        }
        if n < buf.len() {
            break;
        }
        // It may be cut in two here.
        at += n as u64 - 3;
    }
    Ok(None)
}

enum One {
    /// It is out, and ends there.
    Kept(u64),
    Folder(u64),
    Bad(String),
    Nothing,
}

/// The file whose head is at `at`.
fn one(from: &mut dyn Source, at: u64, size: u64, dir: &Path) -> anyhow::Result<One> {
    let mut head = [0; 30];
    from.seek(SeekFrom::Start(at))?;
    if from.read_exact(&mut head).is_err() {
        return Ok(One::Nothing);
    }
    let two = |i: usize| u16::from_le_bytes([head[i], head[i + 1]]);
    let four = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
    let (flags, method, crc) = (two(6), two(8), four(14));
    let (mut packed, mut whole) = (u64::from(four(18)), u64::from(four(22)));
    let mut name = vec![0; two(26).into()];
    let mut more = vec![0; two(28).into()];
    if name.is_empty() || from.read_exact(&mut name).is_err() || from.read_exact(&mut more).is_err()
    {
        return Ok(One::Nothing);
    }
    let name = String::from_utf8_lossy(&name).replace('\\', "/");
    if name.contains(|c: char| c.is_control()) || !matches!(method, 0 | 8) && method > 99 {
        return Ok(One::Nothing);
    }
    let data = at + 30 + u64::from(two(26)) + u64::from(two(28));
    if name.ends_with('/') {
        return Ok(One::Folder(data));
    }
    // Its sizes are in the extra field when they don't fit.
    let mut rest = more.as_slice();
    while rest.len() >= 4 {
        let (id, len) = (
            u16::from_le_bytes([rest[0], rest[1]]),
            usize::from(u16::from_le_bytes([rest[2], rest[3]])),
        );
        let Some(field) = rest.get(4..4 + len) else {
            break;
        };
        let eight = |i: usize| {
            field
                .get(i..i + 8)
                .map(|b| u64::from_le_bytes(b.try_into().expect("eight")))
        };
        if id == 1 && whole == u64::from(u32::MAX) && packed == u64::from(u32::MAX) {
            (whole, packed) = (eight(0).unwrap_or(0), eight(8).unwrap_or(0));
        }
        rest = &rest[4 + len..];
    }
    // Said only after it, when it was written as it came.
    let later = flags & 8 != 0;
    if flags & 1 != 0 || !matches!(method, 0 | 8) || later && method == 0 && packed == 0 {
        return Ok(One::Bad(name));
    }
    // Once to see whether it is whole, and then to keep it.
    let known = !later || packed > 0;
    let most = if known {
        packed.min(size - data.min(size))
    } else {
        size - data.min(size)
    };
    from.seek(SeekFrom::Start(data))?;
    let mut sum = flate2::Crc::new();
    let mut buf = vec![0; 256 << 10];
    let (mut got, used);
    {
        let limited = (&mut *from).take(most);
        got = 0u64;
        let mut read = |r: &mut dyn Read| loop {
            match r.read(&mut buf) {
                Ok(0) => break true,
                Ok(n) => {
                    sum.update(&buf[..n]);
                    got += n as u64;
                }
                Err(_) => break false,
            }
        };
        if method == 8 {
            let mut inflate = DeflateDecoder::new(limited);
            if !read(&mut inflate) {
                return Ok(One::Bad(name));
            }
            used = inflate.total_in();
        } else {
            let mut plain = limited;
            read(&mut plain);
            used = got;
        }
    }
    let (mut end, mut crc) = (data + used, crc);
    if later {
        let mut after = [0; 16];
        from.seek(SeekFrom::Start(end))?;
        let n = from.read(&mut after)?;
        let skip = if after.starts_with(b"PK\x07\x08") {
            4
        } else {
            0
        };
        if n < skip + 12 {
            return Ok(One::Bad(name));
        }
        crc = u32::from_le_bytes(after[skip..skip + 4].try_into().expect("four"));
        end += skip as u64 + 12;
        whole = got;
    }
    if sum.sum() != crc || got != whole {
        return Ok(One::Bad(name));
    }
    from.seek(SeekFrom::Start(data))?;
    let again = (&mut *from).take(most);
    let kept = match method {
        8 => flowzip_extract::put_file(dir, &name, whole, &mut DeflateDecoder::new(again)),
        _ => flowzip_extract::put_file(dir, &name, whole, &mut { again }),
    };
    match kept {
        Ok(_) => Ok(One::Kept(end)),
        Err(flowzip_extract::Error::Io(e)) => Err(e).context("a rescued file can't be written"),
        Err(e) => Ok(One::Bad(format!("{name} ({e})"))),
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::pack::{self, How};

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

    /// An archive of `n` files with a hundred thousand bytes each.
    fn made(dir: &Path, n: u8, how: How) -> PathBuf {
        let from = dir.join("files");
        std::fs::create_dir_all(&from).unwrap();
        for i in 0..n {
            let mut x = u32::from(i) + 1;
            let data: Vec<u8> = std::iter::repeat_with(|| {
                x = x.wrapping_mul(48271) % 0x7fff_ffff;
                (x % 60) as u8
            })
            .take(100_000)
            .collect();
            std::fs::write(from.join(format!("{i}.txt")), data).unwrap();
        }
        let to = dir.join(if how.seven { "a.7z" } else { "a.zip" });
        let end = wait(&pack::start(vec![from], to.clone(), how));
        assert!(matches!(end, End::Done(_)), "{end:?}");
        to
    }

    fn bad(end: End) -> Vec<String> {
        match end {
            End::Done(bad) => bad,
            end => panic!("{end:?}"),
        }
    }

    #[test]
    fn a_whole_archive_is_told_from_a_damaged_one() {
        for seven in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let a = made(
                tmp.path(),
                4,
                How {
                    seven,
                    ..How::default()
                },
            );
            let u = test(a.clone(), None);
            assert!(bad(wait(&u)).is_empty());
            assert_eq!(u.files(), 4);
            assert_eq!(u.progress(), (400_000, Some(400_000)));
            let mut bytes = std::fs::read(&a).unwrap();
            let middle = bytes.len() / 2;
            bytes[middle..middle + 50].fill(0);
            std::fs::write(&a, bytes).unwrap();
            assert!(!bad(wait(&test(a, None))).is_empty(), "{seven}");
        }
        let tmp = tempfile::tempdir().unwrap();
        let locked = made(
            tmp.path(),
            1,
            How {
                password: Some("sesame".into()),
                ..How::default()
            },
        );
        assert!(
            matches!(wait(&test(locked.clone(), None)), End::Failed(e) if e.contains("password"))
        );
        assert!(
            matches!(wait(&test(locked.clone(), Some("no".into()))), End::Failed(e) if e.contains("wrong"))
        );
        assert!(bad(wait(&test(locked, Some("sesame".into())))).is_empty());
    }

    #[test]
    fn what_is_whole_is_rescued_from_a_zip_without_its_end() {
        let tmp = tempfile::tempdir().unwrap();
        let a = made(tmp.path(), 5, How::default());
        let whole = std::fs::read(&a).unwrap();
        // Cut off in the fourth file, and the second damaged.
        let heads: Vec<_> = whole
            .windows(4)
            .enumerate()
            .filter(|(_, w)| *w == HEAD)
            .map(|(i, _)| i)
            .collect();
        let files = &heads[heads.len() - 5..];
        let mut hurt = whole[..files[3] + 5000].to_vec();
        hurt[files[1] + 3000..files[1] + 3040].fill(0xff);
        std::fs::write(&a, hurt).unwrap();
        assert!(unpack::list(&a, None).is_err() || unpack::list(&a, None).unwrap().files.is_none());
        let out = tmp.path().join("out");
        let u = rescue(a, out.clone());
        let bad = bad(wait(&u));
        assert_eq!((u.files(), bad.len()), (2, 2), "{bad:?}");
        for n in [0, 2] {
            let name = format!("files/{n}.txt");
            assert!(
                std::fs::read(out.join(&name)).unwrap()
                    == std::fs::read(tmp.path().join(&name)).unwrap()
            );
        }
        assert!(!out.join("files/1.txt").exists());
        std::fs::write(tmp.path().join("no.zip"), "nothing at all").unwrap();
        assert!(matches!(
            wait(&rescue(tmp.path().join("no.zip"), out)),
            End::Failed(_)
        ));
    }
}
