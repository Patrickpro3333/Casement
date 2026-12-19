#!/bin/bash
# Installs the power mode helper. Undo: sudo bash ~/.local/share/xfce-win11/power-mode/install.sh undo
set -e
D=$(dirname "$(readlink -f "$0")")
if [ "$1" = undo ]; then
    systemctl disable --now win11-power-mode.service 2>/dev/null || true
    rm -f /usr/local/bin/win11-power-mode /usr/local/bin/win11-mchbar /etc/systemd/system/win11-power-mode.service
    if [ -f /etc/limine-entry-tool.d/win11-power.conf ]; then
        rm -f /etc/limine-entry-tool.d/win11-power.conf
        limine-update
        echo "Boot setting iomem=relaxed removed; it goes away after the next restart."
    fi
    systemctl daemon-reload
    echo 0 > /sys/devices/system/cpu/intel_pstate/no_turbo; echo 19 > /sys/devices/system/cpu/intel_pstate/min_perf_pct
    echo "Removed; CPU limits back to normal."; exit
fi
install -m 755 "$D/../rust/target/release/win11-power-mode" /usr/local/bin/win11-power-mode   # built by install.sh
rm -f /usr/local/bin/win11-mchbar   # the chipset limits were already 45 W here: nothing to unlock
install -m 644 "$D/win11-power-mode.service" /etc/systemd/system/win11-power-mode.service
systemctl daemon-reload
systemctl enable win11-power-mode.service
systemctl restart win11-power-mode.service
sleep 1
systemctl is-active win11-power-mode.service
journalctl -u win11-power-mode.service -n 3 --no-pager -o cat
echo "DONE: power mode helper installed"
