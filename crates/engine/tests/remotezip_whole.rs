//! A whole ZIP taken out while it downloads (`Pick::all`): over several connections at once,
//! through connections that break and a server that allows only a few, stopped and gone on with,
//! and front to back from a server that sends no parts. The server is a small one of this test's
//! own: it counts the connections open at once and fails as it is told.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::time::{Duration, Instant};

use flowzip_engine::download::State;
use flowzip_engine::remotezip::{Entry, Fetch, Pick, Problem, Sink, Wanted};
use flowzip_engine::{Error, Options};
use flowzip_labserver::zip::{self, File};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};

#[derive(Clone, Copy, Default)]
struct Faults {
    no_ranges: bool,
    /// Answer 501 to a range from the end (`bytes=-N`), as Azure's storage does.
    no_suffix: bool,
    /// Every answer longer than this breaks off there.
    break_at: Option<usize>,
    /// Answer 503 past this many at once.
    max_open: Option<usize>,
    /// Wait this long before each 16 KiB.
    slow: Option<Duration>,
}

#[derive(Default)]
struct Stats {
    requests: AtomicU64,
    open: AtomicUsize,
    most_open: AtomicUsize,
    busy: AtomicU64,
}

/// Serve `data` at every address.
async fn serve(data: Vec<u8>, faults: Faults) -> (url::Url, Arc<Stats>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/a.zip", listener.local_addr().unwrap());
    let (data, stats) = (Arc::new(data), Arc::new(Stats::default()));
    let s = stats.clone();
    tokio::spawn(async move {
        loop {
            let (socket, _) = listener.accept().await.unwrap();
            let (data, stats) = (data.clone(), s.clone());
            tokio::spawn(async move {
                let open = stats.open.fetch_add(1, SeqCst) + 1;
                stats.most_open.fetch_max(open, SeqCst);
                let _ = answer(socket, &data, faults, &stats, open).await;
                stats.open.fetch_sub(1, SeqCst);
            });
        }
    });
    (url.parse().unwrap(), stats)
}

async fn answer(
    mut socket: TcpStream,
    data: &[u8],
    faults: Faults,
    stats: &Stats,
    open: usize,
) -> std::io::Result<()> {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(socket.read_u8().await?);
    }
    stats.requests.fetch_add(1, SeqCst);
    if faults.max_open.is_some_and(|m| open > m) {
        stats.busy.fetch_add(1, SeqCst);
        let busy = "HTTP/1.1 503 Busy\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        return socket.write_all(busy.as_bytes()).await;
    }
    let head = String::from_utf8_lossy(&head).to_lowercase();
    let size = data.len();
    if faults.no_suffix && head.contains("range: bytes=-") {
        let no = "HTTP/1.1 501 No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        return socket.write_all(no.as_bytes()).await;
    }
    let range = head
        .lines()
        .find_map(|l| l.strip_prefix("range: bytes="))
        .filter(|_| !faults.no_ranges)
        .map(|r| match r.split_once('-').unwrap() {
            ("", n) => (size.saturating_sub(n.parse().unwrap()), size),
            (a, b) => (a.parse().unwrap(), b.parse::<usize>().unwrap() + 1),
        });
    let (status, (from, to)) = match range {
        Some(r) => (
            format!(
                "206 Partial\r\nContent-Range: bytes {}-{}/{size}",
                r.0,
                r.1 - 1
            ),
            r,
        ),
        None => ("200 OK".into(), (0, size)),
    };
    let mut body = &data[from..to];
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    socket.write_all(head.as_bytes()).await?;
    if let Some(at) = faults.break_at.filter(|at| body.len() > *at) {
        body = &body[..at];
    }
    for part in body.chunks(16 << 10) {
        if let Some(wait) = faults.slow {
            tokio::time::sleep(wait).await;
        }
        socket.write_all(part).await?;
    }
    Ok(())
}

/// Writes files below `dir`, whole or not at all.
fn sink(dir: &Path) -> Sink {
    let dir = dir.to_owned();
    Box::new(move |e: &Entry, r: &mut dyn Read| {
        let to = dir.join(&e.name);
        if e.dir {
            std::fs::create_dir_all(&to)?;
            return Ok(to);
        }
        std::fs::create_dir_all(to.parent().unwrap())?;
        let mut all = Vec::new();
        r.read_to_end(&mut all)?;
        std::fs::write(&to, &all)?;
        Ok(to)
    })
}

