# Casement

**Linux that looks and works like Windows 11.**

Casement turns an XFCE desktop into a close match for Windows 11, in how it looks and in how it behaves. It is
not a theme pack: most of it is new code. That code covers the Start menu, the quick settings, Alt+Tab,
Task View, the sign-in screen and a boot sequence with no black screens.

Built and used daily on **CachyOS** (Arch-based) with **XFCE 4.20 on X11**.

> Not affiliated with Microsoft. Windows is a trademark of Microsoft Corporation. Casement contains no
> Microsoft code, images or sounds; the wallpaper and the sound effect are original.

## Install

**Works on:**
- Arch, CachyOS, EndeavourOS and Manjaro;
- Ubuntu and its flavours (Lubuntu, Xubuntu, Kubuntu …) and Debian;
- Fedora.

Your current desktop can be XFCE, LXQt, GNOME, KDE or anything else.

The whole install is one command. Here it is step by step, for people who have never used a terminal.

### Step 1: open a terminal

| System | How |
|---|---|
| Ubuntu, Lubuntu, Xubuntu, Debian | press **Ctrl+Alt+T**, or open the app menu and search for *Terminal* (on Lubuntu: *QTerminal*) |
| Fedora | press the **Super/Windows** key, type *Terminal*, press Enter |
| Arch, CachyOS, EndeavourOS, Manjaro | open the app menu and start *Terminal* (or *Konsole* on KDE) |

### Step 2: make sure you have `curl`

`curl` is the small tool that downloads the installer. Some systems don't have it yet, so run the line for your
system. If it's already installed, the command just says so and changes nothing. Type your password when asked.

| Your system | Command |
|---|---|
| Ubuntu, Kubuntu, Xubuntu, Lubuntu, Linux Mint, Pop!_OS | `sudo apt update && sudo apt install -y curl` |
| Debian | `sudo apt update && sudo apt install -y curl` (no `sudo`? see *Debian* below) |
| Fedora | `sudo dnf install -y curl` |
| Arch, CachyOS, EndeavourOS, Manjaro | `sudo pacman -S --needed curl` |

Copy the line for your system, paste it into the terminal and press Enter:

```bash
# Ubuntu, Kubuntu, Xubuntu, Lubuntu, Linux Mint, Pop!_OS, Debian
sudo apt update && sudo apt install -y curl

# Fedora
sudo dnf install -y curl

# Arch, CachyOS, EndeavourOS, Manjaro
sudo pacman -S --needed curl
```

### Step 3: run the installer

Copy this line, paste it into the terminal and press **Enter**. Use **Ctrl+Shift+V** to paste: Ctrl+V doesn't
work in most terminals.

```bash
curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash
```

<details><summary>No curl? Use wget instead</summary>

```bash
wget -qO- https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash
```
</details>

Run it as yourself. Don't put `sudo` in front.

### Step 4: answer two questions

Press **Enter** to take the suggested answer.

1. **Taskbar extras?** (suggested: yes) Live window previews, End Task, and "Pin to taskbar" from the Start menu.
   They're built from source and need XFCE 4.20 or newer; older systems skip this by themselves.
2. **Windows-style sign-in screen?** (suggested: no) Only asked on Arch-based systems. It *replaces* your login
   screen.

### Step 5: type your password

When it asks for your password, type it and press Enter. **Nothing appears while you type**, not even dots;
that's normal on Linux.

### Step 6: wait

It installs the XFCE parts and downloads the theme, icons, cursors and font. This takes about **5 to 15 minutes**,
depending on your internet. It's finished when you see **== Done**.

### Step 7: sign out and back in

Open your menu and **sign out** (also called *log out*). Then:

| You ran it from | What to do on the sign-in screen |
|---|---|
| **XFCE** | just sign in again |
| **LXQt** (Lubuntu) | just sign in again |
| **GNOME** (Ubuntu, Fedora) | click your name, then the **gear** at the bottom right, choose **Casement**, sign in |
| **KDE Plasma** (Kubuntu, Fedora KDE) | choose **Casement** in the *Session* list at the bottom left, sign in |
| other sign-in screens | look for a *Session* menu, often a small icon in a corner, choose **Casement** |

At the first sign-in, give it a few seconds: Casement finishes setting up the look and restarts the taskbar
once. **That's it.**

### If something didn't change

- **The look or the taskbar is missing:** open a terminal in the Casement desktop and run
  `~/.local/bin/casement-setup`. It applies everything again.
- **You want your old desktop back:** see *Update or remove* below.
- **Preview first:** add `| bash -s -- --dry-run` to the command in Step 3 to see every step without changing
  anything.

### The look is applied automatically

There is nothing to set up yourself. The installer, or your first sign-in afterwards, applies:

- **Theme**: Fluent dark for windows and apps, and LXQt's Qt apps get a matching dark palette.
- **Icons**: Win11. **Cursor**: We10XOS at 30 px. **Font**: Selawik.
- **Taskbar**: Start, Search, Task View, app buttons, tray, battery and brightness, clock and show-desktop,
  left-aligned.
