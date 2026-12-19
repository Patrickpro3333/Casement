//! Windows 11-style login screen (lightdm-webkit2-greeter + the "win11" theme).
//!   sudo win11-login install   copy the theme and select it in the greeter's config
//!   sudo win11-login rollback  put back the login page from before the last install
//!   sudo win11-login enable    use it as the login screen, from the next sign-out on
//!   sudo win11-login disable   go back to the standard GTK login screen
//!   sudo win11-login fast-boot [N]  show the boot menu for N seconds (default 1) instead of 5
//!   sudo win11-login boot-splash    Windows-style boot screen (maker logo + spinner, no end animation)
//!   sudo win11-login seamless       keep the "Welcome" screen up until the desktop draws, instead of black
//!
//! LightDM reads lightdm.conf only when it starts, so changing greeter-session alone shows the old login screen until a
//! restart. But it looks up the greeter's .desktop file each time it shows a login screen, searching lightdm/greeters
//! before xgreeters, so "enable" also puts a launcher named like the old greeter there that starts the new one.
#[path = "../shell.rs"] mod shell;
use shell::{die, ok, replace_lines, show_lines};
use std::fs;
use std::path::Path;

const DST: &str = "/usr/share/lightdm-webkit/themes/win11";
const WK: &str = "/etc/lightdm/lightdm-webkit2-greeter.conf";
const LD: &str = "/etc/lightdm/lightdm.conf";
const OVERRIDE: &str = "/usr/share/lightdm/greeters/lightdm-gtk-greeter.desktop";

/// A line that sets `key` (optionally indented, spaces before "=" or ":").
fn sets(key: &'static str, indent: bool) -> impl Fn(&str) -> bool {
    move |l: &str| {
        let l = if indent { l.trim_start() } else { l };
        l.strip_prefix(key).is_some_and(|r| r.trim_start().starts_with(['=', ':']))
    }
}

fn check<T>(r: std::io::Result<T>, what: &str) -> T { r.unwrap_or_else(|e| die(&format!("{what}: {e}"), 1)) }

/// Adds `line` after the first line that `after` matches.
fn insert_after(path: &str, after: impl Fn(&str) -> bool, line: &str) -> std::io::Result<()> {
    let text = fs::read_to_string(path)?;
    let mut out = String::new();
    let mut done = false;
    for l in text.lines() {
        out += l;
        out.push('\n');
        if !done && after(l) { out += line; out.push('\n'); done = true; }
    }
    fs::write(path, out)
}

fn keep_original(path: &str) {
    let saved = format!("{path}.before-win11");
    if !Path::new(&saved).exists() { check(ok("cp", &["-a", path, &saved]).then_some(()).ok_or(std::io::Error::other("copy failed")), &saved); }
}

