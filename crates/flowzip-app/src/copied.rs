//! Links the user copies: a small window offers to download them, if that is wanted.

use std::sync::Arc;
use std::time::Duration;

use tauri::AppHandle;

use crate::manager::Manager;
use crate::small::{self, Given};

/// What is copied is looked at this often.
const LOOK: Duration = Duration::from_millis(800);
/// Of what leads to a file, by its end. Any other address is only copied to be read or shared.
const FILES: &[&str] = &[
    "zip", "rar", "7z", "tar", "gz", "tgz", "xz", "bz2", "zst", "iso", "exe", "msi", "dmg", "pkg",
    "deb", "rpm", "appimage", "apk", "mp4", "mkv", "webm", "mov", "avi", "m4v", "mp3", "flac",
    "wav", "m4a", "ogg", "opus", "pdf", "epub", "torrent",
];

/// Whether `text` is a link to something to download, and nothing else.
pub fn is_wanted(text: &str) -> bool {
    let text = text.trim();
    if text.len() > 8000 || text.contains(char::is_whitespace) {
        return false;
    }
    if text
        .get(..8)
        .is_some_and(|t| t.eq_ignore_ascii_case("magnet:?"))
    {
        return true;
    }
    let Ok(url) = url::Url::parse(text) else {
        return false;
    };
    let end = url
        .path()
        .rsplit_once('.')
        .map(|(_, end)| end.to_lowercase());
    matches!(url.scheme(), "http" | "https") && end.is_some_and(|e| FILES.contains(&e.as_str()))
}

pub fn watch(app: AppHandle, manager: Arc<Manager>) {
    std::thread::spawn(move || {
        let mut clipboard = None;
        let mut last: Option<String> = None;
        loop {
            std::thread::sleep(LOOK);
            if !manager.settings().copied {
                (clipboard, last) = (None, None);
                continue;
            }
            if clipboard.is_none() {
                clipboard = arboard::Clipboard::new().ok();
            }
            let Some(text) = clipboard.as_mut().and_then(|c| c.get_text().ok()) else {
                continue;
            };
            // What was there when it was turned on wasn't copied for this.
            let new = last.as_ref().is_some_and(|l| *l != text);
            last = Some(text.clone());
            if new && is_wanted(&text) && !manager.has(text.trim()) {
                let (app, link) = (app.clone(), text.trim().to_owned());
                let _ = app.clone().run_on_main_thread(move || {
                    let _ = small::open(&app, Given::Url(link));
                });
            }
        }
    });
}

#[test]
fn only_links_to_files_are_wanted() {
    assert!(is_wanted(" https://a.test/x/Film.MKV?token=1 \n"));
    assert!(is_wanted("magnet:?xt=urn:btih:aa"));
    for not in [
        "https://a.test/article",
        "see https://a.test/a.zip",
        "hello",
        "file:///a.zip",
        "",
    ] {
        assert!(!is_wanted(not), "{not}");
    }
}
