//! Windows': mpv draws into a window of ours that lies under the page.
#![allow(unsafe_code)] // A few calls to Windows, as each says.

use std::ffi::{c_int, c_void};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicPtr, Ordering::SeqCst};

use libloading::Library;
use libloading::os::windows::{
    self, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
};
use tauri::WebviewWindow;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BLACK_BRUSH, DEFAULT_CHARSET, EnumFontFamiliesExW, GetDC, GetStockObject, LOGFONTW, ReleaseDC,
    TEXTMETRICW,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, HWND_BOTTOM, RegisterClassW, SWP_NOACTIVATE,
    SetWindowPos, WNDCLASSW, WS_CHILD, WS_DISABLED, WS_EX_NOPARENTNOTIFY, WS_VISIBLE,
};

use super::mpv;
pub use super::mpv::{has_mpv, run, shot, state, subtitles};

pub const LIBRARY: &str = "libmpv-2.dll";

/// The one beside FlowZip, never one from elsewhere on the computer.
pub fn library() -> Option<Library> {
    let file = std::env::current_exe().ok()?.with_file_name(LIBRARY);
    let from = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
    // SAFETY: libmpv does nothing when it is loaded.
    let library = unsafe { windows::Library::load_with_flags(file, from) };
    library.ok().map(Library::from)
}

/// The window mpv draws into.
static PICTURE: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

unsafe extern "system" fn nothing(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    // SAFETY: what Windows gave.
    unsafe { DefWindowProcW(w, m, a, b) }
}

/// On the main thread.
pub fn attach(window: &WebviewWindow) -> tauri::Result<()> {
    let parent: HWND = window.hwnd()?.0;
    let class = wide("FlowZipPicture");
    // SAFETY: the class has a procedure and a name that outlives the call; it is there already the
    // second time, which is as good. The parent is the window's own.
    let picture = unsafe {
        let program = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(nothing),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: program,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: GetStockObject(BLACK_BRUSH),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
        });
        CreateWindowExW(
            WS_EX_NOPARENTNOTIFY,
            class.as_ptr(),
            null(),
            // Without WS_CLIPSIBLINGS: the page lies over all of it, and nothing would be left to see.
            WS_CHILD | WS_VISIBLE | WS_DISABLED,
            0,
            0,
            1,
            1,
            parent,
            null_mut(),
            program,
            null(),
        )
    };
    if picture.is_null() {
        return Err(std::io::Error::last_os_error().into());
    }
    PICTURE.store(picture, SeqCst);
    fit(window);
    let into = (picture as isize).to_string();
    mpv::start(&[
        ("wid", &into),
        ("input-vo-keyboard", "no"),
        ("input-cursor", "no"),
        ("sub-font", "Segoe UI"),
    ])?;
    Ok(())
}

/// The picture is as large as the window, and under everything else in it.
pub fn fit(window: &WebviewWindow) {
    let picture = PICTURE.load(SeqCst);
    let Ok(parent) = window.hwnd() else { return };
    if picture.is_null() {
        return;
    }
    let mut r = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: both windows are ours; one that is gone only makes the call fail.
    unsafe {
        if GetClientRect(parent.0, &mut r) != 0 {
            SetWindowPos(
                picture,
                HWND_BOTTOM,
                0,
                0,
                r.right,
                r.bottom,
                SWP_NOACTIVATE,
            );
        }
    }
}

/// Before its window goes.
pub fn end() {
    PICTURE.store(null_mut(), SeqCst);
    mpv::end();
}

pub fn fonts() -> Vec<String> {
    unsafe extern "system" fn one(
        font: *const LOGFONTW,
        _: *const TEXTMETRICW,
        _: u32,
        all: LPARAM,
    ) -> c_int {
        // SAFETY: `all` is the list below, and the name ends within its field.
        let (name, all) = unsafe { (&(*font).lfFaceName, &mut *(all as *mut Vec<String>)) };
        let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
        let name = String::from_utf16_lossy(&name[..end]);
        // With an @ they are for writing downwards.
        if !name.starts_with('@') {
            all.push(name);
        }
        1
    }
    let mut all: Vec<String> = Vec::new();
    // SAFETY: a font description of zeros but for its characters asks for all; the screen is given back.
    unsafe {
        let mut any: LOGFONTW = std::mem::zeroed();
        any.lfCharSet = DEFAULT_CHARSET;
        let screen = GetDC(null_mut());
        EnumFontFamiliesExW(screen, &any, Some(one), (&raw mut all) as LPARAM, 0);
        ReleaseDC(null_mut(), screen);
    }
    all.sort();
    all.dedup();
    all
}

/// The page draws its panels itself.
pub fn panel(_: &str, _: [f64; 4], _: f64, _: bool) {}