fn main() {
    if !shell::is_root() { die("run it with sudo", 1); }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let user = std::env::var("SUDO_USER").or_else(|_| std::env::var("USER")).unwrap_or_default();
    let home = shell::output("getent", &["passwd", &user]).split(':').nth(5).unwrap_or("").to_string();
    let src = format!("{home}/.local/share/xfce-win11/lightdm-theme/win11"); // run with sudo: your home
    match args.first().map(String::as_str).unwrap_or("") {
        "install" => {
            // copy next to the live page first, then swap, so a failed copy never leaves the login screen without its
            // page; the old one stays as .prev
            let new = format!("{DST}.new");
            let _ = fs::remove_dir_all(&new);
            check(fs::create_dir_all(&new), &new);
            // -L: real files, not the links link.sh made (the greeter can't read your home)
            if !ok("cp", &["-rL", &format!("{src}/."), &format!("{new}/")]) { die("could not copy the theme", 1); }
            let _ = fs::remove_file(format!("{new}/mock.js")); // browser-preview stand-in only
            ok("chmod", &["-R", "a+rX", &new]);
            if Path::new(DST).is_dir() {
                let prev = format!("{DST}.prev");
                let _ = fs::remove_dir_all(&prev);
                check(fs::rename(DST, &prev), &prev);
            }
            check(fs::rename(&new, DST), DST);
            check(replace_lines(WK, sets("webkit_theme", false), "webkit_theme        = win11"), WK);
            // The greeter's "theme error" dialog can cover the login screen and lock you out; the theme catches its own
            // errors and recovers, so turn the dialog off.
            check(replace_lines(WK, sets("detect_theme_errors", false), "detect_theme_errors = false"), WK);
            show_lines(WK, |l| sets("webkit_theme", false)(l) || sets("detect_theme_errors", false)(l));
        }
        "rollback" => {
            let (prev, bad) = (format!("{DST}.prev"), format!("{DST}.bad"));
            if !Path::new(&prev).is_dir() { die("no earlier login page to go back to", 1); }
            let _ = fs::remove_dir_all(&bad);
            check(fs::rename(DST, &bad).and_then(|_| fs::rename(&prev, DST)), DST);
            println!("restored the previous login page (the newer one is in {bad})");
        }
        "enable" => {
            keep_original(LD);
            check(replace_lines(LD, sets("greeter-session", false), "greeter-session=lightdm-webkit2-greeter"), LD);
            show_lines(LD, sets("greeter-session", false));
            check(fs::create_dir_all(Path::new(OVERRIDE).parent().unwrap()), OVERRIDE);
            check(fs::write(OVERRIDE, "[Desktop Entry]\nName=Windows 11-style login screen\n\
                Comment=Added by win11-login so the running LightDM uses it without a restart\n\
                Exec=lightdm-webkit2-greeter\nType=Application\n"), OVERRIDE);
            ok("chmod", &["644", OVERRIDE]);
            println!("added {OVERRIDE}");
        }
        "disable" => {
            check(replace_lines(LD, sets("greeter-session", false), "greeter-session=lightdm-gtk-greeter"), LD);
            show_lines(LD, sets("greeter-session", false));
            let _ = fs::remove_file(OVERRIDE);
            let dir = Path::new(OVERRIDE).parent().unwrap();
            if fs::remove_dir(dir).is_ok() { let _ = fs::remove_dir(dir.parent().unwrap()); } // only when empty
        }
        "fast-boot" => {
            // Limine's menu wait; 1 s still leaves time to press a key and pick a snapshot
            let secs = args.get(1).map_or("1", String::as_str);
            if secs.parse::<u32>().is_err() { die("fast-boot takes a number of seconds", 2); }
            let conf = "/boot/limine.conf";
            if !Path::new(conf).is_file() { die(&format!("no {conf}"), 1); }
            let saved = format!("{conf}.before-win11"); // /boot is FAT: plain copy
            if !Path::new(&saved).exists() { check(fs::copy(conf, &saved), &saved); }
            let text = check(fs::read_to_string(conf), conf);
            if text.lines().any(sets("timeout", true)) {
                let out: String = text.lines().map(|l| if sets("timeout", true)(l) {
                    let indent = &l[..l.len() - l.trim_start().len()];
                    let colon = l.find(':').unwrap();
                    let gap = &l[colon + 1..][..l[colon + 1..].len() - l[colon + 1..].trim_start().len()];
                    format!("{indent}timeout:{gap}{secs}\n")
                } else { format!("{l}\n") }).collect();
                check(fs::write(conf, out), conf);
            } else {
                check(fs::write(conf, format!("timeout: {secs}\n{text}")), conf);
            }
            show_lines(conf, sets("timeout", true));
        }
        "boot-splash" => {
            // CachyOS's animated splash plays a ~3 s end animation that the login screen waits for; the bgrt theme
            // (firmware logo + spinner, like Windows) has none.
            if !ok("plymouth-set-default-theme", &["-R", "bgrt"]) { std::process::exit(1); }
            ok("plymouth-set-default-theme", &[]);
        }
        "seamless" => {
            // X normally paints its screen black when the login screen closes; with "-background none" it leaves the
            // last picture (Welcome) until the desktop draws over it. LightDM reads this at its next start (a restart).
            keep_original(LD);
            let line = "xserver-command=X -background none";
            if check(fs::read_to_string(LD), LD).lines().any(sets("xserver-command", false)) {
                check(replace_lines(LD, sets("xserver-command", false), line), LD);
            } else {
                check(insert_after(LD, sets("greeter-session", false), line), LD);
            }
            show_lines(LD, |l| sets("greeter-session", false)(l) || sets("xserver-command", false)(l));
        }
        _ => die("usage: sudo win11-login install|rollback|enable|disable|fast-boot [N]|boot-splash|seamless", 2),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn matching() {
        let t = super::sets("timeout", true);
        assert!(t("  timeout: 5") && t("timeout:3") && !t("timeouts: 1") && !t("# timeout: 1"));
        let g = super::sets("greeter-session", false);
        assert!(g("greeter-session=x") && g("greeter-session = x") && !g("#greeter-session=x") && !g(" greeter-session=x"));
    }
}
