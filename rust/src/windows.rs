//! Task View, the sign-out screen, Alt+Tab, Win+arrow snapping with Snap assist, minimize all,
//! and desktops.

use crate::flyout::{css, rgba_window, workarea, workarea_at};
use crate::wnck::{self, Screen, Window};
use crate::{motion, qs, sys, tray::taskbar_box, x, Qs};
use gtk::gdk_pixbuf::InterpType;
use gtk::{gdk, glib, prelude::*};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Duration;

type Rect = (i32, i32, i32, i32);

#[derive(Default)]
pub struct State {
    taskview: RefCell<Option<(gtk::Window, gtk::FlowBox)>>,
    signout: RefCell<Option<Signout>>,
    alttab: RefCell<Option<AltTab>>,
    sa: RefCell<Option<SnapAssist>>,
    snap_saved: RefCell<HashMap<u64, Rect>>,
    min_saved: RefCell<Vec<u64>>,
    time_win: RefCell<Option<gtk::Window>>,
}

struct Signout { win: gtk::Window, list: gtk::Box, cancel: gtk::Button, corner: gtk::Box, menu: gtk::Box,
                 status: gtk::Box, status_label: gtk::Label }
pub struct Card { pub button: gtk::Button, live: Option<(Window, gtk::Image, i32, i32)> }
struct AltTab { win: gtk::Window, rows: gtk::Box, windows: Vec<Window>, cards: Vec<Card>, index: Cell<usize>,
                grab_tries: Cell<u32>, live_next: Cell<usize>, width: i32, per_row: usize }
struct SnapAssist { win: gtk::Window, windows: Vec<Window>, cards: Vec<Card>, side: &'static str, area: Rect, index: Cell<usize> }

const AT_THUMB_H: i32 = 225; // Alt+Tab thumbnail height in pixels (at most: smaller when more cards share a row)
const AT_PER_ROW: usize = 5;   // Alt+Tab: up to this many windows in one row; more continue on the next rows

/// Alt+Tab's layout for n windows: (cards per row, thumbnail height) so that a full row fits in `width` pixels.
/// A card is its picture (up to 29/15 of its height wide) plus 24 px of border, padding and spacing.
fn alttab_layout(n: usize, width: i32) -> (usize, i32) {
    let per_row = n.clamp(1, AT_PER_ROW);
    (per_row, AT_THUMB_H.min((width / per_row as i32 - 24) * 15 / 29).max(80))
}

fn is_task(w: &Window, dialogs: bool) -> bool {
    (w.window_type() == wnck::NORMAL || (dialogs && w.window_type() == wnck::DIALOG)) && !w.is_skip_tasklist()
}

fn on_desktop(w: &Window, screen: &Screen) -> bool {
    w.is_pinned() || screen.active_workspace().is_some_and(|ws| w.is_on_workspace(&ws))
}

/// Taskbar windows on the current desktop, bottom of the stack first.
fn workspace_windows(include_minimized: bool) -> Vec<Window> {
    let screen = Screen::get();
    screen.force_update();
    screen.windows_stacked().into_iter()
        .filter(|w| is_task(w, true) && on_desktop(w, &screen) && (include_minimized || !w.is_minimized())).collect()
}

/// The shown windows Win+M and Show desktop can hide (some dialogs can't be minimized).
fn hideable() -> Vec<Window> { workspace_windows(false).into_iter().filter(Window::can_minimize).collect() }

/// What Win+Shift+M brings back once `now` is hidden too: windows opened since the last press join the ones still
/// hidden; one brought back by hand in between starts a new list.
fn hidden_list(before: &[u64], now: &[u64]) -> Vec<u64> {
    if now.iter().any(|x| before.contains(x)) { now.to_vec() } else { [before, now].concat() }
}

/// Where the shown windows are, top of the stack first (the Snipping Tool's window mode).
pub fn shown_rects() -> Vec<Rect> { workspace_windows(false).iter().rev().map(visible_rect).collect() }

/// The free area of the monitor a window is on.
fn work_area(w: &Window) -> Rect {
    let (x, y, ww, hh) = visible_rect(w);
    let wa = workarea_at(x + ww / 2, y + hh / 2);
    (wa.x(), wa.y(), wa.width(), wa.height())
}

pub fn snap_zones((x, y, w, h): Rect) -> Vec<(&'static str, Rect)> {
    let (hw, hh) = (w / 2, h / 2);
    vec![("left", (x, y, hw, h)), ("right", (x + hw, y, w - hw, h)), ("tl", (x, y, hw, hh)),
         ("tr", (x + hw, y, w - hw, hh)), ("bl", (x, y + hh, hw, h - hh)), ("br", (x + hw, y + hh, w - hw, h - hh))]
}
fn zone(name: &str, area: Rect) -> Rect { snap_zones(area).into_iter().find(|z| z.0 == name).unwrap().1 }

/// Where a window is on screen, without the invisible shadow margin that apps drawing their own
/// title bar keep around themselves.
fn visible_rect(w: &Window) -> Rect {
    let (x, y, ww, hh) = w.geometry();
    match x::cardinals(w.xid(), "_GTK_FRAME_EXTENTS")[..] {
        [l, r, t, b] => (x + l as i32, y + t as i32, ww - (l + r) as i32, hh - (t + b) as i32),
        _ => (x, y, ww, hh),
    }
}

fn place_window(w: &Window, rect: Rect) {
    let (mut x, mut y, mut ww, mut hh) = rect;
    if let [l, r, t, b] = x::cardinals(w.xid(), "_GTK_FRAME_EXTENTS")[..] {
        (x, y, ww, hh) = (x - l as i32, y - t as i32, ww + (l + r) as i32, hh + (t + b) as i32);
    }
    // libwnck takes the size as the outer size but the position as the inside's, so a title bar
    // drawn by the window manager would push the window down
    if let [l, _, t, _] = x::cardinals(w.xid(), "_NET_FRAME_EXTENTS")[..] { (x, y) = (x - l as i32, y - t as i32); }
    w.set_geometry(x, y, ww, hh);
}

/// What each Win+arrow does from where the window is now (Windows 11 rules).
pub fn snap_move(direction: &str, from: &str) -> Option<&'static str> {
    Some(match (direction, from) {
        ("left", "normal" | "max") => "left", ("left", "right") => "restore", ("left", "tr") => "tl", ("left", "br") => "bl",
        ("right", "normal" | "max") => "right", ("right", "left") => "restore", ("right", "tl") => "tr", ("right", "bl") => "br",
        ("up", "normal") => "max", ("up", "left") => "tl", ("up", "right") => "tr", ("up", "bl") => "left", ("up", "br") => "right",
        ("down", "max") => "restore", ("down", "left") => "bl", ("down", "right") => "br", ("down", "tl") => "left",
        ("down", "tr") => "right", ("down", "normal" | "bl" | "br") => "minimize",
        _ => return None,
    })
}

