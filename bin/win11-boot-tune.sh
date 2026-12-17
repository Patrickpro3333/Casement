#!/bin/bash
# Boot and login speed fixes, found by measuring this laptop's boots (run as root).
#   sudo win11-boot-tune.sh apply   # make the changes
#   sudo win11-boot-tune.sh undo    # put everything back
#
# 1. systemd-binfmt (registers Wine so .exe files run like Linux programs) took ~1 s
#    and everything else waited for it. Masked: `wine file.exe` and double-click still work.
# 2. The NVIDIA driver started loading only ~5 s in, and the login screen waits for it.
#    It now loads as soon as udev is up, without holding anything else back.
# 3. DP-1 on the Intel GPU has no physical port here (HDMI is HDMI-A-*), but checking it
#    costs ~0.5 s on every screen probe (login screen, sign-in, display settings). Off.
# 4. The daily file-search index (plocate) also crawled btrfs snapshots: skip them.
# 5. ananicy-cpp (process-priority daemon) off, as chosen for RAM.
set -euo pipefail
[[ $EUID -eq 0 ]] || { echo "run with sudo"; exit 1; }

UNIT=/etc/systemd/system/nvidia-early-load.service
RULE=/etc/udev/rules.d/90-win11-no-phantom-dp.rules
UPDB=/etc/updatedb.conf
DP=$(ls -d /sys/class/drm/card*-DP-1 2>/dev/null | head -1 || true)

case ${1:-} in
apply)
  systemctl mask systemd-binfmt.service

  cat > "$UNIT" <<'EOF'
[Unit]
Description=Load the NVIDIA driver early, so the login screen does not wait for it
DefaultDependencies=no
After=systemd-udevd.service
ConditionPathExists=/sys/bus/pci/devices/0000:01:00.0

[Service]
Type=oneshot
ExecStart=/usr/bin/modprobe nvidia_drm

[Install]
WantedBy=sysinit.target
EOF
  systemctl daemon-reload
  systemctl enable nvidia-early-load.service

  cat > "$RULE" <<'EOF'
# DP-1 on the Intel GPU is not a real port on this laptop; checking it costs ~0.5 s each time
ACTION=="add", SUBSYSTEM=="drm", KERNEL=="card*-DP-1", DRIVERS=="i915", ATTR{status}="off"
EOF
  [[ -n $DP ]] && echo off > "$DP/status"       # same thing now, without a restart

  [[ -f $UPDB.before-win11 ]] || cp -p "$UPDB" "$UPDB.before-win11"
  grep -q '^PRUNENAMES.*\.snapshots' "$UPDB" || sed -i 's/^PRUNENAMES = "\(.*\)"/PRUNENAMES = "\1 .snapshots"/' "$UPDB"

  systemctl disable --now ananicy-cpp.service 2>/dev/null || true
  ;;
undo)
  systemctl unmask systemd-binfmt.service
  systemctl disable nvidia-early-load.service 2>/dev/null || true
  rm -f "$UNIT" "$RULE"
  systemctl daemon-reload
  [[ -n $DP ]] && echo detect > "$DP/status"
  [[ -f $UPDB.before-win11 ]] && cp -p "$UPDB.before-win11" "$UPDB"
  systemctl enable --now ananicy-cpp.service
  echo "all boot changes undone"
  exit 0
  ;;
*) echo "usage: sudo $0 apply|undo"; exit 1 ;;
esac

echo "--- check:"
echo "binfmt: $(systemctl is-enabled systemd-binfmt.service 2>&1)"
echo "nvidia early load: $(systemctl is-enabled nvidia-early-load.service)"
echo "DP-1 checks: $([[ -n $DP ]] && cat "$DP/status") (rule file: $([[ -f $RULE ]] && echo installed))"
echo "plocate skips: $(grep '^PRUNENAMES' "$UPDB")"
echo "ananicy-cpp: $(systemctl is-enabled ananicy-cpp.service 2>&1) / $(systemctl is-active ananicy-cpp.service 2>&1)"
s=$(date +%s%N); sudo -u "${SUDO_USER:-root}" DISPLAY=:0 XAUTHORITY="/home/${SUDO_USER:-root}/.Xauthority" xrandr --query >/dev/null 2>&1 || true; e=$(date +%s%N)
echo "full screen check now takes: $(( (e-s)/1000000 )) ms (was ~590 ms)"
