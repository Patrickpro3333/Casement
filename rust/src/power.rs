//! Battery (UPower), power modes (power-profiles-daemon), screen brightness (backlight), and the
//! taskbar's battery/brightness button.

use crate::sys::{home, run, spawn, write_atomic};
use gtk::cairo::{self, Context};
use gtk::{gio, glib, prelude::*};
use std::f64::consts::PI;

/// Python-style rounding (half to even), so numbers match what the earlier app showed.
pub fn pyround(x: f64) -> i64 { x.round_ties_even() as i64 }

fn num(v: Option<glib::Variant>) -> f64 {
    let Some(v) = v else { return 0.0 };
    v.get::<f64>().or_else(|| v.get::<u32>().map(f64::from)).or_else(|| v.get::<i64>().map(|x| x as f64))
        .or_else(|| v.get::<i32>().map(f64::from)).or_else(|| v.get::<u64>().map(|x| x as f64)).unwrap_or(0.0)
}

/// UPower's combined battery, or None when there is no battery (or no UPower).
pub fn battery_device() -> Option<gio::DBusProxy> {
    let dev = gio::DBusProxy::for_bus_sync(gio::BusType::System, gio::DBusProxyFlags::NONE, None,
        "org.freedesktop.UPower", "/org/freedesktop/UPower/devices/DisplayDevice", "org.freedesktop.UPower.Device",
        gio::Cancellable::NONE).ok()?;
    (dev.cached_property("Type").and_then(|t| t.get::<u32>()) == Some(2)).then_some(dev)
}

fn rate_file() -> String { home(".cache/win11-power/battery-rate.json") }

/// How many watts this laptop usually draws from its battery (a running average of readings taken
/// while unplugged), or None before the first.
pub fn typical_rate() -> Option<f64> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(rate_file()).ok()?).ok()?;
    v.get("rate")?.as_f64().filter(|r| *r > 0.0)
}

/// Adds a drain reading taken on battery to typical_rate(), each new one weighing 1/20.
pub fn note_rate(watts: f64) {
    if watts <= 0.0 { return; }
    let rate = typical_rate().map_or(watts, |old| old + (watts - old) / 20.0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let json = serde_json::json!({"rate": (rate * 1000.0).round() / 1000.0, "t": t});
    let _ = write_atomic(&rate_file(), json.to_string().as_bytes());
}

pub fn span(secs: f64) -> String {
    let mins = pyround(secs / 60.0).max(1); // its last half minute reads "1 min", not "0 min"
    let (h, m) = (mins / 60, mins % 60);
    match (h, m) { (0, m) => format!("{m} min"), (h, 0) => format!("{h} h"), (h, m) => format!("{h} h {m} min") }
}

/// (percent, UPower state, status line). States: 1 charging, 2 on battery, 3 empty, 4 fully charged,
/// 5 plugged in but not charging, 6 about to discharge.
pub fn battery_status(prop: impl Fn(&str) -> f64, typical: Option<f64>) -> (i64, u32, String) {
    let (pct, state) = (pyround(prop("Percentage")), prop("State") as u32);
    let energy = prop("Energy");
    let lasts = |rate: f64| if rate > 0.0 && energy > 0.0 { 3600.0 * energy / rate } else { 0.0 };
    let status = match state {
        1 => {
            let full = prop("TimeToFull");
            if full > 0.0 { format!("Charging · {} until full", span(full)) } else { "Charging".into() }
        }
        2 | 6 => {
            // UPower's estimate; in its first minute unplugged it has none: use the drain right now
            let mut left = prop("TimeToEmpty");
            if left == 0.0 { left = lasts(prop("EnergyRate")); }
            if left == 0.0 { left = lasts(typical.unwrap_or(0.0)); }
            if left != 0.0 { format!("On battery · lasts about {}", span(left)) }
            else { "On battery · working out how long it lasts".into() }
        }
        _ => {
            let mut s = match state { 3 => "Battery empty", 4 => "Fully charged", 5 => "Plugged in, not charging",
                                      _ => "Battery status unknown" }.to_string();
            let t = lasts(typical.unwrap_or(0.0));
            if (state == 4 || state == 5) && t != 0.0 { s += &format!(" · lasts about {}", span(t)); }
            else if state == 4 { s += " · Plugged in"; }
            s
        }
    };
    (pct, state, status)
}

pub fn battery_info(dev: &gio::DBusProxy) -> (i64, u32, String) {
    battery_status(|name| num(dev.cached_property(name)), typical_rate())
}

pub fn energy_rate(dev: &gio::DBusProxy) -> f64 { num(dev.cached_property("EnergyRate")) }

/// The battery's colour: yellow in Save Energy (like iOS Low Power Mode, even when low), else red at
/// 20% or below on battery, blue in Maximum Performance, green plugged in, white otherwise.
pub fn battery_look(pct: i64, state: u32, mode: Option<&str>) -> &'static str {
    let plugged = matches!(state, 1 | 4 | 5);
    if mode == Some("power-saver") { return "saver"; }
    if pct <= 20 && !plugged { return "low"; }
    if mode == Some("performance") { return "perf"; }
    if plugged { "plugged" } else { "" }
}

