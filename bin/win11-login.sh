#!/usr/bin/env bash
# Windows 11-style login screen (lightdm-webkit2-greeter + the "win11" theme).
#   sudo win11-login.sh install   copy the theme and select it in the greeter's config
#   sudo win11-login.sh rollback  put back the login page from before the last install
#   sudo win11-login.sh enable    use it as the login screen, from the next sign-out on
#   sudo win11-login.sh disable   go back to the standard GTK login screen
#   sudo win11-login.sh fast-boot [N]  show the boot menu for N seconds (default 1) instead of 5
#   sudo win11-login.sh boot-splash    Windows-style boot screen (maker logo + spinner, no end animation)
#   sudo win11-login.sh seamless       keep the "Welcome" screen up until the desktop draws, instead of black
#
# LightDM reads lightdm.conf only when it starts, so changing greeter-session
# alone shows the old login screen until a restart. But it looks up the
# greeter's .desktop file each time it shows a login screen, searching
# lightdm/greeters before xgreeters, so "enable" also puts a launcher named
# like the old greeter there that starts the new one.
set -euo pipefail

SRC=$(getent passwd "${SUDO_USER:-$USER}" | cut -d: -f6)/.local/share/xfce-win11/lightdm-theme/win11   # run with sudo: your home
DST=/usr/share/lightdm-webkit/themes/win11
WK=/etc/lightdm/lightdm-webkit2-greeter.conf
LD=/etc/lightdm/lightdm.conf
OVERRIDE=/usr/share/lightdm/greeters/lightdm-gtk-greeter.desktop

[[ $EUID -eq 0 ]] || { echo "run it with sudo"; exit 1; }

case "${1:-}" in
  install)
    # copy next to the live page first, then swap, so a failed copy never
    # leaves the login screen without its page; the old one stays as .prev
    rm -rf "$DST.new"
    install -d -m 755 "$DST.new"
    cp -rL "$SRC"/. "$DST.new"/   # -L: real files, not the links link.sh made (the greeter can't read your home)
    rm -f "$DST.new/mock.js"     # browser-preview stand-in only
    chmod -R a+rX "$DST.new"
    if [[ -d $DST ]]; then rm -rf "$DST.prev"; mv "$DST" "$DST.prev"; fi
    mv "$DST.new" "$DST"
    sed -i 's/^webkit_theme *=.*/webkit_theme        = win11/' "$WK"
    # The greeter's "theme error" dialog can cover the login screen and lock you
    # out; the theme catches its own errors and recovers, so turn the dialog off.
    sed -i 's/^detect_theme_errors *=.*/detect_theme_errors = false/' "$WK"
    grep -n '^webkit_theme\|^detect_theme_errors' "$WK"
    ;;
  rollback)
    [[ -d $DST.prev ]] || { echo "no earlier login page to go back to"; exit 1; }
    rm -rf "$DST.bad"; mv "$DST" "$DST.bad"; mv "$DST.prev" "$DST"
    echo "restored the previous login page (the newer one is in $DST.bad)"
    ;;
  enable)
    [[ -f $LD.before-win11 ]] || cp -a "$LD" "$LD.before-win11"
    sed -i 's/^greeter-session=.*/greeter-session=lightdm-webkit2-greeter/' "$LD"
    grep -n '^greeter-session' "$LD"
    install -d -m 755 "$(dirname "$OVERRIDE")"
    cat > "$OVERRIDE" <<'EOF'
[Desktop Entry]
Name=Windows 11-style login screen
Comment=Added by win11-login.sh so the running LightDM uses it without a restart
Exec=lightdm-webkit2-greeter
Type=Application
EOF
    chmod 644 "$OVERRIDE"
    echo "added $OVERRIDE"
    ;;
  disable)
    sed -i 's/^greeter-session=.*/greeter-session=lightdm-gtk-greeter/' "$LD"
    grep -n '^greeter-session' "$LD"
    rm -f "$OVERRIDE"
    rmdir --ignore-fail-on-non-empty "$(dirname "$OVERRIDE")" "$(dirname "$(dirname "$OVERRIDE")")" 2>/dev/null || true
    ;;
  fast-boot)
    # Limine's menu wait; 1 s still leaves time to press a key and pick a snapshot
    SECS=${2:-1}
    BOOTCONF=/boot/limine.conf
    [[ -f $BOOTCONF ]] || { echo "no $BOOTCONF"; exit 1; }
    [[ -f $BOOTCONF.before-win11 ]] || cp "$BOOTCONF" "$BOOTCONF.before-win11"  # /boot is FAT: plain copy
    if grep -q '^[[:space:]]*timeout:' "$BOOTCONF"; then
      sed -i "s/^\\([[:space:]]*timeout:[[:space:]]*\\).*/\\1$SECS/" "$BOOTCONF"
    else
      sed -i "1i timeout: $SECS" "$BOOTCONF"
    fi
    grep -n '^[[:space:]]*timeout:' "$BOOTCONF"
    ;;
  boot-splash)
    # CachyOS's animated splash plays a ~3 s end animation that the login screen
    # waits for; the bgrt theme (firmware logo + spinner, like Windows) has none.
    plymouth-set-default-theme -R bgrt
    plymouth-set-default-theme
    ;;
  seamless)
    # X normally paints its screen black when the login screen closes; with
    # "-background none" it leaves the last picture (Welcome) until the desktop
    # draws over it. LightDM reads this at its next start (a restart).
    [[ -f $LD.before-win11 ]] || cp -a "$LD" "$LD.before-win11"
    if grep -q '^xserver-command=' "$LD"; then
      sed -i 's/^xserver-command=.*/xserver-command=X -background none/' "$LD"
    else
      sed -i '/^greeter-session=/a xserver-command=X -background none' "$LD"
    fi
    grep -n '^greeter-session\|^xserver-command' "$LD"
    ;;
  *)
    echo "usage: sudo $0 install|rollback|enable|disable|fast-boot [N]|boot-splash|seamless"
    exit 2
    ;;
esac
