//! See README.md.
use std::ffi::{CStr, CString, c_char, c_void};

unsafe extern "C" {
    fn fz_attach(window: *mut c_void);
    fn fz_do(what: *const c_char, value: *const c_char);
    fn fz_state() -> *mut c_char;
    fn fz_glass(id: *const c_char, x: f64, y: f64, w: f64, h: f64, r: f64, clear: bool, shown: bool);
    fn free(p: *mut c_void);
}

fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// Ask the player for something: "open" a path, "seek" to a second, "pause", "volume" and so on.
#[tauri::command]
fn player(window: tauri::WebviewWindow, what: String, value: String) {
    let _ = window.run_on_main_thread(move || unsafe { fz_do(c(&what).as_ptr(), c(&value).as_ptr()) });
}

/// How it is, as JSON.
#[tauri::command]
async fn state(window: tauri::WebviewWindow) -> Result<serde_json::Value, String> {
    let (tell, told) = std::sync::mpsc::channel();
    let ask = move || unsafe {
        let said = fz_state();
        let _ = tell.send(CStr::from_ptr(said).to_string_lossy().into_owned());
        free(said.cast());
    };
    window.run_on_main_thread(ask).map_err(|e| e.to_string())?;
    let said = told.recv().map_err(|e| e.to_string())?;
    serde_json::from_str(&said).map_err(|e| format!("{e}: {said}"))
}

/// Where the page has a piece of glass.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn glass(window: tauri::WebviewWindow, id: String, x: f64, y: f64, w: f64, h: f64, r: f64, clear: bool, shown: bool) {
    let _ = window.run_on_main_thread(move || unsafe { fz_glass(c(&id).as_ptr(), x, y, w, h, r, clear, shown) });
}

#[tauri::command]
fn log(text: String) {
    println!("{text}");
}

fn main() {
    use tauri::Manager as _;
    tauri::Builder::default()
        .setup(|app| {
            let window = app.get_webview_window("main").ok_or("no window")?;
            unsafe { fz_attach(window.ns_window()?) };
            if let Some(path) = std::env::args().nth(1) {
                unsafe { fz_do(c"open".as_ptr(), c(&path).as_ptr()) };
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![player, state, glass, log])
        .run(tauri::generate_context!())
        .expect("the player can't start");
}
