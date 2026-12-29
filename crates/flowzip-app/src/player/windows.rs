//! Windows': mpv draws into a window of ours that lies under the page.
#![allow(unsafe_code)] // libmpv's client interface (2.x) and a few calls to Windows, as each says.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicPtr, AtomicU64, Ordering::SeqCst};
use std::sync::{Mutex, OnceLock};

use libloading::os::windows::{
    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, Library,
};
use serde_json::{Map, Value};
use tauri::WebviewWindow;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BLACK_BRUSH, DEFAULT_CHARSET, EnumFontFamiliesExW, GetDC, GetStockObject, LOGFONTW, ReleaseDC,
    TEXTMETRICW,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, HWND_BOTTOM, RegisterClassW, SWP_NOACTIVATE,
    SetWindowPos, WNDCLASSW, WS_CHILD, WS_CLIPSIBLINGS, WS_DISABLED, WS_EX_NOPARENTNOTIFY,
    WS_VISIBLE,
};

const LIBRARY: &str = "libmpv-2.dll";
const UNPLAYABLE: &str =
    "This file can't be played. It may be damaged, or not be a video or a song.";
const NUMBERS: [&str; 10] = [
    "time-pos",
    "duration",
    "volume",
    "speed",
    "sub-delay",
    "sub-scale",
    "audio-delay",
    "container-fps",
    "estimated-vf-fps",
    "frame-drop-count",
];
const FLAGS: [&str; 3] = ["pause", "eof-reached", "seeking"];
const TEXTS: [&str; 11] = [
    "media-title",
    "track-list",
    "sub-text",
    "sub-font",
    "sub-ass-override",
    "hwdec-current",
    "video-codec",
    "audio-codec-name",
    "file-format",
    "width",
    "height",
];

type Handle = *mut c_void;

#[repr(C)]
struct Event {
    id: c_int,
    error: c_int,
    about: u64,
    data: *mut c_void,
}
#[repr(C)]
struct Ended {
    reason: c_int,
    error: c_int,
}
const NOTHING: c_int = 0;
const FILE_ENDED: c_int = 7;
const FILE_LOADED: c_int = 8;
const BY_ERROR: c_int = 4;
const FORMAT_FLAG: c_int = 3;
const FORMAT_DOUBLE: c_int = 5;

/// What is used of libmpv. All of it may be called from any thread.
struct Mpv {
    create: unsafe extern "C" fn() -> Handle,
    initialize: unsafe extern "C" fn(Handle) -> c_int,
    destroy: unsafe extern "C" fn(Handle),
    set_option: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    command: unsafe extern "C" fn(Handle, *const *const c_char) -> c_int,
    command_async: unsafe extern "C" fn(Handle, u64, *const *const c_char) -> c_int,
    wait_event: unsafe extern "C" fn(Handle, f64) -> *const Event,
    get: unsafe extern "C" fn(Handle, *const c_char, c_int, *mut c_void) -> c_int,
    get_string: unsafe extern "C" fn(Handle, *const c_char) -> *mut c_char,
    free: unsafe extern "C" fn(*mut c_void),
}

static ENGINE: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
/// The window mpv draws into.
static PICTURE: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
/// Why the last file can't be played. Its lock is held while mpv's events are taken, which only one
/// thread may do at a time.
static TROUBLE: Mutex<Option<String>> = Mutex::new(None);
/// How many files were opened.
static OPENED: AtomicU64 = AtomicU64::new(0);

