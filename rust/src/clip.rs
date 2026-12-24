//! Clipboard history (Win+V). Kept in memory only, like Windows: it is gone after a restart.

use crate::flyout::{css, workarea_at};
use crate::wnck::{Screen, Window};
use crate::{motion, qs, sys, x, Qs};
use gtk::gdk_pixbuf::{InterpType, Pixbuf};
use gtk::{gdk, glib, prelude::*};
use std::cell::{Cell, RefCell};
use std::time::Duration;

const CLIP_MAX: usize = 25;
/// Pictures are kept as pixels (a 1500x1500 one is 9 MB, a 4K screenshot 33 MB): the history holds at most this
/// much of them, oldest dropped first, and a single picture over it is not kept at all.
const CLIP_IMAGE_BYTES: usize = 64 << 20;

fn image_bytes(i: &Item) -> usize {
    match i { Item::Image(p) => p.rowstride().max(0) as usize * p.height().max(0) as usize, Item::Text(_) => 0 }
}

#[derive(Clone)]
pub enum Item { Text(String), Image(Pixbuf) }

/// Pictures by their pixels: xfsettingsd takes over the clipboard after every copy, so each one arrives twice.
impl PartialEq for Item {
    fn eq(&self, other: &Item) -> bool {
        match (self, other) {
            (Item::Text(a), Item::Text(b)) => a == b,
            // SAFETY: only read, on the main thread, and nothing writes to a picture in the history
            (Item::Image(a), Item::Image(b)) => a.width() == b.width() && a.height() == b.height() && unsafe { a.pixels() == b.pixels() },
            _ => false,
        }
    }
}

#[derive(Default)]
pub struct State {
    items: RefCell<Vec<Item>>, // newest first
    skip: Cell<bool>,
    win: RefCell<Option<Ui>>,
    prev: RefCell<Option<Window>>,
    index: Cell<usize>,
}

struct Ui { win: gtk::Window, list: gtk::Box, clear: gtk::Button, cards: RefCell<Vec<gtk::Button>> }

/// Adds an item at the top; one already in the list moves up instead of repeating.
pub fn add_item(items: &mut Vec<Item>, item: Item) -> bool {
    if let Item::Text(t) = &item {
        if t.trim().is_empty() || t.len() > 1_000_000 { return false; }
    }
    if image_bytes(&item) > CLIP_IMAGE_BYTES { return false; }
    items.retain(|i| *i != item);
    items.insert(0, item);
    items.truncate(CLIP_MAX);
    let mut total = 0;
    items.retain(|i| { total += image_bytes(i); total <= CLIP_IMAGE_BYTES || image_bytes(i) == 0 });
    true
}

/// gtk_clipboard_request_targets, which gtk-rs leaves out: f(clipboard, target names).
fn request_targets(cb: &gtk::Clipboard, f: fn(&gtk::Clipboard, Vec<String>)) {
    use glib::translate::*;
    unsafe extern "C" fn done(cb: *mut gtk::ffi::GtkClipboard, atoms: *mut gdk::ffi::GdkAtom, n: i32, data: glib::ffi::gpointer) {
        let f: fn(&gtk::Clipboard, Vec<String>) = std::mem::transmute(data);
        let names = if atoms.is_null() { vec![] } else {
            std::slice::from_raw_parts(atoms, n.max(0) as usize).iter()
                .map(|a| { let a: gdk::Atom = from_glib_none(*a); a.name().to_string() }).collect()
        };
        f(&from_glib_none(cb), names);
    }
    unsafe { gtk::ffi::gtk_clipboard_request_targets(cb.to_glib_none().0, Some(done), f as glib::ffi::gpointer) }
}

/// A text's card, at most 3 rows high: its first 3 lines with one row each, or a single line over up to 3 rows.
/// The second value is the rows per line, which is what gtk_label_set_lines counts.
fn card_text(t: &str) -> (String, i32) {
    let lines: Vec<&str> = t.trim().lines().filter(|l| !l.trim().is_empty()).collect();
    let mut text: String = lines[..lines.len().min(3)].join("\n").replace('\t', "    ").chars().take(400).collect();
    if lines.len() > 3 { text.push('…'); }
    (text, if lines.len() > 1 { 1 } else { 3 })
}

