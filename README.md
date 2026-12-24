# Casement

**Make Linux look and work like Windows 11.**

Casement gives your Linux computer the Windows 11 taskbar, Start menu, quick settings, Alt+Tab and Task View,
plus a Windows-style sign-in screen. Your own system stays as it is: after the install, "Casement" shows up as a
choice on the sign-in screen, and you can remove it any time.

![The Casement desktop: Start menu open above the Windows 11 style taskbar](docs/screenshot.png)

[![Casement trailer: Start menu, search, Alt+Tab, snapping, quick settings and Task View. Click for the full video.](docs/trailer.gif)](docs/trailer.mp4)

*Click the preview to watch the trailer with narration and music (54 seconds). It's also on the
[Casement website](https://patrickpro3333.github.io/Casement/), next to the install command.*

> Not affiliated with Microsoft. Windows is a trademark of Microsoft Corporation. Casement contains no
> Microsoft code or sounds; the wallpaper and the sound effect are original. It does include two open-source
> Microsoft projects, each with its license: the Fluent System Icons (MIT) and the Selawik font (SIL OFL).

## Quick start

1. **Open a terminal** (a window where you type commands). On most systems press **Ctrl+Alt+T**.
2. **Copy this line, paste it, press Enter** (in a terminal, paste with **Ctrl+Shift+V**):
   ```bash
   curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash
   ```
   If it asks for your password, type it and press Enter. You won't see anything while you type. That's normal.
3. **Wait for `== Done`** (5 to 15 minutes). It asks no questions.
4. **Sign out, then sign in again.** You're now in Casement (see [First sign-in](#first-sign-in) if not).

Got `curl: command not found`? Or want every step explained? Use the step-by-step guide below.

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

<details><summary>Extra choices (most people don't need these)</summary>

Use one of these lines instead of the one above.

Just show what it would do, and change nothing:
```bash
curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash -s -- --dry-run
```

Also add the Windows-style sign-in screen (Arch, CachyOS, EndeavourOS, Manjaro only). It *replaces* your
current sign-in screen:
```bash
curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash -s -- --signin
```

Ask me before each optional part:
```bash
curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash -s -- --ask
```
</details>

### First sign-in

Open your menu and **sign out** (also called *log out*), then sign in again. **Casement is already chosen for
you.** If you still see your old desktop, pick Casement yourself:

| You installed from | On the sign-in screen |
|---|---|
| **XFCE** or **LXQt** (Lubuntu) | nothing to pick: just sign in again |
| **GNOME** (Ubuntu, Fedora) | click your name, then the **gear** at the bottom right, choose **Casement** |
| **KDE Plasma** (Kubuntu, Fedora KDE) | pick **Casement** in the *Session* list at the bottom left |
| anything else | look for a *Session* menu (often a small icon in a corner) and pick **Casement** |

On Casement's own sign-in screen (`--signin`), the **screen** button at the bottom right, next to power, picks the
desktop: Casement, plain XFCE, or any other you have installed. It remembers your choice for the next time.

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

- Casement needs X11, the older of Linux's two display systems (the newer one is Wayland). You don't have to
  change anything: picking "Casement" at sign-in starts X11 for you.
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
| The look or taskbar is missing, or looks plain | open a terminal while in Casement and run `~/.local/bin/casement-setup`. It sets everything up again |
| The installer says a package wasn't found | nothing to do. It skips that part and keeps going; the taskbar just has simpler app buttons |
| The installer says your system isn't supported | Casement doesn't work on it yet. [Open an issue](https://github.com/Patrickpro3333/Casement/issues) and say which system you use |
| Something else went wrong | run the install line again. If it still fails, [open an issue](https://github.com/Patrickpro3333/Casement/issues) and paste the last lines it printed |
| You want your old desktop back | see *Remove*, just below |

## Update or remove

- **Update:** run the same install line again.
  ```bash
  curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash
  ```
- **Remove:**
  ```bash
  curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash -s -- --uninstall
  ```
  This puts your old desktop settings back and takes "Casement" off the sign-in screen. The extra apps,
  themes and fonts it installed stay on your computer; they don't change anything unless you use them.

## What it does

**Taskbar and Start menu** (a Rust/GTK program that runs in the background; the installer builds it from `rust/`)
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
  - Alt+Tab with live window previews, including minimized windows, and an X on each to close it.
  - Task View with virtual desktops.
- Other tools:
  - Snipping tool.
  - Clipboard history (Win+V).
  - Sign-out screen.
- Taskbar tweaks, as patches to two XFCE taskbar plugins (`patches/`):
  - Windows-style app buttons with hover previews, End Task and Add to Desktop.
  - A tray with an overflow arrow.

**Sign-in and start-up**
- A Windows 11-style sign-in screen for LightDM (`lightdm-theme/win11`): lock screen, password, Welcome, and a
  desktop button next to power that switches between the desktops you have installed.
- **No black screens** from power-on to desktop:
  - the boot splash runs on the real graphics driver from the start (`smooth-boot`);
  - the splash hands over straight to the sign-in screen (`boot-splash`);
  - the "Welcome" screen stays until the desktop has fully drawn, then switches in one frame (`session-cover`).

**Extras**
- `phone-sudo`: type `sudo` passwords from your phone. A small web page, reachable only over your own
  Tailscale network and only from the phones you list. Tailscale runs only while a prompt is open.
- `ram`: compressed swap without zram's fixed cost, huge pages only on request, and a few on-demand services, for lower memory use at idle.
- `power-mode`: Windows-style power modes (Save Energy / Balanced / Maximum Performance).

## For developers

### Working on Casement

`install.sh` uses `link.sh`. If you cloned the repository to change it, run `bash link.sh` yourself. It links
every per-user file to your clone:
- the built programs (`rust/target/release/`) go to `~/.local/bin`, the start-up entries to `~/.config/autostart`, the taskbar style to
  `~/.config/gtk-3.0`, and the other folders to `~/.local/share/xfce-win11/`.
- The desktop then runs straight from this folder, so whatever you edit here is live at once and shows up in git.
- An existing file that differs is kept as `<name>.before-link`.
- `bash link.sh --check` shows what it would do without changing anything.

The desktop runs whichever git branch is checked out, so switching branches switches your desktop too.

All of Casement's programs are written in Rust, in `rust/`: the taskbar and Start menu (`src/main.rs`) and the
small helpers (`src/bin/`: the `win11` launcher, `casement-setup`, the Welcome cover, phone-sudo and the rest).
After you change one, rebuild: `cargo build --release --manifest-path rust/Cargo.toml`. Run `bash link.sh` after
adding a new program.

**Extras the installer leaves out**: tuned for one machine, or personal. They're run with `sudo`, and most take `undo`:
- `smooth-boot/install.sh`: boot splash on the Intel driver from the start (Intel graphics, mkinitcpio, Limine).
- `power-mode/install.sh`: CPU limits for the three power modes (tuned for an i7-8750H).
- `ram/install.sh`: compressed swap without zram's fixed cost (zswap and an 8 GB swap file, btrfs), and huge pages only for programs that ask (frees about 180 MB in all). Three minutes after sign-in it also compresses, once, what the desktop loaded but doesn't use.
- `phone-sudo/setup.sh`: type `sudo` passwords from your phone, over Tailscale, which then runs only while a prompt is open.
- `boot-splash/install.sh`: hand the boot splash over to the sign-in screen (Plymouth and LightDM).
- They *copy* from this folder into `/usr`, `/etc` and `/usr/local`. Root never runs code from your home
  folder, because a root program read from a folder you can write to would let any program of yours become root.
- Run them again after you change those parts.

### What the installer sets up

You don't need to install any of this yourself; it's listed so you know what's added.

| What | Used for |
|---|---|
| XFCE 4.18 or newer (4.20 for the taskbar extras), X11, xfwm4 with compositing | everything |
| Rust 1.80 or newer, `gtk3`, `libwnck3`, `libcanberra`, `libxdamage` (and their build headers) | building Casement's programs |
| `xfce4-genmon-plugin` | the battery and brightness button |
| `lightdm`, `lightdm-webkit2-greeter` | the sign-in screen |
| `upower`, `power-profiles-daemon` | battery panel and power modes |
| `tmux`, `tailscale` | phone-sudo only |

The look also uses these. The install downloads them from their authors, except the two marked as included:
- the **Fluent** GTK theme (vinceliuice);
- the **Win11** icon theme (yeyushengfan258);
- Microsoft's **Fluent System Icons** (MIT license): the volume, search, power and other interface icons. They are included in `config/icons/Casement-Fluent/`, with their license;
- the **We10XOS** cursors;
- the **Selawik** font (open source, SIL OFL), copied into `lightdm-theme/win11/fonts/` for the sign-in screen.

### Your own settings

- `~/.config/phone-sudo/phones`: your phones' Tailscale addresses, one per line (`tailscale status` lists them).
  With no file, the page lets nobody in.
- `~/.config/win11/`: Start menu pins, app-open counts and the taskbar battery switch. All are created automatically.

### Folders

| Folder | What |
|---|---|
| `rust/` | all of Casement's programs: the taskbar/Start menu, the launcher, setup, the Welcome cover, phone-sudo |
| `smooth-boot/`, `boot-splash/` | boot and sign-in hand-over fixes (system files, `sudo`) |
| `lightdm-theme/win11/` | the sign-in screen |
| `phone-sudo/` | the phone password page and its services |
| `power-mode/`, `ram/` | power modes, memory savings |
| `config/` | GTK styling for the taskbar buttons |
| `autostart/` | start-up entries |
| `patches/` | changes to the Docklike taskbar plugin and the XFCE panel's tray |
| `tests/` | install tests in fresh Ubuntu, Fedora and Arch containers, the installer's update, and the Welcome cover tests |
| `wallpaper/`, `sounds/` | the original wallpaper (SVG) and volume sound |
| `docs/` | the website (GitHub Pages; its look is in `DESIGN.md`), the screenshot and the trailer |

### Tests

```bash
cargo test --manifest-path rust/Cargo.toml        # every program (Start menu, battery panel, setup, phone page...)
cargo build --release --examples --manifest-path rust/Cargo.toml && bash tests/session-cover.sh
                                                  # Welcome cover (needs Xephyr; opens a small window for ~40 s)
bash tests/install-in-containers.sh               # the whole install, in fresh containers (needs podman)
bash tests/installer-update.sh                    # the installer updating its copy, also after GitHub's history changed
```

## License

Casement is free software under the **GNU General Public License v3.0 or later** (see `LICENSE`).
You may use it, change it and share it. If you share a changed version, it must stay under the same license.
The patches in `patches/` change GPL-licensed XFCE plugins and stay under those plugins' own licenses.
