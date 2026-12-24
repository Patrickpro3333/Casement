//! The Windows 11 Start menu: search, Pinned, Recommended, All apps, and the power and user menus.

use crate::apps::{self, app_info};
use crate::flyout::{css, workarea};
use crate::{motion, qs, sys, tray::taskbar_box, x, Qs};
use gtk::{gdk, gio, glib, prelude::*};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

const START_W: i32 = 640;
const START_H: i32 = 720;
const PIN_COLS: i32 = 6;
const PIN_ROWS: i32 = 3;
const TILE_H: i32 = 84;
const DEFAULT_PINS: [&str; 4] = ["firefox.desktop", "thunar.desktop", "xfce4-terminal.desktop", "xfce-settings-manager.desktop"];

#[derive(Clone)]
pub enum Action { Cmd(&'static [&'static str]), Func(Rc<dyn Fn()>) }
pub type Entries = Vec<(&'static str, &'static str, Action)>;

fn power_entries() -> Entries {
    vec![("system-suspend", "Sleep", Action::Cmd(&["xfce4-session-logout", "--suspend"])),
         ("system-shutdown", "Shut down", Action::Cmd(&["xfce4-session-logout", "--halt", "--fast"])),
         ("system-reboot", "Restart", Action::Cmd(&["xfce4-session-logout", "--reboot", "--fast"]))]
}
fn user_entries() -> Entries {
    vec![("system-lock-screen", "Lock", Action::Cmd(&["xflock4"])),
         ("system-log-out", "Sign out", Action::Cmd(&["xfce4-session-logout", "--logout", "--fast"]))]
}

#[derive(Clone)]
struct Ui { win: gtk::Window, search: gtk::SearchEntry, stack: gtk::Stack, pin_grid: gtk::Grid, rec_grid: gtk::Grid,
            all_box: gtk::Box, recent_box: gtk::Grid, results: gtk::Box, bar: gtk::Box, recents: gtk::Box }

#[derive(Default)]
pub struct State {
    ui: RefCell<Option<Ui>>,
    closed_at: Cell<Option<Instant>>,
    menu_open: Cell<bool>,
    apps: RefCell<Option<Vec<gio::AppInfo>>>,
    all_built: Cell<bool>,
    best: RefCell<Option<Rc<dyn Fn()>>>,
    searched: RefCell<String>, // what the results on screen are for
    menu: RefCell<Option<gtk::Menu>>,
    search_mode: Cell<bool>,   // the window shows Search's layout (Recent searches), not Start's
    closed_search: Cell<bool>, // the layout it had when it last closed
}

impl State { fn ui(&self) -> Option<Ui> { self.ui.borrow().clone() } }

fn pin_file() -> String { sys::home(".config/win11/start-pinned.json") }

/// A symbolic icon drawn in one colour at an exact size (None if missing).
pub fn sym_pixbuf(name: &str, size: i32) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    let info = gtk::IconTheme::default()?.lookup_icon(name, size, gtk::IconLookupFlags::FORCE_SIZE)?;
    info.load_symbolic(&gdk::RGBA::new(1.0, 1.0, 1.0, 1.0), None, None, None).ok().map(|r| r.0)
}

fn clear(c: &impl IsA<gtk::Container>) { for ch in c.children() { unsafe { ch.destroy() } } }

pub fn label(text: &str, chars: i32) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    l.set_max_width_chars(chars);
    l
}

fn sm_icon(gicon: Option<gio::Icon>, size: i32) -> gtk::Image {
    let g = gicon.unwrap_or_else(|| gio::ThemedIcon::new("application-x-executable").upcast());
    let img = gtk::Image::from_gicon(&g, gtk::IconSize::Dialog);
    img.set_pixel_size(size);
    img
}

/// A Gtk.Menu of (icon name, label, action) rows.
pub fn icon_menu(entries: Entries) -> gtk::Menu {
    let menu = gtk::Menu::new();
    for (icon, text, action) in entries {
        let item = gtk::MenuItem::new();
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.pack_start(&gtk::Image::from_icon_name(Some(icon), gtk::IconSize::Menu), false, false, 0);
        let l = gtk::Label::new(Some(text));
        l.set_xalign(0.0);
        row.pack_start(&l, true, true, 0);
        item.add(&row);
        item.connect_activate(move |_| match &action { Action::Func(f) => f(), Action::Cmd(c) => sys::spawn(c) });
        menu.append(&item);
    }
    menu.show_all();
    menu
}

fn recent_items(limit: usize) -> Vec<gtk::RecentInfo> {
    let Some(m) = gtk::RecentManager::default() else { return vec![] };
    let mut items: Vec<_> = m.items().into_iter().filter(|r| r.is_local() && r.exists()).collect();
    items.sort_by_key(|r| std::cmp::Reverse(r.modified()));
    items.truncate(limit);
    items
}

impl Qs {
    pub fn toggle_start(&self) { self.toggle_menu(false) }

    /// The Search button and Win+S: Start's window in Search's own layout (Recent searches), as in Windows 11.
    pub fn toggle_search(&self) { self.toggle_menu(true) }

