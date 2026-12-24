//! The volume flyout (which is also the battery & brightness flyout), the volume indicator, power
//! modes, and the sound server watch.

use crate::{audio, motion, power, qs, sys, x, Qs};
use gtk::{gdk, gio, glib, prelude::*};
use std::time::{Duration, Instant};

pub struct Flyout {
    pub win: gtk::Window,
    bright: Option<(gtk::Scale, gtk::Label)>,
    mute_img: gtk::Image,
    vol_scale: gtk::Scale,
    vol_pct: gtk::Label,
    dev_revealer: gtk::Revealer,
    dev_box: gtk::Box,
    batt: Option<Battery>,
    pm_buttons: Vec<(&'static str, gtk::Button)>,
    volume_part: Vec<gtk::Widget>,
    power_part: Vec<gtk::Widget>,
}

struct Battery { pct: gtk::Label, status: gtk::Label, level: gtk::LevelBar, area: gtk::DrawingArea }

pub struct Osd { win: gtk::Window, img: gtk::Image, bar: gtk::ProgressBar, pct: gtk::Label }

pub fn css<W: IsA<gtk::Widget>>(w: W, classes: &[&str]) -> W {
    let ctx = w.style_context();
    for c in classes { ctx.add_class(c); }
    w
}

fn set_class(w: &impl IsA<gtk::Widget>, class: &str, on: bool) {
    let ctx = w.style_context();
    if on { ctx.add_class(class) } else { ctx.remove_class(class) }
}

/// See-through window whose CSS background and border are painted by hand (GTK skips them on an
/// app-paintable window).
pub fn rgba_window(win: &gtk::Window) {
    let screen = WidgetExt::screen(win);
    if let Some(s) = screen {
        if let Some(visual) = s.rgba_visual().filter(|_| s.is_composited()) { win.set_visual(Some(&visual)); }
    }
    win.set_app_paintable(true);
    win.connect_draw(|w, cr| {
        let ctx = w.style_context();
        let (wd, ht) = (w.allocated_width() as f64, w.allocated_height() as f64);
        gtk::render_background(&ctx, cr, 0.0, 0.0, wd, ht);
        gtk::render_frame(&ctx, cr, 0.0, 0.0, wd, ht);
        glib::Propagation::Proceed
    });
}

pub fn workarea() -> gdk::Rectangle {
    let d = gdk::Display::default().expect("display");
    d.primary_monitor().or_else(|| d.monitor(0)).map(|m| m.workarea()).unwrap_or_else(|| gdk::Rectangle::new(0, 0, 1280, 1024))
}

/// The free area of the monitor a point is on.
pub fn workarea_at(x: i32, y: i32) -> gdk::Rectangle {
    gdk::Display::default().and_then(|d| d.monitor_at_point(x, y)).map_or_else(workarea, |m| m.workarea())
}

fn margins(w: &impl IsA<gtk::Widget>, side: i32) { w.set_margin_start(side); w.set_margin_end(side); }

impl Qs {
    pub fn power_mode(&self) -> Option<String> {
        self.profiles.as_ref()?.cached_property("ActiveProfile")?.get::<String>()
    }

    /// mode "volume" (speaker icon) or "power" (battery & brightness button). One window serves both,
    /// so there is never more than one flyout.
    pub fn toggle(&self, mode: &'static str) {
        let shown = self.flyout.get().is_some_and(|f| f.win.is_visible()) && !self.closing.get();
        if shown && self.mode.get() == mode {
            self.hide_flyout();
            self.hidden_at.set(None); // closed by this press itself: the next press may open it at once
        } else if shown || mode != self.mode.get()
            || self.hidden_at.get().map_or(true, |t| t.elapsed() > Duration::from_millis(350)) {
            self.show_flyout(mode);
        }
    }

