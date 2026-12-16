//! The manager against the lab server.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mdm_labserver::{Config, LabServer, zip};
use serde_json::{Value, json};

use crate::manager::{Kind, Manager, Order, PackOrder, Press};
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
        password: None,
        quality: None,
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

    for bad in ["", "ftp://a/b", "not a link", "file:///etc/passwd"] {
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
    session: mdm_torrent::Torrents,
    torrent: Vec<u8>,
    at: std::net::SocketAddr,
    files: Vec<(&'static str, Vec<u8>)>,
}

async fn seeder(dir: &Path, name: &str, files: Vec<(&'static str, Vec<u8>)>) -> Seeder {
    use mdm_torrent::{Config, Phase, Torrents, librqbit};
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
    mdm_labserver::content::fill(seed, 0, &mut all);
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
    let magnet = mdm_torrent::magnet_link(&seeder.torrent).unwrap();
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
    assert!(m.extract(&archive, true).await.unwrap());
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
    assert!(m.extract(&archive, false).await.unwrap());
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
    loop {
        m.tick();
        let i = items(&m).into_iter().find(|i| i["id"] == id).unwrap();
        println!(
            "{} {} of {} {} {}",
            i["status"], i["downloaded"], i["size"], i["doing"], i["error"]
        );
        if i["status"] == "done" || i["status"] == "failed" {
            assert_eq!(i["status"], "done");
            println!("{} after {:.1?}", i["path"], began.elapsed());
            break;
        }
        assert!(began.elapsed() < Duration::from_secs(180));
        tokio::time::sleep(Duration::from_millis(700)).await;
    }
}
