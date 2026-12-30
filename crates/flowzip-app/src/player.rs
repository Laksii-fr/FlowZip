//! The player: a window of its own for videos and music. The window is the picture, which mpv draws,
//! and over it `ui/player.html`, which is transparent. On a Mac there are frosted panels between them,
//! and the page says where they go.

use std::path::{Path, PathBuf};

pub const VIDEOS: &[&str] = &[
    "mp4", "m4v", "mov", "mkv", "webm", "avi", "wmv", "mpg", "mpeg", "ts", "m2ts", "flv", "3gp",
    "ogv",
];
pub const SONGS: &[&str] = &[
    "mp3", "m4a", "aac", "flac", "wav", "ogg", "opus", "wma", "aiff", "aif",
];
/// What macOS plays by itself, when mpv isn't there.
const APPLES: &[&str] = &[
    "mp4", "m4v", "mov", "3gp", "mp3", "m4a", "aac", "flac", "wav", "aiff", "aif",
];
/// How many folders deep a download's film is looked for.
const DEEP: usize = 4;

fn is(path: &Path, kinds: &[&str]) -> bool {
    let end = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    kinds.iter().any(|k| k.eq_ignore_ascii_case(end))
}

/// Whether the file at `path` is a video or a song, by its name.
pub fn plays(path: &Path) -> bool {
    is(path, VIDEOS) || is(path, SONGS)
}

/// What to play of the download at `path`: itself, or the largest video in its folder; without one,
/// the first song by its name.
fn film(path: &Path) -> Option<PathBuf> {
    if !path.is_dir() {
        return plays(path).then(|| path.to_owned());
    }
    let (mut videos, mut songs) = (Vec::new(), Vec::new());
    let mut todo = vec![(path.to_owned(), 0)];
    while let Some((dir, depth)) = todo.pop() {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(kind) = e.file_type() else { continue };
            let path = e.path();
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            } else if kind.is_dir() && depth < DEEP {
                todo.push((path, depth + 1));
            } else if kind.is_file() && is(&path, VIDEOS) {
                videos.push((e.metadata().map_or(0, |m| m.len()), path));
            } else if kind.is_file() && is(&path, SONGS) {
                songs.push(path);
            }
        }
    }
    let largest = videos.into_iter().max().map(|v| v.1);
    largest.or_else(|| songs.into_iter().min())
}

#[cfg(windows)]
pub use system::LIBRARY;
pub use window::*;

#[cfg(not(target_os = "macos"))]
#[path = "player/mpv.rs"]
mod mpv;
#[cfg(target_os = "macos")]
#[path = "player/mac.rs"]
mod system;
#[cfg(windows)]
#[path = "player/windows.rs"]
mod system;
#[cfg(target_os = "linux")]
#[path = "player/linux.rs"]
mod system;

mod window {
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

    use tauri::{AppHandle, Manager as _, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
    use tauri_plugin_dialog::DialogExt as _;

    use super::{APPLES, film, is, system};

    pub const LABEL: &str = "player";
    const SUBTITLES: [&str; 7] = ["srt", "ass", "ssa", "vtt", "sub", "sup", "txt"];

    /// Whether the screen is to stay on, and what keeps it.
    static PLAYS: AtomicBool = AtomicBool::new(false);
    static AWAKE: Mutex<Option<keepawake::KeepAwake>> = Mutex::new(None);

    fn said(e: impl std::fmt::Display) -> String {
        e.to_string()
    }

    fn awake(on: bool) {
        // On Windows mpv sees to it itself.
        if cfg!(windows) || PLAYS.swap(on, SeqCst) == on {
            return;
        }
        // On Linux another program is asked, which may take its time.
        std::thread::spawn(|| {
            let mut awake = AWAKE.lock().unwrap_or_else(|e| e.into_inner());
            let on = PLAYS.load(SeqCst);
            if on && awake.is_none() {
                *awake = keepawake::Builder::default()
                    .display(true)
                    .reason("A video is playing")
                    .app_name("FlowZip")
                    .app_reverse_domain("io.github.laksii-fr.flowzip")
                    .create()
                    .ok();
            } else if !on {
                *awake = None;
            }
        });
    }

    /// Have `ask` answer on the main thread, where the window's parts live.
    fn on_main<T: Send + 'static>(
        app: &AppHandle,
        ask: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, String> {
        let (tell, told) = std::sync::mpsc::channel();
        let run = move || {
            let _ = tell.send(ask());
        };
        app.run_on_main_thread(run).map_err(said)?;
        told.recv().map_err(said)
    }

    /// Have the system's player answer: on the main thread on a Mac, and never there
    /// elsewhere, as mpv may itself be waiting for that thread.
    fn asked<T: Send + 'static>(
        app: &AppHandle,
        ask: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, String> {
        if cfg!(not(target_os = "macos")) {
            Ok(ask())
        } else {
            on_main(app, ask)
        }
    }

    /// Whether its window is there to be seen.
    pub fn is_open(app: &AppHandle) -> bool {
        app.get_webview_window(LABEL)
            .is_some_and(|w| w.is_visible().unwrap_or(false))
    }

    /// Closed by the user: it is only put away, as the picture stays with its window.
    pub fn put_away(app: &AppHandle) {
        system::run("stop", "");
        awake(false);
        if let Some(w) = app.get_webview_window(LABEL) {
            let _ = w.hide();
        }
    }

    /// The player goes with FlowZip's window.
    pub fn end(app: &AppHandle) {
        if let Some(w) = app.get_webview_window(LABEL) {
            put_away(app);
            system::end();
            let _ = w.destroy();
        }
    }

    /// Its window has another size.
    pub fn resized(app: &AppHandle) {
        if let Some(w) = app.get_webview_window(LABEL) {
            system::fit(&w);
        }
    }

    fn window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
        if let Some(there) = app.get_webview_window(LABEL) {
            return Ok(there);
        }
        let page = WebviewUrl::App("player.html".into());
        let mut window = WebviewWindowBuilder::new(app, LABEL, page)
            .title("FlowZip player")
            .inner_size(1120.0, 630.0)
            .min_inner_size(720.0, 405.0)
            .theme(Some(tauri::Theme::Dark))
            .transparent(true)
            .visible(false)
            .center();
        #[cfg(target_os = "macos")]
        {
            window = window
                .title_bar_style(tauri::TitleBarStyle::Overlay)
                .hidden_title(true);
        }
        // All of FlowZip's windows have to start WebView2 alike.
        let main = app.config().app.windows.first();
        if let Some(args) = main.and_then(|w| w.additional_browser_args.as_deref()) {
            window = window.additional_browser_args(args);
        }
        let window = window.build()?;
        let below = window.clone();
        let attached = on_main(app, move || system::attach(&below).map_err(said));
        if let Err(e) = attached.and_then(|e| e) {
            let _ = window.destroy();
            return Err(std::io::Error::other(e).into());
        }
        Ok(window)
    }

