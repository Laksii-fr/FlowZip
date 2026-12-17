//! FlowZip's window: `ui/` shows what [`manager::Manager`] does.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;
mod extension;
mod hub;
mod manager;
mod mark;
mod menu;
mod peek;
mod queues;
mod settings;
mod small;
#[cfg(test)]
mod tests;
mod torrents;
mod updates;
mod videos;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use browser::{Ask, Inbox, Request};
use hub::{Act, Hub};
use manager::{Gathered, Look, Manager, Order, PackOrder, Tick};
use menu::{Click, Clicks};
use queues::{Mode, Queue, Then};
use serde_json::json;
use settings::Settings;
use small::{Given, Idle, Quiet, Small};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter as _, Manager as _, RunEvent, State, WindowEvent};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_dialog::DialogExt as _;
use tauri_plugin_notification::NotificationExt as _;
use updates::Updates;

type Shared<'a> = State<'a, Arc<Manager>>;
/// An error's text goes to the window.
type Said<T> = Result<T, String>;

fn said(e: impl Into<anyhow::Error>) -> String {
    format!("{:#}", e.into())
}

/// Whether the window is there to be told things.
#[derive(Default)]
struct Ready(AtomicBool);

#[tauri::command]
fn view(ready: State<Ready>, manager: Shared) -> Said<serde_json::Value> {
    ready.0.store(true, Relaxed);
    manager.view(|v| serde_json::to_value(v)).map_err(said)
}

#[tauri::command]
async fn look(manager: Shared<'_>, url: String, password: Option<String>) -> Said<Look> {
    manager.look(&url, password).await.map_err(said)
}

#[tauri::command]
fn add(manager: Shared, order: Order) -> Said<u64> {
    manager.add(order).map_err(said)
}

/// What files and folders come to, before they are made into a ZIP.
#[tauri::command]
async fn gather(manager: Shared<'_>, paths: Vec<PathBuf>) -> Said<Gathered> {
    manager.gather(paths).await.map_err(said)
}

#[tauri::command]
fn pack(manager: Shared, order: PackOrder) -> Said<u64> {
    manager.pack(order).map_err(said)
}

/// Files, or folders, of the user's choice.
#[tauri::command]
async fn choose_sources(app: AppHandle, folders: bool) -> Vec<PathBuf> {
    let dialog = app.dialog().file();
    let chosen = match folders {
        true => dialog.blocking_pick_folders(),
        false => dialog.blocking_pick_files(),
    };
    let chosen = chosen.into_iter().flatten();
    chosen.filter_map(|p| p.into_path().ok()).collect()
}

#[tauri::command]
fn pause(manager: Shared, id: u64) {
    manager.pause(id);
}

#[tauri::command]
fn resume(manager: Shared, id: u64) {
    manager.resume(id);
}

#[tauri::command]
async fn remove(manager: Shared<'_>, id: u64, files: bool) -> Said<()> {
    manager.remove(id, files).await.map_err(said)
}

#[tauri::command]
fn queue_add(manager: Shared, name: String, mode: Mode) -> Said<u64> {
    manager.queue_add(&name, mode).map_err(said)
}

#[tauri::command]
fn queue_set(manager: Shared, queue: Queue) -> Said<()> {
    manager.queue_set(&queue).map_err(said)
}

#[tauri::command]
fn queue_run(manager: Shared, id: u64, on: bool) -> Said<()> {
    manager.queue_run(id, on).map_err(said)
}

#[tauri::command]
fn queue_remove(manager: Shared, id: u64) {
    manager.queue_remove(id);
}

#[tauri::command]
fn assign(manager: Shared, id: u64, queue: Option<u64>) -> Said<()> {
    manager.assign(id, queue).map_err(said)
}

#[tauri::command]
fn set_then(manager: Shared, id: u64, then: Then) {
    manager.set_then(id, then);
}

