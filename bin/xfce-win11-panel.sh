#!/usr/bin/env bash
# Rebuild the XFCE panel as a Windows 11-style taskbar, left-aligned
# (Windows 11's "Taskbar alignment: Left"; set ALIGN=center to centre the icons).
# Uses the docklike plugin if installed, otherwise launchers + an icon-only tasklist.
# Undo: restore ~/xfce4-backup-before-win11-2026-12-13.tar.gz (see notes).
set -euo pipefail

C=xfce4-panel
PDIR="$HOME/.config/xfce4/panel"
q() { xfconf-query -c "$C" -p "$1" -n -t "$2" -s "$3"; }
arr() { local p=$1 t=$2; shift 2; local a=(); for v in "$@"; do a+=(-t "$t" -s "$v"); done; xfconf-query -c "$C" -p "$p" -n --force-array "${a[@]}"; }

PINNED=(
  "$(command -v thunar >/dev/null && echo /usr/share/applications/thunar.desktop)"
  "$(xdg-settings get default-web-browser 2>/dev/null | sed 's|^|/usr/share/applications/|')"
  "/usr/share/applications/xfce4-terminal.desktop"
)

xfconf-query -c "$C" -p /plugins -r -R 2>/dev/null || true
xfconf-query -c "$C" -p /panels -r -R 2>/dev/null || true

arr /panels int 1
q /panels/dark-mode bool true
q /panels/panel-1/position string "p=8;x=0;y=0"
q /panels/panel-1/length uint 100
q /panels/panel-1/position-locked bool true
q /panels/panel-1/size uint 48
q /panels/panel-1/icon-size uint 28
q /panels/panel-1/background-style uint 1
arr /panels/panel-1/background-rgba double 0.110000 0.110000 0.125000 0.800000

ids=()
n=20
add() { local type=$1; q /plugins/plugin-$n string "$type"; ids+=($n); n=$((n+1)); }

# a separator that expands before the icons centres them; a fixed one keeps them at the left
add separator;  q /plugins/plugin-$((n-1))/expand bool $([[ ${ALIGN:-left} == center ]] && echo true || echo false); q /plugins/plugin-$((n-1))/style uint 0

# Start button: opens the Windows 11 Start menu in win11-quick-settings (Pinned, All,
# Recommended, power button that keeps the menu open). START=whisker uses the old Whisker menu.
if [[ ${START:-win11} == win11 ]]; then
add launcher; mkdir -p "$PDIR/launcher-$((n-1))"
cat > "$PDIR/launcher-$((n-1))/win11-start.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Start
Exec=$HOME/.local/bin/win11 --start
Icon=$HOME/.local/share/icons/win11-start.svg
StartupNotify=false
EOF
arr /plugins/plugin-$((n-1))/items string win11-start.desktop
START_CMD="$HOME/.local/bin/win11 --start"
else
START_CMD=xfce4-popup-whiskermenu
add whiskermenu; w=/plugins/plugin-$((n-1))
q $w/button-icon string "$HOME/.local/share/icons/win11-start.svg"
q $w/show-button-title bool false
q $w/show-button-icon bool true
q $w/view-mode int 0
q $w/launcher-show-description bool false
q $w/position-search-alternate bool false
q $w/position-profile-alternate bool true
q $w/profile-shape int 1
q $w/menu-width int 640
q $w/menu-height int 680
# Start menu "Pinned" apps, Windows 11-style
favs=()
for f in firefox thunar xfce-settings-manager xfce4-terminal galculator org.xfce.ristretto \
         xfce4-screenshooter xfce4-taskmanager org.xfce.Parole; do
  [[ -f /usr/share/applications/$f.desktop ]] && favs+=("$f.desktop")
