//! Sends a command to the running win11-quick-settings app, e.g. "win11 --snap left". This reaches it over D-Bus in a
//! few milliseconds; starting the app's own command-line client takes longer, which shows on keyboard shortcuts.
//! If the app is not running, start it with the command instead. If it is running but does not answer within 6 seconds
//! (stuck), restart it. The app gives its own sound/settings commands up to 4 s, so a slow sound server is not "stuck".
#[path = "../shell.rs"] mod shell;
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::time::Duration;

pub const APP_PATTERN: &str = "^[^ ]*/win11-quick-settings( |$)";

/// The arguments as a GVariant string array.
fn variant(args: &[String]) -> String {
    let items: Vec<String> = args.iter().map(|a| format!("'{}'", a.replace('\\', "\\\\").replace('\'', "\\'"))).collect();
    format!("[<@as [{}]>]", items.join(", "))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if shell::quiet("gdbus", &["call", "--session", "--timeout", "6", "--dest", "local.xfce.Win11QuickSettings",
                                "--object-path", "/local/xfce/Win11QuickSettings", "--method", "org.gtk.Actions.Activate",
                                "run", &variant(&args), "{}"]) {
        return;
    }
    // no answer: if an instance has been running for more than 15 s, it is stuck
    for pid in shell::pgrep(APP_PATTERN) {
        let age: u64 = shell::output("ps", &["-o", "etimes=", "-p", &pid.to_string()]).trim().parse().unwrap_or(0);
        if age > 15 {
            unsafe { libc::kill(pid as i32, libc::SIGTERM) };
            std::thread::sleep(Duration::from_millis(500));
            unsafe { libc::kill(pid as i32, libc::SIGKILL) };
        }
    }
    // a new copy started while the old one still holds the D-Bus name would hand the command to it and wait forever,
    // so wait (up to 3 s) until the name is free
    for _ in 0..30 {
        let owned = shell::output("gdbus", &["call", "--session", "--timeout", "1", "--dest", "org.freedesktop.DBus",
            "--object-path", "/org/freedesktop/DBus", "--method", "org.freedesktop.DBus.NameHasOwner", "local.xfce.Win11QuickSettings"]);
        if !owned.contains("true") { break; }
        std::thread::sleep(Duration::from_millis(100));
    }
    let e = Command::new(shell::home().join(".local/bin/win11-quick-settings")).args(&args).exec();
    shell::die(&format!("win11: {e}"), 1);
}

#[cfg(test)]
mod tests {
    #[test]
    fn variant() {
        assert_eq!(super::variant(&["--snap".into(), "left".into()]), "[<@as ['--snap', 'left']>]");
        assert_eq!(super::variant(&[]), "[<@as []>]");
        assert_eq!(super::variant(&["it's".into()]), r"[<@as ['it\'s']>]");
    }
}
