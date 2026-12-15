use std::collections::BTreeMap;
use std::time::Instant;

use super::*;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

struct Run {
    tmp: tempfile::TempDir,
    archive: PathBuf,
    marked: Arc<Mutex<Vec<PathBuf>>>,
}

impl Run {
    fn new(name: &str, bytes: &[u8]) -> Run {
        let tmp = tempfile::tempdir().unwrap();
        let archive = tmp.path().join(name);
        std::fs::write(&archive, bytes).unwrap();
        Run {
            tmp,
            archive,
            marked: Arc::default(),
        }
    }

    fn rar(name: &str) -> Run {
        let name = format!("test_read_format_{name}.rar");
        Run::new(
            &name,
            &std::fs::read(Path::new(FIXTURES).join(&name)).unwrap(),
        )
    }

    fn out(&self) -> PathBuf {
        self.tmp.path().join("out")
    }

    fn start(&self, keep: bool) -> Unpacking {
        let marked = self.marked.clone();
        let mark = Box::new(move |p: &Path| marked.lock().unwrap().push(p.to_owned()));
        Unpacking::start(self.archive.clone(), self.out(), keep, mark)
    }

    fn go(&self, keep: bool) -> (End, Unpacking) {
        let u = self.start(keep);
        (wait(&u), u)
    }

    /// Every file below the output folder, by its path there.
    fn files(&self) -> BTreeMap<String, Vec<u8>> {
        let (mut out, mut todo) = (BTreeMap::new(), vec![self.out()]);
        while let Some(dir) = todo.pop() {
            for e in std::fs::read_dir(dir).unwrap() {
                let path = e.unwrap().path();
                if path.is_dir() {
                    todo.push(path);
                } else {
                    let name = path.strip_prefix(self.out()).unwrap().to_str().unwrap();
                    out.insert(name.replace('\\', "/"), std::fs::read(&path).unwrap());
                }
            }
        }
        out
    }
}