/// Turn the computer off at once, or not at all.
#[tauri::command]
fn power(manager: Shared, go: bool) {
    manager.power(go);
}

#[tauri::command]
fn set(app: AppHandle, manager: Shared, data: State<Data>, settings: Settings) -> Said<()> {
    let before = manager.settings();
    manager.set(settings).map_err(said)?;
    let now = manager.settings();
    if now.open_at_login != before.open_at_login {
        let login = app.autolaunch();
        let done = match now.open_at_login {
            true => login.enable(),
            false => login.disable(),
        };
        if let Err(e) = done {
            let _ = manager.set(before);
            return Err(format!("FlowZip can't change what opens at login: {e}"));
        }
    }
    if now.menu != before.menu
        && data.1
        && let Err(e) = menu::show(now.menu)
    {
        let _ = manager.set(before);
        return Err(format!("Windows' right-click menu can't be changed: {e}"));
    }
    show_tray(&app, now.keep_running || app.state::<Quiet>().is_on());
    Ok(())
}

/// The settings as they were when FlowZip was new; downloads go where they went.
#[tauri::command]
fn defaults(manager: Shared) -> Settings {
    Settings {
        folder: manager.settings().folder,
        ..Settings::default()
    }
}

const TRAY: &str = "tray";

/// The icon FlowZip is reached by while its window is closed.
fn show_tray(app: &AppHandle, on: bool) {
    if let Some(tray) = app.tray_by_id(TRAY) {
        let _ = tray.set_visible(on);
    }
}

