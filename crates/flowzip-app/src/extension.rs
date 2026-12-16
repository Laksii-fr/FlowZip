//! Getting the browser extension into a browser. No program may put one there by itself: the
//! user loads it from a folder FlowZip keeps for it, once, or adds it in the browser's store
//! where it is there. What FlowZip can do is everything around that.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context as _, bail};
use serde::Serialize;

/// Each of its files, by name.
const FILES: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/extension.rs"));

/// A browser it can be in.
struct Browser {
    /// As the extension calls it (extension/src/shared.js).
    id: &'static str,
    name: &'static str,
    /// Where its extensions are, to be typed: no browser lets a program open that page.
    page: &'static str,
    /// Its page in the browser's store, once it is there.
    store: Option<&'static str>,
    /// What to look for: an app of a Mac's, a program below Windows' folders for them, commands.
    mac: &'static str,
    windows: &'static str,
    linux: &'static [&'static str],
}

const BROWSERS: &[Browser] = &[
    Browser {
        id: "chrome",
        name: "Chrome",
        page: "chrome://extensions",
        store: None,
        mac: "Google Chrome",
        windows: "Google\\Chrome\\Application\\chrome.exe",
        linux: &["google-chrome", "google-chrome-stable"],
    },
    Browser {
        id: "edge",
        name: "Edge",
        page: "edge://extensions",
        store: None,
        mac: "Microsoft Edge",
        windows: "Microsoft\\Edge\\Application\\msedge.exe",
        linux: &["microsoft-edge", "microsoft-edge-stable"],
    },
    Browser {
        id: "brave",
        name: "Brave",
        page: "brave://extensions",
        store: None,
        mac: "Brave Browser",
        windows: "BraveSoftware\\Brave-Browser\\Application\\brave.exe",
        linux: &["brave-browser", "brave"],
    },
    Browser {
        id: "opera",
        name: "Opera",
        page: "opera://extensions",
        store: None,
        mac: "Opera",
        windows: "Programs\\Opera\\opera.exe",
        linux: &["opera"],
    },
    Browser {
        id: "vivaldi",
        name: "Vivaldi",
        page: "vivaldi://extensions",
        store: None,
        mac: "Vivaldi",
        windows: "Vivaldi\\Application\\vivaldi.exe",
        linux: &["vivaldi", "vivaldi-stable"],
    },
    Browser {
        id: "chromium",
        name: "Chromium",
        page: "chrome://extensions",
        store: None,
        mac: "Chromium",
        windows: "Chromium\\Application\\chrome.exe",
        linux: &["chromium", "chromium-browser"],
    },
    Browser {
        id: "firefox",
        name: "Firefox",
        // It keeps none that is loaded by hand.
        page: "",
        store: None,
        mac: "Firefox",
        windows: "Mozilla Firefox\\firefox.exe",
        linux: &["firefox"],
    },
];

/// A browser on this computer, as the window shows it.
#[derive(Debug, Serialize)]
pub struct Found {
    id: &'static str,
    name: &'static str,
    page: &'static str,
    /// It is added in the browser's store.
    store: bool,
    /// When the extension there last spoke to FlowZip, in seconds since 1970.
    seen: Option<u64>,
}

impl Browser {
    fn program(&self) -> Option<PathBuf> {
        let dir = |name: &str| std::env::var_os(name).map(PathBuf::from);
        if cfg!(target_os = "macos") {
            let app = format!("{}.app", self.mac);
            let home = dir("HOME").map(|h| h.join("Applications"));
            let places = [Some("/Applications".into()), home];
            let mut places = places.into_iter().flatten().map(|p: PathBuf| p.join(&app));
            return places.find(|p| p.is_dir());
        }
        if cfg!(windows) {
            let places = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"];
            let mut places = places
                .iter()
                .filter_map(|n| Some(dir(n)?.join(self.windows)));
            return places.find(|p| p.is_file());
        }
        let path = std::env::var_os("PATH")?;
        let dirs: Vec<_> = std::env::split_paths(&path).collect();
        let mut places = self
            .linux
            .iter()
            .flat_map(|n| dirs.iter().map(move |d| d.join(n)));
        places.find(|p| p.is_file())
    }
}

