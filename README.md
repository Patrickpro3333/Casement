# Casement

**Make Linux look and work like Windows 11.**

Casement gives your Linux computer the Windows 11 taskbar, Start menu, quick settings, Alt+Tab and Task View,
plus a Windows-style sign-in screen. Your own system stays as it is: after the install, "Casement" shows up as a
choice on the sign-in screen, and you can remove it any time.

![The Casement desktop: Start menu open above the Windows 11 style taskbar](docs/screenshot.png)

> Not affiliated with Microsoft. Windows is a trademark of Microsoft Corporation. Casement contains no
> Microsoft code, images or sounds; the wallpaper and the sound effect are original.

## Quick start

1. **Open a terminal** (a window where you type commands). On most systems press **Ctrl+Alt+T**.
2. **Copy this line, paste it, press Enter** (paste with **Ctrl+Shift+V**):
   ```bash
   curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash
   ```
3. **Sign out, then sign in again.** Casement is already chosen for you (see [First sign-in](#first-sign-in)).

That one line does everything: it asks no questions, updates your system, installs all the parts and sets up
the look. It takes 5 to 15 minutes. If it says `curl: command not found`, or you'd like every step explained,
use the guide below.

**On this page:** [Install](#install) · [First sign-in](#first-sign-in) · [Shortcuts](#keyboard-shortcuts) ·
[Problems](#if-something-is-wrong) · [Update or remove](#update-or-remove) · [What it does](#what-it-does) ·
[For developers](#for-developers)

## Install

### Step 1: open a terminal

| Your system | How to open a terminal |
|---|---|
| Ubuntu, Kubuntu, Xubuntu, Lubuntu, Linux Mint, Pop!_OS, Debian | press **Ctrl+Alt+T**, or search the app menu for *Terminal* (Lubuntu: *QTerminal*) |
| Fedora | press the **Windows (Super)** key, type *Terminal*, press Enter |
| Arch, CachyOS, EndeavourOS, Manjaro | open *Terminal* from the app menu (*Konsole* on KDE) |

Not on the list (openSUSE, NixOS, Void, Alpine, Gentoo …)? Casement doesn't support it yet. The installer stops
with a message and changes nothing.

### Step 2: make sure you have `curl`

`curl` is the tool that downloads the installer. **Fedora, Arch, CachyOS, EndeavourOS and Manjaro already have it:
skip to Step 3.** On the others, copy the line, paste it into the terminal and press **Enter**. If it asks for your
password, type it and press Enter. **Nothing shows while you type**, not even dots. That is normal.

**Ubuntu, Kubuntu, Xubuntu, Lubuntu, Linux Mint, Pop!_OS**
```bash
sudo apt update && sudo apt install -y curl
```

**Debian** (it often has no `sudo` yet; this adds it. You need the *root* password you set during the install)
```bash
su -c "apt update && apt install -y sudo curl && usermod -aG sudo $USER"
```
Then **log out and log back in**, and continue.

### Step 3: run the installer

Copy this line, paste it and press **Enter**. Don't put `sudo` in front.

```bash
curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash
```

<details><summary>No curl? Use wget instead</summary>

```bash
wget -qO- https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash
```
</details>

It asks **nothing**. It updates your system, installs everything Casement needs (including the taskbar extras
with window previews and End Task) and sets up the look. Wait until you see **== Done**.

Want something different? Add one of these at the very end of the line, after `| bash -s --`:

| Add | What it does |
|---|---|
| `--dry-run` | shows every step without changing anything |
| `--signin` | also installs the Windows-style sign-in screen (Arch-type systems only; it *replaces* your login screen) |
| `--ask` | asks before the optional parts instead of installing them |

For example: `curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash -s -- --dry-run`

### First sign-in

Open your menu and **sign out** (also called *log out*), then sign in again. **Casement is already chosen for
you.** If you still see your old desktop, pick Casement yourself:

| You installed from | On the sign-in screen |
|---|---|
| **XFCE** or **LXQt** (Lubuntu) | nothing to pick: just sign in again |
| **GNOME** (Ubuntu, Fedora) | click your name, then the **gear** at the bottom right, choose **Casement** |
| **KDE Plasma** (Kubuntu, Fedora KDE) | pick **Casement** in the *Session* list at the bottom left |
| anything else | look for a *Session* menu (often a small icon in a corner) and pick **Casement** |

The first time, wait a few seconds while it finishes setting up. Then press the **Windows key**: the Start menu
opens. On a laptop, the battery and brightness button sits next to the clock.

### What you get

- **A Windows 11 look:** dark theme, icons, cursor, font and wallpaper.
- **A taskbar** on the left with Start, Search, Task View, your apps, the tray, the clock and show-desktop.
- **A Start menu** with pinned apps, all apps, search and your most-used apps.
- **Quick settings** for volume, brightness, battery and power mode.
- **Windows shortcuts**, listed below.

Your old settings are saved first, and removing Casement puts them back.

<details><summary>Technical notes</summary>

- Casement runs on X11. On a Wayland-only system you still get the "Casement" choice; it starts an X11 session.
- The theme, icons, cursors and font are downloaded from their authors' GitHub pages during the install.
- Built and used daily on CachyOS with XFCE 4.20. The installer is tested on Arch Linux with LXQt and Ubuntu
  24.04 with LXQt. Debian, Fedora, Linux Mint, Pop!_OS, Manjaro and EndeavourOS are supported but I haven't run
  each one myself. If one fails, open an issue and paste the last lines of the output.
</details>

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
| The installer says your system isn't supported | see the note under *Step 1*; open an issue and say which system you use |
| You want your old desktop back | *Update or remove*, below |

## Update or remove

- **Update:** run the install command from *Step 3* again.
- **Remove:**
  ```bash
  curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash -s -- --uninstall
  ```
  This puts your old XFCE and LXQt settings back and removes the Casement sign-in choice. Installed packages,
  themes and fonts stay; remove them with your package manager if you like.

## What it does

**Taskbar and Start menu** (one Rust/GTK program that runs in the background, in `rust/`; the installer builds it)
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

The taskbar and Start menu program is written in Rust (`rust/`). After you change it, rebuild it:
`cargo build --release --manifest-path rust/Cargo.toml`, then `bash link.sh` the first time. Until it has been
built, `~/.local/bin/win11-quick-settings` points at the older Python version in `bin/`, which still works.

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
| Rust 1.80 or newer, `gtk3`, `libwnck3`, `libcanberra` (and their build headers) | building the taskbar program |
| `python-gobject`, `libwnck3`, `python-xlib`, `python-cairo` | the Welcome cover and setup scripts |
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
| `rust/` | the taskbar/Start menu program |
| `bin/` | the launcher, setup scripts, phone-sudo, and the older Python taskbar program |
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
| `docs/` | the screenshot at the top of this page |

### Tests

```bash
cargo test --manifest-path rust/Cargo.toml   # the taskbar/Start menu program
python3 -I tests/test_recommended.py      # Python version: Start menu: Recommended
python3 -I tests/test_battery_time.py     # battery panel: time left
python3 -I tests/test_battery_icon.py     # battery icon, hiding it from the taskbar
bash session-cover/tests/run.sh           # Welcome cover (needs Xephyr; opens a small window for ~40 s)
```

The Python tests check `bin/win11-quick-settings` in this folder.

## License

Casement is free software under the **GNU General Public License v3.0 or later** (see `LICENSE`).
You may use it, change it and share it. If you share a changed version, it must stay under the same license.
The patches in `patches/` change GPL-licensed XFCE plugins and stay under those plugins' own licenses.
