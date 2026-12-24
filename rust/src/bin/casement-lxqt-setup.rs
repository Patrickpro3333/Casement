//! Casement inside LXQt (e.g. Lubuntu): LXQt keeps its session, apps and desktop; Casement brings its own taskbar
//! (xfce4-panel instead of lxqt-panel), window manager (xfwm4), shortcuts and look. Writes only files, so it can run
//! before you sign in; the change shows from the next sign-in to LXQt. casement-setup does the XFCE-side settings.
//!   casement-lxqt-setup           apply (the first time, everything it changes is backed up)
//!   casement-lxqt-setup --undo    put the backed-up files back
//! Backups: ~/.config/casement-lxqt-backup.tar.gz.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

// everything this changes, relative to ~/.config; MADE is created here and removed by --undo
const FILES: [&str; 9] = ["lxqt/session.conf", "lxqt/lxqt.conf", "lxqt/globalkeyshortcuts.conf",
                          "pcmanfm-qt/lxqt/settings.conf", "gtk-3.0/settings.ini", "autostart/lxqt-panel.desktop",
                          "autostart/lxqt-clip-autostart.desktop", "autostart/lxqt-qlipper-autostart.desktop",
                          "autostart/nm-tray-autostart.desktop"];
/// LXQt programs switched off inside LXQt (autostart name, fallback Name and Exec): its panel, and its clipboard
/// manager, which adds a second clipboard icon to the tray (Casement has its own history, Win+V): lxqt-clip on
/// LXQt 2, Qlipper on LXQt 1 (Ubuntu 24.04). Lubuntu's nm-tray too: a second network icon next to nm-applet's.
const SWITCHED_OFF: [(&str, &str); 4] = [("lxqt-panel", "LXQt Panel\nExec=lxqt-panel"), ("lxqt-clip-autostart", "lxqt-clip\nExec=lxqt-clip"),
                                         ("lxqt-qlipper-autostart", "Qlipper\nExec=qlipper"), ("nm-tray-autostart", "nm-tray\nExec=nm-tray")];
const MADE: [&str; 1] = ["autostart/casement-taskbar.desktop"];
const ACCENT: &str = "#4cc2ff"; // Windows 11 dark-mode accent

// Casement's shortcuts, in LXQt's naming (modifiers in its order: Shift, Control, Alt, Meta = the Windows key): what
// win11 is asked for, or another program
const SHORTCUTS: [(&str, &str); 30] = [
    ("Super_L", "--start"), ("Meta+S", "--search"), ("Alt+F1", "--start"), ("Alt+Tab", "--alttab"),
    ("Shift+Alt+Tab", "--alttab --reverse"), ("Meta+Tab", "--taskview"), ("Meta+A", "--toggle"),
    ("Meta+V", "--clipboard"), ("Meta+X", "--quicklink"), ("Meta+Left", "--snap left"),
    ("Meta+Right", "--snap right"), ("Meta+Up", "--snap up"), ("Meta+Down", "--snap down"),
    ("Meta+M", "--minimize-all"), ("Shift+Meta+M", "--restore-all"), ("Meta+Home", "--minimize-others"),
    ("Control+Meta+D", "--new-desktop"), ("Control+Meta+F4", "--close-desktop"), ("Shift+Meta+S", "--snip"),
    ("Print", "--snip"), ("Meta+Print", "--screenshot"), ("Control+Alt+Delete", "--logout"),
    ("XF86AudioRaiseVolume", "--volume up"), ("XF86AudioLowerVolume", "--volume down"),
    ("XF86AudioMute", "--volume mute"), ("XF86AudioMicMute", "--mic-mute"),
    ("Meta+E", "pcmanfm-qt"), ("Meta+I", "lxqt-config"), ("Meta+L", "lxqt-leave --lockscreen"), ("Meta+R", "lxqt-runner")];

/// An INI file as Qt writes it: sections in order, keys keep their case; a repeated key or section merges.
#[derive(Default)]
struct Ini(Vec<(String, Vec<(String, String)>)>);