fn clipboard() -> gtk::Clipboard { gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD) }

impl Qs {
    pub fn watch_clipboard(&self) {
        clipboard().connect_local("owner-change", false, |v| {
            let cb = v[0].get::<gtk::Clipboard>().ok()?;
            if qs().cb.skip.replace(false) { return None; } // our own paste from the history
            request_targets(&cb, |cb, names| {
                // password managers mark secrets so they stay out of clipboard histories; copied files
                // are not history items on Windows either
                if names.is_empty() || names.iter().any(|n| n.contains("passwordManagerHint") || n.contains("gnome-copied-files")) {
                    return;
                }
                if names.iter().any(|n| n.starts_with("image/")) {
                    cb.request_image(|_, pb| { if let Some(pb) = pb { qs().clip_add(Item::Image(pb.clone())); } });
                } else if names.iter().any(|n| ["UTF8_STRING", "STRING", "TEXT"].contains(&n.as_str()) || n.starts_with("text/plain")) {
                    cb.request_text(|_, t| { if let Some(t) = t { qs().clip_add(Item::Text(t.to_string())); } });
                }
            });
            None
        });
    }

    fn clip_add(&self, item: Item) {
        if add_item(&mut self.cb.items.borrow_mut(), item) && self.cb.win.borrow().is_some() { self.build_clipboard_list(); }
    }

    pub fn toggle_clipboard(&self) {
        if self.cb.win.borrow().is_some() { return self.close_clipboard(); }
        *self.cb.prev.borrow_mut() = Screen::get().active_window();
        let win = self.popup_window("Clipboard", "cb-window");
        win.set_app_paintable(false); // paint the solid background, as Start does
        win.set_resizable(false);
        win.set_size_request(360, 460);
        let (px, py) = gdk::Display::default().and_then(|d| d.default_seat()).and_then(|s| s.pointer())
            .map(|p| { let (_, x, y) = p.position(); (x, y) }).unwrap_or((0, 0));
        let wa = workarea_at(px, py);
        let pos = ((px - 180).min(wa.x() + wa.width() - 372).max(wa.x() + 12),
                   (py + 12).min(wa.y() + wa.height() - 472).max(wa.y() + 12)); // 12 px from every screen edge
        win.move_(pos.0, pos.1);
        motion::open(&win, Some(pos));
        let bx = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        head.set_margin_start(16);
        head.set_margin_end(10);
        head.set_margin_top(12);
        head.set_margin_bottom(8);
        // icon file not installed yet: no icon rather than a broken one
        if let Ok(pb) = Pixbuf::from_file_at_size(sys::home(".local/share/icons/win11-clipboard.svg"), 20, 20) {
            head.pack_start(&gtk::Image::from_pixbuf(Some(&pb)), false, false, 0);
        }
        let title = css(gtk::Label::new(Some("Clipboard")), &["cb-title"]);
        title.set_xalign(0.0);
        head.pack_start(&title, true, true, 0);
        let clear = css(gtk::Button::with_label("Clear all"), &["cb-clear"]);
        clear.set_can_focus(false);
        clear.connect_clicked(|_| { let q = qs(); q.cb.items.borrow_mut().clear(); q.build_clipboard_list(); });
        head.pack_end(&clear, false, false, 0);
        bx.pack_start(&head, false, false, 0);
        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        let list = gtk::Box::new(gtk::Orientation::Vertical, 6);
        list.set_margin_start(16); // cards line up with the title and with "Clear all"
        list.set_margin_end(16);
        list.set_margin_bottom(16);
        scroll.add(&list);
        bx.pack_start(&scroll, true, true, 0);
        win.add(&bx);
        win.connect_key_press_event(|_, e| { qs().on_clipboard_key(e); glib::Propagation::Stop });
        win.connect_focus_out_event(|_, _| { if !x::media_key_held() { qs().close_clipboard(); } glib::Propagation::Proceed });
        *self.cb.win.borrow_mut() = Some(Ui { win: win.clone(), list, clear, cards: RefCell::default() });
        self.cb.index.set(0);
        self.build_clipboard_list();
        win.show_all();
        let has = !self.cb.items.borrow().is_empty();
        if let Some(u) = self.cb.win.borrow().as_ref() { u.clear.set_visible(has); }
        win.present_with_time(self.xtime());
    }