fn show_window(app: &AppHandle) {
    small::set_quiet(app, false);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Say what ended, as the settings have it.
fn tell(app: &AppHandle, tick: &Tick, settings: &Settings) {
    if settings.notify {
        for (name, well) in &tick.ended {
            let title = match well {
                true => "Download finished",
                false => "Download failed",
            };
            let note = app.notification().builder().title(title).body(name);
            let _ = note.show();
        }
    }
    if settings.quit_when_done && tick.all_done && tick.ended.iter().all(|e| e.1) {
        app.exit(0);
    }
}

/// Do what was to be done once downloads were. Whether FlowZip is to close.
fn then(app: &AppHandle, tick: &Tick) -> bool {
    for (path, reveal) in &tick.open {
        let done = match reveal {
            true => tauri_plugin_opener::reveal_item_in_dir(path),
            false => tauri_plugin_opener::open_path(path, None::<&str>),
        };
        if let Err(e) = done {
            let _ = app.emit("said", format!("{}: {e}", path.display()));
        }
    }
    match tick.then {
        Then::Nothing | Then::Open | Then::Folder => false,
        Then::Quit => true,
        what => match queues::power(what) {
            Ok(()) => what != Then::Sleep,
            Err(e) => {
                show_window(app);
                let _ = app.emit("said", format!("The computer can't do that: {e}"));
                false
            }
        },
    }
}

/// Keeps the computer from going to sleep for as long as it is there.
fn stay_awake() -> Option<keepawake::KeepAwake> {
    let mut awake = keepawake::Builder::default();
    awake.idle(true).reason("Downloading").app_name("FlowZip");
    awake.create().ok()
}

/// Open what was downloaded, or show it in its folder.
#[tauri::command]
fn open(manager: Shared, id: u64, reveal: bool) -> Said<()> {
    let path = manager.path(id).ok_or("It is no longer in the list.")?;
    if !path.exists() {
        return Err(format!("{} was moved or deleted.", path.display()));
    }
    if reveal {
        tauri_plugin_opener::reveal_item_in_dir(path).map_err(said)
    } else {
        tauri_plugin_opener::open_path(path, None::<&str>).map_err(said)
    }
}

/// The most files [`ready`] answers with: the rest are found by their names.
const READY_SHOWN: usize = 300;

/// The finished files of a ZIP that is still being extracted: those with `search` in their names,
/// and how many those are.
#[tauri::command]
async fn ready(manager: Shared<'_>, id: u64, search: String) -> Said<(Vec<(String, u64)>, usize)> {
    let folder = manager.ready_in(id).ok_or("It is no longer in the list.")?;
    let files = tauri::async_runtime::spawn_blocking(move || flowzip::ready(&folder)).await;
    let mut files = files.map_err(said)?.map_err(said)?;
    let search = search.to_lowercase();
    files.retain(|(name, _)| name.to_lowercase().contains(&search));
    let found = files.len();
    files.truncate(READY_SHOWN);
    Ok((files, found))
}

/// Open the finished file `name` ([`ready`]).
#[tauri::command]
fn open_ready(manager: Shared, id: u64, name: String) -> Said<()> {
    let folder = manager.ready_in(id).ok_or("It is no longer in the list.")?;
    let plain = |c| matches!(c, std::path::Component::Normal(_));
    let path: PathBuf = folder
        .components()
        .chain(Path::new(&name).components())
        .collect();
    if !Path::new(&name).components().all(plain) || !path.is_file() {
        return Err(format!("{} was moved or deleted.", path.display()));
    }
    tauri_plugin_opener::open_path(path, None::<&str>).map_err(said)
}

/// Open the file `name` in the archive `url` without extracting the rest. One that the window is to
/// look into itself is answered with: an archive, or a torrent.
#[tauri::command]
async fn peek(
    manager: Shared<'_>,
    url: url::Url,
    name: String,
    password: Option<String>,
) -> Said<Option<PathBuf>> {
    let archive = url.to_file_path();
    let archive = archive.map_err(|()| "The archive can't be opened.")?;
    let manager = manager.inner().clone();
    let take = move || manager.peeks.take_out(&archive, &name, password);
    let taken = tauri::async_runtime::spawn_blocking(take).await;
    let Some(path) = taken.map_err(said)?.map_err(said)? else {
        return Ok(None);
    };
    if to_open(&path.to_string_lossy(), Path::new("/")).is_some() {
        return Ok(Some(path));
    }
    tauri_plugin_opener::open_path(path, None::<&str>).map_err(said)?;
    Ok(None)
}

#[tauri::command]
fn stop_peek(manager: Shared) {
    manager.peeks.stop();
}

type News<'a> = State<'a, Arc<Updates>>;

#[tauri::command]
fn update(news: News) -> updates::View {
    news.view()
}

#[tauri::command]
async fn look_for_update(news: News<'_>, manager: Shared<'_>) -> Said<()> {
    news.look(&manager.settings()).await.map_err(said)
}

#[tauri::command]
async fn install_update(news: News<'_>) -> Said<()> {
    news.install().await.map_err(said)
}

/// How the tools for videos are.
#[tauri::command]
fn video_tools(manager: Shared) -> videos::Tools {
    manager.videos.tools()
}

#[tauri::command]
async fn get_video_tools(manager: Shared<'_>) -> Said<()> {
    manager.get_tools().await.map_err(said)
}

type Apps<'a> = State<'a, Arc<Hub>>;

#[tauri::command]
fn apps(hub: Apps) -> hub::View {
    hub.view()
}

/// Ask anew what is installed and what is new.
#[tauri::command]
async fn apps_look(hub: Apps<'_>) -> Said<()> {
    let hub = hub.inner().clone();
    let look = tauri::async_runtime::spawn_blocking(move || hub.look());
    look.await.map_err(said)?.map_err(said)
}

/// Find out what the list doesn't say of an app: its installer's size, for one.
#[tauri::command]
async fn app_more(hub: Apps<'_>, manager: Shared<'_>, id: String) -> Said<()> {
    let (asked, of) = (hub.inner().clone(), id.clone());
    let source = tauri::async_runtime::spawn_blocking(move || asked.source(&of));
    if let Some(url) = source.await.map_err(said)?
        && let Some(size) = manager.size_of(&url).await
    {
        hub.set_size(&id, size);
    }
    Ok(())
}

#[tauri::command]
fn apps_run(hub: Apps, act: Act, ids: Vec<String>) {
    hub.run(act, &ids);
}

#[tauri::command]
fn apps_stop(hub: Apps) {
    hub.stop();
}

/// Open the page of an app's maker, or that of the package manager there isn't.
#[tauri::command]
fn app_page(hub: Apps, id: String) -> Said<()> {
    let tool = match () {
        () if cfg!(windows) => "https://apps.microsoft.com/detail/9nblggh4nns1",
        () if cfg!(target_os = "macos") => "https://brew.sh",
        () => "https://flathub.org/setup",
    };
    let page = match id.as_str() {
        "" => Some(tool),
        id => hub.page(id),
    };
    let page = page.ok_or("It isn't in the list.")?;
    tauri_plugin_opener::open_url(page, None::<&str>).map_err(said)
}

/// Where this run keeps its data, and whether that is the real one's ([`main`]).
struct Data(PathBuf, bool);

/// The browsers the extension can go into.
#[tauri::command]
async fn browsers(data: State<'_, Data>) -> Said<Vec<extension::Found>> {
    Ok(extension::browsers(&data.0))
}

/// Have everything ready for the extension to be loaded: its folder, and the browsers, one of
/// which may be new, knowing of FlowZip. Where the folder is.
#[tauri::command]
async fn place_extension(data: State<'_, Data>) -> Said<PathBuf> {
    if data.1 {
        browser::register(&data.0).map_err(said)?;
    }
    extension::place(&data.0).map_err(said)
}

#[tauri::command]
async fn open_browser(id: String) -> Said<()> {
    extension::open(&id).map_err(said)
}

/// Show the extension's folder, to be dragged from.
#[tauri::command]
fn show_extension(data: State<Data>) -> Said<()> {
    let folder = extension::place(&data.0).map_err(said)?;
    tauri_plugin_opener::reveal_item_in_dir(folder).map_err(said)
}

/// How to get the browser's extension.
#[tauri::command]
fn extension_page() -> Said<()> {
    const PAGE: &str = "https://github.com/Laksii-fr/FlowZip/blob/master/extension/README.md";
    tauri_plugin_opener::open_url(PAGE, None::<&str>).map_err(said)
}

/// An archive or a .torrent file of the user's choice.
#[tauri::command]
async fn choose_file(app: AppHandle) -> Option<PathBuf> {
    let mut types = flowzip::unpack::TYPES.to_vec();
    types.push("torrent");
    let files = app.dialog().file();
    let files = files.add_filter("Archives and torrents", &types);
    files.blocking_pick_file()?.into_path().ok()
}

/// Where Windows has the user choose what opens archives, torrents and magnet links.
#[tauri::command]
fn default_apps() -> Said<()> {
    tauri_plugin_opener::open_url(
        "ms-settings:defaultapps?registeredAppUser=FlowZip",
        None::<&str>,
    )
    .map_err(said)
}

/// Archives, .torrent files and magnet links the system had FlowZip open, until the window is there
/// to show them. Nothing is extracted or downloaded before the user says so.
#[derive(Default)]
struct Opened(Mutex<Vec<String>>, Mutex<Clicks>);

/// Keep those of `args` that FlowZip opens, as the window wants them: a magnet link or a path.
/// What was chosen in the right-click menu is kept apart.
fn opened(app: &AppHandle, args: impl IntoIterator<Item = String>, cwd: &Path) {
    let args: Vec<String> = args.into_iter().collect();
    if let Some((click, paths)) = Click::of(&args, cwd) {
        let state = app.state::<Opened>();
        let mut clicks = state.1.lock().unwrap_or_else(|e| e.into_inner());
        return clicks.add(click, paths);
    }
    let found = args.into_iter().filter_map(|arg| to_open(&arg, cwd));
    let state = app.state::<Opened>();
    state
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .extend(found);
}

fn to_open(arg: &str, cwd: &Path) -> Option<String> {
    let magnet = arg
        .get(..8)
        .is_some_and(|a| a.eq_ignore_ascii_case("magnet:?"));
    if magnet {
        return Some(arg.to_owned());
    }
    let url = arg.starts_with("file:").then(|| arg.parse::<url::Url>());
    let path = match url {
        Some(url) => url.ok()?.to_file_path().ok()?,
        None => cwd.join(arg),
    };
    let torrent = path.extension()?.eq_ignore_ascii_case("torrent");
    let named = torrent || flowzip::unpack::is_archive(&path.file_name()?.to_string_lossy());
    (named && path.is_file()).then(|| path.to_string_lossy().into_owned())
}

/// Do what was chosen in the right-click menu.
async fn clicked(app: AppHandle, manager: Arc<Manager>, all: Vec<(Click, PathBuf)>) {
    let (zip, extract): (Vec<_>, Vec<_>) = all.into_iter().partition(|(c, _)| *c == Click::Zip);
    for (click, path) in extract {
        let _ = match manager.extract(&path, click == Click::Here).await {
            Ok(true) => Ok(()),
            // The window asks for the password.
            Ok(false) => app.emit("open", path),
            Err(e) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                app.emit("said", format!("{name}: {}", said(e)))
            }
        };
    }
    if !zip.is_empty() {
        let paths: Vec<_> = zip.into_iter().map(|(_, path)| path).collect();
        let _ = app.emit("zip", paths);
    }
}