    fn toggle_menu(&self, search: bool) {
        let st = &self.st;
        let open = st.ui().is_some_and(|u| motion::shown(&u.win));
        if open && st.search_mode.get() == search {
            self.close_start();
            st.closed_at.set(None); // closed by this press itself: the next press may open it at once
        } else if open || st.closed_search.get() != search
            || st.closed_at.get().map_or(true, |t| t.elapsed() > Duration::from_millis(350)) {
            // (not the click that just closed this same layout by focus loss; the other button switches at once)
            self.show_start(search);
        }
    }

    pub fn close_start(&self) {
        if let Some(u) = self.st.ui().filter(|u| motion::shown(&u.win)) {
            motion::close(&u.win, |w| w.hide());
            taskbar_box(if self.st.search_mode.get() { "launcher-22" } else { "launcher-32" }, false);
            self.st.closed_at.set(Some(Instant::now()));
            self.st.closed_search.set(self.st.search_mode.get());
        }
    }

    /// Built once at start-up and kept, so opening Start only has to show a ready window.
    pub fn prebuild_start(&self) {
        if self.st.ui().is_some() { return; }
        let u = self.build_start();
        if let Some(c) = u.win.child() { c.show_all(); }
        u.win.realize();
        *self.st.ui.borrow_mut() = Some(u);
        self.refresh_start();
    }

    fn refresh_start(&self) {
        if let Some(u) = self.st.ui() {
            self.sm_fill_pins();
            self.sm_fill_recent(&u.rec_grid, 6, 2);
        }
    }

    fn show_start(&self, search: bool) {
        if self.st.ui().is_none() { self.prebuild_start(); }
        let Some(u) = self.st.ui() else { return };
        self.st.search_mode.set(search);
        taskbar_box("launcher-32", !search);
        taskbar_box("launcher-22", search);
        u.search.set_text("");
        self.on_start_search(&u.search);
        if search { u.search.style_context().add_class("sr-search") } else { u.search.style_context().remove_class("sr-search") }
        u.bar.set_visible(!search);
        self.start_view(self.home_view());
        let wa = workarea();
        let height = START_H.min(wa.height() - 24);
        u.win.resize(START_W, height);
        let pos = (wa.x() + 12, wa.y() + wa.height() - height - 12);
        u.win.move_(pos.0, pos.1);
        motion::open(&u.win, Some(pos));
        u.win.show();
        u.win.present_with_time(self.xtime());
        u.search.grab_focus();
        // pins and recent files can have changed while it was closed: refresh once it is on screen
        glib::idle_add_local_once(|| qs().refresh_start());
    }

