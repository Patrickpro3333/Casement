//! What Casement's small command-line programs share: running other programs, and paths in your home folder.
#![allow(dead_code)] // each program uses a different part
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub fn home() -> PathBuf { PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/".into())) }

/// Runs a program; true when it exits with 0. Its output goes where ours goes.
pub fn ok(prog: &str, args: &[&str]) -> bool { Command::new(prog).args(args).status().is_ok_and(|s| s.success()) }

/// Like `ok`, with its output and errors thrown away.
pub fn quiet(prog: &str, args: &[&str]) -> bool {
    Command::new(prog).args(args).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// A program's output (empty when it cannot run or fails), errors thrown away.
pub fn output(prog: &str, args: &[&str]) -> String {
    match Command::new(prog).args(args).stderr(Stdio::null()).output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => String::new(),
    }
}

/// The ids of this user's processes whose full command line matches `pattern` (pgrep -f).
pub fn pgrep(pattern: &str) -> Vec<u32> {
    let uid = unsafe { libc::getuid() }.to_string();
    output("pgrep", &["-u", &uid, "-f", pattern]).split_whitespace().filter_map(|p| p.parse().ok()).collect()
}

/// Whether this login session is still on (always, outside a logind session). The session D-Bus outlives a sign-out,
/// so helpers started at sign-in check this and end with their session.
pub fn session_alive() -> bool {
    let Ok(id) = std::env::var("XDG_SESSION_ID") else { return true };
    if id.is_empty() { return true; }
    let state = output("loginctl", &["show-session", &id, "-p", "State", "--value"]);
    matches!(state.trim(), "active" | "online")
}

/// Every line of `path` that `matches` turns into `with`; true when the file was read and written.
pub fn replace_lines(path: &str, matches: impl Fn(&str) -> bool, with: &str) -> std::io::Result<()> {
    let text = std::fs::read_to_string(path)?;
    let mut out: String = text.lines().map(|l| if matches(l) { with.to_string() } else { l.to_string() } + "\n").collect();
    if !text.ends_with('\n') { out.pop(); }
    std::fs::write(path, out)
}

/// Prints the lines of `path` that `matches`, numbered like `grep -n`.
pub fn show_lines(path: &str, matches: impl Fn(&str) -> bool) {
    for (i, l) in std::fs::read_to_string(path).unwrap_or_default().lines().enumerate() {
        if matches(l) { println!("{}:{l}", i + 1); }
    }
}

/// Stops the program with a message for the person running it.
pub fn die(msg: &str, code: i32) -> ! { eprintln!("{msg}"); std::process::exit(code) }

pub fn is_root() -> bool { unsafe { libc::geteuid() == 0 } }
