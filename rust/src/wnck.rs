//! The few libwnck calls the app needs (window list, desktops), bound by hand: gtk-rs has no libwnck.

#![allow(non_camel_case_types)]
use gtk::gdk_pixbuf::Pixbuf;
use gtk::glib::{self, prelude::*, translate::*};
use std::ffi::{c_char, c_int, c_ulong};

#[repr(C)] pub struct WnckScreen { _p: [u8; 0] }
#[repr(C)] pub struct WnckWindow { _p: [u8; 0] }
#[repr(C)] pub struct WnckWorkspace { _p: [u8; 0] }
type B = glib::ffi::gboolean;

#[link(name = "wnck-3")]
extern "C" {
    fn wnck_set_client_type(t: c_int);
    fn wnck_screen_get_type() -> glib::ffi::GType;
    fn wnck_window_get_type() -> glib::ffi::GType;
    fn wnck_workspace_get_type() -> glib::ffi::GType;
    fn wnck_screen_get_default() -> *mut WnckScreen;
    fn wnck_screen_force_update(s: *mut WnckScreen);
    fn wnck_screen_get_windows(s: *mut WnckScreen) -> *mut glib::ffi::GList;
    fn wnck_screen_get_windows_stacked(s: *mut WnckScreen) -> *mut glib::ffi::GList;
    fn wnck_screen_get_active_window(s: *mut WnckScreen) -> *mut WnckWindow;
    fn wnck_screen_get_active_workspace(s: *mut WnckScreen) -> *mut WnckWorkspace;
    fn wnck_screen_get_workspace(s: *mut WnckScreen, i: c_int) -> *mut WnckWorkspace;
    fn wnck_screen_get_workspace_count(s: *mut WnckScreen) -> c_int;
    fn wnck_screen_change_workspace_count(s: *mut WnckScreen, n: c_int);
    fn wnck_screen_get_showing_desktop(s: *mut WnckScreen) -> B;
    fn wnck_screen_toggle_showing_desktop(s: *mut WnckScreen, show: B);
    fn wnck_window_get_xid(w: *mut WnckWindow) -> c_ulong;
    fn wnck_window_get_name(w: *mut WnckWindow) -> *const c_char;
    fn wnck_window_get_icon(w: *mut WnckWindow) -> *mut gtk::gdk_pixbuf::ffi::GdkPixbuf;
    fn wnck_window_get_mini_icon(w: *mut WnckWindow) -> *mut gtk::gdk_pixbuf::ffi::GdkPixbuf;
    fn wnck_window_get_class_group_name(w: *mut WnckWindow) -> *const c_char;
    fn wnck_window_get_class_instance_name(w: *mut WnckWindow) -> *const c_char;
    fn wnck_window_get_pid(w: *mut WnckWindow) -> c_int;
    fn wnck_window_get_window_type(w: *mut WnckWindow) -> c_int;
    fn wnck_window_is_skip_tasklist(w: *mut WnckWindow) -> B;
    fn wnck_window_is_pinned(w: *mut WnckWindow) -> B;
    fn wnck_window_is_minimized(w: *mut WnckWindow) -> B;
    fn wnck_window_get_actions(w: *mut WnckWindow) -> c_int;
    fn wnck_window_is_maximized(w: *mut WnckWindow) -> B;
    fn wnck_window_is_active(w: *mut WnckWindow) -> B;
    fn wnck_window_is_on_workspace(w: *mut WnckWindow, ws: *mut WnckWorkspace) -> B;
    fn wnck_window_get_workspace(w: *mut WnckWindow) -> *mut WnckWorkspace;
    fn wnck_window_move_to_workspace(w: *mut WnckWindow, ws: *mut WnckWorkspace);
    fn wnck_window_activate(w: *mut WnckWindow, t: u32);
    fn wnck_window_close(w: *mut WnckWindow, t: u32);
    fn wnck_window_minimize(w: *mut WnckWindow);
    fn wnck_window_unminimize(w: *mut WnckWindow, t: u32);
    fn wnck_window_maximize(w: *mut WnckWindow);
    fn wnck_window_unmaximize(w: *mut WnckWindow);
    fn wnck_window_get_geometry(w: *mut WnckWindow, x: *mut c_int, y: *mut c_int, ww: *mut c_int, h: *mut c_int);
    fn wnck_window_get_client_window_geometry(w: *mut WnckWindow, x: *mut c_int, y: *mut c_int, ww: *mut c_int, h: *mut c_int);
    fn wnck_window_set_geometry(w: *mut WnckWindow, g: c_int, mask: c_int, x: c_int, y: c_int, ww: c_int, h: c_int);
    fn wnck_workspace_get_number(ws: *mut WnckWorkspace) -> c_int;
    fn wnck_workspace_activate(ws: *mut WnckWorkspace, t: u32);
}