fn fill_colour(look: &str) -> (f64, f64, f64) {
    match look {
        "saver" => (0.99, 0.88, 0.0),  // Windows caution yellow
        "perf" => (0.30, 0.76, 1.0),   // accent blue
        "low" => (1.0, 0.60, 0.64),    // Windows 11 dark-mode critical
        "plugged" => (0.42, 0.80, 0.37), // success
        _ => (1.0, 1.0, 1.0),
    }
}

fn rounded(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}

/// iOS-style battery, w x h including the nub: a solid body, light grey where empty and coloured up
/// to the charge, with the percentage cut out of it; while charging a bolt sits over the top right
/// corner, reaching up to 0.4 h above y.
#[allow(clippy::too_many_arguments)]
pub fn draw_battery(cr: &Context, x: f64, y: f64, w: f64, h: f64, pct: i64, state: u32, mode: Option<&str>)
    -> Result<(), cairo::Error> {
    let pct = pct.clamp(0, 100);
    let nub = ((w * 0.08).round_ties_even()).max(2.0);
    let (bw, r) = (w - nub - 1.0, h * 0.28);
    let fill = fill_colour(battery_look(pct, state, mode));
    cr.push_group(); // drawn apart, so the digits can be cut out of it
    rounded(cr, x, y, bw, h, r);
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.45);
    cr.fill()?;
    cr.save()?;
    rounded(cr, x, y, bw, h, r);
    cr.clip();
    cr.set_source_rgb(fill.0, fill.1, fill.2);
    cr.rectangle(x, y, bw * pct as f64 / 100.0, h);
    cr.fill()?;
    cr.restore()?;
    cr.new_sub_path();
    cr.arc(x + bw + 1.0, y + h / 2.0, h * 0.2, -PI / 2.0, PI / 2.0);
    cr.close_path();
    if pct >= 100 { cr.set_source_rgb(fill.0, fill.1, fill.2) } else { cr.set_source_rgba(1.0, 1.0, 1.0, 0.45) }
    cr.fill()?;
    // the digits: the desktop font in bold, about half the battery's height, on whole pixels
    cr.select_font_face("Selawik", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
    let mut opts = cairo::FontOptions::new()?;
    opts.set_antialias(cairo::Antialias::Gray);
    opts.set_hint_style(cairo::HintStyle::Slight);
    cr.set_font_options(&opts);
    let text = pct.to_string();
    cr.set_font_size(10.0);
    let size = 10.0 * h * 0.52 / cr.text_extents("0")?.height();
    cr.set_font_size(size);
    let mut e = cr.text_extents(&text)?;
    if e.width() > bw - 5.0 { // 100 in a narrow battery
        cr.set_font_size(size * (bw - 5.0) / e.width());
        e = cr.text_extents(&text)?;
    }
    cr.move_to((x + (bw - e.width()) / 2.0 - e.x_bearing()).round_ties_even(),
               (y + (h - e.height()) / 2.0 - e.y_bearing()).round_ties_even());
    cr.text_path(&text);
    cr.set_operator(cairo::Operator::Clear);
    cr.fill()?;
    cr.set_operator(cairo::Operator::Over);
    cr.pop_group_to_source()?;
    cr.paint()?;
    if state == 1 {
        let bh = h * 0.78;
        let lw = (h * 0.12).max(1.5);
        let (bolt_w, by) = (bh * 0.6, (y - bh * 0.4).max(lw / 2.0)); // its outline stays inside the picture
        let bx = x + w - bolt_w;
        let pts = [(0.7, 0.0), (0.1, 0.56), (0.48, 0.56), (0.3, 1.0), (0.9, 0.42), (0.52, 0.42)];
        cr.move_to(bx + pts[0].0 * bolt_w, by);
        for (px, py) in &pts[1..] { cr.line_to(bx + px * bolt_w, by + py * bh); }
        cr.close_path();
        cr.set_line_join(cairo::LineJoin::Round);
        cr.set_line_width(lw);
        cr.set_source_rgb(0.125, 0.125, 0.125);
        cr.stroke_preserve()?;
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.fill()?;
    }
    Ok(())
}