    pub fn hide_flyout(&self) {
        let Some(f) = self.flyout.get() else { return };
        if !f.win.is_visible() || self.closing.get() { return; }
        self.closing.set(true);
        self.hidden_at.set(Some(Instant::now()));
        self.open.set(""); // the icons' tooltips back
        self.refresh_tray();
        self.update_power_button();
        motion::close(&f.win, |w| { qs().closing.set(false); w.hide(); });
        if self.pm_note_pending.replace(false) && self.power_mode() != *self.pm_open_mode.borrow() {
            // not when switched away and back
            glib::timeout_add_local_once(Duration::from_millis(150), || qs().notify_power_mode());
        }
    }

    fn build_flyout(&self) -> Flyout {
        let win = gtk::Window::new(gtk::WindowType::Toplevel);
        self.app.add_window(&win);
        win.set_decorated(false);
        win.set_resizable(false);
        win.set_skip_taskbar_hint(true);
        win.set_skip_pager_hint(true);
        win.set_keep_above(true);
        win.set_type_hint(gdk::WindowTypeHint::Utility);
        win.set_title("Quick settings");
        rgba_window(&win);
        set_class(&win, "qs-window", true);
        win.connect_focus_out_event(|_, _| { if !x::media_key_held() { qs().hide_flyout(); } glib::Propagation::Proceed });
        win.connect_key_press_event(|_, e| {
            if e.keyval() == gdk::keys::constants::Escape { qs().hide_flyout(); }
            glib::Propagation::Proceed
        });
        win.connect_delete_event(|_, _| { qs().hide_flyout(); glib::Propagation::Stop });

        let card = css(gtk::Box::new(gtk::Orientation::Vertical, 0), &["qs-card"]);
        let body = css(gtk::Box::new(gtk::Orientation::Vertical, 0), &["qs-body"]);
        body.set_size_request(330, -1);
        card.pack_start(&body, true, true, 0);
        let (mut volume_part, mut power_part): (Vec<gtk::Widget>, Vec<gtk::Widget>) = (vec![], vec![]);

        // brightness: icon slot, slider, and a number slot as wide as the icon slot, so the row is symmetric
        let bright = self.backlight.as_ref().map(|_| {
            let row = css(gtk::Box::new(gtk::Orientation::Horizontal, 10), &["slider-row"]);
            power_part.push(row.clone().upcast());
            let sun = gtk::Image::from_icon_name(Some("display-brightness-symbolic"), gtk::IconSize::LargeToolbar);
            sun.set_size_request(36, 36);
            row.pack_start(&sun, false, false, 0);
            let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
            scale.set_draw_value(false);
            scale.connect_value_changed(|s| qs().on_brightness(s));
            row.pack_start(&scale, true, true, 0);
            let pct = css(gtk::Label::new(None), &["pct"]);
            pct.set_size_request(36, -1);
            row.pack_start(&pct, false, false, 0);
            body.pack_start(&row, false, false, 0);
            (scale, pct)
        });

        // volume
        let vol_row = css(gtk::Box::new(gtk::Orientation::Horizontal, 10), &["slider-row"]);
        let mute_btn = css(gtk::Button::new(), &["flat-icon"]);
        let mute_img = gtk::Image::new();
        mute_btn.add(&mute_img);
        mute_btn.set_tooltip_text(Some("Mute"));
        mute_btn.connect_clicked(|_| { audio::set_mute(!audio::muted()); qs().refresh_audio(); });
        vol_row.pack_start(&mute_btn, false, false, 0);
        let vol_scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
        vol_scale.set_draw_value(false);
        vol_scale.connect_value_changed(|s| qs().on_volume(s));
        vol_row.pack_start(&vol_scale, true, true, 0);
        let vol_pct = css(gtk::Label::new(None), &["pct"]);
        vol_pct.set_width_chars(4);
        vol_pct.set_xalign(1.0);
        vol_row.pack_start(&vol_pct, false, false, 0);
        let dev_btn = css(gtk::Button::new(), &["flat-icon"]);
        dev_btn.add(&gtk::Image::from_icon_name(Some("go-next-symbolic"), gtk::IconSize::Button));
        dev_btn.set_tooltip_text(Some("Select a sound output"));
        dev_btn.connect_clicked(|_| qs().on_devices());
        vol_row.pack_start(&dev_btn, false, false, 0);
        body.pack_start(&vol_row, false, false, 0);
        volume_part.push(vol_row.upcast());

        // output devices (hidden until the arrow is clicked)
        let dev_revealer = gtk::Revealer::new();
        let dev_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
        dev_box.set_margin_top(10); // inside the revealer, so the gap is there only when it is open
        dev_revealer.add(&dev_box);
        body.pack_start(&dev_revealer, false, false, 0);
        volume_part.push(dev_revealer.clone().upcast());
        if self.backlight.is_none() {
            volume_part.push(body.clone().upcast()); // nothing in it for the battery panel without a backlight
        }

        // battery footer, as in Windows 11; it opens the power settings
        let mut pm_buttons = vec![];
        let batt = self.battery.as_ref().map(|_| {
            let footer = css(gtk::Box::new(gtk::Orientation::Vertical, 0), &["qs-footer"]);
            let btn = css(gtk::Button::new(), &["batt-btn"]);
            btn.set_tooltip_text(Some("Power & battery settings"));
            btn.connect_clicked(|_| { qs().hide_flyout(); sys::spawn(&["xfce4-power-manager-settings"]); });
            let inner = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            let area = gtk::DrawingArea::new(); // glyph centred top to bottom, with room above for the bolt
            area.set_size_request(52, 40);
            area.set_valign(gtk::Align::Center);
            area.connect_draw(|_, cr| {
                let q = qs();
                if let Some(b) = &q.battery {
                    let (pct, state, _) = power::battery_info(b);
                    let _ = power::draw_battery(cr, 1.0, 8.0, 50.0, 24.0, pct, state, q.power_mode().as_deref());
                }
                glib::Propagation::Proceed
            });
            inner.pack_start(&area, false, false, 0);
            let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
            text.set_valign(gtk::Align::Center);
            let pct = css(gtk::Label::new(None), &["batt-pct"]);
            pct.set_xalign(0.0);
            let status = css(gtk::Label::new(None), &["batt-status"]);
            status.set_xalign(0.0);
            let level = gtk::LevelBar::for_interval(0.0, 100.0);
            for name in ["low", "high", "full"] { level.remove_offset_value(Some(name)); }
            text.pack_start(&pct, false, false, 0);
            text.pack_start(&status, false, false, 0);
            text.pack_start(&level, false, false, 0);
            inner.pack_start(&text, true, true, 0); // level bar runs to the same right edge as the sliders
            btn.add(&inner);
            footer.pack_start(&btn, false, false, 0);
            if let Some(p) = &self.profiles { footer.pack_start(&build_power_modes(p, &mut pm_buttons), false, false, 0); }
            if self.backlight.is_some() { footer.pack_start(&build_battery_switch(), false, false, 0); }
            card.pack_start(&footer, false, false, 0);
            power_part.push(footer.upcast());
            Battery { pct, status, level, area }
        });

        win.add(&card);
        Flyout { win, bright, mute_img, vol_scale, vol_pct, dev_revealer, dev_box, batt, pm_buttons, volume_part, power_part }
    }

