//! Keeps the sign-in screen's "Welcome" up after the greeter closes, until the XFCE desktop has drawn, then removes it.
//! Another desktop picked on the sign-in screen (its window manager is not xfwm4) gets no cover: it goes at once.
//!   session-cover --wait   started by LightDM with each sign-in screen (greeter-setup); waits, and covers the moment
//!                          the greeter's window is gone, so the spinner never stops
//!   session-cover          at sign-in (casement-session): covers at once and returns once on screen; quits if --wait
//!                          already covers
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::ffi::CString;
use std::os::raw::{c_int, c_uchar, c_ulong};
use std::ptr;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use x11::xlib::{self, Display, Window};

const LIMIT: f64 = 15.0; // seconds at most
const FPS: f64 = 60.0; // frame rate (no fade-out: the desktop shows complete, at once)
const QUIET: f64 = 0.8; // done once the desktop's windows drew nothing for QUIET s ...
const IDLE: f64 = 0.1; // ... and its programs used under IDLE cores
const TURN: f64 = 0.9; // one spinner turn; its angle follows the clock, like greeter.js
const BLUR: &str = "/usr/share/lightdm-webkit/themes/win11/bg-blur.png"; // the greeter's frosted background (fallback only)
const P: i32 = 40; // spinner patch size

#[link(name = "Xdamage")]
extern "C" {
    fn XDamageQueryExtension(d: *mut Display, event_base: *mut c_int, error_base: *mut c_int) -> c_int;
    fn XDamageQueryVersion(d: *mut Display, major: *mut c_int, minor: *mut c_int) -> c_int;
    fn XDamageCreate(d: *mut Display, drawable: c_ulong, level: c_int) -> c_ulong;
    fn XDamageSubtract(d: *mut Display, damage: c_ulong, repair: c_ulong, parts: c_ulong);
}
const DAMAGE_REPORT_NON_EMPTY: c_int = 3;
#[repr(C)]
struct XDamageNotifyEvent {
    type_: c_int, serial: c_ulong, send_event: c_int, display: *mut Display, drawable: c_ulong, damage: c_ulong,
}

unsafe extern "C" fn ignore(_: *mut Display, _: *mut xlib::XErrorEvent) -> c_int { 0 } // windows closing meanwhile

struct X { d: *mut Display, root: Window, w: i32, h: i32, depth: i32, black: c_ulong }

