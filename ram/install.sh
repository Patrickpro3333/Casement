#!/bin/sh
# sudo sh install.sh        swap: zswap in front of an 8 GB swap file instead of zram, the same room without zram's
#                           index, which holds 31 MiB of RAM all the time; unused avahi (network printer finder) off;
#                           huge pages only for programs that ask (casement-ram.service); 3 minutes after sign-in,
#                           what the desktop loaded but doesn't use is compressed (casement-trim.service)
# sudo sh install.sh undo   back to how it was
# For this laptop: btrfs root with snapper snapshots. The swap file gets its own subvolume, @swap, because a snapshot
# can't include a swap file that is in use.
set -e
Z=/etc/systemd/zram-generator.conf   # a link to /dev/null switches off the system's zram setup
U=/etc/systemd/system/casement-ram.service
T=/etc/systemd/system/casement-trim.service
FS=$(findmnt -no UUID /)
on() { swapon --show=NAME --noheadings | grep -qx /swap/swapfile; }
if [ "$1" = undo ]; then
  on && swapoff /swap/swapfile; mountpoint -q /swap && umount /swap
  sed -i '\|^UUID=[^ ]* /swap |d; \|^/swap/swapfile |d' /etc/fstab
  m=$(mktemp -d); mount -o subvolid=5 UUID="$FS" "$m"
  [ -d "$m/@swap" ] && btrfs subvolume delete "$m/@swap"; umount "$m"; rmdir "$m"; rmdir /swap 2>/dev/null || true
  [ -L "$Z" ] && rm "$Z"; systemctl enable --now avahi-daemon.socket avahi-daemon.service
  systemctl disable casement-ram.service casement-trim.service 2>/dev/null || true; rm -f "$U" "$T"
  echo always > /sys/kernel/mm/transparent_hugepage/enabled   # the kernel raises its reserve back by itself
  echo N > /sys/module/zswap/parameters/enabled
  systemctl daemon-reload; systemctl start dev-zram0.swap
else
  install -m644 "$(dirname "$0")/casement-ram.service" "$U"; install -m644 "$(dirname "$0")/casement-trim.service" "$T"
  systemctl disable --now avahi-daemon.service avahi-daemon.socket
  m=$(mktemp -d); mount -o subvolid=5 UUID="$FS" "$m"
  [ -d "$m/@swap" ] || btrfs subvolume create "$m/@swap"; umount "$m"; rmdir "$m"
  grep -q ' /swap ' /etc/fstab || echo "UUID=$FS /swap btrfs subvol=/@swap,noatime,nofail 0 0" >> /etc/fstab
  grep -q '^/swap/swapfile ' /etc/fstab || echo "/swap/swapfile none swap defaults,nofail 0 0" >> /etc/fstab
  systemctl daemon-reload; mkdir -p /swap; mountpoint -q /swap || mount /swap
  [ -f /swap/swapfile ] || btrfs filesystem mkswapfile --size 8g /swap/swapfile
  on || swapon /swap/swapfile
  rm -f /etc/systemd/zram-generator.conf.d/50-half.conf; [ -L "$Z" ] || ln -s /dev/null "$Z"   # stops on a real file there
  # zram off: its swap is emptied first (instant while nothing is swapped out), then the device and its index go
  systemctl stop dev-zram0.swap systemd-zram-setup@zram0.service 2>/dev/null || true
  systemctl daemon-reload; systemctl enable casement-ram.service casement-trim.service; systemctl restart casement-ram.service
fi
swapon --show; echo "zswap: $(cat /sys/module/zswap/parameters/enabled), avahi: $(systemctl is-active avahi-daemon.service)"
echo "huge pages: $(cat /sys/kernel/mm/transparent_hugepage/enabled), reserve: $(cat /proc/sys/vm/min_free_kbytes) kB"
