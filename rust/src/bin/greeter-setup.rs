//! LightDM runs this as root before each sign-in screen. It must always succeed, or the sign-in screen does not start.
//! Starts the Welcome cover in the background: it waits, and covers the moment the sign-in screen closes.
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

fn main() {
    let _ = unsafe {
        Command::new("/usr/local/bin/session-cover").arg("--wait")
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
            .pre_exec(|| { libc::setsid(); Ok(()) })
            .spawn()
    };
}