    fn build_start(&self) -> Ui {
        let win = self.popup_window("Start", "sm-window");
        win.set_app_paintable(false); // paint the solid background: no see-through, no blur
        win.set_type_hint(gdk::WindowTypeHint::Utility);
        win.set_default_size(START_W, START_H);
        win.connect_focus_out_event(|_, _| {
            glib::timeout_add_local_once(Duration::from_millis(150), || qs().start_focus_check());
            glib::Propagation::Proceed
        });
        win.connect_key_press_event(|_, e| qs().on_start_key(e));
        win.connect_delete_event(|_, _| { qs().close_start(); glib::Propagation::Stop });
        gio::AppInfoMonitor::get().connect_changed(|_| { qs().st.apps.borrow_mut().take(); });

        let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
        win.add(&outer);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        body.set_margin_top(28);
        body.set_margin_start(32);
        body.set_margin_end(32);
        outer.pack_start(&body, true, true, 0);

        let search = css(gtk::SearchEntry::new(), &["sm-search"]);
        search.connect_search_changed(|e| qs().on_start_search(e));
        search.connect_activate(|e| { qs().on_start_search(e); let b = qs().st.best.borrow().clone(); if let Some(b) = b { b() } });
        search.connect_key_press_event(|_, e| {
            use gdk::keys::constants as k;
            if [k::Down, k::Tab].contains(&e.keyval()) {
                let q = qs();
                if let Some(u) = q.st.ui() { q.on_start_search(&u.search); }
                if let Some(c) = q.st.ui().and_then(|u| u.stack.visible_child()) {
                    if c.child_focus(gtk::DirectionType::TabForward) { return glib::Propagation::Stop; }
                }
            }
            glib::Propagation::Proceed
        });
        // GTK hides a placeholder while the box has the cursor; Windows keeps showing it
        let over = gtk::Overlay::new();
        over.add(&search);
        let hint = css(gtk::Label::new(Some("Search for apps, settings, and documents")), &["sm-hint"]);
        hint.set_halign(gtk::Align::Start);
        hint.set_margin_start(37);
        over.add_overlay(&hint);
        over.set_overlay_pass_through(&hint, true);
        let h = hint.clone();
        search.connect_changed(move |e| h.set_visible(e.text().is_empty()));
        body.pack_start(&over, false, false, 0);
        let real = glib::real_name().to_string_lossy().to_string();
        let name = if !real.is_empty() && real != "Unknown" { real } else { glib::user_name().to_string_lossy().to_string() };

        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.set_transition_duration(110);
        stack.set_homogeneous(false);
        stack.set_margin_top(26);
        body.pack_start(&stack, true, true, 0);

        // home: Pinned and Recommended
        let home = gtk::Box::new(gtk::Orientation::Vertical, 0);
        home.pack_start(&sm_header("Pinned", "All", || qs().start_view("all"), false), false, false, 0);
        let pin_grid = gtk::Grid::new();
        pin_grid.set_column_homogeneous(true);
        pin_grid.set_row_spacing(2);
        let pins = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        pins.set_hscrollbar_policy(gtk::PolicyType::Never);
        pins.set_size_request(-1, PIN_ROWS * (TILE_H + 2));
        pins.set_margin_top(10);
        pins.add(&pin_grid);
        home.pack_start(&pins, false, false, 0);
        let rec_head = sm_header("Recommended", "More", || qs().start_view("recent"), false);
        rec_head.set_margin_top(22);
        home.pack_start(&rec_head, false, false, 0);
        let rec_grid = rec_grid_new();
        rec_grid.set_margin_top(10);
        home.pack_start(&rec_grid, false, false, 0);
        stack.add_named(&home, "home");

        // All apps, the longer Recommended list, and search results
        let all_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        stack.add_named(&sm_page("All", &all_box), "all");
        let recent_box = rec_grid_new();
        stack.add_named(&sm_page("Recommended", &recent_box), "recent");
        let results = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_hscrollbar_policy(gtk::PolicyType::Never);
        scroll.add(&results);
        stack.add_named(&scroll, "search");

        // Search's layout: Recent searches, with you and Settings on the right
        let rec_page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let title = css(gtk::Label::new(Some("Recent searches")), &["sr-title"]);
        title.set_xalign(0.0);
        head.pack_start(&title, true, true, 0);
        let gear = act_button("preferences-system-symbolic", "Settings");
        gear.connect_clicked(|_| { qs().close_start(); sys::spawn(&["xfce4-settings-manager"]); });
        head.pack_end(&gear, false, false, 0);
        let initial = css(gtk::Button::with_label(&name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()),
                          &["sr-initial"]);
        initial.set_relief(gtk::ReliefStyle::None);
        initial.set_valign(gtk::Align::Center);
        initial.set_tooltip_text(Some(&name));
        initial.connect_clicked(|b| qs().sm_popup(user_entries(), b.upcast_ref(), Some((gdk::Gravity::SouthEast, gdk::Gravity::NorthEast)), None));
        head.pack_end(&initial, false, false, 0);
        rec_page.pack_start(&head, false, false, 0);
        let recents = gtk::Box::new(gtk::Orientation::Vertical, 2);
        recents.set_margin_top(14);
        let rscroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        rscroll.set_hscrollbar_policy(gtk::PolicyType::Never);
        rscroll.add(&recents);
        rec_page.pack_start(&rscroll, true, true, 0);
        stack.add_named(&rec_page, "recents");

        // bottom bar: you on the left, the power button on the right
        let bar = css(gtk::Box::new(gtk::Orientation::Horizontal, 0), &["sm-bottom"]);
        bar.set_size_request(-1, 64);
        let user = css(gtk::Button::new(), &["sm-user"]);
        user.set_relief(gtk::ReliefStyle::None);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.pack_start(&sm_avatar(32), false, false, 0);
        row.pack_start(&gtk::Label::new(Some(&name)), false, false, 0);
        user.add(&row);
        user.set_valign(gtk::Align::Center);
        user.set_margin_start(36);
        user.connect_clicked(|b| qs().sm_popup(user_entries(), b.upcast_ref(), Some((gdk::Gravity::NorthWest, gdk::Gravity::SouthWest)), None));
        bar.pack_start(&user, false, false, 0);
        let power = css(gtk::Button::new(), &["sm-power"]);
        power.set_relief(gtk::ReliefStyle::None);
        power.add(&gtk::Image::from_pixbuf(sym_pixbuf("system-shutdown-symbolic", 18).as_ref()));
        power.set_tooltip_text(Some("Power"));
        power.set_valign(gtk::Align::Center);
        power.set_margin_end(36);
        power.connect_clicked(|b| qs().sm_popup(power_entries(), b.upcast_ref(), Some((gdk::Gravity::North, gdk::Gravity::South)), None));
        bar.pack_end(&power, false, false, 0);
        outer.pack_end(&bar, false, false, 0);
        Ui { win, search, stack, pin_grid, rec_grid, all_box, recent_box, results, bar, recents }
    }

    /// The first page of the layout on screen: Start's Pinned and Recommended, or Search's Recent searches.
    fn home_view(&self) -> &'static str { if self.st.search_mode.get() { "recents" } else { "home" } }

    fn sr_fill_recents(&self) {
        let Some(u) = self.st.ui() else { return };
        clear(&u.recents);
        let now = glib::DateTime::now_local().map(|d| d.to_unix()).unwrap_or(0);
        let rows: Vec<_> = apps::recent_ids(&apps::load_usage()).into_iter()
            .filter_map(|(d, t)| app_info(&d).filter(|a| a.should_show()).map(|a| (a, t))).take(10).collect();
        for (info, last) in &rows { u.recents.pack_start(&self.sr_row(info, now - last), false, false, 0); }
        if rows.is_empty() {
            let l = css(gtk::Label::new(Some("Apps you open will show up here.")), &["sm-empty"]);
            l.set_xalign(0.0);
            l.set_margin_start(10);
            u.recents.pack_start(&l, false, false, 0);
        }
        u.recents.show_all();
    }

