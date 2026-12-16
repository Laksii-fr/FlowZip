use std::time::{Duration, Instant};

use super::*;

#[test]
fn the_catalogue_is_whole() {
    let apps = catalog();
    let mut ids: Vec<_> = apps.iter().map(|a| &a.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), apps.len());
    for a in &apps {
        assert!(a.page.starts_with("https://"), "{}", a.id);
        let logos = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/logos");
        assert!(logos.join(&a.logo).is_file(), "{}", a.logo);
        // They are given to a program as they are: nothing that could be read as an option.
        for name in [&a.winget, &a.brew, &a.flatpak] {
            let fine = |c: char| c.is_ascii_alphanumeric() || "._-+".contains(c);
            assert!(name.chars().all(fine) && !name.starts_with('-'), "{name}");
        }
    }
}

#[test]
fn winget_is_understood_in_any_language() {
    let export = br#"{"Sources":[{"Packages":[
        {"PackageIdentifier":"VideoLAN.VLC","Version":"3.0.20"},
        {"PackageIdentifier":"Git.Git"}]}]}"#;
    let got = exported(export).unwrap();
    assert_eq!(got["videolan.vlc"].as_deref(), Some("3.0.20"));
    assert_eq!(got["git.git"], None);

    let table = "\
Name                     ID                             Version   Verf\u{fc}gbar Quelle\r
-------------------------------------------------------------------------\r
VLC media player         VideoLAN.VLC                   3.0.20    3.0.24    winget\r
Microsoft Visual Studio  Microsoft.VisualStudioC\u{2026}       < 1.90    1.95.1    winget\r
Notion 7.8               Notion.Notion                  7.8       7.9.1     winget\r
3 Aktualisierungen verf\u{fc}gbar.\r
";
    let new = |p| update_in(table, p);
    assert_eq!(new("VideoLAN.VLC").as_deref(), Some("3.0.24"));
    let code = new("Microsoft.VisualStudioCode");
    assert_eq!(code.as_deref(), Some("1.95.1"));
    assert_eq!(new("Notion.Notion").as_deref(), Some("7.9.1"));
    assert_eq!(new("Git.Git"), None);

    let show = "\
Gefunden VLC media player [VideoLAN.VLC]
Version: 3.0.24
Herausgeber: VideoLAN
Startseite: https://www.videolan.org/vlc/
Installer:
  Installertyp: wix
  Installer-URL: https://get.videolan.org/vlc/3.0.24/win64/vlc-3.0.24-win64.msi
  SHA256 des Installers: 3a1f9b6f3a1f9b6f3a1f9b6f3a1f9b6f3a1f9b6f3a1f9b6f3a1f9b6f3a1f9b6f
";
    let got = shown(show, "VideoLAN.VLC");
    assert_eq!(got.version.as_deref(), Some("3.0.24"));
    let url = got.url.unwrap();
    assert!(url.ends_with("win64.msi") && got.checked);
    assert_eq!(arch_of(&url), Some("x64"));
}

#[test]
fn homebrew_is_understood() {
    let cask = |more: Value| {
        let mut cask = serde_json::json!({
            "token": "x", "version": "2.1,99", "url": "https://a.test/x-arm64.dmg",
            "sha256": "a".repeat(64), "installed": null,
            "artifacts": [{"app": ["X.app"], "target": "/nowhere/X.app"}],
        });
        for (k, v) in more.as_object().unwrap() {
            cask[k] = v.clone();
        }
        cask_facts(&cask)
    };
    let new = cask(serde_json::json!({}));
    assert!(new.offered && !new.installed && new.checked);
    assert_eq!(
        (new.version.as_deref(), new.arch),
        (Some("2.1"), Some("ARM64"))
    );
    let old = cask(serde_json::json!({ "installed": "2.0,98" }));
    assert!(old.installed && old.update && old.has.as_deref() == Some("2.0"));
    assert!(!cask(serde_json::json!({ "installed": "2.1,99" })).update);
    // Needs an administrator: its maker's page.
    assert!(!cask(serde_json::json!({ "artifacts": [{"pkg": ["x.pkg"]}] })).offered);
    let there = std::env::current_exe().unwrap();
    let apart = serde_json::json!([{"app": ["X.app"], "target": there}]);
    let apart = cask(serde_json::json!({ "artifacts": apart }));
    assert!(apart.installed && apart.apart && !apart.update);
}