    /// Play what the finished download at `path` holds. Not on the main thread.
    pub fn play(app: &AppHandle, path: &Path) -> Result<(), String> {
        let film = film(path).ok_or("There is no video or song in it.")?;
        // Without mpv, what else the user has for it may well play it.
        if show(app, &film)? {
            return Ok(());
        }
        tauri_plugin_opener::open_path(&film, None::<&str>).map_err(said)
    }

    /// Play the file at `path`, which the system had FlowZip open. If that can't be, the user is told:
    /// asked to open it, the system might only hand it to FlowZip again. Not on the main thread.
    pub fn play_opened(app: &AppHandle, path: &Path) {
        let wrong = match show(app, path) {
            Ok(true) => return,
            Ok(false) if cfg!(target_os = "linux") => {
                "FlowZip needs mpv to play this. Install mpv, or open it with another program."
                    .to_owned()
            }
            Ok(false) => "FlowZip's player can't start. Open it with another program.".to_owned(),
            Err(e) => e,
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        app.dialog().message(wrong).title(name).blocking_show();
    }

    /// Play `film` in the player's window. False: there can't be one here.
    fn show(app: &AppHandle, film: &Path) -> Result<bool, String> {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let alone = cfg!(target_os = "macos") && is(film, APPLES);
        if !asked(app, system::has_mpv)? && !alone {
            return Ok(false);
        }
        let window = match window(app) {
            Ok(window) => window,
            Err(e) => {
                eprintln!("{e}");
                return Ok(false);
            }
        };
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        let film = film.to_string_lossy().into_owned();
        asked(app, move || {
            system::run("pause", "no");
            system::run("open", &film)
        })?;
        Ok(true)
    }

    /// Ask the player for something: "seek" to a second, "pause", "volume" and so on.
    #[tauri::command]
    pub fn player_do(app: AppHandle, what: String, value: String) {
        // One after the other, as they were asked for.
        let _ = app.run_on_main_thread(move || system::run(&what, &value));
    }

    /// How it is.
    #[tauri::command]
    pub async fn player_state(app: AppHandle) -> Result<serde_json::Value, String> {
        let state = asked(&app, system::state)?;
        let on = |name: &str| state[name] == true;
        let plays = state["duration"].as_f64().is_some_and(|d| d > 0.0);
        awake(plays && !on("pause") && !on("eof-reached") && is_open(&app));
        Ok(state)
    }

    /// The computer's fonts, for the subtitles.
    #[tauri::command]
    pub async fn player_fonts(app: AppHandle) -> Result<Vec<String>, String> {
        asked(&app, system::fonts)
    }

    /// Show the subtitles in the file at `path`; else why not.
    #[tauri::command]
    pub async fn player_subtitles(app: AppHandle, path: String) -> Result<(), String> {
        let wrong = asked(&app, move || system::subtitles(&path))?;
        match wrong.is_empty() {
            true => Ok(()),
            false => Err(wrong),
        }
    }

    /// A subtitle file of the user's choice.
    #[tauri::command]
    pub async fn choose_subtitles(app: AppHandle) -> Option<PathBuf> {
        let ask = app.dialog().file().add_filter("Subtitles", &SUBTITLES);
        ask.blocking_pick_file()?.into_path().ok()
    }

    /// Where the page has a panel, and how round its corners are.
    #[tauri::command]
    pub fn player_panel(app: AppHandle, id: String, at: [f64; 4], r: f64, shown: bool) {
        let _ = app.run_on_main_thread(move || system::panel(&id, at, r, shown));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_film_of_a_download_is_found() {
        let tmp = tempfile::tempdir().unwrap();
        let at = |name: &str, size: usize| {
            let path = tmp.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, vec![0; size]).unwrap();
            path
        };
        assert_eq!(film(tmp.path()), None);
        let text = at("films/readme.txt", 900);
        assert_eq!(film(&text), None);
        let songs = [at("films/b/2.mp3", 9), at("films/b/1.FLAC", 5)];
        assert_eq!(film(tmp.path()).as_ref(), Some(&songs[1]));
        assert_eq!(film(&songs[0]).as_ref(), Some(&songs[0]));
        at("films/sample.mp4", 10);
        at("films/.hidden.mkv", 99);
        let whole = at("films/disc/The Film.MKV", 50);
        assert_eq!(film(tmp.path()), Some(whole));
        assert_eq!(film(&tmp.path().join("gone.mp4x")), None);
    }
}
