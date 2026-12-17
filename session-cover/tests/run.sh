#!/bin/bash
# Tests for session-cover on a nested X server (Xephyr :7). Usage: bash run.sh [path to session-cover]
# Shows a small extra window on the desktop for about 40 seconds.
S=$(dirname "$(readlink -f "$0")"); C=${1:-$S/../session-cover}; ERR=$(mktemp)
F() { python3 -I $S/fake.py "$@" 2>>$ERR; }
cover_log() { journalctl -t session-cover --since "-${1}s" -o cat --no-pager | grep "complete after" | tail -1; }
DISPLAY=:0 Xephyr :7 -screen 800x500 -background none -nolisten tcp >/dev/null 2>&1 & XP=$!; sleep 1.5; export DISPLAY=:7

echo "== sign-in hand-over"
python3 -I $C --wait >/dev/null 2>>$ERR & WP=$!; sleep 0.8
python3 -I $S/fake.py greeter >/dev/null 2>>$ERR & G=$!; sleep 1.5
echo "1. waiting during sign-in: $(kill -0 $WP 2>/dev/null && echo yes || echo NO), covers on screen: $(F count) (want 0)"
kill $G; sleep 0.3; echo "2. greeter closed: covers on screen $(F count) (want 1)"
python3 -I $C 2>>$ERR; echo "3. second cover from .xprofile: exit $?, covers now: $(F count) (want 1)"
python3 -I $S/fake.py window 2>>$ERR & WW=$!; sleep 0.3; echo "4. a window opens meanwhile: $(F top)"
python3 -I $S/fake.py desktop 0 0 2>>$ERR & DK=$!; sleep 2.5
echo "5. desktop up, 2.5 s later: covers $(F count) (want 0), cover process $(kill -0 $WP 2>/dev/null && echo STILL RUNNING || echo exited)"
echo "   $(cover_log 10)"
kill $WW $DK 2>/dev/null; wait $DK 2>/dev/null

echo "== when the cover goes (the desktop runs in its own cgroup, like the login session)"
for case in "0 0 ready-at-once ~0.9" "3 0 draws-for-3s ~3.8" "0 3 busy-for-3s ~3.8" "0 inf never-settles 15.0"; do
    set -- $case
    python3 -I $C 2>>$ERR
    systemd-run --user --scope -q --unit=covertest-$RANDOM python3 -I $S/fake.py desktop $1 $2 2>>$ERR & DK=$!
    for i in $(seq 1 200); do sleep 0.1; [ "$(F count)" = 0 ] && break; done
    echo "$3 (want complete after $4 s): $(cover_log 20 | grep -o 'complete after [^;]*')"
    pkill -f "fake.py desktop"; pkill -f 'while :; do :; done'; wait $DK 2>/dev/null; sleep 0.3
done

echo "== sign-in order: cover first, then the real window manager (xfwm4), then the desktop opens under the cover"
python3 -I $C 2>>$ERR
xfwm4 --display=:7 --compositor=on --sm-client-disable >/dev/null 2>&1 & WM=$!; sleep 1
python3 -I $S/fake.py managed-desktop 2>>$ERR & DK=$!; sleep 0.5
echo "7. screen shows: $(python3 -I -c "
from Xlib import X, display; d = display.Display(); s = d.screen(); r = s.root; W, H = s.width_in_pixels, s.height_in_pixels
at = lambda x, y: r.get_image(x, y, 1, 1, X.ZPixmap, 0xFFFFFFFF).data[2::-1].hex()
print('DESKTOP OVER THE COVER' if at(W // 2, H // 3) == '404040' or at(W // 2, H - 24) == 'ff0000' else 'the cover (want this)')")"
kill $DK $WM 2>/dev/null; pkill -f "^python3 -I $C\$"; wait $DK $WM 2>/dev/null; sleep 0.3

echo "== the X server ends while the cover waits"
python3 -I $C --wait >/dev/null 2>&1 & WP2=$!; sleep 0.8; kill $XP; wait $XP 2>/dev/null; sleep 0.5
echo "6. cover process $(kill -0 $WP2 2>/dev/null && echo STILL RUNNING || echo exited)"
echo "errors: $(grep -c Error $ERR)"; grep -m3 Error $ERR; rm -f $ERR
