//! Windows 11-style quick settings and shell pieces for Casement.
//!
//!   win11-quick-settings                 run in the background (tray icon)
//!   win11-quick-settings --toggle        open or close the volume flyout
//!   win11-quick-settings --power         open or close the battery & brightness flyout
//!   win11-quick-settings --volume up|down|mute   change volume, show indicator
//!   win11-quick-settings --mic-mute      toggle the microphone
//!
//! Shortcuts call these through ~/.local/bin/win11, which reaches the running app over D-Bus.

mod apps;
mod audio;
mod clip;
mod flyout;
mod motion;
mod power;
mod snip;
mod start;
mod statusicon;
mod sys;
mod tray;
mod windows;
mod wnck;
mod x;

use gtk::{gdk, gio, glib, prelude::*};
use statusicon::StatusIcon;
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use std::time::Instant;

pub const APP_ID: &str = "local.xfce.Win11QuickSettings";

pub struct Qs {
    pub app: gtk::Application,
    pub tray: OnceCell<StatusIcon>,
    pub clip_tray: OnceCell<StatusIcon>,
    pub tray_hover: RefCell<Vec<gtk::Window>>,
    pub tray_menu: RefCell<Option<gtk::Menu>>,
    // the flyout (volume, or battery & brightness)
    pub flyout: OnceCell<flyout::Flyout>,
    pub flyout_pos: Cell<Option<(i32, i32)>>,
    pub mode: Cell<&'static str>,
    pub closing: Cell<bool>,
    /// the flyout on screen ("volume", "power" or ""): its icon shows no tooltip meanwhile, as in Windows
    pub open: Cell<&'static str>,
    pub hidden_at: Cell<Option<Instant>>,
    pub updating: Cell<bool>,
    pub bright_set: Cell<Option<Instant>>, // when the brightness slider last moved
    pub osd: OnceCell<flyout::Osd>,
    pub osd_timer: RefCell<Option<glib::SourceId>>,
    // battery, brightness and power modes
    pub backlight: Option<(String, i64)>,
    pub battery: Option<gio::DBusProxy>,
    pub profiles: Option<gio::DBusProxy>,
    pub last_mode: RefCell<Option<String>>,
    pub pm_note_id: Cell<u32>,
    pub pm_note_pending: Cell<bool>,
    pub pm_open_mode: RefCell<Option<String>>,
    pub button_pending: Cell<bool>,
    pub genmon: RefCell<Option<String>>,
    pub pulse_pending: Cell<bool>,
    pub wn: windows::State,
    pub sn: snip::State,
    pub st: start::State,
    pub cb: clip::State,
    pub tr: tray::State,
}

thread_local! { static QS: OnceCell<Rc<Qs>> = const { OnceCell::new() }; }

/// The running app (callbacks reach it through this rather than each holding a reference).
pub fn qs() -> Rc<Qs> { QS.with(|q| q.get().expect("app started").clone()) }