impl Ini {
    fn parse(text: &str, into: &mut Ini) {
        let mut cur: Option<usize> = None;
        for line in text.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') || l.starts_with(';') { continue; }
            if l.starts_with('[') && l.ends_with(']') {
                let name = &l[1..l.len() - 1];
                cur = Some(into.section(name));
            } else if let (Some(i), Some(eq)) = (cur, l.find(['=', ':'])) {
                let (k, v) = (l[..eq].trim(), l[eq + 1..].trim());
                into.set_at(i, k, v);
            }
        }
    }
    fn read(path: &Path) -> Ini { let mut c = Ini::default(); c.read_more(path); c }
    fn read_more(&mut self, path: &Path) { if let Ok(t) = fs::read_to_string(path) { Ini::parse(&t, self); } }
    fn section(&mut self, name: &str) -> usize {
        self.0.iter().position(|(n, _)| n == name).unwrap_or_else(|| { self.0.push((name.into(), vec![])); self.0.len() - 1 })
    }
    fn set_at(&mut self, i: usize, k: &str, v: &str) {
        let kv = &mut self.0[i].1;
        match kv.iter_mut().find(|(key, _)| key == k) { Some(e) => e.1 = v.into(), None => kv.push((k.into(), v.into())) }
    }
    fn put(&mut self, section: &str, values: &[(&str, &str)]) {
        let i = self.section(section);
        for (k, v) in values { self.set_at(i, k, v); }
    }
    fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.0.iter().find(|(n, _)| n == section)?.1.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
    fn text(&self) -> String {
        self.0.iter().map(|(n, kv)| format!("[{n}]\n{}\n", kv.iter().map(|(k, v)| format!("{k}={v}\n")).collect::<String>())).collect()
    }
    fn save(&self, path: &Path) -> std::io::Result<()> {
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, self.text())?;
        fs::rename(tmp, path)
    }
}

/// LXQt's defaults; Ubuntu keeps some in a folder of the same name.
fn system_file(name: &str) -> Option<PathBuf> {
    for d in ["/usr/share", "/etc/xdg"] {
        let mut p = Path::new(d).join(name);
        if p.is_dir() { p = p.join(Path::new(name).file_name()?); }
        if p.is_file() { return Some(p); }
    }
    None
}

/// Like `ini`, but from LXQt's defaults when there is no file of ours yet.
fn ini_or_default(p: &Path, name: &str) -> Ini {
    let mut c = Ini::read(p);
    if c.0.is_empty() { if let Some(s) = system_file(name) { c.read_more(&s); } }
    c
}

/// Casement's shortcuts merged into LXQt's list: its entries on Casement's keys off, ours from an earlier run replaced.
fn shortcuts(c: &mut Ini, win11: &str, bin: &str) {
    let ours = |c: &Ini, s: &str| c.get(s, "Exec").unwrap_or("").starts_with(bin)
        || c.get(s, "Comment").unwrap_or("").starts_with("Casement ");
    let keys: Vec<&str> = SHORTCUTS.iter().map(|(k, _)| *k).collect();
    let names: Vec<String> = c.0.iter().map(|(n, _)| n.clone()).collect();
    for s in &names {
        let key = s.rsplit_once('.').map_or(s.as_str(), |(k, _)| k).replace("%2B", "+");
        if keys.contains(&key.as_str()) && !ours(c, s) { c.put(s, &[("Enabled", "false")]); }
    }
    for s in names.iter().filter(|s| ours(c, s)).collect::<Vec<_>>() { c.0.retain(|(n, _)| n != s); }
    let n = 1 + c.0.iter().filter_map(|(s, _)| s.rsplit_once('.')?.1.parse::<u64>().ok()).max().unwrap_or(0);
    for (i, (key, args)) in SHORTCUTS.iter().enumerate() {
        let exec = args.starts_with("--").then_some(win11).into_iter().chain(args.split(' ')).collect::<Vec<_>>().join(", ");
        c.put(&format!("{}.{}", key.replace('+', "%2B"), n + i as u64),
              &[("Comment", &format!("Casement {args}")), ("Enabled", "true"), ("Exec", &exec)]);
    }
}