    pub fn on_mode_changed(&self) {
        // however the mode changed (this panel, powerprofilesctl, another app): highlight, recolour, tell
        self.refresh_power_mode();
        let now = self.power_mode();
        if now == *self.last_mode.borrow() { return; }
        *self.last_mode.borrow_mut() = now;
        self.refresh_battery();
        if self.flyout.get().is_some_and(|f| f.win.is_visible()) {
            self.pm_note_pending.set(true); // notifications show bottom right, over this panel: tell once it closes
        } else {
            self.notify_power_mode();
        }
    }

    fn notify_power_mode(&self) {
        let mode = self.power_mode();
        let Some(info) = power::POWER_MODES.iter().find(|m| Some(m.0) == mode.as_deref()) else { return };
        let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else { return };
        let hints = glib::VariantDict::new(None);
        hints.insert("transient", true);
        let args = ("Power mode", self.pm_note_id.get(), info.2, format!("Power mode: {}", info.1), info.3,
                    Vec::<String>::new(), hints.end(), 4000i32).to_variant();
        // replaces the previous one, so quick changes don't stack
        bus.call(Some("org.freedesktop.Notifications"), "/org/freedesktop/Notifications",
                 "org.freedesktop.Notifications", "Notify", Some(&args), Some(glib::VariantTy::new("(u)").unwrap()),
                 gio::DBusCallFlags::NONE, -1, gio::Cancellable::NONE, |res| {
                     // no notification service: the panel and battery colour still show the mode
                     if let Some((id,)) = res.ok().and_then(|v| v.get::<(u32,)>()) { qs().pm_note_id.set(id); }
                 });
    }

