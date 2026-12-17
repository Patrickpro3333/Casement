#!/bin/bash
# Starts a real Casement session on a virtual screen and films it: the desktop, the Start menu, quick settings and
# Task View. Run as the test user inside dbus-run-session (so the commands reach the session's apps):
#   visual.sh xfce|lxqt NAME     -> /tmp/NAME-desktop.png, -start.png, -quick.png, NAME.webm
mode=$1 name=$2
pass=0 fail=0
ok() { if eval "$2"; then echo "  ok    $1"; pass=$((pass + 1)); else echo "  FAIL  $1"; fail=$((fail + 1)); fi; }
shot() { python3 -c "
import gi; gi.require_version('Gdk', '3.0'); from gi.repository import Gdk
r = Gdk.get_default_root_window(); Gdk.pixbuf_get_from_window(r, 0, 0, r.get_width(), r.get_height()).savev('$1', 'png', [], [])"; }
running() { pgrep -u "$(id -u)" -x "$1" >/dev/null; }

export DISPLAY=:5
Xvfb :5 -screen 0 1920x1080x24 >/dev/null 2>&1 & sleep 2
if [[ $mode == lxqt ]]; then startlxqt > /tmp/session.log 2>&1 &
else /usr/local/bin/casement-session > /tmp/session.log 2>&1 &   # the "Casement" choice on the sign-in screen
fi
for _ in $(seq 60); do sleep 1; [[ ! -e ~/.config/autostart/casement-first-run.desktop ]] && running xfce4-panel && break; done
sleep 8   # the first-run setup rebuilds the taskbar
ok "window manager: xfwm4"                 'running xfwm4'
ok "Casement taskbar running"              'running xfce4-panel'
[[ $mode == lxqt ]] && ok "LXQt's own panel and window manager off" '! running lxqt-panel && ! running openbox'
ok "Start menu app running"                'pgrep -u "$(id -u)" -f win11-quick-settings >/dev/null'
ok "first-run settings applied"            '[ ! -e ~/.config/autostart/casement-first-run.desktop ]'

# two windows, so the taskbar and Task View have something to show
(xfce4-terminal >/dev/null 2>&1 &); (thunar >/dev/null 2>&1 &); sleep 4
ffmpeg -loglevel error -f x11grab -framerate 12 -video_size 1920x1080 -i :5 -t 26 \
       -vf scale=1280:720 -c:v libvpx -b:v 1500k -an /tmp/$name.webm &
rec=$!
sleep 2;  shot /tmp/$name-desktop.png
python3 - > /tmp/$name-windows.txt <<'PY'   # every mapped window, bottom to top, to explain anything odd on screen
from Xlib import X, display
d = display.Display()
def walk(w, depth):
    for c in w.query_tree().children:
        a = c.get_attributes()
        if a.map_state != X.IsViewable: continue
        g = c.get_geometry(); t = c.translate_coords(d.screen().root, 0, 0)
        try: cls = c.get_wm_class()
        except Exception: cls = None
        print(f"{'  ' * depth}{hex(c.id)} {g.width}x{g.height}+{-t.x}+{-t.y} override={a.override_redirect} class={cls} name={c.get_wm_name()!r}")
        if depth < 1: walk(c, depth + 1)
walk(d.screen().root, 0)
PY
~/.local/bin/win11 --start;    sleep 4; shot /tmp/$name-start.png
~/.local/bin/win11 --start;    sleep 2
~/.local/bin/win11 --toggle;   sleep 4; shot /tmp/$name-quick.png
~/.local/bin/win11 --toggle;   sleep 2
~/.local/bin/win11 --taskview; sleep 5
~/.local/bin/win11 --taskview; sleep 2
wait $rec
ok "video recorded"                        '[ -s /tmp/$name.webm ]'
echo "  == session: $pass passed, $fail failed"