#[tauri::command]
async fn choose_folder(app: AppHandle) -> Option<PathBuf> {
    app.dialog().file().blocking_pick_folder()?.into_path().ok()
}

/// Do what the browser's extension asks.
async fn serve(app: AppHandle, manager: Arc<Manager>, inbox: Inbox, id: String, what: Request) {
    let ok = json!({ "ok": true });
    let answer = match what {
        Request::Download(ask) => take_over(&app, &manager, ask).await,
        Request::List => manager.brief(),
        Request::Pause(id) => {
            manager.pause(id);
            ok
        }
        Request::Resume(id) => {
            manager.resume(id);
            ok
        }
        // Its window looks at it, however long that takes.
        Request::Show(url) => {
            json!({ "ok": small::open(&app, Given::Url(url)).is_ok() })
        }
        Request::Links(links) => {
            // Answered at once: there can be hundreds.
            inbox.answer(&id, &ok);
            let missed = manager.add_all(&links).await;
            if missed > 0 {
                let said = format!("{missed} of {} links couldn't be downloaded.", links.len());
                let _ = app.emit("said", said);
            }
            return;
        }
    };
    inbox.answer(&id, &answer);
}

/// Take over a download the browser hands over, or leave it to the browser.
async fn take_over(app: &AppHandle, manager: &Arc<Manager>, ask: Ask) -> serde_json::Value {
    // Too late an answer is none: by then the browser has gone on with it.
    let offer = tokio::time::timeout(Duration::from_secs(20), manager.offer(ask)).await;
    match offer.unwrap_or_else(|_| Err(anyhow::anyhow!("the server took too long"))) {
        Err(e) => json!({ "ok": false, "why": said(e) }),
        Ok(look) if manager.settings().ask_browser => {
            let shown = small::open(app, Given::Look(Box::new(look)));
            json!({ "ok": shown.is_ok() })
        }
        Ok(look) => match manager.add(manager.usual(&look)) {
            Ok(_) => json!({ "ok": true }),
            Err(e) => json!({ "ok": false, "why": said(e) }),
        },
    }
}