glib::wrapper! { pub struct Screen(Object<WnckScreen>); match fn { type_ => || wnck_screen_get_type(), } }
glib::wrapper! { pub struct Window(Object<WnckWindow>); match fn { type_ => || wnck_window_get_type(), } }
glib::wrapper! { pub struct Workspace(Object<WnckWorkspace>); match fn { type_ => || wnck_workspace_get_type(), } }

pub const NORMAL: c_int = 0;
pub const DIALOG: c_int = 2;

/// Acts as a pager, so the window manager honours our requests (activation, desktops).
pub fn set_client_type_pager() { unsafe { wnck_set_client_type(2) } }

unsafe fn list<T: FromGlibPtrNone<*mut U>, U: 'static>(l: *mut glib::ffi::GList) -> Vec<T> {
    let mut out = vec![];
    let mut p = l;
    while !p.is_null() { out.push(from_glib_none((*p).data as *mut U)); p = (*p).next; }
    out
}
fn s(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}
fn opt<T: FromGlibPtrNone<*mut U>, U: 'static>(p: *mut U) -> Option<T> { (!p.is_null()).then(|| unsafe { from_glib_none(p) }) }

impl Screen {
    pub fn get() -> Screen { unsafe { from_glib_none(wnck_screen_get_default()) } }
    fn p(&self) -> *mut WnckScreen { self.as_ptr() }
    pub fn force_update(&self) { unsafe { wnck_screen_force_update(self.p()) } }
    pub fn windows(&self) -> Vec<Window> { unsafe { list(wnck_screen_get_windows(self.p())) } }
    pub fn windows_stacked(&self) -> Vec<Window> { unsafe { list(wnck_screen_get_windows_stacked(self.p())) } }
    pub fn active_window(&self) -> Option<Window> { opt(unsafe { wnck_screen_get_active_window(self.p()) }) }
    pub fn active_workspace(&self) -> Option<Workspace> { opt(unsafe { wnck_screen_get_active_workspace(self.p()) }) }
    pub fn workspace(&self, i: i32) -> Option<Workspace> { opt(unsafe { wnck_screen_get_workspace(self.p(), i) }) }
    pub fn workspace_count(&self) -> i32 { unsafe { wnck_screen_get_workspace_count(self.p()) } }
    pub fn change_workspace_count(&self, n: i32) { unsafe { wnck_screen_change_workspace_count(self.p(), n) } }
    pub fn showing_desktop(&self) -> bool { unsafe { wnck_screen_get_showing_desktop(self.p()) != 0 } }
    pub fn toggle_showing_desktop(&self, show: bool) { unsafe { wnck_screen_toggle_showing_desktop(self.p(), show.into_glib()) } }
    /// window-opened / window-closed
    pub fn connect_window(&self, signal: &str, f: impl Fn(&Window) + 'static) {
        self.connect_local(signal, false, move |v| { if let Ok(w) = v[1].get::<Window>() { f(&w) } None });
    }
    /// active-window-changed / active-workspace-changed / window-stacking-changed ...
    pub fn connect_changed(&self, signal: &str, f: impl Fn() + 'static) {
        self.connect_local(signal, false, move |_| { f(); None });
    }
}

