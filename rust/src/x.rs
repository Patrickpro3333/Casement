//! Xlib bits GTK does not offer: window properties, fake key presses, and window pictures kept
//! through the compositor.

use gtk::cairo;
use gtk::gdk_pixbuf::Pixbuf;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{c_int, c_ulong, CString};
use x11::{xlib, xtest};

#[link(name = "Xcomposite")]
extern "C" { fn XCompositeNameWindowPixmap(d: *mut xlib::Display, w: c_ulong) -> c_ulong; }

struct X { dpy: *mut xlib::Display }

thread_local! {
    static X: X = X::open();
    static ERRORS: Cell<u64> = const { Cell::new(0) };
    static OUR_DPY: Cell<usize> = const { Cell::new(0) };
    static PREV: Cell<Option<unsafe extern "C" fn(*mut xlib::Display, *mut xlib::XErrorEvent) -> c_int>> = const { Cell::new(None) };
    /// client xid -> kept picture
    static KEPT: RefCell<HashMap<c_ulong, Kept>> = RefCell::default();
}

/// A window's compositor pixmap, named so it outlives a minimize, and where the client sits in its frame.
#[derive(Clone, Copy)]
pub struct Kept { pix: c_ulong, visual: *mut xlib::Visual, fw: i32, fh: i32, x: i32, y: i32, pub w: i32, pub h: i32 }

/// A window can close while we read it; Xlib's default reaction to that error is to exit. Ignore
/// errors on our own connection (counting them), and hand the rest to GDK's handler as before.
unsafe extern "C" fn on_error(d: *mut xlib::Display, e: *mut xlib::XErrorEvent) -> c_int {
    if d as usize == OUR_DPY.get() {
        ERRORS.set(ERRORS.get() + 1);
        return 0;
    }
    match PREV.get() { Some(h) => h(d, e), None => 0 }
}

impl X {
    fn open() -> X {
        unsafe {
            let dpy = xlib::XOpenDisplay(std::ptr::null());
            OUR_DPY.set(dpy as usize);
            PREV.set(xlib::XSetErrorHandler(Some(on_error)));
            X { dpy }
        }
    }
}

fn dpy() -> *mut xlib::Display { X.with(|x| x.dpy) }

/// A 32-bit window property as a list of numbers (empty if it is not set).
pub fn cardinals(xid: c_ulong, name: &str) -> Vec<i64> {
    let d = dpy();
    if d.is_null() { return vec![]; }
    unsafe {
        let n = CString::new(name).unwrap();
        let atom = xlib::XInternAtom(d, n.as_ptr(), 1);
        if atom == 0 { return vec![]; }
        let (mut typ, mut fmt, mut count, mut after, mut data) = (0, 0, 0, 0, std::ptr::null_mut());
        if xlib::XGetWindowProperty(d, xid, atom, 0, 16, 0, 0, &mut typ, &mut fmt, &mut count, &mut after, &mut data) != 0
            || data.is_null() { return vec![]; }
        let vals = if fmt == 32 { std::slice::from_raw_parts(data as *const std::ffi::c_long, count as usize).to_vec() }
                   else { vec![] };
        xlib::XFree(data as *mut _);
        vals.into_iter().map(|v| v as i64).collect()
    }
}

/// Press the keys in order and release them in reverse, e.g. Control_L, v.
pub fn fake_keys(names: &[&str]) {
    let d = dpy();
    if d.is_null() { return; }
    unsafe {
        let codes: Vec<u32> = names.iter().map(|n| {
            let c = CString::new(*n).unwrap();
            xlib::XKeysymToKeycode(d, xlib::XStringToKeysym(c.as_ptr())) as u32
        }).collect();
        for c in &codes { xtest::XTestFakeKeyEvent(d, *c, 1, 0); }
        for c in codes.iter().rev() { xtest::XTestFakeKeyEvent(d, *c, 0, 0); }
        xlib::XFlush(d);
    }
}

/// A volume or brightness key is held down. Any shortcut takes the focus away until its key is released; for these keys
/// the popups stay open, as in Windows.
pub fn media_key_held() -> bool {
    let d = dpy();
    if d.is_null() { return false; }
    unsafe {
        let mut down = [0; 32];
        xlib::XQueryKeymap(d, down.as_mut_ptr());
        [c"XF86AudioRaiseVolume", c"XF86AudioLowerVolume", c"XF86AudioMute", c"XF86AudioMicMute",
         c"XF86MonBrightnessUp", c"XF86MonBrightnessDown"].iter().any(|n| {
            let c = xlib::XKeysymToKeycode(d, xlib::XStringToKeysym(n.as_ptr())) as usize;
            c != 0 && down[c / 8] as u8 >> (c % 8) & 1 == 1
        })
    }
}

// xfwm4 throws a window's picture away when it is minimized. Naming the window's compositor pixmap
// keeps the last one alive; while the window is shown, that pixmap is its live picture.