    /// One app in Recent searches: its icon on a tile, name and kind, and how long ago; while the pointer is on it,
    /// Pin/Unpin (to Start) and Remove take the place of the time.
    fn sr_row(&self, info: &gio::DesktopAppInfo, ago: i64) -> gtk::EventBox {
        let did = info.id().map(|s| s.to_string()).unwrap_or_default();
        let ev = gtk::EventBox::new();
        ev.add_events(gdk::EventMask::ENTER_NOTIFY_MASK | gdk::EventMask::LEAVE_NOTIFY_MASK);
        let row = css(gtk::Box::new(gtk::Orientation::Horizontal, 0), &["sr-item"]);
        ev.add(&row);
        let main = css(gtk::Button::new(), &["sr-main"]);
        main.set_relief(gtk::ReliefStyle::None);
        let bx = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        let tile = css(gtk::Box::new(gtk::Orientation::Horizontal, 0), &["sr-tile"]);
        tile.set_size_request(40, 40);
        tile.pack_start(&sm_icon(info.icon(), 26), true, true, 0);
        bx.pack_start(&tile, false, false, 0);
        let texts = gtk::Box::new(gtk::Orientation::Vertical, 1);
        texts.set_valign(gtk::Align::Center);
        texts.pack_start(&label(&info.display_name(), 40), false, false, 0);
        let system = info.categories().is_some_and(|c| c.split(';').any(|c| c == "System" || c == "Settings"));
        texts.pack_start(&css(label(if system { "System" } else { "App" }, 20), &["sm-sub"]), false, false, 0);
        bx.pack_start(&texts, true, true, 0);
        main.add(&bx);
        let i = info.clone();
        main.connect_clicked(move |_| qs().sm_launch(&i));
        let i = info.clone();
        main.connect_button_press_event(move |w, e| qs().sm_on_press(w.upcast_ref(), e, &|| qs().sm_app_menu(&i)));
        row.pack_start(&main, true, true, 0);

        let right = gtk::Stack::new();
        right.set_valign(gtk::Align::Center);
        right.set_margin_end(8);
        right.add_named(&css(gtk::Label::new(Some(&apps::ago_text(ago))), &["sr-time"]), "when");
        let acts = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        let pinned = self.sm_pins().contains(&did);
        let pin = act_button(if pinned { "view-pin-off-symbolic" } else { "view-pin-symbolic" },
                             if pinned { "Unpin from Start" } else { "Pin to Start" });
        let d = did.clone();
        pin.connect_clicked(move |_| { qs().sm_set_pin(&d, !pinned, false); qs().sr_fill_recents(); });
        acts.pack_start(&pin, false, false, 0);
        let remove = act_button("window-close-symbolic", "Remove from Recent searches");
        remove.style_context().add_class("sr-close");
        remove.connect_clicked(move |_| { apps::hide_from_recent(&did); qs().sr_fill_recents(); });
        acts.pack_start(&remove, false, false, 0);
        right.add_named(&acts, "actions");
        row.pack_end(&right, false, false, 0);

        let (r, s) = (row.clone(), right.clone());
        ev.connect_enter_notify_event(move |_, _| {
            r.style_context().add_class("sr-hover");
            s.set_visible_child_name("actions");
            glib::Propagation::Proceed
        });
        ev.connect_leave_notify_event(move |_, e| {
            if e.detail() != gdk::NotifyType::Inferior { // (not when moving onto the row's own buttons)
                row.style_context().remove_class("sr-hover");
                right.set_visible_child_name("when");
            }
            glib::Propagation::Proceed
        });
        ev
    }

    fn start_view(&self, name: &str) {
        let Some(u) = self.st.ui() else { return };
        match name { "all" => self.sm_fill_all(), "recent" => self.sm_fill_recent(&u.recent_box, 30, 2), "recents" => self.sr_fill_recents(), _ => {} }
        let from = u.stack.visible_child_name();
        let slide = motion::shown(&u.win) && name != "search" && from.as_deref().is_some_and(|f| f != name && f != "search");
        u.stack.set_transition_duration(if slide { 200 } else { 110 }); // read when the switch starts
        u.stack.set_visible_child_full(name, if !slide { gtk::StackTransitionType::Crossfade }
            else if name == self.home_view() { gtk::StackTransitionType::SlideRight } else { gtk::StackTransitionType::SlideLeft });
        u.stack.set_transition_duration(110);
        let Some(child) = u.stack.visible_child() else { return };
        let scrolls: Vec<gtk::Widget> = if child.is::<gtk::ScrolledWindow>() { vec![child] }
            else { child.downcast::<gtk::Container>().map(|c| c.children()).unwrap_or_default() };
        for s in scrolls.into_iter().filter_map(|s| s.downcast::<gtk::ScrolledWindow>().ok()) { s.vadjustment().set_value(0.0); }
    }

    // pinned apps, kept in ~/.config/win11 (first filled from the old Start menu's favourites)
    fn sm_pins(&self) -> Vec<String> {
        if let Some(serde_json::Value::Array(a)) = std::fs::read_to_string(pin_file()).ok().and_then(|s| serde_json::from_str(&s).ok()) {
            return a.into_iter().filter_map(|p| p.as_str().map(str::to_string)).collect();
        }
        let out = sys::run(&["xfconf-query", "-c", "xfce4-panel", "-p", "/plugins/plugin-21/favorites"]);
        let mut pins: Vec<String> = out.lines().map(str::trim).filter(|l| l.ends_with(".desktop")).map(str::to_string).collect();
        if pins.is_empty() {
            pins = DEFAULT_PINS.map(str::to_string).to_vec();
            if sys::lxqt() { pins[3] = "lxqt-config.desktop".into(); } // LXQt's own Settings
        }
        save_pins(&pins);
        pins
    }

