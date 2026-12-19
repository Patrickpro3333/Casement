//! Puts the desktop wallpaper on the X root window (and in _XROOTPMAP_ID, which the compositor paints where no window
//! is). Run at sign-in (casement-session), so the moments between the welcome screen closing and the desktop drawing
//! show the wallpaper instead of black. Usage: root-wallpaper [image]
use gtk::gdk::prelude::GdkContextExt;
use gtk::gdk_pixbuf::Pixbuf;
use std::ffi::CString;
use std::os::raw::{c_int, c_uchar, c_ulong};
use std::ptr;
use x11::xlib;

/// The first `last-image` in xfdesktop's settings that exists (the first monitor's, workspace 0).
fn wallpaper(xml: &str) -> Option<String> {
    xml.split("<property ").skip(1).find_map(|tag| {
        let tag = &tag[..tag.find('>')?];
        if attr(tag, "name")? != "last-image" { return None; }
        let v = attr(tag, "value")?;
        std::path::Path::new(&v).is_file().then_some(v)
    })
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let start = tag.find(&format!("{name}=\""))? + name.len() + 2;
    let v = &tag[start..start + tag[start..].find('"')?];
    Some(v.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"))
}

unsafe extern "C" fn ignore(_: *mut xlib::Display, _: *mut xlib::XErrorEvent) -> c_int { 0 } // a stale old pixmap is not fatal

fn main() {
    let path = std::env::args().nth(1).or_else(|| {
        let home = std::env::var("HOME").ok()?;
        wallpaper(&std::fs::read_to_string(format!("{home}/.config/xfce4/xfconf/xfce-perchannel-xml/xfce4-desktop.xml")).ok()?)
    });
    let Some(path) = path else { return };
    let Ok(pb) = Pixbuf::from_file(&path) else { return };
    unsafe {
        let d = xlib::XOpenDisplay(ptr::null());
        if d.is_null() { return; }
        xlib::XSetErrorHandler(Some(ignore));
        let s = xlib::XDefaultScreen(d);
        let root = xlib::XDefaultRootWindow(d);
        let (w, h) = (xlib::XDisplayWidth(d, s), xlib::XDisplayHeight(d, s));
        if xlib::XDefaultDepth(d, s) != 24 { return; } // the pixel layout below is for 24-bit colour

        // zoom to fill the screen, centred (xfdesktop's "Zoomed"), drawn into BGRX memory as X wants it
        let Ok(mut surf) = cairo::ImageSurface::create(cairo::Format::Rgb24, w, h) else { return };
        {
            let cr = cairo::Context::new(&surf).unwrap();
            let k = (w as f64 / pb.width() as f64).max(h as f64 / pb.height() as f64);
            cr.translate((w as f64 - pb.width() as f64 * k) / 2.0, (h as f64 - pb.height() as f64 * k) / 2.0);
            cr.scale(k, k);
            cr.set_source_pixbuf(&pb, 0.0, 0.0);
            cr.source().set_filter(cairo::Filter::Good);
            let _ = cr.paint();
        }
        surf.flush();
        let stride = surf.stride();
        let mut data = surf.data().unwrap();

        let pix = xlib::XCreatePixmap(d, root, w as u32, h as u32, 24);
        let img = xlib::XCreateImage(d, xlib::XDefaultVisual(d, s), 24, xlib::ZPixmap, 0, data.as_mut_ptr() as *mut _,
                                     w as u32, h as u32, 32, stride);
        xlib::XPutImage(d, pix, xlib::XDefaultGC(d, s), img, 0, 0, 0, 0, w as u32, h as u32);
        (*img).data = ptr::null_mut(); // the memory is cairo's
        xlib::XFree(img as *mut _);

        // free the picture an earlier run left behind (the usual _XROOTPMAP_ID / ESETROOT_PMAP_ID handshake)
        let atom = |n: &str| { let c = CString::new(n).unwrap(); xlib::XInternAtom(d, c.as_ptr(), 0) };
        let (xroot, eroot) = (atom("_XROOTPMAP_ID"), atom("ESETROOT_PMAP_ID"));
        let (mut t, mut fmt, mut n, mut rest, mut prop) = (0, 0, 0, 0, ptr::null_mut::<c_uchar>());
        if xlib::XGetWindowProperty(d, root, eroot, 0, 1, 0, xlib::XA_PIXMAP, &mut t, &mut fmt, &mut n, &mut rest, &mut prop) == 0
            && n == 1 && !prop.is_null()
        {
            let old = *(prop as *const c_ulong);
            if old != 0 { xlib::XKillClient(d, old); }
        }
        if !prop.is_null() { xlib::XFree(prop as *mut _); }

        let val: c_ulong = pix;
        for a in [xroot, eroot] {
            xlib::XChangeProperty(d, root, a, xlib::XA_PIXMAP, 32, xlib::PropModeReplace, &val as *const c_ulong as *const c_uchar, 1);
        }
        xlib::XSetWindowBackgroundPixmap(d, root, pix);
        xlib::XClearWindow(d, root);
        xlib::XSetCloseDownMode(d, xlib::RetainPermanent); // the picture outlives this program
        xlib::XSync(d, 0);
        xlib::XCloseDisplay(d);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_wallpaper() {
        let xml = r#"<channel><property name="backdrop" type="empty"><property name="last-image" type="string" value="/no/such.png"/>
            <property name="last-image" type="string" value="/etc/hostname"/></property></channel>"#;
        assert_eq!(super::attr(r#"x name="a&amp;b""#, "name").as_deref(), Some("a&b"));
        if std::path::Path::new("/etc/hostname").is_file() { assert_eq!(super::wallpaper(xml).as_deref(), Some("/etc/hostname")); }
    }
}