impl Qs {
    fn startup(app: &gtk::Application) {
        let profiles = power::power_profiles();
        let q = Rc::new(Qs {
            app: app.clone(), tray: OnceCell::new(), clip_tray: OnceCell::new(), tray_hover: RefCell::default(),
            tray_menu: RefCell::default(), flyout: OnceCell::new(), flyout_pos: Cell::new(None),
            mode: Cell::new("volume"), closing: Cell::new(false), open: Cell::new(""), hidden_at: Cell::new(None),
            updating: Cell::new(false), bright_set: Cell::new(None), osd: OnceCell::new(),
            osd_timer: RefCell::default(), backlight: power::find_backlight(), battery: power::battery_device(),
            last_mode: RefCell::new(None), profiles, pm_note_id: Cell::new(0), pm_note_pending: Cell::new(false),
            pm_open_mode: RefCell::default(), button_pending: Cell::new(false), genmon: RefCell::default(),
            pulse_pending: Cell::new(false), wn: Default::default(), sn: Default::default(), st: Default::default(), cb: Default::default(), tr: Default::default(),
        });
        QS.with(|c| { let _ = c.set(q.clone()); });
        *q.last_mode.borrow_mut() = q.power_mode();

        // shortcuts reach the running app through this action (see ~/.local/bin/win11)
        let run = gio::SimpleAction::new("run", Some(glib::VariantTy::STRING_ARRAY));
        run.connect_activate(|_, v| {
            if let Some(args) = v.and_then(|v| v.get::<Vec<String>>()) { qs().dispatch(&args); }
        });
        app.add_action(&run);
        q.watch_clipboard();
        let css = gtk::CssProvider::new();
        let _ = css.load_from_data(include_str!("style.css").as_bytes());
        if let Some(screen) = gdk::Screen::default() {
            gtk::StyleContext::add_provider_for_screen(&screen, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }
        std::mem::forget(app.hold()); // stays running with no window open

        let tray = q.add_tray("win11-quick-settings", "Volume", ("Sound settings", &["pavucontrol"]), None,
                              Box::new(|| qs().toggle("volume")));
        tray.connect_scroll(|d| {
            let step = match d { gdk::ScrollDirection::Up => audio::VOLUME_STEP,
                                 gdk::ScrollDirection::Down => -audio::VOLUME_STEP, _ => return };
            audio::set_volume(audio::volume() + step);
            qs().refresh_audio();
        });
        let _ = q.tray.set(tray);
        // clipboard history (Win+V) gets its own taskbar icon, in the Windows 11 style
        let win11 = sys::home(".local/bin/win11");
        let clip = q.add_tray("win11-clipboard", "Clipboard history", ("Open clipboard history", &[&win11, "--clipboard"]),
                              Some(&sys::home(".local/share/icons/win11-clipboard.svg")),
                              Box::new(|| qs().toggle_clipboard()));
        if !clip.has_icon() { clip.set_from_icon_name("edit-paste-symbolic"); } // our icon file isn't installed
        let _ = q.clip_tray.set(clip);

        // battery and brightness: one taskbar button (see power::write_power_button) and their own flyout
        if let Some(p) = &q.profiles { p.connect_local("g-properties-changed", false, |_| { qs().on_mode_changed(); None }); }
        if let Some(b) = &q.battery { b.connect_local("g-properties-changed", false, |_| { qs().refresh_battery(); None }); }
        if q.battery.is_some() || q.backlight.is_some() {
            power::add_power_button_to_panel(); // the taskbar was built before this machine showed a battery or backlight
        }
        wnck::set_client_type_pager();
        q.watch_pictures();
        apps::watch_app_usage();
        q.refresh_tray();
        q.refresh_battery();
        q.refresh_brightness();
        q.watch_brightness();
        // if this app ended with one of them open, the taskbar still shows it as open
        for b in ["launcher-32", "launcher-22", "launcher-31", "overflow"] { tray::taskbar_box(b, false); }
        flyout::watch_pulse();
        sys::boost_priority();
        glib::idle_add_local_once(|| qs().prebuild_start());
        glib::timeout_add_seconds_local_once(3, || { fix_tray_order(); });
        glib::timeout_add_seconds_local(30, || { fix_tray_order(); sys::trim(); glib::ControlFlow::Continue });
        // at once when the tray hides a new icon or learns a new name, not only at the next 30-second check
        if let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) {
            bus.signal_subscribe(Some("org.xfce.Xfconf"), Some("org.xfce.Xfconf"), Some("PropertyChanged"), Some("/org/xfce/Xfconf"),
                                 Some("xfce4-panel"), gio::DBusSignalFlags::NONE, |_, _, _, _, _, args| {
                let prop = args.child_value(1);
                if prop.str().is_some_and(|p| p.ends_with("-items")) {
                    fix_tray_order();
                }
            });
        }
    }

    pub fn dispatch(&self, args: &[String]) {
        let a: Vec<&str> = args.iter().map(String::as_str).collect();
        match a.as_slice() {
            ["--toggle", ..] => self.toggle("volume"),
            ["--power", ..] => self.toggle("power"),
            ["--volume", what, ..] => self.key_volume(what),
            ["--mic-mute", ..] => audio::toggle_mic(),
            ["--taskview", ..] => self.toggle_taskview(),
            ["--logout", ..] => self.toggle_signout(),
            ["--alttab", rest @ ..] => self.show_alttab(rest.contains(&"--reverse")),
            ["--snap", d @ ("left" | "right" | "up" | "down"), ..] => self.snap(d),
            ["--minimize-all", ..] => self.minimize_all(false),
            ["--show-desktop", ..] => self.show_desktop(),
            ["--restore-all", ..] => self.restore_minimized(),
            ["--minimize-others", ..] => self.minimize_all(true),
            ["--new-desktop", ..] => self.new_desktop(),
            ["--close-desktop", ..] => self.close_desktop(),
            ["--snip", ..] => self.show_snip(),
            ["--screenshot", ..] => self.full_screenshot(),
            ["--quicklink", ..] => self.show_quicklink(),
            ["--start", ..] => self.toggle_start(),
            ["--search", ..] => self.toggle_search(),
            ["--clipboard", ..] => self.toggle_clipboard(),
            ["--tray-overflow", rest @ ..] => self.toggle_overflow(&rest[..rest.len().min(4)]),
            [] => {}
            [cmd, ..] => eprintln!("win11-quick-settings: {cmd} is not in the Rust version yet"),
        }
    }