/// Windows 11 brightness glyph: outlined disc and 8 short rays; k scales it (1 = 22 px).
pub fn draw_sun(cr: &Context, cx: f64, cy: f64, k: f64) -> Result<(), cairo::Error> {
    cr.set_source_rgb(1.0, 1.0, 1.0);
    cr.set_line_width((1.6 * k).max(1.4));
    cr.set_line_cap(cairo::LineCap::Round);
    cr.new_path(); // don't join on to whatever was drawn before (the battery)
    cr.arc(cx, cy, 4.6 * k, 0.0, 2.0 * PI);
    cr.stroke()?;
    for i in 0..8 {
        let a = i as f64 * PI / 4.0;
        cr.move_to(cx + 7.6 * k * a.cos(), cy + 7.6 * k * a.sin());
        cr.line_to(cx + 10.2 * k * a.cos(), cy + 10.2 * k * a.sin());
        cr.stroke()?;
    }
    Ok(())
}

// the taskbar button (sun + battery) is drawn here and shown by XFCE's Generic Monitor add-on,
// which reads POWER_DIR/genmon.xml; the tray caps icons at 24 px and this one is 68 x 28
pub fn power_dir() -> String { home(".cache/win11-power") }
fn taskbar_prefs() -> String { home(".config/win11/taskbar.json") }

/// Whether the taskbar button shows the battery (the battery panel's switch; on unless turned off).
pub fn battery_on_taskbar() -> bool {
    let Ok(s) = std::fs::read_to_string(taskbar_prefs()) else { return true };
    serde_json::from_str::<serde_json::Value>(&s).ok().and_then(|v| v.get("battery").cloned())
        != Some(serde_json::Value::Bool(false))
}

pub fn set_battery_on_taskbar(show: bool) {
    let _ = write_atomic(&taskbar_prefs(), serde_json::json!({"battery": show}).to_string().as_bytes());
}

/// power modes, as power-profiles-daemon names them; shown only where the system offers them
pub const POWER_MODES: [(&str, &str, &str, &str); 3] = [
    ("power-saver", "Save Energy", "power-profile-power-saver-symbolic",
     "Turbo boost off: slower, and the battery lasts longer."),
    ("balanced", "Balanced", "power-profile-balanced-symbolic", "Full speed when needed, saves power when idle."),
    ("performance", "Maximum Performance", "power-profile-performance-symbolic", "Fastest response, uses more battery."),
];
pub const PPD: &str = "org.freedesktop.UPower.PowerProfiles";

/// power-profiles-daemon over D-Bus (the signed-in user may switch it without a password), or None
/// where it isn't running.
pub fn power_profiles() -> Option<gio::DBusProxy> {
    let dev = gio::DBusProxy::for_bus_sync(gio::BusType::System, gio::DBusProxyFlags::NONE, None, PPD,
        "/org/freedesktop/UPower/PowerProfiles", PPD, gio::Cancellable::NONE).ok()?;
    dev.cached_property("ActiveProfile").is_some().then_some(dev)
}

/// battery: (pct, state, status) or None; brightness: percent or None; mode: power mode or None.
/// The battery can be hidden (battery_on_taskbar) while the sun stays, to open the panel.
pub fn write_power_button(battery: Option<&(i64, u32, String)>, brightness: Option<i64>, mode: Option<&str>, tooltip: bool) {
    let dir = power_dir();
    let _ = std::fs::create_dir_all(&dir);
    let shown = battery.filter(|_| brightness.is_none() || battery_on_taskbar());
    let w = 4 + if shown.is_some() { 40 } else { 0 } + if brightness.is_some() { 24 } else { 0 };
    let Ok(surface) = cairo::ImageSurface::create(cairo::Format::ARgb32, w, 28) else { return };
    if let Ok(cr) = Context::new(&surface) {
        if let Some(b) = shown { let _ = draw_battery(&cr, 4.0, 6.0, 36.0, 17.0, b.0, b.1, mode); }
        if brightness.is_some() { let _ = draw_sun(&cr, (w - 13) as f64, 14.0, 0.82); }
    }
    surface.flush();
    let png = format!("{dir}/button.png");
    let tmp = format!("{png}.tmp");
    let Ok(mut f) = std::fs::File::create(&tmp) else { return };
    if surface.write_to_png(&mut f).is_err() || std::fs::rename(&tmp, &png).is_err() { return; }
    let mut tip = vec![]; // none while its flyout is open (GTK shows no tooltip for an empty one)
    if tooltip {
        if let Some(b) = battery { tip.push(format!("Battery: {}% ({})", b.0, b.2)); }
        if let Some(b) = brightness { tip.push(format!("Brightness: {b}%")); }
        tip.extend(POWER_MODES.iter().filter(|m| Some(m.0) == mode).map(|m| format!("Power mode: {}", m.1)));
    }
    let xml = format!("<img>{png}</img><click>{} --power</click><tool>{}</tool>", home(".local/bin/win11"),
                      glib::markup_escape_text(&tip.join("\n")));
    let _ = write_atomic(&format!("{dir}/genmon.xml"), xml.as_bytes());
}