fn wait(u: &Unpacking) -> End {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        if let Some(end) = u.end() {
            return end;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn noise(len: usize) -> Vec<u8> {
    let mut x = 1u64;
    let step = |_| {
        x = x
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (x >> 56) as u8
    };
    (0..len).map(step).collect()
}

/// A 7z of `files`, each compressed by itself, encrypted with `password`.
fn seven(files: &[(&str, &[u8])], password: Option<&str>) -> Vec<u8> {
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter, encoder_options::AesEncoderOptions};
    let mut w = ArchiveWriter::new(io::Cursor::new(Vec::new())).unwrap();
    if let Some(p) = password {
        w.set_content_methods(vec![
            AesEncoderOptions::new(p.into()).into(),
            sevenz_rust2::EncoderMethod::LZMA2.into(),
        ]);
    }
    for (name, data) in files {
        w.push_archive_entry(ArchiveEntry::new_file(name), Some(*data))
            .unwrap();
    }
    w.finish().unwrap().into_inner()
}

#[test]
fn which_archives_can_be_extracted_afterwards() {
    for yes in ["a.rar", "A.RAR", "b.7z", "x.part.rar", "my.party.rar"] {
        assert!(can_unpack(yes), "{yes}");
    }
    for no in [
        "a.zip",
        "a.part1.rar",
        "a.part02.rar",
        "a.r00",
        "a.7z.001",
        "rar",
        "a.tar",
    ] {
        assert!(!can_unpack(no), "{no}");
    }
}

#[test]
fn a_rar_comes_out_whole_and_goes() {
    for (name, count) in [
        ("rar5_multiple_files_solid", 4),
        ("rar5_stored_manyfiles", 3),
    ] {
        let run = Run::rar(name);
        let (end, u) = run.go(false);
        assert!(
            matches!(&end, End::Done(l) if l.is_empty()),
            "{name}: {end:?}"
        );
        let files = run.files();
        assert_eq!((files.len(), u.files()), (count, count as u64), "{name}");
        let bytes: usize = files.values().map(Vec::len).sum();
        assert_eq!(u.progress(), (bytes as u64, Some(bytes as u64)), "{name}");
        assert_eq!(run.marked.lock().unwrap().len(), count);
        assert!(!run.archive.exists(), "{name}");
    }
    // Asked to keep it; a second time, what is there is left as it is.
    let run = Run::rar("rar5_multiple_files_solid");
    for _ in 0..2 {
        assert!(matches!(run.go(true).0, End::Done(_)));
        assert!(run.archive.exists());
        assert_eq!(run.files().len(), 4);
    }
}

#[test]
fn links_are_left_out_and_the_rar_stays() {
    let run = Run::rar("rar");
    let (end, _) = run.go(false);
    let End::Done(left_out) = end else {
        panic!("{end:?}")
    };
    assert_eq!(left_out, ["testlink: link"]);
    assert!(run.archive.exists());
    assert!(run.files().keys().all(|f| f != "testlink"));
    assert!(run.out().join("testdir").is_dir());
}

#[test]
fn a_password_is_said_and_nothing_is_touched() {
    let seven = Run::new("a.7z", &seven(&[("a.txt", b"secret")], Some("pw")));
    for run in [Run::rar("rar5_encrypted_filenames"), seven] {
        let before = std::fs::read(&run.archive).unwrap();
        let (end, _) = run.go(false);
        assert!(
            matches!(&end, End::Failed(why) if why.contains("password")),
            "{end:?}"
        );
        assert_eq!(std::fs::read(&run.archive).unwrap(), before);
        assert!(run.files().is_empty());
    }
}

#[test]
fn a_damaged_rar_leaves_no_file_behind_and_stays() {
    let run = Run::rar("rar5_stored_manyfiles");
    let mut bytes = std::fs::read(&run.archive).unwrap();
    let whole = {
        run.go(true);
        run.files()
    };
    // A byte of the first file's data.
    let first = whole.values().next().unwrap();
    let at = bytes.windows(first.len()).position(|w| w == first).unwrap();
    bytes[at + 1] ^= 0xFF;
    let run = Run::new("a.rar", &bytes);
    let (end, _) = run.go(false);
    let End::Done(left_out) = end else {
        panic!("{end:?}")
    };
    assert_eq!(
        (left_out.len(), run.files().len()),
        (1, whole.len() - 1),
        "{left_out:?}"
    );
    assert!(run.archive.exists());

    let run = Run::new("a.rar", b"Rar!\x1a\x07\x01\x00 and then nothing");
    assert!(matches!(run.go(false).0, End::Failed(_)));
    assert!(run.archive.exists() && run.files().is_empty());
}

#[test]
fn a_7z_comes_out_whole_in_place_or_kept() {
    let big = noise(3 << 20);
    let files: [(&str, &[u8]); 4] = [
        ("a.txt", b"first"),
        ("dir/b.bin", &big),
        ("dir/ü.txt", "grüße".as_bytes()),
        ("e.txt", b"last"),
    ];
    let archive = seven(&files, None);
    for keep in [false, true] {
        let run = Run::new("a.7z", &archive);
        let (end, u) = run.go(keep);
        assert!(matches!(&end, End::Done(l) if l.is_empty()), "{end:?}");
        let got = run.files();
        assert_eq!(got.len(), files.len());
        for (name, data) in files {
            assert!(got[name] == data, "{name}");
        }
        assert_eq!(u.files(), 4);
        assert_eq!(run.archive.exists(), keep);
        // Nothing of HatchZip's is left beside it.
        assert_eq!(
            std::fs::read_dir(run.tmp.path()).unwrap().count(),
            1 + usize::from(keep)
        );
    }
}

#[test]
fn a_stopped_7z_goes_on() {
    let files: Vec<(String, Vec<u8>)> = (0..40)
        .map(|i| (format!("{i}.bin"), noise((1 << 20) + i)))
        .collect();
    let refs: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(n, d)| (n.as_str(), d.as_slice()))
        .collect();
    let run = Run::new("a.7z", &seven(&refs, None));
    // Its progress is written down at most every 2 GiB: each time it begins this one over.
    for _ in 0..3 {
        let u = run.start(false);
        while u.end().is_none() && u.progress().0 < 4 << 20 {
            std::thread::sleep(Duration::from_millis(1));
        }
        u.stop();
        let end = wait(&u);
        assert!(matches!(end, End::Stopped), "{end:?}");
        assert!(run.archive.exists());
    }
    let (end, _) = run.go(false);
    assert!(matches!(&end, End::Done(l) if l.is_empty()), "{end:?}");
    let got = run.files();
    assert_eq!(got.len(), files.len());
    assert!(files.iter().all(|(n, d)| got[n] == *d));
    assert!(!run.archive.exists());
}
