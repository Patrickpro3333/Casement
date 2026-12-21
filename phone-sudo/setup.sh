#!/bin/bash
# Phone sudo: a "Sudo for Claude" web page on the Tailscale network (phone-sudo-web), for typing sudo passwords
# from the phone. This root part installs tmux and Tailscale and signs in. Tailscale then runs only while a sudo prompt
# is open (about 33 MB of RAM the rest of the time): phone-sudo starts and stops it, allowed by tailscale.rules.
# The page itself runs as you:
#   systemctl --user enable --now phone-sudo-web.service
#   tailscale serve --bg --http=7681 http://127.0.0.1:7682      -> http://<this laptop>.<your tailnet>.ts.net:7681
# and list your phones' Tailscale addresses (tailscale status) in ~/.config/phone-sudo/phones, one per line.
# Undo: tailscale serve reset; systemctl --user disable --now phone-sudo-web.service; sudo bash setup.sh undo
set -e
R=/etc/polkit-1/rules.d/50-casement-phone-sudo.rules
if [ "$1" = undo ]; then
    tailscale down || true
    systemctl disable --now tailscaled; rm -f "$R"
    echo "DONE: Tailscale off (tmux and tailscale stay installed)"; exit 0
fi
pacman -S --needed --noconfirm tmux tailscale
install -m644 "$(dirname "$0")/tailscale.rules" "$R"
systemctl disable tailscaled 2>/dev/null || true; systemctl start tailscaled   # for the sign-in now, not at boot
tailscale up --operator="${SUDO_USER:-$(logname)}"
echo "DONE: Tailscale is on; start the page with the two commands at the top of this file"
