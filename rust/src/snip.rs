//! Screenshots (Win+Print Screen), the Snipping Tool overlay (Win+Shift+S), and the Win+X menu.

use crate::flyout::{css, rgba_window, workarea};
use crate::{qs, sys, Qs};
use gtk::gdk_pixbuf::Pixbuf;
use gtk::{gdk, gio, glib, prelude::*};
use std::cell::{Cell, RefCell};
use std::time::Duration;

type Rect = (i32, i32, i32, i32);

#[derive(Default)]
pub struct State {
    snip: RefCell<Option<Snip>>,
    ql_menu: RefCell<Option<gtk::Menu>>,
}

struct Snip { win: gtk::Window, area: gtk::DrawingArea, shot: Pixbuf, rects: Vec<Rect>, mode: Cell<&'static str>,
              start: Cell<Option<(f64, f64)>>, sel: Cell<Option<Rect>>, buttons: Vec<(&'static str, gtk::Button)> }

fn screenshots_dir() -> String {
    let pics = glib::user_special_dir(glib::UserDirectory::Pictures)
        .map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| sys::home("Pictures"));
    let path = format!("{pics}/Screenshots");
    let _ = std::fs::create_dir_all(&path);
    path
}

fn grab_screen() -> Option<Pixbuf> {
    let root = gdk::Window::default_root_window();
    root.pixbuf(0, 0, root.width(), root.height())
}

/// The part of the screen a rectangle covers, clipped to it; None if under 2 pixels.
pub fn clip_rect(r: Rect, w: i32, h: i32) -> Option<Rect> {
    let (x0, y0, x1, y1) = (r.0.max(0), r.1.max(0), (r.0 + r.2).min(w), (r.1 + r.3).min(h));
    (x1 - x0 >= 2 && y1 - y0 >= 2).then_some((x0, y0, x1 - x0, y1 - y0))
}

fn snip_icon(kind: &'static str) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_size_request(20, 20);
    area.connect_draw(move |_, cr| {
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.95);
        cr.set_line_width(1.4);
        match kind {
            "rect" => cr.rectangle(3.5, 5.5, 13.0, 9.0),
            "window" => { cr.rectangle(3.5, 4.5, 13.0, 11.0); cr.move_to(3.5, 7.5); cr.line_to(16.5, 7.5); }
            "full" => for pts in [[(3., 8.), (3., 4.), (7., 4.)], [(13., 4.), (17., 4.), (17., 8.)],
                                  [(17., 12.), (17., 16.), (13., 16.)], [(7., 16.), (3., 16.), (3., 12.)]] {
                cr.move_to(pts[0].0, pts[0].1);
                for p in &pts[1..] { cr.line_to(p.0, p.1); }
            },
            _ => { cr.move_to(5.5, 5.5); cr.line_to(14.5, 14.5); cr.move_to(14.5, 5.5); cr.line_to(5.5, 14.5); }
        }
        let _ = cr.stroke();
        glib::Propagation::Proceed
    });
    area
}

/// Where the Start button is, asked from the panel's accessibility tree (AT-SPI over D-Bus).
fn start_button_rect() -> Option<Rect> {
    let session = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
    let addr = session.call_sync(Some("org.a11y.Bus"), "/org/a11y/bus", "org.a11y.Bus", "GetAddress", None,
                                 None, gio::DBusCallFlags::NONE, 500, gio::Cancellable::NONE).ok()?.get::<(String,)>()?.0;
    let bus = gio::DBusConnection::for_address_sync(&addr, gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
        | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION, None, gio::Cancellable::NONE).ok()?;
    let call = |name: &str, path: &str, iface: &str, method: &str, args: Option<glib::Variant>| {
        bus.call_sync(Some(name), path, iface, method, args.as_ref(), None, gio::DBusCallFlags::NONE, 500,
                      gio::Cancellable::NONE).ok()
    };
    let acc = "org.a11y.atspi.Accessible";
    let children = |name: &str, path: &str| -> Vec<(String, String)> {
        call(name, path, acc, "GetChildren", None).and_then(|v| v.child_value(0).get::<Vec<(String, glib::variant::ObjectPath)>>())
            .map(|l| l.into_iter().map(|(n, p)| (n, p.to_string())).collect()).unwrap_or_default()
    };
    let prop = |name: &str, path: &str, p: &str| -> String {
        call(name, path, "org.freedesktop.DBus.Properties", "Get", Some((acc, p).to_variant()))
            .and_then(|v| v.child_value(0).as_variant()).and_then(|v| v.get::<String>()).unwrap_or_default()
    };
    let panel = children("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root").into_iter()
        .find(|(n, p)| prop(n, p, "Name") == "xfce4-panel")?;
    let mut todo = vec![panel];
    let mut seen = 0;
    while let Some((n, p)) = todo.pop() {
        seen += 1;
        if seen > 2000 { break; }
        let role = call(&n, &p, acc, "GetRoleName", None).and_then(|v| v.get::<(String,)>()).map(|r| r.0).unwrap_or_default();
        let name = prop(&n, &p, "Name");
        if (role == "toggle button" && name == "Applications") || (role == "button" && name == "Start") {
            let e = call(&n, &p, "org.a11y.atspi.Component", "GetExtents", Some((0u32,).to_variant()))
                .and_then(|v| v.get::<((i32, i32, i32, i32),)>());
            if let Some(((x, y, w, h),)) = e.filter(|e| e.0 .2 > 1) { return Some((x, y, w, h)); }
        }
        todo.extend(children(&n, &p));
    }
    None
}

