#!/usr/bin/env bash
# Casement installer: Linux that looks and works like Windows 11, as an XFCE desktop.
#
#   curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash
#
# Works on Arch-based systems (Arch, CachyOS, EndeavourOS, Manjaro), Ubuntu and its flavours (Lubuntu,
# Xubuntu, ...), Debian, and Fedora. Run it as yourself, not as root: it asks for your password when it needs it.
# Your current desktop (GNOME, KDE, ...) stays as it is; "Casement" becomes a choice on the sign-in screen.
# Inside LXQt (Lubuntu) it goes into LXQt itself: LXQt's session and apps stay, with Casement's taskbar, window
# style, shortcuts and look.
# On an XFCE desktop it restyles XFCE; your XFCE settings from before are kept and come back with --uninstall.
# Run the same command again to update. Options (with "| bash -s -- OPTIONS"):
#   --signin      also install the Windows-style sign-in screen (Arch-based systems; it replaces your login screen)
#   --ask         ask before the optional parts instead of installing them
#   --yes         accepted for old scripts; it is already the default (no questions)
#   --dry-run     show what it would do, change nothing
#   --uninstall   remove Casement from your account and the system (installed packages and themes stay)
#   --lxqt        set it up inside LXQt (automatic when you run this from an LXQt desktop, like Lubuntu's)
set -euo pipefail

REPO=https://github.com/Patrickpro3333/Casement
DEST=$HOME/.local/share/casement
DOCKLIKE_URL=https://archive.xfce.org/src/panel-plugins/xfce4-docklike-plugin/0.5/xfce4-docklike-plugin-0.5.1.tar.xz
DOCKLIKE_SHA=9d7b355c2be37fb0a73b77b4ed75f092d23c012a67b102c9f847c55ddc3095df
SELAWIK_URL=https://github.com/microsoft/Selawik/releases/download/1.01/Selawik_Release.zip

YES=1 DRY=0 UNINSTALL=0 LXQT=0 SIGNIN_FLAG=0
[[ ${XDG_CURRENT_DESKTOP:-} == *LXQt* ]] && LXQT=1
for a in "$@"; do
    case $a in
        --yes) YES=1 ;; --ask) YES=0 ;; --signin) SIGNIN_FLAG=1 ;; --dry-run) DRY=1 ;; --uninstall) UNINSTALL=1 ;; --lxqt) LXQT=1 ;;
        *) echo "unknown option: $a (see the top of this script)" >&2; exit 2 ;;
    esac
done

bold=$(tput bold 2>/dev/null || true) off=$(tput sgr0 2>/dev/null || true)
step() { echo; echo "${bold}== $*${off}"; }
note() { echo "   $*"; }
die() { echo "${bold}Stopped:${off} $*" >&2; exit 1; }
run() { if [[ $DRY == 1 ]]; then echo "   would run: $*"; else "$@"; fi; }
sudo_() { run sudo "$@"; }
ask() {   # question, default (y/n): the answer as an exit status; --yes takes the default
    local reply
    [[ $YES == 1 || $DRY == 1 ]] && { [[ $2 == y ]]; return; }
    read -r -p "   $1 [$([[ $2 == y ]] && echo Y/n || echo y/N)] " reply < /dev/tty || reply=
    [[ ${reply:-$2} =~ ^[Yy] ]]
}

[[ $EUID -ne 0 ]] || die "run this as yourself, not as root (it asks for your password when needed)."
. /etc/os-release
case " ${ID:-} ${ID_LIKE:-} " in
    *" arch "*|*" archlinux "*) FAM=arch ;;
    *" debian "*|*" ubuntu "*)  FAM=debian ;;
    *" fedora "*|*" rhel "*)    FAM=fedora ;;
    *) die "${PRETTY_NAME:-this system} isn't supported yet: Casement works on Arch-based systems, Ubuntu/Debian and Fedora." ;;
esac

