//! The small windows: one for each download the browser hands over, where it is started and then
//! watched, one for an archive of the user's own, and one that says the computer is about to be turned off. FlowZip's own window stays as
//! it is, and out of sight when it was the browser or an archive that started FlowZip ([`Quiet`]).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter as _, LogicalSize, Manager as _, State, WebviewWindow};
use tauri::{WebviewUrl, WebviewWindowBuilder};

use crate::manager::{Look, Manager};

/// What FlowZip is started with by a browser's download.
pub const QUIETLY: &str = "--quietly";
/// What it is started with at login: no window, only its icon, ready for the browser.
pub const BACKGROUND: &str = "--background";
/// How long FlowZip stays without a window and without anything to do.
const PATIENCE: Duration = Duration::from_secs(120);

const DOWNLOAD: &str = "download-";
const ARCHIVE: &str = "archive-";
const POWER: &str = "power";
/// There is one for all finished downloads.
const DONE: &str = "download-done";
const WIDTH: f64 = 460.0;

/// What a small window is for.
#[derive(Clone, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Given {
    /// What the browser's download is.
    Look(Box<Look>),
    /// An address to look at first.
    Url(String),
    /// An archive on this computer, and whether its files are to go beside it.
    Archive { path: PathBuf, here: bool },
    /// Archives that are being extracted, by their numbers in the list.
    Watch(Vec<u64>),
    /// Downloads that are finished, the last one last.
    Done(Vec<u64>),
    /// Whether the computer may be turned off.
    Power,
}

/// What each of them is for, by its label, how many there were, and the download each one watches.
#[derive(Default)]
pub struct Small(
    Mutex<HashMap<String, Given>>,
    AtomicUsize,
    Mutex<HashMap<String, u64>>,
);

impl Small {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Given>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// FlowZip runs without its window, though the settings don't have it do so: until what it was
/// started or kept for is done.
#[derive(Default)]
pub struct Quiet(AtomicBool);

impl Quiet {
    pub fn new(on: bool) -> Quiet {
        Quiet(AtomicBool::new(on))
    }

    pub fn is_on(&self) -> bool {
        self.0.load(Relaxed)
    }
}

pub fn set_quiet(app: &AppHandle, on: bool) {
    // Neither is there while FlowZip starts.
    if let Some(quiet) = app.try_state::<Quiet>() {
        quiet.0.store(on, Relaxed);
    }
    if app.try_state::<Arc<Manager>>().is_some() {
        crate::show_tray(app, on || stays(app));
    }
}

/// FlowZip stays running in the background, as a browser's downloads want it: started at login or
/// by a browser, or asked for something by one since. The next download is then taken at once,
/// with no FlowZip to start first.
#[derive(Default)]
pub struct Resident(AtomicBool);

impl Resident {
    pub fn new(on: bool) -> Resident {
        Resident(AtomicBool::new(on))
    }