    fn build_clipboard_list(&self) {
        let ui = self.cb.win.borrow();
        let Some(u) = ui.as_ref() else { return };
        for c in u.list.children() { unsafe { c.destroy() } }
        u.cards.borrow_mut().clear();
        let items = self.cb.items.borrow().clone();
        u.clear.set_visible(!items.is_empty());
        if items.is_empty() {
            let empty = css(gtk::Label::new(Some("You'll see your clipboard history here once you've copied something.")), &["cb-empty"]);
            empty.set_line_wrap(true);
            empty.set_justify(gtk::Justification::Center);
            empty.set_margin_top(40);
            u.list.pack_start(&empty, false, false, 0);
            u.list.show_all();
            return;
        }
        self.cb.index.set(self.cb.index.get().min(items.len() - 1));
        for (i, item) in items.iter().enumerate() {
            let card = css(gtk::Button::new(), &["cb-item"]);
            card.set_can_focus(false);
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let content: gtk::Widget = match item {
                Item::Text(t) => {
                    let (text, rows) = card_text(t);
                    let l = gtk::Label::new(None);
                    // a long link must not seem to have a hyphen where it wraps
                    l.set_markup(&format!("<span insert_hyphens='false'>{}</span>", glib::markup_escape_text(&text)));
                    l.set_xalign(0.0);
                    l.set_yalign(0.0);
                    l.set_line_wrap(true);
                    l.set_line_wrap_mode(gtk::pango::WrapMode::WordChar); // at words, or anywhere for long words
                    l.set_lines(rows);
                    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
                    l.set_max_width_chars(34);
                    l.upcast()
                }
                Item::Image(pb) => {
                    let k = (276.0 / pb.width() as f64).min(110.0 / pb.height() as f64).min(1.0);
                    let img = gtk::Image::from_pixbuf(pb.scale_simple(((pb.width() as f64 * k) as i32).max(1),
                                                                      ((pb.height() as f64 * k) as i32).max(1), InterpType::Bilinear).as_ref());
                    img.set_halign(gtk::Align::Start);
                    img.upcast()
                }
            };
            row.pack_start(&content, true, true, 0);
            let delete = css(gtk::Button::with_label("×"), &["cb-del"]);
            delete.set_can_focus(false);
            delete.set_tooltip_text(Some("Delete"));
            delete.set_valign(gtk::Align::Start);
            delete.connect_clicked(move |_| qs().clip_delete(i));
            row.pack_end(&delete, false, false, 0);
            card.add(&row);
            crate::windows::raise_in(&card, &delete);
            card.connect_clicked(move |_| qs().clip_paste(i));
            u.list.pack_start(&card, false, false, 0);
            u.cards.borrow_mut().push(card);
        }
        drop(ui);
        self.clipboard_highlight();
        if let Some(u) = self.cb.win.borrow().as_ref() { u.list.show_all(); }
    }

    fn clipboard_highlight(&self) {
        if let Some(u) = self.cb.win.borrow().as_ref() {
            for (i, c) in u.cards.borrow().iter().enumerate() {
                let ctx = c.style_context();
                if i == self.cb.index.get() { ctx.add_class("cb-selected"); crate::windows::keep_in_view(c) } else { ctx.remove_class("cb-selected") }
            }
        }
    }