# ---------- packages ----------
case $FAM in
arch)
    CORE="xfce4-session xfwm4 xfce4-panel xfdesktop xfce4-settings xfconf thunar xfce4-terminal xfce4-notifyd
          xfce4-power-manager xfce4-screensaver xfce4-appfinder xfce4-taskmanager xfce4-screenshooter xfce4-genmon-plugin
          libwnck3 at-spi2-core libdbusmenu-gtk3 libpulse upower xdg-utils xorg-server xorg-xrandr git curl unzip sassc"
    EXTRA="network-manager-applet xfce4-docklike-plugin pavucontrol power-profiles-daemon gtk-engine-murrine"
    BUILD="base-devel meson ninja libxfce4windowing"
    APP_BUILD="gcc pkgconf gtk3 libwnck3 libcanberra libxtst libxcomposite libxdamage" RUST="rust"
    TRAY_BUILD="base-devel meson ninja xfce4-dev-tools glib2-devel libdbusmenu-gtk3 garcon exo libwnck3 libxfce4windowing"
    install_pkgs() { sudo_ pacman -S --needed --noconfirm "$@"; }
    ;;
debian)
    CORE="xfce4-session xfwm4 xfce4-panel xfdesktop4 xfce4-settings xfconf thunar xfce4-terminal xfce4-notifyd
          xfce4-power-manager xfce4-screensaver xfce4-appfinder xfce4-taskmanager xfce4-screenshooter xfce4-genmon-plugin
          libwnck-3-0 at-spi2-core libdbusmenu-gtk3-4 pulseaudio-utils upower xdg-utils x11-xserver-utils xserver-xorg
          libglib2.0-bin procps git curl unzip sassc"
    EXTRA="network-manager-gnome xfce4-docklike-plugin pavucontrol power-profiles-daemon gtk2-engines-murrine"
    BUILD="build-essential patch meson ninja-build pkg-config libgtk-3-dev libxfce4panel-2.0-dev libxfce4ui-2-dev
           libxfce4util-dev libxfce4windowing-0-dev libx11-dev libxi-dev gettext"
    APP_BUILD="build-essential pkg-config libgtk-3-dev libwnck-3-dev libcanberra-dev libxtst-dev libxcomposite-dev libxdamage-dev" RUST="cargo rustc"
    TRAY_BUILD="build-essential patch pkg-config intltool gettext libgtk-3-dev libxfce4panel-2.0-dev libxfce4ui-2-dev libxfce4util-dev
                libxfconf-0-dev libgarcon-1-dev libgarcon-gtk3-1-dev libexo-2-dev libwnck-3-dev libdbusmenu-gtk3-dev libx11-dev
                libxext-dev libglib2.0-dev-bin meson ninja-build xfce4-dev-tools libxfce4windowing-0-dev"
    install_pkgs() { sudo_ env DEBIAN_FRONTEND=noninteractive apt-get install -y "$@"; }
    ;;
fedora)
    CORE="xfce4-session xfwm4 xfce4-panel xfdesktop xfce4-settings xfconf Thunar xfce4-terminal xfce4-notifyd
          xfce4-power-manager xfce4-screensaver xfce4-appfinder xfce4-taskmanager xfce4-screenshooter xfce4-genmon-plugin
          libwnck3 at-spi2-core libdbusmenu-gtk3 pulseaudio-utils upower xdg-utils xrandr xorg-x11-server-Xorg procps-ng
          git curl unzip sassc"
    EXTRA="network-manager-applet xfce4-docklike-plugin pavucontrol power-profiles-daemon gtk-murrine-engine"
    BUILD="gcc-c++ patch meson ninja-build pkgconf-pkg-config gtk3-devel xfce4-panel-devel libxfce4ui-devel libxfce4util-devel
           libxfce4windowing-devel libX11-devel libXi-devel gettext"
    APP_BUILD="gcc pkgconf-pkg-config gtk3-devel libwnck3-devel libcanberra-devel libXtst-devel libXcomposite-devel libXdamage-devel" RUST="cargo rust"
    TRAY_BUILD="gcc patch meson ninja-build pkgconf-pkg-config gettext gtk3-devel xfce4-panel-devel libxfce4ui-devel libxfce4util-devel
                xfconf-devel garcon-devel exo-devel libwnck3-devel libdbusmenu-gtk3-devel libxfce4windowing-devel xfce4-dev-tools
                glib2-devel libX11-devel libXext-devel"
    install_pkgs() { sudo_ dnf install -y "$@"; }
    ;;
