//! FlowZip's window: `ui/` shows what [`manager::Manager`] does.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;
mod manager;
mod mark;
mod settings;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

use browser::{Ask, Inbox};
use manager::{Look, Manager, Order, Tick};
use serde_json::json;
use settings::Settings;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter as _, Manager as _, RunEvent, State, WindowEvent};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_dialog::DialogExt as _;
use tauri_plugin_notification::NotificationExt as _;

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
async fn look(manager: Shared<'_>, url: String) -> Said<Look> {
    manager.look(&url).await.map_err(said)
}

#[tauri::command]
fn add(manager: Shared, order: Order) -> Said<u64> {
    manager.add(order).map_err(said)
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
fn set(app: AppHandle, manager: Shared, settings: Settings) -> Said<()> {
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
    show_tray(&app, now.keep_running);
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

/// How to get the browser's extension.
#[tauri::command]
fn extension_page() -> Said<()> {
    const PAGE: &str = "https://github.com/Laksii-fr/FlowZip/blob/master/extension/README.md";
    tauri_plugin_opener::open_url(PAGE, None::<&str>).map_err(said)
}

#[tauri::command]
async fn choose_folder(app: AppHandle) -> Option<PathBuf> {
    app.dialog().file().blocking_pick_folder()?.into_path().ok()
}

/// Take over a download the browser hands over, or leave it to the browser.
async fn hand_over(app: AppHandle, manager: Arc<Manager>, inbox: Inbox, id: String, ask: Ask) {
    // Too late an answer is none: by then the browser has gone on with it.
    let offer = tokio::time::timeout(Duration::from_secs(20), manager.offer(ask)).await;
    let answer = match offer.unwrap_or_else(|_| Err(anyhow::anyhow!("the server took too long"))) {
        Err(e) => json!({ "ok": false, "why": said(e) }),
        Ok(look) if manager.settings().ask_browser => {
            show_window(&app);
            let shown = app.emit("offer", look);
            json!({ "ok": shown.is_ok() })
        }
        Ok(look) => match manager.add(manager.usual(&look)) {
            Ok(_) => json!({ "ok": true }),
            Err(e) => json!({ "ok": false, "why": said(e) }),
        },
    };
    inbox.answer(&id, &answer);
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
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_window(app);
        }));
    }
    let app = builder
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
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
            app.manage(manager.clone());
            app.manage(Ready::default());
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
            show_tray(app.handle(), manager.settings().keep_running);

            let app = app.handle().clone();
            std::thread::spawn(move || {
                let mut awake = None;
                loop {
                    // Once the window listens: a request waits until then.
                    if app.state::<Ready>().0.load(Relaxed) {
                        for (id, ask) in inbox.take() {
                            let (app, manager) = (app.clone(), manager.clone());
                            let work = hand_over(app, manager, inbox.clone(), id, ask);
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
                    std::thread::sleep(Duration::from_millis(250));
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            view,
            look,
            add,
            pause,
            resume,
            remove,
            set,
            defaults,
            extension_page,
            open,
            choose_folder
        ])
        .build(tauri::generate_context!())
        .expect("FlowZip can't start");
    app.run(|app, event| match event {
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::CloseRequested { api, .. },
            ..
        } if app.state::<Arc<Manager>>().settings().keep_running => {
            api.prevent_close();
            if let Some(w) = app.get_webview_window(&label) {
                let _ = w.hide();
            }
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_window(app),
        RunEvent::Exit => app.state::<Arc<Manager>>().close(),
        _ => {}
    });
}
