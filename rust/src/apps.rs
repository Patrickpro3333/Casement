//! Installed apps: which app a window belongs to, which apps are opened most (the Start menu's
//! Recommended), pins, and launchers on the desktop.

use crate::sys::{home, run, write_atomic};
use crate::wnck::{self, Screen, Window};
use gtk::{gio, glib, prelude::*};
use serde_json::{json, Map, Value};
use std::cell::RefCell;
use std::collections::HashMap;

pub fn app_info(desktop_id: &str) -> Option<gio::DesktopAppInfo> { gio::DesktopAppInfo::new(desktop_id) }

/// The program an app runs, or None for a launcher with no usable Exec line (QEMU's qemu.desktop has none).
/// gio 0.18's `AppInfoExt::executable()` reads GLib's NULL for such apps as a string and crashes the whole app.
fn executable(a: &gio::DesktopAppInfo) -> Option<std::path::PathBuf> {
    use glib::translate::{from_glib_none, ToGlibPtr};
    // SAFETY: a live AppInfo; GLib returns a string the AppInfo owns (copied here) or NULL.
    unsafe {
        let p = gio::ffi::g_app_info_get_executable(a.upcast_ref::<gio::AppInfo>().to_glib_none().0);
        (!p.is_null()).then(|| from_glib_none(p))
    }
}

/// The app a systemd scope was started for: app-flatpak-com.brave.Browser-1234.scope ->
/// com.brave.Browser.desktop (None if it names no installed app).
pub fn scope_app(scope: &str) -> Option<String> {
    let did = scope_desktop_id(scope)?;
    app_info(&did).map(|_| did)
}

/// The desktop id a scope name points at, whether or not that app is installed.
pub fn scope_desktop_id(scope: &str) -> Option<String> {
    let mut rest = scope.strip_prefix("app-")?.strip_suffix(".scope")?;
    for p in ["flatpak-", "glib-", "gnome-", "xfce-"] { if let Some(r) = rest.strip_prefix(p) { rest = r; break; } }
    let (name, pid) = rest.rsplit_once('-')?;
    if pid.is_empty() || !pid.chars().all(|c| c.is_ascii_digit()) { return None; }
    // an instance suffix (@abc) goes too
    let name = match name.rsplit_once('@') {
        Some((n, inst)) if !inst.is_empty() && inst.chars().all(|c| c.is_alphanumeric() || c == '_') => n,
        _ => name,
    };
    (!name.is_empty()).then(|| name.replace("\\x2d", "-") + ".desktop")
}

/// (exact, loose): lowercase window class -> desktop id; rebuilt when apps change.
type Index = (HashMap<String, String>, HashMap<String, String>);
thread_local! { static INDEX: RefCell<Option<Index>> = const { RefCell::new(None) }; }

pub fn reset_index() { INDEX.with_borrow_mut(|i| *i = None); }

/// (id, startup WM class, executable, shown) of every app, shown ones first.
pub fn build_index(apps: &[(String, String, String, bool)]) -> Index {
    let (mut exact, mut loose, mut by_exe) = (HashMap::<String, (String, i32)>::new(), HashMap::new(), Vec::new());
    let mut sorted: Vec<_> = apps.iter().collect();
    sorted.sort_by_key(|a| !a.3); // shown apps win over hidden helpers
    for (did, wm, exe, _) in sorted {
        let stem = did.strip_suffix(".desktop").unwrap_or(did).to_lowercase();
        let last = stem.rsplit('.').next().unwrap_or(&stem).to_string();
        let (wm, exe) = (wm.to_lowercase(), exe.rsplit('/').next().unwrap_or("").to_lowercase());
        if !wm.is_empty() { // apps sharing a class (Thunar and its Bulk Rename): the one named like it wins
            let score = if wm == stem || wm == last { 2 } else if wm == exe { 1 } else { 0 };
            if exact.get(&wm).map_or(true, |e| score > e.1) { exact.insert(wm, (did.clone(), score)); }
        }
        for key in [stem.clone(), last] { loose.entry(key).or_insert_with(|| did.clone()); }
        if !exe.is_empty() { by_exe.push((exe, did.clone())); }
    }
    // only after every app's own name was taken: Thunar's Bulk Rename also runs "thunar"
    for (k, did) in by_exe { loose.entry(k).or_insert(did); }
    (exact.into_iter().map(|(k, v)| (k, v.0)).collect(), loose)
}

