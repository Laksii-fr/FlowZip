//! The manager against the lab server.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mdm_labserver::{Config, LabServer, zip};
use serde_json::Value;

use crate::manager::{Kind, Manager, Order};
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
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_zip_is_looked_into_and_extracted_whole_or_in_part() {
    let s = LabServer::start(Config::default()).await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let m = open(tmp.path());
    let look = m.look(&s.url("/zip/files.zip")).await.unwrap();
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
    let look = m.look(&s.url(plain)).await.unwrap();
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
        assert!(m.look(bad).await.is_err(), "{bad}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_settings_for_saving_and_extracting_are_followed() {
    let s = LabServer::start(Config::default()).await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let (m, saved) = (open(tmp.path()), tmp.path().join("saved"));
    let look = m.look(&s.url("/gen/1K/song.mp3")).await.unwrap();
    assert_eq!((look.category.as_str(), look.again), ("music", false));
    let mut song = order(&s, "/gen/1K/song.mp3", "renamed.mp3", Kind::File);
    song.category = look.category;
    m.add(song.clone()).unwrap();
    until(&m, |i| i[0]["status"] == "done").await;
    assert!(saved.join("Music/renamed.mp3").exists());
    assert!(m.look(&s.url("/gen/1K/song.mp3")).await.unwrap().again);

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

    let look = m.look(&s.url("/files/four.rar")).await.unwrap();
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
