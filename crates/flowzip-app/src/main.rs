//! FlowZip's window: `ui/` shows what [`manager::Manager`] does.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;
mod convert;
mod copied;
mod extension;
mod feeds;
#[cfg(any(windows, test))]
mod filetypes;
mod history;
mod hub;
mod manager;
mod mark;
mod menu;
mod peek;
mod pictures;
mod player;
mod queues;
mod remote;
mod report;
mod settings;
mod small;
mod stream;
#[cfg(test)]
mod tests;
mod tidy;
mod torrents;
#[cfg(debug_assertions)]
mod trial;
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
use small::{Given, Idle, Quiet, Resident, Small};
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

/// Whether FlowZip's own window is there to be told things.
#[derive(Default)]
struct Ready(AtomicBool);

#[tauri::command]
fn view(
    window: tauri::WebviewWindow,
    ready: State<Ready>,
    manager: Shared,
) -> Said<serde_json::Value> {
    // A small one may be there first.
    if window.label() == "main" {
        ready.0.store(true, Relaxed);
    }
    manager.view(|v| serde_json::to_value(v)).map_err(said)
}

#[tauri::command]
async fn look(manager: Shared<'_>, url: String, password: Option<String>) -> Said<Look> {
    manager.look(&url, password).await.map_err(said)
}

#[tauri::command]
fn add(window: tauri::WebviewWindow, manager: Shared, order: Order) -> Said<u64> {
    let id = manager.add(order).map_err(said)?;
    small::watches(&window, id);
    Ok(id)
}

/// What files and folders come to, before they are made into a ZIP.
#[tauri::command]
async fn gather(manager: Shared<'_>, paths: Vec<PathBuf>) -> Said<Gathered> {
    manager.gather(paths).await.map_err(said)
}

/// Make another video or song of a finished download.
#[tauri::command]
fn convert(manager: Shared, id: u64, make: convert::Make) -> Said<u64> {
    manager.convert(id, make).map_err(said)
}

/// What the last look through the folders found: nothing else is deleted for it.
#[derive(Default)]
struct Tidied(Mutex<Vec<PathBuf>>);

#[tauri::command]
async fn tidy(manager: Shared<'_>, tidied: State<'_, Tidied>) -> Said<Vec<tidy::Found>> {
    let found = manager.tidy().await;
    *tidied.0.lock().unwrap_or_else(|e| e.into_inner()) =
        found.iter().map(|f| f.path.clone()).collect();
    Ok(found)
}

/// Move `paths`, which [`tidy`] found, to the trash. How many were.
#[tauri::command]
async fn tidy_trash(tidied: State<'_, Tidied>, paths: Vec<PathBuf>) -> Said<usize> {
    let found = tidied.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let paths: Vec<_> = paths
        .into_iter()
        .filter(|p| found.contains(p) && p.is_file())
        .collect();
    let count = paths.len();
    let gone = tokio::task::spawn_blocking(move || trash::delete_all(paths)).await;
    gone.map_err(said)?.map_err(said)?;
    Ok(count)
}

type Phone<'a> = State<'a, Arc<remote::Remote>>;

/// Have the page for a phone, under a new name, or not.
#[tauri::command]
async fn remote_on(
    manager: Shared<'_>,
    remote: Phone<'_>,
    on: bool,
) -> Said<Option<(String, String)>> {
    let mut settings = manager.settings();
    settings.remote = match on {
        true => Some(flowzip_tools::partserve::random_name().map_err(said)?),
        false => None,
    };
    manager.set(settings).map_err(said)?;
    remote.follow(&manager).await.map_err(said)?;
    Ok(remote.address())
}

#[tauri::command]
fn remote_address(remote: Phone) -> Option<(String, String)> {
    remote.address()
}

/// Take files out of the user's own ZIP, and put others in.
#[tauri::command]
fn change_zip(
    manager: Shared,
    path: PathBuf,
    without: Vec<String>,
    sources: Vec<PathBuf>,
    password: Option<String>,
) -> Said<u64> {
    manager
        .change_zip(path, without, sources, password)
        .map_err(said)
}