fn index_lookup(names: &[String]) -> Option<String> {
    INDEX.with_borrow_mut(|idx| {
        let (exact, loose) = idx.get_or_insert_with(|| {
            let apps: Vec<_> = gio::AppInfo::all().into_iter()
                .filter_map(|a| a.downcast::<gio::DesktopAppInfo>().ok())
                .filter_map(|a| {
                    let id = a.id()?.to_string();
                    Some((id, a.startup_wm_class().map(|s| s.to_string()).unwrap_or_default(),
                          executable(&a).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(), a.should_show()))
                }).collect();
            build_index(&apps)
        });
        [&*exact, &*loose].iter().find_map(|t| names.iter().find_map(|n| t.get(n).cloned()))
    })
}

/// The installed app (desktop id) a window belongs to, or None: by the class the app declares, then
/// a class that matches an app's name or command, then the scope its process was started as (only for
/// the process the scope was made for: what that app started later shares its scope).
pub fn window_app(w: &Window) -> Option<String> {
    let names: Vec<String> = [w.class_group_name(), w.class_instance_name()].into_iter()
        .filter(|n| !n.is_empty()).map(|n| n.to_lowercase()).collect();
    if let Some(d) = index_lookup(&names) { return Some(d); }
    let cg = std::fs::read_to_string(format!("/proc/{}/cgroup", w.pid())).ok()?;
    let scope = cg.trim().rsplit('/').next()?.to_string();
    if scope.ends_with(&format!("-{}.scope", w.pid())) { scope_app(&scope) } else { None }
}

fn usage_file() -> String { home(".config/win11/app-usage.json") }

pub fn save_usage(usage: &Map<String, Value>) {
    let _ = write_atomic(&usage_file(), serde_json::to_string_pretty(usage).unwrap_or_default().as_bytes());
}

/// How often each app was opened: {desktop id: {"n": times, "last": unix time}}. The first time, it
/// starts from the app launches the user journal still remembers.
pub fn load_usage() -> Map<String, Value> {
    if let Some(Value::Object(m)) = std::fs::read_to_string(usage_file()).ok().and_then(|s| serde_json::from_str(&s).ok()) {
        return m;
    }
    let mut usage = Map::new();
    let out = run(&["journalctl", "--user", "-o", "short-unix", "--no-pager", "-g", r"Started app-.*\.scope"]);
    for line in out.lines() {
        let Some((secs, rest)) = line.split_once('.') else { continue };
        let Ok(t) = secs.parse::<i64>() else { continue };
        let Some(scope) = rest.split("Started ").nth(1).and_then(|s| s.split_whitespace().next()) else { continue };
        let Some(scope) = scope.find(".scope").map(|i| &scope[..i + 6]) else { continue };
        if let Some(did) = scope_app(scope) {
            let e = usage.entry(did).or_insert(json!({"n": 0, "last": 0}));
            e["n"] = json!(e["n"].as_i64().unwrap_or(0) + 1);
            e["last"] = json!(e["last"].as_i64().unwrap_or(0).max(t));
        }
    }
    save_usage(&usage);
    usage
}

fn now() -> i64 { glib::real_time() / 1_000_000 }

/// Counts an app as opened each time its first window appears, however it was started.
pub fn watch_app_usage() {
    thread_local! { static SHOWN: RefCell<HashMap<u64, String>> = RefCell::default(); }
    fn app_of(w: &Window) -> Option<String> {
        (w.window_type() == wnck::NORMAL && !w.is_skip_tasklist()).then(|| window_app(w)).flatten()
    }
    let screen = Screen::get();
    gio::AppInfoMonitor::get().connect_changed(|_| reset_index());
    // windows open before this started (a restart) are not newly opened; listen only after noting them,
    // since the first update announces every existing window as opened
    screen.force_update();
    for w in screen.windows() {
        if let Some(d) = app_of(&w) { SHOWN.with_borrow_mut(|s| s.insert(w.xid() as u64, d)); }
    }
    screen.connect_window("window-opened", |w| {
        let Some(did) = app_of(w) else { return };
        if !SHOWN.with_borrow(|s| s.values().any(|v| *v == did)) {
            let mut usage = load_usage();
            let e = usage.entry(did.clone()).or_insert(json!({"n": 0, "last": 0}));
            e["n"] = json!(e["n"].as_i64().unwrap_or(0) + 1);
            e["last"] = json!(now());
            save_usage(&usage);
        }
        SHOWN.with_borrow_mut(|s| s.insert(w.xid() as u64, did));
    });
    screen.connect_window("window-closed", |w| { SHOWN.with_borrow_mut(|s| s.remove(&(w.xid() as u64))); });
}