impl Qs {
    pub fn full_screenshot(&self) {
        let Some(shot) = grab_screen() else { return };
        let folder = screenshots_dir();
        let n = (1..).find(|n| !std::path::Path::new(&format!("{folder}/Screenshot ({n}).png")).exists()).unwrap();
        let _ = shot.savev(format!("{folder}/Screenshot ({n}).png"), "png", &[]);
        // the screen dims for a moment, as on Windows
        let flash = gtk::Window::new(gtk::WindowType::Popup);
        rgba_window(&flash);
        flash.style_context().add_class("flash-window");
        flash.move_(0, 0);
        flash.set_size_request(shot.width(), shot.height());
        flash.show_all();
        glib::timeout_add_local_once(Duration::from_millis(260), move || unsafe { flash.destroy() });
    }

    pub fn show_snip(&self) {
        if self.sn.snip.borrow().is_some() { return; }
        let Some(shot) = grab_screen() else { return };
        let rects = crate::windows::shown_rects();
        let win = gtk::Window::new(gtk::WindowType::Toplevel);
        self.app.add_window(&win);
        win.set_title("Snipping Tool");
        win.set_decorated(false);
        win.set_skip_taskbar_hint(true);
        win.set_skip_pager_hint(true);
        win.set_keep_above(true);
        win.move_(0, 0);
        win.set_default_size(shot.width(), shot.height());
        // over every monitor: xfwm4 moves any window but a dock onto a single one
        if crate::sys::xfce() { win.set_type_hint(gdk::WindowTypeHint::Dock); } else {
            win.realize();
            if let Some(g) = win.window() { g.set_fullscreen_mode(gdk::FullscreenMode::AllMonitors); }
            win.fullscreen();
        }
        let area = gtk::DrawingArea::new();
        area.add_events(gdk::EventMask::BUTTON_PRESS_MASK | gdk::EventMask::BUTTON_RELEASE_MASK | gdk::EventMask::POINTER_MOTION_MASK);
        area.connect_draw(|_, cr| { qs().on_snip_draw(cr); glib::Propagation::Proceed });
        area.connect_button_press_event(|_, e| {
            let q = qs();
            if let Some(s) = q.sn.snip.borrow().as_ref() {
                if e.button() == 1 && s.mode.get() == "rect" { s.start.set(Some(e.position())); s.sel.set(None); }
            }
            glib::Propagation::Stop
        });
        area.connect_motion_notify_event(|a, e| {
            let q = qs();
            if let Some(s) = q.sn.snip.borrow().as_ref() {
                let (x, y) = e.position();
                if s.mode.get() == "rect" {
                    if let Some((x0, y0)) = s.start.get() {
                        s.sel.set(Some((x0.min(x) as i32, y0.min(y) as i32, (x - x0).abs() as i32, (y - y0).abs() as i32)));
                        a.queue_draw();
                    }
                } else if s.mode.get() == "window" {
                    let r = window_at(&s.rects, x, y);
                    if r != s.sel.get() { s.sel.set(r); a.queue_draw(); }
                }
            }
            glib::Propagation::Stop
        });
        area.connect_button_release_event(|a, e| {
            if e.button() != 1 { return glib::Propagation::Stop; }
            let q = qs();
            let done = {
                let s = q.sn.snip.borrow();
                let Some(s) = s.as_ref() else { return glib::Propagation::Stop };
                if s.mode.get() == "rect" {
                    s.start.set(None);
                    let sel = s.sel.get().filter(|r| r.2 > 3 && r.3 > 3);
                    if sel.is_none() { s.sel.set(None); a.queue_draw(); }
                    sel
                } else {
                    let (x, y) = e.position();
                    window_at(&s.rects, x, y)
                }
            };
            if let Some(r) = done { q.finish_snip(r); }
            glib::Propagation::Stop
        });
        area.connect_realize(|a| {
            if let Some(w) = a.window() { w.set_cursor(gdk::Cursor::from_name(&a.display(), "crosshair").as_ref()); }
        });
        let bar = css(gtk::Box::new(gtk::Orientation::Horizontal, 2), &["snip-bar"]);
        bar.set_halign(gtk::Align::Center);
        bar.set_valign(gtk::Align::Start);
        let main = gdk::Display::default().and_then(|d| d.primary_monitor()).map_or(gdk::Rectangle::new(0, 0, shot.width(), shot.height()), |m| m.geometry());
        bar.set_margin_top(main.y() + 12);
        bar.set_margin_start(main.x()); // centred on the main monitor
        bar.set_margin_end((shot.width() - main.x() - main.width()).max(0));
        let mut buttons = vec![];
        for (mode, tip) in [("rect", "Rectangle"), ("window", "Window"), ("full", "Full screen")] {
            let b = css(gtk::Button::new(), &["snip-btn"]);
            b.set_tooltip_text(Some(tip));
            b.set_can_focus(false);
            b.add(&snip_icon(mode));
            b.connect_clicked(move |_| qs().on_snip_mode(mode));
            bar.add(&b);
            buttons.push((mode, b));
        }
        bar.add(&css(gtk::Box::new(gtk::Orientation::Horizontal, 0), &["snip-sep"]));
        let close = css(gtk::Button::new(), &["snip-btn"]);
        close.set_tooltip_text(Some("Close"));
        close.set_can_focus(false);
        close.add(&snip_icon("close"));
        close.connect_clicked(|_| qs().close_snip());
        bar.add(&close);
        let overlay = gtk::Overlay::new();
        overlay.add(&area);
        overlay.add_overlay(&bar);
        win.add(&overlay);
        win.connect_key_press_event(|_, e| {
            if e.keyval() == gdk::keys::constants::Escape { qs().close_snip(); }
            glib::Propagation::Stop
        });
        win.connect_delete_event(|_, _| { qs().close_snip(); glib::Propagation::Stop }); // Alt+F4
        let ts = self.xtime();
        *self.sn.snip.borrow_mut() = Some(Snip { win: win.clone(), area, shot, rects, mode: Cell::new("rect"),
                                                 start: Cell::new(None), sel: Cell::new(None), buttons });
        self.snip_update_buttons();
        win.show_all();
        win.present_with_time(ts);
    }

