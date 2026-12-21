//! Builds the XFCE panel as the Windows 11 taskbar, left-aligned (ALIGN=center centres the icons):
//!   Start  Search  Task View  [app buttons]  ......  tray  battery/brightness  clock  notifications | show desktop
//! The plugin numbers are fixed: ~/.config/gtk-3.0/gtk.css styles them by id (#docklike-23, #systray-25, ...).
//! Without the Docklike plugin, XFCE's icon-only task list stands in for the app buttons (open apps; pins stay in Start).
//! Run it inside an XFCE session (it restarts the panel). casement-setup backs up ~/.config/xfce4 first.
#[path = "../shell.rs"] mod shell;
use std::fs;
use std::path::Path;

const C: &str = "xfce4-panel";

fn q(prop: &str, ty: &str, value: &str) {
    if !shell::ok("xfconf-query", &["-c", C, "-p", prop, "-n", "-t", ty, "-s", value]) {
        shell::die(&format!("xfce-win11-panel: could not set {prop}"), 1);
    }
}

fn arr(prop: &str, ty: &str, values: &[&str]) {
    let mut a = vec!["-c", C, "-p", prop, "-n", "--force-array"];
    for v in values { a.extend(["-t", ty, "-s", v]); }
    if !shell::ok("xfconf-query", &a) { shell::die(&format!("xfce-win11-panel: could not set {prop}"), 1); }
}

/// The region's short date and time, as Windows shows them on the taskbar, from its `locale d_fmt` and `t_fmt`:
/// its date with a 4-digit year (12/21/2026, 21.12.2026, 21/12/2026), its time without seconds, 12-hour where it uses AM/PM.
fn clock_formats(d_fmt: &str, t_fmt: &str) -> (String, &'static str) {
    let date = if d_fmt.trim().is_empty() { "%x".into() } else { d_fmt.trim().replace("%y", "%Y") };
    let twelve = ["%r", "%I", "%l", "%p", "%P"].iter().any(|s| t_fmt.contains(s));
    (date, if twelve { "%-I:%M %p" } else { "%H:%M" })
}

fn write(path: &Path, text: &str) {
    if let Err(e) = fs::create_dir_all(path.parent().unwrap()).and_then(|_| fs::write(path, text)) {
        shell::die(&format!("{}: {e}", path.display()), 1);
    }
}

fn launcher(pdir: &Path, id: u32, file: &str, name: &str, exec: &str, icon: &str) {
    q(&format!("/plugins/plugin-{id}"), "string", "launcher");
    q(&format!("/plugins/plugin-{id}/disable-tooltips"), "bool", "true"); // Windows shows no label over Start, Search or Task View
    write(&pdir.join(format!("launcher-{id}/{file}")),
          &format!("[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\nIcon={icon}\nStartupNotify=false\n"));
    arr(&format!("/plugins/plugin-{id}/items"), "string", &[file]);
}

/// The tray's remembered lists (which icons it knows, which sit behind ^), from the current taskbar: rebuilding it
/// (the installer's update) keeps them, so icons you moved out of or into the ^ stay where you put them.
const TRAY_LISTS: [&str; 4] = ["known-items", "hidden-items", "known-legacy-items", "hidden-legacy-items"];

fn tray_lists(listing: &str, read: impl Fn(&str) -> String) -> Vec<(&'static str, Vec<String>)> {
    let Some(id) = listing.lines().find_map(|l| {
        let mut w = l.split_whitespace();
        let id = w.next()?.strip_prefix("/plugins/plugin-")?;
        (w.next() == Some("systray") && w.next().is_none()).then_some(id)
    }) else { return vec![] };
    TRAY_LISTS.iter().filter_map(|name| {
        // "Value is an array with N items:", a blank line, then one name per line (names may contain spaces)
        let out = read(&format!("/plugins/plugin-{id}/{name}"));
        let items: Vec<String> = out.split_once("\n\n")?.1.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
        Some((*name, items))
    }).collect()
}

