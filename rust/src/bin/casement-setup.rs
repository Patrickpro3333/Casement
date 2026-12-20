//! Applies Casement's look and shortcuts to XFCE: theme, icons, cursor, font, window style, the Windows 11 taskbar,
//! keyboard shortcuts (Win key, Alt+Tab, Win+V, Win+arrows ...) and the wallpaper.
//!   casement-setup              apply now (in an XFCE session)
//!   casement-setup --first-run  the same, run once at the first Casement sign-in; then removes its start-up entry
//! The first time, the XFCE settings from before are kept in ~/.config/xfce4-before-casement.tar.gz
//! (the installer's --uninstall puts them back).
#[path = "../shell.rs"] mod shell;
use std::process::Command;

fn set(channel: &str, prop: &str, ty: &str, value: &str) {
    if !shell::ok("xfconf-query", &["-c", channel, "-p", prop, "-n", "-t", ty, "-s", value]) {
        shell::die(&format!("casement-setup: could not set {channel} {prop}"), 1);
    }
}

/// XFCE's defaults as (property, type, value) for its custom list, from `xfconf-query -l -v` output.
fn defaults(listing: &str, part: &str) -> Vec<(String, &'static str, String)> {
    listing.lines().filter_map(|l| {
        let (prop, value) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
        let rest = prop.strip_prefix(&format!("/{part}/default/"))?;
        let ty = if prop.ends_with("/startup-notify") { "bool" } else { "string" };
        Some((format!("/{part}/custom/{rest}"), ty, value.trim().to_string()))
    }).collect()
}