fn everything() -> Option<Wanted> {
    Some(Wanted(Arc::new(|_| true)))
}

fn start(url: &url::Url, dir: &Path, connections: u32, all: Option<Wanted>) -> Fetch {
    let opts = Options {
        max_connections: connections,
        retry_delay: Duration::from_millis(5),
        ..Options::default()
    };
    let pick = Pick {
        all,
        folder: dir.to_owned(),
        ..Pick::default()
    };
    Fetch::start(url.clone(), Default::default(), opts, pick, sink(dir))
}

/// Wait for `f` to end, at most 60 s.
async fn end(f: &Fetch) -> Result<(), Error> {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let snap = f.snapshot();
        match snap.state {
            State::Done => return Ok(()),
            State::Failed => return Err(snap.failure.expect("why")),
            State::Cancelled => return Err(Error::Cancelled),
            _ => {}
        }
        assert!(Instant::now() < deadline, "still {:?}", snap.state);
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

fn noise(seed: u64, len: usize) -> Vec<u8> {
    let mut data = vec![0; len];
    flowzip_labserver::content::fill(seed, 0, &mut data);
    data
}

/// Many small files, two larger than a piece (4 MiB), a folder and an empty file.
fn files() -> Vec<File> {
    let mut files: Vec<File> = (0..1500u32)
        .map(|i| {
            let text = format!("file {i}\n").repeat(i as usize % 50);
            File::new(&format!("small/{}/{i}.txt", i % 7), text, 8)
        })
        .collect();
    files.insert(700, File::new("stored.bin", noise(1, 9 << 20), 0));
    let mut packed = noise(2, 6 << 20);
    packed.extend(vec![7; 20 << 20]);
    files.insert(900, File::new("packed.bin", packed, 8));
    files.push(File::new("empty/", "", 0));
    files.push(File::new("empty.txt", "", 0));
    files
}

/// Every file below `dir`, by its path there.
fn on_disk(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let (mut out, mut todo) = (BTreeMap::new(), vec![dir.to_owned()]);
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                todo.push(p);
            } else {
                let name = p.strip_prefix(dir).unwrap().to_str().unwrap();
                out.insert(name.replace('\\', "/"), std::fs::read(&p).unwrap());
            }
        }
    }
    out
}

