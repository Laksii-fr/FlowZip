//! The Mac's: `player.m`, with mpv or, without it, what macOS plays by itself.
#![allow(unsafe_code)] // `player.m` is called, always on the main thread, with strings that outlive the call.

use std::ffi::{CStr, CString, c_char, c_void};

use tauri::WebviewWindow;

unsafe extern "C" {
    fn fz_attach(window: *mut c_void);
    fn fz_has_mpv() -> bool;
    fn fz_do(what: *const c_char, value: *const c_char);
    fn fz_state() -> *mut c_char;
    fn fz_fonts() -> *mut c_char;
    fn fz_subtitles(path: *const c_char) -> *mut c_char;
    fn fz_shot(path: *const c_char);
    fn fz_panel(id: *const c_char, x: f64, y: f64, w: f64, h: f64, r: f64, shown: bool);
    fn free(p: *mut c_void);
}

fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// The text `player.m` made, which is ours to free.
unsafe fn text(said: *mut c_char) -> String {
    let text = unsafe { CStr::from_ptr(said) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(said.cast()) };
    text
}

pub fn attach(window: &WebviewWindow) -> tauri::Result<()> {
    unsafe { fz_attach(window.ns_window()?) };
    Ok(())
}

pub fn has_mpv() -> bool {
    unsafe { fz_has_mpv() }
}

pub fn run(what: &str, value: &str) {
    unsafe { fz_do(c(what).as_ptr(), c(value).as_ptr()) };
}

pub fn state() -> serde_json::Value {
    serde_json::from_str(&unsafe { text(fz_state()) }).unwrap_or_default()
}

pub fn fonts() -> Vec<String> {
    let all = unsafe { text(fz_fonts()) };
    all.lines().map(str::to_owned).collect()
}

/// Show the subtitles in the file at `path`: what is wrong with it, or nothing.
pub fn subtitles(path: &str) -> String {
    unsafe { text(fz_subtitles(c(path).as_ptr())) }
}

/// Save the picture that is shown as the PNG `path`.
pub fn shot(path: &str) {
    unsafe { fz_shot(c(path).as_ptr()) };
}

pub fn panel(id: &str, [x, y, w, h]: [f64; 4], r: f64, shown: bool) {
    unsafe { fz_panel(c(id).as_ptr(), x, y, w, h, r, shown) };
}

/// The picture grows with the window by itself.
pub fn fit(_: &WebviewWindow) {}

/// mpv stays for the next window.
pub fn end() {}