/// The panel's name for our Generic Monitor (genmon-N), to tell it to redraw at once.
pub fn power_button_plugin() -> Option<String> {
    run(&["xfconf-query", "-c", "xfce4-panel", "-lv"]).lines().find_map(|l| {
        let n = l.strip_prefix("/plugins/plugin-")?.split_once("/command")?;
        (n.0.chars().all(|c| c.is_ascii_digit()) && n.1.starts_with(char::is_whitespace) && n.1.contains("win11-power"))
            .then(|| format!("genmon-{}", n.0))
    })
}

/// Values of an xfconf array property, as xfconf-query prints them (a header, a blank line, one per line).
pub fn xfconf_array(out: &str) -> Vec<String> {
    out.split_once("\n\n").map(|(_, rest)| rest.split_whitespace().map(str::to_string).collect()).unwrap_or_default()
}

/// Adds the battery/brightness button (a Generic Monitor, as xfce-win11-panel builds it) to a taskbar
/// made without one, just before the clock, then reloads the panel. Only once: if you remove it, it stays removed.
pub fn add_power_button_to_panel() {
    let done = home(".config/win11/power-button-added");
    if std::path::Path::new(&done).exists() { return; }
    let mut ids = xfconf_array(&run(&["xfconf-query", "-c", "xfce4-panel", "-p", "/panels/panel-1/plugin-ids"]));
    let Some(clock) = ids.iter().position(|i| i == "27") else { return }; // no panel of ours to put it in
    if write_atomic(&done, b"").is_err() || ids.iter().any(|i| i == "33") { return; } // already there
    let cache = format!("{}/genmon.xml", power_dir());
    if !std::path::Path::new(&cache).exists() { let _ = write_atomic(&cache, b"<txt></txt>"); }
    let cmd = format!("cat {cache}");
    for (prop, typ, val) in [("", "string", "genmon"), ("/command", "string", cmd.as_str()),
                             ("/enable-single-row", "bool", "true"), ("/font", "string", "Selawik 10"),
                             ("/text", "string", ""), ("/update-period", "int", "30000"), ("/use-label", "bool", "false")] {
        let p = format!("/plugins/plugin-33{prop}");
        run(&["xfconf-query", "-c", "xfce4-panel", "-p", &p, "--create", "-t", typ, "-s", val]);
    }
    ids.insert(clock, "33".into());
    let mut args = vec!["xfconf-query", "-c", "xfce4-panel", "-p", "/panels/panel-1/plugin-ids", "-n"];
    for i in &ids { args.extend(["-t", "int", "-s", i]); }
    run(&args);
    spawn(&["xfce4-panel", "-r"]);
}

const BRIGHT_FLOOR: f64 = 0.01; // 0% on the slider leaves the backlight at 1%, never off, as Windows does

/// (name, max raw level) of the screen backlight, firmware over platform over raw, or None.
pub fn find_backlight_in(base: &str) -> Option<(String, i64)> {
    let mut found = vec![];
    for e in std::fs::read_dir(base).ok()?.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let kind = std::fs::read_to_string(format!("{base}/{name}/type"));
        let max = std::fs::read_to_string(format!("{base}/{name}/max_brightness"));
        if let (Ok(kind), Ok(Ok(max))) = (kind, max.map(|m| m.trim().parse::<i64>())) {
            let rank = match kind.trim() { "firmware" => 0, "platform" => 1, "raw" => 2, _ => 3 };
            if max > 0 { found.push((rank, name, max)); }
        }
    }
    found.sort();
    found.into_iter().next().map(|(_, n, m)| (n, m))
}

pub fn find_backlight() -> Option<(String, i64)> { find_backlight_in("/sys/class/backlight") }

