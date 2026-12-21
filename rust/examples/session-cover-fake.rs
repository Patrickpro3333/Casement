//! Test helper for session-cover on a nested X server: plays the greeter and the desktop, and checks the cover's
//! behaviour. Used by tests/session-cover.sh.
//!   greeter | window | desktop DRAW BURN | managed-desktop   play that part until killed
//!   wm NAME                                                  a window manager that announces itself as NAME
//!   top | count | screen                                     print what is on screen
use std::ffi::CString;
use std::os::raw::{c_int, c_uchar, c_ulong};
use std::process::Command;
use std::ptr;
use std::time::{Duration, Instant};
use x11::xlib::{self, Display, Window};

#[link(name = "Xcomposite")]
extern "C" {
    fn XCompositeRedirectSubwindows(d: *mut Display, w: Window, update: c_int);
}

struct X { d: *mut Display, root: Window, w: u32, h: u32, depth: i32 }

impl X {
    fn atom(&self, n: &str) -> c_ulong { let c = CString::new(n).unwrap(); unsafe { xlib::XInternAtom(self.d, c.as_ptr(), 0) } }
    fn set(&self, w: Window, prop: &str, ty: c_ulong, v: &[c_ulong]) {
        unsafe { xlib::XChangeProperty(self.d, w, self.atom(prop), ty, 32, xlib::PropModeReplace, v.as_ptr() as *const c_uchar, v.len() as c_int) };
    }
    fn window(&self, x: i32, y: i32, w: u32, h: u32, colour: c_ulong) -> Window {
        unsafe { xlib::XCreateSimpleWindow(self.d, self.root, x, y, w, h, 0, 0, colour) }
    }
    fn typed(&self, w: Window, kind: &str) {
        self.set(w, "_NET_WM_WINDOW_TYPE", xlib::XA_ATOM, &[self.atom(kind)]);
        self.set(w, "_NET_WM_PID", xlib::XA_CARDINAL, &[std::process::id() as c_ulong]);
    }
    fn cover(&self) -> Window {
        let (mut t, mut f, mut n, mut r, mut data) = (0, 0, 0, 0, ptr::null_mut::<c_uchar>());
        unsafe {
            xlib::XGetWindowProperty(self.d, self.root, self.atom("_WIN11_SESSION_COVER"), 0, 1, 0, xlib::XA_WINDOW,
                                     &mut t, &mut f, &mut n, &mut r, &mut data);
            if data.is_null() { return 0; }
            let v = if n == 1 { *(data as *const c_ulong) } else { 0 };
            xlib::XFree(data as *mut _);
            v
        }
    }
    fn mapped(&self) -> Vec<(Window, xlib::XWindowAttributes)> {
        let (mut r, mut p, mut kids, mut n) = (0, 0, ptr::null_mut(), 0);
        unsafe { xlib::XQueryTree(self.d, self.root, &mut r, &mut p, &mut kids, &mut n) };
        let list = if kids.is_null() { vec![] } else { unsafe { std::slice::from_raw_parts(kids, n as usize) }.to_vec() };
        list.into_iter().filter_map(|k| {
            let mut a: xlib::XWindowAttributes = unsafe { std::mem::zeroed() };
            (unsafe { xlib::XGetWindowAttributes(self.d, k, &mut a) } != 0 && a.map_state == xlib::IsViewable).then_some((k, a))
        }).collect()
    }
    fn pixel(&self, x: i32, y: i32) -> u32 {
        unsafe {
            let img = xlib::XGetImage(self.d, self.root, x, y, 1, 1, !0, xlib::ZPixmap);
            let v = xlib::XGetPixel(img, 0, 0) as u32 & 0xffffff;
            xlib::XDestroyImage(img);
            v
        }
    }
    fn map(&self, w: Window) { unsafe { xlib::XMapWindow(self.d, w); xlib::XSync(self.d, 0); } }
}