    pub fn set(&self) {
        self.0.store(true, Relaxed);
    }
}

/// Whether FlowZip goes on running without its window: the settings say so, or it is
/// [`Resident`].
pub fn stays(app: &AppHandle) -> bool {
    let resident = app
        .try_state::<Resident>()
        .is_some_and(|r| r.0.load(Relaxed));
    let keep = app.try_state::<Arc<Manager>>();
    resident || keep.is_some_and(|m| m.settings().keep_running)
}

/// Whether one is open for a download or an archive.
pub fn any(app: &AppHandle) -> bool {
    let labels = app.webview_windows();
    labels.keys().any(|label| is_one(label))
}

fn is_one(label: &str) -> bool {
    label.starts_with(DOWNLOAD) || label.starts_with(ARCHIVE)
}

/// Whether one is open for an archive.
pub fn any_archive(app: &AppHandle) -> bool {
    let labels = app.webview_windows();
    labels.keys().any(|label| label.starts_with(ARCHIVE))
}

/// Open one for `given`, over the window the user is at.
pub fn open(app: &AppHandle, given: Given) -> tauri::Result<()> {
    let small = app.state::<Small>();
    let (label, title) = match given {
        Given::Power => (POWER.to_owned(), "FlowZip"),
        Given::Done(_) => (DONE.to_owned(), "Download finished - FlowZip"),
        Given::Archive { .. } | Given::Watch(_) => {
            let n = small.1.fetch_add(1, Relaxed);
            (format!("{ARCHIVE}{n}"), "Extract - FlowZip")
        }
        _ => {
            let n = small.1.fetch_add(1, Relaxed);
            (format!("{DOWNLOAD}{n}"), "Download - FlowZip")
        }
    };
    if app.get_webview_window(&label).is_some() {
        return Ok(());
    }
    let others = app.webview_windows();
    let others = others.keys().filter(|l| is_one(l)).count();
    small.lock().insert(label.clone(), given);
    let mut window =
        WebviewWindowBuilder::new(app, &label, WebviewUrl::App("download.html".into()))
            .title(title)
            .inner_size(WIDTH, 380.0)
            .resizable(false)
            .maximizable(false)
            .decorations(crate::framed())
            .center()
            // Else it would come up behind the browser.
            .always_on_top(true)
            // Nobody asked for this one: what is typed meanwhile goes where it went.
            .focused(label != DONE);
    // All of FlowZip's windows have to start WebView2 alike.
    let main = app.config().app.windows.first();
    if let Some(args) = main.and_then(|w| w.additional_browser_args.as_deref()) {
        window = window.additional_browser_args(args);
    }
    let window = match window.build() {
        Ok(window) => window,
        Err(e) => {
            small.lock().remove(&label);
            return Err(e);
        }
    };
    crate::ground(&window);
    // Not one right over the other.
    if label == DONE {
        corner(&window, 380.0);
    } else if others > 0
        && let Ok(mut at) = window.outer_position()
    {
        let step = 28 * (others % 8) as i32;
        (at.x, at.y) = (at.x + step, at.y + step);
        let _ = window.set_position(at);
    }
    if label != DONE {
        let _ = window.set_focus();
    }
    if label != POWER {
        // It is in front now; the user may put another there.
        let _ = window.set_always_on_top(false);
    }
    Ok(())
}

/// Put `window`, `height` high, where the system's own messages are: in the corner, out of the way.
fn corner(window: &WebviewWindow, height: f64) {
    let Ok(Some(screen)) = window.primary_monitor() else {
        return;
    };
    let (scale, area) = (screen.scale_factor(), screen.work_area());
    let far = |px: f64| (px * scale) as i32;
    let x = area.position.x + area.size.width as i32 - far(WIDTH + 24.0);
    let y = match cfg!(windows) {
        true => area.position.y + area.size.height as i32 - far(height + 24.0),
        false => area.position.y + far(24.0),
    };
    let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
}

/// The small window `window`, if it is one, shows how the download `id` is getting on.
pub fn watches(window: &WebviewWindow, id: u64) {
    if window.label().starts_with(DOWNLOAD) {
        let small = window.state::<Small>();
        let mut all = small.2.lock().unwrap_or_else(|e| e.into_inner());
        all.insert(window.label().to_owned(), id);
    }
}

/// Say that the downloads `ids` are finished, in a window that is there for all of them. Whether that
/// is said: not over a film, and not of those whose own window says so.
pub fn done(app: &AppHandle, ids: &[u64]) -> bool {
    let small = app.state::<Small>();
    let watched: Vec<u64> = {
        let all = small.2.lock().unwrap_or_else(|e| e.into_inner());
        all.values().copied().collect()
    };
    let ids: Vec<u64> = ids
        .iter()
        .copied()
        .filter(|id| !watched.contains(id))
        .collect();
    if ids.is_empty() {
        return true;
    }
    if crate::player::is_open(app) {
        return false;
    }
    if app.get_webview_window(DONE).is_some() {
        if let Some(Given::Done(all)) = small.lock().get_mut(DONE) {
            all.extend(&ids);
        }
        return app.emit_to(DONE, "done", &ids).is_ok();
    }
    match open(app, Given::Done(ids)) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("What is finished can't be shown: {e}");
            false
        }
    }
}

/// The small window `label` is gone.
pub fn closed(app: &AppHandle, label: &str) {
    let small = app.state::<Small>();
    small.lock().remove(label);
    let mut watched = small.2.lock().unwrap_or_else(|e| e.into_inner());
    watched.remove(label);
}

/// What the window that asks is for.
#[tauri::command]
pub fn given(window: WebviewWindow, small: State<Small>) -> Option<Given> {
    small.lock().get(window.label()).cloned()
}

/// Make the window that asks as high as what is in it.
#[tauri::command]
pub async fn fit(window: WebviewWindow, height: f64) -> Result<(), String> {
    let height = height.clamp(120.0, 720.0);
    let size = LogicalSize::new(WIDTH, height);
    window.set_size(size).map_err(|e| e.to_string())?;
    if window.label() == DONE {
        corner(&window, height);
    }
    Ok(())
}

#[tauri::command]
pub async fn close_small(window: WebviewWindow) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

/// Go on in FlowZip's own window, which can do more: choose among a ZIP's files, for one. With
/// `ask`, what this one is for is asked about there.
#[tauri::command]
pub async fn to_main(app: AppHandle, window: WebviewWindow, ask: bool) -> Result<(), String> {
    let given = app.state::<Small>().lock().remove(window.label());
    let given = given.filter(|_| ask);
    crate::show_window(&app);
    match given {
        Some(Given::Look(look)) => app.emit("offer", look),
        Some(Given::Url(url)) => app.emit("open", url),
        Some(Given::Archive { path, .. }) => app.emit("open", path),
        _ => Ok(()),
    }
    .map_err(|e| e.to_string())?;
    window.close().map_err(|e| e.to_string())
}

/// Since when FlowZip has had no window and nothing to do.
#[derive(Default)]
pub struct Idle(Option<Instant>);

impl Idle {
    /// Whether it is time to go.
    pub fn over(&mut self, app: &AppHandle, busy: bool) -> bool {
        let quiet = app.state::<Quiet>().is_on();
        let busy = busy || crate::player::is_open(app);
        if !quiet || stays(app) || busy || any(app) {
            self.0 = None;
            return false;
        }
        self.0.get_or_insert_with(Instant::now).elapsed() > PATIENCE
    }
}

/// Have the window that says the computer is about to be turned off there as long as it is so.
pub fn ask_power(app: &AppHandle, asks: bool) {
    match (asks, app.get_webview_window(POWER)) {
        (true, None) => {
            if let Err(e) = open(app, Given::Power) {
                eprintln!("Nobody can be asked: {e}");
            }
        }
        (false, Some(window)) => {
            let _ = window.close();
        }
        _ => {}
    }
}