/// How Windows' Recent searches dates an app: Just now, 5 minutes ago, 6 hours ago, 1 day ago, 8 days ago.
pub fn ago_text(secs: i64) -> String {
    let (n, unit) = match secs.max(0) {
        s if s < 60 => return "Just now".into(),
        s if s < 3600 => (s / 60, "minute"),
        s if s < 86_400 => (s / 3600, "hour"),
        s => (s / 86_400, "day"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

/// The apps opened most recently, newest first, as (desktop id, unix time): the Search panel's Recent searches,
/// without the ones taken off it (hide_from_recent) since they were last opened.
pub fn recent_ids(usage: &Map<String, Value>) -> Vec<(String, i64)> {
    let mut v: Vec<(String, i64)> = usage.iter().filter_map(|(d, e)| {
        let last = e.get("last")?.as_i64()?;
        (last > 0 && last > e.get("hide").and_then(Value::as_i64).unwrap_or(0)).then(|| (d.clone(), last))
    }).collect();
    v.sort_by_key(|(_, t)| std::cmp::Reverse(*t));
    v
}

/// Takes an app off Recent searches until it is opened again (its "last" time moves past "hide").
pub fn hide_from_recent(did: &str) {
    let mut usage = load_usage();
    if let Some(e) = usage.get_mut(did) {
        e["hide"] = e["last"].clone();
        save_usage(&usage);
    }
}

/// How Windows 11 dates Recommended files: 5m ago, 3h ago, Yesterday at 9:41 PM (or 21:41, as the region writes it), Dec 10.
pub fn when_text(ts: i64, now: &glib::DateTime) -> String {
    let ago = (now.to_unix() - ts).max(0);
    if ago < 60 { return "Just now".into(); }
    if ago < 3600 { return format!("{}m ago", ago / 60); }
    let Ok(t) = glib::DateTime::from_unix_local(ts) else { return String::new() };
    let same = |a: &glib::DateTime, b: &glib::DateTime| a.year() == b.year() && a.day_of_year() == b.day_of_year();
    if same(&t, now) { return format!("{}h ago", ago / 3600); }
    let f = |s: &str| t.format(s).map(|s| s.to_string()).unwrap_or_default();
    let ampm = f("%p"); // empty in many regions, and unused in some that have it
    let clock = if !ampm.is_empty() && f("%X").contains(&ampm) { f("%-I:%M %p") } else { f("%H:%M") };
    if now.add_days(-1).is_ok_and(|y| same(&t, &y)) { return format!("Yesterday at {clock}"); }
    t.format("%b %-d").map(|s| s.to_string()).unwrap_or_default()
}

/// Copies an app's launcher to the desktop, marked trusted so Xfce opens it without asking (the same
/// as the taskbar's Add to Desktop).
pub fn add_to_desktop(info: &gio::DesktopAppInfo) {
    let (Some(src), Some(desk)) = (info.filename(), glib::user_special_dir(glib::UserDirectory::Desktop)) else { return };
    let Ok(data) = std::fs::read(&src) else { return };
    let dst = desk.join(src.file_name().unwrap_or_default());
    let dst_s = dst.to_string_lossy().to_string();
    if write_atomic(&dst_s, &data).is_err() { return; }
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(&dst, std::fs::Permissions::from_mode(0o755));
    // Xfce trusts a launcher whose SHA-256 is stored here
    let sum = glib::compute_checksum_for_data(glib::ChecksumType::Sha256, &data).map(|s| s.to_string()).unwrap_or_default();
    let _ = gio::File::for_path(&dst).set_attribute_string("metadata::xfce-exe-checksum", &sum,
                                                           gio::FileQueryInfoFlags::NONE, gio::Cancellable::NONE);
}

/// The panel's number for a plugin: "docklike" (taskbar, takes pin/unpin messages) or "systray"
/// (tray, takes overflow open/closed messages); both are our patched builds.
pub fn panel_plugin(kind: &str) -> Option<String> {
    run(&["xfconf-query", "-c", "xfce4-panel", "-lv"]).lines().find_map(|l| {
        let mut w = l.split_whitespace();
        let n = w.next()?.strip_prefix("/plugins/plugin-")?;
        (n.chars().all(|c| c.is_ascii_digit()) && w.next() == Some(kind) && w.next().is_none()).then(|| n.to_string())
    })
}

/// Launcher ids pinned to the taskbar, lower case, as Docklike saves them the moment they change.
pub fn taskbar_pins(plugin: &str) -> Vec<String> {
    let kf = glib::KeyFile::new();
    if kf.load_from_file(home(&format!(".config/xfce4/panel/docklike-{plugin}.rc")), glib::KeyFileFlags::NONE).is_err() {
        return vec![];
    }
    kf.string_list("user", "pinned").map(|l| l.iter().map(|p| p.to_lowercase()).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recent_searches() {
        assert_eq!(ago_text(30), "Just now");
        assert_eq!(ago_text(60), "1 minute ago");
        assert_eq!(ago_text(6 * 3600 + 5), "6 hours ago");
        assert_eq!(ago_text(86_400), "1 day ago");
        assert_eq!(ago_text(8 * 86_400 + 100), "8 days ago");
        let usage: Map<String, Value> = serde_json::from_value(json!({
            "a.desktop": {"n": 3, "last": 100}, "b.desktop": {"n": 1, "last": 300},
            "c.desktop": {"n": 9, "last": 200, "hide": 200},   // taken off the list, not opened since
            "d.desktop": {"n": 2, "last": 400, "hide": 200},   // taken off, then opened again
            "e.desktop": {"n": 1, "last": 0}})).unwrap();
        let ids: Vec<String> = recent_ids(&usage).into_iter().map(|(d, _)| d).collect();
        assert_eq!(ids, ["d.desktop", "b.desktop", "a.desktop"]);
    }
    #[test]
    fn launcher_without_exec_has_no_executable() {
        // QEMU's qemu.desktop has no Exec line: reading its program crashed the app at every window it opened
        let dir = std::env::temp_dir().join(format!("casement-exec-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let load = |name: &str, body: &str| {
            let f = dir.join(name);
            std::fs::write(&f, format!("[Desktop Entry]\nType=Application\nName=Test\n{body}")).unwrap();
            gio::DesktopAppInfo::from_filename(&f).expect("a valid launcher")
        };
        assert_eq!(executable(&load("no-exec.desktop", "Icon=qemu\nNoDisplay=true\n")), None);
        assert_eq!(executable(&load("with-exec.desktop", "Exec=sh -c true\n")).as_deref(), Some(std::path::Path::new("sh")));
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn scopes() {
        assert_eq!(scope_desktop_id("app-flatpak-com.brave.Browser-1234.scope").as_deref(), Some("com.brave.Browser.desktop"));
        assert_eq!(scope_desktop_id("app-xfce-thunar-99.scope").as_deref(), Some("thunar.desktop"));
        assert_eq!(scope_desktop_id("app-gnome-org.gnome\\x2dTerminal@abc-5.scope").as_deref(), Some("org.gnome-Terminal.desktop"));
        assert_eq!(scope_desktop_id("session-2.scope"), None);
        assert_eq!(scope_desktop_id("app-foo.scope"), None);
    }
    #[test]
    fn index() {
        let apps = [("thunar-bulk-rename.desktop", "Thunar", "thunar", true), ("thunar.desktop", "Thunar", "thunar", true),
                    ("org.mozilla.firefox.desktop", "", "/usr/lib/firefox/firefox", true)]
            .map(|(a, b, c, d)| (a.to_string(), b.to_string(), c.to_string(), d));
        let (exact, loose) = build_index(&apps);
        assert_eq!(exact["thunar"], "thunar.desktop");
        assert_eq!(loose["firefox"], "org.mozilla.firefox.desktop");
    }
    #[test]
    fn when() {
        let now = glib::DateTime::from_unix_local(1_766_160_000).unwrap(); // a Friday afternoon
        assert_eq!(when_text(now.to_unix() - 30, &now), "Just now");
        assert_eq!(when_text(now.to_unix() - 300, &now), "5m ago");
        let y = now.add_days(-1).unwrap().to_unix();
        let clock = now.format("%H:%M").unwrap(); // tests run in the C region, which writes 24-hour times
        assert_eq!(when_text(y, &now), format!("Yesterday at {clock}"));
        assert!(!when_text(now.to_unix() - 86400 * 40, &now).is_empty());
    }
}
