#!/bin/bash
# No black screens at startup, system part: keeps the boot splash until the sign-in screen takes over (needs both
# files below), and installs the sign-in theme's fade-in. Run: sudo bash install.sh [theme-only | undo]
# The Welcome cover (session-cover, started by casement-session at sign-in) needs no root.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
theme=$here/../lightdm-theme/win11
unit=/etc/systemd/system/lightdm.service.d/50-keep-splash.conf
vt=/etc/xdg/lightdm/lightdm.conf.d/50-splash-vt.conf
if [ "${1:-}" = undo ]; then
  rm -f "$unit" "$vt"
  rmdir --ignore-fail-on-non-empty "$(dirname "$unit")" "$(dirname "$vt")"
  systemctl daemon-reload
  echo "splash hand-over removed (theme: copy win11.before-fade-in back to /usr/share/lightdm-webkit/themes/win11)"
  exit 0
fi
install -m644 "$theme/style.css" "$theme/greeter.js" /usr/share/lightdm-webkit/themes/win11/
if [ "${1:-}" != theme-only ]; then
  install -D -m644 "$here/lightdm-keep-splash.conf" "$unit"
  install -D -m644 "$here/lightdm-splash-vt.conf" "$vt"
  systemctl daemon-reload
fi
echo done