/// The one beside FlowZip, never one from elsewhere on the computer.
fn mpv() -> Option<&'static Mpv> {
    static MPV: OnceLock<Option<Mpv>> = OnceLock::new();
    let load = || {
        let file = std::env::current_exe().ok()?.with_file_name(LIBRARY);
        let from = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
        // SAFETY: libmpv does nothing when it is loaded, and it stays loaded for good; what is taken
        // from it is declared as its `client.h` has it.
        unsafe {
            let lib = Box::leak(Box::new(Library::load_with_flags(file, from).ok()?));
            Some(Mpv {
                create: *lib.get(b"mpv_create\0").ok()?,
                initialize: *lib.get(b"mpv_initialize\0").ok()?,
                destroy: *lib.get(b"mpv_terminate_destroy\0").ok()?,
                set_option: *lib.get(b"mpv_set_option_string\0").ok()?,
                command: *lib.get(b"mpv_command\0").ok()?,
                command_async: *lib.get(b"mpv_command_async\0").ok()?,
                wait_event: *lib.get(b"mpv_wait_event\0").ok()?,
                get: *lib.get(b"mpv_get_property\0").ok()?,
                get_string: *lib.get(b"mpv_get_property_string\0").ok()?,
                free: *lib.get(b"mpv_free\0").ok()?,
            })
        }
    };
    MPV.get_or_init(load).as_ref()
}

fn engine() -> Option<(&'static Mpv, Handle)> {
    let engine = ENGINE.load(SeqCst);
    if engine.is_null() {
        return None;
    }
    Some((mpv()?, engine))
}

fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// mpv takes `words`, and does them after those before.
fn ask(words: &[&str]) {
    let Some((mpv, engine)) = engine() else {
        return;
    };
    let words: Vec<_> = words.iter().map(|w| c(w)).collect();
    let mut all: Vec<_> = words.iter().map(|w| w.as_ptr()).collect();
    all.push(null());
    // SAFETY: a list of strings that ends with none; mpv copies them.
    unsafe { (mpv.command_async)(engine, 0, all.as_ptr()) };
}

/// Take what mpv has to say. It stops listening once a thousand answers wait for somebody.
fn hear() {
    let Some((mpv, engine)) = engine() else {
        return;
    };
    let mut trouble = TROUBLE.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        // SAFETY: an event is good until the next is asked for, which only this does, under the lock.
        let event = unsafe { &*(mpv.wait_event)(engine, 0.0) };
        match event.id {
            NOTHING => break,
            FILE_LOADED => {
                *trouble = None;
                OPENED.fetch_add(1, SeqCst);
            }
            // SAFETY: the data of this kind of event.
            FILE_ENDED if unsafe { (*event.data.cast::<Ended>()).reason } == BY_ERROR => {
                *trouble = Some(UNPLAYABLE.to_owned());
            }
            _ => {}
        }
    }
}

/// What is wrong with the file at `path` before anybody tries to play it.
fn wrong_with(path: &str) -> Option<&'static str> {
    let path = Path::new(path);
    match std::fs::metadata(path) {
        Err(_) => Some("The file was moved or deleted."),
        Ok(m) if m.is_dir() => Some("This is a folder, not a video or a song."),
        Ok(_) if std::fs::File::open(path).is_err() => {
            Some("FlowZip isn't allowed to read this file.")
        }
        Ok(m) if m.len() == 0 => Some("This file is empty."),
        Ok(_) => None,
    }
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
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_DISABLED,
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
    let mpv = mpv().ok_or_else(|| std::io::Error::other("The player isn't there."))?;
    let into = (picture as isize).to_string();
    let options = [
        ("wid", into.as_str()),
        ("hwdec", "auto-safe"),
        ("keep-open", "yes"),
        ("osc", "no"),
        ("osd-level", "0"),
        ("input-default-bindings", "no"),
        ("input-vo-keyboard", "no"),
        ("input-cursor", "no"),
        ("ytdl", "no"),
        ("config", "no"),
        ("volume-max", "200"),
        ("sub-auto", "fuzzy"),
        ("reset-on-next-file", "sub-delay"),
        ("sub-font", "Segoe UI"),
    ];
    // SAFETY: the engine is made, told how to be and started, in that order.
    unsafe {
        let engine = (mpv.create)();
        if engine.is_null() {
            return Err(std::io::Error::other("The player can't start.").into());
        }
        for (name, value) in options {
            (mpv.set_option)(engine, c(name).as_ptr(), c(value).as_ptr());
        }
        if (mpv.initialize)(engine) < 0 {
            (mpv.destroy)(engine);
            return Err(std::io::Error::other("The player can't start.").into());
        }
        ENGINE.store(engine, SeqCst);
    }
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

