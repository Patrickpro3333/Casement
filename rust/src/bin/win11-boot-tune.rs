//! Boot and login speed fixes, found by measuring this laptop's boots (run as root).
//!   sudo win11-boot-tune apply   # make the changes
//!   sudo win11-boot-tune undo    # put everything back
//!
//! 1. systemd-binfmt (registers Wine so .exe files run like Linux programs) took ~1 s and everything else waited for
//!    it. Masked: `wine file.exe` and double-click still work.
//! 2. The NVIDIA driver started loading only ~5 s in, and the login screen waits for it. It now loads as soon as udev
//!    is up, without holding anything else back.
//! 3. DP-1 on the Intel GPU has no physical port here (HDMI is HDMI-A-*), but checking it costs ~0.5 s on every screen
//!    probe (login screen, sign-in, display settings). Off.
//! 4. The daily file-search index (plocate) also crawled btrfs snapshots: skip them.
//! 5. ananicy-cpp (process-priority daemon) off, as chosen for RAM.
#[path = "../shell.rs"] mod shell;
use shell::{die, ok, output, quiet};
use std::fs;
use std::path::Path;
use std::time::Instant;

const UNIT: &str = "/etc/systemd/system/nvidia-early-load.service";
const RULE: &str = "/etc/udev/rules.d/90-win11-no-phantom-dp.rules";
const UPDB: &str = "/etc/updatedb.conf";

/// updatedb.conf with .snapshots added to PRUNENAMES (unchanged if it is already there).
fn prune_snapshots(text: &str) -> String {
    if text.lines().any(|l| l.starts_with("PRUNENAMES") && l.contains(".snapshots")) { return text.to_string(); }
    text.lines().map(|l| match l.strip_prefix("PRUNENAMES = \"").and_then(|r| r.strip_suffix('"')) {
        Some(names) => format!("PRUNENAMES = \"{names} .snapshots\"\n"),
        None => format!("{l}\n"),
    }).collect()
}

fn write(path: &str, text: &str) { if let Err(e) = fs::write(path, text) { die(&format!("{path}: {e}"), 1); } }

fn main() {
    if !shell::is_root() { die("run with sudo", 1); }
    let dp = fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| { let n = n.to_string_lossy(); n.starts_with("card") && n.ends_with("-DP-1") }))
        .min();
    match std::env::args().nth(1).as_deref() {
        Some("apply") => {
            if !ok("systemctl", &["mask", "systemd-binfmt.service"]) { std::process::exit(1); }
            write(UNIT, "[Unit]\nDescription=Load the NVIDIA driver early, so the login screen does not wait for it\n\
                         DefaultDependencies=no\nAfter=systemd-udevd.service\nConditionPathExists=/sys/bus/pci/devices/0000:01:00.0\n\n\
                         [Service]\nType=oneshot\nExecStart=/usr/bin/modprobe nvidia_drm\n\n[Install]\nWantedBy=sysinit.target\n");
            ok("systemctl", &["daemon-reload"]);
            if !ok("systemctl", &["enable", "nvidia-early-load.service"]) { std::process::exit(1); }
            write(RULE, "# DP-1 on the Intel GPU is not a real port on this laptop; checking it costs ~0.5 s each time\n\
                         ACTION==\"add\", SUBSYSTEM==\"drm\", KERNEL==\"card*-DP-1\", DRIVERS==\"i915\", ATTR{status}=\"off\"\n");
            if let Some(d) = &dp { let _ = fs::write(d.join("status"), "off\n"); } // same thing now, without a restart
            let saved = format!("{UPDB}.before-win11");
            if !Path::new(&saved).exists() && !ok("cp", &["-p", UPDB, &saved]) { std::process::exit(1); }
            let text = fs::read_to_string(UPDB).unwrap_or_else(|e| die(&format!("{UPDB}: {e}"), 1));
            write(UPDB, &prune_snapshots(&text));
            quiet("systemctl", &["disable", "--now", "ananicy-cpp.service"]);
        }
        Some("undo") => {
            ok("systemctl", &["unmask", "systemd-binfmt.service"]);
            quiet("systemctl", &["disable", "nvidia-early-load.service"]);
            let _ = fs::remove_file(UNIT);
            let _ = fs::remove_file(RULE);
            ok("systemctl", &["daemon-reload"]);
            if let Some(d) = &dp { let _ = fs::write(d.join("status"), "detect\n"); }
            let saved = format!("{UPDB}.before-win11");
            if Path::new(&saved).exists() { ok("cp", &["-p", &saved, UPDB]); }
            ok("systemctl", &["enable", "--now", "ananicy-cpp.service"]);
            println!("all boot changes undone");
            return;
        }
        _ => die("usage: sudo win11-boot-tune apply|undo", 1),
    }
    let both = |args: &[&str]| { let o = std::process::Command::new("systemctl").args(args).output();
                                 o.map(|o| String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).trim().to_string()).unwrap_or_default() };
    println!("--- check:");
    println!("binfmt: {}", both(&["is-enabled", "systemd-binfmt.service"]));
    println!("nvidia early load: {}", output("systemctl", &["is-enabled", "nvidia-early-load.service"]).trim());
    println!("DP-1 checks: {} (rule file: {})", dp.and_then(|d| fs::read_to_string(d.join("status")).ok()).unwrap_or_default().trim(),
             if Path::new(RULE).exists() { "installed" } else { "" });
    println!("plocate skips: {}", fs::read_to_string(UPDB).unwrap_or_default().lines().filter(|l| l.starts_with("PRUNENAMES")).collect::<Vec<_>>().join("\n"));
    println!("ananicy-cpp: {} / {}", both(&["is-enabled", "ananicy-cpp.service"]), both(&["is-active", "ananicy-cpp.service"]));
    let user = std::env::var("SUDO_USER").unwrap_or_else(|_| "root".into());
    let t = Instant::now();
    quiet("sudo", &["-u", &user, "DISPLAY=:0", &format!("XAUTHORITY=/home/{user}/.Xauthority"), "xrandr", "--query"]);
    println!("full screen check now takes: {} ms (was ~590 ms)", t.elapsed().as_millis());
}

#[cfg(test)]
mod tests {
    #[test]
    fn prune() {
        let t = "PRUNE_BIND_MOUNTS = \"yes\"\nPRUNENAMES = \".git .hg\"\n";
        let once = super::prune_snapshots(t);
        assert_eq!(once, "PRUNE_BIND_MOUNTS = \"yes\"\nPRUNENAMES = \".git .hg .snapshots\"\n");
        assert_eq!(super::prune_snapshots(&once), once);
    }
}
