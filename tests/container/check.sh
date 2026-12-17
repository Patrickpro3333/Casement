#!/bin/bash
# Checks a fresh Casement install, as the user who installed it (see inside.sh).
pass=0 fail=0
ok() { if eval "$2"; then echo "  ok    $1"; pass=$((pass + 1)); else echo "  FAIL  $1"; fail=$((fail + 1)); fi; }
plugins() { ls /usr/lib/xfce4/panel/plugins /usr/lib64/xfce4/panel/plugins /usr/lib/*/xfce4/panel/plugins 2>/dev/null; }
ok "Start menu app linked"            '[ "$(readlink -f ~/.local/bin/win11-quick-settings)" = "$HOME/Casement/bin/win11-quick-settings" ]'
ok "Casement sign-in choice"          'grep -q casement-session /usr/share/xsessions/casement.desktop && [ -x /usr/local/bin/casement-session ]'
ok "first-run settings queued"        '[ -f ~/.config/autostart/casement-first-run.desktop ]'
ok "Fluent theme (window + apps)"     '[ -d ~/.themes/Fluent-round-Dark/gtk-3.0 ] && [ -d ~/.themes/Fluent-round-Dark/xfwm4 ]'
ok "Win11 icons"                      '[ -d ~/.local/share/icons/Win11-dark ]'
ok "We10XOS cursors"                  '[ -d ~/.local/share/icons/We10XOS-cursors ] || [ -d ~/.icons/We10XOS-cursors ]'
ok "Selawik font"                     'fc-list | grep -q -i selawik'
ok "battery/brightness plugin"        'plugins | grep -q libgenmon'
if plugins | grep -q 'libdocklike.so.before-casement'; then echo "  info  Docklike: patched build installed"
elif plugins | grep -q libdocklike.so; then echo "  info  Docklike: standard (system too old for the patch)"
else echo "  info  Docklike: not available, plain launchers stand in"; fi
dbus-run-session -- bash -c '"$HOME/.local/bin/casement-setup" > /tmp/setup.log 2>&1
    xfconf-query -c xfce4-panel -p /panels/panel-1/plugin-ids | tail -n +3 | tr "\n" " " > /tmp/ids
    xfconf-query -c xfce4-keyboard-shortcuts -p "/commands/custom/<Alt>Tab" > /tmp/alttab' 2>/dev/null
ok "taskbar built by casement-setup"  'grep -q "^20 32 22 31 " /tmp/ids && grep -q " 23 24 25 " /tmp/ids'
ok "Alt+Tab runs Casement"            'grep -q "win11 --alttab" /tmp/alttab'
cat > /tmp/libs.py <<'PY'
import gi
for name, version in (("Gtk", "3.0"), ("Wnck", "3.0"), ("GdkX11", "3.0")):
    gi.require_version(name, version)
from gi.repository import Gtk, Wnck, GdkX11
import cairo, Xlib
PY
ok "app's libraries load"             'xvfb-run -a python3 /tmp/libs.py'
for t in ~/Casement/tests/test_*.py; do
    ok "test $(basename "$t")"         "xvfb-run -a python3 -I '$t' > /tmp/t.log 2>&1 && ! grep -q '^FAIL' /tmp/t.log" ||
        grep -E '^FAIL|Error|error' /tmp/t.log | head -3 | sed 's/^/          /'
done
echo "  == $pass passed, $fail failed"
[ "$fail" = 0 ]
