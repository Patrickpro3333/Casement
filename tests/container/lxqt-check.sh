#!/bin/bash
# LXQt mode (after install.sh --lxqt): LXQt's files point at Casement's parts (visual.sh then runs the session).
pass=0 fail=0
ok() { if eval "$2"; then echo "  ok    $1"; pass=$((pass + 1)); else echo "  FAIL  $1"; fail=$((fail + 1)); fi; }
c=~/.config
ok "LXQt set to use xfwm4"              'grep -q "^window_manager=xfwm4" $c/lxqt/session.conf'
ok "LXQt panel off, Casement's on"      'grep -q "^Hidden=true" $c/autostart/lxqt-panel.desktop && grep -q "^Exec=xfce4-panel" $c/autostart/casement-taskbar.desktop'
ok "Casement's 26 shortcuts in LXQt"    '[ "$(grep -c "^Comment=Casement --" $c/lxqt/globalkeyshortcuts.conf)" = 26 ]'
ok "GTK and Qt apps get the look"       'grep -q "Fluent-round-Dark" $c/gtk-3.0/settings.ini && grep -q "icon_theme=Casement-Fluent" $c/lxqt/lxqt.conf'
echo "  == LXQt: $pass passed, $fail failed"
