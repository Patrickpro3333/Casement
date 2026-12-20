#!/bin/bash
# Checks a fresh Casement install, as the user who installed it (see inside.sh).
pass=0 fail=0
ok() { if eval "$2"; then echo "  ok    $1"; pass=$((pass + 1)); else echo "  FAIL  $1"; fail=$((fail + 1)); fi; }
plugins() { ls /usr/lib/xfce4/panel/plugins /usr/lib64/xfce4/panel/plugins /usr/lib/*/xfce4/panel/plugins 2>/dev/null; }
ok "Start menu app built and linked"  '[ "$(readlink -f ~/.local/bin/win11-quick-settings)" = "$HOME/Casement/rust/target/release/win11-quick-settings" ]'
ok "all of Casement's programs linked" '[ "$(ls ~/Casement/rust/src/bin/*.rs | wc -l)" -le "$(find ~/.local/bin -lname "$HOME/Casement/rust/target/release/*" | wc -l)" ]'
ok "Casement sign-in choice"          'grep -q casement-session /usr/share/xsessions/casement.desktop && [ -x /usr/local/bin/casement-session ]'
ok "first-run settings queued"        '[ -f ~/.config/autostart/casement-first-run.desktop ]'
ok "Fluent theme (window + apps)"     '[ -d ~/.themes/Fluent-round-Dark/gtk-3.0 ] && [ -d ~/.themes/Fluent-round-Dark/xfwm4 ]'
ok "Win11 icons + Fluent icons"       '[ -d ~/.local/share/icons/Win11-dark ] && [ -f ~/.local/share/icons/Casement-Fluent/symbolic/system-search-symbolic.svg ]'
ok "We10XOS cursors"                  '[ -d ~/.local/share/icons/We10XOS-cursors ] || [ -d ~/.icons/We10XOS-cursors ]'
ok "Selawik font"                     'fc-list | grep -q -i selawik'
ok "battery/brightness plugin"        'plugins | grep -q libgenmon'
if plugins | grep -q 'libsystray.so.before-casement'; then echo "  info  tray: patched (^ on the left)"
else echo "  info  tray: standard (^ on the right)"; fi
if plugins | grep -q 'libdocklike.so.before-casement'; then echo "  info  Docklike: patched build installed"
elif plugins | grep -q libdocklike.so; then echo "  info  Docklike: standard (system too old for the patch)"
else echo "  info  Docklike: not available, plain launchers stand in"; fi
dbus-run-session -- bash -c '"$HOME/.local/bin/casement-setup" > /tmp/setup.log 2>&1
    xfconf-query -c xfce4-panel -p /panels/panel-1/plugin-ids | tail -n +3 | tr "\n" " " > /tmp/ids
    xfconf-query -c xfce4-keyboard-shortcuts -p "/commands/custom/<Alt>Tab" > /tmp/alttab' 2>/dev/null
ok "taskbar built by casement-setup"  'grep -q "^20 32 22 31 " /tmp/ids && grep -q " 23 24 25 " /tmp/ids'
ok "Alt+Tab runs Casement"            'grep -q "win11 --alttab" /tmp/alttab'
ok "app's libraries load"             '! ldd ~/.local/bin/win11-quick-settings ~/.local/bin/session-cover | grep -q "not found"'
ok "Rust tests"                        'PATH=$HOME/.cargo/bin:$PATH cargo test --release --locked --quiet --manifest-path ~/Casement/rust/Cargo.toml > /tmp/t.log 2>&1' ||
    grep -E "FAILED|panicked|error" /tmp/t.log | head -3 | sed 's/^/          /'
echo "  == $pass passed, $fail failed"
[ "$fail" = 0 ]