/// Before its window goes: mpv ends by itself, as it may need the main thread for that.
pub fn end() {
    PICTURE.store(null_mut(), SeqCst);
    let engine = ENGINE.swap(null_mut(), SeqCst) as usize;
    if let Some(mpv) = mpv()
        && engine != 0
    {
        // SAFETY: nobody else finds the engine any more.
        std::thread::spawn(move || unsafe { (mpv.destroy)(engine as Handle) });
    }
}

pub fn has_mpv() -> bool {
    mpv().is_some()
}

pub fn run(what: &str, value: &str) {
    hear();
    match what {
        "open" => {
            let wrong = wrong_with(value);
            *TROUBLE.lock().unwrap_or_else(|e| e.into_inner()) = wrong.map(str::to_owned);
            match wrong {
                Some(_) => ask(&["stop"]),
                None => ask(&["loadfile", value]),
            }
        }
        "stop" => {
            *TROUBLE.lock().unwrap_or_else(|e| e.into_inner()) = None;
            ask(&["stop"]);
        }
        "seek" => ask(&["seek", value, "absolute"]),
        "skip" => ask(&["seek", value, "relative+exact"]),
        "frame" => ask(&["frame-step"]),
        _ => ask(&["set", what, value]), // pause, volume, speed, sid, aid, sub-delay...
    }
}

pub fn state() -> Value {
    hear();
    let mut now = Map::new();
    now.insert("opened".into(), OPENED.load(SeqCst).into());
    now.insert("engine".into(), "mpv".into());
    if let Some((mpv, engine)) = engine() {
        for name in NUMBERS {
            let mut d = 0f64;
            // SAFETY: mpv writes the kind of value it is asked for.
            let said =
                unsafe { (mpv.get)(engine, c(name).as_ptr(), FORMAT_DOUBLE, (&raw mut d).cast()) };
            // Not what is no number.
            if said >= 0 && d.is_finite() {
                now.insert(name.into(), d.into());
            }
        }
        for name in FLAGS {
            let mut on: c_int = 0;
            // SAFETY: as above.
            let said =
                unsafe { (mpv.get)(engine, c(name).as_ptr(), FORMAT_FLAG, (&raw mut on).cast()) };
            if said >= 0 {
                now.insert(name.into(), (on == 1).into());
            }
        }
        for name in TEXTS {
            // SAFETY: a string of mpv's or none, which is given back to it.
            unsafe {
                let said = (mpv.get_string)(engine, c(name).as_ptr());
                if !said.is_null() {
                    let text = CStr::from_ptr(said).to_string_lossy().into_owned();
                    now.insert(name.into(), text.into());
                    (mpv.free)(said.cast());
                }
            }
        }
    }
    let trouble = TROUBLE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(trouble) = &*trouble {
        now.insert("error".into(), trouble.clone().into());
    }
    now.into()
}

/// Show the subtitles in the file at `path`: what is wrong with it, or nothing.
pub fn subtitles(path: &str) -> String {
    if let Some(wrong) = wrong_with(path) {
        return wrong.to_owned();
    }
    let words = ["sub-add", path, "select"].map(c);
    let all = [
        words[0].as_ptr(),
        words[1].as_ptr(),
        words[2].as_ptr(),
        null(),
    ];
    // SAFETY: a list of strings that ends with none.
    let added = engine().is_some_and(|(mpv, e)| unsafe { (mpv.command)(e, all.as_ptr()) } >= 0);
    match added {
        true => String::new(),
        false => "There are no subtitles in it.".to_owned(),
    }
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
