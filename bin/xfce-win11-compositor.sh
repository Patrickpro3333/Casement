#!/usr/bin/env bash
# on:  use picom (rounded corners, blur) instead of xfwm4's compositor
# off: back to xfwm4's own compositor
set -e
case "${1:-on}" in
  on)
    command -v picom >/dev/null || { echo "picom is not installed"; exit 1; }
    xfconf-query -c xfwm4 -p /general/use_compositing -s false
    pkill -x picom 2>/dev/null || true; sleep 0.5
    picom --config ~/.config/picom/picom.conf -b
    cat > ~/.config/autostart/picom.desktop <<EOD
[Desktop Entry]
Type=Application
Name=picom (Windows 11 corners)
Exec=picom --config $HOME/.config/picom/picom.conf
X-GNOME-Autostart-enabled=true
EOD
    echo "picom on" ;;
  off)
    pkill -x picom 2>/dev/null || true
    rm -f ~/.config/autostart/picom.desktop
    xfconf-query -c xfwm4 -p /general/use_compositing -s true
    echo "xfwm4 compositor on" ;;
esac