/// A Homebrew of our own, whose programs are files in a folder.
#[cfg(unix)]
fn homebrew(dir: &Path) -> Tool {
    use std::os::unix::fs::PermissionsExt as _;
    let program = dir.join("brew");
    let script = r#"#!/bin/sh
cd "$(dirname "$0")"
case "$1" in
info)
  shift 3
  for c in "$@"; do [ "$c" = spotify ] && { echo "Error: Cask 'spotify' is unavailable" >&2; exit 1; }; done
  printf '{"casks":['; sep=
  for c in "$@"; do
    has=null; [ -f "has-$c" ] && has="\"$(cat "has-$c")\""
    printf '%s{"token":"%s","version":"2","url":"https://a.test/%s.dmg","sha256":"x","installed":%s,"artifacts":[]}' "$sep" "$c" "$c" "$has"; sep=,
  done
  echo ']}';;
*)
  for last in "$@"; do :; done
  echo "$*" >> log
  [ -f running ] && echo two at once >> log
  touch running; sleep 0.05; rm running
  [ "$last" = slack ] && { echo "==> Downloading"; echo "Error: Download failed" >&2; exit 1; }
  case "$1" in uninstall) rm "has-$last";; *) printf 2 > "has-$last";; esac;;
esac
"#;
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    Tool {
        kind: Kind::Brew,
        program,
    }
}

#[cfg(unix)]
#[test]
fn many_are_installed_one_after_another_and_one_failing_stops_none() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("has-vlc"), "1").unwrap();
    let hub = Arc::new(Hub::with(Some(homebrew(tmp.path())), || {}));
    hub.look().unwrap();
    let wait = |hub: &Hub| {
        let began = Instant::now();
        while hub.lock().working {
            assert!(began.elapsed() < Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let facts = |id: &str| hub.lock().facts.get(id).cloned().unwrap_or_default();
    let task = |id: &str| hub.lock().tasks.iter().find(|t| t.id == id).cloned();
    // What Homebrew dropped takes nothing else with it.
    assert!(!facts("spotify").offered && facts("obs").offered && facts("vlc").update);

    let ids = ["obs", "slack", "notion", "spotify", "vlc", "git", "nobody"].map(String::from);
    hub.run(Act::Install, &ids);
    hub.run(Act::Install, &ids);
    wait(&hub);
    assert!(facts("obs").installed && facts("notion").installed);
    let slack = task("slack").unwrap();
    assert_eq!(
        (slack.stage, slack.why.as_deref()),
        (Stage::Failed, Some("Download failed"))
    );
    assert!(task("vlc").is_none(), "there already");
    hub.run(Act::Update, &["vlc".into(), "obs".into()]);
    hub.run(Act::Uninstall, &["notion".into()]);
    wait(&hub);
    assert!(!facts("vlc").update && !facts("notion").installed);
    let log = std::fs::read_to_string(tmp.path().join("log")).unwrap();
    let want = "install --cask obs\ninstall --cask slack\ninstall --cask notion\nupgrade --cask --greedy vlc\nuninstall --cask notion\n";
    assert_eq!(log, want);

    // Those that wait can be left.
    hub.run(Act::Install, &["slack".into(), "notion".into()]);
    hub.stop();
    wait(&hub);
    assert!(!facts("notion").installed);
}

/// The real one, only asked: cargo test -p flowzip-app -- --ignored --nocapture the_real_list
#[test]
#[ignore]
fn the_real_list() {
    let hub = Hub::new(|| {});
    hub.look().unwrap();
    for a in &hub.apps {
        let _ = hub.source(&a.id);
        let f = hub.lock().facts.get(&a.id).cloned().unwrap_or_default();
        println!("{:12} {f:?}", a.id);
    }
    let inner = hub.lock();
    assert!(inner.facts.values().filter(|f| f.version.is_some()).count() > 10);
}

/// Puts an app on this computer and takes it off again: for GitHub's machines, not one's own.
///   cargo test -p flowzip-app -- --ignored --nocapture a_real_app
#[test]
#[ignore]
fn a_real_app_is_installed_and_removed() {
    let hub = Arc::new(Hub::new(|| {}));
    hub.look().unwrap();
    let id = "obsidian".to_string();
    for (act, there) in [(Act::Install, true), (Act::Uninstall, false)] {
        hub.run(act, std::slice::from_ref(&id));
        let began = Instant::now();
        while hub.lock().working {
            assert!(began.elapsed() < Duration::from_secs(600));
            std::thread::sleep(Duration::from_millis(200));
        }
        let inner = hub.lock();
        println!("{act:?}: {:?} {:?}", inner.tasks, inner.facts[&id]);
        assert_eq!(inner.tasks[0].stage, Stage::Done);
        assert_eq!(inner.facts[&id].installed, there);
    }
}
