//! The speaker's volume and mute (through pactl), and the volume tick sound.

use crate::sys::{home, run};
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_int, c_void, CString};

pub const VOLUME_STEP: i32 = 2; // Windows 11 moves 2% per key press

/// Remembered so a key press needs no pactl run (each takes ~5 ms, and a held key repeats every
/// ~40 ms). None = ask the sound server again; the pactl subscribe watch clears them on every outside
/// change. want/busy: volume writes not yet sent / in flight.
#[derive(Default)]
struct Audio { v: Option<i32>, m: Option<bool>, want: Option<i32>, busy: bool }

thread_local! { static AUDIO: RefCell<Audio> = RefCell::default(); }

pub fn forget() { AUDIO.with_borrow_mut(|a| { a.v = None; a.m = None; }); }
pub fn writing() -> bool { AUDIO.with_borrow(|a| a.busy || a.want.is_some()) }

pub fn parse_percent(s: &str) -> i32 {
    let Some(p) = s.find('%') else { return 0 };
    let digits: String = s[..p].chars().rev().take_while(|c| c.is_ascii_digit()).collect();
    digits.chars().rev().collect::<String>().parse().unwrap_or(0)
}

pub fn volume() -> i32 {
    if let Some(v) = AUDIO.with_borrow(|a| a.v) { return v; }
    let v = parse_percent(&run(&["pactl", "get-sink-volume", "@DEFAULT_SINK@"]));
    AUDIO.with_borrow_mut(|a| a.v = Some(v));
    v
}

pub fn muted() -> bool {
    if let Some(m) = AUDIO.with_borrow(|a| a.m) { return m; }
    // LC_ALL=C: pactl translates its answer ("Mute: ja", "Silencio: sí"), so "yes" is only found in English
    let m = run(&["env", "LC_ALL=C", "pactl", "get-sink-mute", "@DEFAULT_SINK@"]).contains("yes");
    AUDIO.with_borrow_mut(|a| a.m = Some(m));
    m
}

pub fn set_mute(mute: bool) {
    AUDIO.with_borrow_mut(|a| a.m = Some(mute));
    run(&["pactl", "set-sink-mute", "@DEFAULT_SINK@", if mute { "1" } else { "0" }]);
}

pub fn set_volume(v: i32) {
    let v = v.clamp(0, 100);
    if muted() { set_mute(false); } // as in Windows, whether by key, slider or scrolling
    AUDIO.with_borrow_mut(|a| { a.v = Some(v); a.want = Some(v); });
    send_volume();
    TICK.with(|t| t.play()); // every volume control comes through here: keys, slider, tray scroll
}

/// One pactl write at a time, and only the newest level: a held key or a slider drag never queues
/// up old steps that keep changing the volume after you let go.
fn send_volume() {
    let Some(v) = AUDIO.with_borrow_mut(|a| if a.busy { None } else { a.want.take().inspect(|_| a.busy = true) })
    else { return };
    let flags = gio::SubprocessFlags::STDOUT_SILENCE | gio::SubprocessFlags::STDERR_SILENCE;
    let pct = format!("{v}%");
    match gio::Subprocess::newv(&["pactl".as_ref(), "set-sink-volume".as_ref(), "@DEFAULT_SINK@".as_ref(),
                                  pct.as_ref()], flags) {
        Ok(p) => p.wait_async(gio::Cancellable::NONE, |_| {
            AUDIO.with_borrow_mut(|a| a.busy = false);
            send_volume();
        }),
        Err(_) => AUDIO.with_borrow_mut(|a| a.busy = false),
    }
}

pub fn icon(v: i32, muted: bool) -> &'static str {
    match v {
        _ if muted || v == 0 => "audio-volume-muted-symbolic",
        ..=33 => "audio-volume-low-symbolic",
        34..=66 => "audio-volume-medium-symbolic",
        _ => "audio-volume-high-symbolic",
    }
}

/// (name, description) of every speaker.
pub fn sinks() -> Vec<(String, String)> {
    let out = run(&["pactl", "-f", "json", "list", "sinks"]);
    let list: Vec<serde_json::Value> = serde_json::from_str(if out.is_empty() { "[]" } else { &out }).unwrap_or_default();
    list.iter().map(|s| {
        let name = s["name"].as_str().unwrap_or("").to_string();
        (name.clone(), s["description"].as_str().map(str::to_string).unwrap_or(name))
    }).collect()
}

pub fn default_sink() -> String { run(&["pactl", "get-default-sink"]).trim().to_string() }
pub fn toggle_mic() { run(&["pactl", "set-source-mute", "@DEFAULT_SOURCE@", "toggle"]); }

// ---------- the tick ----------

fn tick_wav() -> String { home(".local/share/xfce-win11/sounds/volume-change.wav") }

/// Soft, short bell-like tick in the spirit of Windows' volume feedback (synthesised: Microsoft's
/// own sound is copyrighted): E5 with two quieter overtones, 1.5 ms attack, gone after 0.3 s.
pub fn tick_samples() -> Vec<i16> {
    let rate = 48000.0;
    (0..(48000.0 * 0.3) as usize).map(|i| {
        let t = i as f64 / rate;
        let tau = std::f64::consts::TAU;
        let s = (tau * 659.3 * t).sin() * (-t / 0.085).exp()
            + 0.35 * (tau * 1318.5 * t).sin() * (-t / 0.05).exp()
            + 0.12 * (tau * 1815.0 * t).sin() * (-t / 0.03).exp();
        (32767.0 * 0.16 * (1.0 - (-t / 0.0015).exp()) * s) as i16
    }).collect()
}