/// Which snap zone a rectangle fills; terminals size in whole characters, so allow a little short.
pub fn zone_of(r: Rect, zones: &[(&'static str, Rect)]) -> &'static str {
    let (x, y, ww, hh) = r;
    zones.iter().find(|(_, (zx, zy, zw, zh))| (x - zx).abs() <= 16 && (y - zy).abs() <= 16
        && (zw - 48..=zw + 16).contains(&ww) && (zh - 48..=zh + 16).contains(&hh)).map_or("normal", |z| z.0)
}

fn snap_zone(w: &Window) -> &'static str {
    if w.is_maximized() { "max" } else { zone_of(visible_rect(w), &snap_zones(work_area(w))) }
}

fn set_selected(cards: &[Card], i: usize) {
    for (n, c) in cards.iter().enumerate() {
        let ctx = c.button.style_context();
        if n == i { ctx.add_class("at-selected") } else { ctx.remove_class("at-selected") }
    }
    if let Some(c) = cards.get(i) { keep_in_view(&c.button); }
}

/// For a small button inside a card that is a button too: GTK shows the card's click area last, on top of the small
/// one's, so every click went to the card.
pub fn raise_in(card: &gtk::Button, inner: &gtk::Button) {
    let inner = inner.clone();
    card.connect_map(move |_| if let Some(w) = inner.event_window() { w.raise(); });
}

/// The X on a window's card. The card goes once the window has closed: the app may ask to save first.
fn close_button(card: &gtk::Button, w: &Window) -> gtk::Button {
    let close = css(gtk::Button::new(), &["tv-close"]);
    close.add(&gtk::Image::from_icon_name(Some("window-close-symbolic"), gtk::IconSize::Menu));
    let w = w.clone();
    close.connect_clicked(move |_| w.close(qs().xtime()));
    raise_in(card, &close);
    close
}

/// A list longer than its window scrolls: brings the card chosen with the keyboard into view.
pub fn keep_in_view(card: &gtk::Button) {
    let Some(view) = card.ancestor(gtk::Viewport::static_type()).and_then(|v| v.downcast::<gtk::Viewport>().ok()) else { return };
    let Some((x, y)) = view.child().and_then(|c| card.translate_coordinates(&c, 0, 0)) else { return };
    let size = card.allocation();
    for (adj, at, len) in [(view.hadjustment(), x, size.width()), (view.vadjustment(), y, size.height())] {
        let Some(adj) = adj else { continue };
        let (at, len, page) = (at as f64, len as f64, adj.page_size());
        if at < adj.value() { adj.set_value(at) } else if at + len > adj.value() + page { adj.set_value(at + len - page) }
    }
}

fn flow(per_line: u32) -> gtk::FlowBox {
    let f = gtk::FlowBox::new();
    f.set_selection_mode(gtk::SelectionMode::None);
    f.set_min_children_per_line(per_line);
    f.set_max_children_per_line(per_line);
    f.set_column_spacing(6);
    f.set_row_spacing(6);
    f
}

fn unfocus_children(f: &gtk::FlowBox) { for c in f.children() { c.set_can_focus(false); } }

impl Qs {
    /// An X server timestamp, so window activation from a shortcut is honoured.
    pub fn xtime(&self) -> u32 {
        let mut tw = self.wn.time_win.borrow_mut();
        let w = tw.get_or_insert_with(|| { let w = gtk::Window::new(gtk::WindowType::Popup); w.realize(); w });
        w.window().and_then(|g| g.downcast::<gdkx11::X11Window>().ok()).map_or(0, |g| gdkx11::functions::x11_get_server_time(&g))
    }

    pub fn popup_window(&self, title: &str, class: &str) -> gtk::Window {
        let win = gtk::Window::new(gtk::WindowType::Toplevel);
        self.app.add_window(&win);
        win.set_title(title);
        win.set_decorated(false);
        win.set_skip_taskbar_hint(true);
        win.set_skip_pager_hint(true);
        win.set_keep_above(true);
        rgba_window(&win);
        win.style_context().add_class(class);
        win
    }

    // ---------- Task View ----------
    pub fn toggle_taskview(&self) {
        if self.wn.taskview.borrow().as_ref().is_some_and(|t| t.0.is_visible()) { self.close_taskview(); }
        else { self.show_taskview(); }
    }

    fn close_taskview(&self) {
        if let Some((w, _)) = self.wn.taskview.borrow_mut().take() {
            taskbar_box("launcher-31", false);
            motion::close(&w, |w| unsafe { w.destroy() });
        }
    }

    fn show_taskview(&self) {
        taskbar_box("launcher-31", true);
        let screen = Screen::get();
        screen.force_update();
        let active_ws = screen.active_workspace();
        let win = self.popup_window("Task View", "tv-window");
        let wa = workarea();
        win.move_(wa.x(), wa.y());
        win.set_default_size(wa.width(), wa.height());
        win.connect_key_press_event(|_, e| {
            if e.keyval() == gdk::keys::constants::Escape { qs().close_taskview(); }
            glib::Propagation::Proceed
        });
        win.connect_button_press_event(|_, _| { qs().close_taskview(); glib::Propagation::Stop }); // empty space
        win.connect_focus_out_event(|_, _| { if !x::media_key_held() { qs().close_taskview(); } glib::Propagation::Stop });

        let outer = gtk::Box::new(gtk::Orientation::Vertical, 24);
        outer.set_margin_top(48);
        outer.set_margin_bottom(28);
        outer.set_margin_start(60);
        outer.set_margin_end(60);
        let fl = gtk::FlowBox::new();
        fl.set_selection_mode(gtk::SelectionMode::None);
        fl.set_homogeneous(true);
        fl.set_column_spacing(18);
        fl.set_row_spacing(18);
        fl.set_halign(gtk::Align::Center);
        fl.set_valign(gtk::Align::Center);
        self.fill_taskview(&fl);
        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.add(&fl);
        outer.pack_start(&scroll, true, true, 0);
        let desks = css(gtk::Box::new(gtk::Orientation::Horizontal, 12), &["tv-desks"]);
        desks.set_halign(gtk::Align::Center);
        for i in 0..screen.workspace_count() {
            let Some(ws) = screen.workspace(i) else { continue };
            let b = css(gtk::Button::with_label(&format!("Desktop {}", i + 1)), &["tv-desk"]);
            if active_ws.as_ref().is_some_and(|a| a.number() == i) { b.style_context().add_class("current"); }
            b.connect_clicked(move |_| { let q = qs(); q.close_taskview(); ws.activate(q.xtime()); });
            desks.pack_start(&b, false, false, 0);
        }
        outer.pack_end(&desks, false, false, 0);
        win.add(&outer);
        *self.wn.taskview.borrow_mut() = Some((win.clone(), fl));
        motion::open(&win, None);
        win.show_all();
        win.present();
    }

    /// Task View's cards; done again when one of its windows closes.
    fn fill_taskview(&self, fl: &gtk::FlowBox) {
        for c in fl.children() { unsafe { c.destroy() } }
        let screen = Screen::get();
        let windows: Vec<Window> = screen.windows_stacked().into_iter().rev()
            .filter(|w| is_task(w, false) && on_desktop(w, &screen)).collect();
        for w in &windows { fl.add(&self.taskview_card(w)); }
        if windows.is_empty() { fl.add(&css(gtk::Label::new(Some("No open windows on this desktop")), &["tv-empty"])); }
        // lay cards out in full rows (otherwise GTK sizes the window for one column and it grows past
        // the screen), and scroll if there are many; no wider than the cards, or fewer than 4 sit off-centre
        let per_line = (windows.len() as i32).min((workarea().width() - 100) / 340).clamp(1, 4) as u32;
        fl.set_max_children_per_line(per_line);
        fl.set_min_children_per_line(per_line);
        unfocus_children(fl);
        fl.show_all();
    }

    fn taskview_card(&self, w: &Window) -> gtk::Button {
        let card = css(gtk::Button::new(), &["tv-card"]);
        let bx = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let title = css(gtk::Label::new(Some(&w.name())), &["tv-title"]);
        title.set_xalign(0.0);
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        title.set_max_width_chars(28);
        head.pack_start(&gtk::Image::from_pixbuf(w.mini_icon().as_ref()), false, false, 0);
        head.pack_start(&title, true, true, 0);
        head.pack_end(&close_button(&card, w), false, false, 0);
        bx.pack_start(&head, false, false, 0);
        let thumb = x::window_thumbnail(w.xid(), 300, 190, w.is_minimized())
            .or_else(|| w.icon().and_then(|b| b.scale_simple(96, 96, InterpType::Bilinear)));
        let img = gtk::Image::from_pixbuf(thumb.as_ref());
        img.set_size_request(300, 190);
        bx.pack_start(&img, true, true, 0);
        card.add(&bx);
        let w = w.clone();
        card.connect_clicked(move |_| {
            let q = qs();
            q.close_taskview();
            let ts = q.xtime(); // after closing, as in alttab_commit
            if let Some(ws) = w.workspace() { ws.activate(ts); }
            w.activate(ts);
        });
        card
    }

    // ---------- sign-out screen (like Windows 11's Ctrl+Alt+Del screen) ----------
    pub fn toggle_signout(&self) {
        let busy = self.wn.signout.borrow().as_ref().map(|s| s.status.is_visible());
        match busy {
            None => self.show_signout(),
            Some(false) => self.close_signout(),
            Some(true) => {} // "Signing out": stays until the session ends, or gives up (signout_status)
        }
    }

    fn close_signout(&self) {
        if let Some(s) = self.wn.signout.borrow_mut().take() { motion::close(&s.win, |w| unsafe { w.destroy() }) }
    }

    fn signout_run(&self, cmd: &[&str]) { self.close_signout(); sys::spawn(cmd); }

    fn signout_status(&self, text: &str, cmd: &'static [&'static str]) {
        let s = self.wn.signout.borrow();
        let Some(s) = s.as_ref() else { return };
        s.list.hide();
        s.cancel.hide();
        s.corner.hide();
        s.status_label.set_text(text);
        s.status.show();
        glib::timeout_add_local_once(Duration::from_millis(700), move || sys::spawn(cmd));
        // if the session does not end (an app refused, say), give the desktop back
        glib::timeout_add_seconds_local_once(20, || qs().close_signout());
    }

    fn show_signout(&self) {
        let win = self.popup_window("Sign out options", "so-window");
        let d = gdk::Display::default().unwrap();
        let geo = d.primary_monitor().or_else(|| d.monitor(0)).map(|m| m.geometry()).unwrap_or(gdk::Rectangle::new(0, 0, 1280, 1024));
        win.move_(geo.x(), geo.y());
        win.set_default_size(geo.width(), geo.height());
        win.connect_key_press_event(|_, e| {
            let q = qs();
            let close = {
                let s = q.wn.signout.borrow();
                let Some(s) = s.as_ref() else { return glib::Propagation::Proceed };
                if e.keyval() != gdk::keys::constants::Escape || s.status.is_visible() { return glib::Propagation::Proceed; }
                let menu_open = s.menu.is_visible();
                if menu_open { s.menu.hide(); }
                !menu_open
            };
            if close { q.close_signout(); }
            glib::Propagation::Stop
        });
        win.connect_delete_event(|_, _| { qs().toggle_signout(); glib::Propagation::Stop }); // Alt+F4
        let overlay = gtk::Overlay::new();
        // the options, centred
        let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
        list.set_halign(gtk::Align::Center);
        list.set_valign(gtk::Align::Center);
        let mut options: Vec<(&str, Box<dyn Fn()>)> = vec![
            ("Lock", Box::new(|| qs().signout_run(&["xflock4"]))),
            ("Switch user", Box::new(|| qs().signout_run(&["dm-tool", "switch-to-greeter"]))),
            ("Sign out", Box::new(|| qs().signout_status("Signing out", &["xfce4-session-logout", "--logout"]))),
            ("Change a password", Box::new(|| qs().signout_run(&["xfce4-terminal", "--title=Change a password", "-x", "passwd"]))),
            ("Task Manager", Box::new(|| qs().signout_run(&["xfce4-taskmanager"]))),
        ];
        // switching users goes through LightDM; other login screens: none
        if glib::find_program_in_path("dm-tool").is_none() { options.retain(|o| o.0 != "Switch user"); }
        for (label, act) in options {
            let b = css(gtk::Button::new(), &["so-item"]);
            let l = gtk::Label::new(Some(label));
            l.set_xalign(0.0);
            b.add(&l);
            b.connect_clicked(move |_| act());
            list.pack_start(&b, false, false, 0);
        }
        overlay.add(&list);
        // Cancel, bottom centre
        let cancel = css(gtk::Button::with_label("Cancel"), &["so-cancel"]);
        cancel.set_halign(gtk::Align::Center);
        cancel.set_valign(gtk::Align::End);
        cancel.set_margin_bottom((geo.height() as f64 * 0.12) as i32);
        cancel.connect_clicked(|_| qs().close_signout());
        overlay.add_overlay(&cancel);
        // power button with its menu, bottom-right
        let corner = gtk::Box::new(gtk::Orientation::Vertical, 8);
        corner.set_halign(gtk::Align::End);
        corner.set_valign(gtk::Align::End);
        corner.set_margin_end(24);
        corner.set_margin_bottom(22);
        let menu = css(gtk::Box::new(gtk::Orientation::Vertical, 0), &["so-menu"]);
        let power_items: [(&str, &str, Box<dyn Fn()>); 3] = [
            ("weather-clear-night-symbolic", "Sleep", Box::new(|| qs().signout_run(&["xfce4-session-logout", "--suspend"]))),
            ("system-shutdown-symbolic", "Shut down", Box::new(|| qs().signout_status("Shutting down", &["xfce4-session-logout", "--halt"]))),
            ("view-refresh-symbolic", "Restart", Box::new(|| qs().signout_status("Restarting", &["xfce4-session-logout", "--reboot"]))),
        ];
        for (icon, label, act) in power_items {
            let b = gtk::Button::new();
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            row.pack_start(&gtk::Image::from_icon_name(Some(icon), gtk::IconSize::Menu), false, false, 0);
            let l = gtk::Label::new(Some(label));
            l.set_xalign(0.0);
            row.pack_start(&l, true, true, 0);
            b.add(&row);
            b.connect_clicked(move |_| act());
            menu.pack_start(&b, false, false, 0);
        }
        menu.set_halign(gtk::Align::End);
        let power = css(gtk::Button::new(), &["so-power"]);
        power.add(&gtk::Image::from_icon_name(Some("system-shutdown-symbolic"), gtk::IconSize::LargeToolbar));
        power.set_tooltip_text(Some("Power"));
        power.set_halign(gtk::Align::End);
        let m = menu.clone();
        power.connect_clicked(move |_| m.set_visible(!m.is_visible()));
        corner.pack_start(&menu, false, false, 0);
        corner.pack_start(&power, false, false, 0);
        overlay.add_overlay(&corner);
        // "Signing out" with a spinner, shown once an action has started
        let status = gtk::Box::new(gtk::Orientation::Vertical, 18);
        status.set_halign(gtk::Align::Center);
        status.set_valign(gtk::Align::Center);
        let spinner = gtk::Spinner::new();
        spinner.set_size_request(36, 36);
        spinner.start();
        let status_label = css(gtk::Label::new(None), &["so-status"]);
        status.pack_start(&spinner, false, false, 0);
        status.pack_start(&status_label, false, false, 0);
        overlay.add_overlay(&status);
        win.add(&overlay);
        win.show_all();
        menu.hide();
        status.hide();
        win.set_focus(None::<&gtk::Widget>); // GTK chose a button of the hidden menu, where the arrow keys lead nowhere
        if !crate::sys::xfce() { win.fullscreen(); }
        motion::open(&win, None);
        win.present();
        *self.wn.signout.borrow_mut() = Some(Signout { win, list, cancel, corner, menu, status, status_label });
    }

    // ---------- Alt+Tab switcher (Windows 11 style, with window previews) ----------
    // Alt+Tab runs "--alttab" while Alt is still held. The switcher then grabs the keyboard: Tab /
    // Shift+Tab / arrows move, releasing Alt switches, Esc cancels. A quick tap switches straight away.
    pub fn show_alttab(&self, reverse: bool) {
        if self.wn.alttab.borrow().is_some() { return self.alttab_move(if reverse { -1 } else { 1 }); }
        let screen = Screen::get();
        screen.force_update();
        let mut wins: Vec<Window> = screen.windows_stacked().into_iter().rev()
            .filter(|w| is_task(w, true) && on_desktop(w, &screen)).collect();
        if let Some(a) = screen.active_window() {
            if let Some(i) = wins.iter().position(|w| *w == a) { let a = wins.remove(i); wins.insert(0, a); }
        }
        if wins.is_empty() { return; }
        let index = if reverse { wins.len() - 1 } else { 1 } % wins.len();
        let win = self.popup_window("Window switcher", "at-window");
        win.set_type_hint(gdk::WindowTypeHint::Dialog);
        win.set_position(gtk::WindowPosition::CenterAlways);
        win.connect_key_press_event(|_, e| { qs().on_alttab_key(e); glib::Propagation::Stop });
        win.connect_key_release_event(|_, e| {
            use gdk::keys::constants as k;
            if [k::Alt_L, k::Alt_R, k::Meta_L, k::Meta_R].contains(&e.keyval()) { qs().alttab_commit(); }
            glib::Propagation::Stop
        });
        let d = gdk::Display::default().unwrap();
        let mon = d.primary_monitor().or_else(|| d.monitor(0)).map_or(gdk::Rectangle::new(0, 0, 1280, 1024), |m| m.geometry());
        // rows taller than the screen scroll, keeping the selection in view
        let width = (mon.width() as f64 * 0.92) as i32 - 30;
        let rows = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let (per_row, cards) = self.alttab_cards(&rows, &wins, width);
        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::External, gtk::PolicyType::External);
        scroll.set_propagate_natural_width(true);
        scroll.set_propagate_natural_height(true);
        scroll.set_max_content_width(width);
        scroll.set_max_content_height((mon.height() as f64 * 0.86) as i32);
        scroll.add(&rows);
        let panel = css(gtk::Box::new(gtk::Orientation::Horizontal, 0), &["at-panel"]);
        panel.add(&scroll);
        win.add(&panel);
        set_selected(&cards, index);
        win.show_all(); // no fade: it would show what is behind the frame
        *self.wn.alttab.borrow_mut() = Some(AltTab { win: win.clone(), rows, windows: wins, cards, index: Cell::new(index),
                                                     grab_tries: Cell::new(0), live_next: Cell::new(0), width, per_row });
        glib::timeout_add_local(Duration::from_millis(15), || qs().alttab_grab());
        let w = win.clone();
        glib::timeout_add_local(Duration::from_millis(50), move || qs().alttab_live(&w));
    }

    /// Every window its own card, side by side; up to AT_PER_ROW in one row (sized to fit across the screen), more
    /// windows continue on the next rows.
    fn alttab_cards(&self, rows: &gtk::Box, wins: &[Window], width: i32) -> (usize, Vec<Card>) {
        let (per_row, th) = alttab_layout(wins.len(), width);
        let cards = wins.iter().enumerate().map(|(i, w)| {
            if i % per_row == 0 { rows.pack_start(&gtk::Box::new(gtk::Orientation::Horizontal, 6), false, false, 0); }
            let c = self.alttab_card(w, th, true);
            c.button.connect_clicked(move |_| { let q = qs(); q.alttab_set(i); q.alttab_commit(); });
            if let Some(row) = rows.children().last().and_then(|r| r.downcast_ref::<gtk::Box>().cloned()) {
                row.pack_start(&c.button, false, false, 0);
            }
            c
        }).collect();
        glib::idle_add_local_once(|| qs().alttab_move(0)); // once laid out: scroll the selected card into view (Tab may have moved it already)
        (per_row, cards)
    }

    /// A window closed: lay out the others again. The selection stays on its window, or goes to the one after it.
    fn alttab_refill(&self) {
        let mut at = self.wn.alttab.borrow_mut();
        let Some(a) = at.as_mut() else { return };
        let (open, n) = (Screen::get().windows(), a.windows.len());
        let i = a.windows[..a.index.get()].iter().filter(|w| open.contains(w)).count();
        a.windows.retain(|w| open.contains(w));
        if a.windows.len() == n { return; }
        if a.windows.is_empty() { drop(at); return self.alttab_close(); }
        for r in a.rows.children() { unsafe { r.destroy() } }
        (a.per_row, a.cards) = self.alttab_cards(&a.rows, &a.windows, a.width);
        a.index.set(i.min(a.windows.len() - 1));
        set_selected(&a.cards, a.index.get());
        a.rows.show_all();
        let (_, nat) = a.win.preferred_size();
        a.win.resize(nat.width, nat.height); // a shown window keeps its old size otherwise
    }

    /// A window's card: title and icon over its picture; th is the picture's height.
    pub fn alttab_card(&self, w: &Window, th: i32, close: bool) -> Card {
        let card = css(gtk::Button::new(), &["at-card"]);
        card.set_can_focus(false);
        let bx = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        head.pack_start(&gtk::Image::from_pixbuf(w.mini_icon().as_ref()), false, false, 0);
        let title = css(gtk::Label::new(Some(&w.name())), &["at-title"]);
        title.set_xalign(0.0);
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        title.set_max_width_chars(26);
        head.pack_start(&title, true, true, 0);
        if close {
            let x = close_button(&card, w);
            x.set_can_focus(false); // the switcher has its own keys; GTK drew its focus outline around the first X
            head.pack_end(&x, false, false, 0);
        }
        bx.pack_start(&head, false, false, 0);
        let (_, _, gw, gh) = w.client_geometry();
        let tw = if gh > 0 { (th * 29 / 15).min((th as f64 * gw as f64 / gh as f64) as i32).max(th * 11 / 15) }
                 else { th * 8 / 5 };
        let thumb = x::window_thumbnail(w.xid(), tw, th, w.is_minimized())
            .or_else(|| w.icon().and_then(|b| b.scale_simple(th * 2 / 5, th * 2 / 5, InterpType::Bilinear)));
        let img = gtk::Image::from_pixbuf(thumb.as_ref());
        img.set_size_request(tw, th);
        bx.pack_start(&img, false, false, 0);
        card.add(&bx);
        Card { button: card, live: (!w.is_minimized()).then(|| (w.clone(), img, tw, th)) }
    }

    fn alttab_set(&self, i: usize) {
        if let Some(a) = self.wn.alttab.borrow().as_ref() {
            a.index.set(i);
            set_selected(&a.cards, i);
        }
    }

    fn alttab_move(&self, step: i32) {
        let Some((i, n)) = self.wn.alttab.borrow().as_ref().map(|a| (a.index.get(), a.windows.len())) else { return };
        self.alttab_set((i as i32 + step).rem_euclid(n as i32) as usize);
    }

    fn alt_held() -> bool {
        let d = gdk::Display::default().unwrap();
        let Some(p) = d.default_seat().and_then(|s| s.pointer()) else { return false };
        gdk::Window::default_root_window().device_position(&p).3.contains(gdk::ModifierType::MOD1_MASK)
    }

    fn alttab_grab(&self) -> glib::ControlFlow {
        let Some((gdkwin, tries)) = self.wn.alttab.borrow().as_ref().map(|a| (a.win.window(), a.grab_tries.clone()))
        else { return glib::ControlFlow::Break };
        if let Some(gw) = gdkwin.filter(|g| g.is_viewable()) {
            let seat = gdk::Display::default().unwrap().default_seat().unwrap();
            if seat.grab(&gw, gdk::SeatCapabilities::KEYBOARD, false, None, None, None) == gdk::GrabStatus::Success {
                // the mouse too, or the window manager takes every click while Alt is down (Alt+drag moves windows);
                // not a must: a game may hold it
                let _ = seat.grab(&gw, gdk::SeatCapabilities::ALL_POINTING, true, None, None, None);
                if !Self::alt_held() { self.alttab_commit(); } // Alt let go before we could see it
                return glib::ControlFlow::Break;
            }
        }
        tries.set(tries.get() + 1);
        if tries.get() > 70 { self.alttab_commit(); return glib::ControlFlow::Break; } // ~1 s: switch to the selection
        glib::ControlFlow::Continue
    }

    fn on_alttab_key(&self, e: &gdk::EventKey) {
        use gdk::keys::constants as k;
        let kv = e.keyval();
        if kv == k::ISO_Left_Tab || (kv == k::Tab && e.state().contains(gdk::ModifierType::SHIFT_MASK)) { self.alttab_move(-1); }
        else if [k::Tab, k::Right].contains(&kv) { self.alttab_move(1); }
        else if kv == k::Left { self.alttab_move(-1); }
        else if [k::Down, k::Up].contains(&kv) {   // a row down or up (with one row: the next or previous window)
            let per_row = self.wn.alttab.borrow().as_ref().map_or(1, |a| if a.windows.len() > a.per_row { a.per_row } else { 1 });
            self.alttab_move(if kv == k::Down { per_row as i32 } else { -(per_row as i32) });
        }
        else if [k::Return, k::KP_Enter, k::space].contains(&kv) { self.alttab_commit(); }
        else if kv == k::Escape { self.alttab_close(); }
    }

    fn alttab_commit(&self) {
        let Some(w) = self.wn.alttab.borrow().as_ref().map(|a| a.windows[a.index.get()].clone()) else { return };
        self.alttab_close();
        // stamp after closing: the window manager hands focus back (to a full-screen game, say) when the
        // switcher closes, and a request stamped before that hand-back is dropped as out of date
        w.activate(self.xtime());
    }

    fn alttab_close(&self) {
        if let Some(a) = self.wn.alttab.borrow_mut().take() {
            if let Some(s) = gdk::Display::default().and_then(|d| d.default_seat()) { s.ungrab(); }
            unsafe { a.win.destroy() }
        }
    }

    /// Redraw the cards' pictures so videos and games keep moving. At most about 10 ms of work a tick
    /// (about 5 ms a card), so Tab and Alt presses are never held up for long.
    fn alttab_live(&self, win: &gtk::Window) -> glib::ControlFlow {
        let at = self.wn.alttab.borrow();
        let Some(a) = at.as_ref().filter(|a| a.win == *win) else { return glib::ControlFlow::Break };
        let live: Vec<_> = a.cards.iter().filter_map(|c| c.live.as_ref()).collect();
        let end = std::time::Instant::now() + Duration::from_millis(10);
        for _ in 0..live.len() {
            if std::time::Instant::now() >= end { break; }
            let (w, img, tw, th) = live[a.live_next.get() % live.len()];
            a.live_next.set(a.live_next.get() + 1);
            if x::keep_picture(w.xid()) {
                if let Some(pb) = x::kept_thumbnail(w.xid(), *tw, *th) { img.set_from_pixbuf(Some(&pb)); }
            }
        }
        glib::ControlFlow::Continue
    }

    /// Keep every window's compositor picture current (x::keep_picture). A window gets a new one each
    /// time it is shown again or resized; the one held at a minimize is what Alt+Tab shows.
    pub fn watch_pictures(&self) {
        let screen = Screen::get();
        fn track(w: &Window) {
            w.connect_changed("state-changed", |w| { x::keep_picture(w.xid()); });
            w.connect_changed("geometry-changed", |w| {
                let (_, _, cw, ch) = w.client_geometry();
                if !x::kept(w.xid()).is_some_and(|k| (k.w, k.h) == (cw, ch)) { x::keep_picture(w.xid()); }
            });
            x::keep_picture(w.xid());
        }
        screen.connect_window("window-opened", track);
        screen.connect_window("window-closed", |w| {
            x::forget_picture(w.xid());
            if !is_task(w, true) { return; }
            glib::idle_add_local_once(|| {
                let q = qs();
                q.alttab_refill();
                let cards = q.wn.taskview.borrow().as_ref().map(|t| t.1.clone());
                if let Some(fl) = cards { q.fill_taskview(&fl); }
            });
        });
        screen.connect_changed("active-window-changed", || {
            if let Some(w) = Screen::get().active_window() { x::keep_picture(w.xid()); }
        });
        // windows on the desktop switched to were just shown again
        screen.connect_changed("active-workspace-changed", || {
            glib::timeout_add_local_once(Duration::from_millis(300), || {
                for w in Screen::get().windows() { x::keep_picture(w.xid()); }
            });
        });
        for w in screen.windows() { track(&w); } // already listed: no window-opened will come for these
    }

    // ---------- Win+arrow snapping ----------
    pub fn snap(&self, direction: &str) {
        let screen = Screen::get();
        screen.force_update();
        let Some(w) = screen.active_window().filter(|w| is_task(w, true)) else { return };
        let (cur, area) = (snap_zone(&w), work_area(&w));
        let Some(target) = snap_move(direction, cur) else { return };
        let xid = w.xid() as u64;
        if cur == "normal" && target != "minimize" { self.wn.snap_saved.borrow_mut().insert(xid, visible_rect(&w)); }
        match target {
            "minimize" => w.minimize(),
            "max" => w.maximize(),
            "restore" => {
                let saved = self.wn.snap_saved.borrow_mut().remove(&xid);
                if cur == "max" { return w.unmaximize(); }
                let (x, y, ww, hh) = area;
                place_window(&w, saved.unwrap_or((x + ww / 5, y + hh / 7, ww * 3 / 5, hh * 5 / 7)));
            }
            _ => {
                let rect = zone(target, area);
                if cur == "max" {
                    w.unmaximize();
                    let w = w.clone();
                    glib::timeout_add_local_once(Duration::from_millis(90), move || place_window(&w, rect));
                } else {
                    place_window(&w, rect);
                }
                if target == "left" || target == "right" {
                    let other = if target == "left" { "right" } else { "left" };
                    glib::timeout_add_local_once(Duration::from_millis(200), move || qs().show_snap_assist(&w, other));
                }
            }
        }
    }

    /// Snap assist: after snapping to one half, pick a window for the other half.
    fn show_snap_assist(&self, snapped: &Window, side: &'static str) {
        self.close_snap_assist();
        let others: Vec<Window> = workspace_windows(true).into_iter().rev().filter(|w| w != snapped).collect();
        let area = work_area(snapped);
        if others.is_empty() || others.iter().any(|w| !w.is_minimized() && snap_zone(w) == side && work_area(w) == area) { return; }
        let (x, y, ww, hh) = zone(side, area);
        let win = self.popup_window("Snap assist", "sa-window");
        win.set_resizable(false);
        win.set_size_request(ww, hh);
        win.move_(x, y);
        let fl = flow((others.len() as i32).min((ww - 40) / 330).max(1) as u32);
        fl.set_halign(gtk::Align::Center);
        fl.set_valign(gtk::Align::Center);
        let cards: Vec<Card> = others.iter().enumerate().map(|(i, w)| {
            let c = self.alttab_card(w, 150, false);
            c.button.connect_clicked(move |_| qs().on_snap_assist_pick(i));
            fl.add(&c.button);
            c
        }).collect();
        unfocus_children(&fl);
        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.add(&fl);
        win.add(&scroll);
        win.add_events(gdk::EventMask::BUTTON_PRESS_MASK);
        win.connect_button_press_event(|_, _| { qs().close_snap_assist(); glib::Propagation::Stop });
        win.connect_key_press_event(|_, e| { qs().on_snap_assist_key(e); glib::Propagation::Stop });
        win.connect_focus_out_event(|_, _| { if !x::media_key_held() { qs().close_snap_assist(); } glib::Propagation::Proceed });
        set_selected(&cards, 0);
        motion::open(&win, None);
        win.show_all();
        win.present_with_time(self.xtime());
        *self.wn.sa.borrow_mut() = Some(SnapAssist { win, windows: others, cards, side, area, index: Cell::new(0) });
    }

    fn on_snap_assist_key(&self, e: &gdk::EventKey) {
        use gdk::keys::constants as k;
        let kv = e.keyval();
        let step = if [k::Right, k::Down, k::Tab].contains(&kv) { 1 } else if [k::Left, k::Up, k::ISO_Left_Tab].contains(&kv) { -1 } else { 0 };
        if kv == k::Escape { return self.close_snap_assist(); }
        let pick = {
            let sa = self.wn.sa.borrow();
            let Some(s) = sa.as_ref() else { return };
            if step != 0 {
                let i = (s.index.get() as i32 + step).rem_euclid(s.cards.len() as i32) as usize;
                s.index.set(i);
                set_selected(&s.cards, i);
                None
            } else if [k::Return, k::KP_Enter, k::space].contains(&kv) { Some(s.index.get()) } else { None }
        };
        if let Some(i) = pick { self.on_snap_assist_pick(i); }
    }

    fn on_snap_assist_pick(&self, i: usize) {
        let Some((w, rect)) = self.wn.sa.borrow().as_ref().map(|s| (s.windows[i].clone(), zone(s.side, s.area))) else { return };
        self.close_snap_assist();
        let ts = self.xtime();
        if w.is_minimized() { w.unminimize(ts); }
        if snap_zone(&w) == "normal" { self.wn.snap_saved.borrow_mut().insert(w.xid() as u64, visible_rect(&w)); }
        let delay = if w.is_maximized() { 90 } else { 30 };
        if w.is_maximized() { w.unmaximize(); }
        let wc = w.clone();
        glib::timeout_add_local_once(Duration::from_millis(delay), move || place_window(&wc, rect));
        w.activate(ts);
    }

    fn close_snap_assist(&self) {
        let sa = self.wn.sa.borrow_mut().take();
        if let Some(s) = sa { motion::close(&s.win, |w| unsafe { w.destroy() }) }
    }

    // ---------- Win+M, Win+Shift+M, Win+Home ----------
    pub fn minimize_all(&self, except_active: bool) {
        let active = Screen::get().active_window();
        let wins: Vec<Window> = hideable().into_iter().filter(|w| !(except_active && Some(w) == active.as_ref())).collect();
        if except_active && wins.is_empty() && !self.wn.min_saved.borrow().is_empty() {
            return self.restore_minimized(); // Win+Home again brings them back
        }
        for w in &wins { w.minimize(); }
        let now: Vec<u64> = wins.iter().map(|w| w.xid() as u64).collect();
        let mut saved = self.wn.min_saved.borrow_mut();
        *saved = hidden_list(&saved, &now);
    }

    /// The taskbar's far-right button: hides every window, and brings them back on the next press.
    pub fn show_desktop(&self) {
        if hideable().is_empty() { self.restore_minimized() } else { self.minimize_all(false) }
    }

    pub fn restore_minimized(&self) {
        let screen = Screen::get();
        screen.force_update();
        let ts = self.xtime();
        let saved = std::mem::take(&mut *self.wn.min_saved.borrow_mut());
        let all = screen.windows();
        for xid in saved { // bottom first, so the top window ends up in front
            if let Some(w) = all.iter().find(|w| w.xid() as u64 == xid && w.is_minimized()) { w.unminimize(ts); }
        }
    }

    // ---------- desktops: Win+Ctrl+D, Win+Ctrl+F4 ----------
    fn go_to_desktop(&self, index: i32, tries: u32) {
        let screen = Screen::get();
        screen.force_update();
        if let Some(ws) = screen.workspace(index) { ws.activate(self.xtime()); }
        else if tries > 0 {
            glib::timeout_add_local_once(Duration::from_millis(60), move || qs().go_to_desktop(index, tries - 1));
        }
    }

    pub fn new_desktop(&self) {
        let screen = Screen::get();
        screen.force_update();
        let n = screen.workspace_count();
        screen.change_workspace_count(n + 1);
        glib::timeout_add_local_once(Duration::from_millis(60), move || qs().go_to_desktop(n, 15));
    }

    /// Close the current desktop; its windows move to the one on its left.
    pub fn close_desktop(&self) {
        let screen = Screen::get();
        screen.force_update();
        let n = screen.workspace_count();
        let Some(cur) = screen.active_workspace().filter(|_| n > 1) else { return };
        let ci = cur.number();
        for w in screen.windows() {
            let Some(ws) = w.workspace() else { continue };
            if w.is_pinned() || ws.number() < ci { continue; }
            if let Some(to) = screen.workspace((ws.number() - 1).max(0)) { w.move_to_workspace(&to); }
        }
        self.go_to_desktop((ci - 1).max(0), 15);
        glib::timeout_add_local_once(Duration::from_millis(150), move || Screen::get().change_workspace_count(n - 1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snap_rules() {
        assert_eq!(snap_move("left", "normal"), Some("left"));
        assert_eq!(snap_move("left", "right"), Some("restore"));
        assert_eq!(snap_move("up", "bl"), Some("left"));
        assert_eq!(snap_move("down", "normal"), Some("minimize"));
        assert_eq!(snap_move("up", "max"), None);
    }
    #[test]
    fn win_m_again_forgets_nothing() {
        assert_eq!(hidden_list(&[1, 2], &[]), [1, 2]);        // nothing left to hide: the same ones come back
        assert_eq!(hidden_list(&[1, 2], &[3]), [1, 2, 3]);    // a window opened since joins them
        assert_eq!(hidden_list(&[1, 2], &[2]), [2]);          // 2 was brought back by hand: 1 was left hidden on purpose
    }
    #[test]
    fn zones() {
        let z = vec![("left", (0, 0, 640, 976)), ("tr", (640, 0, 640, 488))];
        assert_eq!(zone_of((2, 3, 600, 960), &z), "left"); // a terminal a little short
        assert_eq!(zone_of((640, 0, 640, 488), &z), "tr");
        assert_eq!(zone_of((100, 100, 500, 500), &z), "normal");
    }
}

#[cfg(test)]
mod alttab_tests {
    #[test]
    fn rows_of_five_that_fit_the_screen() {
        let w = 1736; // 1920 px screen, 92% less the panel's padding
        assert_eq!(super::alttab_layout(1, w), (1, super::AT_THUMB_H));   // few windows: full-size pictures
        assert_eq!(super::alttab_layout(3, w), (3, super::AT_THUMB_H));
        let (per_row, th) = super::alttab_layout(5, w);
        assert_eq!(per_row, 5);
        assert!(5 * (th * 29 / 15 + 24) <= w, "five cards fit across the screen");
        assert_eq!(super::alttab_layout(12, w), (5, th));                  // more than 5: rows of 5, same size
        assert_eq!(super::alttab_layout(5, 200).1, 80);                    // tiny screens: pictures stay readable
    }
}