- **Start menu**: Pinned apps, All apps, search, and Recommended (your most-opened apps).
- **Quick settings**: volume, brightness, battery and power mode.
- **Windows shortcuts** (see below).
- **Wallpaper**.

The theme, icons, cursors and font are downloaded from their authors' GitHub pages during the install.

Your previous XFCE and LXQt settings are saved first, and uninstalling puts them back.

### Keyboard shortcuts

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

### Update or remove

- **Update**: run the same command again.
- **Remove**:
  ```bash
  curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash -s -- --uninstall
  ```
  This puts your old XFCE and LXQt settings back and removes the Casement sign-in choice. Installed packages,
  themes and fonts stay; remove them with your package manager if you like.
- **Preview first**: add `| bash -s -- --dry-run` to see every step without changing anything.

Casement runs on X11. Wayland-only setups still get the "Casement" choice at sign-in, which starts an X11 session.

## Set up on your Linux, step by step

The installer picks the right packages for your system by itself. What differs is how you get to a terminal,
what to do before you run it, and how you start Casement afterwards. Find your system below.

> **Tested:** Arch Linux with LXQt, and Ubuntu 24.04 with LXQt. CachyOS with XFCE is the daily system.
> Debian, Fedora, Linux Mint, Pop!_OS, Manjaro and EndeavourOS are supported by the installer but I haven't
> run each of them myself. If one of them fails, open an issue and paste the last lines of the output.

### Arch, CachyOS, EndeavourOS, Manjaro

1. Open a terminal, and bring the system up to date first so the packages match:
   ```bash
   sudo pacman -Syu
   ```
2. Run the installer (`curl` is already there):
   ```bash
   curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash
   ```
3. Say **yes** to *Taskbar extras*. On *Windows-style sign-in screen* the Arch family is the only one that is
   offered it; answer **no** unless you want it to replace your login screen (it switches you to LightDM).
4. Sign out. Pick **Casement** as the session (see the table in Step 7), then sign in.

If a package such as `xfce4-docklike-plugin` or `power-profiles-daemon` isn't found, the installer skips it and
carries on; the taskbar then uses plain launchers. The list of packages is at the top of `install.sh`.

### Ubuntu, Kubuntu, Xubuntu, Lubuntu, Linux Mint, Pop!_OS

1. Open a terminal (**Ctrl+Alt+T**), update, and install `curl`:
   ```bash
   sudo apt update && sudo apt install -y curl
   ```
2. Run the installer:
   ```bash
   curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash
   ```
3. Say **yes** to *Taskbar extras*. Where XFCE is older than 4.20 the installer skips them by itself.
4. Sign out. On Ubuntu (GNOME) click your name, then the **gear**, then choose **Casement**. On Kubuntu use the
   *Session* list at the bottom left. On **Lubuntu** just sign in again: Casement goes into LXQt itself.

### Debian

1. Log in as your normal user, not root. Debian doesn't always install `sudo` or `curl`; as root, run once:
   ```bash
   apt update && apt install -y sudo curl
   usermod -aG sudo YOUR_USERNAME
   ```
   Then log out and back in so the `sudo` group takes effect.
2. As your normal user, run the installer:
   ```bash
   curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash
   ```
3. Sign out and pick **Casement** in the *Session* menu of your sign-in screen.

### Fedora (Workstation, KDE and other spins)

1. Open **Terminal** and update:
   ```bash
   sudo dnf upgrade --refresh -y
   ```
2. Run the installer (`curl` is already there):
   ```bash
   curl -fsSL https://raw.githubusercontent.com/Patrickpro3333/Casement/main/install.sh | bash
   ```
3. Say **yes** to *Taskbar extras*; they need the `-devel` packages, which the installer fetches (about 200 MB).
4. Sign out. On Fedora Workstation (GNOME) click your name, then the **gear**, then **Casement**. On the KDE spin
   pick **Casement** in the *Session* list at the bottom left.

### Already on XFCE or LXQt

Run the same command from the Casement install step above. It restyles your desktop in place and saves your old
settings first. You don't have to pick another session: sign out and back in is enough.

### Other systems (openSUSE, NixOS, Void, Alpine, Gentoo …)

Not supported yet. The installer stops with a message instead of changing anything. If you want one of these
added, open an issue and say which system you use.

### After the install, on every system

- **Check it worked:** sign in to the *Casement* session. You should see the Windows 11 taskbar. Press the
  **Win** key for the Start menu.
- **Something looks plain or missing:** open a terminal and run `~/.local/bin/casement-setup`.
- **Laptop:** the battery and brightness button appears next to the clock on its own.
- **Go back:** run the install command again with `| bash -s -- --uninstall` (see *Update or remove*).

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

## Working on Casement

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

## What the installer sets up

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
