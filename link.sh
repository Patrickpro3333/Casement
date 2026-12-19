#!/bin/bash
# Points your installed Casement files at this folder, so the desktop runs from it and every change you make
# here is live at once (and shows up in git). Also installs the per-user parts on a new machine.
#   bash link.sh            link everything (a different existing file is kept as <name>.before-link)
#   bash link.sh --check    show what it would do, change nothing
# Not linked, on purpose: files that root runs (/usr/local, /etc, the sign-in theme in /usr/share). Root code
# read from a folder you can write to would let any program running as you become root. Update those with the
# folder's own `sudo bash .../install.sh`, which copies from here.
set -euo pipefail
R=$(cd "$(dirname "$(readlink -f "$0")")" && pwd)
S=$HOME/.local/share/xfce-win11
CHECK=$([ "${1:-}" = --check ] && echo 1 || echo 0)

targets() {   # repo file <tab> where it is installed
    local f
    for f in bin/*; do
        # the desktop app: its Rust build once install.sh has made one, else the Python version
        [[ $f == bin/win11-quick-settings && -x rust/target/release/win11-quick-settings ]] && f=rust/target/release/win11-quick-settings
        printf '%s\t%s\n' "$f" "$HOME/.local/bin/${f##*/}"
    done
    for f in session-cover/session-cover session-cover/tests/* smooth-boot/* boot-splash/* lightdm-theme/win11/* \
             phone-sudo/*.py phone-sudo/*.sh phone-sudo/*.conf power-mode/* ram/* sounds/*; do
        printf '%s\t%s\n' "$f" "$S/$f"
    done
    for f in config/pill-*.svg; do printf '%s\t%s\n' "$f" "$S/${f#config/}"; done
    for f in config/icons/*.svg; do printf '%s\t%s\n' "$f" "$HOME/.local/share/icons/${f#config/icons/}"; done
    for f in phone-sudo/*.service phone-sudo/*.socket; do printf '%s\t%s\n' "$f" "$HOME/.config/systemd/user/${f#phone-sudo/}"; done
    for f in autostart/*.desktop; do printf '%s\t%s\n' "$f" "$HOME/.config/autostart/${f#autostart/}"; done
    for f in tests/*.py; do printf '%s\t%s\n' "$f" "$S/start-menu-tests/${f#tests/}"; done
    printf '%s\t%s\n' config/gtk-3.0/gtk.css "$HOME/.config/gtk-3.0/gtk.css"
    printf '%s\t%s\n' wallpaper/win11-style-dark.svg "$HOME/Pictures/Wallpapers/win11-style-dark.svg"
}

linked=0 same=0 kept=0 new=0
while IFS=$'\t' read -r src dst; do
    abs=$R/$src
    if [ "$(readlink -f "$dst" 2>/dev/null)" = "$abs" ]; then
        linked=$((linked + 1)); continue                        # already points here
    elif [ -L "$dst" ] && [[ $(readlink -f "$dst") == "$R"/* ]]; then
        what="relinked"                                         # pointed at another file of this folder
    elif [ ! -e "$dst" ]; then
        what="new"; new=$((new + 1))
    elif cmp -s "$abs" "$dst"; then
        what="same"; same=$((same + 1))
    else
        what="differs: kept as ${dst##*/}.before-link"; kept=$((kept + 1))
    fi
    echo "${dst/#$HOME/\~}  ($what)"
    [ "$CHECK" = 1 ] && continue
    mkdir -p "$(dirname "$dst")"
    [[ $what == differs* ]] && mv "$dst" "$dst.before-link"
    ln -sfn "$abs" "$dst"
done < <(cd "$R" && targets)

echo "== $([ "$CHECK" = 1 ] && echo would link || echo linked): $same same, $kept different (kept), $new new; $linked were already linked"
[ "$CHECK" = 1 ] || systemctl --user daemon-reload 2>/dev/null || true   # the phone page's units may have changed