fn write_tick_wav(path: &str) -> std::io::Result<()> {
    let pcm = tick_samples();
    let n = (pcm.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + n as usize);
    w.extend(b"RIFF"); w.extend((36 + n).to_le_bytes()); w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes()); w.extend(1u16.to_le_bytes()); w.extend(1u16.to_le_bytes());
    w.extend(48000u32.to_le_bytes()); w.extend(96000u32.to_le_bytes());
    w.extend(2u16.to_le_bytes()); w.extend(16u16.to_le_bytes());
    w.extend(b"data"); w.extend(n.to_le_bytes());
    for s in pcm { w.extend(s.to_le_bytes()); }
    crate::sys::write_atomic(path, &w)
}

#[link(name = "canberra")]
extern "C" {
    fn ca_context_create(c: *mut *mut c_void) -> c_int;
    fn ca_context_destroy(c: *mut c_void) -> c_int;
    fn ca_context_cache_full(c: *mut c_void, p: *mut c_void) -> c_int;
    fn ca_context_play_full(c: *mut c_void, id: u32, p: *mut c_void, cb: *mut c_void, data: *mut c_void) -> c_int;
    fn ca_proplist_create(p: *mut *mut c_void) -> c_int;
    fn ca_proplist_sets(p: *mut c_void, k: *const c_char, v: *const c_char) -> c_int;
}

/// Plays the tick through libcanberra: the sample stays loaded in the sound server, so it starts
/// at once; ticks overlap rather than cut each other off, because each new one needs up to ~75 ms
/// to start while the volume changes, so cutting lost the ones in between; it ticks at most every
/// GAP, plus one last tick at the level it stops on. GAP is under the ~80 ms between the fastest taps, so
/// every tap ticks at once; a held key (a press every 50 ms) ticks every GAP instead of buzzing.
struct Tick { ctx: Cell<Option<*mut c_void>>, props: Cell<*mut c_void>, opened: Cell<bool>,
              last: Cell<Option<std::time::Instant>>, trailing: Cell<bool> }

const GAP: std::time::Duration = std::time::Duration::from_millis(60);

thread_local! { static TICK: Tick = Tick { ctx: Cell::new(None), props: Cell::new(std::ptr::null_mut()), opened: Cell::new(false),
                                             last: Cell::new(None), trailing: Cell::new(false) }; }

impl Tick {
    fn open(&self) -> Option<*mut c_void> {
        if self.opened.get() { return self.ctx.get(); }
        self.opened.set(true);
        let wav = tick_wav();
        if !std::path::Path::new(&wav).exists() && write_tick_wav(&wav).is_err() { return None; }
        unsafe {
            let mut ctx = std::ptr::null_mut();
            if ca_context_create(&mut ctx) != 0 { return None; }
            let mut p = std::ptr::null_mut();
            ca_proplist_create(&mut p);
            for (k, v) in [("event.id", "win11-volume-change"), ("media.filename", wav.as_str()),
                           ("media.role", "event"), ("canberra.cache-control", "permanent")] {
                let (k, v) = (CString::new(k).unwrap(), CString::new(v).unwrap());
                ca_proplist_sets(p, k.as_ptr(), v.as_ptr());
            }
            ca_context_cache_full(ctx, p);
            crate::sys::boost_priority(); // the sound thread libcanberra just started, too
            self.props.set(p);
            self.ctx.set(Some(ctx));
        }
        self.ctx.get()
    }

    fn now(&self) {
        self.trailing.set(false);
        self.last.set(Some(std::time::Instant::now()));
        for _ in 0..2 { // if the sound server restarted, reconnect once and try again
            let Some(ctx) = self.open() else { break };
            unsafe {
                if ca_context_play_full(ctx, 1, self.props.get(), std::ptr::null_mut(), std::ptr::null_mut()) == 0 { break; }
                ca_context_destroy(ctx);
            }
            self.ctx.set(None);
            self.opened.set(false);
        }
    }

    fn play(&self) {
        let since = self.last.get().map(|l| l.elapsed()).unwrap_or(GAP);
        if since >= GAP {
            self.now();
        } else if !self.trailing.get() {
            self.trailing.set(true);
            glib::timeout_add_local_once(GAP - since + std::time::Duration::from_millis(1),
                                         || TICK.with(|t| t.now()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_pactl() {
        assert_eq!(parse_percent("Volume: front-left: 26214 /  40% / -23.88 dB,   front-right: 26214 /  40%"), 40);
        assert_eq!(parse_percent(""), 0);
    }
    #[test]
    fn icons() {
        assert_eq!(icon(50, true), "audio-volume-muted-symbolic");
        assert_eq!(icon(0, false), "audio-volume-muted-symbolic");
        assert_eq!(icon(33, false), "audio-volume-low-symbolic");
        assert_eq!(icon(34, false), "audio-volume-medium-symbolic");
        assert_eq!(icon(67, false), "audio-volume-high-symbolic");
    }
    #[test]
    fn tick_is_quiet_and_short() {
        let s = tick_samples();
        assert_eq!(s.len(), 14400);
        let peak = s.iter().map(|x| x.unsigned_abs()).max().unwrap();
        assert!(peak > 4000 && peak < 8000, "peak {peak}"); // about -13 dBFS
    }
}