    fn sm_set_pin(&self, did: &str, pinned: bool, front: bool) {
        let mut pins: Vec<String> = self.sm_pins().into_iter().filter(|p| p != did).collect();
        if pinned { if front { pins.insert(0, did.into()) } else { pins.push(did.into()) } }
        save_pins(&pins);
        self.sm_fill_pins();
    }

    fn sm_app_menu(&self, info: &gio::DesktopAppInfo) -> Entries {
        let did = info.id().map(|s| s.to_string()).unwrap_or_default();
        let pins = self.sm_pins();
        let mut e: Entries = vec![];
        let d = did.clone();
        if pins.contains(&did) {
            e.push(("view-pin-symbolic", "Unpin from Start", Action::Func(Rc::new(move || qs().sm_set_pin(&d, false, false)))));
            if pins.first() != Some(&did) {
                let d = did.clone();
                e.push(("go-top-symbolic", "Move to front", Action::Func(Rc::new(move || qs().sm_set_pin(&d, true, true)))));
            }
        } else {
            e.push(("view-pin-symbolic", "Pin to Start", Action::Func(Rc::new(move || qs().sm_set_pin(&d, true, false)))));
        }
        let i = info.clone();
        e.push(("user-desktop-symbolic", "Add to desktop", Action::Func(Rc::new(move || apps::add_to_desktop(&i)))));
        if let Some(bar) = apps::panel_plugin("docklike").filter(|_| !did.is_empty()) {
            let tid = did.strip_suffix(".desktop").unwrap_or(&did).to_string();
            let on_bar = apps::taskbar_pins(&bar).contains(&tid.to_lowercase());
            let ev = format!("--plugin-event=docklike-{bar}:{}:string:{tid}", if on_bar { "unpin" } else { "pin" });
            e.push(("view-pin-symbolic", if on_bar { "Unpin from taskbar" } else { "Pin to taskbar" },
                    Action::Func(Rc::new(move || sys::spawn(&["xfce4-panel", &ev])))));
        }
        e
    }

    fn sm_tile(&self, info: &gio::DesktopAppInfo) -> gtk::Button {
        let btn = css(gtk::Button::new(), &["sm-tile"]);
        btn.set_relief(gtk::ReliefStyle::None);
        let bx = gtk::Box::new(gtk::Orientation::Vertical, 8);
        bx.pack_start(&sm_icon(info.icon(), 32), false, false, 0);
        let name = info.display_name();
        let l = css(gtk::Label::new(Some(&name)), &["sm-tile-label"]);
        l.set_max_width_chars(11);
        l.set_ellipsize(gtk::pango::EllipsizeMode::End);
        l.set_justify(gtk::Justification::Center);
        bx.pack_start(&l, false, false, 0);
        btn.add(&bx);
        btn.set_size_request(-1, TILE_H);
        btn.set_tooltip_text(Some(&name));
        let i = info.clone();
        btn.connect_clicked(move |_| qs().sm_launch(&i));
        let i = info.clone();
        btn.connect_button_press_event(move |w, e| qs().sm_on_press(w.upcast_ref(), e, &|| qs().sm_app_menu(&i)));
        btn
    }

    #[allow(clippy::too_many_arguments)]
    fn sm_row(&self, gicon: Option<gio::Icon>, title: &str, sub: Option<&str>, on_click: Rc<dyn Fn()>, size: i32,
              class: &str, menu: Option<gio::DesktopAppInfo>, chars: i32) -> gtk::Button {
        let btn = css(gtk::Button::new(), &[class]);
        btn.set_relief(gtk::ReliefStyle::None);
        let bx = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        bx.pack_start(&sm_icon(gicon, size), false, false, 0);
        let texts = gtk::Box::new(gtk::Orientation::Vertical, 1);
        texts.set_valign(gtk::Align::Center);
        texts.pack_start(&label(title, chars), false, false, 0);
        if let Some(s) = sub { texts.pack_start(&css(label(s, chars), &["sm-sub"]), false, false, 0); }
        bx.pack_start(&texts, true, true, 0);
        btn.add(&bx);
        btn.set_tooltip_text(Some(title));
        btn.connect_clicked(move |_| on_click());
        if let Some(info) = menu {
            btn.connect_button_press_event(move |w, e| qs().sm_on_press(w.upcast_ref(), e, &|| qs().sm_app_menu(&info)));
        }
        btn
    }

    fn sm_fill_pins(&self) {
        let Some(u) = self.st.ui() else { return };
        clear(&u.pin_grid);
        let apps: Vec<_> = self.sm_pins().iter().filter_map(|p| app_info(p)).collect();
        for (i, info) in apps.iter().enumerate() {
            u.pin_grid.attach(&self.sm_tile(info), i as i32 % PIN_COLS, i as i32 / PIN_COLS, 1, 1);
        }
        for i in apps.len() as i32..PIN_COLS { u.pin_grid.attach(&gtk::Box::new(gtk::Orientation::Horizontal, 0), i, 0, 1, 1); }
        u.pin_grid.show_all();
    }