/// Hold on to a shown window's compositor picture. False if the window is not shown, or not
/// composited (a full-screen game drawn straight to the screen).
pub fn keep_picture(xid: c_ulong) -> bool {
    let d = dpy();
    if d.is_null() { return false; }
    unsafe {
        let mut frame = xid;
        loop { // the frame xfwm4 put the window in: its ancestor just below the root
            let (mut root, mut parent, mut kids, mut n) = (0, 0, std::ptr::null_mut(), 0);
            if xlib::XQueryTree(d, frame, &mut root, &mut parent, &mut kids, &mut n) == 0 { return false; }
            if !kids.is_null() { xlib::XFree(kids as *mut _); }
            if parent == 0 || parent == root { break; }
            frame = parent;
        }
        let mut fa: xlib::XWindowAttributes = std::mem::zeroed();
        let mut ca: xlib::XWindowAttributes = std::mem::zeroed();
        let (mut cx, mut cy, mut child) = (0, 0, 0);
        if xlib::XGetWindowAttributes(d, frame, &mut fa) == 0 || fa.map_state != xlib::IsViewable
            || xlib::XGetWindowAttributes(d, xid, &mut ca) == 0
            || xlib::XTranslateCoordinates(d, xid, frame, 0, 0, &mut cx, &mut cy, &mut child) == 0 {
            return false;
        }
        let errors = ERRORS.get();
        let pix = XCompositeNameWindowPixmap(d, frame);
        xlib::XSync(d, 0);
        if ERRORS.get() != errors { return false; }
        forget_picture(xid);
        KEPT.with_borrow_mut(|k| k.insert(xid, Kept { pix, visual: fa.visual, fw: fa.width, fh: fa.height,
                                                      x: cx, y: cy, w: ca.width, h: ca.height }));
        true
    }
}

pub fn forget_picture(xid: c_ulong) {
    if let Some(old) = KEPT.with_borrow_mut(|k| k.remove(&xid)) {
        unsafe { xlib::XFreePixmap(dpy(), old.pix); }
    }
}

pub fn kept(xid: c_ulong) -> Option<Kept> { KEPT.with_borrow(|k| k.get(&xid).copied()) }

/// The kept picture, shrunk on the graphics chip in halves (one big step breaks text up): about
/// 5 ms, against about 40 for reading the whole window. None if none is kept.
pub fn kept_thumbnail(xid: c_ulong, max_w: i32, max_h: i32) -> Option<Pixbuf> {
    let k = kept(xid)?;
    let (mut x, mut y, mut w, mut h) = (k.x, k.y, k.w, k.h);
    if w < 1 || h < 1 { return None; }
    let scale = (max_w as f64 / w as f64).min(max_h as f64 / h as f64);
    let (tw, th) = (((w as f64 * scale) as i32).max(1), ((h as f64 * scale) as i32).max(1));
    let mut src: cairo::Surface = unsafe {
        cairo::Surface::from_raw_full(cairo::ffi::cairo_xlib_surface_create(dpy() as *mut _, k.pix, k.visual as *mut _, k.fw, k.fh)).ok()?
    };
    while (w, h) != (tw, th) {
        let (dw, dh) = if w > 2 * tw { (w / 2, h / 2) } else { (tw, th) };
        let dst = src.create_similar(cairo::Content::ColorAlpha, dw, dh).ok()?; // on the X server
        let cr = cairo::Context::new(&dst).ok()?;
        cr.scale(dw as f64 / w as f64, dh as f64 / h as f64);
        cr.set_source_surface(&src, -x as f64, -y as f64).ok()?;
        cr.source().set_filter(cairo::Filter::Bilinear);
        cr.paint().ok()?;
        src = dst;
        (x, y, w, h) = (0, 0, dw, dh);
    }
    let img = cairo::ImageSurface::create(cairo::Format::ARgb32, tw, th).ok()?; // in our own memory
    let cr = cairo::Context::new(&img).ok()?;
    cr.set_source_surface(&src, -x as f64, -y as f64).ok()?;
    cr.paint().ok()?;
    drop(cr);
    img.flush();
    gtk::gdk::pixbuf_get_from_surface(&img, 0, 0, tw, th)
}

/// A window's picture: live while it is shown, and the last one kept once it is minimized.
pub fn window_thumbnail(xid: c_ulong, max_w: i32, max_h: i32, minimized: bool) -> Option<Pixbuf> {
    if minimized || keep_picture(xid) { return kept_thumbnail(xid, max_w, max_h); }
    // not composited (a full-screen game): read it off the screen
    use gtk::prelude::*;
    let display = gtk::gdk::Display::default()?.downcast::<gdkx11::X11Display>().ok()?;
    display.error_trap_push();
    let pb = (|| {
        let gw = gdkx11::X11Window::foreign_new_for_display(&display, xid);
        let gw = gw.upcast::<gtk::gdk::Window>();
        let (w, h) = (gw.width(), gw.height());
        if w < 2 || h < 2 { return None; }
        let pb = gw.pixbuf(0, 0, w, h)?;
        let k = (max_w as f64 / w as f64).min(max_h as f64 / h as f64);
        pb.scale_simple(((w as f64 * k) as i32).max(1), ((h as f64 * k) as i32).max(1), gtk::gdk_pixbuf::InterpType::Bilinear)
    })();
    display.error_trap_pop_ignored();
    pb
}