    fn show_power_mode(&self, active: Option<&str>) {
        if let Some(f) = self.flyout.get() {
            for (name, b) in &f.pm_buttons { set_class(b, "pm-active", Some(*name) == active); }
        }
    }

    fn refresh_power_mode(&self) { if self.profiles.is_some() { self.show_power_mode(self.power_mode().as_deref()); } }

    fn on_power_mode(&self, name: &'static str) {
        self.show_power_mode(Some(name)); // highlight at once; the reply then shows what the system really uses
        let Some(p) = &self.profiles else { return };
        p.call("org.freedesktop.DBus.Properties.Set",
               Some(&(power::PPD, "ActiveProfile", name.to_variant()).to_variant()),
               gio::DBusCallFlags::NONE, -1, gio::Cancellable::NONE,
               |_| qs().refresh_power_mode()); // refused or unavailable: back on the real mode
    }

    pub fn update_power_button(&self) {
        if (self.battery.is_some() || self.backlight.is_some()) && !self.button_pending.replace(true) {
            // one redraw for a burst of changes (slider drag)
            glib::timeout_add_local_once(Duration::from_millis(150), || {
                let q = qs();
                q.button_pending.set(false);
                let batt = q.battery.as_ref().map(power::battery_info);
                power::write_power_button(batt.as_ref(), q.backlight.as_ref().map(power::brightness),
                                          q.power_mode().as_deref(), q.open.get() != "power");
                if q.genmon.borrow().is_none() { *q.genmon.borrow_mut() = power::power_button_plugin(); }
                let g = q.genmon.borrow().clone();
                if let Some(g) = g {
                    sys::spawn(&["xfce4-panel", &format!("--plugin-event={g}:refresh:bool:true")]);
                }
            });
        }
    }

    pub fn refresh_battery(&self) {
        let Some(dev) = &self.battery else { return };
        self.update_power_button();
        let (pct, state, status) = power::battery_info(dev);
        if state == 2 || state == 6 { power::note_rate(power::energy_rate(dev)); } // learn how fast it drains
        let Some(b) = self.flyout.get().and_then(|f| f.batt.as_ref()) else { return };
        b.pct.set_text(&format!("{pct}%"));
        b.status.set_text(&status);
        b.level.set_value(pct as f64);
        let look = power::battery_look(pct, state, self.power_mode().as_deref());
        for cls in ["plugged", "low", "saver", "perf"] { set_class(&b.level, cls, cls == look); }
        b.area.queue_draw();
    }

    pub fn refresh_brightness(&self) {
        let Some(dev) = &self.backlight else { return };
        let b = power::brightness(dev);
        if let Some((scale, pct)) = self.flyout.get().and_then(|f| f.bright.as_ref()) {
            self.updating.set(true);
            scale.set_value(b as f64);
            self.updating.set(false);
            pct.set_text(&b.to_string());
        }
    }