/// The browsers on this computer.
pub fn browsers(data: &Path) -> Vec<Found> {
    let there = BROWSERS.iter().filter(|b| b.program().is_some());
    there
        .map(|b| Found {
            id: b.id,
            name: b.name,
            page: b.page,
            store: b.store.is_some(),
            seen: seen(data, b.id),
        })
        .collect()
}

/// Start the browser `id`, at the extension's page in its store where there is one.
pub fn open(id: &str) -> anyhow::Result<()> {
    let browser = BROWSERS.iter().find(|b| b.id == id);
    let browser = browser.context("that browser isn't known")?;
    let program = browser.program();
    let program = program.with_context(|| format!("{} isn't there any more", browser.name))?;
    let mut command = if cfg!(target_os = "macos") {
        let mut open = Command::new("/usr/bin/open");
        open.arg("-a").arg(program);
        open
    } else {
        Command::new(program)
    };
    command.args(browser.store);
    command.stdin(Stdio::null());
    command.stdout(Stdio::null()).stderr(Stdio::null());
    let started = command.spawn();
    started.with_context(|| format!("{} can't be opened", browser.name))?;
    Ok(())
}

// ---- Its folder

fn folder(data: &Path) -> PathBuf {
    data.join("Browser extension")
}

/// Put the extension into its folder, as this version of FlowZip has it. Where it is.
pub fn place(data: &Path) -> anyhow::Result<PathBuf> {
    let dir = folder(data);
    for (name, bytes) in FILES {
        let path = dir.join(name);
        // Unchanged ones are left: the browser may be reading them.
        if std::fs::read(&path).is_ok_and(|there| there == *bytes) {
            continue;
        }
        let parent = path.parent().unwrap_or(&dir);
        std::fs::create_dir_all(parent)?;
        std::fs::write(&path, bytes).with_context(|| format!("{}", path.display()))?;
    }
    if !dir.join("manifest.json").is_file() {
        bail!("the extension couldn't be put into {}", dir.display());
    }
    Ok(dir)
}

/// Bring the folder up to date, where there is one: the browser takes it over when it is started
/// the next time.
pub fn refresh(data: &Path) {
    if folder(data).is_dir()
        && let Err(e) = place(data)
    {
        eprintln!("The browser extension stays as it is: {e:#}");
    }
}

// ---- Whether it works

fn mark(data: &Path, browser: &str) -> PathBuf {
    data.join("browsers").join(format!("{browser}.seen"))
}

/// The extension in `browser` spoke to FlowZip.
pub fn saw(data: &Path, browser: &str) {
    // It is part of a file's name.
    if BROWSERS.iter().any(|b| b.id == browser) {
        let path = mark(data, browser);
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(data));
        let _ = std::fs::write(path, "");
    }
}

fn seen(data: &Path, browser: &str) -> Option<u64> {
    // They can't be told apart from within.
    let browser = if browser == "chromium" {
        "chrome"
    } else {
        browser
    };
    let time = std::fs::metadata(mark(data, browser))
        .ok()?
        .modified()
        .ok()?;
    let since = time
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .ok()?;
    Some(since.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_folder_is_whole_and_kept_up_to_date() {
        let tmp = tempfile::tempdir().unwrap();
        refresh(tmp.path());
        assert!(!folder(tmp.path()).exists(), "not before it is wanted");
        let dir = place(tmp.path()).unwrap();
        let manifest = std::fs::read(dir.join("manifest.json")).unwrap();
        let manifest: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
        assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
        assert!(manifest["key"].as_str().unwrap().len() > 300);
        for file in ["background.js", "popup.html", "icons/128.png"] {
            assert!(dir.join(file).is_file(), "{file}");
        }
        std::fs::write(dir.join("popup.js"), "old").unwrap();
        refresh(tmp.path());
        assert_ne!(std::fs::read(dir.join("popup.js")).unwrap(), b"old");
    }

    #[test]
    fn only_browsers_that_are_known_are_noted() {
        let tmp = tempfile::tempdir().unwrap();
        saw(tmp.path(), "../../evil");
        assert!(!tmp.path().join("browsers").exists());
        saw(tmp.path(), "edge");
        assert!(seen(tmp.path(), "edge").is_some());
        assert_eq!(seen(tmp.path(), "chrome"), None);
    }
}