fn undo(cfg: &Path, backup: &Path) -> std::io::Result<()> {
    if !backup.exists() { println!("No Casement LXQt backup: nothing to put back."); return Ok(()); }
    for rel in FILES.iter().chain(&MADE) { let _ = fs::remove_file(cfg.join(rel)); } // files that didn't exist before: gone
    let empty = fs::metadata(backup).map_or(false, |m| m.len() == 0);
    if !empty && !Command::new("tar").arg("-xzf").arg(backup).arg("-C").arg(cfg).status()?.success() {
        return Err(std::io::Error::other("could not unpack the backup"));
    }
    // pcmanfm-qt reads the system's settings (Lubuntu's wallpaper) only while its profile folder doesn't exist: with no
    // settings from before Casement, the folder Casement made goes too (with its recent files), or the desktop is black
    let pcm = cfg.join("pcmanfm-qt/lxqt");
    if !pcm.join("settings.conf").exists() {
        let _ = fs::remove_dir_all(&pcm);
        let _ = fs::remove_dir(cfg.join("pcmanfm-qt")); // only if empty
    }
    fs::remove_file(backup)?;
    println!("LXQt settings from before Casement are back (from the next sign-in).");
    Ok(())
}

fn apply(home: &Path, cfg: &Path, backup: &Path) -> std::io::Result<()> {
    let bin = home.join(".local/bin");
    let wall = home.join(".local/share/xfce-win11/lightdm-theme/win11/bg.png");
    if !backup.exists() {
        let have: Vec<&str> = FILES.iter().copied().filter(|r| cfg.join(r).exists()).collect();
        if have.is_empty() { // tar refuses an empty archive; an empty file says "there was nothing before"
            fs::write(backup, b"")?;
        } else if !Command::new("tar").arg("-czf").arg(backup).arg("-C").arg(cfg).args(&have).status()?.success() {
            return Err(std::io::Error::other("could not back up the LXQt settings"));
        }
    }

    // window manager and cursor
    let p = cfg.join("lxqt/session.conf");
    let mut c = ini_or_default(&p, "lxqt/session.conf");
    c.put("General", &[("window_manager", "xfwm4")]);
    c.put("Mouse", &[("cursor_theme", "We10XOS-cursors"), ("cursor_size", "30")]);
    c.save(&p)?;

    // LXQt's own apps: Win11 icons, Selawik, and a dark palette with the Windows accent; the theme is for its Run box
    let p = cfg.join("lxqt/lxqt.conf");
    let mut c = Ini::read(&p);
    c.put("General", &[("icon_theme", "Casement-Fluent"), ("theme", "dark")]);
    c.put("Qt", &[("style", "Fusion"), ("font", "\"Selawik,10,-1,5,50,0,0,0,0,0\"")]);
    c.put("Palette", &[("window_color", "#202020"), ("base_color", "#2b2b2b"), ("text_color", "#ffffff"),
        ("window_text_color", "#ffffff"), ("highlight_color", ACCENT), ("highlighted_text_color", "#000000"),
        ("link_color", ACCENT), ("link_visited_color", "#c5a3ff")]);
    c.save(&p)?;

    // GTK apps (no XFCE settings service runs inside LXQt)
    let p = cfg.join("gtk-3.0/settings.ini");
    let mut c = Ini::read(&p);
    c.put("Settings", &[("gtk-theme-name", "Fluent-round-Dark"), ("gtk-icon-theme-name", "Casement-Fluent"),
        ("gtk-font-name", "Selawik 10"), ("gtk-cursor-theme-name", "We10XOS-cursors"), ("gtk-cursor-theme-size", "30"),
        ("gtk-application-prefer-dark-theme", "1"), ("gtk-decoration-layout", "icon,menu:minimize,maximize,close")]);
    c.save(&p)?;

    // wallpaper on LXQt's desktop
    let p = cfg.join("pcmanfm-qt/lxqt/settings.conf");
    let mut c = ini_or_default(&p, "pcmanfm-qt/lxqt/settings.conf");
    c.put("Desktop", &[("Wallpaper", &wall.to_string_lossy()), ("WallpaperMode", "zoom")]);
    c.save(&p)?;

    // shortcuts: LXQt's list (from its defaults the first time) with Casement's
    let p = cfg.join("lxqt/globalkeyshortcuts.conf");
    let mut c = ini_or_default(&p, "lxqt/globalkeyshortcuts.conf");
    shortcuts(&mut c, &bin.join("win11").to_string_lossy(), &bin.to_string_lossy());
    c.save(&p)?;

    // taskbar: LXQt's panel off, Casement's on (inside LXQt only); its clipboard manager and nm-tray off too (SWITCHED_OFF)
    fs::create_dir_all(cfg.join("autostart"))?;
    for (name, fallback) in SWITCHED_OFF {
        let text = fs::read_to_string(format!("/etc/xdg/autostart/{name}.desktop"))
            .unwrap_or_else(|_| format!("[Desktop Entry]\nType=Application\nName={fallback}\n"));
        fs::write(cfg.join(format!("autostart/{name}.desktop")), text.trim_end_matches('\n').replace("\nHidden=true", "") + "\nHidden=true\n")?;
    }
    fs::write(cfg.join("autostart/casement-taskbar.desktop"),
              "[Desktop Entry]\nType=Application\nName=Casement taskbar\nExec=xfce4-panel\nOnlyShowIn=LXQt;\n")?;
    println!("LXQt set up for Casement: sign out and back in to LXQt.");
    Ok(())
}