#[tauri::command]
fn rescue(manager: Shared, path: PathBuf) -> Said<u64> {
    manager.rescue(&path).map_err(said)
}

/// The archive that is being tested.
#[derive(Default)]
struct Testing(Mutex<Option<Arc<flowzip::unpack::Unpacking>>>);

/// Read all of an archive: how many files are whole, and which aren't. How far it is, is said as
/// "tested". None: it was stopped.
#[tauri::command]
async fn test_archive(
    app: AppHandle,
    testing: State<'_, Testing>,
    path: PathBuf,
    password: Option<String>,
) -> Said<Option<(u64, Vec<String>)>> {
    use flowzip::unpack::End;
    let test = Arc::new(flowzip::care::test(path, password));
    let one = |new| {
        std::mem::replace(
            &mut *testing.0.lock().unwrap_or_else(|e| e.into_inner()),
            new,
        )
    };
    if let Some(before) = one(Some(test.clone())) {
        before.stop();
    }
    loop {
        match test.end() {
            Some(End::Done(bad)) => return Ok(Some((test.files(), bad))),
            Some(End::Stopped) => return Ok(None),
            Some(End::Failed(why)) => return Err(why),
            None => {}
        }
        let (done, all) = test.progress();
        let _ = app.emit("tested", done as f64 / all.unwrap_or(0).max(1) as f64);
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
}

#[tauri::command]
fn stop_test(testing: State<Testing>) {
    if let Some(test) = testing.0.lock().unwrap_or_else(|e| e.into_inner()).take() {
        test.stop();
    }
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
    if now.remote != before.remote {
        // As when all settings are put back.
        let (manager, remote) = (
            Arc::clone(&manager),
            app.state::<Arc<remote::Remote>>().inner().clone(),
        );
        tauri::async_runtime::spawn(async move {
            let _ = remote.follow(&manager).await;
        });
    }
    if now.theme != before.theme {
        dress(&app, &now);
    }
    show_tray(&app, small::stays(&app) || app.state::<Quiet>().is_on());
    Ok(())
}

/// How the windows are to look; None: as the system does.
pub fn theme(settings: &Settings) -> Option<tauri::Theme> {
    match settings.theme.as_str() {
        "light" => Some(tauri::Theme::Light),
        "dark" => Some(tauri::Theme::Dark),
        _ => None,
    }
}

/// Have all windows look as `settings` say. They follow the app: a window with a look of its own
/// keeps that whatever the app's is, and on Windows all pages share the last one that was given.
fn dress(app: &AppHandle, settings: &Settings) {
    app.set_theme(theme(settings));
    player::stay_dark(app);
}

/// What a window shows before its page is there: the page's own ground (`--ground` in
/// `ui/style.css`).
pub fn ground(window: &tauri::WebviewWindow) {
    let colour = match window.theme() {
        Ok(tauri::Theme::Dark) => tauri::window::Color(27, 28, 32, 255),
        _ => tauri::window::Color(255, 255, 255, 255),
    };
    let _ = window.set_background_color(Some(colour));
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
    let well = tick.ended.iter().chain(&tick.extracted).all(|e| e.1);
    let quits = settings.quit_when_done && tick.all_done && well && !small::any_archive(app);
    let shown = settings.show_done
        && !quits
        && tick.then == Then::Nothing
        && !tick.finished.is_empty()
        && small::done(app, &tick.finished);
    if settings.notify {
        // Those that went well are in a window of their own, if there is one.
        for (name, well) in tick.ended.iter().filter(|e| !(shown && e.1)) {
            let title = match well {
                true => "Download finished",
                false => "Download failed",
            };
            let note = app.notification().builder().title(title).body(name);
            let _ = note.show();
        }
        // Its own window says it, where it has one.
        for (name, well) in tick.extracted.iter().filter(|_| !small::any_archive(app)) {
            let title = match well {
                true => "Archive extracted",
                false => "Archive couldn't be extracted",
            };
            let note = app.notification().builder().title(title).body(name);
            let _ = note.show();
        }
    }
    if quits {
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

/// Play a download: in FlowZip's player where there is one, and there also before it is finished.
#[tauri::command]
async fn play(
    app: AppHandle,
    manager: Shared<'_>,
    streams: State<'_, stream::Streams>,
    id: u64,
) -> Said<()> {
    let Some(path) = manager.whole(id) else {
        let (url, sound) = streams.url(&manager, id).await.map_err(said)?;
        let sound = sound.map(String::from).unwrap_or_default();
        return player::play_on_its_way(&app, id, url.as_str(), sound);
    };
    if !path.exists() {
        return Err(format!("{} was moved or deleted.", path.display()));
    }
    player::play(&app, &path)
}

#[tauri::command]
async fn details(manager: Shared<'_>, id: u64) -> Said<serde_json::Value> {
    manager.details(id).await.map_err(said)
}

#[tauri::command]
async fn tune(manager: Shared<'_>, id: u64, tune: torrents::Tune) -> Said<()> {
    manager.tune(id, tune).await;
    Ok(())
}

#[tauri::command]
async fn pick_files(manager: Shared<'_>, id: u64, picked: Vec<String>) -> Said<()> {
    manager.pick(id, picked).await.map_err(said)
}

#[tauri::command]
async fn about_torrent(manager: Shared<'_>, id: u64, what: String, text: String) -> Said<usize> {
    manager.about_torrent(id, &what, &text).await.map_err(said)
}

#[tauri::command]
async fn ban(manager: Shared<'_>, id: u64, address: String) -> Said<()> {
    manager.ban(id, &address).await.map_err(said)
}

#[tauri::command]
async fn make_torrent(manager: Shared<'_>, from: PathBuf, trackers: String) -> Said<PathBuf> {
    manager.make_torrent(&from, &trackers).await.map_err(said)
}

/// Download several videos of a list: what each is called and its page.
#[tauri::command]
fn add_videos(
    manager: Shared,
    picked: Vec<(String, String)>,
    height: u32,
    queue: Option<u64>,
) -> Said<usize> {
    manager.add_videos(picked, height, queue).map_err(said)
}

/// Download several links as usual. Answered at once: there can be hundreds.
#[tauri::command]
async fn add_links(
    app: AppHandle,
    manager: Shared<'_>,
    links: Vec<String>,
    queue: Option<u64>,
) -> Said<()> {
    let manager = Arc::clone(&manager);
    tauri::async_runtime::spawn(async move {
        let missed = manager.add_all(&links, queue).await;
        if missed > 0 {
            let said = format!("{missed} of {} links couldn't be downloaded.", links.len());
            let _ = app.emit("said", said);
        }
    });
    Ok(())
}

type Feeding<'a> = State<'a, Arc<feeds::Feeds>>;

#[tauri::command]
fn feeds(feeds: Feeding) -> Vec<feeds::Feed> {
    feeds.all()
}

#[tauri::command]
async fn feed_add(
    feeds: Feeding<'_>,
    manager: Shared<'_>,
    url: String,
) -> Said<(feeds::Feed, Vec<feeds::Entry>)> {
    feeds.add(&url, &manager.net()).await.map_err(said)
}

#[tauri::command]
fn feed_set(feeds: Feeding, feed: feeds::Feed) {
    feeds.set(feed);
}

#[tauri::command]
fn feed_remove(feeds: Feeding, id: u64) {
    feeds.remove(id);
}

/// Look at all feeds now. How many were downloaded.
#[tauri::command]
async fn feeds_look(feeds: Feeding<'_>, manager: Shared<'_>) -> Said<usize> {
    Ok(feeds.look(&manager, true).await)
}

/// A file with addresses torrents are to have nothing to do with.
#[tauri::command]
async fn choose_blocklist(app: AppHandle) -> Option<PathBuf> {
    app.dialog().file().blocking_pick_file()?.into_path().ok()
}

/// The films to go on with.
#[tauri::command]
fn unfinished(history: State<history::History>) -> Vec<history::Seen> {
    history.unfinished()
}

#[tauri::command]
fn forget_watched(history: State<history::History>, path: Option<PathBuf>) {
    history.forget(path.as_deref());
}

/// Play one of [`unfinished`].
#[tauri::command]
async fn play_file(app: AppHandle, path: PathBuf) -> Said<()> {
    player::play(&app, &path)
}

/// A small picture of the finished film or photo `id`, if one can be made: a few at a time.
#[tauri::command]
async fn picture(manager: Shared<'_>, id: u64) -> Said<Option<String>> {
    static FEW: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let Some(path) = manager.whole(id) else {
        return Ok(None);
    };
    let ffmpeg = manager.videos.ffmpeg();
    let _turn = FEW.acquire().await.map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || pictures::of(&path, ffmpeg))
        .await
        .map_err(|e| e.to_string())
}

/// Drag what was downloaded out of the window, as from a folder: it is copied to where it is
/// dropped. Said again with "dragged" once it was dropped, or wasn't.
#[tauri::command]
async fn drag_out(window: tauri::WebviewWindow, manager: Shared<'_>, id: u64) -> Said<()> {
    let path = manager.whole(id).ok_or("It isn't finished.")?;
    if !path.exists() {
        return Err(format!("{} was moved or deleted.", path.display()));
    }
    let (told, done) = tokio::sync::oneshot::channel();
    let from = window.clone();
    let start = move || {
        #[cfg(target_os = "linux")]
        let handle = from.gtk_window().map_err(said);
        #[cfg(not(target_os = "linux"))]
        let handle = Ok::<_, String>(from.clone());
        let started = handle.and_then(|handle| {
            let picture = drag::Image::Raw(include_bytes!("../icons/files/dragged.png").to_vec());
            let over = move |_, _| {
                let _ = from.emit_to(from.label(), "dragged", ());
            };
            let item = drag::DragItem::Files(vec![path]);
            drag::start_drag(&handle, item, picture, over, drag::Options::default()).map_err(said)
        });
        let _ = told.send(started);
    };
    window.run_on_main_thread(start).map_err(said)?;
    done.await.map_err(said)?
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
    news.look(&manager.settings(), true).await.map_err(said)
}

/// What is new in this version, on FlowZip's website.
#[tauri::command]
async fn patch_notes(news: News<'_>) -> Said<()> {
    news.notes().map_err(said)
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

/// Where Windows has the user choose what opens archives, videos, songs, torrents and magnet links.
#[tauri::command]
fn default_apps() -> Said<()> {
    tauri_plugin_opener::open_url(
        "ms-settings:defaultapps?registeredAppUser=FlowZip",
        None::<&str>,
    )
    .map_err(said)
}

/// Archives, videos, songs, .torrent files and magnet links the system had FlowZip open, until the
/// window is there to show them. Nothing is extracted or downloaded before the user says so.
#[derive(Default)]
struct Opened(Mutex<Vec<String>>, Mutex<Clicks>);

/// Keep those of `args` that FlowZip opens, as the window wants them: a magnet link or a path.
/// What was chosen in the right-click menu is kept apart. Whether all of it has small windows of its
/// own, so that FlowZip's isn't needed.
fn opened(app: &AppHandle, args: impl IntoIterator<Item = String>, cwd: &Path) -> bool {
    let args: Vec<String> = args.into_iter().collect();
    if let Some((click, paths)) = Click::of(&args, cwd) {
        let state = app.state::<Opened>();
        let mut clicks = state.1.lock().unwrap_or_else(|e| e.into_inner());
        clicks.add(click, paths);
        return click != Click::Zip;
    }
    let found = args.into_iter().filter_map(|arg| to_open(&arg, cwd));
    let found: Vec<String> = found.collect();
    let small = !found.is_empty() && found.iter().all(|f| has_own_window(f));
    let state = app.state::<Opened>();
    let mut all = state.0.lock().unwrap_or_else(|e| e.into_inner());
    all.extend(found);
    small
}

/// Whether what [`to_open`] found is a video or a song.
fn is_film(found: &str) -> bool {
    let path = Path::new(found);
    path.is_absolute() && player::plays(path)
}

/// Whether what [`to_open`] found is shown in a small window or the player, not in FlowZip's.
fn has_own_window(found: &str) -> bool {
    is_archive(found) || is_film(found)
}

/// Whether what [`to_open`] found is an archive, not a torrent.
fn is_archive(found: &str) -> bool {
    let path = Path::new(found);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.is_absolute() && flowzip::unpack::is_archive(&name)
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
    let named = torrent
        || player::plays(&path)
        || flowzip::unpack::is_archive(&path.file_name()?.to_string_lossy());
    (named && path.is_file()).then(|| path.to_string_lossy().into_owned())
}

/// Do what was chosen in the right-click menu.
async fn clicked(app: AppHandle, manager: Arc<Manager>, all: Vec<(Click, PathBuf)>) {
    let (zip, extract): (Vec<_>, Vec<_>) = all.into_iter().partition(|(c, _)| *c == Click::Zip);
    let mut started = Vec::new();
    for (click, path) in extract {
        let here = click == Click::Here;
        match manager.extract(&path, here).await {
            Ok(Some(id)) => started.push(id),
            // The window asks for the password, or says what is wrong.
            Ok(None) | Err(_) => show_small(&app, Given::Archive { path, here }),
        }
    }
    if !started.is_empty() {
        show_small(&app, Given::Watch(started));
    }
    if !zip.is_empty() {
        while !app.state::<Ready>().0.load(Relaxed) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let paths: Vec<_> = zip.into_iter().map(|(_, path)| path).collect();
        let _ = app.emit("zip", paths);
    }
}

fn show_small(app: &AppHandle, given: Given) {
    if let Err(e) = small::open(app, given) {
        eprintln!("The small window can't be shown: {e}");
    }
}

#[tauri::command]
async fn choose_folder(app: AppHandle) -> Option<PathBuf> {
    app.dialog().file().blocking_pick_folder()?.into_path().ok()
}

/// Do what the browser's extension asks.
async fn serve(app: AppHandle, manager: Arc<Manager>, inbox: Inbox, id: String, what: Request) {
    // A browser that uses FlowZip finds it running the next time.
    if !matches!(what, Request::List) {
        app.state::<Resident>().set();
        if app.state::<Quiet>().is_on() {
            show_tray(&app, true);
        }
    }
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
            let missed = manager.add_all(&links, None).await;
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
            if args
                .iter()
                .any(|a| a == small::QUIETLY || a == small::BACKGROUND)
            {
                return;
            }
            if !opened(app, args.into_iter().skip(1), Path::new(&cwd)) {
                show_window(app);
            }
        }));
    }
    let app = builder
        // Before the setup: a Mac may say what to open first.
        .manage(Opened::default())
        .manage(Small::default())
        .manage(Quiet::new(
            std::env::args().any(|a| a == small::QUIETLY || a == small::BACKGROUND),
        ))
        .manage(Resident::new(
            std::env::args().any(|a| a == small::QUIETLY || a == small::BACKGROUND),
        ))
        // At login FlowZip waits in the background for the browser, without its window.
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args([small::BACKGROUND])
                .build(),
        )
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
            // What opens at login is as the settings say, and starts FlowZip as this version does.
            if real {
                let login = app.autolaunch();
                let done = match manager.settings().open_at_login {
                    true => login.enable(),
                    false if login.is_enabled().unwrap_or(false) => login.disable(),
                    false => Ok(()),
                };
                if let Err(e) = done {
                    eprintln!("What opens at login is unchanged: {e}");
                }
            }
            app.manage(manager.clone());
            extension::refresh(&data);
            app.manage(Data(data.clone(), real));
            app.manage(Ready::default());
            app.manage(stream::Streams::default());
            app.manage(Testing::default());
            app.manage(Tidied::default());
            app.manage(history::History::open(&data));
            let feeds = Arc::new(feeds::Feeds::open(&data));
            app.manage(feeds.clone());
            {
                let manager = manager.clone();
                tauri::async_runtime::spawn(async move {
                    loop {
                        tokio::time::sleep(Duration::from_secs(20)).await;
                        feeds.look(&manager, false).await;
                    }
                });
            }
            copied::watch(app.handle().clone(), manager.clone());
            tauri::async_runtime::spawn(tidy::watch(manager.clone()));
            let remote = Arc::new(remote::Remote::default());
            app.manage(remote.clone());
            {
                let manager = manager.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = remote.follow(&manager).await {
                        eprintln!("The page for a phone isn't there: {e}");
                    }
                });
            }
            let news = Arc::new(Updates::new(app.handle().clone(), &data));
            app.manage(news.clone());
            if real {
                let manager = manager.clone();
                tauri::async_runtime::spawn(async move {
                    // Not while everything starts.
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    news.care(|| manager.settings()).await;
                });
            }
            let told = app.handle().clone();
            app.manage(Arc::new(Hub::new(move || {
                let _ = told.emit("apps", ());
            })));
            let here = std::env::current_dir().unwrap_or_default();
            let small = opened(app.handle(), std::env::args().skip(1), &here);
            // A Mac said so before.
            let before = app.state::<Opened>();
            let before = before.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let small = small || (!before.is_empty() && before.iter().all(|f| has_own_window(f)));
            if small {
                small::set_quiet(app.handle(), true);
            }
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
            show_tray(app.handle(), quiet || small::stays(app.handle()));
            // Not made by Tauri itself ("create": false), which can't know whether it is to be seen.
            let main = app.config().app.windows[0].clone();
            dress(app.handle(), &manager.settings());
            let main = tauri::WebviewWindowBuilder::from_config(app.handle(), &main)?
                .visible(!quiet)
                .decorations(framed())
                .build()?;
            ground(&main);
            #[cfg(debug_assertions)]
            trial::begin(app.handle());

            // The browser's requests: looked for often, and from the start, not once the window
            // is there. The browser's download waits meanwhile.
            {
                let (app, manager, inbox) = (app.handle().clone(), manager.clone(), inbox.clone());
                app.manage(inbox.clone());
                std::thread::spawn(move || {
                    let mut beat: Option<std::time::Instant> = None;
                    loop {
                        if beat.is_none_or(|b| b.elapsed() >= browser::BEAT) {
                            inbox.beat();
                            beat = Some(std::time::Instant::now());
                        }
                        for (id, ask) in inbox.take() {
                            let (app, manager) = (app.clone(), manager.clone());
                            let work = serve(app, manager, inbox.clone(), id, ask);
                            tauri::async_runtime::spawn(work);
                        }
                        std::thread::sleep(Duration::from_millis(20));
                    }
                });
            }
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
                    let state = app.state::<Opened>();
                    // Archives and films have windows of their own, which wait for nothing.
                    let (films, archives): (Vec<String>, Vec<String>) = {
                        let mut all = state.0.lock().unwrap_or_else(|e| e.into_inner());
                        let (own, rest) = all.drain(..).partition(|f| has_own_window(f));
                        *all = rest;
                        let own: Vec<String> = own;
                        own.into_iter().partition(|f| is_film(f))
                    };
                    // There is one player: of several, the first is played.
                    if let Some(film) = films.into_iter().next() {
                        let app = app.clone();
                        std::thread::spawn(move || player::play_opened(&app, Path::new(&film)));
                    }
                    for path in archives {
                        let (path, here) = (path.into(), false);
                        show_small(&app, Given::Archive { path, here });
                    }
                    let clicks = state.1.lock().unwrap_or_else(|e| e.into_inner()).take();
                    if !clicks.is_empty() {
                        let work = clicked(app.clone(), manager.clone(), clicks);
                        tauri::async_runtime::spawn(work);
                    }
                    // Once the window listens: what is to be opened waits until then.
                    if app.state::<Ready>().0.load(Relaxed) {
                        let files =
                            std::mem::take(&mut *state.0.lock().unwrap_or_else(|e| e.into_inner()));
                        for file in files {
                            let _ = app.emit("open", file);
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
            report::report_facts,
            report::report,
            browsers,
            place_extension,
            open_browser,
            show_extension,
            open,
            ready,
            open_ready,
            drag_out,
            picture,
            play,
            #[cfg(debug_assertions)]
            trial::trial,
            #[cfg(debug_assertions)]
            trial::trial_wait,
            player::player_do,
            player::player_open,
            player::player_list,
            player::player_shot,
            player::player_on_top,
            unfinished,
            details,
            tune,
            pick_files,
            about_torrent,
            ban,
            make_torrent,
            choose_blocklist,
            convert,
            tidy,
            tidy_trash,
            remote_on,
            remote_address,
            change_zip,
            rescue,
            test_archive,
            stop_test,
            add_videos,
            add_links,
            feeds,
            feed_add,
            feed_set,
            feed_remove,
            feeds_look,
            forget_watched,
            play_file,
            player::player_state,
            player::player_fonts,
            player::player_subtitles,
            player::player_panel,
            player::choose_subtitles,
            peek,
            stop_peek,
            update,
            look_for_update,
            install_update,
            patch_notes,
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
            let stays = small::stays(app);
            let plays = player::is_open(app);
            // A download that has a window of its own goes on, and so does a film.
            if stays || plays || small::any(app) {
                api.prevent_close();
                if let Some(w) = app.get_webview_window(&label) {
                    let _ = w.hide();
                }
                small::set_quiet(app, !stays);
            } else {
                player::end(app);
            }
        }
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::Focused(true),
            ..
        } if label == "main" => app.state::<Arc<Updates>>().is_back(),
        // Else what shows while it is made larger, and before a page is there, is as it was.
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::ThemeChanged(_),
            ..
        } if label != player::LABEL => {
            if let Some(w) = app.get_webview_window(&label) {
                ground(&w);
            }
        }
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::Resized(_),
            ..
        } if label == player::LABEL => player::resized(app),
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::CloseRequested { api, .. },
            ..
        } if label == player::LABEL => {
            api.prevent_close();
            player::put_away(app);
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
            // It isn't there yet while FlowZip starts.
            if !opened(app, urls.into_iter().map(String::from), Path::new("/")) {
                show_window(app);
            }
        }
        RunEvent::Exit => {
            // The browser starts FlowZip again for its next download.
            if let Some(inbox) = app.try_state::<Inbox>() {
                inbox.asleep();
            }
            app.state::<Arc<Manager>>().close()
        }
        _ => {}
    });
}

#[cfg(test)]
#[test]
fn only_archives_torrents_and_films_are_opened() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("a film.TORRENT");
    std::fs::write(&file, "").unwrap();
    let path = file.to_string_lossy().into_owned();
    let url = url::Url::from_file_path(&file).unwrap().to_string();
    let open = |arg: &str| to_open(arg, tmp.path());
    let zip = tmp.path().join("b.Zip");
    std::fs::write(&zip, "").unwrap();
    assert_eq!(open("b.Zip").as_deref(), zip.to_str());
    let film = tmp.path().join("हिन्दी film.MP4");
    std::fs::write(&film, "").unwrap();
    assert_eq!(open("हिन्दी film.MP4").as_deref(), film.to_str());
    assert!(is_film(film.to_str().unwrap()) && has_own_window(zip.to_str().unwrap()));
    assert!(!is_film(zip.to_str().unwrap()) && !has_own_window(&path));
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
