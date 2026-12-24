//! Hidden tray icons: the tray arrow opens them in a pop-up above it, like Windows 11.

use crate::apps::panel_plugin;
use crate::flyout::{css, workarea};
use crate::{motion, qs, sys, x, Qs};
use gtk::gdk_pixbuf::{Colorspace, InterpType, Pixbuf};
use gtk::{gdk, gio, glib, prelude::*};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

const SNW: &str = "org.kde.StatusNotifierWatcher";
const SNI: &str = "org.kde.StatusNotifierItem";

#[derive(Default)]
pub struct State {
    win: RefCell<Option<gtk::Window>>,
    closed_at: Cell<Option<Instant>>,
    menu_open: Cell<bool>,
    menus: RefCell<Vec<gtk::Menu>>,
}

/// One tray-app icon (StatusNotifierItem): bus name, object path, properties.
struct Item { name: String, path: String, props: glib::VariantDict }

impl Item {
    fn s(&self, k: &str) -> String { self.props.lookup::<String>(k).ok().flatten().unwrap_or_default() }
}

/// Ids of the tray icons hidden behind the tray arrow (the tray's own Hidden setting).
fn tray_hidden(plugin: &str) -> Vec<String> {
    crate::power::xfconf_array(&sys::run(&["xfconf-query", "-c", "xfce4-panel", "-p", &format!("/plugins/plugin-{plugin}/hidden-items")]))
}

fn tray_items() -> Vec<Item> {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else { return vec![] };
    let call = |name: &str, path: &str, method: &str, args: glib::Variant| {
        bus.call_sync(Some(name), path, "org.freedesktop.DBus.Properties", method, Some(&args), None,
                      gio::DBusCallFlags::NONE, 500, gio::Cancellable::NONE).ok()
    };
    let Some(names) = call(SNW, "/StatusNotifierWatcher", "Get", (SNW, "RegisteredStatusNotifierItems").to_variant())
        .and_then(|v| v.child_value(0).as_variant()).and_then(|v| v.get::<Vec<String>>()) else { return vec![] };
    names.into_iter().filter_map(|entry| {
        let (name, path) = match entry.split_once('/') { Some((n, p)) => (n.to_string(), format!("/{p}")),
                                                         None => (entry, "/StatusNotifierItem".into()) };
        // app not answering: leave it out rather than freeze the pop-up
        let props = call(&name, &path, "GetAll", (SNI,).to_variant())?.child_value(0);
        Some(Item { name, path, props: glib::VariantDict::new(Some(&props)) })
    }).collect()
}

/// A tray icon's picture: its icon name (from its own folder or the theme), else its ARGB pixels.
fn tray_pixbuf(it: &Item, size: i32) -> Option<Pixbuf> {
    let name = it.s("IconName");
    if !name.is_empty() {
        let pb = if name.starts_with('/') { Pixbuf::from_file_at_size(&name, size, size).ok() } else {
            let theme = if it.s("IconThemePath").is_empty() { gtk::IconTheme::default() } else {
                let t = gtk::IconTheme::new();
                if let Some(s) = gdk::Screen::default() { t.set_screen(&s); }
                t.prepend_search_path(it.s("IconThemePath"));
                Some(t)
            };
            theme.and_then(|t| t.load_icon(&name, size, gtk::IconLookupFlags::FORCE_SIZE).ok().flatten())
        };
        if pb.is_some() { return pb; }
    }
    let pixmaps: Vec<(i32, i32, Vec<u8>)> = it.props.lookup("IconPixmap").ok().flatten().unwrap_or_default();
    let (w, h, data) = pixmaps.into_iter().filter(|(w, h, d)| *w > 0 && *h > 0 && d.len() >= (w * h * 4) as usize)
        .min_by_key(|p| (p.0 < size, (p.0 - size).abs()))?; // smallest one not below size
    let rgba = argb_to_rgba(&data[..(w * h * 4) as usize]);
    Pixbuf::from_bytes(&glib::Bytes::from_owned(rgba), Colorspace::Rgb, true, 8, w, h, w * 4)
        .scale_simple(size, size, InterpType::Bilinear)
}

/// Tray pixmaps come as ARGB in network byte order; GdkPixbuf wants RGBA.
pub fn argb_to_rgba(argb: &[u8]) -> Vec<u8> {
    argb.chunks_exact(4).flat_map(|p| [p[1], p[2], p[3], p[0]]).collect()
}

