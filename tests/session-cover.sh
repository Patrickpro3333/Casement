#!/bin/bash
# Tests for session-cover on a nested X server (Xephyr :7). Usage: bash tests/session-cover.sh [path to session-cover]
# Shows a small extra window on the desktop for about 40 seconds. Build first: cargo build --release --examples
S=$(dirname "$(readlink -f "$0")"); T=$S/../rust/target/release; C=${1:-$T/session-cover}; FAKE=$T/examples/session-cover-fake
ERR=$(mktemp)
F() { "$FAKE" "$@" 2>>$ERR; }
cover_log() { journalctl -t session-cover --since "-${1}s" -o cat --no-pager | grep "complete after" | tail -1; }
DISPLAY=:0 Xephyr :7 -screen 800x500 -background none -nolisten tcp >/dev/null 2>&1 & XP=$!; sleep 1.5; export DISPLAY=:7

echo "== sign-in hand-over"
$C --wait >/dev/null 2>>$ERR & WP=$!; sleep 0.8
"$FAKE" greeter >/dev/null 2>>$ERR & G=$!; sleep 1.5
echo "1. waiting during sign-in: $(kill -0 $WP 2>/dev/null && echo yes || echo NO), covers on screen: $(F count) (want 0)"
kill $G; sleep 0.3; echo "2. greeter closed: covers on screen $(F count) (want 1)"
$C 2>>$ERR; echo "3. second cover from the session start: exit $?, covers now: $(F count) (want 1)"
"$FAKE" window 2>>$ERR & WW=$!; sleep 0.3; echo "4. a window opens meanwhile: $(F top)"
"$FAKE" desktop 0 0 2>>$ERR & DK=$!; sleep 2.5
echo "5. desktop up, 2.5 s later: covers $(F count) (want 0), cover process $(kill -0 $WP 2>/dev/null && echo STILL RUNNING || echo exited)"
echo "   $(cover_log 10)"
kill $WW $DK 2>/dev/null; wait $DK 2>/dev/null

echo "== when the cover goes (the desktop runs in its own cgroup, like the login session)"
for case in "0 0 ready-at-once ~0.9" "3 0 draws-for-3s ~3.8" "0 3 busy-for-3s ~3.8" "0 inf never-settles 15.0"; do
    set -- $case
    $C 2>>$ERR
    systemd-run --user --scope -q --unit=covertest-$RANDOM "$FAKE" desktop $1 $2 2>>$ERR & DK=$!
    for i in $(seq 1 200); do sleep 0.1; [ "$(F count)" = 0 ] && break; done
    echo "$3 (want complete after $4 s): $(cover_log 20 | grep -o 'complete after [^;]*')"
    pkill -f "session-cover-fake desktop"; pkill -f 'while :; do :; done'; wait $DK 2>/dev/null; sleep 0.3
done

echo "== another desktop picked on the sign-in screen: the cover goes once a window manager other than xfwm4 starts"
for wm in Openbox Xfwm4; do
    $C 2>>$ERR
    "$FAKE" wm $wm 2>>$ERR & WMP=$!; sleep 2
    echo "$wm: covers 2 s later: $(F count) (want $([ $wm = Xfwm4 ] && echo '1: it waits for the desktop' || echo 0))"
    kill $WMP; pkill -f "^$C\$"; wait $WMP 2>/dev/null; sleep 0.3
done
echo "   $(journalctl -t session-cover --since -10s -o cat --no-pager | grep -o 'another desktop[^)]*' | tail -1)"

echo "== sign-in order: cover first, then the real window manager (xfwm4), then the desktop opens under the cover"
$C 2>>$ERR
xfwm4 --display=:7 --compositor=on --sm-client-disable >/dev/null 2>&1 & WM=$!; sleep 1
"$FAKE" managed-desktop 2>>$ERR & DK=$!; sleep 0.5
echo "7. screen shows: $(F screen)"
kill $DK $WM 2>/dev/null; pkill -f "^$C\$"; wait $DK $WM 2>/dev/null; sleep 0.3

echo "== the X server ends while the cover waits"
$C --wait >/dev/null 2>&1 & WP2=$!; sleep 0.8; kill $XP; wait $XP 2>/dev/null; sleep 0.5
echo "6. cover process $(kill -0 $WP2 2>/dev/null && echo STILL RUNNING || echo exited)"
echo "errors: $(grep -c . $ERR)"; head -3 $ERR; rm -f $ERR