    /// Recommended: the apps opened most (ties: the one opened last first).
    fn sm_fill_recent(&self, grid: &gtk::Grid, limit: usize, columns: i32) {
        clear(grid);
        let usage = apps::load_usage();
        let mut ranked: Vec<_> = usage.iter().map(|(k, v)| (k.clone(), v["n"].as_i64().unwrap_or(0), v["last"].as_i64().unwrap_or(0))).collect();
        ranked.sort_by(|a, b| (b.1, b.2).cmp(&(a.1, a.2)));
        let items: Vec<_> = ranked.into_iter().filter_map(|(d, n, _)| app_info(&d).filter(|i| i.should_show()).map(|i| (i, n)))
            .take(limit).collect();
        for (i, (info, n)) in items.iter().enumerate() {
            let inf = info.clone();
            let row = self.sm_row(info.icon(), &info.display_name(),
                                  Some(&format!("Opened {n} time{}", if *n == 1 { "" } else { "s" })),
                                  Rc::new(move || qs().sm_launch(&inf)), 32, "sm-rec", Some(info.clone()), 22);
            grid.attach(&row, i as i32 % columns, i as i32 / columns, 1, 1);
        }
        if items.is_empty() {
            let empty = css(gtk::Label::new(Some("Apps you open will show up here.")), &["sm-empty"]);
            empty.set_xalign(0.0);
            empty.set_margin_start(10);
            grid.attach(&empty, 0, 0, columns, 1);
        }
        grid.show_all();
    }

    fn sm_all_apps(&self) -> Vec<gio::AppInfo> {
        let mut cache = self.st.apps.borrow_mut();
        cache.get_or_insert_with(|| {
            self.st.all_built.set(false);
            let mut seen = std::collections::HashSet::new();
            let mut apps: Vec<_> = gio::AppInfo::all().into_iter()
                .filter(|a| a.should_show() && seen.insert(a.id().map(|s| s.to_string()))).collect();
            apps.sort_by_cached_key(|a| a.display_name().to_lowercase());
            apps
        }).clone()
    }

    fn sm_fill_all(&self) {
        let apps = self.sm_all_apps();
        if self.st.all_built.get() { return; }
        let Some(u) = self.st.ui() else { return };
        clear(&u.all_box);
        let mut letter = String::new();
        for a in apps {
            let first = a.display_name().chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
            let first = if first.chars().next().is_some_and(char::is_alphabetic) { first } else { "#".into() };
            if first != letter {
                letter = first;
                let l = css(gtk::Label::new(Some(&letter)), &["sm-letter"]);
                l.set_xalign(0.0);
                u.all_box.pack_start(&l, false, false, 0);
            }
            let launch = a.clone();
            let info = a.clone().downcast::<gio::DesktopAppInfo>().ok();
            u.all_box.pack_start(&self.sm_row(a.icon(), &a.display_name(), None,
                                              Rc::new(move || qs().sm_launch(&launch)), 24, "sm-row", info, 48), false, false, 0);
        }
        u.all_box.show_all();
        self.st.all_built.set(true);
    }

    /// GTK calls this once typing pauses for 0.15 s; Enter and the down arrow don't wait for that.
    fn on_start_search(&self, entry: &gtk::SearchEntry) {
        let Some(u) = self.st.ui() else { return };
        let text = entry.text().trim().to_string();
        if self.st.searched.replace(text.clone()) == text { return; }
        if text.is_empty() {
            *self.st.best.borrow_mut() = None;
            if u.stack.visible_child_name().as_deref() == Some("search") { self.start_view(self.home_view()); }
            return;
        }
        let bx = &u.results;
        clear(bx);
        let mut ids: Vec<String> = vec![];
        for group in gio::DesktopAppInfo::search(&text) {
            for d in group { if !ids.contains(&d.to_string()) { ids.push(d.to_string()); } }
        }
        let apps: Vec<_> = ids.iter().filter_map(|d| app_info(d)).filter(|a| a.should_show()).collect();
        let needle = text.to_lowercase();
        let files: Vec<_> = recent_items(300).into_iter().filter(|r| r.display_name().unwrap_or_default().to_lowercase().contains(&needle)).take(6).collect();
        let head = |title: &str| {
            let l = css(gtk::Label::new(Some(title)), &["sm-head"]);
            l.set_xalign(0.0);
            l.set_margin_top(if bx.children().is_empty() { 0 } else { 6 });
            l.set_margin_bottom(6);
            bx.pack_start(&l, false, false, 0);
        };
        if let Some(best) = apps.first() {
            let b = best.clone();
            let launch: Rc<dyn Fn()> = Rc::new(move || qs().sm_launch(&b));
            *self.st.best.borrow_mut() = Some(launch.clone());
            head("Best match");
            let row = self.sm_row(best.icon(), &best.display_name(), Some("App"), launch, 40, "sm-rec", Some(best.clone()), 48);
            row.style_context().add_class("sm-best");
            bx.pack_start(&row, false, false, 0);
            if apps.len() > 1 {
                head("Apps");
                for a in apps.iter().skip(1).take(8) {
                    let l = a.clone();
                    bx.pack_start(&self.sm_row(a.icon(), &a.display_name(), None, Rc::new(move || qs().sm_launch(&l)),
                                               24, "sm-row", Some(a.clone()), 48), false, false, 0);
                }
            }
        } else if let Some(f) = files.first() {
            let uri = f.uri().unwrap_or_default().to_string();
            *self.st.best.borrow_mut() = Some(Rc::new(move || qs().sm_open_uri(&uri)));
        } else {
            *self.st.best.borrow_mut() = None;
        }
        if !files.is_empty() {
            head("Documents");
            let now = glib::DateTime::now_local().unwrap();
            for r in &files {
                let uri = r.uri().unwrap_or_default().to_string();
                bx.pack_start(&self.sm_row(r.gicon(), &r.display_name().unwrap_or_default(), Some(&apps::when_text(r.modified(), &now)),
                                           Rc::new(move || qs().sm_open_uri(&uri)), 32, "sm-rec", None, 48), false, false, 0);
            }
        }
        if apps.is_empty() && files.is_empty() {
            let l = css(gtk::Label::new(Some(&format!("No results for “{text}”"))), &["sm-empty"]);
            l.set_xalign(0.0);
            bx.pack_start(&l, false, false, 0);
        }
        bx.show_all();
        self.start_view("search");
    }