/// libdbusmenu-gtk3's menu for an app's own right-click menu; loaded only if installed.
fn dbusmenu(name: &str, path: &str) -> Option<gtk::Menu> {
    use glib::translate::*;
    type New = unsafe extern "C" fn(*const std::ffi::c_char, *const std::ffi::c_char) -> *mut gtk::ffi::GtkMenu;
    thread_local! { static NEW: Option<New> = unsafe {
        let lib = libc::dlopen(c"libdbusmenu-gtk3.so.4".as_ptr(), libc::RTLD_NOW);
        let f = if lib.is_null() { std::ptr::null_mut() } else { libc::dlsym(lib, c"dbusmenu_gtkmenu_new".as_ptr()) };
        (!f.is_null()).then(|| std::mem::transmute::<*mut libc::c_void, New>(f))
    }; }
    let new = NEW.with(|n| *n)?;
    let (n, p) = (std::ffi::CString::new(name).ok()?, std::ffi::CString::new(path).ok()?);
    let m = unsafe { new(n.as_ptr(), p.as_ptr()) };
    (!m.is_null()).then(|| unsafe { from_glib_none(m) })
}

impl Qs {
    pub fn toggle_overflow(&self, rect: &[&str]) {
        if self.tr.win.borrow().as_ref().is_some_and(motion::shown) {
            self.close_overflow();
            self.tr.closed_at.set(None); // closed by this click itself: the next click may open it at once
        } else if self.tr.closed_at.get().map_or(true, |t| t.elapsed() > Duration::from_millis(350)) {
            self.show_overflow(rect); // (not the click that just closed it by focus loss)
        } else {
            tray_arrow(false);
        }
    }

    fn show_overflow(&self, rect: &[&str]) {
        let hidden = panel_plugin("systray").map(|n| tray_hidden(&n)).unwrap_or_default();
        let items: Vec<Item> = tray_items().into_iter().filter(|it| hidden.contains(&it.s("Id")) && it.s("Status") != "Passive").collect();
        if items.is_empty() { return; } // only old-style icons are hidden: the tray shows those itself
        if let Some(w) = self.tr.win.borrow_mut().take() { unsafe { w.destroy() } }
        let win = self.popup_window("Hidden icons", "ovf-window");
        win.set_app_paintable(false); // solid background, like the Start menu
        win.set_type_hint(gdk::WindowTypeHint::Utility);
        win.connect_focus_out_event(|_, _| {
            glib::timeout_add_local_once(Duration::from_millis(150), || qs().ovf_focus_check());
            glib::Propagation::Proceed
        });
        win.connect_key_press_event(|_, e| {
            if e.keyval() == gdk::keys::constants::Escape { qs().close_overflow(); return glib::Propagation::Stop; }
            glib::Propagation::Proceed
        });
        win.connect_delete_event(|_, _| { qs().close_overflow(); glib::Propagation::Stop }); // Alt+F4
        let grid = gtk::Grid::new();
        let cols = items.len().min(5) as i32;
        let mut menus = vec![];
        for (i, it) in items.into_iter().enumerate() {
            let btn = css(gtk::Button::new(), &["ovf-btn"]);
            btn.set_relief(gtk::ReliefStyle::None);
            btn.add(&match tray_pixbuf(&it, 24) {
                Some(pb) => gtk::Image::from_pixbuf(Some(&pb)),
                None => gtk::Image::from_icon_name(Some("application-x-executable"), gtk::IconSize::LargeToolbar),
            });
            let tip: Option<(String, Vec<(i32, i32, Vec<u8>)>, String, String)> = it.props.lookup("ToolTip").ok().flatten();
            let tip = tip.map(|t| t.2).filter(|t| !t.is_empty())
                .or_else(|| Some(it.s("Title")).filter(|t| !t.is_empty())).unwrap_or_else(|| it.s("Id"));
            btn.set_tooltip_text(Some(&tip));
            // the app's own right-click menu, built now so it is filled in by the time it is clicked
            let menu = Some(it.props.lookup::<glib::variant::ObjectPath>("Menu").ok().flatten().map(|p| p.to_string())
                .or_else(|| Some(it.s("Menu"))).unwrap_or_default()).filter(|m| !m.is_empty())
                .and_then(|m| dbusmenu(&it.name, &m));
            if let Some(m) = &menu {
                m.set_attach_widget(Some(&win));
                m.connect_deactivate(|_| {
                    qs().tr.menu_open.set(false);
                    glib::timeout_add_local_once(Duration::from_millis(250), || qs().ovf_focus_check());
                });
                menus.push(m.clone());
            }
            let item_is_menu = it.props.lookup::<bool>("ItemIsMenu").ok().flatten().unwrap_or(false);
            let (name, path, m) = (it.name.clone(), it.path.clone(), menu.clone());
            btn.connect_clicked(move |_| {
                if let (true, Some(m)) = (item_is_menu, &m) { // this icon only has a menu
                    qs().tr.menu_open.set(true);
                    return m.popup_at_pointer(gtk::current_event().as_ref());
                }
                qs().close_overflow();
                tray_call(&name, &path, "Activate", None);
            });
            let (name, path) = (it.name.clone(), it.path.clone());
            btn.connect_button_press_event(move |_, e| {
                if e.event_type() != gdk::EventType::ButtonPress { return glib::Propagation::Proceed; }
                match e.button() {
                    3 => {
                        if let Some(m) = &menu { qs().tr.menu_open.set(true); m.popup_at_pointer(Some(e)); }
                        else { tray_call(&name, &path, "ContextMenu", Some(e.root())); }
                        glib::Propagation::Stop
                    }
                    2 => { qs().close_overflow(); tray_call(&name, &path, "SecondaryActivate", Some(e.root())); glib::Propagation::Stop }
                    _ => glib::Propagation::Proceed,
                }
            });
            grid.attach(&btn, i as i32 % cols, i as i32 / cols, 1, 1);
        }
        *self.tr.menus.borrow_mut() = menus;
        win.add(&grid);
        grid.show_all();
        let (_, nat) = win.preferred_size();
        let wa = workarea();
        let (ax, aw) = match rect.iter().map(|v| v.parse::<f64>().map(|f| f as i32)).collect::<Result<Vec<_>, _>>().as_deref() {
            Ok([ax, _, aw, _]) => (*ax, *aw),
            _ => (pointer().0, 0), // opened some other way: centre on the pointer
        };
        let pos = ((ax + aw / 2 - nat.width / 2).min(wa.x() + wa.width() - nat.width - 8).max(wa.x() + 8),
                   wa.y() + wa.height() - nat.height - 12);
        win.move_(pos.0, pos.1);
        motion::open(&win, Some(pos));
        win.show_all();
        win.present_with_time(self.xtime());
        *self.tr.win.borrow_mut() = Some(win);
        tray_arrow(true);
    }

