//! Windows 11 motion for Casement's popups: one at the taskbar rises into place while fading in (200 ms) and sinks a
//! little while fading out (120 ms); a centred or full-screen one only fades. Both ease out: fast, then settling.

use gtk::{glib, prelude::*};
use std::cell::{Cell, RefCell};

const RISE: f64 = 24.0; // px below its place it starts; closing, it sinks half as far
const KEY: &str = "casement-motion";

#[derive(Default)]
struct Motion { tick: Option<gtk::TickCallbackId>, rest: Option<(i32, i32)>, closing: bool }

/// The window's motion, its running animation stopped; and whether one was running.
fn take(win: &gtk::Window) -> (Motion, bool) {
    let mut m = unsafe { win.steal_data::<Motion>(KEY) }.unwrap_or_default();
    let running = m.tick.take().map(|t| t.remove()).is_some();
    (m, running)
}

/// Fades `win` in; it rises into `rest` when given (a popup at the taskbar). Call it after moving the window to
/// `rest` and before showing it, so it never shows in place at full opacity first.
pub fn open(win: &gtk::Window, rest: Option<(i32, i32)>) {
    take(win);
    run(win, true, rest, |_| {});
}

/// Fades `win` out, sinking a little if it rose in, then `done` hides or destroys it.
pub fn close(win: &gtk::Window, done: impl FnOnce(&gtk::Window) + 'static) {
    let (m, running) = take(win);
    // mid-animation it is off its place; otherwise it may have moved since it opened (its content changed)
    let rest = m.rest.map(|r| if running { r } else { win.position() });
    run(win, false, rest, done);
}

/// Visible and not on its way out: what "open" means for a popup's toggle.
pub fn shown(win: &gtk::Window) -> bool {
    win.is_visible() && !unsafe { win.data::<Motion>(KEY) }.is_some_and(|m| unsafe { m.as_ref() }.closing)
}

/// Mid-animation: moving the window now would fight it.
pub fn moving(win: &gtk::Window) -> bool {
    unsafe { win.data::<Motion>(KEY) }.is_some_and(|m| unsafe { m.as_ref() }.tick.is_some())
}

fn run(win: &gtk::Window, opening: bool, rest: Option<(i32, i32)>, done: impl FnOnce(&gtk::Window) + 'static) {
    let place = move |w: &gtk::Window, shown: f64| {
        w.set_opacity(shown);
        if let Some((x, y)) = rest { w.move_(x, y + ((1.0 - shown) * if opening { RISE } else { RISE / 2.0 }).round() as i32); }
    };
    if opening { place(win, 0.0); }
    let (first, last, start) = (Cell::new(None::<i64>), Cell::new(None::<i64>), Cell::new(None::<i64>));
    let done = RefCell::new(Some(done));
    let tick = win.add_tick_callback(move |w, clock| {
        let now = clock.frame_time();
        let seen = first.get().unwrap_or(now);
        first.set(Some(seen));
        if start.get().is_none() {
            // a newly shown window's first frames are slow (Start's first paint: 0.3 s, then 50 and 33 ms) and the
            // compositor shows none of them in time: the clock starts once frames come at the screen's pace, or most
            // of the motion would be over before it shows
            let smooth = last.replace(Some(now)).is_some_and(|l| now - l < 25_000);
            if opening && !smooth && now - seen < 500_000 { place(w, 0.0); return glib::ControlFlow::Continue; }
            start.set(Some(now));
        }
        let t = ((now - start.get().unwrap()) as f64 / if opening { 200_000.0 } else { 120_000.0 }).min(1.0);
        let ease = 1.0 - (1.0 - t).powi(3);
        place(w, if opening { ease } else { 1.0 - ease });
        if t < 1.0 { return glib::ControlFlow::Continue; }
        if let Some(mut m) = unsafe { w.data::<Motion>(KEY) } { unsafe { m.as_mut() }.tick = None; }
        if let Some(d) = done.borrow_mut().take() { d(w); } // GTK keeps the window alive through its own callback
        glib::ControlFlow::Break
    });
    unsafe { win.set_data(KEY, Motion { tick: Some(tick), rest, closing: !opening }) };
}