    fn snip_update_buttons(&self) {
        if let Some(s) = self.sn.snip.borrow().as_ref() {
            for (m, b) in &s.buttons {
                let c = b.style_context();
                if *m == s.mode.get() { c.add_class("active") } else { c.remove_class("active") }
            }
        }
    }

    fn on_snip_mode(&self, mode: &'static str) {
        let full = self.sn.snip.borrow().as_ref().map(|s| (0, 0, s.shot.width(), s.shot.height()));
        if mode == "full" { if let Some(r) = full { self.finish_snip(r); } return; }
        if let Some(s) = self.sn.snip.borrow().as_ref() {
            s.mode.set(mode);
            s.start.set(None);
            s.sel.set(None);
            s.area.queue_draw();
        }
        self.snip_update_buttons();
    }

    fn on_snip_draw(&self, cr: &gtk::cairo::Context) {
        let s = self.sn.snip.borrow();
        let Some(s) = s.as_ref() else { return };
        let (w, h) = (s.shot.width(), s.shot.height());
        cr.set_source_pixbuf(&s.shot, 0.0, 0.0);
        let _ = cr.paint();
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.5);
        let parts = match s.sel.get() { // dim everything around the selection
            Some((x, y, sw, sh)) => vec![(0, 0, w, y), (0, y + sh, w, h - y - sh), (0, y, x, sh), (x + sw, y, w - x - sw, sh)],
            None => vec![(0, 0, w, h)],
        };
        for (px, py, pw, ph) in parts {
            if pw > 0 && ph > 0 { cr.rectangle(px as f64, py as f64, pw as f64, ph as f64); }
        }
        let _ = cr.fill();
    }

    fn finish_snip(&self, rect: Rect) {
        let Some(shot) = self.sn.snip.borrow().as_ref().map(|s| s.shot.clone()) else { return };
        let Some((x, y, w, h)) = clip_rect(rect, shot.width(), shot.height()) else { return };
        let img = shot.new_subpixbuf(x, y, w, h).copy();
        self.close_snip();
        let Some(img) = img else { return };
        gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD).set_image(&img);
        let path = format!("{}/{}", screenshots_dir(),
                           glib::DateTime::now_local().and_then(|d| d.format("Screenshot %Y-%m-%d %H%M%S.png"))
                               .map(|s| s.to_string()).unwrap_or_else(|_| "Screenshot.png".into()));
        let _ = img.savev(&path, "png", &[]);
        let args = ["notify-send", "-a", "Snipping Tool", "-i", &path, "-A", "default=Open",
                    "Snip copied to clipboard", "Automatically saved to the Screenshots folder."];
        let args: Vec<&std::ffi::OsStr> = args.iter().map(|a| a.as_ref()).collect();
        if let Ok(p) = gio::Subprocess::newv(&args, gio::SubprocessFlags::STDOUT_PIPE) {
            p.communicate_utf8_async(None, gio::Cancellable::NONE, move |res| {
                // the notification was clicked
                if let Ok((Some(out), _)) = res { if out.trim() == "default" { sys::spawn(&["xdg-open", &path]); } }
            });
        }
    }

    fn close_snip(&self) {
        let s = self.sn.snip.borrow_mut().take();
        if let Some(s) = s { unsafe { s.win.destroy() } }
    }

    // ---------- Win+X quick link menu ----------
    pub fn show_quicklink(&self) {
        if let Some(m) = self.sn.ql_menu.borrow().as_ref().filter(|m| m.is_visible()) { return m.popdown(); }
        let menu = gtk::Menu::new();
        fn add(parent: &gtk::Menu, label: &str, cmd: &[&str], func: Option<fn()>) {
            if !cmd.is_empty() && glib::find_program_in_path(cmd[0]).is_none() { return; }
            let item = gtk::MenuItem::with_mnemonic(label);
            let cmd: Vec<String> = cmd.iter().map(|s| s.to_string()).collect();
            item.connect_activate(move |_| match func {
                Some(f) => f(),
                None => sys::spawn(&cmd.iter().map(String::as_str).collect::<Vec<_>>()),
            });
            parent.append(&item);
        }
        let sep = |m: &gtk::Menu| m.append(&gtk::SeparatorMenuItem::new());
        add(&menu, "Installed _apps", &["cachyos-pi"], None);
        add(&menu, "P_ower Options", &["xfce4-power-manager-settings"], None);
        add(&menu, "E_vent Viewer", &["xfce4-terminal", "--title=Event Viewer", "-x", "journalctl", "-b", "-e"], None);
        add(&menu, "S_ystem", &["xfce4-about"], None);
        add(&menu, "Net_work Connections", &["nm-connection-editor"], None);
        sep(&menu);
        add(&menu, "Term_inal", &["xfce4-terminal"], None);
        add(&menu, "Terminal (_Admin)", &["xfce4-terminal", "--title=Administrator: Terminal", "-x", "sudo", "-i"], None);
        add(&menu, "_Task Manager", &["xfce4-taskmanager"], None);
        add(&menu, "Setti_ngs", &["xfce4-settings-manager"], None);
        add(&menu, "File _Explorer", &["thunar"], None);
        add(&menu, "_Search", &[], Some(|| qs().toggle_search()));
        add(&menu, "_Run", &["xfce4-appfinder", "-c"], None);
        sep(&menu);
        let power = gtk::MenuItem::with_mnemonic("Sh_ut down or sign out");
        let sub = gtk::Menu::new();
        let lo = "xfce4-session-logout";
        add(&sub, "Sign out", &[lo, "--logout"], None);
        add(&sub, "Sleep", &[lo, "--suspend"], None);
        add(&sub, "Shut down", &[lo, "--halt"], None);
        add(&sub, "Restart", &[lo, "--reboot"], None);
        power.set_submenu(Some(&sub));
        menu.append(&power);
        add(&menu, "_Desktop", &[], Some(|| { let s = crate::wnck::Screen::get(); s.toggle_showing_desktop(!s.showing_desktop()) }));
        menu.show_all();
        let wa = workarea();
        let (x, y, w, h) = start_button_rect().unwrap_or((wa.x() + wa.width() / 3, wa.y() + wa.height(), 48, 48));
        menu.popup_at_rect(&gdk::Window::default_root_window(), &gdk::Rectangle::new(x, y, w, h),
                           gdk::Gravity::NorthWest, gdk::Gravity::SouthWest, None);
        menu.select_first(false);
        *self.sn.ql_menu.borrow_mut() = Some(menu);
    }
}

fn window_at(rects: &[Rect], x: f64, y: f64) -> Option<Rect> {
    let (x, y) = (x as i32, y as i32);
    rects.iter().copied().find(|r| r.0 <= x && x < r.0 + r.2 && r.1 <= y && y < r.1 + r.3)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipping() {
        assert_eq!(clip_rect((-10, -10, 50, 50), 100, 100), Some((0, 0, 40, 40)));
        assert_eq!(clip_rect((99, 0, 10, 10), 100, 100), None);
        assert_eq!(window_at(&[(0, 0, 10, 10), (0, 0, 100, 100)], 50.0, 5.0), Some((0, 0, 100, 100)));
    }
}
