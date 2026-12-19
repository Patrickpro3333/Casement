//! Starts the "Casement" desktop chosen on the sign-in screen: XFCE with Casement's taskbar, Start menu and look.
//! The wallpaper goes on screen first, so nothing flashes black while the desktop starts; with the Windows-style
//! sign-in screen installed, its Welcome screen also stays until the desktop has drawn (session-cover).
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

fn main() {
    let wall = format!("{}/.local/bin/root-wallpaper", std::env::var("HOME").unwrap_or_default());
    for prog in [wall.as_str(), "/usr/local/bin/session-cover"] {
        if std::path::Path::new(prog).exists() { let _ = Command::new(prog).stderr(Stdio::null()).status(); }
    }
    let e = Command::new("startxfce4").exec();
    eprintln!("casement-session: startxfce4: {e}");
    std::process::exit(1);
}
