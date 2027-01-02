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

/// Whether the file at `path` is a video, by its name.
pub fn is_video(path: &Path) -> bool {
    is(path, VIDEOS)
}

/// Whether the file at `path` is a video or a song, by its name.
pub fn plays(path: &Path) -> bool {
    is(path, VIDEOS) || is(path, SONGS)
}

/// The film or song in the download at `path`, as it would be played.
pub fn film_in(path: &Path) -> Option<PathBuf> {
    film(path)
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
    use std::time::{Duration, Instant};

    use tauri::{AppHandle, Manager as _, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
    use tauri_plugin_dialog::DialogExt as _;

    use super::{APPLES, film, is, system};
    use crate::history::{self, History};
    use crate::manager::Manager;

    pub const LABEL: &str = "player";
    const SUBTITLES: [&str; 7] = ["srt", "ass", "ssa", "vtt", "sub", "sup", "txt"];

    /// Whether the screen is to stay on, and what keeps it.
    static PLAYS: AtomicBool = AtomicBool::new(false);
    /// The window's page is there: until then the window could be seen through.
    static READY: AtomicBool = AtomicBool::new(false);
    /// The download that is played while it is on its way.
    static WATCHED: Mutex<Option<u64>> = Mutex::new(None);
    /// What is played, by the path it has or will have; and when how far it is was last kept.
    static PLAYED: Mutex<Option<Played>> = Mutex::new(None);

    #[derive(Clone)]
    struct Played {
        path: PathBuf,
        /// How far it is and how long, in seconds, once it is open.
        far: Option<(f64, f64)>,
        kept: Instant,
    }

    static AWAKE: Mutex<Option<keepawake::KeepAwake>> = Mutex::new(None);

    /// How often it is kept how far a film is.
    const KEEP: Duration = Duration::from_secs(5);

    /// Keep how far what is played is, if that is due or `now`. What the page asked last is enough:
    /// mpv isn't asked here, as it may be waiting for the thread this is on.
    fn keep(app: &AppHandle, now: bool) {
        let mut played = PLAYED.lock().unwrap_or_else(|e| e.into_inner());
        let Some(played) = played.as_mut() else {
            return;
        };
        if let Some((at, length)) = played.far
            && (now || played.kept.elapsed() >= KEEP)
        {
            played.kept = Instant::now();
            app.state::<History>().note(&played.path, at, length);
        }
    }

    /// `path` is what is played from now on: it begins where it was left.
    fn begin(app: &AppHandle, path: &Path) {
        let at = app.state::<History>().at(path);
        *PLAYED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Played {
            path: path.to_owned(),
            far: None,
            kept: Instant::now(),
        });
        let at = at.map_or("none".to_owned(), |at| format!("{at:.1}"));
        system::run("start", &at);
    }

    fn watched(id: Option<u64>) {
        *WATCHED.lock().unwrap_or_else(|e| e.into_inner()) = id;
    }

    /// Nothing on its way is played any more.
    fn forget(app: &AppHandle) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            app.state::<crate::stream::Streams>().forget().await;
        });
    }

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

    /// The player is dark whatever the rest is. Its page is by itself, but on a Mac what is frosted
    /// goes by the window. Not so elsewhere: there the window would take all the others with it.
    pub fn stay_dark(app: &AppHandle) {
        #[cfg(target_os = "macos")]
        if let Some(w) = app.get_webview_window(LABEL) {
            let _ = w.set_theme(Some(tauri::Theme::Dark));
        }
        #[cfg(not(target_os = "macos"))]
        let _ = app;
    }

    /// Whether its window is there to be seen.
    pub fn is_open(app: &AppHandle) -> bool {
        app.get_webview_window(LABEL)
            .is_some_and(|w| w.is_visible().unwrap_or(false))
    }

    /// Closed by the user: it is only put away, as the picture stays with its window.
    pub fn put_away(app: &AppHandle) {
        keep(app, true);
        *PLAYED.lock().unwrap_or_else(|e| e.into_inner()) = None;
        system::run("stop", "");
        watched(None);
        forget(app);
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
            .decorations(crate::framed())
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
        READY.store(false, SeqCst);
        let window = window.build()?;
        stay_dark(app);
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

    /// Play the download `id` while it is on its way, from `url` ([`crate::stream`]), with the sound
    /// at `sound` unless that is empty. Not on the main thread.
    pub fn play_on_its_way(
        app: &AppHandle,
        id: u64,
        url: &str,
        sound: String,
    ) -> Result<(), String> {
        let path = app.state::<std::sync::Arc<Manager>>().film_path(id);
        match start(
            app,
            "stream",
            url,
            path.unwrap_or_default(),
            Some((id, sound)),
        )? {
            true => Ok(()),
            // What macOS plays by itself wants a finished file.
            false => Err("FlowZip needs mpv to play it before it is finished.".into()),
        }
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
        start(app, "open", &film.to_string_lossy(), film.to_owned(), None)
    }

    /// Have the player's window, and in it `how` ("open" a file, "stream" an address) `film`.
    fn start(
        app: &AppHandle,
        how: &'static str,
        film: &str,
        path: PathBuf,
        way: Option<(u64, String)>,
    ) -> Result<bool, String> {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let alone = cfg!(target_os = "macos") && how == "open" && is(Path::new(film), APPLES);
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
        // Should its page never come, the window does all the same.
        let since = Instant::now();
        while !READY.load(SeqCst) && since.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        let film = film.to_owned();
        let (id, sound) = way.unzip();
        watched(id);
        if id.is_none() {
            forget(app);
        }
        let its = app.clone();
        asked(app, move || {
            keep(&its, true);
            begin(&its, &path);
            system::run("pause", "no");
            system::run("sound", &sound.unwrap_or_default());
            system::run(how, &film)
        })?;
        Ok(true)
    }

    /// Ask the player for something: "seek" to a second, "pause", "volume" and so on.
    #[tauri::command]
    pub fn player_do(app: AppHandle, what: String, value: String) {
        // Only FlowZip itself has it play from an address.
        match what.as_str() {
            "stream" | "sound" | "open" | "start" | "shot" => return,
            _ => {}
        }
        // One after the other, as they were asked for.
        let _ = app.run_on_main_thread(move || system::run(&what, &value));
    }

    /// How it is.
    #[tauri::command]
    pub async fn player_state(
        app: AppHandle,
        window: WebviewWindow,
    ) -> Result<serde_json::Value, String> {
        if window.label() == LABEL {
            READY.store(true, SeqCst);
        }
        let mut state = asked(&app, system::state)?;
        if let Some(played) = &mut *PLAYED.lock().unwrap_or_else(|e| e.into_inner()) {
            let far = state["time-pos"].as_f64().zip(state["duration"].as_f64());
            // While the next one is opened there is nothing to be known.
            played.far = far.filter(|_| state["seeking"] != true).or(played.far);
        }
        keep(&app, false);
        let id = *WATCHED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(id) = id {
            let manager = app.state::<std::sync::Arc<Manager>>();
            state["download"] = match manager.watched(id) {
                Some((status, parts)) => serde_json::json!({ "status": status, "parts": parts }),
                None => serde_json::json!({ "status": "gone", "parts": [] }),
            };
        }
        let on = |name: &str| state[name] == true;
        let plays = state["duration"].as_f64().is_some_and(|d| d > 0.0);
        awake(plays && !on("pause") && !on("eof-reached") && is_open(&app));
        Ok(state)
    }

    /// Play the file at `path`: dropped on the player, or one of [`player_list`].
    #[tauri::command]
    pub async fn player_open(app: AppHandle, path: PathBuf) -> Result<(), String> {
        show(&app, &path).map(|_| ())
    }

    /// What there is to play beside what is played, and which of it that is.
    #[tauri::command]
    pub async fn player_list() -> (Vec<PathBuf>, usize) {
        let played = PLAYED.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(Played { path, .. }) = played else {
            return Default::default();
        };
        let kind = if is(&path, super::VIDEOS) {
            super::VIDEOS
        } else {
            super::SONGS
        };
        let all = history::beside(&path, |p| is(p, kind));
        match all.iter().position(|p| *p == path) {
            Some(at) => (all, at),
            None => Default::default(),
        }
    }

    /// Save the picture that is shown among the user's pictures. Where it went.
    #[tauri::command]
    pub async fn player_shot(app: AppHandle) -> Result<PathBuf, String> {
        let folder = app.path().picture_dir().map_err(said)?.join("FlowZip");
        std::fs::create_dir_all(&folder).map_err(said)?;
        let played = PLAYED.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let name = played.map(|p| {
            p.path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
        let name = name.unwrap_or_else(|| "Picture".into());
        let free = |n: u32| folder.join(format!("{name} {n:03}.png"));
        let to = (1..).map(free).find(|p| !p.exists()).unwrap_or_default();
        let file = to.to_string_lossy().into_owned();
        asked(&app, move || system::shot(&file))?;
        match to.metadata().is_ok_and(|m| m.len() > 0) {
            true => Ok(to),
            false => Err("The picture couldn't be saved.".into()),
        }
    }

    /// Keep the player's window over all others, or not.
    #[tauri::command]
    pub fn player_on_top(app: AppHandle, on: bool) -> Result<(), String> {
        let Some(w) = app.get_webview_window(LABEL) else {
            return Ok(());
        };
        let size = |w: f64, h: f64| tauri::LogicalSize::new(w, h);
        // Small enough to be beside other work, or as it is usually.
        w.set_min_size(Some(if on {
            size(320.0, 180.0)
        } else {
            size(720.0, 405.0)
        }))
        .map_err(said)?;
        w.set_size(if on {
            size(480.0, 270.0)
        } else {
            size(1120.0, 630.0)
        })
        .map_err(said)?;
        w.set_always_on_top(on).map_err(said)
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