    fn on_clipboard_key(&self, e: &gdk::EventKey) {
        use gdk::keys::constants as k;
        let (kv, n) = (e.keyval(), self.cb.items.borrow().len());
        let i = self.cb.index.get();
        if kv == k::Escape { self.close_clipboard(); }
        else if n > 0 && [k::Down, k::Tab].contains(&kv) { self.cb.index.set((i + 1) % n); self.clipboard_highlight(); }
        else if n > 0 && [k::Up, k::ISO_Left_Tab].contains(&kv) { self.cb.index.set((i + n - 1) % n); self.clipboard_highlight(); }
        else if n > 0 && [k::Return, k::KP_Enter].contains(&kv) { self.clip_paste(i); }
        else if n > 0 && kv == k::Delete { self.clip_delete(i); }
    }

    fn clip_delete(&self, i: usize) {
        let removed = { let mut it = self.cb.items.borrow_mut(); (i < it.len()).then(|| it.remove(i)) };
        if removed.is_some() { self.build_clipboard_list(); }
    }

    fn clip_paste(&self, i: usize) {
        let item = { let mut it = self.cb.items.borrow_mut(); if i >= it.len() { return; } let x = it.remove(i); it.insert(0, x.clone()); x };
        self.cb.skip.set(true);
        match &item { Item::Text(t) => clipboard().set_text(t), Item::Image(pb) => clipboard().set_image(pb) }
        let prev = self.cb.prev.borrow_mut().take();
        self.close_clipboard();
        glib::timeout_add_local_once(Duration::from_millis(60), move || {
            if let Some(p) = &prev { p.activate(qs().xtime()); }
            let cls = prev.map(|p| p.class_group_name().to_lowercase()).unwrap_or_default();
            let terminal = cls.contains("term") || ["kitty", "alacritty", "konsole", "foot", "wezterm"].contains(&cls.as_str());
            glib::timeout_add_local_once(Duration::from_millis(70), move || {
                x::fake_keys(if terminal { &["Control_L", "Shift_L", "v"] } else { &["Control_L", "v"] });
            });
        });
    }

    fn close_clipboard(&self) {
        let u = self.cb.win.borrow_mut().take();
        if let Some(u) = u { motion::close(&u.win, |w| unsafe { w.destroy() }) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history() {
        let mut v = vec![];
        assert!(add_item(&mut v, Item::Text("a".into())));
        assert!(add_item(&mut v, Item::Text("b".into())));
        assert!(add_item(&mut v, Item::Text("a".into())));
        assert!(!add_item(&mut v, Item::Text("  ".into())));
        assert!(v == vec![Item::Text("a".into()), Item::Text("b".into())]);
        for n in 0..40 { add_item(&mut v, Item::Text(n.to_string())); }
        assert_eq!(v.len(), CLIP_MAX);
    }
    #[test]
    fn cards_show_three_rows() {
        assert_eq!(card_text(" one long line "), ("one long line".into(), 3));
        assert_eq!(card_text("a\r\n\n\tb"), ("a\n    b".into(), 1));
        assert_eq!(card_text("1\n2\n3\n4"), ("1\n2\n3…".into(), 1));
    }
    #[test]
    fn pictures_stay_within_their_budget() {
        let pic = |side, colour| {
            let pb = Pixbuf::new(gtk::gdk_pixbuf::Colorspace::Rgb, true, 8, side, side).unwrap();
            pb.fill(colour);
            Item::Image(pb)
        };
        let mut v = vec![Item::Text("kept".into())];
        for c in 0..10 { assert!(add_item(&mut v, pic(1500, c))); }          // 9 MB each: only the newest 7 fit in 64 MB
        let n = v.iter().filter(|i| matches!(i, Item::Image(_))).count();
        assert!(n == 7 && v.len() == 8 && v.iter().map(image_bytes).sum::<usize>() <= CLIP_IMAGE_BYTES, "{n} pictures");
        assert!(!add_item(&mut v, pic(5000, 0)));                            // 100 MB: not kept
        assert!(v.contains(&Item::Text("kept".into())));
        add_item(&mut v, pic(1500, 9));                                       // the same picture again: no second card
        assert_eq!(v.len(), 8);
    }
}