esac

APP=rust/target/release   # Casement's programs, once built (inside the Casement folder)
plugin_dir() { echo "$(pkg-config --variable=libdir libxfce4panel-2.0 2>/dev/null || echo /usr/lib)/xfce4/panel/plugins"; }

# ---------- uninstall ----------
if [[ $UNINSTALL == 1 ]]; then
    SRC=$DEST; [[ -f $(dirname "$(readlink -f "${BASH_SOURCE[0]:-x}")")/link.sh ]] && SRC=$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")
    if [[ -f $HOME/.config/casement-lxqt-backup.tar.gz ]]; then
        step "Putting your LXQt settings from before Casement back"
        run "$SRC/$APP/casement-lxqt-setup" --undo
    fi
    step "Removing Casement's files from your account"
    while IFS= read -r -d '' l; do
        [[ $(readlink -f "$l") == "$SRC"/* ]] || continue
        run rm "$l"; [[ -e $l.before-link ]] && run mv "$l.before-link" "$l"
    done < <(find "$HOME/.local/bin" "$HOME/.local/share/xfce-win11" "$HOME/.local/share/icons" "$HOME/.config/autostart" \
                  "$HOME/.config/gtk-3.0" "$HOME/.config/systemd/user" "$HOME/Pictures/Wallpapers" -maxdepth 4 -type l -print0 2>/dev/null)
    run rm -f "$HOME/.config/autostart/casement-first-run.desktop"
    if [[ -f $HOME/.config/xfce4-before-casement.tar.gz ]]; then
        step "Putting your XFCE settings from before Casement back"
        run mv "$HOME/.config/xfce4" "$HOME/.config/xfce4.casement-$(date +%Y%m%d-%H%M%S)"
        run tar -xzf "$HOME/.config/xfce4-before-casement.tar.gz" -C "$HOME/.config"
        run rm "$HOME/.config/xfce4-before-casement.tar.gz"
    fi
    step "Removing the system parts (asks for your password)"
    sudo_ rm -f /usr/share/xsessions/casement.desktop /usr/local/bin/casement-session
    # the sign-in screen no longer remembers Casement as your session (the installer chose it for you)
    u=${USER:-$(id -un)}
    if [[ -f /var/lib/AccountsService/users/$u ]]; then
        sudo_ sed -i '/^\[User\]/,/^\[/{/^X\{0,1\}Session=casement$/d}' "/var/lib/AccountsService/users/$u" || true
    fi
    if grep -qsx 'Session=casement' "$HOME/.dmrc"; then run rm -f "$HOME/.dmrc"; fi
    if grep -qs '^Session=/usr/share/xsessions/casement.desktop' /var/lib/sddm/state.conf; then
        sudo_ sed -i '/^Session=\/usr\/share\/xsessions\/casement.desktop$/d' /var/lib/sddm/state.conf || true
    fi
    pd=$(plugin_dir)
    [[ -f $pd/libdocklike.so.before-casement ]] && sudo_ mv "$pd/libdocklike.so.before-casement" "$pd/libdocklike.so"
    [[ -f $pd/libsystray.so.before-casement ]] && sudo_ mv "$pd/libsystray.so.before-casement" "$pd/libsystray.so"
    if [[ -f /etc/xdg/lightdm/lightdm.conf.d/60-session-cover.conf ]]; then
        sudo_ rm -f /etc/xdg/lightdm/lightdm.conf.d/60-session-cover.conf /usr/local/lib/win11/greeter-setup /usr/local/bin/session-cover
        [[ -x $SRC/$APP/win11-login ]] && sudo_ "$SRC/$APP/win11-login" disable || true
    fi
    note "Casement is removed. Installed packages, themes, icons and fonts stay; remove them with your package manager"
    note "and from ~/.themes, ~/.local/share/icons, ~/.local/share/fonts if you like. The folder $DEST stays too."
    exit 0
fi

echo "${bold}Casement${off}: Windows 11 look and feel $([[ $LXQT == 1 ]] && echo "inside LXQt" || echo "for XFCE"), on ${PRETTY_NAME:-this system}."
[[ $DRY == 1 ]] && echo "(dry run: nothing is changed)"

# questions first, so the rest runs on its own
EXTRAS=0 SIGNIN=0
step "Choices"
if ask "Build the taskbar extras (live window previews, End Task, pin from Start)? Needs build tools (~200 MB)." y; then EXTRAS=1; fi
GREETER_OK=0
if [[ $FAM == arch ]] && pacman -Si lightdm-webkit2-greeter >/dev/null 2>&1; then GREETER_OK=1; fi
if [[ $GREETER_OK == 1 ]]; then
    if [[ $SIGNIN_FLAG == 1 ]] || ask "Also the Windows-style sign-in screen? It REPLACES your current login screen (switches it to LightDM)." n; then SIGNIN=1; fi
else
    note "The Windows-style sign-in screen isn't available on ${PRETTY_NAME:-this system}; your login screen stays as it is."
fi
[[ $DRY == 1 ]] || sudo -v || die "this needs your password for installing packages."

step "Installing XFCE and what Casement needs"
[[ $FAM == debian ]] && sudo_ apt-get update -qq
[[ $FAM == arch ]] && sudo_ pacman -Syu --noconfirm   # a full upgrade first: installing on a stale package list can break Arch
# shellcheck disable=SC2086
install_pkgs $CORE || die "some packages couldn't be installed (see above)."
for p in $EXTRA; do
    if [[ $DRY == 1 ]]; then note "would install $p if available"
    elif install_pkgs "$p" >/dev/null 2>&1; then note "installed $p"; else note "skipped $p (not available here)"; fi
done

# Casement's own copy follows GitHub's main, also after its history was rewritten (where "git pull --ff-only"
# refuses: "diverging branches"). Files changed in it are never overwritten: then it stops and says so.
update_copy() {
    run git -C "$DEST" fetch -q --depth 1 origin HEAD || die "couldn't reach GitHub to update $DEST (no internet?)."
    if [[ $DRY != 1 && -n $(git -C "$DEST" status --porcelain --untracked-files=no) ]]; then
        die "you changed files in $DEST, so it isn't updated over them. Keep them with \"git -C $DEST stash\" and run this again."
    fi
    run git -C "$DEST" reset -q --hard FETCH_HEAD
}

step "Getting Casement"
SELF=$(dirname "$(readlink -f "${BASH_SOURCE[0]:-x}")" 2>/dev/null || true)
if [[ -f $SELF/link.sh && -d $SELF/.git ]]; then
    SRC=$SELF; note "using this folder: $SRC"
elif [[ -d $DEST/.git ]]; then
    SRC=$DEST; update_copy
else
    SRC=$DEST; run git clone --depth 1 "$REPO" "$DEST"
fi

TMP=$(mktemp -d); trap 'rm -rf -- "$TMP"' EXIT
step "Theme, icons, cursors and font (from their authors)"
from_author() {   # what, git repository, its install command
    run git clone -q --depth 1 "$2" "$TMP/${1// /-}" && run bash -c "cd '$TMP/${1// /-}' && $3 >/dev/null" ||
        note "couldn't install the $1 (no internet?): run this installer again later"
}
# "already there" looks at what each one installs last, not at its folder: an install that was cut short is done again
FLUENT=$HOME/.themes/Fluent-round-Dark/xfwm4/themerc
if [[ -f $FLUENT ]]; then note "Fluent theme: already there"
else from_author "Fluent theme" https://github.com/vinceliuice/Fluent-gtk-theme "./install.sh -c dark --tweaks round -d '$HOME/.themes'"; fi
if [[ -f $FLUENT ]]; then run sed -i 's/^show_app_icon=false/show_app_icon=true/' "$FLUENT"; fi   # it overrides XFCE's setting
if [[ -L $HOME/.local/share/icons/Win11-dark/status@2x ]]; then note "Win11 icons: already there"
else from_author "Win11 icons" https://github.com/yeyushengfan258/Win11-icon-theme "./install.sh -d '$HOME/.local/share/icons'"; fi
if [[ -d $HOME/.local/share/icons/We10XOS-cursors || -d $HOME/.icons/We10XOS-cursors || -d /usr/share/icons/We10XOS-cursors ]]; then
    note "We10XOS cursors: already there"
else from_author "We10XOS cursors" https://github.com/yeyushengfan258/We10XOS-cursors "./install.sh"; fi
if compgen -G "$HOME/.local/share/fonts/Selawik/*.ttf" >/dev/null; then note "Selawik font: already there"
else run curl -fsSL -o "$TMP/selawik.zip" "$SELAWIK_URL" &&
     run mkdir -p "$HOME/.local/share/fonts/Selawik" &&
     run unzip -joqC "$TMP/selawik.zip" '*.ttf' -d "$HOME/.local/share/fonts/Selawik" &&
     run fc-cache -f "$HOME/.local/share/fonts" || note "couldn't install the Selawik font (no internet?): run this installer again later"
fi

panel_version() {   # e.g. 4.20.9, from the package manager: "xfce4-panel --version" needs a screen (not there over SSH)
    local ver
    case $FAM in
        arch)   ver=$(pacman -Q xfce4-panel 2>/dev/null | awk '{print $2}') ;;
        debian) ver=$(dpkg-query -W -f '${Version}' xfce4-panel 2>/dev/null) ;;
        fedora) ver=$(rpm -q --qf '%{VERSION}' xfce4-panel 2>/dev/null) ;;
    esac
    grep -o -m1 '[0-9]\+\.[0-9]\+\.[0-9]\+' <<< "${ver#*:}" | head -1
}

build_docklike() {   # the patched Docklike plugin; on any failure the system's own Docklike stays
    local d=$TMP/xfce4-docklike-plugin-0.5.1 pd ver
    ver=$(panel_version); ver=${ver%.*}
    if [[ $(printf '%s\n' 4.20 "${ver:-0}" | sort -V | head -1) != 4.20 ]]; then
        note "needs XFCE 4.20 or newer (this system has ${ver:-an older one}): the standard taskbar buttons stay"; return 0
    fi
    # shellcheck disable=SC2086
    install_pkgs $BUILD >/dev/null || return 1
    [[ $DRY == 1 ]] || pkg-config --atleast-version=4.19.4 libxfce4windowing-0 || return 1
    run curl -fsSL -o "$TMP/docklike.tar.xz" "$DOCKLIKE_URL" || return 1
    if [[ $DRY != 1 ]] && ! echo "$DOCKLIKE_SHA  $TMP/docklike.tar.xz" | sha256sum -c --quiet; then
        note "the Docklike download didn't match its checksum: skipped"; return 0
    fi
    run tar -xf "$TMP/docklike.tar.xz" -C "$TMP" &&
        run patch -d "$d" -p1 -s -i "$SRC/patches/docklike-0.5.1.patch" &&
        run bash -c "cd '$d' && meson setup _build --prefix=/usr --buildtype=release >/dev/null && ninja -C _build >/dev/null" || return 1
    pd=$(plugin_dir)
    if [[ -f $pd/libdocklike.so ]]; then
        [[ -f $pd/libdocklike.so.before-casement ]] || sudo_ cp "$pd/libdocklike.so" "$pd/libdocklike.so.before-casement" || return 1
        sudo_ install -m 755 "$d/_build/src/libdocklike.so" "$pd/libdocklike.so" || return 1
    else
        sudo_ meson install -C "$d/_build" >/dev/null || return 1
    fi
    note "patched Docklike installed (run this installer again after a Docklike update)"
}
# XFCE's archive has no checksum files: the SHA-256 of every release of the series Casement patches
declare -A PANEL_SHA=(
    [4.18.0]=be80023fd546587831bab25ded15ae4c9e346289a75744b6ba4cf4ee53794710 [4.18.1]=f1fd58097d231c1dbbe825c2eafd7a798564bbc39b7ba3e0000833f510e8ce72
    [4.18.2]=7c6c9c38da9f8bdedad7cd64217e42a7ba40e7e3502513c23f121b8038e57dc1 [4.18.3]=4ae0b8615c9811194bbda0172a63567ed7fdb5519ea48f7a4637f4e6e5365e1b
    [4.18.4]=32304f82094ea3779741f968dc851032d8790eb78f3aa01676520b96cfacfb54 [4.18.5]=b20e0d10cc5149a601d8eee07373efb446ea3e179dd032ed8ddb5782e3f9e7cb
    [4.18.6]=21337161f58bb9b6e42760cb6883bc79beea27882aa6272b61f0e09d750d7c62
    [4.20.0]=ff33cd5f5d16c2193fe305f4878d82cd8d2feea92f2594bcd27b2b5c392d43b8 [4.20.1]=5a7c8097527555640ab3d00307505c7c1b7302d11d92874f88842ea969483519
    [4.20.2]=2f7ffaf216b4dfdb1ae4c8e3cf8b9c5cb44ec43a64b80bd1608fb5dc3bde2c5d [4.20.3]=4006dddf465a4ae02e14355941458c718f6da0896eae68435c9fd24fcd89b6b8
    [4.20.4]=695b23af490719e734c8659394821b43cc94d3bee69994bafdc42ef40daa0d2c [4.20.5]=3f91850c9c467680c8081d561f1a3fd83355c07db07be9a96da1764f8c842b2b
    [4.20.6]=e418e3b884a77a6ac76c0423442dbf866b1900665fefde486f27cdbb87087694 [4.20.7]=696e3eff0b1b5bfa8ba90fd7afdea58f5b06e5547840a7443d11388f2fd578ea
    [4.20.8]=d69cb1f377953aeb1fb9bdbcef12c246bea66586e3f2868f3b758e0e8ce3d3fe [4.20.9]=eb73df143602e8694c40b75bf7161427803d417b15e7503d894b6370c71b0421)

build_tray() {   # XFCE's tray with the ^ arrow first and its Windows-style pop-up; on any failure XFCE's own tray stays
    local ver series src d pd built
    ver=$(panel_version); series=${ver%.*}
    if [[ $series != 4.18 && $series != 4.20 ]]; then
        note "Casement doesn't know XFCE ${ver:-?}'s tray yet: its ^ arrow stays on the right"; return 0
    fi
    # your release, or the newest known one of its series: a tray plugin fits every release of its series
    src=$ver; [[ -n ${PANEL_SHA[$src]:-} ]] || src=$(printf '%s\n' "${!PANEL_SHA[@]}" | grep "^$series\." | sort -V | tail -1)
    d=$TMP/xfce4-panel-$src
    # shellcheck disable=SC2086
    install_pkgs $TRAY_BUILD >/dev/null 2>&1 || for p in $TRAY_BUILD; do install_pkgs "$p" >/dev/null 2>&1 || true; done
    run curl -fsSL -o "$TMP/panel.tar.bz2" "https://archive.xfce.org/src/xfce/xfce4-panel/$series/xfce4-panel-$src.tar.bz2" || return 1
    if [[ $DRY != 1 ]] && ! echo "${PANEL_SHA[$src]}  $TMP/panel.tar.bz2" | sha256sum -c --quiet; then
        note "the XFCE panel download didn't match its checksum: skipped"; return 0
    fi
    run tar -xjf "$TMP/panel.tar.bz2" -C "$TMP" && run patch -d "$d" -p1 -s -i "$SRC/patches/xfce4-panel-$series-systray.patch" || return 1
    if [[ $series == 4.18 ]]; then   # 4.18 builds with configure and make; only what the tray plugin needs
        run bash -c "cd '$d' && ./configure --prefix=/usr --enable-dbusmenu-gtk3 --enable-introspection=no --enable-vala=no >/dev/null &&
                     make -C protocols >/dev/null 2>&1; make -C libxfce4panel >/dev/null && make -C common >/dev/null && make -C plugins/systray >/dev/null" || return 1
        built=$d/plugins/systray/.libs/libsystray.so
    else
        run bash -c "cd '$d' && meson setup _build --prefix=/usr --buildtype=release -Dgtk-doc=false -Dintrospection=false -Dvala=disabled \
                     -Dwayland=disabled -Ddbusmenu=enabled >/dev/null && ninja -C _build plugins/systray/libsystray.so >/dev/null" || return 1
        built=$d/_build/plugins/systray/libsystray.so
    fi
    pd=$(plugin_dir)
    [[ $DRY == 1 || -f $pd/libsystray.so ]] || return 1
    [[ -f $pd/libsystray.so.before-casement ]] || sudo_ cp "$pd/libsystray.so" "$pd/libsystray.so.before-casement" || return 1
    sudo_ install -m 755 "$built" "$pd/libsystray.so" || return 1
    note "patched tray installed: the ^ sits left of the tray icons (run this installer again after an XFCE update)"
}

if [[ $EXTRAS == 1 ]]; then
    step "Taskbar extras (patched Docklike plugin and tray)"
    build_docklike || note "the taskbar extras couldn't be built here: the standard taskbar buttons stay"
    build_tray || note "the patched tray couldn't be built here: its ^ arrow stays on the right"
fi

new_enough() { [[ $(printf '%s\n' 1.80 "$("$1" --version 2>/dev/null | awk '{print $2}')" | sort -V | head -1) == 1.80 ]]; }
build_app() {   # all of Casement's programs, in Rust
    local cargo=cargo
    # shellcheck disable=SC2086
    install_pkgs $APP_BUILD >/dev/null || return 1
    # shellcheck disable=SC2086
    command -v cargo >/dev/null || install_pkgs $RUST >/dev/null || true
    if [[ $DRY != 1 ]] && ! new_enough cargo; then   # the system's Rust is too old (or missing): Rust's own installer
        [[ -x $HOME/.cargo/bin/cargo ]] && new_enough "$HOME/.cargo/bin/cargo" ||
            run bash -c "set -o pipefail; curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --no-modify-path >/dev/null 2>&1" || return 1
        cargo=$HOME/.cargo/bin/cargo
    fi
    note "building it (a few minutes the first time)"
    run "$cargo" build --release --locked --quiet --manifest-path "$SRC/rust/Cargo.toml"
}
step "Building Casement's programs (Rust)"
build_app || die "Casement's programs couldn't be built (see above). Run this installer again; if it fails again, open an issue at $REPO/issues and paste the last lines."

step "Linking Casement's files into your account"
run bash "$SRC/link.sh"

step "The \"Casement\" choice on the sign-in screen"
sudo_ install -m 755 "$SRC/$APP/casement-session" /usr/local/bin/casement-session
if [[ $DRY == 1 ]]; then echo "   would write: /usr/share/xsessions/casement.desktop"
else sudo tee /usr/share/xsessions/casement.desktop >/dev/null <<'EOF'
[Desktop Entry]
Type=Application
Name=Casement
Comment=XFCE that looks and works like Windows 11
Exec=/usr/local/bin/casement-session
TryExec=startxfce4
DesktopNames=XFCE
EOF
fi

if [[ $SIGNIN == 1 ]]; then
    step "Windows-style sign-in screen"
    install_pkgs lightdm lightdm-webkit2-greeter
    # the sign-in screen can't read your home folder: its copy of the theme gets its own fonts
    run mkdir -p "$HOME/.local/share/xfce-win11/lightdm-theme/win11/fonts"
    run bash -c "cp '$HOME'/.local/share/fonts/Selawik/*.ttf '$HOME/.local/share/xfce-win11/lightdm-theme/win11/fonts/'"
    sudo_ "$SRC/$APP/win11-login" install
    sudo_ "$SRC/$APP/win11-login" enable
    sudo_ install -D -m 755 "$SRC/$APP/session-cover" /usr/local/bin/session-cover
    sudo_ install -D -m 755 "$SRC/$APP/greeter-setup" /usr/local/lib/win11/greeter-setup
    sudo_ install -D -m 644 "$SRC/smooth-boot/lightdm-session-cover.conf" /etc/xdg/lightdm/lightdm.conf.d/60-session-cover.conf
    sudo_ systemctl enable --force lightdm.service
    note "the new sign-in screen shows from the next restart"
fi

if [[ $LXQT == 1 ]]; then
    step "Setting up LXQt (your LXQt settings from before are kept for --uninstall)"
    run "$SRC/$APP/casement-lxqt-setup"
fi

step "Your XFCE settings"
if [[ $LXQT == 0 && ${XDG_CURRENT_DESKTOP:-} == *XFCE* && -n ${DISPLAY:-} ]]; then
    run "$HOME/.local/bin/casement-setup"
else
    run mkdir -p "$HOME/.config/autostart"
    if [[ $DRY == 1 ]]; then echo "   would write: ~/.config/autostart/casement-first-run.desktop"
    else printf '%s\n' '[Desktop Entry]' 'Type=Application' 'Name=Casement first-run setup' \
         'Exec=sh -c "exec \\"\\$HOME/.local/bin/casement-setup\\" --first-run"' 'OnlyShowIn=XFCE;LXQt;' 'NoDisplay=true' \
         > "$HOME/.config/autostart/casement-first-run.desktop"; fi
    note "they're applied at your next sign-in"
fi

# GNOME, KDE and other sign-in screens: have "Casement" already chosen for the next sign-in (best effort)
preselect_session() {
    local u f
    u=${USER:-$(id -un)}; f=/var/lib/AccountsService/users/$u
    if [[ -d /var/lib/AccountsService/users ]]; then   # GDM, LightDM and others read the user's session from here
        PRESELECTED=1
        if sudo test -f "$f" && sudo grep -q '^\[User\]' "$f"; then   # in [User], replacing any earlier choice
            sudo_ sed -i -e '/^\[User\]/,/^\[/{/^X\{0,1\}Session=/d}' -e 's/^\[User\]$/[User]\nXSession=casement\nSession=casement/' "$f" || true
        else
            sudo_ sh -c 'printf "[User]\nXSession=casement\nSession=casement\n" >> "$1"' sh "$f" || true
        fi
        sudo_ chmod 600 "$f" || true
    fi
    if command -v lightdm >/dev/null 2>&1; then
        PRESELECTED=1
        if [[ $DRY == 1 ]]; then echo "   would write: ~/.dmrc"; else printf '[Desktop]\nSession=casement\n' > "$HOME/.dmrc"; fi
    fi
    if [[ -f /var/lib/sddm/state.conf ]]; then   # SDDM remembers the last session here
        PRESELECTED=1
        sudo_ sed -i 's|^Session=.*|Session=/usr/share/xsessions/casement.desktop|' /var/lib/sddm/state.conf || true
    fi
}
PRESELECTED=0
if [[ $LXQT == 0 && ${XDG_CURRENT_DESKTOP:-} != *XFCE* ]]; then
    step "Choosing Casement for your next sign-in"
    preselect_session
fi

step "Done"
if [[ $LXQT == 1 ]]; then
    note "Sign out and back in to LXQt: Casement's taskbar, Start menu and window style take over there."
    note "The separate \"Casement\" session is on your sign-in screen too, if you'd rather keep LXQt as it was."
elif [[ ${XDG_CURRENT_DESKTOP:-} == *XFCE* ]]; then
    note "Casement is on. Sign out and back in once so everything starts fresh."
else
    if [[ $PRESELECTED == 1 ]]; then
        note "Sign out and sign in again. ${bold}Casement${off} is already chosen for you."
        note "If you see your old desktop instead, pick ${bold}Casement${off} on the sign-in screen (often under a gear or session menu)."
    else
        note "Sign out, pick ${bold}Casement${off} on the sign-in screen (often under a gear or session menu), and sign in."
    fi
fi
note "Update: run the same command again.   Remove: add  | bash -s -- --uninstall"