impl X {
    fn atom(&self, name: &str) -> c_ulong {
        let c = CString::new(name).unwrap();
        unsafe { xlib::XInternAtom(self.d, c.as_ptr(), 0) }
    }
    /// A 32-bit property's values (empty when missing or the window is gone).
    fn prop(&self, w: Window, atom: c_ulong, ty: c_ulong) -> Vec<c_ulong> {
        let (mut t, mut fmt, mut n, mut rest, mut data) = (0, 0, 0, 0, ptr::null_mut::<c_uchar>());
        let ok = unsafe { xlib::XGetWindowProperty(self.d, w, atom, 0, 65536, 0, ty, &mut t, &mut fmt, &mut n, &mut rest, &mut data) };
        let mut out = vec![];
        if ok == 0 && !data.is_null() {
            if fmt == 32 { out = unsafe { std::slice::from_raw_parts(data as *const c_ulong, n as usize) }.to_vec(); }
            unsafe { xlib::XFree(data as *mut _) };
        }
        out
    }
    /// An 8-bit (text) property's bytes (empty when missing or the window is gone).
    fn text(&self, w: Window, atom: c_ulong, ty: c_ulong) -> Vec<u8> {
        let (mut t, mut fmt, mut n, mut rest, mut data) = (0, 0, 0, 0, ptr::null_mut::<c_uchar>());
        let ok = unsafe { xlib::XGetWindowProperty(self.d, w, atom, 0, 1024, 0, ty, &mut t, &mut fmt, &mut n, &mut rest, &mut data) };
        let mut out = vec![];
        if ok == 0 && !data.is_null() {
            if fmt == 8 { out = unsafe { std::slice::from_raw_parts(data, n as usize) }.to_vec(); }
            unsafe { xlib::XFree(data as *mut _) };
        }
        out
    }
    fn set_prop(&self, w: Window, atom: c_ulong, ty: c_ulong, v: &[c_ulong]) {
        unsafe { xlib::XChangeProperty(self.d, w, atom, ty, 32, xlib::PropModeReplace, v.as_ptr() as *const c_uchar, v.len() as c_int) };
    }
    fn viewable(&self, w: Window) -> bool {
        let mut a: xlib::XWindowAttributes = unsafe { std::mem::zeroed() };
        unsafe { xlib::XGetWindowAttributes(self.d, w, &mut a) != 0 && a.map_state == xlib::IsViewable }
    }
    /// Where a shown window is (x, y, width, height), if it can fill a monitor: the greeter's window.
    fn big(&self, w: Window) -> Option<[i32; 4]> {
        let (mut r, mut x, mut y, mut gw, mut gh, mut b, mut dep) = (0, 0, 0, 0, 0, 0, 0);
        let ok = self.viewable(w) && unsafe { xlib::XGetGeometry(self.d, w, &mut r, &mut x, &mut y, &mut gw, &mut gh, &mut b, &mut dep) != 0 };
        (ok && gw >= 640 && gh >= 480).then_some([x, y, gw as i32, gh as i32])
    }
    fn children(&self) -> Vec<Window> {
        let (mut r, mut p, mut kids, mut n) = (0, 0, ptr::null_mut(), 0);
        let mut out = vec![];
        if unsafe { xlib::XQueryTree(self.d, self.root, &mut r, &mut p, &mut kids, &mut n) } != 0 && !kids.is_null() {
            out = unsafe { std::slice::from_raw_parts(kids, n as usize) }.to_vec();
            unsafe { xlib::XFree(kids as *mut _) };
        }
        out
    }
    /// Copies `w`×`h` pixels at (x, y) of a drawable, 4 bytes each, rows packed.
    fn pixels(&self, draw: c_ulong, x: i32, y: i32, w: i32, h: i32) -> Vec<u8> {
        unsafe {
            let img = xlib::XGetImage(self.d, draw, x, y, w as u32, h as u32, !0, xlib::ZPixmap);
            if img.is_null() { return vec![0; (w * h * 4) as usize]; }
            let bpl = (*img).bytes_per_line as usize;
            let data = std::slice::from_raw_parts((*img).data as *const u8, bpl * h as usize);
            let out = (0..h as usize).flat_map(|r| data[r * bpl..r * bpl + w as usize * 4].to_vec()).collect();
            xlib::XDestroyImage(img);
            out
        }
    }
    fn put(&self, draw: c_ulong, gc: xlib::GC, x: i32, y: i32, w: i32, h: i32, data: &mut [u8]) {
        unsafe {
            let vis = xlib::XDefaultVisual(self.d, xlib::XDefaultScreen(self.d));
            let img = xlib::XCreateImage(self.d, vis, self.depth as u32, xlib::ZPixmap, 0, data.as_mut_ptr() as *mut _,
                                         w as u32, h as u32, 32, w * 4);
            if img.is_null() { return; }
            xlib::XPutImage(self.d, draw, gc, img, 0, 0, x, y, w as u32, h as u32);
            (*img).data = ptr::null_mut(); // the memory is ours
            xlib::XFree(img as *mut _);
        }
    }
}

/// The background under the spinner: the ring's pixels rebuilt from the frosted background just inside and outside it.
fn ring_background(orig: &[u8]) -> Vec<u8> {
    let mut bg = orig.to_vec();
    let half = P as f64 / 2.0;
    for y in 0..P {
        for x in 0..P {
            let (dx, dy) = (x as f64 + 0.5 - half, y as f64 + 0.5 - half);
            let r = dx.hypot(dy);
            if 10.5 < r && r < 17.0 {
                let at = |k: f64| ((half + dx / r * k) as usize, (half + dy / r * k) as usize);
                let ((ix, iy), (ox, oy)) = (at(9.5), at(18.0));
                let t = (r - 9.5) / 8.5;
                for ch in 0..3 {
                    let (a, b) = (orig[(iy * P as usize + ix) * 4 + ch] as f64, orig[(oy * P as usize + ox) * 4 + ch] as f64);
                    bg[((y * P + x) * 4) as usize + ch] = (a * (1.0 - t) + b * t).round_ties_even() as u8;
                }
            }
        }
    }
    bg
}