    /// The brightness keys belong to the power manager: follow what it sets, so the slider and the button's tooltip stay right.
    pub fn watch_brightness(&self) {
        let Some((name, _)) = &self.backlight else { return };
        let file = gio::File::for_path(format!("/sys/class/backlight/{name}/brightness"));
        let Ok(watch) = file.monitor_file(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE) else { return };
        watch.connect_changed(|_, _, _, _| {
            let q = qs();
            // our own slider's writes arrive a little late: they would pull it back while it is dragged
            if q.bright_set.get().is_some_and(|t| t.elapsed() < Duration::from_millis(1500)) { return; }
            q.refresh_brightness();
            q.update_power_button();
        });
        std::mem::forget(watch); // for as long as the app runs
    }

    fn show_flyout(&self, mode: &'static str) {
        let f = self.flyout.get_or_init(|| self.build_flyout());
        self.mode.set(mode);
        self.open.set(mode); // the refreshes below take its icon's tooltip away
        if !f.win.is_visible() { *self.pm_open_mode.borrow_mut() = self.power_mode(); }
        self.closing.set(false);
        f.dev_revealer.set_reveal_child(false);
        self.refresh_audio();
        self.refresh_brightness();
        self.refresh_battery();
        self.refresh_power_mode();
        if !f.win.is_visible() { f.win.set_opacity(0.0); }
        f.win.set_title(if mode == "volume" { "Quick settings" } else { "Battery & brightness" });
        if let Some(c) = f.win.child() { c.show_all(); }
        for part in if mode == "volume" { &f.power_part } else { &f.volume_part } { part.hide(); }
        f.win.resize(1, 1); // shrink to what this panel shows; a shown window keeps its old height otherwise
        f.win.show();
        glib::idle_add_local_once(|| { let q = qs(); q.place_flyout(); motion::open(&q.flyout.get().unwrap().win, q.flyout_pos.get()); });
        f.win.present();
    }

    fn place_flyout(&self) {
        let f = self.flyout.get().unwrap();
        let (_, nat) = f.win.preferred_size();
        let wa = workarea();
        let pos = (wa.x() + wa.width() - nat.width - 12, wa.y() + wa.height() - nat.height - 12);
        self.flyout_pos.set(Some(pos));
        if !motion::moving(&f.win) { f.win.move_(pos.0, pos.1); } // mid-animation, it moves it there
    }

    pub fn refresh_audio(&self) {
        self.refresh_tray();
        let Some(f) = self.flyout.get() else { return };
        let (v, m) = (audio::volume(), audio::muted());
        self.updating.set(true);
        f.vol_scale.set_value(v.min(100) as f64);
        self.updating.set(false);
        f.vol_pct.set_text(&v.to_string());
        f.mute_img.set_from_icon_name(Some(audio::icon(v, m)), gtk::IconSize::LargeToolbar);
    }

    fn on_brightness(&self, scale: &gtk::Scale) {
        let b = scale.value().round() as i64;
        if let Some((_, pct)) = self.flyout.get().and_then(|f| f.bright.as_ref()) { pct.set_text(&b.to_string()); }
        if !self.updating.get() {
            self.bright_set.set(Some(Instant::now()));
            if let Some(dev) = &self.backlight { power::set_brightness(dev, b); }
            self.update_power_button();
        }
    }

    fn on_volume(&self, scale: &gtk::Scale) {
        let v = scale.value().round() as i32;
        let Some(f) = self.flyout.get() else { return };
        f.vol_pct.set_text(&v.to_string());
        if !self.updating.get() {
            audio::set_volume(v);
            f.mute_img.set_from_icon_name(Some(audio::icon(v, audio::muted())), gtk::IconSize::LargeToolbar);
        }
    }

