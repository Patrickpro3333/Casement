# Test helper on a nested X server: plays the greeter and the desktop, and checks the cover's behaviour.
import os, subprocess, sys, time
from Xlib import X, Xatom, display
d = display.Display(); s = d.screen(); root = s.root; W, H = s.width_in_pixels, s.height_in_pixels
COVER = d.intern_atom("_WIN11_SESSION_COVER")


def cover():
    return getattr(root.get_full_property(COVER, Xatom.WINDOW), "value", [0])[0]


cmd = sys.argv[1]
if cmd == "greeter":   # a full-screen window, kept until this process is killed
    w = root.create_window(0, 0, W, H, 0, s.root_depth, background_pixel=0x3060a0); w.map(); d.sync()
    time.sleep(3600)
elif cmd == "top":   # is the cover the topmost mapped window?
    kids = [k for k in root.query_tree().children if k.get_attributes().map_state == X.IsViewable]
    print("cover on top" if kids and kids[-1].id == cover() else "NOT on top")
elif cmd == "count":   # how many full-screen override-redirect windows are mapped
    print(sum(1 for k in root.query_tree().children if k.get_attributes().map_state == X.IsViewable
              and k.get_attributes().override_redirect and k.get_geometry().width == W))
elif cmd == "window":   # an ordinary window that maps later (should end up under the cover)
    w = root.create_window(100, 100, 300, 200, 0, s.root_depth, background_pixel=0xff0000); w.map(); d.sync(); time.sleep(3600)
elif cmd == "desktop":   # compositor selection + a desktop and a dock window in _NET_CLIENT_LIST;
    # draws for argv[2] s and keeps its CPU busy for argv[3] s ("inf" = always)
    draw, burn = float(sys.argv[2]), sys.argv[3]
    if burn != "0":
        subprocess.Popen(["sh", "-c", "while :; do :; done"] if burn == "inf" else ["timeout", burn, "sh", "-c", "while :; do :; done"])
    owner = root.create_window(0, 0, 1, 1, 0, s.root_depth); owner.set_selection_owner(d.intern_atom("_NET_WM_CM_S0"), X.CurrentTime)
    from Xlib.ext import composite   # like xfwm4: windows draw off-screen, so drawing under the cover still counts
    d.composite_query_version(); root.composite_redirect_subwindows(composite.RedirectAutomatic)
    T = d.intern_atom("_NET_WM_WINDOW_TYPE"); ws = []
    for kind in ("_NET_WM_WINDOW_TYPE_DESKTOP", "_NET_WM_WINDOW_TYPE_DOCK"):
        w = root.create_window(0, 0, 200, 100, 0, s.root_depth, background_pixel=0x202020)
        w.change_property(T, Xatom.ATOM, 32, [d.intern_atom(kind)])
        w.change_property(d.intern_atom("_NET_WM_PID"), Xatom.CARDINAL, 32, [os.getpid()]); w.map(); ws.append(w)
    root.change_property(d.intern_atom("_NET_CLIENT_LIST"), Xatom.WINDOW, 32, [w.id for w in ws]); d.sync()
    t = time.monotonic(); i = 0
    while time.monotonic() - t < draw:   # repaint the desktop window 10 times a second
        i += 1; ws[0].change_attributes(background_pixel=0x202020 + (i % 2) * 0x404040); ws[0].clear_area(); d.sync(); time.sleep(0.1)
    time.sleep(3600)
elif cmd == "managed-desktop":   # for a real window manager: a grey desktop and a red taskbar at the bottom (no compositor of its own)
    T = d.intern_atom("_NET_WM_WINDOW_TYPE"); ws = []
    for kind, geo, colour in (("DESKTOP", (0, 0, W, H), 0x404040), ("DOCK", (0, H - 48, W, 48), 0xff0000)):
        w = root.create_window(*geo, 0, s.root_depth, background_pixel=colour)
        w.change_property(T, Xatom.ATOM, 32, [d.intern_atom("_NET_WM_WINDOW_TYPE_" + kind)])
        w.change_property(d.intern_atom("_NET_WM_PID"), Xatom.CARDINAL, 32, [os.getpid()]); w.map(); ws.append(w)
    d.sync(); time.sleep(3600)
