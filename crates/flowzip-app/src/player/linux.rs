//! Linux': mpv draws into a widget that lies under the page, through its render interface.
#![allow(unsafe_code)] // libmpv's render interface and OpenGL, as each says.

use std::cell::RefCell;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use gtk::glib;
use gtk::prelude::*;
use libloading::Library;
use tauri::WebviewWindow;

use super::mpv::{self, Handle};
pub use super::mpv::{has_mpv, run, shot, state, subtitles};

type Context = *mut c_void;
type GetAddress = unsafe extern "C" fn(*const c_char) -> *mut c_void;

#[repr(C)]
struct Param {
    kind: c_int,
    data: *mut c_void,
}
#[repr(C)]
struct GlInit {
    get_proc_address: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    ctx: *mut c_void,
    /// Only libmpv.so.1 looks at it.
    extra_extensions: *const c_char,
}
#[repr(C)]
struct GlFbo {
    fbo: c_int,
    w: c_int,
    h: c_int,
    internal_format: c_int,
}
const API_TYPE: c_int = 1;
const GL_INIT: c_int = 2;
const GL_FBO: c_int = 3;
const FLIP_Y: c_int = 4;
const NEW_FRAME: u64 = 1;
const DRAW_FRAMEBUFFER_BINDING: u32 = 0x8CA6;
const LC_NUMERIC: c_int = 1;

#[derive(Clone, Copy)]
struct Render {
    create: unsafe extern "C" fn(*mut Context, Handle, *mut Param) -> c_int,
    render: unsafe extern "C" fn(Context, *mut Param) -> c_int,
    callback: unsafe extern "C" fn(Context, Option<unsafe extern "C" fn(*mut c_void)>, *mut c_void),
    update: unsafe extern "C" fn(Context) -> u64,
    free: unsafe extern "C" fn(Context),
    integer: unsafe extern "C" fn(u32, *mut c_int),
}

/// The widget mpv draws into, and what it draws with.
struct Picture {
    area: gtk::GLArea,
    with: Render,
    context: Context,
}

thread_local! {
    /// On the main thread, the only one that draws.
    static PICTURE: RefCell<Option<Picture>> = const { RefCell::new(None) };
}

unsafe extern "C" {
    fn setlocale(category: c_int, locale: *const c_char) -> *mut c_char;
}

/// The system's: FlowZip's packages ask for it.
pub fn library() -> Option<Library> {
    let names = ["libmpv.so.2", "libmpv.so.1"];
    // SAFETY: libmpv does nothing when it is loaded.
    names.iter().find_map(|n| unsafe { Library::new(*n) }.ok())
}