pub fn brightness(dev: &(String, i64)) -> i64 {
    let Ok(Ok(raw)) = std::fs::read_to_string(format!("/sys/class/backlight/{}/brightness", dev.0))
        .map(|s| s.trim().parse::<f64>()) else { return 0 };
    pyround((raw / dev.1 as f64 - BRIGHT_FLOOR) / (1.0 - BRIGHT_FLOOR) * 100.0).clamp(0, 100)
}

/// Through the login session (systemd-logind), which lets the signed-in user set the backlight
/// without a password; asynchronous, so dragging the slider never waits on it.
pub fn set_brightness(dev: &(String, i64), pct: i64) {
    let raw = pyround(dev.1 as f64 * (BRIGHT_FLOOR + (1.0 - BRIGHT_FLOOR) * pct.clamp(0, 100) as f64 / 100.0)) as u32;
    if let Ok(bus) = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE) {
        bus.call(Some("org.freedesktop.login1"), "/org/freedesktop/login1/session/auto",
                 "org.freedesktop.login1.Session", "SetBrightness", Some(&("backlight", dev.0.as_str(), raw).to_variant()),
                 None, gio::DBusCallFlags::NONE, -1, gio::Cancellable::NONE, |_| {});
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn props<'a>(p: &'a [(&'a str, f64)]) -> impl Fn(&str) -> f64 + 'a {
        move |n| p.iter().find(|(k, _)| *k == n).map_or(0.0, |(_, v)| *v)
    }
    #[test]
    fn statuses() {
        assert_eq!(battery_status(props(&[("Percentage", 57.5), ("State", 1.0), ("TimeToFull", 5400.0)]), None),
                   (58, 1, "Charging · 1 h 30 min until full".into()));
        assert_eq!(battery_status(props(&[("Percentage", 40.0), ("State", 2.0), ("TimeToEmpty", 7200.0)]), None).2,
                   "On battery · lasts about 2 h");
        assert_eq!(battery_status(props(&[("State", 2.0), ("Energy", 30.0), ("EnergyRate", 0.0)]), Some(10.0)).2,
                   "On battery · lasts about 3 h");
        assert_eq!(battery_status(props(&[("State", 2.0)]), None).2, "On battery · working out how long it lasts");
        assert_eq!(battery_status(props(&[("State", 4.0)]), None).2, "Fully charged · Plugged in");
        assert_eq!(battery_status(props(&[("State", 5.0), ("Energy", 5.0)]), Some(20.0)).2,
                   "Plugged in, not charging · lasts about 15 min");
        assert_eq!(battery_status(props(&[("State", 0.0)]), None).2, "Battery status unknown");
        assert_eq!(battery_status(props(&[("State", 2.0), ("TimeToEmpty", 20.0)]), None).2, "On battery · lasts about 1 min");
    }
    #[test]
    fn looks() {
        assert_eq!(battery_look(10, 2, Some("power-saver")), "saver");
        assert_eq!(battery_look(20, 2, Some("performance")), "low");
        assert_eq!(battery_look(21, 2, Some("performance")), "perf");
        assert_eq!(battery_look(10, 1, None), "plugged");
        assert_eq!(battery_look(50, 2, None), "");
    }
    #[test]
    fn backlight_rank() {
        let d = std::env::temp_dir().join(format!("bl-{}", std::process::id()));
        for (n, t, m) in [("acpi_video0", "firmware", "0"), ("intel", "raw", "1000"), ("nv", "platform", "255")] {
            std::fs::create_dir_all(d.join(n)).unwrap();
            std::fs::write(d.join(n).join("type"), t).unwrap();
            std::fs::write(d.join(n).join("max_brightness"), m).unwrap();
        }
        assert_eq!(find_backlight_in(d.to_str().unwrap()), Some(("nv".into(), 255)));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn draws() {
        // the button's 68 x 28 picture drawn 4 px down: nothing may land above it (the charging bolt was cut off)
        let mut s = cairo::ImageSurface::create(cairo::Format::ARgb32, 68, 32).unwrap();
        let cr = Context::new(&s).unwrap();
        cr.translate(0.0, 4.0);
        draw_battery(&cr, 4.0, 6.0, 36.0, 17.0, 100, 1, Some("performance")).unwrap();
        draw_sun(&cr, 55.0, 14.0, 0.82).unwrap();
        drop(cr);
        let stride = s.stride() as usize;
        assert!(s.data().unwrap()[..4 * stride].iter().all(|&b| b == 0));
    }
    #[test]
    fn xfconf() {
        assert_eq!(xfconf_array("Value is an array with 2 items:\n\n1\n27\n"), ["1", "27"]);
        assert!(xfconf_array("").is_empty());
    }
}