fn main() {
    let home = PathBuf::from(std::env::var_os("HOME").expect("HOME is not set"));
    let cfg = home.join(".config");
    let backup = cfg.join("casement-lxqt-backup.tar.gz");
    let undoing = std::env::args().skip(1).eq(["--undo"]);
    let r = if undoing { undo(&cfg, &backup) } else { apply(&home, &cfg, &backup) };
    if let Err(e) = r { eprintln!("casement-lxqt-setup: {e}"); std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    #[test]
    fn uninstall_restores_what_is_switched_off() {
        for (name, _) in super::SWITCHED_OFF {
            assert!(super::FILES.contains(&format!("autostart/{name}.desktop").as_str()), "{name} is not backed up");
        }
    }

    use super::*;
    #[test]
    fn undo_leaves_no_empty_desktop_profile() {
        let cfg = std::env::temp_dir().join(format!("casement-undo-test-{}", std::process::id()));
        let pcm = cfg.join("pcmanfm-qt/lxqt");
        for had_settings in [false, true] {
            let _ = fs::remove_dir_all(&cfg);
            fs::create_dir_all(&pcm).unwrap();
            let backup = cfg.join("backup.tar.gz");
            if had_settings {
                fs::write(pcm.join("settings.conf"), "[Desktop]\nWallpaper=mine.png\n").unwrap();
                assert!(Command::new("tar").arg("-czf").arg(&backup).arg("-C").arg(&cfg).arg("pcmanfm-qt/lxqt/settings.conf").status().unwrap().success());
            } else {
                fs::write(&backup, b"").unwrap(); // nothing of these existed before Casement
            }
            fs::write(pcm.join("settings.conf"), "[Desktop]\nWallpaper=casement.png\n").unwrap();
            fs::write(pcm.join("recent-files.conf"), "").unwrap();
            undo(&cfg, &backup).unwrap();
            if had_settings {
                assert!(fs::read_to_string(pcm.join("settings.conf")).unwrap().contains("mine.png"));
            } else {
                assert!(!cfg.join("pcmanfm-qt").exists(), "the system's settings would be ignored");
            }
        }
        fs::remove_dir_all(&cfg).unwrap();
    }

    #[test]
    fn ini_round_trip_and_shortcuts() {
        let mut c = Ini::default();
        Ini::parse("[General]\nwindow_manager = openbox\n[Meta%2BA.3]\nExec=lxqt-runner\nEnabled=true\n\
                    [Meta%2BV.12]\nExec=/home/u/.local/bin/win11, --clipboard\n[Control%2BAlt%2BT.4]\nExec=qterminal\n", &mut c);
        c.put("General", &[("window_manager", "xfwm4")]);
        assert_eq!(c.get("General", "window_manager"), Some("xfwm4"));
        shortcuts(&mut c, "/home/u/.local/bin/win11", "/home/u/.local/bin");
        assert_eq!(c.get("Meta%2BA.3", "Enabled"), Some("false"));        // LXQt's own on our key: off
        assert_eq!(c.get("Control%2BAlt%2BT.4", "Enabled"), None);        // others untouched
        shortcuts(&mut c, "/home/u/.local/bin/win11", "/home/u/.local/bin");
        assert_eq!(c.0.iter().filter(|(_, kv)| kv.iter().any(|(k, _)| k == "Exec")).count(), 2 + 30); // ours replaced, not doubled
        assert_eq!(c.get("Shift%2BAlt%2BTab.9", "Exec"), Some("/home/u/.local/bin/win11, --alttab, --reverse"));
        assert_eq!(c.get("Meta%2BL.33", "Exec"), Some("lxqt-leave, --lockscreen"));
        assert!(c.text().starts_with("[General]\nwindow_manager=xfwm4\n\n"));
    }
}