    fn on_devices(&self) {
        let f = self.flyout.get().unwrap();
        for child in f.dev_box.children() { f.dev_box.remove(&child); }
        let title = css(gtk::Label::new(Some("Sound output")), &["device-title"]);
        title.set_xalign(0.0);
        f.dev_box.pack_start(&title, false, false, 2);
        let current = audio::default_sink();
        for (name, desc) in audio::sinks() {
            let btn = css(gtk::Button::new(), &["device"]);
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            let icon = if name == current { "object-select-symbolic" } else { "audio-speakers-symbolic" };
            row.pack_start(&gtk::Image::from_icon_name(Some(icon), gtk::IconSize::Button), false, false, 0);
            row.pack_start(&crate::start::label(&desc, 30), true, true, 0); // a long name must not widen the window
            btn.set_tooltip_text(Some(&desc));
            btn.add(&row);
            btn.connect_clicked(move |_| {
                sys::run(&["pactl", "set-default-sink", &name]);
                audio::forget(); // the new speaker has its own volume
                let q = qs();
                q.flyout.get().unwrap().dev_revealer.set_reveal_child(false);
                q.refresh_audio();
                glib::timeout_add_local_once(Duration::from_millis(260), || qs().place_flyout());
            });
            f.dev_box.pack_start(&btn, false, false, 0);
        }
        f.dev_box.show_all();
        f.dev_revealer.set_reveal_child(!f.dev_revealer.reveals_child());
        glib::timeout_add_local_once(Duration::from_millis(260), || qs().place_flyout());
    }

    /// Volume keys, with the Windows 11-style indicator.
    pub fn key_volume(&self, what: &str) {
        if what == "mute" {
            audio::set_mute(!audio::muted());
        } else {
            audio::set_volume(audio::volume() + if what == "up" { audio::VOLUME_STEP } else { -audio::VOLUME_STEP });
        }
        self.refresh_audio();
        self.show_osd();
    }

    fn show_osd(&self) {
        let o = self.osd.get_or_init(|| {
            let win = gtk::Window::new(gtk::WindowType::Popup);
            self.app.add_window(&win);
            win.set_type_hint(gdk::WindowTypeHint::Notification);
            win.set_accept_focus(false);
            rgba_window(&win);
            set_class(&win, "osd-window", true);
            let card = css(gtk::Box::new(gtk::Orientation::Horizontal, 14), &["osd-card"]);
            let (img, bar) = (gtk::Image::new(), gtk::ProgressBar::new());
            bar.set_valign(gtk::Align::Center);
            let pct = css(gtk::Label::new(None), &["pct"]);
            pct.set_width_chars(3);
            pct.set_xalign(1.0);
            card.pack_start(&img, false, false, 0);
            card.pack_start(&bar, true, true, 0);
            card.pack_start(&pct, false, false, 0);
            win.add(&card);
            Osd { win, img, bar, pct }
        });
        let (v, m) = (audio::volume(), audio::muted());
        o.img.set_from_icon_name(Some(audio::icon(v, m)), gtk::IconSize::LargeToolbar);
        o.bar.set_fraction(if m { 0.0 } else { v.min(100) as f64 / 100.0 });
        o.pct.set_text(&if m { "0".into() } else { v.to_string() });
        let appearing = !motion::shown(&o.win);
        if appearing { o.win.set_opacity(0.0); }
        o.win.show_all();
        let (_, nat) = o.win.preferred_size();
        let wa = workarea();
        let pos = (wa.x() + (wa.width() - nat.width) / 2, wa.y() + wa.height() - nat.height - 24);
        if appearing { motion::open(&o.win, Some(pos)) } else if !motion::moving(&o.win) { o.win.move_(pos.0, pos.1) }
        if let Some(t) = self.osd_timer.borrow_mut().take() { t.remove(); }
        *self.osd_timer.borrow_mut() = Some(glib::timeout_add_local_once(Duration::from_millis(1600), || {
            let q = qs();
            q.osd_timer.borrow_mut().take();
            if let Some(o) = q.osd.get() { motion::close(&o.win, |w| w.hide()); }
        }));
    }
}

/// 'Show battery on taskbar': turned off, the taskbar button keeps only the sun.
fn build_battery_switch() -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    margins(&row, 16);
    row.set_margin_top(12);
    row.set_margin_bottom(4);
    let label = css(gtk::Label::new(Some("Show battery on taskbar")), &["pm-head"]);
    label.set_xalign(0.0);
    row.pack_start(&label, true, true, 0);
    let switch = gtk::Switch::new();
    switch.set_active(power::battery_on_taskbar());
    switch.set_valign(gtk::Align::Center);
    switch.connect_active_notify(|sw| { power::set_battery_on_taskbar(sw.is_active()); qs().update_power_button(); });
    row.pack_end(&switch, false, false, 0);
    row
}

