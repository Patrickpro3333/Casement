//! Running other programs, and small file helpers.

use std::process::{Command, Stdio};
use std::time::Duration;

/// A program's output (empty if it fails or takes more than 4 s).
pub fn run(args: &[&str]) -> String {
    let Ok(mut child) = Command::new(args[0]).args(&args[1..])
        .stdout(Stdio::piped()).stderr(Stdio::null()).stdin(Stdio::null()).spawn() else { return String::new() };
    let out = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(mut o) = out { let _ = std::io::Read::read_to_string(&mut o, &mut s); }
        s
    });
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < Duration::from_secs(4) => std::thread::sleep(Duration::from_millis(2)),
            _ => { let _ = child.kill(); let _ = child.wait(); break; }
        }
    }
    reader.join().unwrap_or_default()
}

/// Casement also runs inside LXQt: there, leaving the session and the power settings belong to LXQt.
pub fn lxqt() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_uppercase().contains("LXQT")
}

/// xfwm4, XFCE's window manager, stacks notifications above everything but other notifications, full-screen windows
/// included: there, Casement's popups join that layer (main) and its overlays don't ask for full screen.
pub fn xfce() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_uppercase().contains("XFCE")
}

/// XFCE's session, lock and settings commands as LXQt's, when running inside LXQt; others unchanged. (xflock4 only asks
/// XFCE's session manager, which LXQt doesn't run, and most of XFCE's settings need its settings service.)
pub fn session_command(args: &[&str], lxqt: bool) -> Vec<String> {
    if lxqt && args[0] == "xfce4-session-logout" {
        let leave = args[1..].iter().find_map(|a| match *a {
            "--logout" => Some("--logout"), "--suspend" => Some("--suspend"),
            "--halt" => Some("--shutdown"), "--reboot" => Some("--reboot"), _ => None,
        });
        return vec!["lxqt-leave".into(), leave.unwrap_or("--logout").into()];
    }
    match args[0] {
        "xflock4" if lxqt => return vec!["lxqt-leave".into(), "--lockscreen".into()],
        "xfce4-power-manager-settings" if lxqt => return vec!["lxqt-config-powermanagement".into()],
        "xfce4-settings-manager" if lxqt => return vec!["lxqt-config".into()],
        _ => {}
    }
    args.iter().map(|s| s.to_string()).collect()
}

/// Starts a program in its own session, not waiting for it.
pub fn spawn(args: &[&str]) {
    use std::os::unix::process::CommandExt;
    let a = session_command(args, lxqt());
    let mut c = Command::new(&a[0]);
    c.args(&a[1..]).stdout(Stdio::null()).stderr(Stdio::null()).stdin(Stdio::null()).process_group(0);
    if let Ok(mut child) = c.spawn() {
        std::thread::spawn(move || child.wait());   // reap it, so it never lingers as a zombie
    }
}

pub fn home(rel: &str) -> String {
    format!("{}/{}", std::env::var("HOME").unwrap_or_default(), rel)
}

/// Writes a file through a temporary one, so readers never see half of it.
pub fn write_atomic(path: &str, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = std::path::Path::new(path).parent() { std::fs::create_dir_all(dir)?; }
    let tmp = format!("{path}.tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lxqt_commands() {
        assert_eq!(session_command(&["xfce4-session-logout", "--halt"], true), ["lxqt-leave", "--shutdown"]);
        assert_eq!(session_command(&["xfce4-session-logout"], true), ["lxqt-leave", "--logout"]);
        assert_eq!(session_command(&["xfce4-power-manager-settings"], true), ["lxqt-config-powermanagement"]);
        assert_eq!(session_command(&["xflock4"], true), ["lxqt-leave", "--lockscreen"]);
        assert_eq!(session_command(&["xfce4-settings-manager"], true), ["lxqt-config"]);
        assert_eq!(session_command(&["xflock4"], false), ["xflock4"]);
        assert_eq!(session_command(&["xfce4-session-logout", "--halt"], false), ["xfce4-session-logout", "--halt"]);
    }
    #[test]
    fn run_output() {
        assert_eq!(run(&["echo", "hi"]), "hi\n");
        assert_eq!(run(&["no-such-program-here"]), "");
    }
}

/// Hand freed heap pages back to the system (the app idles for hours, so this is where its RAM goes down).
pub fn trim() { unsafe { libc::malloc_trim(0); } }

/// One malloc arena and early trimming; call before any thread starts.
pub fn tune_malloc() {
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 1);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 128 * 1024);
        libc::mallopt(libc::M_MMAP_THRESHOLD, 128 * 1024);
    }
}

/// Asks RealtimeKit (the service PipeWire uses too) to run this app's threads at nice -10, so the Start menu, tray and
/// volume keys stay quick while every core is busy (a big compile): at nice 0 the volume tick came up to 0.3 s late.
/// No password; nothing happens where RealtimeKit isn't running. Threads started later need another call, which asks
/// only for the new ones. RealtimeKit takes ~30 ms a thread, so the app doesn't wait for its answers: waiting held up the
/// first volume key press by 0.45 s.
pub fn boost_priority() {
    use gtk::{gio, prelude::*};
    thread_local! { static ASKED: std::cell::RefCell<std::collections::HashSet<u64>> = Default::default(); }
    let Ok(bus) = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE) else { return };
    let Ok(tasks) = std::fs::read_dir("/proc/self/task") else { return };
    for tid in tasks.flatten().filter_map(|t| t.file_name().to_string_lossy().parse::<u64>().ok()) {
        if !ASKED.with_borrow_mut(|a| a.insert(tid)) { continue; }
        bus.call(Some("org.freedesktop.RealtimeKit1"), "/org/freedesktop/RealtimeKit1", "org.freedesktop.RealtimeKit1",
                 "MakeThreadHighPriority", Some(&(tid, -10i32).to_variant()), None, gio::DBusCallFlags::NONE,
                 1000, gio::Cancellable::NONE, |_| {});
    }
}