fn main() {
    let home = shell::home();
    let bin = home.join(".local/bin");
    let bin = bin.to_string_lossy();
    let backup = home.join(".config/xfce4-before-casement.tar.gz");
    if !backup.exists() && home.join(".config/xfce4").is_dir() {
        let saved = Command::new("tar").arg("-czf").arg(&backup).arg("-C").arg(home.join(".config")).arg("xfce4").status();
        if !saved.is_ok_and(|s| s.success()) { shell::die("casement-setup: could not back up ~/.config/xfce4", 1); }
    }

    // look: Fluent dark, Win11 icons, We10XOS cursor (it has 24, 30, 36 and 48 px), Selawik
    for (p, t, v) in [("/Net/ThemeName", "string", "Fluent-round-Dark"), ("/Net/IconThemeName", "string", "Casement-Fluent"),
                      ("/Gtk/CursorThemeName", "string", "We10XOS-cursors"), ("/Gtk/CursorThemeSize", "int", "30"),
                      ("/Gtk/FontName", "string", "Selawik 10"), ("/Gtk/DecorationLayout", "string", "icon,menu:minimize,maximize,close"),
                      ("/Xft/HintStyle", "string", "hintslight"), ("/Xft/RGBA", "string", "rgb")] {
        set("xsettings", p, t, v);
    }
    // windows: Fluent frames, app icon and title on the left, Windows button order, shadows on menus, compositing on
    for (p, t, v) in [("/general/theme", "string", "Fluent-round-Dark"), ("/general/button_layout", "string", "O|HMC"),
                      ("/general/show_app_icon", "bool", "true"), ("/general/title_alignment", "string", "left"),
                      ("/general/title_font", "string", "Selawik Semibold 10"), ("/general/show_dock_shadow", "bool", "false"),
                      ("/general/show_popup_shadow", "bool", "true"), ("/general/use_compositing", "bool", "true")] {
        set("xfwm4", p, t, v);
    }

    // shortcuts: XFCE copies its defaults into the custom lists at the first sign-in, but only into empty ones; do that
    // here first, so the result is the same whether or not XFCE ever ran, and nothing of XFCE's own is lost
    let k = "xfce4-keyboard-shortcuts";
    for part in ["commands", "xfwm4"] {
        if shell::output("xfconf-query", &["-c", k, "-l"]).lines().any(|l| l.starts_with(&format!("/{part}/custom/"))) { continue; }
        for (p, t, v) in defaults(&shell::output("xfconf-query", &["-c", k, "-l", "-v"]), part) { set(k, &p, t, &v); }
        set(k, &format!("/{part}/custom/override"), "bool", "true");
    }
    // Casement's take these keys, so the window manager's own versions let go of them
    for key in ["<Alt>Tab", "<Alt><Shift>Tab", "<Super>Tab", "<Super>Left", "<Super>Right", "<Super>Up", "<Super>Down"] {
        shell::quiet("xfconf-query", &["-c", k, "-p", &format!("/xfwm4/custom/{key}"), "-r"]);
    }
    let win11 = |args: &str| format!("{bin}/win11 {args}");
    for (key, cmd) in [
        ("Super_L", win11("--start")), ("<Super>s", win11("--search")), ("<Super>q", win11("--start")),
        ("<Alt>F1", win11("--start")), ("<Alt>Tab", win11("--alttab")), ("<Alt><Shift>Tab", win11("--alttab --reverse")),
        ("<Super>Tab", win11("--taskview")), ("<Super>a", win11("--toggle")), ("<Super>v", win11("--clipboard")),
        ("<Super>x", win11("--quicklink")), ("<Super>Left", win11("--snap left")), ("<Super>Right", win11("--snap right")),
        ("<Super>Up", win11("--snap up")), ("<Super>Down", win11("--snap down")), ("<Super>m", win11("--minimize-all")),
        ("<Super><Shift>m", win11("--restore-all")), ("<Super>Home", win11("--minimize-others")),
        ("<Primary><Super>d", win11("--new-desktop")), ("<Primary><Super>F4", win11("--close-desktop")),
        ("<Super><Shift>s", win11("--snip")), ("Print", win11("--snip")), ("<Super>Print", win11("--screenshot")),
        ("<Primary><Alt>Delete", win11("--logout")), ("XF86AudioRaiseVolume", win11("--volume up")),
        ("XF86AudioLowerVolume", win11("--volume down")), ("XF86AudioMute", win11("--volume mute")),
        ("XF86AudioMicMute", win11("--mic-mute")), ("<Super>e", "thunar".into()), ("<Super>i", "xfce4-settings-manager".into()),
        ("<Super>l", "xflock4".into()), ("<Super>r", "xfce4-appfinder -c".into()), ("<Super>p", "xfce4-display-settings --minimal".into()),
    ] {
        set(k, &format!("/commands/custom/{key}"), "string", &cmd);
    }

    // the taskbar
    if !Command::new(format!("{bin}/xfce-win11-panel")).status().is_ok_and(|s| s.success()) { std::process::exit(1); }

    // wallpaper on every monitor and workspace XFCE knows, or on each connected screen
    let wall = home.join(".local/share/xfce-win11/lightdm-theme/win11/bg.png");
    let mut keys: Vec<String> = shell::output("xfconf-query", &["-c", "xfce4-desktop", "-l"]).lines()
        .filter(|l| l.ends_with("/last-image")).map(String::from).collect();
    if keys.is_empty() {
        for m in shell::output("xrandr", &["--listactivemonitors"]).lines().skip(1).filter_map(|l| l.split_whitespace().last()) {
            for w in 0..4 { keys.push(format!("/backdrop/screen0/monitor{m}/workspace{w}/last-image")); }
        }
    }
    for key in &keys {
        set("xfce4-desktop", key, "string", &wall.to_string_lossy());
        set("xfce4-desktop", &format!("{}/image-style", key.trim_end_matches("/last-image")), "int", "5");
    }
    if !shell::output("pgrep", &["-u", &unsafe { libc::getuid() }.to_string(), "-x", "xfdesktop"]).is_empty() {
        shell::quiet("xfdesktop", &["--reload"]); // started fresh, it would cover LXQt's desktop
    }

    // inside LXQt: LXQt's side (window manager, panel, shortcuts, look, wallpaper)
    if std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().contains("LXQt")
        && !Command::new(format!("{bin}/casement-lxqt-setup")).status().is_ok_and(|s| s.success())
    {
        std::process::exit(1);
    }
    if std::env::args().nth(1).as_deref() == Some("--first-run") {
        let _ = std::fs::remove_file(home.join(".config/autostart/casement-first-run.desktop"));
    }
    println!("Casement look applied.");
}

#[cfg(test)]
mod tests {
    #[test]
    fn copies_defaults() {
        let listing = "/commands/default/<Alt>F2        xfce4-appfinder --collapsed\n/commands/default/<Alt>F2/startup-notify  true\n\
                       /xfwm4/default/<Alt>Tab  cycle_windows_key\n/commands/custom/override  true\n";
        assert_eq!(super::defaults(listing, "commands"), vec![
            ("/commands/custom/<Alt>F2".to_string(), "string", "xfce4-appfinder --collapsed".to_string()),
            ("/commands/custom/<Alt>F2/startup-notify".to_string(), "bool", "true".to_string())]);
    }
}