/// Whether the system draws the title bar. On Windows FlowZip has its own (`ui/window.js`); on a Mac
/// the system's buttons lie over it.
pub fn framed() -> bool {
    !cfg!(windows)
}

fn main() {
    if browser::called(&std::env::args().collect::<Vec<_>>()) {
        if let Err(e) = browser::serve() {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    // A run with data of its own (FLOWZIP_DATA) is a try, beside the real one and its browsers.
    let real = std::env::var_os("FLOWZIP_DATA").is_none();
    let mut builder = tauri::Builder::default();
    if real {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            // A browser that didn't find FlowZip awake: its request is seen to all the same.
            if args.iter().any(|a| a == small::QUIETLY) {
                return;
            }
            opened(app, args.into_iter().skip(1), Path::new(&cwd));
            show_window(app);
        }));
    }
    let app = builder
        // Before the setup: a Mac may say what to open first.
        .manage(Opened::default())
        .manage(Small::default())
        .manage(Quiet::new(std::env::args().any(|a| a == small::QUIETLY)))
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            // FLOWZIP_DATA: a folder of its own, to try things without touching the real list.
            let data = match std::env::var_os("FLOWZIP_DATA") {
                Some(dir) => dir.into(),
                None => app.path().app_data_dir()?,
            };
            // Not every Linux says where downloads go (xdg-user-dirs).
            let paths = app.path();
            let folder = paths
                .download_dir()
                .or_else(|_| paths.home_dir().map(|home| home.join("Downloads")))?;
            let rt = tauri::async_runtime::handle().inner().clone();
            let manager = Arc::new(Manager::open(&data, folder, rt)?);
            let inbox = Inbox::new(&data)?;
            if real && let Err(e) = browser::register(&data) {
                eprintln!("Not every browser knows of FlowZip: {e}");
            }
            if real && let Err(e) = menu::show(manager.settings().menu) {
                eprintln!("FlowZip isn't in the right-click menu: {e}");
            }
            app.manage(manager.clone());
            extension::refresh(&data);
            app.manage(Data(data.clone(), real));
            app.manage(Ready::default());
            let news = Arc::new(Updates::new(app.handle().clone()));
            app.manage(news.clone());
            if real {
                let manager = manager.clone();
                tauri::async_runtime::spawn(async move {
                    loop {
                        // Not while everything starts.
                        tokio::time::sleep(Duration::from_secs(8)).await;
                        news.care(&manager.settings()).await;
                        tokio::time::sleep(Duration::from_secs(30 * 60)).await;
                    }
                });
            }
            let told = app.handle().clone();
            app.manage(Arc::new(Hub::new(move || {
                let _ = told.emit("apps", ());
            })));
            let here = std::env::current_dir().unwrap_or_default();
            opened(app.handle(), std::env::args().skip(1), &here);
            let open = MenuItem::with_id(app, "open", "Open FlowZip", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let mut tray = TrayIconBuilder::with_id(TRAY)
                .menu(&Menu::with_items(app, &[&open, &quit])?)
                .tooltip("FlowZip")
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "quit" => app.exit(0),
                    _ => show_window(app),
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            let quiet = app.state::<Quiet>().is_on();
            show_tray(app.handle(), quiet || manager.settings().keep_running);
            // Not made by Tauri itself ("create": false), which can't know whether it is to be seen.
            let main = app.config().app.windows[0].clone();
            tauri::WebviewWindowBuilder::from_config(app.handle(), &main)?
                .visible(!quiet)
                .decorations(framed())
                .build()?;

            let app = app.handle().clone();
            std::thread::spawn(move || {
                let mut awake = None;
                let mut cared = std::time::Instant::now();
                let mut idle = Idle::default();
                loop {
                    // Not while everything starts, and then now and again.
                    if cared.elapsed() > Duration::from_secs(60) {
                        cared = std::time::Instant::now();
                        let manager = manager.clone();
                        tauri::async_runtime::spawn(async move { manager.care().await });
                    }
                    // Once the window listens: a request waits until then.
                    if app.state::<Ready>().0.load(Relaxed) {
                        for (id, ask) in inbox.take() {
                            let (app, manager) = (app.clone(), manager.clone());
                            let work = serve(app, manager, inbox.clone(), id, ask);
                            tauri::async_runtime::spawn(work);
                        }
                        let state = app.state::<Opened>();
                        let files =
                            std::mem::take(&mut *state.0.lock().unwrap_or_else(|e| e.into_inner()));
                        for file in files {
                            let _ = app.emit("open", file);
                        }
                        let clicks = state.1.lock().unwrap_or_else(|e| e.into_inner()).take();
                        if !clicks.is_empty() {
                            let work = clicked(app.clone(), manager.clone(), clicks);
                            tauri::async_runtime::spawn(work);
                        }
                    }
                    let tick = manager.tick();
                    if tick.changed {
                        let _ = manager.view(|v| app.emit("view", v));
                    }
                    let settings = manager.settings();
                    match tick.running && settings.keep_awake {
                        true if awake.is_none() => awake = stay_awake(),
                        true => {}
                        false => awake = None,
                    }
                    tell(&app, &tick, &settings);
                    small::ask_power(&app, tick.asks);
                    if then(&app, &tick) || idle.over(&app, tick.busy || tick.asks) {
                        app.exit(0);
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            view,
            look,
            add,
            gather,
            pack,
            choose_sources,
            pause,
            resume,
            remove,
            queue_add,
            queue_set,
            queue_run,
            queue_remove,
            assign,
            set_then,
            power,
            small::given,
            small::fit,
            small::close_small,
            small::to_main,
            set,
            defaults,
            extension_page,
            browsers,
            place_extension,
            open_browser,
            show_extension,
            open,
            ready,
            open_ready,
            peek,
            stop_peek,
            update,
            look_for_update,
            install_update,
            choose_folder,
            choose_file,
            default_apps,
            video_tools,
            get_video_tools,
            apps,
            apps_look,
            app_more,
            apps_run,
            apps_stop,
            app_page
        ])
        .build(tauri::generate_context!())
        .expect("FlowZip can't start");
    app.run(|app, event| match event {
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::CloseRequested { api, .. },
            ..
        } if label == "main" => {
            let stays = app.state::<Arc<Manager>>().settings().keep_running;
            // A download that has a window of its own goes on.
            if stays || small::any(app) {
                api.prevent_close();
                if let Some(w) = app.get_webview_window(&label) {
                    let _ = w.hide();
                }
                small::set_quiet(app, !stays);
            }
        }
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::Destroyed,
            ..
        } => small::closed(app, &label),
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_window(app),
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            opened(app, urls.into_iter().map(String::from), Path::new("/"));
            // Not there yet while FlowZip starts.
            show_window(app);
        }
        RunEvent::Exit => app.state::<Arc<Manager>>().close(),
        _ => {}
    });
}

#[cfg(test)]
#[test]
fn only_archives_and_torrents_are_opened() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("a film.TORRENT");
    std::fs::write(&file, "").unwrap();
    let path = file.to_string_lossy().into_owned();
    let url = url::Url::from_file_path(&file).unwrap().to_string();
    let open = |arg: &str| to_open(arg, tmp.path());
    let zip = tmp.path().join("b.Zip");
    std::fs::write(&zip, "").unwrap();
    assert_eq!(open("b.Zip").as_deref(), zip.to_str());
    std::fs::write(tmp.path().join("notes.txt"), "").unwrap();
    assert_eq!(open("MAGNET:?xt=x").as_deref(), Some("MAGNET:?xt=x"));
    for arg in [path.as_str(), url.as_str(), "a film.TORRENT"] {
        assert_eq!(open(arg).as_deref(), Some(path.as_str()), "{arg}");
    }
    for arg in [
        "notes.txt",
        "--hidden",
        "gone.torrent",
        "https://a.test/b.torrent",
        "é",
        "",
    ] {
        assert_eq!(open(arg), None, "{arg}");
    }
}
