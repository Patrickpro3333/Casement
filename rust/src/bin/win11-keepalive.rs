//! Started at login instead of win11-quick-settings itself: keeps one copy of the app running, so the Start menu,
//! Alt+Tab and the tray icons come back on their own if it ever crashes. If it keeps crashing right after starting, it
//! stops trying after 5 times in a row. It ends with its login session, so after a sign-out it never starts the app
//! again from the old session.
#[path = "../shell.rs"] mod shell;
use std::fs::OpenOptions;
use std::io::{Seek, SeekFrom, Read, Write};
use std::process::Command;
use std::time::{Duration, Instant};

/// Keeps the log under 2 MB: its last 500 kB stay.
fn trim(log: &std::path::Path) {
    let Ok(mut f) = std::fs::File::open(log) else { return };
    if f.metadata().map_or(0, |m| m.len()) <= 2_000_000 { return; }
    let mut tail = vec![];
    if f.seek(SeekFrom::End(-500_000)).is_ok() && f.read_to_end(&mut tail).is_ok() {
        let tmp = log.with_extension("log.tmp");
        if std::fs::write(&tmp, &tail).is_ok() { let _ = std::fs::rename(tmp, log); }
    }
}

/// How the app ended, for the log. A crash has no exit code: name its signal (11 = segfault), so a crash isn't
/// logged as "exited with 1" (which hid the Exec-less-launcher crash).
fn how(status: Option<std::process::ExitStatus>) -> String {
    use std::os::unix::process::ExitStatusExt;
    match status {
        Some(s) => match s.signal() {
            None => format!("exited with {}", s.code().unwrap_or(1)),
            Some(sig @ (1 | 2 | 9 | 15)) => format!("was stopped (signal {sig})"), // hang-up, Ctrl+C, kill, terminate
            Some(sig) => format!("crashed (signal {sig})"),
        },
        None => "couldn't be started".into(),
    }
}

fn main() {
    let home = shell::home();
    let app = home.join(".local/bin/win11-quick-settings");
    let log = home.join(".cache/win11-quick-settings.log");
    let mut fails = 0;
    while shell::session_alive() {
        if !shell::pgrep("^[^ ]*/win11-quick-settings( |$)").is_empty() { // started by someone else (e.g. win11)
            std::thread::sleep(Duration::from_secs(5));
            continue;
        }
        let start = Instant::now();
        let out = OpenOptions::new().create(true).append(true).open(&log);
        let mut cmd = Command::new(&app);
        if let Ok(f) = out { if let Ok(f2) = f.try_clone() { cmd.stdout(f).stderr(f2); } }
        let status = cmd.status().ok();
        let code = status.and_then(|s| s.code()).unwrap_or(1);
        if !shell::session_alive() { return; } // signed out: the app ended with the session
        if code != 0 {
            if let Ok(mut f) = OpenOptions::new().append(true).open(&log) {
                let when = shell::output("date", &["-Is"]);
                let _ = writeln!(f, "{} win11-quick-settings {}; restarting", when.trim(), how(status));
            }
        }
        trim(&log);
        if code != 0 && start.elapsed() < Duration::from_secs(30) {
            fails += 1;
            if fails >= 5 { std::process::exit(1); }
        } else {
            fails = 0;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt;
    use std::process::ExitStatus;
    #[test]
    fn crashes_are_named() {
        assert_eq!(super::how(Some(ExitStatus::from_raw(11))), "crashed (signal 11)"); // killed by SIGSEGV
        assert_eq!(super::how(Some(ExitStatus::from_raw(1 << 8))), "exited with 1");
        assert_eq!(super::how(Some(ExitStatus::from_raw(15))), "was stopped (signal 15)"); // killed with SIGTERM
        assert_eq!(super::how(None), "couldn't be started");
    }
}