fn forever() -> ! { loop { std::thread::sleep(Duration::from_secs(3600)); } }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let d = unsafe { xlib::XOpenDisplay(ptr::null()) };
    assert!(!d.is_null(), "no X display");
    let s = unsafe { xlib::XDefaultScreen(d) };
    let x = unsafe { X { d, root: xlib::XRootWindow(d, s), w: xlib::XDisplayWidth(d, s) as u32, h: xlib::XDisplayHeight(d, s) as u32,
                         depth: xlib::XDefaultDepth(d, s) } };
    let _ = x.depth;
    match args.first().map(String::as_str).unwrap_or("") {
        "greeter" => { x.map(x.window(0, 0, x.w, x.h, 0x3060a0)); forever() } // full screen, kept until killed
        "window" => { x.map(x.window(100, 100, 300, 200, 0xff0000)); forever() } // maps later: should end up under the cover
        "top" => { // is the cover the topmost mapped window?
            let top = x.mapped().last().map(|(w, _)| *w);
            println!("{}", if top.is_some() && top == Some(x.cover()) { "cover on top" } else { "NOT on top" });
        }
        "count" => // how many full-screen override-redirect windows are mapped
            println!("{}", x.mapped().iter().filter(|(_, a)| a.override_redirect != 0 && a.width as u32 == x.w).count()),
        "screen" => { // what the screen shows: the cover, or the managed desktop's grey and red over it
            let over = x.pixel(x.w as i32 / 2, x.h as i32 / 3) == 0x404040 || x.pixel(x.w as i32 / 2, x.h as i32 - 24) == 0xff0000;
            println!("{}", if over { "DESKTOP OVER THE COVER" } else { "the cover (want this)" });
        }
        "desktop" => {
            // compositor selection + a desktop and a dock window in _NET_CLIENT_LIST; draws for DRAW s and keeps its
            // CPU busy for BURN s ("inf" = always)
            let draw: f64 = args.get(1).and_then(|v| v.parse().ok()).unwrap_or(0.0);
            let burn = args.get(2).map_or("0", String::as_str);
            if burn != "0" {
                let mut c = if burn == "inf" { Command::new("sh") } else { let mut c = Command::new("timeout"); c.args([burn, "sh"]); c };
                let _ = c.args(["-c", "while :; do :; done"]).spawn();
            }
            let owner = x.window(0, 0, 1, 1, 0);
            unsafe {
                xlib::XSetSelectionOwner(d, x.atom(&format!("_NET_WM_CM_S{s}")), owner, xlib::CurrentTime);
                XCompositeRedirectSubwindows(d, x.root, 0); // like xfwm4: windows draw off-screen, so drawing under the cover still counts
            }
            let ws: Vec<Window> = ["_NET_WM_WINDOW_TYPE_DESKTOP", "_NET_WM_WINDOW_TYPE_DOCK"].iter().map(|kind| {
                let w = x.window(0, 0, 200, 100, 0x202020);
                x.typed(w, kind);
                x.map(w);
                w
            }).collect();
            x.set(x.root, "_NET_CLIENT_LIST", xlib::XA_WINDOW, &ws);
            unsafe { xlib::XSync(d, 0) };
            let t = Instant::now();
            let mut i = 0u64;
            while t.elapsed().as_secs_f64() < draw { // repaint the desktop window 10 times a second
                i += 1;
                unsafe {
                    xlib::XSetWindowBackground(d, ws[0], 0x202020 + (i % 2) * 0x404040);
                    xlib::XClearWindow(d, ws[0]);
                    xlib::XSync(d, 0);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            forever()
        }
        "managed-desktop" => { // for a real window manager: a grey desktop and a red taskbar at the bottom
            for (kind, (wx, wy, ww, wh), colour) in [("_NET_WM_WINDOW_TYPE_DESKTOP", (0, 0, x.w, x.h), 0x404040),
                                                      ("_NET_WM_WINDOW_TYPE_DOCK", (0, x.h as i32 - 48, x.w, 48), 0xff0000)] {
                let w = x.window(wx, wy, ww, wh, colour);
                x.typed(w, kind);
                x.map(w);
            }
            forever()
        }
        "wm" => { // only announces itself (EWMH), like openbox or kwin would; manages and draws nothing
            let w = x.window(0, 0, 1, 1, 0);
            x.set(w, "_NET_SUPPORTING_WM_CHECK", xlib::XA_WINDOW, &[w]);
            let name = args.get(1).map_or("Openbox", String::as_str);
            unsafe {
                xlib::XChangeProperty(d, w, x.atom("_NET_WM_NAME"), x.atom("UTF8_STRING"), 8, xlib::PropModeReplace,
                                      name.as_ptr(), name.len() as c_int);
            }
            x.set(x.root, "_NET_SUPPORTING_WM_CHECK", xlib::XA_WINDOW, &[w]);
            unsafe { xlib::XSync(d, 0) };
            forever()
        }
        other => { eprintln!("unknown command: {other}"); std::process::exit(2); }
    }
}
