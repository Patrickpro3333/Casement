#!/bin/sh
# sudo sh install.sh        smaller zram swap index, unused avahi (network printer finder) off,
#                           huge pages only for programs that ask (casement-ram.service)
# sudo sh install.sh undo   back to how it was
set -e
D=/etc/systemd/zram-generator.conf.d/50-half.conf
U=/etc/systemd/system/casement-ram.service
if [ "$1" = undo ]; then rm -f "$D"; systemctl enable --now avahi-daemon.socket avahi-daemon.service
  systemctl disable casement-ram.service 2>/dev/null || true; rm -f "$U"
  echo always > /sys/kernel/mm/transparent_hugepage/enabled   # the kernel raises its reserve back by itself
else install -D -m644 "$(dirname "$0")/zram-half.conf" "$D"; systemctl disable --now avahi-daemon.service avahi-daemon.socket
  install -m644 "$(dirname "$0")/casement-ram.service" "$U"; fi
systemctl daemon-reload
if [ "$1" != undo ]; then systemctl enable casement-ram.service; systemctl restart casement-ram.service; fi
# swap is re-made with the new size (instant while nothing is swapped out; else waits for it to come back in)
systemctl stop dev-zram0.swap; systemctl start dev-zram0.swap
swapon --show; echo "avahi: $(systemctl is-active avahi-daemon.service)"
echo "huge pages: $(cat /sys/kernel/mm/transparent_hugepage/enabled), reserve: $(cat /proc/sys/vm/min_free_kbytes) kB"