done
arr $w/favorites string "${favs[@]}"
# the menu's log out button opens the Windows 11-style sign-out screen
q $w/command-logout string "$HOME/.local/bin/win11-quick-settings --logout"
# Windows 11 bottom bar: a power button (Sleep / Shut down / Restart) on the right,
# and Lock / Sign out under your name instead of separate buttons
q $w/show-command-shutdown bool true
q $w/command-shutdown string "$HOME/.local/bin/win11 --power-menu"
q $w/show-command-profile bool true
q $w/command-profile string "$HOME/.local/bin/win11 --user-menu"
q $w/show-command-lockscreen bool false
q $w/show-command-logout bool false
# the menu's own "Are you sure?" countdown would show before the power menu; Windows asks nothing
q $w/confirm-session-command bool false
fi

# Search button next to Start (opens the start menu with the search box focused)
add launcher; mkdir -p "$PDIR/launcher-$((n-1))"
cat > "$PDIR/launcher-$((n-1))/win11-search.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Search
Exec=$START_CMD
Icon=system-search-symbolic
EOF
arr /plugins/plugin-$((n-1))/items string win11-search.desktop
search=$((n-1))

if [[ -e /usr/lib/xfce4/panel/plugins/libdocklike.so ]]; then
  add docklike
  mkdir -p "$PDIR"
  pinned=$(printf '%s;' "${PINNED[@]}" | sed 's/;;*/;/g')
  cat > "$PDIR/docklike-$((n-1)).rc" <<EOF
[user]
pinned=$pinned
indicatorStyle=5
inactiveIndicatorStyle=5
indicatorOrientation=1
indicatorColorFromTheme=true
noWindowsListIfSingle=true
showPreviews=true
forceIconSize=true
iconSize=32
EOF
else
  for d in "${PINNED[@]}"; do
    [[ -f $d ]] || continue
    add launcher
    mkdir -p "$PDIR/launcher-$((n-1))"
    cp "$d" "$PDIR/launcher-$((n-1))/"
    arr /plugins/plugin-$((n-1))/items string "$(basename "$d")"
  done
  add tasklist; t=/plugins/plugin-$((n-1))
  q $t/show-labels bool false
  q $t/flat-buttons bool true
  q $t/show-handle bool false
  q $t/grouping uint 1
  q $t/middle-click uint 1
fi

add separator;  q /plugins/plugin-$((n-1))/expand bool true; q /plugins/plugin-$((n-1))/style uint 0
# Tray: Bluetooth and app icons go behind the ^ overflow arrow, like Windows 11
add systray;    q /plugins/plugin-$((n-1))/square-icons bool true; q /plugins/plugin-$((n-1))/icon-size int 24
arr /plugins/plugin-$((n-1))/hidden-items string blueman Claude_status_icon_1
[[ -d /sys/class/power_supply/BAT0 || -d /sys/class/power_supply/BAT1 ]] && add power-manager-plugin

add clock; c=/plugins/plugin-$((n-1))
q $c/mode uint 2
q $c/digital-layout uint 1
q $c/digital-time-format string "%H:%M"
q $c/digital-date-format string "%d.%m.%Y"
q $c/tooltip-format string "%A, %d %B %Y"
q $c/digital-time-font string "Selawik 11"
q $c/digital-date-font string "Selawik 11"
add notification-plugin

add separator;  q /plugins/plugin-$((n-1))/style uint 1
add showdesktop

# Task View button (open windows and desktops). Added last so the other items
# keep their ids (gtk.css styles the taskbar as #docklike-23), then shown
# right after Search, where Windows 11 has it.
add launcher; tv=$((n-1)); mkdir -p "$PDIR/launcher-$tv"
cat > "$PDIR/launcher-$tv/win11-taskview.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Task View
Exec=$HOME/.local/bin/win11 --taskview
Icon=$HOME/.local/share/icons/win11-taskview.svg
EOF
arr /plugins/plugin-$tv/items string win11-taskview.desktop
order=()
for i in "${ids[@]}"; do
  [[ $i == "$tv" ]] && continue
  order+=("$i")
  [[ $i == "$search" ]] && order+=("$tv")
done
ids=("${order[@]}")

arr /panels/panel-1/plugin-ids int "${ids[@]}"
xfce4-panel -r
echo "panel rebuilt with plugins: ${ids[*]}"
