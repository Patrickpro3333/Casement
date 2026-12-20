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
    launcher(&pdir, 22, "win11-search.desktop", "Search", &format!("{h}/.local/bin/win11 --start"), "system-search-symbolic");
    launcher(&pdir, 31, "win11-taskview.desktop", "Task View", &format!("{h}/.local/bin/win11 --taskview"),
             &format!("{h}/.local/share/icons/win11-taskview.svg"));

    let browser = shell::output("xdg-settings", &["get", "default-web-browser"]);
    let browser = browser.trim().trim_end_matches(".desktop");
    if docklike {
        q("/plugins/plugin-23", "string", "docklike");
        let pinned = if browser.is_empty() { String::new() } else { format!("{browser};") };
        write(&pdir.join("docklike-23.rc"), &format!("[user]\npinned=thunar;{pinned}xfce4-terminal;\nindicatorStyle=5\n\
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
    // tray: Bluetooth's icon goes behind the ^ overflow arrow, like Windows 11
    q("/plugins/plugin-25", "string", "systray");
    q("/plugins/plugin-25/icon-size", "int", "24");
    q("/plugins/plugin-25/single-row", "bool", "true");
    q("/plugins/plugin-25/square-icons", "bool", "false");
    arr("/plugins/plugin-25/hidden-items", "string", &["blueman"]);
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
        // until win11-quick-settings draws the button: show nothing (not the plugin's "(genmon)XXX")
        if fs::metadata(&genmon).map_or(0, |m| m.len()) == 0 { write(&genmon, "<txt></txt>\n"); }
        ids.push("33");
    }
    q("/plugins/plugin-27", "string", "clock");
    q("/plugins/plugin-27/mode", "uint", "2");
    q("/plugins/plugin-27/digital-layout", "uint", "1");
    q("/plugins/plugin-27/digital-time-format", "string", "%H:%M");
    q("/plugins/plugin-27/digital-date-format", "string", "%d.%m.%Y");
    q("/plugins/plugin-27/tooltip-format", "string", "%A, %d %B %Y");
    q("/plugins/plugin-27/digital-time-font", "string", "Selawik 11");
    q("/plugins/plugin-27/digital-date-font", "string", "Selawik 11");
    // Windows 11 has no icon here: a thin strip that says "Show desktop" on hover. A launcher is always panel-sized
    // and the panel's own plugin says more, so this is an image-only genmon (a blank 6px-wide picture) with a click command.
    // blank 6x28 picture, the strip's width
    const BLANK: &[u8] = &[137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82,0,0,0,6,0,0,0,28,8,6,0,0,0,66,129,206,181,0,0,0,15,73,68,65,84,40,207,99,96,24,5,163,96,104,2,0,2,188,0,1,109,146,29,116,0,0,0,0,73,69,78,68,174,66,96,130];
    let strip = home.join(".cache/win11-showdesktop.png");
    let _ = fs::write(&strip, BLANK);
    q("/plugins/plugin-30", "string", "genmon");
    q("/plugins/plugin-30/command", "string",
      &format!("sh -c \"echo '<img>{}</img><click>{h}/.local/bin/win11 --show-desktop</click><tool>Show desktop</tool>'\"", strip.display()));
    q("/plugins/plugin-30/text", "string", "");
    q("/plugins/plugin-30/update-period", "int", "3600000");
    q("/plugins/plugin-30/use-label", "bool", "false");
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