/// The pinned apps in an existing Docklike settings file, if it has a pinned= line.
fn kept_pins(rc: &str) -> Option<String> {
    rc.lines().find_map(|l| l.strip_prefix("pinned=")).map(str::to_string)
}

fn main() {
    let home = shell::home();
    let h = home.to_string_lossy();
    let pdir = home.join(".config/xfce4/panel");
    let libdir = shell::output("pkg-config", &["--variable=libdir", "libxfce4panel-2.0"]);
    let libdir = if libdir.trim().is_empty() { "/usr/lib".to_string() } else { libdir.trim().to_string() };
    let docklike = [format!("{libdir}/xfce4/panel/plugins"), "/usr/lib/xfce4/panel/plugins".into(),
                    "/usr/lib64/xfce4/panel/plugins".into(), "/usr/lib/x86_64-linux-gnu/xfce4/panel/plugins".into()]
        .iter().any(|d| Path::new(d).join("libdocklike.so").exists());
    let mut start_icon = format!("{h}/.local/share/icons/win11-start.svg");
    if !Path::new(&start_icon).exists() { start_icon = format!("{h}/.local/share/icons/casement-start.svg"); }

    let kept = tray_lists(&shell::output("xfconf-query", &["-c", C, "-lv"]), |p| shell::output("xfconf-query", &["-c", C, "-p", p]));
    shell::quiet("xfconf-query", &["-c", C, "-p", "/plugins", "-r", "-R"]);
    shell::quiet("xfconf-query", &["-c", C, "-p", "/panels", "-r", "-R"]);
    arr("/panels", "int", &["1"]);
    q("/panels/dark-mode", "bool", "true");
    q("/panels/panel-1/position", "string", "p=8;x=0;y=0");
    q("/panels/panel-1/length", "uint", "100");
    q("/panels/panel-1/position-locked", "bool", "true");
    q("/panels/panel-1/size", "uint", "48");
    q("/panels/panel-1/icon-size", "uint", "32");
    q("/panels/panel-1/background-style", "uint", "1");
    arr("/panels/panel-1/background-rgba", "double", &["0.110000", "0.110000", "0.125000", "1.000000"]);

    let mut ids = vec!["20", "32", "22", "31"];
    // a separator that expands before the icons centres them; a fixed one keeps them at the left
    q("/plugins/plugin-20", "string", "separator");
    q("/plugins/plugin-20/expand", "bool", if std::env::var("ALIGN").as_deref() == Ok("center") { "true" } else { "false" });
    q("/plugins/plugin-20/style", "uint", "0");
    launcher(&pdir, 32, "win11-start.desktop", "Start", &format!("{h}/.local/bin/win11 --start"), &start_icon);
    launcher(&pdir, 22, "win11-search.desktop", "Search", &format!("{h}/.local/bin/win11 --search"), "system-search-symbolic");
    launcher(&pdir, 31, "win11-taskview.desktop", "Task View", &format!("{h}/.local/bin/win11 --taskview"),
             &format!("{h}/.local/share/icons/win11-taskview.svg"));

    let browser = shell::output("xdg-settings", &["get", "default-web-browser"]);
    let browser = browser.trim().trim_end_matches(".desktop");
    if docklike {
        q("/plugins/plugin-23", "string", "docklike");
        let rc = pdir.join("docklike-23.rc");
        // a rebuild (the installer's update) keeps the apps you pinned; a new taskbar gets File Explorer, the browser, Terminal
        let pinned = kept_pins(&fs::read_to_string(&rc).unwrap_or_default())
            .unwrap_or_else(|| format!("thunar;{}xfce4-terminal;", if browser.is_empty() { String::new() } else { format!("{browser};") }));
        write(&rc, &format!("[user]\npinned={pinned}\nindicatorStyle=5\n\
            inactiveIndicatorStyle=5\nindicatorOrientation=1\nindicatorColorFromTheme=true\nnoWindowsListIfSingle=false\n\
            showPreviews=true\nforceIconSize=true\niconSize=30\nkeyComboActive=true\npreviewSleep=66\npreviewScale=0.16\n"));
    } else {
        // XFCE's own task list: open apps only (pinned launchers beside it would show each app twice; pins stay in Start)
        q("/plugins/plugin-23", "string", "tasklist");
        q("/plugins/plugin-23/show-labels", "bool", "false");
        q("/plugins/plugin-23/flat-buttons", "bool", "true");
        q("/plugins/plugin-23/show-handle", "bool", "false");
        q("/plugins/plugin-23/grouping", "uint", "1");
        q("/plugins/plugin-23/middle-click", "uint", "1");
    }
    ids.push("23");

    q("/plugins/plugin-24", "string", "separator");
    q("/plugins/plugin-24/expand", "bool", "true");
    q("/plugins/plugin-24/style", "uint", "0");
    // tray: like Windows 11, every app's icon goes behind the ^ overflow arrow when it first appears (Wi-Fi, volume
    // and Casement's own are brought back out by win11-quick-settings); Bluetooth's too
    q("/plugins/plugin-25", "string", "systray");
    q("/plugins/plugin-25/icon-size", "int", "24");
    q("/plugins/plugin-25/single-row", "bool", "true");
    q("/plugins/plugin-25/square-icons", "bool", "false");
    q("/plugins/plugin-25/hide-new-items", "bool", "true");
    if kept.is_empty() { arr("/plugins/plugin-25/hidden-items", "string", &["blueman"]); }
    for (name, items) in kept.iter().filter(|(_, items)| !items.is_empty()) {
        let items: Vec<&str> = items.iter().map(String::as_str).collect();
        arr(&format!("/plugins/plugin-25/{name}"), "string", &items);
    }
    ids.extend(["24", "25"]);
    // battery and brightness: one button drawn by win11-quick-settings (only where there is a battery or a backlight)
    let battery = fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten()
        .any(|e| fs::read_to_string(e.path().join("type")).is_ok_and(|t| t.contains("Battery")));
    let backlight = fs::read_dir("/sys/class/backlight").is_ok_and(|mut d| d.next().is_some());
    if battery || backlight {
        let genmon = home.join(".cache/win11-power/genmon.xml");
        q("/plugins/plugin-33", "string", "genmon");
        q("/plugins/plugin-33/command", "string", &format!("cat {}", genmon.display()));
        q("/plugins/plugin-33/enable-single-row", "bool", "true");
        q("/plugins/plugin-33/font", "string", "Selawik 10");
        q("/plugins/plugin-33/text", "string", "");
        q("/plugins/plugin-33/update-period", "int", "30000");
        q("/plugins/plugin-33/use-label", "bool", "false");
        // Generic Monitor before 4.2 (Ubuntu 24.04, Debian 12) reads its settings from this file, not the ones above
        write(&pdir.join("genmon-33.rc"), &format!("Command=cat {}\nUseLabel=0\nText=\nUpdatePeriod=30000\nFont=Selawik 10\n", genmon.display()));
        // until win11-quick-settings draws the button: show nothing (not the plugin's "(genmon)XXX")
        if fs::metadata(&genmon).map_or(0, |m| m.len()) == 0 { write(&genmon, "<txt></txt>\n"); }
        ids.push("33");
    }
    q("/plugins/plugin-27", "string", "clock");
    q("/plugins/plugin-27/mode", "uint", "2");
    q("/plugins/plugin-27/digital-layout", "uint", "1");
    let (date, time) = clock_formats(&shell::output("locale", &["d_fmt"]), &shell::output("locale", &["t_fmt"]));
    q("/plugins/plugin-27/digital-time-format", "string", time);
    q("/plugins/plugin-27/digital-date-format", "string", &date);
    q("/plugins/plugin-27/tooltip-format", "string", "%A, %d %B %Y");
    q("/plugins/plugin-27/digital-time-font", "string", "Selawik 11");
    q("/plugins/plugin-27/digital-date-font", "string", "Selawik 11");
    // Windows 11 draws nothing here, only a thin strip that says "Show desktop" on hover. A launcher is always as wide
    // as the panel is tall and the panel's own plugin draws an icon and a long hint, so this is a clock with no text.
    q("/plugins/plugin-30", "string", "clock");
    q("/plugins/plugin-30/mode", "uint", "2");
    q("/plugins/plugin-30/digital-layout", "uint", "1");
    q("/plugins/plugin-30/digital-date-format", "string", " ");
    q("/plugins/plugin-30/digital-date-font", "string", "Selawik 2");
    q("/plugins/plugin-30/digital-time-format", "string", "  "); // two spaces: the strip is about 6px wide
    q("/plugins/plugin-30/digital-time-font", "string", "Selawik 8");
    q("/plugins/plugin-30/tooltip-format", "string", "Show desktop");
    q("/plugins/plugin-30/command", "string", &format!("{h}/.local/bin/win11 --show-desktop"));
    ids.push("27");
    // XFCE's notification button (LXQt has its own notifications)
    if !std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().contains("LXQt") {
        q("/plugins/plugin-28", "string", "notification-plugin");
        ids.push("28");
    }
    ids.push("30");

    arr("/panels/panel-1/plugin-ids", "int", &ids);
    // only a running panel is restarted: with none, "xfce4-panel -r" becomes the panel itself and never returns
    let running = !shell::output("pgrep", &["-u", &unsafe { libc::getuid() }.to_string(), "-x", C]).is_empty();
    if !running || !shell::quiet(C, &["-r"]) { println!("(the panel starts with these settings when it next starts)"); }
    println!("taskbar built: {}", ids.join(" "));
}