    fn on_start_key(&self, e: &gdk::EventKey) -> glib::Propagation {
        use gdk::keys::constants as k;
        let Some(u) = self.st.ui() else { return glib::Propagation::Proceed };
        if e.keyval() == k::Escape {
            if !u.search.text().is_empty() { u.search.set_text(""); }
            else if u.stack.visible_child_name().as_deref() != Some(self.home_view()) { self.start_view(self.home_view()); }
            else { self.close_start(); }
            return glib::Propagation::Stop;
        }
        // typing anywhere goes to the search box
        if !u.search.has_focus() && ![k::space, k::Return, k::KP_Enter].contains(&e.keyval())
            && u.search.handle_event(e) {
            u.search.grab_focus_without_selecting();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    }

    fn start_focus_check(&self) {
        if let Some(u) = self.st.ui() {
            if motion::shown(&u.win) && !self.st.menu_open.get() && !u.win.is_active() && !x::media_key_held() { self.close_start(); }
        }
    }

    fn sm_on_press(&self, w: &gtk::Widget, e: &gdk::EventButton, entries: &dyn Fn() -> Entries) -> glib::Propagation {
        if e.event_type() == gdk::EventType::ButtonPress && e.button() == 3 {
            self.sm_popup(entries(), w, None, Some(e));
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    }

    /// A menu over the Start menu; the Start menu stays open behind it. Session commands (sleep, sign
    /// out, ...) close the Start menu first.
    fn sm_popup(&self, entries: Entries, widget: &gtk::Widget, anchors: Option<(gdk::Gravity, gdk::Gravity)>,
                event: Option<&gdk::EventButton>) {
        let wrapped: Entries = entries.into_iter().map(|(i, l, a)| (i, l, match a {
            Action::Cmd(c) => Action::Func(Rc::new(move || { qs().close_start(); sys::spawn(c); })),
            f => f,
        })).collect();
        let menu = icon_menu(wrapped);
        if let Some(u) = self.st.ui() { menu.set_attach_widget(Some(&u.win)); }
        self.st.menu_open.set(true);
        let tip = widget.has_tooltip();
        if tip { widget.set_has_tooltip(false); } // its tooltip would draw over the menu's items
        let w = widget.clone();
        menu.connect_deactivate(move |_| {
            qs().st.menu_open.set(false);
            if tip { w.set_has_tooltip(true); }
            glib::timeout_add_local_once(Duration::from_millis(250), || qs().start_focus_check());
        });
        match (event, anchors) {
            (Some(e), _) => menu.popup_at_pointer(Some(e)),
            (None, Some((wa, ma))) => menu.popup_at_widget(widget, wa, ma, None),
            (None, None) => menu.popup_at_widget(widget, gdk::Gravity::South, gdk::Gravity::North, None),
        }
        *self.st.menu.borrow_mut() = Some(menu);
    }

    fn sm_launch(&self, info: &impl IsA<gio::AppInfo>) { self.sm_launch_with(info, &[]) }

    /// What the app prints is thrown away: it would go into Casement's own log for as long as the app runs.
    fn sm_launch_with(&self, info: &impl IsA<gio::AppInfo>, uris: &[&str]) {
        self.close_start();
        let ctx = gdk::Display::default().and_then(|d| d.app_launch_context());
        if let Some(c) = &ctx { c.set_timestamp(gtk::current_event_time()); }
        let Some(app) = info.upcast_ref::<gio::AppInfo>().downcast_ref::<gio::DesktopAppInfo>() else { return };
        let quiet = glib::SpawnFlags::SEARCH_PATH | glib::SpawnFlags::STDOUT_TO_DEV_NULL | glib::SpawnFlags::STDERR_TO_DEV_NULL;
        let _ = app.launch_uris_as_manager(uris, ctx.as_ref(), quiet, None, None);
    }

    fn sm_open_uri(&self, uri: &str) {
        match gio::File::for_uri(uri).query_default_handler(gio::Cancellable::NONE) {
            Ok(app) => self.sm_launch_with(&app, &[uri]),
            Err(_) => self.close_start(), // nothing opens this kind of file
        }
    }
}

fn save_pins(pins: &[String]) {
    let _ = sys::write_atomic(&pin_file(), serde_json::to_string_pretty(pins).unwrap_or_default().as_bytes());
}

/// A small icon-only button (Recent searches: Pin, Remove, Settings).
fn act_button(icon: &str, tip: &str) -> gtk::Button {
    let b = css(gtk::Button::new(), &["sr-act"]);
    b.set_relief(gtk::ReliefStyle::None);
    let img = gtk::Image::from_icon_name(Some(icon), gtk::IconSize::Menu); // follows the button's colour (red X on hover)
    img.set_pixel_size(16);
    b.add(&img);
    b.set_tooltip_text(Some(tip));
    b.set_valign(gtk::Align::Center);
    b
}

fn rec_grid_new() -> gtk::Grid {
    let g = gtk::Grid::new();
    g.set_column_homogeneous(true);
    g.set_column_spacing(8);
    g.set_row_spacing(2);
    g
}

fn sm_header(title: &str, button: &str, on_click: impl Fn() + 'static, back: bool) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let l = css(gtk::Label::new(Some(title)), &["sm-head"]);
    l.set_xalign(0.0);
    row.pack_start(&l, true, true, 0);
    let btn = css(gtk::Button::new(), &["sm-pill"]);
    btn.set_relief(gtk::ReliefStyle::None);
    let inner = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let arrow = gtk::Image::from_pixbuf(sym_pixbuf(if back { "go-previous-symbolic" } else { "go-next-symbolic" }, 12).as_ref());
    inner.pack_start(&gtk::Label::new(Some(button)), false, false, 0);
    inner.pack_start(&arrow, false, false, 0);
    if back { inner.reorder_child(&arrow, 0); }
    btn.add(&inner);
    btn.set_valign(gtk::Align::Center);
    btn.connect_clicked(move |_| on_click());
    row.pack_end(&btn, false, false, 0);
    row
}

fn sm_page(title: &str, content: &impl IsA<gtk::Widget>) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 10);
    page.pack_start(&sm_header(title, "Back", || qs().start_view("home"), true), false, false, 0);
    let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroll.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroll.add(content);
    page.pack_start(&scroll, true, true, 0);
    page
}

