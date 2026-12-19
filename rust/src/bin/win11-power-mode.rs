//! Gives the three power modes a real effect on this Intel CPU (i7-8750H: 2.2 GHz base, 4.1 GHz turbo).
//! power-profiles-daemon already sets the energy preference per mode; this adds the limits it doesn't:
//!   Save Energy          turbo boost off (top speed 2.2 GHz)
//!   Balanced             turbo on, normal minimum speed
//!   Maximum Performance  turbo on, cores never drop below half speed while working, and the Intel graphics (which
//!                        draws the desktop) never below its full 1100 MHz
//! It follows the mode however it is changed (taskbar panel, powerprofilesctl, other apps). Runs as root (a service).
#[path = "../shell.rs"] mod shell;
use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

const P: &str = "/sys/devices/system/cpu/intel_pstate";
const DEFAULT_MIN: u32 = 19; // the kernel's own minimum here: 800 MHz of 4100

fn gpu() -> Option<String> {
    let mut found: Vec<String> = fs::read_dir("/sys/class/drm").ok()?.flatten()
        .map(|e| e.path().join("gt_min_freq_mhz")).filter(|p| p.exists()).map(|p| p.to_string_lossy().into_owned())
        .filter(|p| p.starts_with("/sys/class/drm/card")).collect();
    found.sort();
    found.into_iter().next()
}

fn apply(mode: &str) {
    let (turbo_off, min) = match mode {
        "power-saver" => (1, DEFAULT_MIN),
        "performance" => (0, 50),
        "balanced" => (0, DEFAULT_MIN),
        _ => return,
    };
    let _ = fs::write(format!("{P}/no_turbo"), format!("{turbo_off}\n"));
    let _ = fs::write(format!("{P}/min_perf_pct"), format!("{min}\n"));
    let gpu = gpu();
    if let Some(g) = &gpu { // Intel graphics minimum clock: full speed in Maximum Performance, else its own lowest
        let dir = g.trim_end_matches("/gt_min_freq_mhz");
        let src = if mode == "performance" { "gt_RP0_freq_mhz" } else { "gt_RPn_freq_mhz" };
        if let Ok(v) = fs::read_to_string(format!("{dir}/{src}")) { let _ = fs::write(g, v); }
    }
    let gmin = gpu.and_then(|g| fs::read_to_string(g).ok()).unwrap_or_default();
    println!("power mode {mode}: turbo {}, min_perf_pct {min}, graphics min {} MHz",
             if turbo_off == 1 { "off" } else { "on" }, gmin.trim());
}

/// The profile named in a line of gdbus output: <'balanced'> after 'ActiveProfile' (or alone, from Get).
fn profile(line: &str, key: bool) -> Option<&str> {
    let rest = if key { &line[line.find("'ActiveProfile': <'")? + "'ActiveProfile': <'".len()..] }
               else { &line[line.find("<'")? + 2..] };
    let mode = &rest[..rest.find('\'')?];
    mode.chars().all(|c| c.is_ascii_lowercase() || c == '-').then_some(mode)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("reset") => return apply("balanced"),
        Some("apply") => return apply(args.get(1).map_or("", String::as_str)),
        _ => {}
    }
    let now = shell::output("gdbus", &["call", "--system", "-d", "org.freedesktop.UPower.PowerProfiles", "-o",
        "/org/freedesktop/UPower/PowerProfiles", "-m", "org.freedesktop.DBus.Properties.Get",
        "org.freedesktop.UPower.PowerProfiles", "ActiveProfile"]);
    if let Some(m) = profile(&now, false) { apply(m); }
    let Ok(mut mon) = Command::new("gdbus").args(["monitor", "--system", "-d", "org.freedesktop.UPower.PowerProfiles",
        "-o", "/org/freedesktop/UPower/PowerProfiles"]).stdout(Stdio::piped()).spawn() else { std::process::exit(1) };
    for line in BufReader::new(mon.stdout.take().unwrap()).lines().map_while(Result::ok) {
        if let Some(m) = profile(&line, true) { apply(m); }
    }
    let _ = mon.wait();
}

#[cfg(test)]
mod tests {
    #[test]
    fn profiles() {
        assert_eq!(super::profile("(<'performance'>,)", false), Some("performance"));
        let sig = "/org/freedesktop/UPower/PowerProfiles: org.freedesktop.DBus.Properties.PropertiesChanged \
                   ('org.freedesktop.UPower.PowerProfiles', {'ActiveProfile': <'power-saver'>}, @as [])";
        assert_eq!(super::profile(sig, true), Some("power-saver"));
        assert_eq!(super::profile("('x', {'Profiles': <[]>}, @as [])", true), None);
    }
}