/// The theme's .spinner: a 30 px ring, 3 px wide, faint, with a white quarter on top, at the clock's angle.
fn spinner(bg: &[u8]) -> Vec<u8> {
    let mut s = cairo::ImageSurface::create(cairo::Format::Rgb24, P, P).unwrap();
    s.data().unwrap().copy_from_slice(bg); // stride is P * 4 at this width
    {
        let c = cairo::Context::new(&s).unwrap();
        c.translate(P as f64 / 2.0, P as f64 / 2.0);
        let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64();
        c.rotate(t % TURN / TURN * 2.0 * PI);
        for (a0, a1, alpha) in [(-0.75 * PI, -0.25 * PI, 1.0), (-0.25 * PI, 1.25 * PI, 0.18)] {
            c.arc(0.0, 0.0, 15.0, a0, a1);
            c.arc_negative(0.0, 0.0, 12.0, a1, a0);
            c.close_path();
            c.set_source_rgba(1.0, 1.0, 1.0, alpha);
            let _ = c.fill();
        }
    }
    s.flush();
    let v = s.data().unwrap().to_vec();
    v
}

/// The frosted background, zoomed to fill the screen and darkened a little, as rows of 4-byte pixels.
fn frosted(w: i32, h: i32) -> Option<Vec<u8>> {
    let src = cairo::ImageSurface::create_from_png(&mut std::fs::File::open(BLUR).ok()?).ok()?;
    let mut img = cairo::ImageSurface::create(cairo::Format::Rgb24, w, h).ok()?;
    {
        let c = cairo::Context::new(&img).ok()?;
        let k = (w as f64 / src.width() as f64).max(h as f64 / src.height() as f64);
        c.translate((w as f64 - src.width() as f64 * k) / 2.0, (h as f64 - src.height() as f64 * k) / 2.0);
        c.scale(k, k);
        c.set_source_surface(&src, 0.0, 0.0).ok()?;
        c.source().set_filter(cairo::Filter::Good);
        c.paint().ok()?;
        c.identity_matrix();
        c.set_source_rgba(0.0, 0.0, 0.0, 0.28);
        c.paint().ok()?;
    }
    img.flush();
    let stride = img.stride() as usize;
    let data = img.data().ok()?;
    Some((0..h as usize).flat_map(|r| data[r * stride..r * stride + w as usize * 4].to_vec()).collect())
}

/// The cgroup a process runs in (cgroup v2), as a path under /sys/fs/cgroup.
fn cgroup_of(pid: &str) -> Option<String> {
    let t = std::fs::read_to_string(format!("/proc/{pid}/cgroup")).ok()?;
    Some(t.split_once("::")?.1.trim().to_string())
}

/// CPU seconds used so far by the desktop's programs (not counting this cover, if it runs among them).
fn cpu(cgroup: &Option<String>) -> f64 {
    let Some(cg) = cgroup else { return 0.0 }; // unknown: judge by drawing alone
    let used = std::fs::read_to_string(format!("/sys/fs/cgroup{cg}/cpu.stat")).ok()
        .and_then(|t| t.split_whitespace().nth(1)?.parse::<f64>().ok());
    let Some(mut used) = used.map(|u| u / 1e6) else { return 0.0 };
    if cgroup_of("self").as_ref() == Some(cg) {
        if let Ok(stat) = std::fs::read_to_string("/proc/self/stat") {
            let f: Vec<f64> = stat.rsplit_once(')').map_or("", |(_, r)| r).split_whitespace().filter_map(|v| v.parse().ok()).collect();
            if f.len() > 12 { used -= (f[11] + f[12]) / unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64; }
        }
    }
    used
}

