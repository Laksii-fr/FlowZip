//! The manager against the lab server.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flowzip_labserver::{Config, LabServer, zip};
use serde_json::{Value, json};

use crate::manager::{Kind, Manager, Order, PackOrder, Press};
use crate::queues::{Mode, Queue, Then};
use crate::settings::Settings;

fn open(dir: &Path) -> Arc<Manager> {
    let rt = tokio::runtime::Handle::current();
    Arc::new(Manager::open(&dir.join("data"), dir.join("saved"), rt).unwrap())
}

fn items(m: &Manager) -> Vec<Value> {
    let v = m.view(|v| serde_json::to_value(v)).unwrap();
    v["items"].as_array().unwrap().clone()
}

/// Let `m` run until `what` holds.
async fn until(m: &Manager, what: impl Fn(&[Value]) -> bool) -> Vec<Value> {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        m.tick();
        let now = items(m);
        if what(&now) {
            return now;
        }
        assert!(Instant::now() < deadline, "{now:#?}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

fn order(s: &LabServer, path: &str, name: &str, kind: Kind) -> Order {
    Order {
        url: s.url(path).parse().unwrap(),
        name: name.into(),
        size: None,
        kind,
        category: "other".into(),
        folder: None,
        picked: None,
        offer: None,
        torrent: None,
        local: false,
        here: false,
        remove: false,
        password: None,
        quality: None,
        queue: None,
        start: None,
        then: Then::Nothing,
        rescue: false,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_zip_is_looked_into_and_extracted_whole_or_in_part() {
    let s = LabServer::start(Config::default()).await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let look = m.look(&s.url("/zip/files.zip"), None).await.unwrap();
    assert!(look.zip && look.note.is_none());
    let files = look.files.unwrap();
    assert_eq!(files.len(), 9);
    assert_eq!(files.iter().filter(|f| f.2.is_some()).count(), 2);

    m.add(order(&s, "/zip/files.zip", "files.zip", Kind::Extract))
        .unwrap();
    let mut some = order(&s, "/zip/files.zip", "files.zip", Kind::Extract);
    some.picked = Some(vec!["readme.txt".into()]);
    m.add(some).unwrap();
    let now = until(&m, |i| i.iter().all(|i| i["status"] == "done")).await;
    assert_eq!((&now[0]["files"], &now[1]["files"]), (&7.into(), &1.into()));
    assert_eq!(now[0]["skipped"].as_array().unwrap().len(), 2);
    assert!(now[1]["skipped"].as_array().unwrap().is_empty());
    let saved = tmp.path().join("saved");
    let guide = zip::files()
        .into_iter()
        .find(|f| f.name == "docs/guide.txt")
        .unwrap();
    assert_eq!(
        std::fs::read(saved.join("files/docs/guide.txt")).unwrap(),
        guide.data
    );
    let second: Vec<_> = std::fs::read_dir(saved.join("files (1)"))
        .unwrap()
        .collect();
    assert_eq!(second.len(), 1);
    // The archive itself is nowhere.
    assert_eq!(std::fs::read_dir(&saved).unwrap().count(), 2);

    // A server that can't show what is inside still lets it be extracted.
    let plain = "/zip/files.zip?no_range=1";
    let look = m.look(&s.url(plain), None).await.unwrap();
    assert!(look.zip && look.files.is_none() && look.note.is_some());
    m.add(order(&s, plain, "plain.zip", Kind::Extract)).unwrap();
    let now = until(&m, |i| i[2]["status"] == "done").await;
    assert_eq!(now[2]["files"], 7);
}

/// A server of one ZIP whose connection can be lost.
struct Shaky {
    zip: Vec<u8>,
    /// Where the part starts that isn't answered yet.
    held: usize,
    /// 0: up to `held`; 1: nobody is reached; 2: all of it.
    mode: std::sync::atomic::AtomicU8,
}

impl Shaky {
    async fn start(zip: Vec<u8>, held: usize) -> (Arc<Shaky>, url::Url) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/photos.zip", listener.local_addr().unwrap());
        let shaky = Arc::new(Shaky {
            zip,
            held,
            mode: Default::default(),
        });
        let server = shaky.clone();
        tokio::spawn(async move {
            while let Ok((to, _)) = listener.accept().await {
                let server = server.clone();
                tokio::spawn(async move {
                    let _ = server.answer(to).await;
                });
            }
        });
        (shaky, url.parse().unwrap())
    }

    /// One request, for a range.
    async fn answer(&self, mut to: tokio::net::TcpStream) -> std::io::Result<()> {
        use std::sync::atomic::Ordering::Relaxed;
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        if self.mode.load(Relaxed) == 1 {
            return Ok(());
        }
        let mut asked = Vec::new();
        while !asked.ends_with(b"\r\n\r\n") {
            asked.push(to.read_u8().await?);
        }
        let asked = String::from_utf8_lossy(&asked).to_lowercase();
        let size = self.zip.len();
        let (from, end) = match asked.split("range: bytes=").nth(1) {
            None => (0, size),
            Some(range) => {
                let (a, b) = range.lines().next().unwrap().split_once('-').unwrap();
                match (a.trim().parse::<usize>(), b.trim().parse::<usize>()) {
                    (Err(_), Ok(last)) => (size.saturating_sub(last), size),
                    (Ok(a), Ok(b)) => (a, (b + 1).min(size)),
                    (Ok(a), Err(_)) => (a, size),
                    _ => (0, size),
                }
            }
        };
        // The end, with the table, always comes: only the large file's own pieces are held.
        let table = end == size;
        while self.mode.load(Relaxed) == 0 && from >= self.held && !table {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        if self.mode.load(Relaxed) == 1 {
            return Ok(());
        }
        let head = format!(
            "HTTP/1.1 206 Partial Content\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\n\
             Content-Range: bytes {from}-{}/{size}\r\nConnection: close\r\n\r\n",
            end - from,
            end - 1
        );
        to.write_all(head.as_bytes()).await?;
        to.write_all(&self.zip[from..end]).await
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_finished_files_are_told_without_a_connection() {
    use std::sync::atomic::Ordering::Relaxed;
    let small = [
        zip::File::new("a.txt", "first", 0),
        zip::File::new("docs/b.txt", "second", 0),
    ];
    // Too large to come in one go with the others.
    let large = zip::File::new("large.bin", bytes(7, 24 << 20), 0);
    let held = zip::build(&small, false).len();
    let [a, b] = small;
    let (server, url) = Shaky::start(zip::build(&[a, b, large], false), held).await;
    let names = |m: &Manager, id| {
        let files = flowzip::ready(&m.ready_in(id).unwrap()).unwrap();
        files.into_iter().map(|f| f.0).collect::<Vec<_>>()
    };

    let s = LabServer::start(Config::default()).await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let mut settings = m.settings();
    settings.retries = 0;
    m.set(settings).unwrap();
    let mut photos = order(&s, "/", "photos.zip", Kind::Extract);
    photos.url = url;
    let id = m.add(photos).unwrap();
    until(&m, |i| i[0]["files"] == 2).await;
    // What has come of the large one isn't among them.
    assert_eq!(names(&m, id), ["a.txt", "docs/b.txt"]);

    server.mode.store(1, Relaxed);
    let now = until(&m, |i| i[0]["status"] == "failed").await;
    assert!(now[0]["error"].is_string());
    assert_eq!(now[0]["files"], 2);
    assert_eq!(names(&m, id), ["a.txt", "docs/b.txt"]);
    let there = now[0]["downloaded"].clone();

    // Neither trying again in vain nor a restart loses them.
    m.resume(id);
    let now = until(&m, |i| i[0]["status"] == "failed").await;
    assert_eq!(
        (&now[0]["files"], &now[0]["downloaded"]),
        (&2.into(), &there)
    );
    m.close();
    drop(m);
    let m = open(tmp.path());
    assert_eq!(items(&m)[0]["files"], 2);
    assert_eq!(names(&m, id), ["a.txt", "docs/b.txt"]);

    server.mode.store(2, Relaxed);
    m.resume(id);
    let now = until(&m, |i| i[0]["status"] == "done").await;
    assert_eq!(now[0]["files"], 3);
    assert_eq!(names(&m, id), ["a.txt", "docs/b.txt", "large.bin"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_is_paused_kept_between_runs_and_finished() {
    let s = LabServer::start(Config::default()).await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let path = "/gen/4M/big.bin?rate=1M";
    let id = m.add(order(&s, path, "big.bin", Kind::File)).unwrap();
    until(&m, |i| i[0]["downloaded"].as_u64().unwrap() > 200_000).await;
    m.pause(id);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let now = until(&m, |i| i[0]["status"] == "paused").await;
    let got = now[0]["downloaded"].as_u64().unwrap();
    assert!(got > 200_000 && got < 4 << 20);
    assert!(!tmp.path().join("saved/big.bin").exists());
    // Paused: it stays so, also the next time.
    drop(m);
    let m = open(tmp.path());
    m.tick();
    assert_eq!(items(&m)[0]["status"], "paused");
    m.resume(id);
    let now = until(&m, |i| i[0]["status"] == "active").await;
    assert!(now[0]["downloaded"].as_u64().unwrap() >= got);
    // Closed while it runs: the next time it goes on by itself.
    m.close();
    drop(m);
    let m = open(tmp.path());
    until(&m, |i| i[0]["status"] == "done").await;
    let saved = std::fs::read(tmp.path().join("saved/big.bin")).unwrap();
    assert_eq!(saved.len(), 4 << 20);
    assert_eq!(
        std::fs::read_dir(tmp.path().join("saved")).unwrap().count(),
        1
    );

    // Taken off the list, the file stays; an unfinished one leaves nothing.
    m.remove(id, false).await.unwrap();
    assert!(items(&m).is_empty());
    assert!(tmp.path().join("saved/big.bin").exists());
    let id = m.add(order(&s, path, "other.bin", Kind::File)).unwrap();
    until(&m, |i| i[0]["downloaded"].as_u64().unwrap() > 100_000).await;
    m.remove(id, false).await.unwrap();
    assert_eq!(
        std::fs::read_dir(tmp.path().join("saved")).unwrap().count(),
        1
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn downloads_wait_their_turn_and_failures_say_why() {
    let s = LabServer::start(Config::default()).await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let settings = Settings {
        folder: tmp.path().join("elsewhere"),
        at_once: 1,
        ..Settings::default()
    };
    m.set(settings).unwrap();
    for _ in 0..2 {
        m.add(order(&s, "/gen/2M/a.bin?rate=2M", "a.bin", Kind::File))
            .unwrap();
    }
    m.tick();
    let now = items(&m);
    assert_eq!(
        (&now[0]["status"], &now[1]["status"]),
        (&"active".into(), &"queued".into())
    );
    until(&m, |i| i.iter().all(|i| i["status"] == "done")).await;
    assert!(tmp.path().join("elsewhere/a (1).bin").exists());

    m.add(order(&s, "/zip/none.zip", "none.zip", Kind::Extract))
        .unwrap();
    let now = until(&m, |i| i[2]["status"] == "failed").await;
    assert!(now[2]["error"].as_str().unwrap().contains("404"), "{now:?}");

    for bad in ["", "sftp://a/b", "not a link", "file:///etc/passwd"] {
        assert!(m.look(bad, None).await.is_err(), "{bad}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_settings_for_saving_and_extracting_are_followed() {
    let s = LabServer::start(Config::default()).await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let (m, saved) = (open(tmp.path()), tmp.path().join("saved"));
    let look = m.look(&s.url("/gen/1K/song.mp3"), None).await.unwrap();
    assert_eq!((look.category.as_str(), look.again), ("music", false));
    let mut song = order(&s, "/gen/1K/song.mp3", "renamed.mp3", Kind::File);
    song.category = look.category;
    m.add(song.clone()).unwrap();
    until(&m, |i| i[0]["status"] == "done").await;
    assert!(saved.join("Music/renamed.mp3").exists());
    assert!(
        m.look(&s.url("/gen/1K/song.mp3"), None)
            .await
            .unwrap()
            .again
    );

    // A folder chosen once is the category's from then on; ZIPs go straight where they are saved.
    let mut settings = m.settings();
    settings.remember_folder = true;
    settings.own_folder = false;
    settings.start_now = false;
    m.set(settings).unwrap();
    let chosen = tmp.path().join("chosen");
    song.folder = Some(chosen.clone());
    let id = m.add(song).unwrap();
    assert_eq!(m.settings().folder_of("music"), chosen);
    m.tick();
    assert_eq!(items(&m)[1]["status"], "paused", "not started by itself");
    m.resume(id);
    let zip = m
        .add(order(&s, "/zip/files.zip", "files.zip", Kind::Extract))
        .unwrap();
    m.resume(zip);
    until(&m, |i| i.iter().all(|i| i["status"] == "done")).await;
    assert!(chosen.join("renamed.mp3").exists() && saved.join("readme.txt").exists());
    // Files that share their folder with others are never taken away with the download.
    m.remove(zip, true).await.unwrap();
    assert!(saved.join("readme.txt").exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_passing_failure_is_tried_again_so_many_times() {
    let s = LabServer::start(Config::default()).await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let mut settings = m.settings();
    settings.retries = 0;
    m.set(settings).unwrap();
    // Nobody listens there: refused, which may pass.
    let mut gone = order(&s, "/x", "x.bin", Kind::File);
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    gone.url = format!("http://{}/x.bin", free.local_addr().unwrap())
        .parse()
        .unwrap();
    drop(free);
    let id = m.add(gone).unwrap();
    let now = until(&m, |i| i[0]["status"] == "failed").await;
    assert_eq!(now[0]["tries"], 0);
    let mut settings = m.settings();
    settings.retries = 1;
    m.set(settings).unwrap();
    m.resume(id);
    let now = until(&m, |i| i[0]["tries"] == 1).await;
    assert_eq!(now[0]["status"], "queued");
    assert!(now[0]["error"].is_string());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_rar_and_a_7z_are_downloaded_then_extracted() {
    let tmp = tempfile::tempdir().unwrap();
    let served = tmp.path().join("served");
    std::fs::create_dir(&served).unwrap();
    let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/../flowzip/tests/fixtures");
    let rar = format!("{fixtures}/test_read_format_rar5_multiple_files_solid.rar");
    std::fs::copy(rar, served.join("four.rar")).unwrap();
    let mut w = sevenz_rust2::ArchiveWriter::create(served.join("one.7z")).unwrap();
    let entry = sevenz_rust2::ArchiveEntry::new_file("in/a.txt");
    w.push_archive_entry(entry, Some(&b"hello"[..])).unwrap();
    w.finish().unwrap();
    let s = LabServer::start(Config {
        files: Some(served),
        ..Config::default()
    })
    .await
    .unwrap();
    let (m, saved) = (open(tmp.path()), tmp.path().join("saved"));

    let look = m.look(&s.url("/files/four.rar"), None).await.unwrap();
    assert!(look.later && !look.zip);
    m.add(order(&s, "/files/four.rar", "four.rar", Kind::Extract))
        .unwrap();
    m.add(order(&s, "/files/one.7z", "one.7z", Kind::Extract))
        .unwrap();
    let now = until(&m, |i| i.iter().all(|i| i["status"] == "done")).await;
    assert_eq!((&now[0]["files"], &now[1]["files"]), (&4.into(), &1.into()));
    assert_eq!(now[0]["size"], 4 * 4096);
    assert_eq!(std::fs::read(saved.join("one/in/a.txt")).unwrap(), b"hello");
    // Only the two folders: the archives are gone, and so is whatever was beside them.
    assert_eq!(std::fs::read_dir(&saved).unwrap().count(), 2);

    // Kept when asked to; and as a plain file it is only saved.
    let mut settings = m.settings();
    settings.keep_archive = true;
    m.set(settings).unwrap();
    m.add(order(&s, "/files/four.rar", "four.rar", Kind::Extract))
        .unwrap();
    m.add(order(&s, "/files/one.7z", "one.7z", Kind::File))
        .unwrap();
    until(&m, |i| i.iter().all(|i| i["status"] == "done")).await;
    for there in ["four.rar", "four (1)/test4.bin", "one.7z"] {
        assert!(saved.join(there).exists(), "{there}");
    }
    assert!(!saved.join("one (1)").exists());

    // One that can't be extracted says so, and can be tried again.
    m.add(order(&s, "/zip/files.zip", "fake.7z", Kind::Extract))
        .unwrap();
    let now = until(&m, |i| i[4]["status"] == "failed").await;
    assert!(
        now[4]["error"].as_str().unwrap().contains("kept"),
        "{now:#?}"
    );
    assert!(saved.join("fake.7z").exists());
    m.remove(now[4]["id"].as_u64().unwrap(), false)
        .await
        .unwrap();
    assert!(saved.join("fake.7z").exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_browsers_sign_in_goes_with_its_download() {
    let s = LabServer::start(Config::default()).await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let url = s.url("/gen/64K/mine.bin?require_cookie=session%3D1");
    // Not without it: the browser keeps what FlowZip can't have.
    let mut ask = crate::browser::Ask {
        url,
        ..Default::default()
    };
    assert!(m.offer(ask.clone()).await.is_err());
    ask.cookies = Some("session=1".into());
    ask.size = Some(5);
    assert!(m.offer(ask.clone()).await.is_err(), "another file");
    ask.size = Some(64 << 10);
    let look = m.offer(ask).await.unwrap();
    m.add(m.usual(&look)).unwrap();
    let now = until(&m, |i| i[0]["status"] == "done").await;
    assert_eq!(now[0]["downloaded"], 64 << 10);
    // The cookie is nowhere on the disk.
    let kept = std::fs::read_to_string(tmp.path().join("data/downloads.json")).unwrap();
    assert!(!kept.contains("session=1") && kept.contains("mine.bin"));
}

/// Someone who has a torrent: its session, its .torrent file and what is in it.
struct Seeder {
    session: flowzip_torrent::Torrents,
    torrent: Vec<u8>,
    at: std::net::SocketAddr,
    files: Vec<(&'static str, Vec<u8>)>,
}

async fn seeder(dir: &Path, name: &str, files: Vec<(&'static str, Vec<u8>)>) -> Seeder {
    use flowzip_torrent::{Config, Phase, Torrents, librqbit};
    let data = dir.join(name);
    for (file, bytes) in &files {
        let path = data.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    let spawner = librqbit::spawn_utils::BlockingSpawner::new(2);
    let options = librqbit::CreateTorrentOptions {
        name: Some(name),
        trackers: vec![],
        piece_length: Some(64 << 10),
    };
    let made = librqbit::create_torrent(&data, options, &spawner)
        .await
        .unwrap();
    let torrent = made.as_bytes().unwrap().to_vec();
    let session = Torrents::start(Config {
        offline: true,
        dht: false,
        lsd: false,
        upnp: false,
        require_authorization: false,
        ..Config::new(dir.join("seeder"))
    })
    .await
    .unwrap();
    let hash = session
        .add(&torrent, &data, None, vec![], false)
        .await
        .unwrap();
    while session.stats(&hash).unwrap().phase != Phase::Finished {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let port = session.listen_addr().unwrap().port();
    Seeder {
        session,
        torrent,
        at: ([127, 0, 0, 1], port).into(),
        files,
    }
}

/// [`open`], with torrents from `at` alone.
fn open_lab(dir: &Path, at: std::net::SocketAddr) -> Arc<Manager> {
    let rt = tokio::runtime::Handle::current();
    let mut m = Manager::open(&dir.join("data"), dir.join("saved"), rt).unwrap();
    let mut swarm = crate::torrents::Swarm::new(&dir.join("data"));
    swarm.lab = Some(vec![at]);
    m.swarm = Arc::new(swarm);
    Arc::new(m)
}

fn bytes(seed: u64, len: usize) -> Vec<u8> {
    let mut all = vec![0; len];
    flowzip_labserver::content::fill(seed, 0, &mut all);
    all
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_torrent_is_looked_into_downloaded_and_shared() {
    let tmp = tempfile::tempdir().unwrap();
    let files = vec![
        ("readme.txt", b"hello".to_vec()),
        ("film/part one.mkv", bytes(1, 3 << 20)),
        ("film/extra.bin", bytes(2, 1 << 20)),
    ];
    let seeder = seeder(tmp.path(), "Two Films", files).await;
    let m = open_lab(tmp.path(), seeder.at);
    let saved = tmp.path().join("saved");
    // Somebody's files of that name are there already.
    std::fs::create_dir_all(saved.join("Video/Two Films")).unwrap();
    std::fs::write(saved.join("Video/Two Films/readme.txt"), "mine").unwrap();

    // From its magnet link: the file list comes from the others.
    let magnet = flowzip_torrent::magnet_link(&seeder.torrent).unwrap();
    let look = m.look(&magnet, None).await.unwrap();
    assert_eq!(
        (look.name.as_str(), look.category.as_str()),
        ("Two Films", "video")
    );
    assert_eq!(look.files.as_ref().unwrap().len(), 3);
    let mut settings = m.settings();
    settings.share_ratio = -1.0;
    m.set(settings).unwrap();
    let id = m.add(m.usual(&look)).unwrap();
    assert!(m.add(m.usual(&look)).is_err(), "twice");

    // All there, it goes on giving until it is told to stop, and counts as finished then.
    let now = until(&m, |i| i[0]["sharing"] == true).await;
    let ours = saved.join("Video").join("Two Films (1)");
    assert_eq!(now[0]["path"], ours.to_str().unwrap());
    assert_eq!(now[0]["downloaded"], now[0]["size"]);
    assert!(!m.tick().running, "sharing keeps nothing waiting");
    for (name, want) in &seeder.files {
        assert!(std::fs::read(ours.join(name)).unwrap() == *want, "{name}");
    }
    assert_eq!(
        std::fs::read(saved.join("Video/Two Films/readme.txt")).unwrap(),
        b"mine"
    );
    m.pause(id);
    let now = until(&m, |i| i[0]["status"] == "done").await;
    assert_eq!(now[0]["sharing"], false);
    m.remove(id, false).await.unwrap();
    assert!(ours.join("readme.txt").exists());
    assert!(
        !tmp.path()
            .join("data/torrents")
            .join(format!("{}.torrent", look.torrent.unwrap()))
            .exists()
    );
    seeder.session.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn some_of_a_torrent_paused_and_gone_on_with_after_a_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let files = vec![("a.bin", bytes(1, 6 << 20)), ("b.bin", bytes(2, 6 << 20))];
    let seeder = seeder(tmp.path(), "pair", files).await;
    seeder.session.set_upload_limit(Some(2 << 20));
    let file = tmp.path().join("pair.torrent");
    std::fs::write(&file, &seeder.torrent).unwrap();
    let m = open_lab(tmp.path(), seeder.at);
    let look = m.look(file.to_str().unwrap(), None).await.unwrap();
    let mut order = m.usual(&look);
    order.picked = Some(vec!["b.bin".into()]);
    order.size = Some(6 << 20);
    let id = m.add(order).unwrap();
    until(&m, |i| i[0]["downloaded"].as_u64().unwrap() > 1 << 20).await;
    m.pause(id);
    tokio::time::sleep(Duration::from_millis(600)).await;
    let now = until(&m, |i| i[0]["status"] == "paused").await;
    let got = now[0]["downloaded"].as_u64().unwrap();
    assert!(got < 6 << 20, "all there already");
    // Another run: paused it stays, then it goes on with what is there.
    let old = m.clone();
    tokio::task::spawn_blocking(move || old.close())
        .await
        .unwrap();
    drop(m);
    let m = open_lab(tmp.path(), seeder.at);
    m.tick();
    assert_eq!(items(&m)[0]["status"], "paused");
    seeder.session.set_upload_limit(None);
    m.resume(id);
    let now = until(&m, |i| i[0]["status"] == "done").await;
    assert_eq!(now[0]["size"], 6 << 20);
    let dir = std::path::PathBuf::from(now[0]["path"].as_str().unwrap());
    assert!(std::fs::read(dir.join("b.bin")).unwrap() == seeder.files[1].1);
    // Sharing is off as it comes: the session has nothing of it any more.
    assert!(!m.swarm.outdated(&m.settings()));

    // An unfinished one leaves nothing when it is taken off the list.
    m.remove(id, false).await.unwrap();
    seeder.session.set_upload_limit(Some(512 << 10));
    let look = m.look(file.to_str().unwrap(), None).await.unwrap();
    let id = m.add(m.usual(&look)).unwrap();
    let now = until(&m, |i| i[0]["downloaded"].as_u64().unwrap() > 100_000).await;
    let dir = std::path::PathBuf::from(now[0]["path"].as_str().unwrap());
    assert!(dir.exists());
    m.remove(id, false).await.unwrap();
    assert!(!dir.exists());
    seeder.session.stop().await;
}

/// Over the internet, from its own torrent: run by hand, as it needs others who share it.
///   cargo test -p flowzip-app -- --ignored --nocapture a_real_torrent
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore]
async fn a_real_torrent() {
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    // The router is left alone.
    let mut settings = m.settings();
    settings.torrent_listen = false;
    m.set(settings).unwrap();
    let url = std::env::var("FLOWZIP_TORRENT").expect("a .torrent's address or a magnet link");
    let began = Instant::now();
    let look = m.look(&url, None).await.unwrap();
    println!(
        "{} {:?} after {:.1?}",
        look.name,
        look.size,
        began.elapsed()
    );
    m.add(m.usual(&look)).unwrap();
    let mut most = 0;
    while began.elapsed() < Duration::from_secs(60) {
        m.tick();
        let i = &items(&m)[0];
        most = most.max(i["downloaded"].as_u64().unwrap());
        println!(
            "{} {} B, {} B/s, {} peers {}",
            i["status"], i["downloaded"], i["speed"], i["connections"], i["error"]
        );
        if most > 30 << 20 || i["status"] == "done" {
            break;
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    m.remove(1, false).await.unwrap();
    assert!(most > 1 << 20);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_users_own_archive_is_opened_and_stays() {
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    // One that is busy with a download all the same.
    let mut settings = m.settings();
    settings.at_once = 1;
    settings.start_now = false;
    m.set(settings).unwrap();
    let archive = tmp.path().join("Holiday Photos.7z");
    let mut w = sevenz_rust2::ArchiveWriter::create(&archive).unwrap();
    for name in ["one.txt", "in/two.txt"] {
        let entry = sevenz_rust2::ArchiveEntry::new_file(name);
        w.push_archive_entry(entry, Some(name.as_bytes())).unwrap();
    }
    w.finish().unwrap();
    let look = m.look(archive.to_str().unwrap(), None).await.unwrap();
    assert_eq!(
        (look.name.as_str(), look.local, look.locked),
        ("Holiday Photos", true, false)
    );
    let mut order = m.usual(&look);
    order.kind = Kind::Extract;
    order.picked = Some(vec!["in/two.txt".into()]);
    let id = m.add(order.clone()).unwrap();
    let now = until(&m, |i| i[0]["status"] == "done").await;
    let out = tmp.path().join("Holiday Photos");
    assert_eq!(now[0]["path"], out.to_str().unwrap());
    assert_eq!(now[0]["name"], "Holiday Photos.7z");
    assert_eq!(
        std::fs::read(out.join("in/two.txt")).unwrap(),
        b"in/two.txt"
    );
    assert!(!out.join("one.txt").exists());
    // A second time it goes beside the first, and the archive outlives its removal from the list.
    m.add(order.clone()).unwrap();
    until(&m, |i| i[1]["status"] == "done").await;
    assert!(tmp.path().join("Holiday Photos (1)/in/two.txt").exists());
    m.remove(id, false).await.unwrap();
    assert!(archive.exists() && out.exists());
    // Gone meanwhile.
    std::fs::remove_file(&archive).unwrap();
    assert!(m.add(order).is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_is_opened_from_inside_an_archive() {
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let archive = tmp.path().join("Trip.7z");
    let mut w = sevenz_rust2::ArchiveWriter::create(&archive).unwrap();
    for name in ["one.txt", "in/two.txt", "in/setup.exe"] {
        let entry = sevenz_rust2::ArchiveEntry::new_file(name);
        w.push_archive_entry(entry, Some(name.as_bytes())).unwrap();
    }
    w.finish().unwrap();
    let opened = tmp.path().join("data/opened");
    let path = m.peeks.take_out(&archive, "in/two.txt", None).unwrap();
    let path = path.unwrap();
    assert!(path.starts_with(&opened) && path.ends_with("in/two.txt"));
    assert_eq!(std::fs::read(&path).unwrap(), b"in/two.txt");
    assert!(!path.parent().unwrap().with_file_name("one.txt").exists());
    // What is changed in it would be lost.
    assert!(std::fs::write(&path, "changed").is_err());
    // Nothing of the archive's own is beside it, nor is anything run.
    assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 2);
    for bad in ["in/setup.exe", "gone.txt"] {
        assert!(m.peeks.take_out(&archive, bad, None).is_err(), "{bad}");
    }
    m.close();
    assert!(!opened.exists() && archive.exists());

    let zip = tmp.path().join("Locked.zip");
    let m = open(tmp.path());
    let order = PackOrder {
        sources: vec![archive],
        name: "Locked".into(),
        folder: tmp.path().to_owned(),
        press: Press::Normal,
        password: Some("right".into()),
        seven: false,
        split: None,
    };
    m.pack(order).unwrap();
    until(&m, |i| i[0]["status"] == "done").await;
    let peek = |p: Option<&str>| m.peeks.take_out(&zip, "Trip.7z", p.map(String::from));
    assert!(peek(None).is_err() && peek(Some("wrong")).is_err());
    let inner = peek(Some("right")).unwrap().unwrap();
    assert!(flowzip::unpack::list(&inner, None).unwrap().files.is_some());
}

/// Beside the archive, where there are files of the same names.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn files_extracted_here_replace_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let dir = tmp.path().join("my files");
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    std::fs::write(dir.join("a.txt"), "mine").unwrap();
    std::fs::write(dir.join("docs/mine.txt"), "mine").unwrap();
    let archive = dir.join("Trip.7z");
    let mut w = sevenz_rust2::ArchiveWriter::create(&archive).unwrap();
    // One has the name of the folder they are extracted into.
    for name in ["a.txt", "b.txt", "docs/new.txt", "Trip/c.txt"] {
        let entry = sevenz_rust2::ArchiveEntry::new_file(name);
        w.push_archive_entry(entry, Some(name.as_bytes())).unwrap();
    }
    w.finish().unwrap();
    assert!(m.extract(&archive, true).await.unwrap().is_some());
    let now = until(&m, |i| i[0]["status"] == "done").await;
    assert_eq!(now[0]["own"], false);
    assert_eq!(now[0]["path"], dir.to_str().unwrap());
    let read = |p: &str| std::fs::read_to_string(dir.join(p)).unwrap_or_default();
    for (path, text) in [
        ("a.txt", "mine"),
        ("docs/mine.txt", "mine"),
        ("a (1).txt", "a.txt"),
        ("b.txt", "b.txt"),
        ("docs (1)/new.txt", "docs/new.txt"),
        ("Trip/c.txt", "Trip/c.txt"),
    ] {
        assert_eq!(read(path), text, "{path}");
    }
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 7);
    // What is around them isn't its own to delete.
    m.remove(1, true).await.unwrap();
    assert!(archive.exists() && dir.join("a.txt").exists());
    // Into a folder.
    assert!(m.extract(&archive, false).await.unwrap().is_some());
    until(&m, |i| i[0]["status"] == "done").await;
    assert!(dir.join("Trip (1)/Trip/c.txt").exists());
    assert!(m.extract(&dir.join("a.txt"), true).await.is_err());
}

#[test]
fn programs_are_told_from_documents() {
    for name in ["a.EXE", "in/b.app", "c.exe. .", "d.pdf.js"] {
        assert!(crate::peek::is_program(name), "{name}");
    }
    for name in ["a.pdf", "exe", "b.exe/c.txt", "d.zip", "", "e"] {
        assert!(!crate::peek::is_program(name), "{name}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_zip_is_made_and_opened_again() {
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let dir = tmp.path().join("Trip");
    std::fs::create_dir_all(dir.join("in")).unwrap();
    std::fs::write(dir.join("in/one.txt"), "one".repeat(9000)).unwrap();
    let note = tmp.path().join("note.txt");
    std::fs::write(&note, "two").unwrap();
    let got = m.gather(vec![dir.clone()]).await.unwrap();
    assert_eq!(
        (got.name.as_str(), got.folder.as_path()),
        ("Trip", tmp.path())
    );
    let got = m.gather(vec![dir.clone(), note.clone()]).await.unwrap();
    assert_eq!(got.sources[0], (dir.clone(), true, 27_000, 1));
    let order = PackOrder {
        sources: vec![dir.clone(), note],
        name: "My trip.ZIP".into(),
        folder: got.folder,
        press: Press::Normal,
        password: Some("sesame".into()),
        seven: false,
        split: None,
    };
    let id = m.pack(order.clone()).unwrap();
    let now = until(&m, |i| i[0]["status"] == "done").await;
    let zip = tmp.path().join("My trip.zip");
    assert_eq!(now[0]["path"], zip.to_str().unwrap());
    assert_eq!(
        (&now[0]["files"], &now[0]["kind"]),
        (&json!(2), &json!("pack"))
    );
    assert_eq!(now[0]["size"], std::fs::metadata(&zip).unwrap().len());
    // Its password is nowhere in what is kept.
    let kept = std::fs::read_to_string(tmp.path().join("data/downloads.json")).unwrap();
    assert!(!kept.contains("sesame"));
    let look = m.look(zip.to_str().unwrap(), None).await.unwrap();
    assert!(look.locked);
    assert!(
        m.look(zip.to_str().unwrap(), Some("sesame".into()))
            .await
            .is_ok()
    );
    // Another of that name goes beside it, and off the list both stay.
    m.pack(order).unwrap();
    until(&m, |i| i[1]["status"] == "done").await;
    m.remove(id, false).await.unwrap();
    assert!(zip.exists() && tmp.path().join("My trip (1).zip").exists());
    assert!(dir.join("in/one.txt").exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_zip_is_never_made_without_the_password_it_was_to_have() {
    let tmp = tempfile::tempdir().unwrap();
    let big = tmp.path().join("big.bin");
    std::fs::File::create(&big)
        .unwrap()
        .set_len(4 << 30)
        .unwrap();
    let m = open(tmp.path());
    let id = m
        .pack(PackOrder {
            sources: vec![big],
            name: "secret".into(),
            folder: tmp.path().into(),
            press: Press::Normal,
            password: Some("sesame".into()),
            seven: false,
            split: None,
        })
        .unwrap();
    until(&m, |i| i[0]["downloaded"].as_u64() > Some(0)).await;
    m.pause(id);
    until(&m, |i| i[0]["status"] == "paused" && i[0]["speed"] == 0).await;
    let old = m.clone();
    tokio::task::spawn_blocking(move || old.close())
        .await
        .unwrap();
    drop(m);
    let m = open(tmp.path());
    m.resume(id);
    let now = until(&m, |i| i[0]["status"] == "failed").await;
    assert!(now[0]["error"].as_str().unwrap().contains("password"));
    assert!(!tmp.path().join("secret.zip").exists());
}

/// Over the internet, with the real tools, fetched into FLOWZIP_TOOLS (kept for the next time):
///   FLOWZIP_VIDEO=<a page> FLOWZIP_TOOLS=<a folder> cargo test -p flowzip-app -- --ignored --nocapture a_real_video
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore]
async fn a_real_video() {
    let dir = std::path::PathBuf::from(std::env::var("FLOWZIP_TOOLS").expect("a folder"));
    let page = std::env::var("FLOWZIP_VIDEO").expect("a page with a video");
    let m = open(&dir);
    let began = Instant::now();
    if !m.videos.tools().ready {
        let why = m.look(&page, None).await.unwrap_err().to_string();
        assert_eq!(why, crate::videos::NO_TOOLS);
        m.get_tools().await.unwrap();
        assert!(m.videos.tools().ready);
        println!("tools after {:.1?}", began.elapsed());
    }
    let began = Instant::now();
    let look = m.look(&page, None).await.unwrap();
    println!("{} after {:.1?}", look.name, began.elapsed());
    let qualities = look.video.clone().unwrap();
    for q in &qualities {
        println!("  {:32} .{:4} {:?} {}", q.label, q.ext, q.size, q.selector);
    }
    // The smallest picture.
    let small = qualities
        .iter()
        .filter(|q| q.ext == "mp4" && q.size.is_some());
    let small = small.min_by_key(|q| q.size).unwrap_or(&qualities[0]);
    let mut order = m.usual(&look);
    order.quality = Some(small.clone());
    order.size = small.size;
    let id = m.add(order).unwrap();
    let began = Instant::now();
    let streams = crate::stream::Streams::default();
    let mut played = None;
    loop {
        m.tick();
        let i = items(&m).into_iter().find(|i| i["id"] == id).unwrap();
        println!(
            "{} {} of {} {} {}",
            i["status"], i["downloaded"], i["size"], i["doing"], i["error"]
        );
        // Played from when it can be, to its end.
        if played.is_none() && i["early"] == true {
            let (url, sound) = streams.url(&m, id).await.unwrap();
            println!("plays, its sound beside it: {}", sound.is_some());
            let all = url.clone();
            let picture = tokio::spawn(async move { reqwest::get(all).await?.bytes().await });
            played = Some((url, sound, picture));
        }
        if i["status"] == "done" || i["status"] == "failed" {
            assert_eq!(i["status"], "done");
            println!("{} after {:.1?}", i["path"], began.elapsed());
            break;
        }
        assert!(began.elapsed() < Duration::from_secs(180));
        tokio::time::sleep(Duration::from_millis(700)).await;
    }
    // Its picture and sound were joined and removed; whoever plays them still has them.
    let (url, sound, picture) = played.expect("it could be played before it was done");
    let picture = picture.await.unwrap().unwrap();
    println!("{} bytes of picture", picture.len());
    let again = async |url| reqwest::get(url).await.unwrap().bytes().await.unwrap();
    assert!(picture.len() > 10_000 && again(url).await == picture);
    if let Some(sound) = sound {
        assert!(again(sound.clone()).await.len() > 1000);
        streams.forget().await;
        assert_eq!(part(&sound, 0, "").await.0, 404);
    }
}

/// How many of `now` run.
fn running(now: &[Value]) -> usize {
    now.iter().filter(|i| i["status"] == "active").count()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_queue_goes_one_by_one_or_all_at_once_beside_the_others() {
    let s = LabServer::start(Config::default()).await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let mut settings = m.settings();
    settings.at_once = 1;
    m.set(settings).unwrap();
    let one = m.queue_add(" Tonight ", Mode::One).unwrap();
    let all = m.queue_add("Music", Mode::All).unwrap();
    for bad in ["", "tonight"] {
        assert!(m.queue_add(bad, Mode::One).is_err(), "{bad}");
    }
    assert!(m.queue_run(one, true).is_err(), "there is nothing in it");
    let add = |name: &str, queue: Option<u64>, start| {
        let mut o = order(&s, "/gen/2M/a.bin?rate=1M", name, Kind::File);
        (o.queue, o.start) = (queue, start);
        m.add(o).unwrap()
    };
    let first = add("a.bin", Some(one), None);
    for name in ["b.bin", "c.bin"] {
        add(name, Some(one), Some(false));
    }
    assert!(
        m.add(Order {
            queue: Some(99),
            ..order(&s, "/x", "x", Kind::File)
        })
        .is_err()
    );

    // Until it is started, nothing of it is, nor is it waited for.
    let tick = m.tick();
    assert!(!tick.busy && running(&items(&m)) == 0);
    m.queue_run(one, true).unwrap();
    m.tick();
    let now = items(&m);
    assert_eq!((running(&now), &now[0]["status"]), (1, &"active".into()));

    // Another queue, and what is in none, have turns of their own.
    for name in ["d.bin", "e.bin", "f.bin"] {
        add(name, Some(all), Some(true));
    }
    add("g.bin", None, Some(true));
    m.tick();
    let now = items(&m);
    assert_eq!(running(&now), 5, "{now:#?}");
    assert_eq!(running(&now[..3]), 1);

    // Stopped, it keeps its place; one may go on without it.
    m.queue_run(one, false).unwrap();
    let now = until(&m, |i| running(&i[..3]) == 0).await;
    assert!(now[..3].iter().all(|i| i["status"] == "queued"));
    m.resume(first);
    until(&m, |i| i[0]["status"] == "done").await;
    assert_eq!(running(&items(&m)[1..3]), 0);

    m.queue_run(one, true).unwrap();
    let most = std::cell::Cell::new(0);
    until(&m, |i| {
        most.set(most.get().max(running(&i[..3])));
        i.iter().all(|i| i["status"] == "done")
    })
    .await;
    assert_eq!(most.get(), 1);
    m.tick();
    let v = m.view(|v| serde_json::to_value(v)).unwrap();
    let queues: Vec<Queue> = serde_json::from_value(v["queues"].clone()).unwrap();
    assert!(queues.iter().all(|q| !q.running), "they came to their end");

    // Deleted, it leaves its downloads, and what waited in it doesn't start by that.
    let last = add("h.bin", Some(one), None);
    m.queue_remove(one);
    m.tick();
    let now = items(&m);
    let last = now.iter().find(|i| i["id"] == last).unwrap();
    assert_eq!(
        (&last["status"], &last["queue"]),
        (&"paused".into(), &Value::Null)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_comes_after_waits_for_the_others_and_can_be_stopped() {
    let s = LabServer::start(Config::default()).await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let add = |path: &str, name: &str, queue, then| {
        let mut o = order(&s, path, name, Kind::File);
        (o.queue, o.start, o.then) = (queue, Some(true), then);
        m.add(o).unwrap()
    };
    // What each tick says until `until` holds, put together.
    let watch = async |until: &dyn Fn(&[Value], &crate::manager::Tick) -> bool| {
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut open = Vec::new();
        loop {
            let tick = m.tick();
            open.extend(tick.open.iter().cloned());
            let now = items(&m);
            if until(&now, &tick) {
                return (now, tick, open);
            }
            assert!(Instant::now() < deadline, "{now:#?}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };

    add("/gen/20K/a.bin", "a.bin", None, Then::Folder);
    add("/gen/20K/b.bin", "b.bin", None, Then::Shutdown);
    add("/gen/4M/c.bin?rate=512K", "c.bin", None, Then::Nothing);
    let (_, tick, open) = watch(&|i, _| i[..2].iter().all(|i| i["status"] == "done")).await;
    assert_eq!(open, [(tmp.path().join("saved/a.bin"), true)]);
    assert!(!tick.asks, "another is still downloading");
    let (_, tick, _) = watch(&|_, t| t.asks).await;
    assert_eq!(tick.then, Then::Nothing, "the user is asked first");
    let power = || m.view(|v| serde_json::to_value(v)).unwrap()["power"].clone();
    assert_eq!(power()[0], "shutdown");

    // Not when something else is downloaded meanwhile, nor when the user says no.
    let queue = m.queue_add("Tonight", Mode::One).unwrap();
    let mut q: Queue = {
        let v = m.view(|v| serde_json::to_value(v)).unwrap();
        serde_json::from_value(v["queues"][0].clone()).unwrap()
    };
    q.then = Then::Sleep;
    m.queue_set(&q).unwrap();
    add("/gen/20K/d.bin", "d.bin", Some(queue), Then::Nothing);
    assert!(!m.tick().asks);
    watch(&|_, t| t.asks).await;
    assert_eq!(power()[0], "sleep");
    m.power(false);
    let tick = m.tick();
    assert!(!tick.asks && tick.then == Then::Nothing && !tick.busy);

    // At once, when that is said; and closing FlowZip needs no question.
    add("/gen/20K/e.bin", "e.bin", None, Then::Restart);
    watch(&|_, t| t.asks).await;
    m.power(true);
    assert_eq!(m.tick().then, Then::Restart);
    assert_eq!(m.tick().then, Then::Nothing, "only once");
    add("/gen/20K/f.bin", "f.bin", None, Then::Quit);
    watch(&|_, t| t.then == Then::Quit).await;
}

/// Bytes `from..=to` of what is at `url`, asked for as a player does; the status with them.
async fn part(url: &url::Url, from: u64, to: &str) -> (u16, Vec<u8>) {
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let asked = client.get(url.clone());
    let answer = asked.header("range", format!("bytes={from}-{to}")).send();
    let answer = answer.await.unwrap();
    let status = answer.status().as_u16();
    (status, answer.bytes().await.unwrap().to_vec())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_film_is_played_while_it_downloads() {
    const SIZE: usize = 48 << 20;
    let s = LabServer::start(Config::default()).await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let streams = crate::stream::Streams::default();
    let path = "/gen/48M/film.mkv?seed=5&link_rate=6M";
    let id = m.add(order(&s, path, "film.mkv", Kind::File)).unwrap();
    until(&m, |i| i[0]["downloaded"].as_u64() > Some(0)).await;
    let want = bytes(5, SIZE);
    let (url, sound) = streams.url(&m, id).await.unwrap();
    assert!(sound.is_none());
    assert!(url.path().ends_with("/film.mkv"));

    // Its last bytes, where an MP4 may have its index, come long before the rest.
    let began = Instant::now();
    let (status, tail) = part(&url, SIZE as u64 - 70_000, "").await;
    assert_eq!(status, 206);
    assert!(tail == want[SIZE - 70_000..]);
    // Then from the middle, and from the start again.
    for from in [30usize << 20, 0] {
        let to = from + (1 << 20);
        let (_, some) = part(&url, from as u64, &to.to_string()).await;
        assert!(some == want[from..=to]);
    }
    m.tick();
    let now = items(&m);
    let got = now[0]["downloaded"].as_u64().unwrap();
    assert_eq!(now[0]["status"], "active", "{:?}", began.elapsed());
    assert!(got < SIZE as u64 * 3 / 4, "{got} bytes came first");

    // Paused, the player waits, and goes on when the download does, to the file's end.
    let whole = tokio::spawn({
        let url = url.clone();
        async move { part(&url, 0, "").await.1 }
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    m.pause(id);
    until(&m, |i| i[0]["status"] == "paused").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!whole.is_finished());
    assert!(streams.url(&m, id).await.is_err());
    m.resume(id);
    until(&m, |i| i[0]["status"] == "done").await;
    assert!(whole.await.unwrap() == want);
    assert!(std::fs::read(tmp.path().join("saved/film.mkv")).unwrap() == want);
    // Also once it has its name.
    assert!(part(&url, 5, "9").await.1 == want[5..=9]);

    // Nothing else is given, and nothing once it is off the list.
    let mut other = url.clone();
    other.set_path(&url.path().replacen('/', "/0", 1));
    assert_eq!(part(&other, 0, "").await.0, 404);
    assert_eq!(part(&url, SIZE as u64, "").await.0, 416);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_torrents_film_is_played_while_it_downloads() {
    let tmp = tempfile::tempdir().unwrap();
    let film = bytes(1, 12 << 20);
    let files = vec![
        ("sample.mkv", bytes(2, 1 << 20)),
        ("the film.mkv", film.clone()),
    ];
    let seeder = seeder(tmp.path(), "Films", files).await;
    let m = open_lab(tmp.path(), seeder.at);
    let mut settings = m.settings();
    settings.limit = 2048;
    m.set(settings).unwrap();
    let file = tmp.path().join("films.torrent");
    std::fs::write(&file, &seeder.torrent).unwrap();
    let look = m.look_at_file(&file).await.unwrap();
    let id = m.add(m.usual(&look)).unwrap();
    until(&m, |i| i[0]["downloaded"].as_u64() > Some(0)).await;
    let streams = crate::stream::Streams::default();
    let (url, sound) = streams.url(&m, id).await.unwrap();
    assert!(sound.is_none());
    assert!(url.path().ends_with("/the%20film.mkv"), "{url}");
    let from = film.len() - 200_000;
    assert!(part(&url, from as u64, "").await.1 == film[from..]);
    m.tick();
    assert_eq!(items(&m)[0]["status"], "active");
    assert_eq!(items(&m)[0]["sharing"], false, "its end came first");
    let mut settings = m.settings();
    settings.limit = 0;
    m.set(settings).unwrap();
    let whole = part(&url, 0, "");
    // It is only shared for a moment, as the settings have it.
    let done = until(&m, |i| i[0]["sharing"] == true || i[0]["status"] == "done");
    let (whole, _) = tokio::join!(whole, done);
    assert!(whole.1 == film);
    seeder.session.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_torrent_is_set_to_what_the_user_wants_while_it_runs() {
    let tmp = tempfile::tempdir().unwrap();
    let files = vec![
        ("a.bin", bytes(1, 4 << 20)),
        ("b.bin", bytes(2, 4 << 20)),
        ("c.bin", bytes(3, 4 << 20)),
    ];
    let seeder = seeder(tmp.path(), "Three", files).await;
    let m = open_lab(tmp.path(), seeder.at);
    let file = tmp.path().join("three.torrent");
    std::fs::write(&file, &seeder.torrent).unwrap();
    let look = m.look_at_file(&file).await.unwrap();
    let id = m.add(m.usual(&look)).unwrap();
    let tune = crate::torrents::Tune {
        limit: 600,
        up: 50,
        levels: vec![0, 0, 2],
        in_order: false,
    };
    m.tune(id, tune.clone()).await;
    until(&m, |i| i[0]["downloaded"].as_u64() > Some(1 << 20)).await;
    let d = m.details(id).await.unwrap();
    let t = &d["torrent"];
    assert_eq!(d["tune"]["limit"], 600);
    assert_eq!(t["files"].as_array().unwrap().len(), 3);
    let there = |n: usize| t["files"][n][3].as_u64().unwrap();
    assert!(there(2) > there(0) + there(1), "the one wanted first: {t}");
    assert!(t["magnet"].as_str().unwrap().starts_with("magnet:?"));

    // Two of them are no longer wanted, and it is soon done.
    m.pick(id, vec!["c.bin".into()]).await.unwrap();
    assert!(m.pick(id, vec!["nothing".into()]).await.is_err());
    m.tune(id, Default::default()).await;
    let now = until(&m, |i| i[0]["status"] == "done").await;
    assert_eq!(now[0]["size"], 4 << 20);
    assert!(std::fs::read(tmp.path().join("saved/Three/c.bin")).unwrap() == seeder.files[2].1);

    // A tracker is added once, and nonsense isn't.
    let ask = |text: &'static str| m.about_torrent(id, "ask", text);
    assert_eq!(ask("udp://tracker.example:1337/announce").await.unwrap(), 1);
    assert_eq!(ask("udp://tracker.example:1337/announce").await.unwrap(), 0);
    assert!(ask("hello").await.is_err());
    let d = m.details(id).await.unwrap();
    let trackers = d["torrent"]["trackers"].as_array().unwrap();
    assert_eq!(trackers.len(), 1);
    seeder.session.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_users_own_files_are_made_a_torrent_and_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let mine = tmp.path().join("My Photos");
    std::fs::create_dir(&mine).unwrap();
    for n in 0..3u8 {
        std::fs::write(mine.join(format!("{n}.jpg")), bytes(n.into(), 300_000)).unwrap();
    }
    let m = open_lab(tmp.path(), ([127, 0, 0, 1], 1).into());
    let made = m
        .make_torrent(&mine, "udp://tracker.example:1337")
        .await
        .unwrap();
    assert_eq!(made, tmp.path().join("My Photos.torrent"));
    assert_eq!(
        flowzip_torrent::files_from_bytes(&std::fs::read(&made).unwrap())
            .unwrap()
            .len(),
        3
    );
    let now = until(&m, |i| i[0]["sharing"] == true).await;
    let id = now[0]["id"].as_u64().unwrap();
    // Off the list with "files": they are the user's, and stay.
    m.remove(id, true).await.unwrap();
    for n in 0..3u8 {
        assert!(std::fs::read(mine.join(format!("{n}.jpg"))).unwrap() == bytes(n.into(), 300_000));
    }
    assert!(
        m.make_torrent(&tmp.path().join("nothing"), "")
            .await
            .is_err()
    );
}

#[test]
fn hours_go_past_midnight() {
    use crate::settings::Hours;
    let days = [true, false, false, false, false, false, false];
    let night = Hours {
        from: 22 * 60,
        to: 6 * 60,
        days,
    };
    assert!(night.has(0, 23 * 60) && night.has(1, 60), "Monday's night");
    assert!(!night.has(0, 60) && !night.has(1, 23 * 60) && !night.has(0, 12 * 60));
    let noon = Hours {
        from: 600,
        to: 720,
        days,
    };
    assert!(noon.has(0, 600) && !noon.has(0, 720) && !noon.has(6, 650));
}

/// Files served as they are, by their path.
async fn site(
    pages: Vec<(&'static str, &'static str, String)>,
) -> (
    String,
    Arc<std::sync::Mutex<Vec<(&'static str, &'static str, String)>>>,
) {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    let pages = Arc::new(std::sync::Mutex::new(pages));
    let all = pages.clone();
    tokio::spawn(async move {
        while let Ok((mut to, _)) = listener.accept().await {
            let mut buf = [0; 4096];
            let n = to.read(&mut buf).await.unwrap_or(0);
            let asked = String::from_utf8_lossy(&buf[..n]).into_owned();
            let path = asked.split(' ').nth(1).unwrap_or("").to_owned();
            let page = all.lock().unwrap().iter().find(|p| p.0 == path).cloned();
            let answer = match page {
                Some((_, kind, body)) => format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    if asked.starts_with("HEAD") { "" } else { &body }
                ),
                None => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    .into(),
            };
            let _ = to.write_all(answer.as_bytes()).await;
        }
    });
    (at, pages)
}

fn feed_of(at: &str, names: &[&str]) -> String {
    let items: String = names
        .iter()
        .rev()
        .map(|n| {
            format!("<item><title>{n}</title><guid>{n}</guid><link>{at}/{n}.txt</link></item>")
        })
        .collect();
    format!("<rss version=\"2.0\"><channel><title>Notes</title>{items}</channel></rss>")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_is_new_in_a_feed_is_downloaded() {
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let (at, pages) = site(vec![
        ("/two-news.txt", "text/plain", "second".into()),
        ("/three-other.txt", "text/plain", "third".into()),
    ])
    .await;
    pages
        .lock()
        .unwrap()
        .push(("/feed", "application/rss+xml", feed_of(&at, &["one-news"])));
    let feeds = crate::feeds::Feeds::open(tmp.path());
    let url = format!("{at}/feed");
    let (feed, entries) = feeds.add(&url, &m.net()).await.unwrap();
    assert_eq!((feed.name.as_str(), entries.len()), ("Notes", 1));
    assert!(feeds.add(&url, &m.net()).await.is_err(), "twice");
    let mut feed = feed;
    feed.with = "news".into();
    feeds.set(feed);
    assert_eq!(feeds.look(&m, true).await, 0, "what was there is old");
    pages.lock().unwrap().last_mut().unwrap().2 =
        feed_of(&at, &["one-news", "two-news", "three-other"]);
    assert_eq!(feeds.look(&m, true).await, 1);
    assert_eq!(feeds.look(&m, true).await, 0, "and once");
    until(&m, |i| i.len() == 1 && i[0]["status"] == "done").await;
    // It is remembered.
    let feeds = crate::feeds::Feeds::open(tmp.path());
    assert_eq!(
        (feeds.all()[0].got, feeds.all()[0].last.as_deref()),
        (1, Some("two-news"))
    );
    assert_eq!(feeds.look(&m, true).await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_queue_goes_by_the_clock() {
    let s = LabServer::start(Config::default()).await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let id = m.queue_add("Night", Mode::One).unwrap();
    let mut o = order(&s, "/gen/20M/a.bin?rate=2M", "a.bin", Kind::File);
    o.queue = Some(id);
    m.add(o).unwrap();
    // One the user paused in it stays paused.
    let mut o = order(&s, "/gen/1M/b.bin", "b.bin", Kind::File);
    o.queue = Some(id);
    let paused = m.add(o).unwrap();
    m.pause(paused);
    let (day, minute) = crate::settings::clock();
    let queue = |hours| Queue {
        id,
        name: "Night".into(),
        mode: Mode::One,
        running: false,
        then: Then::Nothing,
        hours,
    };
    let runs =
        |m: &Manager| m.view(|v| serde_json::to_value(v)).unwrap()["queues"][0]["running"] == true;
    let mut days = [false; 7];
    (days[day], days[(day + 6) % 7]) = (true, true);
    // Hours that aren't now, though today.
    let hours = |from: u32| crate::settings::Hours {
        from: from % 1440,
        to: (from + 30) % 1440,
        days,
    };
    m.queue_set(&queue(Some(hours(minute + 120)))).unwrap();
    m.tick();
    assert!(!runs(&m));
    m.queue_set(&queue(Some(hours(minute + 1440 - 10))))
        .unwrap();
    until(&m, |i| i[0]["status"] == "active").await;
    assert!(runs(&m));
    assert_eq!(items(&m)[1]["status"], "paused");
    // Stopped by hand it stays so, though these are its hours.
    m.queue_run(id, false).unwrap();
    until(&m, |i| i[0]["status"] == "queued").await;
    m.tick();
    assert!(!runs(&m));
    m.queue_run(id, true).unwrap();
    until(&m, |i| i[0]["status"] == "active").await;
    m.queue_set(&queue(Some(hours(minute + 120)))).unwrap();
    until(&m, |i| i[0]["status"] == "queued").await;
    assert!(!runs(&m), "it is over");

    // The speed limit too.
    let mut settings = m.settings();
    settings.limit = 100;
    settings.quiet = crate::settings::Quiet {
        on: true,
        hours: hours(minute + 1440 - 10),
        limit: 7,
    };
    assert_eq!(settings.limit_now(), 7);
    settings.quiet.hours = hours(minute + 120);
    assert_eq!(settings.limit_now(), 100);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_download_has_a_limit_of_its_own() {
    let s = LabServer::start(Config::default()).await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let id = m
        .add(order(&s, "/gen/6M/a.bin?seed=1", "a.bin", Kind::File))
        .unwrap();
    m.tune(
        id,
        crate::torrents::Tune {
            limit: 300,
            ..Default::default()
        },
    )
    .await;
    until(&m, |i| i[0]["downloaded"].as_u64() > Some(0)).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    m.tick();
    let got = items(&m)[0]["downloaded"].as_u64().unwrap();
    assert!(got < 3 << 20, "{got}");
    let d = m.details(id).await.unwrap();
    assert!(
        !d["connections"].as_array().unwrap().is_empty()
            && !d["events"].as_array().unwrap().is_empty()
    );
    m.tune(id, Default::default()).await;
    until(&m, |i| i[0]["status"] == "done").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_page_without_a_video_has_its_files_offered() {
    if flowzip_tools_there() {
        let tmp = tempfile::tempdir().unwrap();
        let m = open(tmp.path());
        let (at, _pages) = site(vec![
            ("/files/", "text/html", "<html><body><a href='a%20b.zip'>one</a> <a href='/x.PDF?y=1'>two</a> <a href='about.html'>no</a> <a href='/'>no</a> <a href='magnet:?xt=urn:btih:c9e15763f722f23e98a29decdfae341b98d53056&dn=Cosmos'>three</a></body></html>".into()),
        ]).await;
        let look = m.look(&format!("{at}/files/"), None).await.unwrap();
        let names: Vec<_> = look.many.unwrap().into_iter().map(|m| m.0).collect();
        assert_eq!(names, ["a b.zip", "x.PDF", "Cosmos"]);
        assert!(look.video.is_none());
        // Not one of them by itself.
        assert_eq!(m.add_all(&[format!("{at}/files/")], None).await, 1);
    }
}

/// Whether this computer has what looks for videos: else a page is only offered that.
fn flowzip_tools_there() -> bool {
    let has = |name: &str| {
        std::env::var_os("PATH")
            .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file()))
    };
    has("yt-dlp") && has("ffmpeg")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn archives_are_made_changed_tested_and_rescued() {
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let dir = tmp.path().join("mine");
    std::fs::create_dir(&dir).unwrap();
    for n in 1..5u8 {
        std::fs::write(dir.join(format!("{n}.bin")), bytes(n.into(), 700_000)).unwrap();
    }
    let order = |seven, split| PackOrder {
        sources: vec![dir.clone()],
        name: "Mine".into(),
        folder: tmp.path().into(),
        press: Press::Fast,
        password: None,
        seven,
        split,
    };
    // In parts, which are its size together and go together.
    let id = m.pack(order(true, Some(1))).unwrap();
    let now = until(&m, |i| i[0]["status"] == "done").await;
    let first = tmp.path().join("Mine.7z.001");
    assert_eq!(now[0]["path"], first.to_str().unwrap());
    assert!(
        now[0]["size"].as_u64().unwrap() > 2_700_000 && tmp.path().join("Mine.7z.003").exists()
    );
    let look = m.look(first.to_str().unwrap(), None).await.unwrap();
    assert_eq!(look.files.unwrap().len(), 4);
    assert_eq!(m.whole(id), Some(first));

    m.pack(order(false, None)).unwrap();
    until(&m, |i| i[1]["status"] == "done").await;
    let zip = tmp.path().join("Mine.zip");
    m.change_zip(zip.clone(), vec!["mine/1.bin".into()], vec![], None)
        .unwrap();
    let now = until(&m, |i| i[2]["status"] == "done").await;
    assert_eq!(
        (&now[2]["own"], &now[2]["files"]),
        (&false.into(), &3.into())
    );
    assert!(m.change_zip(zip.clone(), vec![], vec![], None).is_err());

    // Cut off in its last file.
    let whole = std::fs::read(&zip).unwrap();
    std::fs::write(&zip, &whole[..whole.len() - 300_000]).unwrap();
    m.rescue(&zip).unwrap();
    let now = until(&m, |i| i[3]["status"] == "done").await;
    assert_eq!(
        (
            &now[3]["files"],
            now[3]["skipped"].as_array().unwrap().len()
        ),
        (&2.into(), 1)
    );
    let out = std::path::PathBuf::from(now[3]["path"].as_str().unwrap());
    assert!(out.ends_with("Mine (rescued)"));
    assert!(std::fs::read(out.join("mine/2.bin")).unwrap() == bytes(2, 700_000));
    assert!(zip.exists(), "the damaged one stays");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_phone_sees_the_list_and_adds_to_it() {
    let s = LabServer::start(Config::default()).await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let remote = crate::remote::Remote::default();
    remote.follow(&m).await.unwrap();
    assert!(remote.address().is_none(), "off unless it is turned on");
    let mut settings = m.settings();
    settings.remote = Some("secret".into());
    m.set(settings.clone()).unwrap();
    remote.follow(&m).await.unwrap();
    let (url, svg) = remote.address().unwrap();
    assert!(url.ends_with("/secret/") && svg.contains("<svg"));
    let port = url
        .rsplit_once(':')
        .unwrap()
        .1
        .split('/')
        .next()
        .unwrap()
        .to_owned();
    let at = format!("http://127.0.0.1:{port}/secret/");
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let get = async |url: String| client.get(url).send().await.unwrap();
    assert!(
        get(at.clone())
            .await
            .text()
            .await
            .unwrap()
            .contains("<title>FlowZip</title>")
    );
    for wrong in ["", "secre/", "secret/list/../x", "wrong/list"] {
        assert_eq!(
            get(format!("http://127.0.0.1:{port}/{wrong}"))
                .await
                .status(),
            404,
            "{wrong}"
        );
    }
    let ask = async |body: Value, own: bool| {
        let mut asked = client.post(format!("{at}do")).body(body.to_string());
        if own {
            asked = asked.header("x-flowzip", "1");
        }
        asked.send().await.unwrap()
    };
    let link = json!({ "what": "add", "link": s.url("/gen/8M/a.bin?rate=1M") });
    assert_eq!(
        ask(link.clone(), false).await.status(),
        404,
        "not from another site"
    );
    let said = async |body| ask(body, true).await.json::<Value>().await.unwrap();
    assert_eq!(said(link).await["ok"], true);
    assert_eq!(
        said(json!({ "what": "add", "link": "/etc/passwd" })).await["ok"],
        false
    );
    assert_eq!(
        said(json!({ "what": "remove", "id": 1 })).await["ok"],
        false
    );
    until(&m, |i| i[0]["status"] == "active").await;
    let list: Value = get(format!("{at}list")).await.json().await.unwrap();
    assert_eq!(list["items"][0]["name"], "a.bin");
    said(json!({ "what": "pause", "id": list["items"][0]["id"] })).await;
    until(&m, |i| i[0]["status"] == "paused").await;
    settings.remote = None;
    m.set(settings).unwrap();
    remote.follow(&m).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(client.get(&at).send().await.is_err(), "it is gone");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn archives_that_come_into_a_folder_are_extracted() {
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let dir = tmp.path().join("in");
    std::fs::create_dir(&dir).unwrap();
    let made = |name: &str| {
        let mut zip = Vec::new();
        for f in zip::files().iter().filter(|f| f.name == "readme.txt") {
            zip = zip::build(std::slice::from_ref(f), false);
        }
        std::fs::write(dir.join(name), zip).unwrap();
    };
    made("old.zip");
    let mut settings = m.settings();
    settings.watch = Some(dir.clone());
    m.set(settings).unwrap();
    let watch = tokio::spawn(crate::tidy::watch(m.clone()));
    tokio::time::sleep(Duration::from_secs(5)).await;
    made("new.zip");
    std::fs::write(dir.join("half.zip"), "PK").unwrap();
    let now = until(&m, |i| i.first().is_some_and(|i| i["status"] == "done")).await;
    assert!(dir.join("new/readme.txt").exists());
    assert!(!dir.join("old").exists() && now.len() == 1);
    watch.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_users_own_files_are_never_changed_for_a_torrent_of_them() {
    let tmp = tempfile::tempdir().unwrap();
    let mine = tmp.path().join("Notes");
    std::fs::create_dir(&mine).unwrap();
    let file = mine.join("diary.txt");
    std::fs::write(&file, bytes(1, 200_000)).unwrap();
    let nobody = ([127, 0, 0, 1], 1).into();
    let m = open_lab(tmp.path(), nobody);
    m.make_torrent(&mine, "").await.unwrap();
    let id = until(&m, |i| i[0]["sharing"] == true).await[0]["id"]
        .as_u64()
        .unwrap();
    // FlowZip ends without a word, and the user writes on.
    let mut longer = bytes(1, 200_000);
    longer.extend_from_slice(b"another day");
    std::fs::write(&file, &longer).unwrap();
    assert!(m.about_torrent(id, "check", "").await.is_err());
    m.swarm.stop().await;
    drop(m);
    let m = open_lab(tmp.path(), nobody);
    let now = until(&m, |i| i[0]["status"] == "failed").await;
    assert!(
        now[0]["error"].as_str().unwrap().contains("changed"),
        "{now:#?}"
    );
    assert!(std::fs::read(&file).unwrap() == longer);
    m.remove(id, true).await.unwrap();
    assert!(std::fs::read(&file).unwrap() == longer);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_zip_is_changed_by_one_at_a_time_and_stays_locked() {
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let (a, b) = (tmp.path().join("a.bin"), tmp.path().join("b.bin"));
    std::fs::write(&a, bytes(1, 300_000)).unwrap();
    std::fs::write(&b, bytes(2, 300_000)).unwrap();
    let pack = PackOrder {
        sources: vec![a],
        name: "z".into(),
        folder: tmp.path().into(),
        press: Press::Fast,
        password: Some("sesame".into()),
        seven: false,
        split: None,
    };
    m.pack(pack).unwrap();
    until(&m, |i| i[0]["status"] == "done").await;
    let zip = tmp.path().join("z.zip");
    let change =
        |m: &Manager| m.change_zip(zip.clone(), vec![], vec![b.clone()], Some("sesame".into()));
    let id = change(&m).unwrap();
    assert!(change(&m).is_err(), "two at once");
    // Without its password, which isn't kept, nothing goes in unlocked.
    m.pause(id);
    m.tick();
    drop(m);
    let m = open(tmp.path());
    m.resume(id);
    let now = until(&m, |i| i[1]["status"] == "failed").await;
    assert!(now[1]["error"].as_str().unwrap().contains("password"));
    assert_eq!(
        flowzip::unpack::list(&zip, Some("sesame"))
            .unwrap()
            .files
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_on_an_ftp_server_is_downloaded() {
    use flowzip_labserver::ftp::{FtpConfig, FtpServer};
    let s = FtpServer::start(([127, 0, 0, 1], 0).into(), FtpConfig::default())
        .await
        .unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let look = m.look(&s.url("/gen/2M/s3/a.bin"), None).await.unwrap();
    assert_eq!((look.name.as_str(), look.size), ("a.bin", Some(2 << 20)));
    m.add(m.usual(&look)).unwrap();
    let now = until(&m, |i| {
        i[0]["status"] == "done" || i[0]["status"] == "failed"
    })
    .await;
    assert_eq!(now[0]["status"], "done", "{now:#?}");
    let path = now[0]["path"].as_str().unwrap();
    assert_eq!(std::fs::metadata(path).unwrap().len(), 2 << 20);
}
