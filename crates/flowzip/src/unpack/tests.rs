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
        Unpacking::start(
            self.archive.clone(),
            self.out(),
            How {
                keep,
                ..How::default()
            },
            mark,
        )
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

// ---- The user's own archives

const FILES: [(&str, &[u8]); 3] = [
    ("read me.txt", b"hello"),
    ("photos/one.png", &[7; 70_000]),
    ("photos/two.png", b"two"),
];

fn zip(password: Option<&str>) -> Vec<u8> {
    use zip::write::SimpleFileOptions;
    let mut w = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
    for (name, data) in FILES {
        let mut options = SimpleFileOptions::default();
        if let Some(p) = password {
            options = options.with_aes_encryption(zip::AesMode::Aes256, p);
        }
        w.start_file(name, options).unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn tar_gz() -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut w = tar::Builder::new(gz);
    for (name, data) in FILES {
        let mut head = tar::Header::new_ustar();
        head.set_size(data.len() as u64);
        head.set_mode(0o644);
        w.append_data(&mut head, name, data).unwrap();
    }
    w.into_inner().unwrap().finish().unwrap()
}

impl Run {
    fn local(&self, password: Option<&str>, picked: Option<&[&str]>) -> End {
        let marked = self.marked.clone();
        let mark = Box::new(move |p: &Path| marked.lock().unwrap().push(p.to_owned()));
        let how = How {
            local: true,
            password: password.map(Into::into),
            picked: picked.map(|p| p.iter().map(|n| n.to_string()).collect()),
            ..How::default()
        };
        wait(&Unpacking::start(
            self.archive.clone(),
            self.out(),
            how,
            mark,
        ))
    }

    fn beside(&self) -> usize {
        std::fs::read_dir(self.tmp.path()).unwrap().count()
    }
}

#[test]
fn the_users_own_archive_is_looked_into_and_only_read() {
    let seven = seven(&FILES, None);
    for (name, bytes) in [
        ("a.zip", zip(None)),
        ("a.7z", seven),
        ("a.tar.gz", tar_gz()),
    ] {
        let run = Run::new(name, &bytes);
        // As on a disc.
        let mut mode = std::fs::metadata(&run.archive).unwrap().permissions();
        mode.set_readonly(true);
        std::fs::set_permissions(&run.archive, mode.clone()).unwrap();
        let listing = list(&run.archive, None).unwrap();
        assert!(!listing.locked, "{name}");
        let mut files = listing.files.unwrap();
        files.sort();
        let names: Vec<_> = files.iter().map(|f| (f.0.as_str(), f.1)).collect();
        let want = [
            ("photos/one.png", 70_000),
            ("photos/two.png", 3),
            ("read me.txt", 5),
        ];
        assert_eq!(names, want, "{name}");

        // Some; then all, over what is there.
        let end = run.local(None, Some(&["photos/two.png"]));
        assert!(
            matches!(&end, End::Done(l) if l.is_empty()),
            "{name}: {end:?}"
        );
        assert_eq!(
            run.files().into_keys().collect::<Vec<_>>(),
            ["photos/two.png"]
        );
        assert!(matches!(run.local(None, None), End::Done(_)), "{name}");
        let files = run.files();
        assert_eq!(files.len(), 3, "{name}");
        for (file, data) in FILES {
            assert!(files[file] == data, "{name}: {file}");
        }
        assert!(
            std::fs::read(&run.archive).unwrap() == bytes,
            "{name} changed"
        );
        assert_eq!(run.beside(), 2, "{name}: notes were left");
        #[allow(clippy::permissions_set_readonly_false)]
        mode.set_readonly(false);
        std::fs::set_permissions(&run.archive, mode).unwrap();
    }
}

impl Run {
    fn removed(&self, password: Option<&str>, picked: Option<&[&str]>) -> End {
        let how = How {
            local: true,
            remove: true,
            password: password.map(Into::into),
            picked: picked.map(|p| p.iter().map(|n| n.to_string()).collect()),
            ..How::default()
        };
        wait(&Unpacking::start(
            self.archive.clone(),
            self.out(),
            how,
            Box::new(|_| {}),
        ))
    }
}

#[test]
fn the_users_own_archive_goes_once_its_files_are_out_if_asked() {
    for (name, bytes, password) in [
        ("a.zip", zip(None), None),
        ("a.7z", seven(&FILES, None), None),
        ("b.7z", seven(&FILES, Some("sesame")), Some("sesame")),
        ("a.tar.gz", tar_gz(), None),
    ] {
        for some_first in [false, true] {
            let run = Run::new(name, &bytes);
            if some_first {
                // Only some: it stays.
                let end = run.removed(password, Some(&["photos/two.png"]));
                assert!(
                    matches!(&end, End::Done(l) if l.is_empty()),
                    "{name}: {end:?}"
                );
                assert!(run.archive.exists(), "{name}");
            }
            let end = run.removed(password, None);
            assert!(
                matches!(&end, End::Done(l) if l.is_empty()),
                "{name}: {end:?}"
            );
            let files = run.files();
            assert_eq!(files.len(), 3, "{name}");
            for (file, data) in FILES {
                assert!(files[file] == data, "{name}: {file}");
            }
            assert!(!run.archive.exists(), "{name} stayed");
            // Neither it nor HatchZip's notes: only what came out.
            assert_eq!(run.beside(), 1, "{name}: something was left");
        }
    }

    let run = Run::rar("rar5_multiple_files_solid");
    assert!(matches!(run.removed(None, None), End::Done(l) if l.is_empty()));
    assert_eq!(run.files().len(), 4);
    assert!(!run.archive.exists());

    // A wrong password: nothing goes.
    let run = Run::new("a.zip", &zip(Some("sesame")));
    assert!(matches!(run.removed(Some("wrong"), None), End::Failed(_)));
    assert!(run.archive.exists());
}

#[test]
fn every_volume_of_a_set_goes_together() {
    let bytes = seven(&FILES, None);
    let (a, b) = bytes.split_at(bytes.len() / 2);
    let run = Run::new("a.7z.001", a);
    let second = run.tmp.path().join("a.7z.002");
    std::fs::write(&second, b).unwrap();
    std::fs::write(run.tmp.path().join("other.7z.001"), b"").unwrap();
    assert_eq!(volumes(&run.archive), [run.archive.clone(), second.clone()]);
    // From the second, it starts with the first.
    let run = Run {
        archive: second,
        ..run
    };
    assert!(matches!(run.removed(None, None), End::Done(l) if l.is_empty()));
    assert_eq!(run.files().len(), 3);
    let left: Vec<_> = std::fs::read_dir(run.tmp.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    assert_eq!(left, ["other.7z.001", "out"]);

    let dir = tempfile::tempdir().unwrap();
    for name in [
        "x.part1.rar",
        "x.part2.rar",
        "x.rar",
        "y.rar",
        "y.r00",
        "y.r01",
        "z.zip",
        "z.z01",
        "zz.zip",
    ] {
        std::fs::write(dir.path().join(name), b"").unwrap();
    }
    let names = |first: &str| -> Vec<String> {
        let all = volumes(&dir.path().join(first));
        all.iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    };
    assert_eq!(names("x.part1.rar"), ["x.part1.rar", "x.part2.rar"]);
    assert_eq!(names("y.rar"), ["y.r00", "y.r01", "y.rar"]);
    assert_eq!(names("z.zip"), ["z.z01", "z.zip"]);
    assert_eq!(names("zz.zip"), ["zz.zip"]);
}

#[test]
fn a_password_is_asked_for_and_checked() {
    for (name, bytes) in [
        ("a.zip", zip(Some("sesame"))),
        ("a.7z", seven(&FILES, Some("sesame"))),
    ] {
        let run = Run::new(name, &bytes);
        assert!(list(&run.archive, None).unwrap().locked, "{name}");
        assert!(list(&run.archive, Some("wrong")).is_err(), "{name}");
        let open = list(&run.archive, Some("sesame")).unwrap();
        assert_eq!(
            (open.locked, open.files.unwrap().len()),
            (false, 3),
            "{name}"
        );
        for password in [None, Some("wrong")] {
            let end = run.local(password, None);
            assert!(matches!(end, End::Failed(_)), "{name}: {end:?}");
            assert!(run.files().is_empty(), "{name}");
        }
        assert!(matches!(run.local(Some("sesame"), None), End::Done(_)));
        assert!(run.files()["photos/one.png"] == FILES[1].1, "{name}");
    }
}

#[test]
fn a_rar_is_looked_into_and_some_of_it_extracted() {
    let run = Run::rar("rar5_multiple_files_solid");
    let files = list(&run.archive, None).unwrap().files.unwrap();
    assert_eq!(files.len(), 4);
    let third = files[2].0.as_str();
    assert!(matches!(run.local(None, Some(&[third])), End::Done(_)));
    assert_eq!(run.files().into_keys().collect::<Vec<_>>(), [third]);
    assert!(run.archive.exists());
    if flowzip_extract::find_7zip().is_none() {
        let hidden = Run::rar("rar5_encrypted_filenames");
        let why = list(&hidden.archive, None).unwrap_err().to_string();
        assert!(why.contains("7-Zip"), "{why}");
    }
}

#[test]
fn volumes_start_with_the_first_one() {
    let bytes = seven(&FILES, None);
    let (a, b) = bytes.split_at(bytes.len() / 2);
    let run = Run::new("a.7z.001", a);
    std::fs::write(run.tmp.path().join("a.7z.002"), b).unwrap();
    let second = run.tmp.path().join("a.7z.002");
    assert_eq!(list(&second, None).unwrap().files.unwrap().len(), 3);
    for (there, opened) in [
        ("x.part01.rar", "X.part12.rar"),
        ("y.rar", "y.r03"),
        ("z.rar", "z.rar"),
    ] {
        let there = run.tmp.path().join(there);
        std::fs::write(&there, "").unwrap();
        let first = first_volume(&run.tmp.path().join(opened.replace('X', "x")));
        assert_eq!(first, there, "{opened}");
    }
    for yes in [
        "a.ZIP",
        "a.tar.gz",
        "a.part2.rar",
        "a.r00",
        "a.7z.002",
        "a.z01",
    ] {
        assert!(is_archive(yes), "{yes}");
    }
    for no in ["zip", ".zip", "a.docx", "a.001", "a.txt", "a.rs"] {
        assert!(!is_archive(no), "{no}");
    }
}

#[test]
fn what_isnt_an_archive_is_said_to_be_none() {
    let run = Run::new("a.zip", b"not a zip at all");
    assert!(list(&run.archive, None).is_err());
    // One file, compressed by itself.
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gz.write_all(b"one").unwrap();
    let run = Run::new("notes.txt.gz", &gz.finish().unwrap());
    assert!(list(&run.archive, None).unwrap().files.is_none());
    assert!(matches!(run.local(None, None), End::Done(_)));
    assert_eq!(run.files()["notes.txt"], b"one");
}