/// Where OpenGL's `name` is: asked of what GTK made the context with.
unsafe extern "C" fn address(_: *mut c_void, name: *const c_char) -> *mut c_void {
    static GL: OnceLock<Option<(GetAddress, &'static Library)>> = OnceLock::new();
    let gl = GL.get_or_init(|| {
        let wayland =
            gtk::gdk::Display::default().is_some_and(|d| d.type_().name() == "GdkWaylandDisplay");
        let (file, ask): (_, &[u8]) = match wayland {
            true => ("libEGL.so.1", b"eglGetProcAddress\0"),
            false => ("libGL.so.1", b"glXGetProcAddressARB\0"),
        };
        // SAFETY: both have been this for as long as there are any.
        unsafe {
            let library: &'static Library = Box::leak(Box::new(Library::new(file).ok()?));
            Some((*library.get::<GetAddress>(ask).ok()?, library))
        }
    });
    let Some((ask, library)) = gl else {
        return null_mut();
    };
    // SAFETY: a name that ends in a zero, from mpv or below.
    unsafe {
        let found = ask(name);
        if !found.is_null() {
            return found;
        }
        let name = CStr::from_ptr(name).to_bytes_with_nul();
        let own = library.get::<*mut c_void>(name);
        own.map_or(null_mut(), |s| s.try_as_raw_ptr().unwrap_or(null_mut()))
    }
}

/// mpv has something new, says a thread of its own.
unsafe extern "C" fn news(_: *mut c_void) {
    glib::MainContext::default().spawn_with_priority(glib::Priority::DEFAULT, async {
        PICTURE.with_borrow(|p| {
            if let Some(p) = p {
                // SAFETY: the context is there for as long as the picture.
                if unsafe { (p.with.update)(p.context) } & NEW_FRAME != 0 {
                    p.area.queue_render();
                }
            }
        });
    });
}

fn draw(area: &gtk::GLArea) {
    PICTURE.with_borrow(|p| {
        let Some(p) = p else { return };
        let scale = area.scale_factor();
        let mut fbo = GlFbo {
            fbo: 0,
            w: area.allocated_width() * scale,
            h: area.allocated_height() * scale,
            internal_format: 0,
        };
        let mut flip: c_int = 1;
        // SAFETY: GTK has made its context the current one, with the widget's buffer; what the list
        // points to is there until mpv has drawn.
        unsafe {
            (p.with.integer)(DRAW_FRAMEBUFFER_BINDING, &mut fbo.fbo);
            let mut with = [
                param(GL_FBO, &mut fbo),
                param(FLIP_Y, &mut flip),
                param::<c_int>(0, null_mut()),
            ];
            (p.with.render)(p.context, with.as_mut_ptr());
        }
    });
}

fn param<T>(kind: c_int, data: *mut T) -> Param {
    Param {
        kind,
        data: data.cast(),
    }
}

/// On the main thread.
pub fn attach(window: &WebviewWindow) -> tauri::Result<()> {
    let wrong = |what: &str| std::io::Error::other(format!("The player can't draw: {what}."));
    let all = window.default_vbox()?;
    let page = all.children().into_iter();
    let page = page.filter(|w| w.type_().name().contains("WebView")).last();
    let page = page.ok_or_else(|| wrong("its page isn't there"))?;

    let area = gtk::GLArea::new();
    area.set_auto_render(false);
    let layers = gtk::Overlay::new();
    layers.add(&area);
    all.remove(&page);
    layers.add_overlay(&page);
    all.pack_start(&layers, true, true, 0);
    layers.show_all();
    // Now, not once it is seen: a film opened before there is anything to draw on gets no picture.
    area.realize();
    area.make_current();
    if let Some(e) = area.error() {
        return Err(wrong(e.message()).into());
    }

    // SAFETY: mpv wants numbers written as C has them, and says so by not starting. The render
    // interface is declared above as `render.h` and `render_gl.h` have it, OpenGL's function as `gl.h`
    // has it; the lists end with a zero.
    let picture = unsafe {
        setlocale(LC_NUMERIC, c"C".as_ptr());
        let integer = address(null_mut(), c"glGetIntegerv".as_ptr());
        if integer.is_null() {
            return Err(wrong("there is no OpenGL").into());
        }
        let load = || {
            Some(Render {
                create: mpv::symbol(b"mpv_render_context_create\0")?,
                render: mpv::symbol(b"mpv_render_context_render\0")?,
                callback: mpv::symbol(b"mpv_render_context_set_update_callback\0")?,
                update: mpv::symbol(b"mpv_render_context_update\0")?,
                free: mpv::symbol(b"mpv_render_context_free\0")?,
                integer: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(u32, *mut c_int)>(
                    integer,
                ),
            })
        };
        let with = load().ok_or_else(|| wrong("this mpv is too old"))?;
        let engine = mpv::start(&[("vo", "libmpv"), ("sub-font", "sans-serif")])?;
        let mut gl = GlInit {
            get_proc_address: address,
            ctx: null_mut(),
            extra_extensions: null(),
        };
        let mut params = [
            param(API_TYPE, c"opengl".as_ptr().cast_mut()),
            param(GL_INIT, &mut gl),
            param::<c_int>(0, null_mut()),
        ];
        let mut context = null_mut();
        let made = (with.create)(&mut context, engine, params.as_mut_ptr());
        if made < 0 {
            mpv::end();
            return Err(wrong(&format!("mpv says {made}")).into());
        }
        (with.callback)(context, Some(news), null_mut());
        Picture {
            area: area.clone(),
            with,
            context,
        }
    };
    PICTURE.set(Some(picture));
    area.connect_render(|area, _| {
        draw(area);
        glib::Propagation::Stop
    });
    // It has another size.
    area.connect_resize(|area, _, _| area.queue_render());
    Ok(())
}

/// The widget grows with the window by itself.
pub fn fit(_: &WebviewWindow) {}

/// Before its window goes. mpv wants its picture gone before itself.
pub fn end() {
    if let Some(p) = PICTURE.take() {
        p.area.make_current();
        // SAFETY: nobody else finds the context any more.
        unsafe { (p.with.free)(p.context) };
    }
    mpv::end();
}

pub fn fonts() -> Vec<String> {
    let said = std::process::Command::new("fc-list")
        .args([":", "family"])
        .output();
    let said = said.map(|o| o.stdout).unwrap_or_default();
    // A family's other names follow its first.
    let mut all: Vec<String> = String::from_utf8_lossy(&said)
        .lines()
        .filter_map(|l| l.split(',').next())
        .map(|n| n.trim().replace('\\', ""))
        .filter(|n| !n.is_empty() && !n.starts_with('.'))
        .collect();
    all.sort();
    all.dedup();
    all
}

/// The page draws its panels itself.
pub fn panel(_: &str, _: [f64; 4], _: f64, _: bool) {}