fn main() {
    let wait = std::env::args().skip(1).eq(["--wait"]);
    let d = unsafe { xlib::XOpenDisplay(ptr::null()) };
    if d.is_null() { std::process::exit(1); }
    unsafe { xlib::XSetErrorHandler(Some(ignore)) };
    let s = unsafe { xlib::XDefaultScreen(d) };
    let x = unsafe { X { d, root: xlib::XRootWindow(d, s), w: xlib::XDisplayWidth(d, s), h: xlib::XDisplayHeight(d, s),
                         depth: xlib::XDefaultDepth(d, s), black: xlib::XBlackPixel(d, s) } };
    let mut at = [0, 0, x.w, x.h]; // where the greeter's window was: on the main monitor
    let (clients, wtype, desk, dock) = (x.atom("_NET_CLIENT_LIST"), x.atom("_NET_WM_WINDOW_TYPE"),
                                         x.atom("_NET_WM_WINDOW_TYPE_DESKTOP"), x.atom("_NET_WM_WINDOW_TYPE_DOCK"));
    let (cm, opacity, cover) = (x.atom(&format!("_NET_WM_CM_S{s}")), x.atom("_NET_WM_WINDOW_OPACITY"), x.atom("_WIN11_SESSION_COVER"));
    let pid_atom = x.atom("_NET_WM_PID");
    let (wm_check, wm_name, utf8) = (x.atom("_NET_SUPPORTING_WM_CHECK"), x.atom("_NET_WM_NAME"), x.atom("UTF8_STRING"));
    // a window manager other than xfwm4 announced itself: not Casement's desktop (another one was picked on the sign-in
    // screen), whose compositor, desktop and taskbar this cover waits for may never come, so it would stay until LIMIT
    let other_desktop = || x.prop(x.root, wm_check, xlib::XA_WINDOW).first()
        .map(|&wm| x.text(wm, wm_name, utf8))
        .is_some_and(|name| !name.is_empty() && name != b"Xfwm4");

    unsafe { xlib::XSelectInput(d, x.root, xlib::SubstructureNotifyMask) };
    if wait {
        unsafe { libc::nice(-10) }; // frames on time while the desktop starts around it (root only)
        let mut greeter: HashMap<Window, [i32; 4]> = x.children().into_iter().filter_map(|w| Some((w, x.big(w)?))).collect();
        loop {
            let mut e: xlib::XEvent = unsafe { std::mem::zeroed() };
            unsafe { xlib::XNextEvent(d, &mut e) };
            let ty = e.get_type();
            let w = unsafe { match ty { xlib::MapNotify => e.map.window, xlib::ConfigureNotify => e.configure.window,
                                         xlib::DestroyNotify => e.destroy_window.window, _ => 0 } };
            if ty == xlib::MapNotify || ty == xlib::ConfigureNotify {
                if let Some(r) = x.big(w) { greeter.insert(w, r); } // (also when it maps small and then grows to full screen)
            } else if let (xlib::DestroyNotify, Some(&r)) = (ty, greeter.get(&w)) {
                at = r;
                break; // the greeter closed: its last frame is still on screen
            }
        }
    } else if let Some(&other) = x.prop(x.root, cover, xlib::XA_WINDOW).first() {
        if other != 0 && x.viewable(other) { return; } // the --wait cover is already up
    }
    let t_start = Instant::now();
    let (px, py) = (at[0] + at[2] / 2 - P / 2, at[1] + (0.45 * at[3] as f64).round_ties_even() as i32 + 112 - P / 2); // the theme's spinner

    // The greeter's last frame is still on screen (the root window has no background), so copy it
    let pix = unsafe { xlib::XCreatePixmap(d, x.root, x.w as u32, x.h as u32, x.depth as u32) };
    let mut gcv: xlib::XGCValues = unsafe { std::mem::zeroed() };
    gcv.subwindow_mode = xlib::IncludeInferiors;
    let gc = unsafe { xlib::XCreateGC(d, pix, xlib::GCSubwindowMode as c_ulong, &mut gcv) };
    unsafe { xlib::XCopyArea(d, x.root, pix, gc, 0, 0, x.w as u32, x.h as u32, 0, 0) };
    if x.pixels(pix, at[0], at[1] + at[3] / 2, at[2], 1).iter().max().copied().unwrap_or(0) < 16 {
        // nothing there (black): show the frosted background instead, so the screen is not black
        if let Some(mut img) = frosted(at[2], at[3]) { x.put(pix, gc, at[0], at[1], at[2], at[3], &mut img); }
    }
    let bg = ring_background(&x.pixels(pix, px, py, P, P));

    // a full-screen window showing the cover, mapped on top with the spinner drawn
    let new_cover = || unsafe {
        let mut a: xlib::XSetWindowAttributes = std::mem::zeroed();
        a.background_pixmap = pix;
        a.override_redirect = 1;
        let w = xlib::XCreateWindow(d, x.root, 0, 0, x.w as u32, x.h as u32, 0, x.depth, xlib::InputOutput as u32,
                                    ptr::null_mut(), xlib::CWBackPixmap | xlib::CWOverrideRedirect, &mut a);
        let g = xlib::XCreateGC(d, w, 0, ptr::null_mut());
        // a hair under opaque (looks the same): xfwm4 would hand a full-screen opaque overlay to the screen directly,
        // pausing its compositing, and need a moment to restart it when the cover goes, showing the desktop in pieces
        x.set_prop(w, opacity, xlib::XA_CARDINAL, &[0xFFFF_FFFE]);
        xlib::XMapWindow(d, w);
        x.put(w, g, px, py, P, P, &mut spinner(&bg));
        x.set_prop(x.root, cover, xlib::XA_WINDOW, &[w]);
        (w, g)
    };
    let (mut win, mut wgc) = new_cover();
    unsafe { xlib::XSync(d, 0) };
    let on_screen = t_start.elapsed().as_secs_f64();
    if !wait {
        if unsafe { libc::fork() } != 0 { unsafe { libc::_exit(0) } } // back to the session start: the cover is on screen
        unsafe { libc::setsid() };
    }

    let (mut ev_base, mut err_base, mut maj, mut min) = (0, 0, 1, 1);
    let damage_ok = unsafe { XDamageQueryExtension(d, &mut ev_base, &mut err_base) != 0 && XDamageQueryVersion(d, &mut maj, &mut min) != 0 };
    let mut watched: HashSet<Window> = HashSet::new(); // the desktop's windows, each reporting when it draws
    let mut cgroup: Option<String> = None; // the desktop programs' cgroup (the login session), for their CPU use

    // the compositor runs, and the desktop and the taskbar are mapped; watch every desktop window
    let desktop_up = |watched: &mut HashSet<Window>, cgroup: &mut Option<String>| {
        let mut found = HashSet::new();
        for w in x.prop(x.root, clients, xlib::XA_WINDOW) {
            let t = x.prop(w, wtype, xlib::XA_ATOM);
            if damage_ok && watched.insert(w) { unsafe { XDamageCreate(d, w, DAMAGE_REPORT_NON_EMPTY) }; }
            if t.contains(&desk) && cgroup.is_none() {
                if let Some(pid) = x.prop(w, pid_atom, xlib::XA_CARDINAL).first() { *cgroup = cgroup_of(&pid.to_string()); }
            }
            found.extend(t);
        }
        (unsafe { xlib::XGetSelectionOwner(d, cm) != 0 }) && found.contains(&desk) && found.contains(&dock)
    };

    let t0 = Instant::now();
    let (mut up, mut done): (Option<f64>, Option<f64>) = (None, None);
    let mut other = false;
    let (mut last, mut n, mut late, mut worst) = (None::<f64>, 0u64, 0u64, 0.0f64);
    let (mut drew, mut samples) = (0.0f64, Vec::<(f64, f64)>::new()); // when a desktop window last drew; (time, CPU s)
    let mut cm_owner = unsafe { xlib::XGetSelectionOwner(d, cm) };
    loop {
        let now = t0.elapsed().as_secs_f64();
        let owner = unsafe { xlib::XGetSelectionOwner(d, cm) };
        if owner != cm_owner {
            cm_owner = owner;
            if owner != 0 {
                // a compositor started: xfwm4 draws the windows it manages from now on above any window that existed
                // before it, the cover included, so swap in a new cover window (same picture) that it stacks correctly
                let old = win;
                (win, wgc) = new_cover();
                unsafe { xlib::XDestroyWindow(d, old) };
            }
        }
        x.put(win, wgc, px, py, P, P, &mut spinner(&bg));
        let mut restack = false;
        while unsafe { xlib::XPending(d) } > 0 { // a window was created, mapped or moved: it may be above the cover
            let mut e: xlib::XEvent = unsafe { std::mem::zeroed() };
            unsafe { xlib::XNextEvent(d, &mut e) };
            let ty = e.get_type();
            if damage_ok && ty == ev_base { // XDamageNotify
                drew = now;
                let de = unsafe { &*(&e as *const xlib::XEvent as *const XDamageNotifyEvent) };
                unsafe { XDamageSubtract(d, de.damage, 0, 0) };
                continue;
            }
            let w = unsafe { match ty { xlib::CreateNotify => e.create_window.window, xlib::MapNotify => e.map.window,
                                         xlib::ConfigureNotify => e.configure.window, xlib::ReparentNotify => e.reparent.window,
                                         _ => win } };
            restack |= w != win;
        }
        if restack { unsafe { xlib::XRaiseWindow(d, win) }; }
        if done.is_none() && n % 6 == 0 {
            if up.is_none() && other_desktop() { (other, done) = (true, Some(now)); }
            if desktop_up(&mut watched, &mut cgroup) && up.is_none() { up = Some(now); }
            if up.is_some() {
                samples.push((now, cpu(&cgroup)));
                let past = samples.iter().rev().find(|(t, _)| *t <= now - QUIET).map(|s| s.1);
                if let Some(p) = past {
                    if now - drew >= QUIET && samples.last().unwrap().1 - p < IDLE * QUIET {
                        done = Some(now); // drawn and settled: the desktop shows complete, at once
                    }
                }
            }
            if now >= LIMIT { done = Some(now); }
        }
        if done.is_some() { break; }
        unsafe { xlib::XFlush(d) };
        if let Some(l) = last {
            worst = worst.max(now - l);
            late += (now - l > 2.0 / FPS) as u64;
        }
        last = Some(now);
        n += 1;
        let next = n as f64 / FPS - t0.elapsed().as_secs_f64();
        if next > 0.0 { std::thread::sleep(std::time::Duration::from_secs_f64(next)); }
    }
    let done = done.unwrap();
    unsafe {
        xlib::XDestroyWindow(d, win);
        xlib::XDeleteProperty(d, x.root, cover);
    }
    if up.is_some() {
        // the desktop draws its own wallpaper now: free the copy root-wallpaper kept for the sign-in moment (8 MiB)
        let (esetroot, xroot) = (x.atom("ESETROOT_PMAP_ID"), x.atom("_XROOTPMAP_ID"));
        let kept = x.prop(x.root, esetroot, xlib::XA_PIXMAP).first().copied().unwrap_or(0);
        if kept != 0 {
            unsafe {
                xlib::XSetWindowBackground(d, x.root, x.black);
                if x.prop(x.root, xroot, xlib::XA_PIXMAP).first() == Some(&kept) { xlib::XDeleteProperty(d, x.root, xroot); }
                xlib::XDeleteProperty(d, x.root, esetroot);
                xlib::XKillClient(d, kept);
            }
        }
    }
    unsafe { xlib::XSync(d, 0) };
    let msg = format!("{}: on screen {:.0} ms after {}; desktop up after {:.1} s, complete after {:.1} s{}; \
                       {n} frames, {late} late, longest gap {:.0} ms",
                      if wait { "greeter-setup" } else { "xprofile" }, on_screen * 1000.0,
                      if wait { "the greeter closed" } else { "start" }, up.unwrap_or(-1.0), done,
                      if done >= LIMIT { " (time limit)" } else if other { " (another desktop: not covered)" } else { "" },
                      worst * 1000.0);
    let msg = CString::new(msg).unwrap();
    unsafe {
        libc::openlog(c"session-cover".as_ptr(), 0, libc::LOG_USER);
        libc::syslog(libc::LOG_INFO, c"%s".as_ptr(), msg.as_ptr());
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn ring_and_spinner() {
        let flat = vec![100u8; (super::P * super::P * 4) as usize];
        assert_eq!(super::ring_background(&flat), flat); // a plain background stays plain
        let s = super::spinner(&flat);
        assert_eq!(s.len(), flat.len());
        assert!(s.iter().any(|&v| v > 200) && s[..4] == flat[..4]); // white on the ring, corners untouched
    }
}