    fn ovf_focus_check(&self) {
        let close = self.tr.win.borrow().as_ref().is_some_and(|w| motion::shown(w) && !w.is_active()) && !self.tr.menu_open.get();
        if close && !x::media_key_held() { self.close_overflow(); }
    }

    fn close_overflow(&self) {
        let shown = self.tr.win.borrow().as_ref().filter(|w| motion::shown(w)).cloned();
        if let Some(w) = shown {
            motion::close(&w, |w| w.hide());
            self.tr.closed_at.set(Some(Instant::now()));
            tray_arrow(false);
        }
    }
}

fn pointer() -> (i32, i32) {
    gdk::Display::default().and_then(|d| d.default_seat()).and_then(|s| s.pointer())
        .map(|p| { let (_, x, y) = p.position(); (x, y) }).unwrap_or((0, 0))
}

/// The box on a taskbar button while what it opens is on screen (drawn by our patched tray; the numbers are fixed,
/// see xfce-win11-panel): "launcher-32" Start, "launcher-22" Search, "launcher-31" Task View.
pub fn taskbar_box(button: &str, opened: bool) {
    if let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) {
        bus.call(Some("org.xfce.Panel"), "/org/xfce/Panel", "org.xfce.Panel", "PluginEvent",
                 Some(&("systray-25", button, opened.to_variant()).to_variant()), None, gio::DBusCallFlags::NO_AUTO_START, 2000,
                 gio::Cancellable::NONE, |_| {});
    }
}

/// Tells the tray arrow to show v (pop-up open) or ^ (closed).
fn tray_arrow(opened: bool) {
    if let Some(n) = panel_plugin("systray") {
        sys::spawn(&["xfce4-panel", &format!("--plugin-event=systray-{n}:overflow:bool:{opened}")]);
    }
}

fn tray_call(name: &str, path: &str, method: &str, at: Option<(f64, f64)>) {
    let (x, y) = at.map(|(x, y)| (x as i32, y as i32)).unwrap_or_else(pointer);
    if let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) {
        bus.call(Some(name), path, SNI, method, Some(&(x, y).to_variant()), None, gio::DBusCallFlags::NONE, 2000,
                 gio::Cancellable::NONE, |_| {});
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pixels() { assert_eq!(super::argb_to_rgba(&[255, 1, 2, 3, 0, 9, 8, 7]), [1, 2, 3, 255, 9, 8, 7, 0]); }
}
