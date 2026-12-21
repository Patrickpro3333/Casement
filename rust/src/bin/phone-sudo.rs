//! Runs a command that asks for the sudo password in a shared tmux session, so the password can be typed here or from
//! the phone's browser (Sudo for Claude page over Tailscale, ~/.local/share/xfce-win11/phone-sudo). Without a terminal
//! (run by Claude) it starts in the background and opens a "Sudo for Claude" window. Exit status: ~/.cache/phone-sudo/status
//! usage: phone-sudo 'sudo bash install.sh && xfce4-panel -r' ['what it does, in plain words, for the phone page']
#[path = "../shell.rs"] mod shell;
use std::io::IsTerminal;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

// Tailscale, which carries the phone page, runs only while a prompt is open: started here if it isn't running (the
// setup's polkit rule allows it, without it nothing happens), stopped when the phone has had 5 s to show the result.
const RUN: &str = r#"t=; systemctl -q is-active tailscaled || { systemctl --no-ask-password start tailscaled 2>/dev/null && t=1; }; sh -c "$1"; s=$?; echo $s > "$HOME/.cache/phone-sudo/status"; echo; echo "Finished (exit $s). Closing in 5 s."; sleep 5; [ -z "$t" ] || systemctl --no-ask-password stop tailscaled"#;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.len() > 2 { shell::die("usage: phone-sudo 'command' ['what it does, in plain words']", 2); }
    let (cmd, reason) = (&args[0], args.get(1).map_or("", String::as_str));
    let home = shell::home();
    let _ = std::fs::create_dir_all(home.join(".cache/phone-sudo"));
    let _ = std::fs::remove_file(home.join(".cache/phone-sudo/status"));
    let conf = home.join(".local/share/xfce-win11/phone-sudo/tmux.conf");
    let mut tmux = Command::new("tmux");
    tmux.args(["-L", "phone-sudo", "-f"]).arg(&conf).arg("new-session");
    let attached = std::io::stdin().is_terminal();
    if !attached { tmux.args(["-d", "-x", "100", "-y", "30"]); }
    // the phone page shows these two: what it does in plain words, and the exact command
    tmux.args(["-s", "sudo", "sh", "-c", RUN, "phone-sudo", cmd, ";", "set-option", "-t", "sudo", "@command", cmd,
               ";", "set-option", "-t", "sudo", "@reason", reason]);
    if attached { let e = tmux.exec(); shell::die(&format!("phone-sudo: tmux: {e}"), 1); }
    if !tmux.status().is_ok_and(|s| s.success()) { std::process::exit(1); }
    let _ = unsafe {
        Command::new("xfce4-terminal").args(["--title", "Sudo for Claude", "-x", "tmux", "-L", "phone-sudo", "attach-session", "-t", "sudo"])
            .stdout(Stdio::null()).stderr(Stdio::null()).pre_exec(|| { libc::setsid(); Ok(()) }).spawn()
    };
    println!("Waiting for the sudo password: in the \"Sudo for Claude\" window, or from the phone.");
}
