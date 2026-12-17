#!/usr/bin/env bash
# Builds the XFCE panel as the Windows 11 taskbar, left-aligned (ALIGN=center centres the icons):
#   Start  Search  Task View  [app buttons]  ......  tray  battery/brightness  clock  notifications | show desktop
# The plugin numbers are fixed: ~/.config/gtk-3.0/gtk.css styles them by id (#docklike-23, #systray-25, ...).
# Without the Docklike plugin, XFCE's icon-only task list stands in for the app buttons (open apps; pins stay in Start).
# Run it inside an XFCE session (it restarts the panel). casement-setup backs up ~/.config/xfce4 first.
set -euo pipefail

C=xfce4-panel
PDIR="$HOME/.config/xfce4/panel"
q() { xfconf-query -c "$C" -p "$1" -n -t "$2" -s "$3"; }
arr() { local p=$1 t=$2; shift 2; local a=(); for v in "$@"; do a+=(-t "$t" -s "$v"); done; xfconf-query -c "$C" -p "$p" -n --force-array "${a[@]}"; }
launcher() {   # id, file name, Name, Exec, Icon
    q "/plugins/plugin-$1" string launcher
    mkdir -p "$PDIR/launcher-$1"
    printf '[Desktop Entry]\nType=Application\nName=%s\nExec=%s\nIcon=%s\nStartupNotify=false\n' "$3" "$4" "$5" > "$PDIR/launcher-$1/$2"
    arr "/plugins/plugin-$1/items" string "$2"
}
desktop_id() { local d; d=$(xdg-settings get "$1" 2>/dev/null || true); echo "${d%.desktop}"; }
plugin_dir=$(pkg-config --variable=libdir libxfce4panel-2.0 2>/dev/null || echo /usr/lib)/xfce4/panel/plugins
docklike=false
for d in "$plugin_dir" /usr/lib/xfce4/panel/plugins /usr/lib64/xfce4/panel/plugins /usr/lib/x86_64-linux-gnu/xfce4/panel/plugins; do
    [[ -e $d/libdocklike.so ]] && docklike=true
done
start_icon=$HOME/.local/share/icons/win11-start.svg
[[ -e $start_icon ]] || start_icon=$HOME/.local/share/icons/casement-start.svg

xfconf-query -c "$C" -p /plugins -r -R 2>/dev/null || true
xfconf-query -c "$C" -p /panels -r -R 2>/dev/null || true
arr /panels int 1
q /panels/dark-mode bool true
q /panels/panel-1/position string "p=8;x=0;y=0"
q /panels/panel-1/length uint 100
q /panels/panel-1/position-locked bool true
q /panels/panel-1/size uint 48
q /panels/panel-1/icon-size uint 32
q /panels/panel-1/background-style uint 1
arr /panels/panel-1/background-rgba double 0.110000 0.110000 0.125000 1.000000

ids=(20 32 22 31)
# a separator that expands before the icons centres them; a fixed one keeps them at the left
q /plugins/plugin-20 string separator
q /plugins/plugin-20/expand bool "$([[ ${ALIGN:-left} == center ]] && echo true || echo false)"
q /plugins/plugin-20/style uint 0
launcher 32 win11-start.desktop Start "$HOME/.local/bin/win11 --start" "$start_icon"
launcher 22 win11-search.desktop Search "$HOME/.local/bin/win11 --start" system-search-symbolic
launcher 31 win11-taskview.desktop "Task View" "$HOME/.local/bin/win11 --taskview" "$HOME/.local/share/icons/win11-taskview.svg"

browser=$(desktop_id default-web-browser)
if $docklike; then
    q /plugins/plugin-23 string docklike; ids+=(23)
    mkdir -p "$PDIR"
    cat > "$PDIR/docklike-23.rc" <<EOF
[user]
pinned=thunar;${browser:+$browser;}xfce4-terminal;
indicatorStyle=5
inactiveIndicatorStyle=5
indicatorOrientation=1
indicatorColorFromTheme=true
noWindowsListIfSingle=false
showPreviews=true
forceIconSize=true
iconSize=30
keyComboActive=true
previewSleep=66
previewScale=0.16
EOF
else
    # XFCE's own task list: open apps only (pinned launchers beside it would show each app twice; pins stay in Start)
    q /plugins/plugin-23 string tasklist; ids+=(23)
    q /plugins/plugin-23/show-labels bool false
    q /plugins/plugin-23/flat-buttons bool true
    q /plugins/plugin-23/show-handle bool false
    q /plugins/plugin-23/grouping uint 1
    q /plugins/plugin-23/middle-click uint 1
fi

q /plugins/plugin-24 string separator; q /plugins/plugin-24/expand bool true; q /plugins/plugin-24/style uint 0
# tray: Bluetooth's icon goes behind the ^ overflow arrow, like Windows 11
q /plugins/plugin-25 string systray; q /plugins/plugin-25/icon-size int 24; q /plugins/plugin-25/single-row bool true
q /plugins/plugin-25/square-icons bool false; arr /plugins/plugin-25/hidden-items string blueman
ids+=(24 25)
# battery and brightness: one button drawn by win11-quick-settings (only where there is a battery or a backlight)
if compgen -G "/sys/class/power_supply/BAT*" >/dev/null || compgen -G "/sys/class/backlight/*" >/dev/null; then
    q /plugins/plugin-33 string genmon
    q /plugins/plugin-33/command string "cat $HOME/.cache/win11-power/genmon.xml"
    q /plugins/plugin-33/enable-single-row bool true
    q /plugins/plugin-33/font string "Selawik 10"
    q /plugins/plugin-33/text string ""
    q /plugins/plugin-33/update-period int 30000
    q /plugins/plugin-33/use-label bool false
    # until win11-quick-settings draws the button: show nothing (not the plugin's "(genmon)XXX")
    mkdir -p "$HOME/.cache/win11-power"; [[ -s $HOME/.cache/win11-power/genmon.xml ]] || echo "<txt></txt>" > "$HOME/.cache/win11-power/genmon.xml"
    ids+=(33)
fi
q /plugins/plugin-27 string clock
q /plugins/plugin-27/mode uint 2
q /plugins/plugin-27/digital-layout uint 1
q /plugins/plugin-27/digital-time-format string "%H:%M"
q /plugins/plugin-27/digital-date-format string "%d.%m.%Y"
q /plugins/plugin-27/tooltip-format string "%A, %d %B %Y"
q /plugins/plugin-27/digital-time-font string "Selawik 11"
q /plugins/plugin-27/digital-date-font string "Selawik 11"
q /plugins/plugin-29 string separator; q /plugins/plugin-29/style uint 1
q /plugins/plugin-30 string showdesktop
ids+=(27)
# XFCE's notification button (LXQt has its own notifications)
[[ ${XDG_CURRENT_DESKTOP:-} == *LXQt* ]] || { q /plugins/plugin-28 string notification-plugin; ids+=(28); }
ids+=(29 30)

arr /panels/panel-1/plugin-ids int "${ids[@]}"
xfce4-panel -r 2>/dev/null || echo "(the panel starts with these settings at the next XFCE sign-in)"
echo "taskbar built: ${ids[*]}"
