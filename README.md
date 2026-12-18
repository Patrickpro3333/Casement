# Casement

**Linux that looks and works like Windows 11.**

Casement turns a Linux desktop into a close match for Windows 11: the taskbar, Start menu, quick settings,
Alt+Tab, Task View, sign-in screen and a start-up with no black screens. It is not a theme pack, most of it is
new code. You keep your current system; Casement is added as a choice on the sign-in screen.

Built and used daily on **CachyOS** (Arch-based) with **XFCE 4.20 on X11**.

> Not affiliated with Microsoft. Windows is a trademark of Microsoft Corporation. Casement contains no
> Microsoft code, images or sounds; the wallpaper and the sound effect are original.

**On this page:** [Install](#install) · [First sign-in](#first-sign-in) · [Shortcuts](#keyboard-shortcuts) ·
[Problems](#if-something-is-wrong) · [Update or remove](#update-or-remove) · [What it does](#what-it-does) ·
[For developers](#for-developers)

## Install

It takes about **5 to 15 minutes**. You only copy and paste commands into a terminal.

### 1. Find your system

| Your system | Open a terminal |
|---|---|
| Ubuntu, Kubuntu, Xubuntu, Lubuntu, Linux Mint, Pop!_OS, Debian | press **Ctrl+Alt+T**, or search the app menu for *Terminal* (Lubuntu: *QTerminal*) |
| Fedora | press the **Super/Windows** key, type *Terminal*, press Enter |
| Arch, CachyOS, EndeavourOS, Manjaro | start *Terminal* from the app menu (*Konsole* on KDE) |

Your current desktop can be XFCE, LXQt, GNOME, KDE or anything else. Other systems (openSUSE, NixOS, Void,
Alpine, Gentoo …) aren't supported yet: the installer stops with a message and changes nothing.

> **Tested:** Arch Linux with LXQt, and Ubuntu 24.04 with LXQt. CachyOS with XFCE is the daily system. The
> other systems above are supported by the installer but I haven't run each one myself. If one fails, open an
> issue and paste the last lines of the output.

### 2. Get ready (one command, once)

Paste the line for your system and press **Enter**. Type your password when asked: **nothing appears while you
type**, not even dots, and that's normal on Linux. Paste in a terminal with **Ctrl+Shift+V** (Ctrl+V doesn't
work in most terminals).

| Your system | Command |
|---|---|
| Ubuntu, Kubuntu, Xubuntu, Lubuntu, Linux Mint, Pop!_OS | `sudo apt update && sudo apt install -y curl` |
| Debian | `su -c "apt update && apt install -y sudo curl"` then `su -c "usermod -aG sudo $USER"`, then **log out and back in** |
| Fedora | `sudo dnf upgrade --refresh -y` |
| Arch, CachyOS, EndeavourOS, Manjaro | `sudo pacman -Syu` |

This installs `curl` (the tool that downloads the installer) and brings the system up to date. Fedora and the
Arch family already have `curl`.

### 3. Run the installer

Run it as yourself: **don't put `sudo` in front**.

```bash
curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash
```

<details><summary>No curl? Use wget instead</summary>

```bash
wget -qO- https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash
```
</details>

It asks up to two questions. Press **Enter** to take the suggested answer:

1. **Taskbar extras?** (suggested: yes) Live window previews, End Task and "Pin to taskbar". They are built from
   source and need XFCE 4.20 or newer; older systems skip this by themselves.
2. **Windows-style sign-in screen?** (suggested: **no**) Only asked on the Arch family. It *replaces* your login
   screen and switches you to LightDM.

When you see **== Done**, it's finished. To look first without changing anything, add `| bash -s -- --dry-run`.

### First sign-in

Open your menu and **sign out** (also called *log out*). Then:

| You ran it from | On the sign-in screen |
|---|---|
| **XFCE** or **LXQt** (Lubuntu) | just sign in again |
| **GNOME** (Ubuntu, Fedora) | click your name, then the **gear** at the bottom right, choose **Casement**, sign in |
| **KDE Plasma** (Kubuntu, Fedora KDE) | choose **Casement** in the *Session* list at the bottom left, sign in |
| anything else | look for a *Session* menu, often a small icon in a corner, choose **Casement** |

Give it a few seconds the first time: Casement finishes the look and restarts the taskbar once. Then press the
**Win** key: the Start menu opens. On a laptop, the battery and brightness button sits next to the clock.

Casement runs on X11. Wayland-only setups still get the "Casement" choice, which starts an X11 session.

### What you get

- **Look:** Fluent dark theme, Win11 icons, We10XOS cursor (30 px), Selawik font and the wallpaper. LXQt's Qt apps
  get a matching dark palette. These are downloaded from their authors' GitHub pages during the install.
- **Taskbar:** Start, Search, Task View, app buttons, tray, battery and brightness, clock, show-desktop, all
  left-aligned.
- **Start menu:** Pinned apps, All apps, search and Recommended (your most-opened apps).
- **Quick settings:** volume, brightness, battery and power mode.
- **Windows shortcuts** (below).

Your previous XFCE and LXQt settings are saved first, and uninstalling puts them back.

## Keyboard shortcuts

| Keys | Does |
|---|---|
| **Win** | Start menu |
| **Alt+Tab** / **Win+Tab** | switch windows, with previews / Task View and desktops |
| **Win+←/→/↑/↓** | snap a window to a half, maximize it, restore or minimize it |
| **Win+A** | quick settings |
| **Win+V** | clipboard history |
| **Win+Shift+S** or **Print** | snip part of the screen |
| **Win+X** | quick-link menu (Task Manager, Settings, Terminal…) |
| **Win+M** / **Win+Shift+M** | minimize all / restore |
| **Win+E** / **Win+I** / **Win+L** | file manager / settings / lock |
| **Ctrl+Alt+Del** | sign-out screen |

## If something is wrong

| Problem | Fix |
|---|---|
| The look or taskbar is missing or plain | open a terminal in the Casement desktop and run `~/.local/bin/casement-setup`; it applies everything again |
| A package wasn't found (for example `xfce4-docklike-plugin`) | the installer skips it and goes on; the taskbar then uses plain launchers. The package lists are at the top of `install.sh` |
| The installer says your system isn't supported | see the list in *Find your system*; open an issue and say which system you use |
| You want your old desktop back | *Update or remove*, below |

## Update or remove

- **Update:** run the install command from step 3 again.
- **Remove:**
  ```bash
  curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash -s -- --uninstall
  ```
  This puts your old XFCE and LXQt settings back and removes the Casement sign-in choice. Installed packages,
  themes and fonts stay; remove them with your package manager if you like.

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

## For developers

### Working on Casement

`install.sh` uses `link.sh`. If you cloned the repository to change it, run `bash link.sh` yourself. It links
every per-user file to your clone:
- `bin/` goes to `~/.local/bin`, the start-up entries to `~/.config/autostart`, the taskbar style to
  `~/.config/gtk-3.0`, and the other folders to `~/.local/share/xfce-win11/`.
- The desktop then runs straight from this folder, so whatever you edit here is live at once and shows up in git.
- An existing file that differs is kept as `<name>.before-link`.
- `bash link.sh --check` shows what it would do without changing anything.

The desktop runs whichever git branch is checked out, so switching branches switches your desktop too.

**Extras the installer leaves out**: tuned for one machine, or personal. They're run with `sudo`, and most take `undo`:
- `smooth-boot/install.sh`: boot splash on the Intel driver from the start (Intel graphics, mkinitcpio, Limine).
- `power-mode/install.sh`: CPU limits for the three power modes (tuned for an i7-8750H).
- `ram/install.sh`: a smaller compressed swap.
- `phone-sudo/setup.sh`: type `sudo` passwords from your phone, over Tailscale.
- `boot-splash/install.sh`: hand the boot splash over to the sign-in screen (Plymouth and LightDM).
- They *copy* from this folder into `/usr`, `/etc` and `/usr/local`. Root never runs code from your home
  folder, because a root program read from a folder you can write to would let any program of yours become root.
- Run them again after you change those parts.

### What the installer sets up

You don't need to install any of this yourself; it's listed so you know what's added.

| What | Used for |
|---|---|
| XFCE 4.18 or newer (4.20 for the taskbar extras), X11, xfwm4 with compositing | everything |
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

### Your own settings

- `~/.config/phone-sudo/phones`: your phones' Tailscale addresses, one per line (`tailscale status` lists them).
  With no file, the page lets nobody in.
- `~/.config/win11/`: Start menu pins, app-open counts and the taskbar battery switch. All are created automatically.

### Folders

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

### Tests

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
