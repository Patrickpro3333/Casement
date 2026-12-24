# Patches to XFCE taskbar plugins

Both apply with `patch -p1` to the official release archives:

| Patch | Applies to | SHA-256 of the archive |
|---|---|---|
| `docklike-0.5.1.patch` | `xfce4-docklike-plugin-0.5.1.tar.xz` | `9d7b355c2be37fb0a73b77b4ed75f092d23c012a67b102c9f847c55ddc3095df` |
| `xfce4-panel-4.20-systray.patch` | every `xfce4-panel-4.20.x.tar.bz2` | in `install.sh` (`PANEL_SHA`) |
| `xfce4-panel-4.18-systray.patch` | every `xfce4-panel-4.18.x.tar.bz2` (Ubuntu 24.04, Lubuntu, Debian 12) | in `install.sh` (`PANEL_SHA`) |

The archives are on https://archive.xfce.org.

**Docklike** (app buttons):
- Windows-style hover previews, including of minimized windows; clicking one closes the preview.
- End Task and Add to Desktop in the right-click menu.
- Pin and unpin events, used by the Start menu's "Pin to taskbar".

Build it with `meson setup _build --prefix=/usr && ninja -C _build`. Then copy `_build/src/libdocklike.so` over
`/usr/lib/xfce4/panel/plugins/libdocklike.so` (keep the original) and run `xfce4-panel -r`.

**XFCE panel tray** (`plugins/systray`): the overflow arrow comes first, the Start, Search and Task View buttons keep
their box while what they open is on screen (the tray runs inside the taskbar), plus the spacing used by the
Windows-style tray. Build the panel as usual and replace only `libsystray.so` in the same plugins folder.

Rebuild after these packages update.
