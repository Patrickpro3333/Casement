//! on:  use picom (rounded corners, blur) instead of xfwm4's compositor
//! off: back to xfwm4's own compositor
#[path = "../shell.rs"] mod shell;
use std::process::{Command, Stdio};

fn main() {
    let home = shell::home();
    let autostart = home.join(".config/autostart/picom.desktop");
    let conf = home.join(".config/picom/picom.conf");
    match std::env::args().nth(1).as_deref().unwrap_or("on") {
        "on" => {
            if !shell::quiet("sh", &["-c", "command -v picom"]) { shell::die("picom is not installed", 1); }
            if !shell::ok("xfconf-query", &["-c", "xfwm4", "-p", "/general/use_compositing", "-s", "false"]) { std::process::exit(1); }
            shell::quiet("pkill", &["-x", "picom"]);
            std::thread::sleep(std::time::Duration::from_millis(500));
            let started = Command::new("picom").arg("--config").arg(&conf).arg("-b").stdin(Stdio::null()).status();
            if !started.is_ok_and(|s| s.success()) { std::process::exit(1); }
            let entry = format!("[Desktop Entry]\nType=Application\nName=picom (Windows 11 corners)\nExec=picom --config {}\n\
                                 X-GNOME-Autostart-enabled=true\n", conf.display());
            if let Err(e) = std::fs::create_dir_all(autostart.parent().unwrap()).and_then(|_| std::fs::write(&autostart, entry)) {
                shell::die(&format!("{}: {e}", autostart.display()), 1);
            }
            println!("picom on");
        }
        "off" => {
            shell::quiet("pkill", &["-x", "picom"]);
            let _ = std::fs::remove_file(&autostart);
            if !shell::ok("xfconf-query", &["-c", "xfwm4", "-p", "/general/use_compositing", "-s", "true"]) { std::process::exit(1); }
            println!("xfwm4 compositor on");
        }
        _ => {}
    }
}