#[cfg(test)]
mod tests {
    #[test]
    fn clock_follows_the_region() {
        use super::clock_formats as f;
        assert_eq!(f("%m/%d/%Y\n", "%r\n"), ("%m/%d/%Y".into(), "%-I:%M %p")); // en_US: 12/21/2026, 2:05 PM
        assert_eq!(f("%d.%m.%Y", "%T"), ("%d.%m.%Y".into(), "%H:%M")); // ro_RO, de_DE: 21.12.2026, 14:05
        assert_eq!(f("%d/%m/%y", "%T"), ("%d/%m/%Y".into(), "%H:%M")); // en_GB: 21/12/2026, not 21/12/26
        assert_eq!(f("", ""), ("%x".into(), "%H:%M")); // no locale command
    }
    #[test]
    fn tray_lists_survive_a_rebuild() {
        let listing = "/plugins/plugin-20   separator\n/plugins/plugin-31   systray\n/plugins/plugin-31/icon-size   24\n";
        let read = |p: &str| match p {
            "/plugins/plugin-31/hidden-items" => "Value is an array with 2 items:\n\nblueman\nClaude_status_icon_1\n".to_string(),
            "/plugins/plugin-31/known-legacy-items" => "Value is an array with 1 items:\n\nWi-Fi network connection “Home” (70%)\n".to_string(),
            _ => "Property \"x\" does not exist on channel \"xfce4-panel\".\n".to_string(),
        };
        let kept = super::tray_lists(listing, read);
        assert_eq!(kept, vec![("hidden-items", vec!["blueman".to_string(), "Claude_status_icon_1".into()]),
                              ("known-legacy-items", vec!["Wi-Fi network connection “Home” (70%)".to_string()])]);
        assert!(super::tray_lists("/plugins/plugin-20   separator\n", read).is_empty()); // no tray yet: defaults
    }

    #[test]
    fn pins_survive_a_rebuild() {
        assert_eq!(super::kept_pins("[user]\npinned=thunar;steam;\niconSize=30\n").as_deref(), Some("thunar;steam;"));
        assert_eq!(super::kept_pins("[user]\npinned=\n").as_deref(), Some("")); // all unpinned stays all unpinned
        assert_eq!(super::kept_pins(""), None);                                  // new taskbar: the defaults
    }
}