/// Power mode: three equal buttons under the battery; the active one in the accent colour.
fn build_power_modes(profiles: &gio::DBusProxy, buttons: &mut Vec<(&'static str, gtk::Button)>) -> gtk::Box {
    let offered: Vec<String> = profiles.cached_property("Profiles")
        .and_then(|v| v.get::<Vec<glib::VariantDict>>())
        .map(|l| l.iter().filter_map(|d| d.lookup::<String>("Profile").ok().flatten()).collect())
        .unwrap_or_default();
    let section = gtk::Box::new(gtk::Orientation::Vertical, 8);
    margins(&section, 16);
    section.set_margin_top(2);
    section.set_margin_bottom(10);
    let head = css(gtk::Label::new(Some("Power mode")), &["pm-head"]);
    head.set_xalign(0.0);
    section.pack_start(&head, false, false, 0);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_homogeneous(true);
    for (name, label, icon, _) in power::POWER_MODES {
        if !offered.iter().any(|o| o == name) { continue; }
        let b = css(gtk::Button::new(), &["pm-btn"]);
        let inner = gtk::Box::new(gtk::Orientation::Vertical, 4);
        inner.set_valign(gtk::Align::Start);
        inner.pack_start(&gtk::Image::from_icon_name(Some(icon), gtk::IconSize::LargeToolbar), false, false, 0);
        let text = gtk::Label::new(Some(label));
        text.set_justify(gtk::Justification::Center);
        text.set_line_wrap(true);
        text.set_max_width_chars(10);
        inner.pack_start(&text, false, false, 0);
        b.add(&inner);
        b.connect_clicked(move |_| qs().on_power_mode(name));
        row.pack_start(&b, true, true, 0);
        buttons.push((name, b));
    }
    section.pack_start(&row, false, false, 0);
    section
}

/// Follows the sound server (pactl subscribe), so the tray, flyout and keys see outside changes.
pub fn watch_pulse() {
    use std::io::BufRead;
    use std::os::unix::process::CommandExt;
    let mut cmd = std::process::Command::new("pactl");
    cmd.arg("subscribe").stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    // end pactl when this app ends, instead of leaving it behind
    unsafe { cmd.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM); Ok(()) }); }
    let Ok(mut child) = cmd.spawn() else {
        glib::timeout_add_seconds_local_once(5, watch_pulse);
        return;
    };
    audio::forget(); // changes made while nothing was watching
    let out = child.stdout.take().unwrap();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(out).lines() {
            let Ok(line) = line else { break };
            if line.contains("sink") || line.contains("server") || line.contains("source") {
                glib::MainContext::default().invoke(on_pulse_change);
            }
        }
        let _ = child.wait();
        // the sound server restarted: watch the new one
        glib::MainContext::default().invoke(|| { glib::timeout_add_seconds_local_once(2, watch_pulse); });
    });
}

fn on_pulse_change() {
    let q = qs();
    if q.pulse_pending.replace(true) { return; }
    glib::timeout_add_local(Duration::from_millis(120), || {
        if audio::writing() { return glib::ControlFlow::Continue; } // our own writes first, then read the server
        let q = qs();
        q.pulse_pending.set(false);
        audio::forget();
        q.refresh_audio();
        glib::ControlFlow::Break
    });
}
