//! GtkStatusIcon (the tray icon), which gtk-rs leaves out because GTK 3 marks it deprecated.

use gtk::ffi;
use gtk::glib::{self, translate::*, prelude::*};

glib::wrapper! {
    pub struct StatusIcon(Object<ffi::GtkStatusIcon, ffi::GtkStatusIconClass>);
    match fn { type_ => || ffi::gtk_status_icon_get_type(), }
}

impl StatusIcon {
    /// Hidden at first: named before it docks, or the tray can't order it.
    pub fn new(name: &str, title: &str) -> Self {
        let icon: StatusIcon = unsafe { from_glib_full(ffi::gtk_status_icon_new()) };
        icon.set_visible(false);
        unsafe {
            ffi::gtk_status_icon_set_name(icon.to_glib_none().0, name.to_glib_none().0);
            ffi::gtk_status_icon_set_title(icon.to_glib_none().0, title.to_glib_none().0);
        }
        icon
    }
    pub fn set_visible(&self, v: bool) { unsafe { ffi::gtk_status_icon_set_visible(self.to_glib_none().0, v.into_glib()) } }
    pub fn set_from_file(&self, f: &str) { unsafe { ffi::gtk_status_icon_set_from_file(self.to_glib_none().0, f.to_glib_none().0) } }
    pub fn set_from_icon_name(&self, n: &str) {
        unsafe { ffi::gtk_status_icon_set_from_icon_name(self.to_glib_none().0, n.to_glib_none().0) }
    }
    pub fn set_tooltip_text(&self, t: &str) {
        unsafe { ffi::gtk_status_icon_set_tooltip_text(self.to_glib_none().0, t.to_glib_none().0) }
    }
    pub fn set_has_tooltip(&self, on: bool) {
        unsafe { ffi::gtk_status_icon_set_has_tooltip(self.to_glib_none().0, on.into_glib()) }
    }
    pub fn has_icon(&self) -> bool {
        unsafe {
            !ffi::gtk_status_icon_get_gicon(self.to_glib_none().0).is_null()
                || !ffi::gtk_status_icon_get_icon_name(self.to_glib_none().0).is_null()
        }
    }
    pub fn connect_activate(&self, f: impl Fn() + 'static) {
        self.connect_local("activate", false, move |_| { f(); None });
    }
    /// f(button, time)
    pub fn connect_popup_menu(&self, f: impl Fn(u32, u32) + 'static) {
        self.connect_local("popup-menu", false, move |v| { f(v[1].get().unwrap_or(0), v[2].get().unwrap_or(0)); None });
    }
    pub fn connect_scroll(&self, f: impl Fn(gtk::gdk::ScrollDirection) + 'static) {
        self.connect_local("scroll-event", false, move |v| {
            if let Ok(e) = v[1].get::<gtk::gdk::Event>() {
                if let Some(d) = e.scroll_direction() { f(d); }
            }
            Some(false.to_value())
        });
    }
    /// Shows a menu next to the icon, as the tray expects.
    pub fn popup_menu(&self, menu: &gtk::Menu, button: u32, time: u32) {
        unsafe {
            ffi::gtk_menu_popup(menu.to_glib_none().0, std::ptr::null_mut(), std::ptr::null_mut(),
                                Some(std::mem::transmute::<unsafe extern "C" fn(*mut ffi::GtkMenu, *mut i32, *mut i32, *mut i32, *mut ffi::GtkStatusIcon), unsafe extern "C" fn(*mut ffi::GtkMenu, *mut i32, *mut i32, *mut i32, glib::ffi::gpointer)>(ffi::gtk_status_icon_position_menu)), self.as_ptr() as *mut _, button, time);
        }
    }
}
