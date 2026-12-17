#!/bin/sh
# sudo sh install.sh        smaller zram swap index, unused avahi (network printer finder) off
# sudo sh install.sh undo   back to how it was
set -e
D=/etc/systemd/zram-generator.conf.d/50-half.conf
if [ "$1" = undo ]; then rm -f "$D"; systemctl enable --now avahi-daemon.socket avahi-daemon.service
else install -D -m644 "$(dirname "$0")/zram-half.conf" "$D"; systemctl disable --now avahi-daemon.service avahi-daemon.socket; fi
systemctl daemon-reload
# swap is re-made with the new size (instant while nothing is swapped out; else waits for it to come back in)
systemctl stop dev-zram0.swap; systemctl start dev-zram0.swap
swapon --show; echo "avahi: $(systemctl is-active avahi-daemon.service)"