    fn add_tray(&self, name: &str, title: &str, settings: (&'static str, &[&str]), icon_file: Option<&str>,
                on_click: Box<dyn Fn()>) -> StatusIcon {
        let before = gtk::Window::list_toplevels();
        let icon = StatusIcon::new(name, title);
        if let Some(f) = icon_file.filter(|f| std::path::Path::new(f).exists()) { icon.set_from_file(f); }
        icon.connect_activate(on_click);
        let cmd: Vec<String> = settings.1.iter().map(|s| s.to_string()).collect();
        let label = settings.0;
        let weak = icon.downgrade();
        icon.connect_popup_menu(move |button, time| {
            let Some(icon) = weak.upgrade() else { return };
            let menu = gtk::Menu::new();
            let item = gtk::MenuItem::with_label(label);
            let c = cmd.clone();
            item.connect_activate(move |_| sys::spawn(&c.iter().map(String::as_str).collect::<Vec<_>>()));
            menu.append(&item);
            let item = gtk::MenuItem::with_label("Open quick settings");
            item.connect_activate(|_| qs().toggle("volume"));
            menu.append(&item);
            menu.show_all();
            icon.popup_menu(&menu, button, time);
            *qs().tray_menu.borrow_mut() = Some(menu);
        });
        // the icon's own small window in the tray: a light square under the pointer, as in Windows
        for plug in gtk::Window::list_toplevels() {
            if before.contains(&plug) { continue; }
            let Ok(plug) = plug.downcast::<gtk::Window>() else { continue };
            plug.add_events(gdk::EventMask::ENTER_NOTIFY_MASK | gdk::EventMask::LEAVE_NOTIFY_MASK);
            for inside in [true, false] {
                let f = move |w: &gtk::Window, _: &gdk::EventCrossing| {
                    let q = qs();
                    let mut h = q.tray_hover.borrow_mut();
                    h.retain(|x| x != w);
                    if inside { h.push(w.clone()); }
                    w.queue_draw();
                    glib::Propagation::Proceed
                };
                if inside { plug.connect_enter_notify_event(f); } else { plug.connect_leave_notify_event(f); }
            }
            plug.connect_local("draw", true, |v| {
                let (w, cr) = (v[0].get::<gtk::Window>().ok()?, v[1].get::<gtk::cairo::Context>().ok()?);
                if qs().tray_hover.borrow().contains(&w) {
                    cr.set_source_rgba(1.0, 1.0, 1.0, 0.1);
                    let _ = cr.paint();
                }
                Some(false.to_value())
            });
        }
        icon.set_visible(true);
        icon
    }

    pub fn refresh_tray(&self) {
        let (v, m) = (audio::volume(), audio::muted());
        if let Some(t) = self.tray.get() {
            t.set_from_icon_name(audio::icon(v, m));
            t.set_tooltip_text(&if m { "Speakers: muted".into() } else { format!("Speakers: {v}%") });
            t.set_has_tooltip(self.open.get() != "volume"); // it would cover the volume flyout
        }
    }
}

/// Keep the Windows order (network, then volume) in the XFCE tray, the network icon right before the volume one. nm-applet renames its tray entry
/// when the signal changes, and a new name is appended after ours, so move network entries back in front.
/// nm-applet's tray titles per state (its legacy icon; as a StatusNotifier icon, Ubuntu's build, it is "nm-applet"): "Wi-Fi network connection …", "Wired network …", "No network connection", "Networking disabled", and "Wireless …"/"Mobile broadband …" on older versions.
/// While connecting: "Preparing …", "Configuring …", "Requesting a Wi-Fi network address for …", "User authentication required for …".
fn is_network_name(name: &str) -> bool {
    let l = name.to_lowercase();
    ["wi-fi", "wifi", "wireless", "wired", "ethernet", "network", "no network", "mobile", "broadband", "vpn",
     "preparing", "configuring", "requesting", "user authentication", "starting vpn"].iter().any(|p| l.starts_with(p))
}

/// Casement's own tray icons and the network one stay beside the clock, like Windows' system icons, never behind the
/// ^: the tray hides every icon it hasn't seen before (hide-new-items), and nm-applet's name changes with the signal.
fn is_system_icon(name: &str) -> bool {
    is_network_name(name) || ["volume", "clipboard history", "win11-quick-settings", "nm-applet"].contains(&name.to_lowercase().as_str())
}

fn fix_tray_order() {
    let listing = sys::run(&["xfconf-query", "-c", "xfce4-panel", "-lv"]);
    let Some(plugin) = listing.lines().find_map(|l| {
        let mut w = l.split_whitespace();
        let p = w.next()?;
        (w.next() == Some("systray")).then(|| p.to_string())
    }) else { return };
    // legacy (XEmbed) icons and StatusNotifier ones have separate lists
    for list in ["hidden-legacy-items", "hidden-items"] {
        let hidden_prop = format!("{plugin}/{list}");
        let out = sys::run(&["xfconf-query", "-c", "xfce4-panel", "-p", &hidden_prop]);
        let hidden: Vec<&str> = out.lines().skip(2).filter(|l| !l.trim().is_empty()).collect();
        let keep: Vec<&str> = hidden.iter().copied().filter(|i| !is_system_icon(i)).collect();
        if keep.len() != hidden.len() {
            // never remove the setting: the tray ignores a removal and keeps the icon hidden; an empty name it ignores
            let keep = if keep.is_empty() { vec![""] } else { keep };
            let mut cmd = vec!["xfconf-query", "-c", "xfce4-panel", "-p", &hidden_prop, "--force-array"];
            for i in &keep { cmd.extend(["-t", "string", "-s", i]); }
            sys::run(&cmd);
        }
    }
    let prop = format!("{plugin}/known-legacy-items");
    let out = sys::run(&["xfconf-query", "-c", "xfce4-panel", "-p", &prop]);
    let items: Vec<&str> = out.lines().skip(2).filter(|l| !l.trim().is_empty()).collect();
    if !items.iter().any(|i| *i == "volume" || *i == "win11-quick-settings") { return; }
    let is_net = |i: &&str| is_network_name(i);
    let net: Vec<&str> = items.iter().copied().filter(is_net).collect();
    let rest: Vec<&str> = items.iter().copied().filter(|i| !is_net(i)).collect();
    // right in front of the volume icon, as in Windows (the old "win11-quick-settings" name stays in the list after the rename)
    let at = rest.iter().position(|i| *i == "volume").or_else(|| rest.iter().position(|i| *i == "win11-quick-settings")).unwrap_or(rest.len());
    let ordered = [&rest[..at], &net[..], &rest[at..]].concat();
    if ordered != items {
        let mut cmd = vec!["xfconf-query", "-c", "xfce4-panel", "-p", &prop, "--force-array"];
        for i in &ordered { cmd.extend(["-t", "string", "-s", i]); }
        sys::run(&cmd);
    }
}

fn main() -> glib::ExitCode {
    sys::tune_malloc();
    let app = gtk::Application::new(Some(APP_ID), gio::ApplicationFlags::HANDLES_COMMAND_LINE);
    app.connect_startup(Qs::startup);
    // a popup opened over a notification comes up on top of it, as in Windows; after it shows, so this wins over the
    // window's own hint
    if sys::xfce() {
        app.connect_window_added(|_, w| {
            w.connect_map_event(|w, _| {
                if let Some(g) = w.window() { g.set_type_hint(gdk::WindowTypeHint::Notification); }
                glib::Propagation::Proceed
            });
        });
    }
    app.connect_command_line(|_, cl| {
        let args: Vec<String> = cl.arguments().iter().skip(1).map(|a| a.to_string_lossy().to_string()).collect();
        qs().dispatch(&args);
        0
    });
    app.run()
}

#[cfg(test)]
mod tests {
    use super::is_network_name;

    #[test]
    fn network_tray_titles_are_recognised() {
        for n in ["Wi-Fi network connection 'Home'", "Wired network connection", "No network connection", "Networking disabled",
                  "Wireless network connection", "Mobile broadband connection", "VPN connection",
                  "Preparing Wi-Fi network connection “Home”…", "Configuring ethernet network connection “Home”…",
                  "requesting an ethernet network address for “Home”…", "User authentication required for network connection “Home”…"] {
            assert!(is_network_name(n), "{n}");
        }
        for n in ["volume", "clipboard", "win11-quick-settings", "Bluetooth"] { assert!(!is_network_name(n), "{n}"); }
    }

    #[test]
    fn system_icons_stay_out_of_the_overflow() {
        for n in ["volume", "clipboard history", "win11-quick-settings", "wi-fi network connection “Home” active: Home (70%)", "nm-applet"] {
            assert!(super::is_system_icon(n), "{n}");
        }
        for n in ["Claude_status_icon_1", "steam", "discord", "blueman"] { assert!(!super::is_system_icon(n), "{n}"); }
    }
}
