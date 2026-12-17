# Casement

**Linux that looks and works like Windows 11.**

Casement turns an XFCE desktop into a close match for Windows 11, in how it looks and in how it behaves. It is
not a theme pack: most of it is new code. That code covers the Start menu, the quick settings, Alt+Tab,
Task View, the sign-in screen and a boot sequence with no black screens.

Built and used daily on **CachyOS** (Arch-based) with **XFCE 4.20 on X11**.

> Not affiliated with Microsoft. Windows is a trademark of Microsoft Corporation. Casement contains no
> Microsoft code, images or sounds; the wallpaper and the sound effect are original.

## What it does

**Taskbar and Start menu** (`bin/win11-quick-settings`, one Python/GTK program that runs in the background)
- Start menu:
  - Pinned apps, All apps and search.
  - **Recommended**: lists your most-opened apps, counted each time an app's first window opens, wherever it was started from.
  - Right-click options: pin to Start or to the taskbar, add to the desktop.
- Quick settings flyout: volume with device picker, brightness, and a battery panel. The panel has:
  - an iPhone-style battery with the percentage cut out of it;
  - "On battery · lasts about 2 h", learned from your real power use;
  - Power mode buttons;
  - a switch to hide the battery from the taskbar.
- Window switching:
  - Alt+Tab with live window previews, including minimized windows.
  - Task View with virtual desktops.
- Other tools:
  - Snipping tool.
  - Clipboard history (Win+V).
  - Sign-out screen.
- Taskbar tweaks, as patches to two XFCE taskbar plugins (`patches/`):
  - Windows-style app buttons with hover previews, End Task and Add to Desktop.
  - A tray with an overflow arrow.

**Sign-in and start-up**
- A Windows 11-style sign-in screen for LightDM (`lightdm-theme/win11`): lock screen, password, Welcome.
- **No black screens** from power-on to desktop:
  - the boot splash runs on the real graphics driver from the start (`smooth-boot`);
  - the splash hands over straight to the sign-in screen (`boot-splash`);
  - the "Welcome" screen stays until the desktop has fully drawn, then switches in one frame (`session-cover`).

**Extras**
- `phone-sudo`: type `sudo` passwords from your phone. A small web page, reachable only over your own
  Tailscale network and only from the phones you list.
- `ram`: smaller compressed-swap index and a few on-demand services, for lower memory use at idle.
- `power-mode`: Windows-style power modes (Save Energy / Balanced / Maximum Performance).

## Status

This is a personal setup published as-is. Read a script before running it.

**Your own files: `bash link.sh`.** This links every per-user file to this folder:
- `bin/` goes to `~/.local/bin`, the start-up entries to `~/.config/autostart`, the taskbar style to
  `~/.config/gtk-3.0`, and the other folders to `~/.local/share/xfce-win11/`.
- The desktop then runs straight from this folder, so whatever you edit here is live at once and shows up in git.
- An existing file that differs is kept as `<name>.before-link`.
- `bash link.sh --check` shows what it would do without changing anything.

The desktop runs whichever git branch is checked out, so switching branches switches your desktop too.

**System parts**, run with `sudo` and most take `undo`:
- `smooth-boot/install.sh`, `boot-splash/install.sh`, `ram/install.sh`, `power-mode/install.sh`,
  `phone-sudo/setup.sh`, and `bin/win11-login.sh install` for the sign-in screen.
- They *copy* from this folder into `/usr`, `/etc` and `/usr/local`. Root never runs code from your home
  folder, because a root program read from a folder you can write to would let any program of yours become root.
- Run them again after you change those parts.

## Needs

| What | Used for |
|---|---|
| XFCE 4.20, X11, xfwm4 with compositing | everything |
| `python-gobject`, `libwnck3`, `python-xlib`, `python-cairo` | the taskbar program and the Welcome cover |
| `xfce4-genmon-plugin` | the battery and brightness button |
| `lightdm`, `lightdm-webkit2-greeter` | the sign-in screen |
| `upower`, `power-profiles-daemon` | battery panel and power modes |
| `tmux`, `tailscale` | phone-sudo only |

The look also uses these, which are not included (get them from their authors):
- the **Fluent** GTK theme (vinceliuice);
- the **Win11** icon theme (yeyushengfan258);
- the **We10XOS** cursors;
- the **Selawik** font (open source, SIL OFL), copied into `lightdm-theme/win11/fonts/` for the sign-in screen.

## Your own settings

- `~/.config/phone-sudo/phones`: your phones' Tailscale addresses, one per line (`tailscale status` lists them).
  With no file, the page lets nobody in.
- `~/.config/win11/`: Start menu pins, app-open counts and the taskbar battery switch. All are created automatically.

## Folders

| Folder | What |
|---|---|
| `bin/` | the programs (taskbar/Start menu app, launcher, setup scripts, phone-sudo) |
| `session-cover/` | the Welcome cover, with its tests |
| `smooth-boot/`, `boot-splash/` | boot and sign-in hand-over fixes (system files, `sudo`) |
| `lightdm-theme/win11/` | the sign-in screen |
| `phone-sudo/` | the phone password page and its services |
| `power-mode/`, `ram/` | power modes, memory savings |
| `config/` | GTK styling for the taskbar buttons |
| `autostart/` | start-up entries |
| `patches/` | changes to the Docklike taskbar plugin and the XFCE panel's tray |
| `tests/` | tests for the Start menu and battery panel |
| `wallpaper/`, `sounds/` | the original wallpaper (SVG) and volume sound |

## Tests

```bash
python3 -I tests/test_recommended.py      # Start menu: Recommended
python3 -I tests/test_battery_time.py     # battery panel: time left
python3 -I tests/test_battery_icon.py     # battery icon, hiding it from the taskbar
bash session-cover/tests/run.sh           # Welcome cover (needs Xephyr; opens a small window for ~40 s)
```

The Python tests check the installed copy in `~/.local/bin`.

## License

Casement is free software under the **GNU General Public License v3.0 or later** (see `LICENSE`).
You may use it, change it and share it. If you share a changed version, it must stay under the same license.
The patches in `patches/` change GPL-licensed XFCE plugins and stay under those plugins' own licenses.