impl Window {
    fn p(&self) -> *mut WnckWindow { self.as_ptr() }
    pub fn xid(&self) -> c_ulong { unsafe { wnck_window_get_xid(self.p()) } }
    pub fn name(&self) -> String { s(unsafe { wnck_window_get_name(self.p()) }) }
    pub fn icon(&self) -> Option<Pixbuf> { opt(unsafe { wnck_window_get_icon(self.p()) }) }
    pub fn mini_icon(&self) -> Option<Pixbuf> { opt(unsafe { wnck_window_get_mini_icon(self.p()) }) }
    pub fn class_group_name(&self) -> String { s(unsafe { wnck_window_get_class_group_name(self.p()) }) }
    pub fn class_instance_name(&self) -> String { s(unsafe { wnck_window_get_class_instance_name(self.p()) }) }
    pub fn pid(&self) -> i32 { unsafe { wnck_window_get_pid(self.p()) } }
    pub fn window_type(&self) -> c_int { unsafe { wnck_window_get_window_type(self.p()) } }
    pub fn is_skip_tasklist(&self) -> bool { unsafe { wnck_window_is_skip_tasklist(self.p()) != 0 } }
    pub fn is_pinned(&self) -> bool { unsafe { wnck_window_is_pinned(self.p()) != 0 } }
    pub fn is_minimized(&self) -> bool { unsafe { wnck_window_is_minimized(self.p()) != 0 } }
    pub fn can_minimize(&self) -> bool { unsafe { wnck_window_get_actions(self.p()) & (1 << 12) != 0 } } // WNCK_WINDOW_ACTION_MINIMIZE
    pub fn is_maximized(&self) -> bool { unsafe { wnck_window_is_maximized(self.p()) != 0 } }
    pub fn is_active(&self) -> bool { unsafe { wnck_window_is_active(self.p()) != 0 } }
    pub fn is_on_workspace(&self, ws: &Workspace) -> bool { unsafe { wnck_window_is_on_workspace(self.p(), ws.as_ptr()) != 0 } }
    pub fn workspace(&self) -> Option<Workspace> { opt(unsafe { wnck_window_get_workspace(self.p()) }) }
    pub fn move_to_workspace(&self, ws: &Workspace) { unsafe { wnck_window_move_to_workspace(self.p(), ws.as_ptr()) } }
    pub fn activate(&self, t: u32) { unsafe { wnck_window_activate(self.p(), t) } }
    pub fn close(&self, t: u32) { unsafe { wnck_window_close(self.p(), t) } }
    pub fn minimize(&self) { unsafe { wnck_window_minimize(self.p()) } }
    pub fn unminimize(&self, t: u32) { unsafe { wnck_window_unminimize(self.p(), t) } }
    pub fn maximize(&self) { unsafe { wnck_window_maximize(self.p()) } }
    pub fn unmaximize(&self) { unsafe { wnck_window_unmaximize(self.p()) } }
    pub fn geometry(&self) -> (i32, i32, i32, i32) {
        let (mut x, mut y, mut w, mut h) = (0, 0, 0, 0);
        unsafe { wnck_window_get_geometry(self.p(), &mut x, &mut y, &mut w, &mut h) };
        (x, y, w, h)
    }
    pub fn client_geometry(&self) -> (i32, i32, i32, i32) {
        let (mut x, mut y, mut w, mut h) = (0, 0, 0, 0);
        unsafe { wnck_window_get_client_window_geometry(self.p(), &mut x, &mut y, &mut w, &mut h) };
        (x, y, w, h)
    }
    /// Position and size, gravity north-west.
    pub fn set_geometry(&self, x: i32, y: i32, w: i32, h: i32) {
        unsafe { wnck_window_set_geometry(self.p(), 1, 1 | 2 | 4 | 8, x, y, w, h) }
    }
    pub fn connect_changed(&self, signal: &str, f: impl Fn(&Window) + 'static) {
        self.connect_local(signal, false, move |v| { if let Ok(w) = v[0].get::<Window>() { f(&w) } None });
    }
}

impl Workspace {
    pub fn number(&self) -> i32 { unsafe { wnck_workspace_get_number(self.as_ptr()) } }
    pub fn activate(&self, t: u32) { unsafe { wnck_workspace_activate(self.as_ptr(), t) } }
}

