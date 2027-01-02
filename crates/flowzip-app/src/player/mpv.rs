//! mpv, as Windows and Linux have it: libmpv's client interface (2.x), found while FlowZip runs. Where
//! the picture goes is the system's: `windows.rs`, `linux.rs`. On a Mac `player.m` does all of this.
#![allow(unsafe_code)] // Calls to libmpv, as each says.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, Ordering::SeqCst};
use std::sync::{Mutex, OnceLock};

use libloading::Library;
use serde_json::{Map, Value};

const UNPLAYABLE: &str =
    "This file can't be played. It may be damaged, or not be a video or a song.";
const NUMBERS: [&str; 11] = [
    "time-pos",
    "duration",
    "volume",
    "speed",
    "video-rotate",
    "sub-delay",
    "sub-scale",
    "audio-delay",
    "container-fps",
    "estimated-vf-fps",
    "frame-drop-count",
];
const FLAGS: [&str; 3] = ["pause", "eof-reached", "seeking"];
const TEXTS: [&str; 13] = [
    "media-title",
    "metadata",
    "track-list",
    "sub-text",
    "sub-font",
    "sub-ass-override",
    "af",
    "hwdec-current",
    "video-codec",
    "audio-codec-name",
    "file-format",
    "width",
    "height",
];

pub type Handle = *mut c_void;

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
/// The first picture, or the first after a jump, is there.
const BEGINS: c_int = 21;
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
/// Why the last file can't be played. Its lock is held while mpv's events are taken, which only one
/// thread may do at a time.
static TROUBLE: Mutex<Option<String>> = Mutex::new(None);
/// How many files were opened.
static OPENED: AtomicU64 = AtomicU64::new(0);
/// Whether there is a picture of what was opened last: the page covers the window until then, as
/// whatever is behind it would be seen through it.
static SHOWN: AtomicBool = AtomicBool::new(false);

/// The library, which the system knows where to find.
fn library() -> Option<&'static Library> {
    static LIBRARY: OnceLock<Option<&'static Library>> = OnceLock::new();
    // It stays loaded for good.
    *LIBRARY.get_or_init(|| Some(Box::leak(Box::new(super::system::library()?))))
}

/// What `name` (ending in a zero) is in the library.
///
/// # Safety
/// `T` is what its `client.h` or `render.h` has it as.
pub unsafe fn symbol<T: Copy>(name: &[u8]) -> Option<T> {
    unsafe { library()?.get::<T>(name) }.ok().map(|s| *s)
}

fn mpv() -> Option<&'static Mpv> {
    static MPV: OnceLock<Option<Mpv>> = OnceLock::new();
    // SAFETY: declared above as `client.h` has them.
    let load = || unsafe {
        Some(Mpv {
            create: symbol(b"mpv_create\0")?,
            initialize: symbol(b"mpv_initialize\0")?,
            destroy: symbol(b"mpv_terminate_destroy\0")?,
            set_option: symbol(b"mpv_set_option_string\0")?,
            command: symbol(b"mpv_command\0")?,
            command_async: symbol(b"mpv_command_async\0")?,
            wait_event: symbol(b"mpv_wait_event\0")?,
            get: symbol(b"mpv_get_property\0")?,
            get_string: symbol(b"mpv_get_property_string\0")?,
            free: symbol(b"mpv_free\0")?,
        })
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

/// Have an engine, with `options` beside those that are the same everywhere.
pub fn start(options: &[(&str, &str)]) -> std::io::Result<Handle> {
    let wrong = || std::io::Error::other("The player can't start.");
    let mpv = mpv().ok_or_else(wrong)?;
    let everywhere = [
        ("hwdec", "auto-safe"),
        ("keep-open", "yes"),
        ("osc", "no"),
        ("osd-level", "0"),
        ("input-default-bindings", "no"),
        ("ytdl", "no"),
        ("config", "no"),
        ("volume-max", "200"),
        // Without speakers a song goes on in silence; it would be said to be damaged.
        ("audio-fallback-to-null", "yes"),
        // A download that is played may be paused for as long as the user likes.
        ("network-timeout", "0"),
        ("sub-auto", "fuzzy"),
        ("reset-on-next-file", "sub-delay"),
    ];
    // SAFETY: the engine is made, told how to be and started, in that order.
    unsafe {
        let engine = (mpv.create)();
        if engine.is_null() {
            return Err(wrong());
        }
        for (name, value) in everywhere.iter().chain(options) {
            (mpv.set_option)(engine, c(name).as_ptr(), c(value).as_ptr());
        }
        if (mpv.initialize)(engine) < 0 {
            (mpv.destroy)(engine);
            return Err(wrong());
        }
        ENGINE.store(engine, SeqCst);
        Ok(engine)
    }
}

/// The engine ends by itself, as it may need the main thread for that.
pub fn end() {
    let engine = ENGINE.swap(null_mut(), SeqCst) as usize;
    if let Some(mpv) = mpv()
        && engine != 0
    {
        // SAFETY: nobody else finds the engine any more.
        std::thread::spawn(move || unsafe { (mpv.destroy)(engine as Handle) });
    }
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
                SHOWN.store(false, SeqCst);
            }
            BEGINS => SHOWN.store(true, SeqCst),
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

pub fn has_mpv() -> bool {
    mpv().is_some()
}

pub fn run(what: &str, value: &str) {
    hear();
    if matches!(what, "open" | "stream" | "stop") {
        SHOWN.store(false, SeqCst);
    }
    match what {
        "open" => {
            let wrong = wrong_with(value);
            *TROUBLE.lock().unwrap_or_else(|e| e.into_inner()) = wrong.map(str::to_owned);
            match wrong {
                Some(_) => ask(&["stop"]),
                None => ask(&["loadfile", value]),
            }
        }
        // Beside what is opened next.
        "sound" => {
            ask(&["change-list", "audio-files", "clr", ""]);
            if !value.is_empty() {
                ask(&["change-list", "audio-files", "append", value]);
            }
        }
        "stream" => {
            *TROUBLE.lock().unwrap_or_else(|e| e.into_inner()) = None;
            ask(&["loadfile", value]);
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
    now.insert("shown".into(), SHOWN.load(SeqCst).into());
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

/// Save the picture that is shown as the PNG `path`.
pub fn shot(path: &str) {
    let words = ["screenshot-to-file", path, "video"].map(c);
    let all = [
        words[0].as_ptr(),
        words[1].as_ptr(),
        words[2].as_ptr(),
        null(),
    ];
    if let Some((mpv, e)) = engine() {
        // SAFETY: a list of strings that ends with none.
        unsafe { (mpv.command)(e, all.as_ptr()) };
    }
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