fn assert_whole(dir: &Path, files: &[File]) {
    let got = on_disk(dir);
    let want = files.iter().filter(|f| !f.name.ends_with('/'));
    assert_eq!(got.len(), want.clone().count());
    for f in want {
        assert!(got[&f.name] == f.data, "{} differs", f.name);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_whole_zip_comes_out_over_several_connections() {
    let files = files();
    for zip64 in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let slow = Faults {
            slow: Some(Duration::from_micros(200)),
            ..Faults::default()
        };
        let (url, stats) = serve(zip::build(&files, zip64), slow).await;
        let f = start(&url, tmp.path(), 4, everything());
        end(&f).await.unwrap();
        assert_whole(tmp.path(), &files);
        assert!(tmp.path().join("empty").is_dir());
        assert_eq!(f.done().len(), files.len() - 1);
        assert_eq!((f.skipped().len(), f.left_out()), (0, 0));
        let total: usize = files.iter().map(|f| f.data.len()).sum();
        assert_eq!(f.snapshot().downloaded, total as u64);
        // 1502 files in a few requests, at most 4 at once, and really side by side.
        let (asked, most) = (stats.requests.load(SeqCst), stats.most_open.load(SeqCst));
        assert!(asked < 20, "{asked} requests");
        assert!((2..=5).contains(&most), "{most} at once");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn broken_connections_go_on_where_they_stopped() {
    let files = files();
    let tmp = tempfile::tempdir().unwrap();
    let faults = Faults {
        break_at: Some(300_000),
        ..Faults::default()
    };
    let (url, stats) = serve(zip::build(&files, false), faults).await;
    let f = start(&url, tmp.path(), 4, everything());
    end(&f).await.unwrap();
    assert_whole(tmp.path(), &files);
    assert!(stats.requests.load(SeqCst) > 20);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_server_with_few_connections_gets_fewer() {
    let files = files();
    let tmp = tempfile::tempdir().unwrap();
    let faults = Faults {
        max_open: Some(2),
        slow: Some(Duration::from_micros(200)),
        ..Faults::default()
    };
    let (url, stats) = serve(zip::build(&files, false), faults).await;
    let f = start(&url, tmp.path(), 8, everything());
    end(&f).await.unwrap();
    assert_whole(tmp.path(), &files);
    // It said no at first, not all the way through.
    let busy = stats.busy.load(SeqCst);
    assert!((1..40).contains(&busy), "{busy} refused");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stopped_run_goes_on_with_the_files_left() {
    let files = files();
    let tmp = tempfile::tempdir().unwrap();
    let slow = Faults {
        slow: Some(Duration::from_millis(2)),
        ..Faults::default()
    };
    let (url, _) = serve(zip::build(&files, false), slow).await;
    let f = start(&url, tmp.path(), 3, everything());
    while f.done().len() < 100 {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    f.cancel();
    assert!(matches!(end(&f).await, Err(Error::Cancelled)));
    let first = f.done();
    assert!(first.len() < files.len() - 1);
    // Nothing half written: only what it says it took.
    assert_eq!(on_disk(tmp.path()).len(), first.len());

    let done: std::collections::HashSet<String> = first.iter().map(|d| d.0.clone()).collect();
    let rest = Wanted(Arc::new(move |e: &Entry| !done.contains(&e.name)));
    let f = start(&url, tmp.path(), 3, Some(rest));
    end(&f).await.unwrap();
    assert_eq!(first.len() + f.done().len(), files.len() - 1);
    assert_whole(tmp.path(), &files);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_cant_be_taken_out_is_said_and_the_rest_comes() {
    for no_ranges in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let faults = Faults {
            no_ranges,
            ..Faults::default()
        };
        // Encrypted and BZIP2 files among good ones.
        let (url, _) = serve(zip::zip("files.zip").unwrap().to_vec(), faults).await;
        let f = start(&url, &tmp.path().join("a"), 4, everything());
        end(&f).await.unwrap();
        let good: Vec<File> = zip::files()
            .into_iter()
            .filter(|f| f.flags & 1 == 0 && f.method != 12)
            .collect();
        assert_whole(&tmp.path().join("a"), &good);
        assert_eq!(
            f.skipped(),
            [
                ("secret.txt".to_owned(), Problem::Encrypted),
                ("old.bz2".to_owned(), Problem::Method(12)),
            ]
        );

        // Names that leave the folder, and files that aren't what the archive says.
        let (url, _) = serve(zip::zip("hostile.zip").unwrap().to_vec(), faults).await;
        let dir = tmp.path().join("b");
        let f = start(&url, &dir, 4, everything());
        end(&f).await.unwrap();
        let got: Vec<String> = on_disk(&dir).into_keys().collect();
        let skipped: Vec<String> = f.skipped().into_iter().map(|s| s.0).collect();
        if no_ranges {
            // The table's lies and links aren't seen; the names and the bytes' own checks are.
            assert!(skipped.contains(&"bad-crc.txt".to_owned()), "{skipped:?}");
            assert_eq!(f.left_out(), 10);
        } else {
            assert_eq!(got, ["ok.txt", "sub/inner.txt"]);
            assert_eq!(skipped, ["bad-crc.txt", "liar.txt", "short.txt"]);
            assert_eq!(f.left_out(), 11);
        }
        assert!(!got.contains(&"bad-crc.txt".to_owned()));
        // Nothing beside the two folders.
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 2);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn without_ranges_it_is_read_front_to_back() {
    let mut files = files();
    // Sizes said only after the data, as a writer to a pipe says them.
    for f in files
        .iter_mut()
        .filter(|f| f.method == 8 || f.data.is_empty())
    {
        f.flags = 8;
    }
    let tmp = tempfile::tempdir().unwrap();
    let faults = Faults {
        no_ranges: true,
        ..Faults::default()
    };
    let archive = zip::build(&files, false);
    let (url, _) = serve(archive.clone(), faults).await;
    let f = start(&url, &tmp.path().join("all"), 4, everything());
    end(&f).await.unwrap();
    assert_whole(&tmp.path().join("all"), &files);
    assert_eq!(f.snapshot().downloaded, archive.len() as u64);

    // Only some: the others are read past.
    let some = Wanted(Arc::new(|e: &Entry| e.name.starts_with("small/3/")));
    let f = start(&url, &tmp.path().join("some"), 4, Some(some));
    end(&f).await.unwrap();
    files.retain(|f| f.name.starts_with("small/3/"));
    assert_whole(&tmp.path().join("some"), &files);

    // Files picked by name still need the table (the app offers the whole archive then).
    let pick = Pick {
        files: vec!["empty.txt".into()],
        ..Pick::default()
    };
    let f = Fetch::start(
        url,
        Default::default(),
        Options::default(),
        pick,
        sink(tmp.path()),
    );
    assert!(matches!(end(&f).await, Err(Error::Zip(Problem::NoRanges))));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn without_ranges_what_has_no_end_or_breaks_off_is_an_error() {
    let faults = Faults {
        no_ranges: true,
        ..Faults::default()
    };
    let run = async |archive: Vec<u8>| -> (Result<(), Error>, Vec<String>) {
        let tmp = tempfile::tempdir().unwrap();
        let (url, _) = serve(archive, faults).await;
        let f = start(&url, tmp.path(), 4, everything());
        let out = end(&f).await;
        (out, on_disk(tmp.path()).into_keys().collect())
    };
    // Stored, its size after it: where it ends can't be told.
    let mut stored = File::new("b.txt", "no telling where this ends", 0);
    stored.flags = 8;
    let (out, got) = run(zip::build(&[File::new("a.txt", "a", 0), stored], false)).await;
    assert!(matches!(out, Err(Error::Zip(Problem::Unsized(n))) if n == "b.txt"));
    assert_eq!(got, ["a.txt"]);

    // Cut short, between files and inside one.
    let two = [File::new("a.txt", "a", 0), File::new("b.txt", "bbbb", 0)];
    let whole = zip::build(&two, false);
    for (cut, left) in [(36, 1), (73, 1), (20, 0)] {
        let (out, got) = run(whole[..cut].to_vec()).await;
        assert!(matches!(out, Err(Error::ShortBody)), "{cut}: {out:?}");
        assert_eq!(got.len(), left, "{cut}");
    }
    let (out, _) = run(noise(3, 5000)).await;
    assert!(matches!(out, Err(Error::Zip(Problem::NotZip))), "{out:?}");
}

/// GitHub's releases: their storage takes plain ranges only.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_server_that_takes_no_range_from_the_end_is_asked_plainly() {
    let files = files();
    let tmp = tempfile::tempdir().unwrap();
    let faults = Faults {
        no_suffix: true,
        ..Faults::default()
    };
    let (url, _) = serve(zip::build(&files, false), faults).await;
    let f = start(&url, tmp.path(), 4, everything());
    end(&f).await.unwrap();
    assert_whole(tmp.path(), &files);
    assert_eq!(f.snapshot().resumable, Some(true));
}

/// A sink that fails (a full disk) ends the run with its reason, whatever the others do.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_file_that_cant_be_written_stops_the_run() {
    let tmp = tempfile::tempdir().unwrap();
    let (url, _) = serve(zip::build(&files(), false), Faults::default()).await;
    let pick = Pick {
        all: everything(),
        folder: tmp.path().to_owned(),
        ..Pick::default()
    };
    let sink: Sink = Box::new(|e, r| {
        if e.name == "stored.bin" {
            return Err(std::io::Error::other("no room"));
        }
        std::io::copy(r, &mut std::io::sink())?;
        Ok(PathBuf::new())
    });
    let f = Fetch::start(url, Default::default(), Options::default(), pick, sink);
    match end(&f).await {
        Err(Error::Io(e)) => assert_eq!(e.to_string(), "no room"),
        other => panic!("{other:?}"),
    }
}
