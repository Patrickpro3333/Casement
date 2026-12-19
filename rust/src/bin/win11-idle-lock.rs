//! Locks with the Windows 11 sign-in screen (the LightDM greeter) when the screensaver starts after being idle, instead
//! of xfce4-screensaver's own lock dialog (whose locking is turned off, see /lock/enabled). --dry-run only logs.
//! The session D-Bus outlives a sign-out, so a copy from an earlier login would keep listening and lock a second time.
//! So: on start, end copies from earlier logins, and exit once this login session is gone.
#[path = "../shell.rs"] mod shell;
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::Duration;

const SIGNAL: &str = "type='signal',interface='org.xfce.ScreenSaver',member='ActiveChanged'";

fn main() {
    let dry = std::env::args().nth(1).as_deref() == Some("--dry-run");
    if !shell::session_alive() { return; }
    let me = std::process::id();
    for pid in shell::pgrep("^[^ ]*/win11-idle-lock( |$)").into_iter().filter(|&p| p != me) {
        shell::quiet("pkill", &["-P", &pid.to_string()]);
        unsafe { libc::kill(pid as i32, libc::SIGTERM) };
    }
    while shell::session_alive() {
        let mon = unsafe {
            Command::new("dbus-monitor").args(["--session", SIGNAL]).stdout(Stdio::piped()).stderr(Stdio::null())
                .pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM); Ok(()) }) // ends with this program
                .spawn()
        };
        let Ok(mut mon) = mon else { std::thread::sleep(Duration::from_secs(2)); continue };
        let (tx, rx) = channel();
        let out = mon.stdout.take().unwrap();
        std::thread::spawn(move || for line in BufReader::new(out).lines().map_while(Result::ok) { if tx.send(line).is_err() { break; } });
        loop {
            match rx.recv_timeout(Duration::from_secs(30)) {
                Ok(line) if line.contains("boolean true") => {
                    if dry {
                        println!("{} screensaver active: would run dm-tool lock", shell::output("date", &["+%T"]).trim());
                    } else if !shell::ok("dm-tool", &["lock"]) {
                        shell::ok("xfce4-screensaver-command", &["--lock"]); // LightDM refused: the screensaver's own lock
                    }
                }
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break, // dbus-monitor ended: start it again
            }
            if !shell::session_alive() { let _ = mon.kill(); return; }
        }
        let _ = mon.kill();
        let _ = mon.wait();
        std::thread::sleep(Duration::from_secs(2));
    }
}