/// Your account picture, unless it is still the one every new account gets from the distro (Debian's and Ubuntu's
/// desktop-base put their logo in /etc/skel/.face): then Casement's neutral picture, as Windows shows.
fn own_face(face: &str, skel: &str) -> bool {
    match (std::fs::read(face), std::fs::read(skel)) {
        (Ok(f), Ok(s)) => f != s,
        (Ok(_), Err(_)) => true,
        _ => false,
    }
}

/// Your picture, else Casement's neutral one (icon themes may draw a distro logo instead), in a circle as Windows shows it.
fn sm_avatar(size: i32) -> gtk::DrawingArea {
    let face = sys::home(".face");
    let pics = [face.clone(), sys::home(".local/share/xfce-win11/lightdm-theme/win11/avatar.svg")];
    let pix = pics.iter().skip(if own_face(&face, "/etc/skel/.face") { 0 } else { 1 })
        .find_map(|f| gtk::gdk_pixbuf::Pixbuf::from_file_at_scale(f, size, size, false).ok());
    let glyph = sym_pixbuf("avatar-default-symbolic", (size as f64 * 0.62) as i32);
    let area = gtk::DrawingArea::new();
    area.set_size_request(size, size);
    area.connect_draw(move |_, cr| {
        let s = size as f64;
        cr.arc(s / 2.0, s / 2.0, s / 2.0, 0.0, 2.0 * std::f64::consts::PI);
        cr.clip();
        if let Some(p) = &pix {
            cr.set_source_pixbuf(p, 0.0, 0.0);
            let _ = cr.paint();
        } else {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.16);
            let _ = cr.paint();
            if let Some(g) = &glyph {
                let off = (s - g.width() as f64) / 2.0;
                cr.set_source_pixbuf(g, off, off);
                let _ = cr.paint();
            }
        }
        glib::Propagation::Proceed
    });
    area
}

#[cfg(test)]
mod tests {
    #[test]
    fn distro_default_face_is_not_yours() {
        let d = std::env::temp_dir().join(format!("casement-face-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (face, skel, other) = (d.join("face"), d.join("skel"), d.join("other"));
        std::fs::write(&skel, b"debian logo").unwrap();
        std::fs::write(&other, b"my photo").unwrap();
        std::fs::write(&face, b"debian logo").unwrap();
        let s = |p: &std::path::Path| p.to_string_lossy().to_string();
        assert!(!super::own_face(&s(&face), &s(&skel)));                     // the distro's copy: not yours
        assert!(super::own_face(&s(&other), &s(&skel)));                     // your own picture
        assert!(super::own_face(&s(&other), &s(&d.join("no-skel"))));        // no distro default at all
        assert!(!super::own_face(&s(&d.join("no-face")), &s(&skel)));        // no picture
        let _ = std::fs::remove_dir_all(&d);
    }
}
