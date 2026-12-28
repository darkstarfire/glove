# Glove

*Leia em português: [README.md](README.md)*

A lightweight Linux desktop written in Rust, with a look inspired by the "gel" era of the
2000s: translucent buttons, fine pinstripes, brushed metal, soft shadows and a magnifying
Dock. All artwork is original and drawn in code (Mac OS X Tiger is the style reference, never
copied); the only ready-made images are the glove logo and the Glove OS wallpaper.

The interface speaks **Portuguese and English** (it follows the system language) and new
languages are added with a `.po` file — see [Languages](#languages).

## Glove OS: a Brazilian distribution

**Glove OS** is a Linux distribution **made in Brazil**. Inside, it is Debian 13: the same
packages, repositories and updates, 100% compatible. Outside, it is Glove: a desktop written from
scratch in Rust (a Wayland compositor, an interface library and 38 apps of its own), with the
"gel" look of the 2000s and its own identity, from the boot menu to `fastfetch`. Portuguese is its
native language: texts are born in Portuguese in the code, and English comes as a translation.

It was created by a **Brazilian software engineer with more than 22 years on Linux** who was bored
and wanted to practice AI in "different places": instead of one more website or one more app, a
whole system, with a compositor, every pixel drawn in code, an installer and an ISO, built
together with an AI (Claude).

**Download:** each version's ISO is on the [Releases](https://github.com/fabioaacarneiro/glove/releases) page
(see [Glove OS (the distribution, as an ISO)](#glove-os-the-distribution-as-an-iso)).

## Current state

Look and behavior baseline: **Mac OS X 10.4 Tiger** (plus a Pinstripes theme for the
10.0–10.2 look). From the [plan](docs/PLANO.md) (in Portuguese), these are done:
- the whole era (phases 1 to 9.16, with the interface in **Portuguese and English**);
- phase 10 (beyond the era);
- the **Glove OS** installer and ISO (11);
- the document editor, now **Glove Writer** (12 and 28);
- simpler computers (13);
- screenshots with drawing (14);
- modern wallpaper (15);
- a complete Disks app and the system password prompt (16);
- updates (17);
- the **Modern** look with the Mide icons (21);
- the requests from real use (18 to 22);
- Jangada on the WebKitGTK engine (23 and 25).

Still in progress:
- everything drawn by the **GPU** (27);
- GTK and Qt apps with the Glove look (29);
- English everywhere inside the code (24).

Mac-like shortcuts for every program (26) have not started yet. Larger changes are planned with
[OpenSpec](openspec/) (proposal, requirements, design and tasks). How to use each feature:
[docs/USAGE.md](docs/USAGE.md).

**System (the `glove` compositor)**

- Its own Wayland compositor (Smithay), running as a **full session** (DRM/KMS + libinput) or
  **inside a window**
- **Multiple displays**: extend, mirror or main only; resolution and scale per screen; sharp on
  HiDPI and fractional scaling
- **Automatic scale** from the native resolution and the screen size (Full HD under 16" at 1.25×;
  2K at 1.5× or 1.25×; 4K at 1.75× or 1.5×; 8K at 2× or 1.75×), checked again as soon as the GPU
  starts drawing, on the login screen too
- **X11 apps** through Xwayland, with Glove's title bar
- Global menu bar: main menu (Recent Items, Force Quit, Sleep, Shut Down…), the app menu, **each
  app's own menus**, submenus and keyboard navigation; Wi-Fi, volume, battery (time left, health and cycles, also for third-party batteries and Chromebooks whose firmware does not recognise the battery: the `glove-battery` service reads it straight from the EC and shuts the computer down before it runs out) and display extras,
  clock and user name (fast user switching); **tray icons** (Telegram, Discord, Steam… with each app's menu)
- Glass **Dock** with magnification, bouncing icons, context menus, auto-hide, bottom/left/right
  position, **Scale** and **Genie** minimize effects (deformation done on the GPU), live
  thumbnails and a Trash that fills up; folder **stacks** (Downloads) as a fan, grid or list, with
  the Dock kept in view while a stack is open
- Windows with shadows, close/minimize/zoom, move (also across displays) and resize; **Super+Tab**
  app switcher; **Exposé** and hot corners
- **The desktop works like Files**: items from the Desktop folder and the disks, with menus, drag
  and drop, in-place rename, Arrange By, Clean Up and View Options (Ctrl+J)
- **Widget Dashboard** (F12): Clock, Calendar, Calculator, Weather (Open-Meteo), Note, System
  Monitor and Dictionary
- **All Apps** (F4 or the rocket in the Dock): every installed app full screen, over the blurred
  wallpaper, on a fixed **7 × 5** grid with large icons. Pages slide with the mouse wheel, by
  dragging the screen, with the dots or with the keyboard. It has search, **7 × 3** folders with
  pages too (Utilities and your own) and drag-to-arrange (hold an icon until they all wiggle).
  Everything is moved by the GPU
- **Wallpaper** the same on every display, one per display or as a **panorama** (one picture across
  the displays, side by side or stacked), and **animated** (a video, played from a light cached
  copy and paused when the screen is locked, on battery or with a full-screen app)
- **Desktops** (Ctrl+Super+arrows; with Shift the window comes along), also in a strip in Exposé,
  where windows can be dragged from one desktop to another
- **Notification center**: bubbles for app notifications (the standard Linux service, the one
  `notify-send` uses), the center in the menu bar and Do Not Disturb
- **Full screen** (Ctrl+Super+F) and three- and four-finger touchpad **gestures**
- **Quick Search** (Super+Space): installed apps, Preferences panes and files
- **Screenshots** of the whole screen, an area or a window, on any display
- Force Quit that detects unresponsive apps; screen lock (PAM), screen blanking, laptop lid,
  volume and brightness keys
- **System password** (`glove-auth`, the polkit agent): any program that asks for administrator
  permission through polkit (Disks, gnome-disks, Flatpak, NetworkManager, `pkexec`) shows Glove's
  password window
- Accessibility: zoom, inverted colors, large cursor
- Classic Mac-style **cursors** across the whole system (GTK, Qt and X11 apps too)
- Drag and drop between apps, text and file clipboard
- Glove's Open/Save sheet also for other apps (FileChooser portal: Firefox, Chromium…)
- Share a monitor with the apps that ask through the ScreenCast portal (Linux, with PipeWire): Glove asks which one first
- Extended screen: an app (to use a tablet as a monitor, for example) asks the same portal for a virtual screen, to the right of the monitors; when it ends, the screen goes away and its windows come back
- **AppImage** with a double click: runs it, or installs it by dragging the icon onto Applications
- Installing Firefox on Glove OS gives it the **Glove theme** (brushed metal, all three window buttons)
- **Light** (default, Tiger), **Pinstripes**, **Metal** and **Graphite** themes, plus the **Modern
  Light** and **Modern Dark** appearance (flat, rounded, with dark mode); icons from the **Glove**
  PNG icon theme (the default, generated from Glove's drawings and published as glove-icons; lighter
  than drawing them at run time), **Mide** (modern icons from the Mide project, light and dark,
  included) or another system theme
- **Reduce effects** (Preferences ▸ Appearance), for simpler computers
- Redraws only what changed: 0% CPU when idle
- **A start that gets everything ready**: while the "Starting session" panel is on screen, Glove
  prepares the wallpaper, the Dock, the menus, the widgets and the first page of All Apps, and
  sends it all to the GPU (see [Smoothness](#smoothness))

- **Windows that fit themselves**: when the work area changes (the Dock stops hiding, changes size
  or side), zoomed windows meet the Dock and the ones that would go under it move up; the ones that
  come back from the Dock, from hidden or from another desk fit themselves too
- **Games**: Steam (with Proton), GameMode and MangoHud are a choice (Preferences ▸ Games), not in
  the ISO. **Game mode** turns on with a fullscreen game in front (by its name, such as the
  `steam_app_*` windows and Proton's `.exe`, or by what the window asks) and holds while the same
  window stays in front: no animations, notifications held and GameMode called. Also: the mouse held
  and every key for the game (Super+Esc lets go), the screen kept on, frame timing, explicit sync,
  fullscreen straight to the screen and variable refresh. On an NVIDIA card without explicit sync,
  Steam opens with `-cef-disable-gpu-compositing` (its pages came garbled)

**Session and login**

- Its own login screen on greetd (`glove-login`), with session choice; a code-drawn Plymouth
  splash; first-run assistant; Shut Down/Restart with countdown

**Apps (all built with glove-ui and original artwork)**

| App | What it does |
|---|---|
| Files | The Tiger file browser: metal, sidebar (with the disks nobody mounted, in gray: a click mounts and opens), columns/list/icons, preview, copy/move with progress, Trash, Get Info, smart folders, compress, eject, color labels, Open With, Connect to Server (smb, sftp, ftp, webdav) and Network |
| Preferences | "Show All" grid with the era's panes (Appearance, Desktop & Screen Saver, Dock, Displays, Sound, Network, Power Saving, Keyboard, Mouse, Trackpad, Date & Time, Accounts, International, Startup Items, Accessibility, Terminal…) |
| Terminal | Alacritty core: truecolor, nvim/htop, mouse, OSC 52, themes, Nerd Font |
| Glove Writer | A word processor: a new document starts on a grid of types (Rich Text, Markdown, OpenDocument and Word), and it opens and saves RTF, Markdown, `.odt` and `.docx`. It has fonts, paragraphs and ruler, styles, lists, tables, pictures, pages with header, footer and footnotes, an ABNT template, PDF export, plain text and Find/Replace |
| Viewer | Pictures (PNG, JPEG, WebP) and PDF, thumbnails, zoom, rotate; drawing on screenshots |
| Jangada | Glove's own browser ([its own repository](https://github.com/fabioaacarneiro/jangada)), developed alongside Firefox, which is the default browser on Glove OS (with the Glove theme). It uses the WebKitGTK engine (the one the distributions maintain), with H.264 video through GStreamer. It has a Safari-like address bar, tabs with site icons, its own start and error pages, a floating context menu and a downloads and torrents manager |
| Mail | IMAP and SMTP with TLS, mailboxes, compose, reply and forward |
| Calendar and Contacts | Month grid with events (.ics) and cards (vCard) |
| Music | Library (the Music folder and any you add), Artists and Albums, playlists (M3U), shuffle and repeat; light pure-Rust player |
| Video | mpv shows the picture, Video controls it: menus, subtitles, audio tracks, speed, resume where you left off |
| Notes | Colored sticky notes, all in one process |
| Dictionary | Free StarDict and DICT dictionaries |
| Font Viewer and Characters | View, install and disable fonts; character map |
| Passwords | Passwords in the system keychain: view, copy, delete, lock and change the keychain password |
| Network Tools | Interface info, Ping, Lookup, Traceroute, Whois, Finger and port scan |
| System Monitor, Logs | Processes and graphs, journal logs |
| System Information | The home of the hardware (More Info… in About This Computer opens it): 13 sections (Hardware, Memory, Graphics, Displays, Storage, Network, Bluetooth, USB, Audio, Input, Sensors, Power, Software) with everything the system reports, such as the card's driver and version, PCIe link and explicit sync, the monitor's name and year from its EDID and each disk's partitions. Under each section, the **drivers, codecs and firmware** the computer asks for, with Install… (in a window of its own). In Graphics, the **newest NVIDIA driver** from NVIDIA's own repository (the 580 series for Maxwell and Pascal, with apt's SHA1 rule extended while it is on; the newest for Turing onwards), saving the earlier driver and going back to it by itself if the new one does not load. In Software, the **Debian channel**: stable or stable + backports, with the kernel, Mesa, firmware and PipeWire from backports by choice; a new kernel boots once through GRUB and stays only if the login screen comes up in it. `glove-info --section NAME` opens on a section |
| Disks | Through udisks2 (like gnome-disks): disks, images and the volume map (partitions and free space), mount, unmount and eject; **create startup disks** (UEFI) from Linux **or Windows** ISOs, without WoeUSB; formatting (disk and volume), creating, deleting and editing partitions, **resizing** (making room next to Windows), each volume's usage, check and repair, **disk health** (SMART/NVMe, short test) and disk images (create and restore) |
| Search, Screenshot, Archive Manager | Find files, capture the screen, compress/expand |
| Calculator, Clock, Chess, Help, About Glove | Scientific calculator, clock in the Dock, chess with 3 levels, searchable help |
| Backups | Hourly backups of the home folder to an external disk, timeline and Restore |
| App Center | Search, install, remove and update with apt and Flatpak (Flathub) |
| Photos | The Pictures folder as thumbnails by month, albums from subfolders and slideshow |
| Recorder | Records voice to WAV with level and waveform; play, delete |
| Messages | IRC chat (Libera.Chat by default, with TLS) in bubbles |
| Install Glove OS | From the USB stick (the ISO) to the disk: the whole disk or alongside another system |

Files, Glove Writer and Terminal have **tabs**; Files has **Quick Look** (Space).

## Lightness

All 38 apps are one executable (`glove-apps`; `glove-files`, `glove-prefs`… are links to it, and
it opens the app by the name it was called with, like BusyBox). Why:

- **Disk:** every app uses the same interface and drawing library (buttons, icons, fonts, themes).
  With one executable per app, that code was repeated in each: 166 MB. Together it exists once:
  44 MB (about 55 MB with the compositor and the portal). Less to download in the ISO and updates.
- **Memory:** Linux loads an executable's code pages once and shares them among every process
  running it. Each open app no longer brings its own copy of the code; only its data (window,
  files, text) is its own. With Files, Preferences and the welcome window open, memory went from
  35 to 26 MB (−26%), and the saving grows with each app opened.
- **Build:** the library is linked once, not 38 times: from ~7 to ~2.5 minutes.
- **What doesn't change:** each app is still a separate process. If one hangs the others keep
  going, and Force Quit closes only that one.
- **The cost:** any change rebuilds the whole executable (31 MB), not just the changed app.

Font files are also mapped instead of copied (the same pages for every process). Idle, Glove uses
0% CPU: it only redraws what changes.

Each process's own memory (RssAnon), measured on 15/11/2026 in a real session (1920×1200 screen
at scale 1.5):

| Process | Memory |
|---|---|
| `glove` (compositor) | ~32 MB, including the video driver's heap (Mesa), textures and the wallpaper |
| `glove-prefs` | ~4 MB |
| `glove-calc` | ~2.6 MB |
| `glove-term` | ~1.5 MB idle; 200,000 lines in 0.16 s |

Details and how to measure (in Portuguese): [docs/MEMORIA.md](docs/MEMORIA.md).

## Smoothness

The project's rule: everything that moves or is drawn on screen goes to the **GPU**. The processor
draws each piece once (an icon, a name, a menu), and the GPU moves, turns, fades and crops those
pieces every frame. Examples:
- the Downloads fan: each name is a small texture turned by the GPU;
- All Apps: each icon is a texture of its own;
- the Genie effect: the deformation is done by the GPU;
- the startup panel's progress bar.

Every new animation ends with a round of measurements in the test session, always with frames
well under 16.7 ms (60 frames per second).

**Nothing is slow the first time.** The "Starting session" panel only goes away once the desktop is
ready (or after 4 s). Meanwhile, in slices of a few milliseconds per frame:
- the wallpaper photo is opened and fitted to the screen on a thread of its own (once, for the
  desktop, each display, the lock screen and the All Apps background);
- the Dock icons are drawn;
- the menus get their letters and icons ready;
- the Dashboard widgets and the first page of All Apps are made ready, with the blurred background;
- all of it is sent to the GPU.

At the same time, at the lowest disk priority, Glove reads the apps' program and the icon theme
ahead, so that the first app opened does not wait for the disk.

Measured in the test session (version 0.15.94, frame preparation by the compositor):

| Where | Before | Now |
|---|---|---|
| Worst frame of the startup panel | ~180 ms (wallpaper) | ~11 ms |
| Startup panel, per frame | ~2–3 ms | ~0.3 ms |
| First menu opened | 10.4 ms | ~4 ms |
| First Dashboard opening | 16.9 ms | ~6 ms |
| First All Apps opening | ~11 ms | ~3 ms |
| All Apps, wheel and drag between pages | up to 117 ms | ~1 ms (worst frame ~5 ms) |

## Running

The apps' library ([glove-ui](https://github.com/fabioaacarneiro/glove-ui)) is a git submodule
in `ui/`: clone with `git clone --recursive` (or run `git submodule update --init` afterwards). **After
every `git pull`**, update glove-ui too with `git submodule update --init` (`./glove-setup-tool.sh`
does it by itself); with an old glove-ui the build fails.

It needs **Rust 1.89 or newer** (what the dependencies require). Some distributions ship an older
Rust (Debian 13 has 1.85): install it with [rustup](https://rustup.rs) or run `rustup update`. New
Rust releases build Glove; each version's CI always uses the latest stable.

```sh
cargo build --release
./target/release/glove            # opens Glove in a window
./target/release/glove -c foot    # opening a program right away
```

## Installing

**Ready-made packages.** Every version comes with prebuilt packages (amd64) on the
[releases](https://github.com/fabioaacarneiro/glove/releases/latest) page, each one built and checked
on its own distribution:

| Distribution | File | Install (or upgrade) |
|---|---|---|
| Debian, Ubuntu, Mint, Zorin | `glove_VERSION_amd64.deb` | `sudo apt install ./glove_VERSION_amd64.deb` |
| Fedora 44 or newer | `glove-VERSION-1.x86_64.rpm` | `sudo dnf install ./glove-VERSION-1.x86_64.rpm` |
| Arch | `glove-VERSION-1-x86_64.pkg.tar.zst` | `sudo pacman -U glove-VERSION-1-x86_64.pkg.tar.zst` |
| Slackware 15.0 or -current | `glove-VERSION-x86_64-1.tgz` | `upgradepkg --install-new glove-VERSION-x86_64-1.tgz` |

On Slackware, Glove needs `seatd` and `greetd`, from SlackBuilds.org.

**Updates.** Inside Glove, Preferences ▸ Software Update tells you about a new version and installs
it on any of these distributions. On Debian/Ubuntu, Fedora and Arch, Glove has signed
[repositories](https://fabioaacarneiro.github.io/glove/) (apt, dnf and pacman): set up once (from
the pane, or with the commands on that page), Glove comes along with the system updates. On
Slackware, the pane downloads the package from the release and checks its checksum.

**From source.** `glove-setup-tool.sh` builds the packages and also installs directly, on any Linux. It speaks
Portuguese when the system is in Portuguese and English otherwise. The package brings
everything: the programs, the "Glove" session on the login screen, the Glove login screen
(the `glove-login` service, on top of greetd, which comes as a dependency), the icon theme
and the documentation.

```sh
./glove-setup-tool.sh                 # menu with every option
./glove-setup-tool.sh deb             # pacotes/glove_VERSION_amd64.deb (Debian, Ubuntu, Zorin, Mint)
./glove-setup-tool.sh rpm             # Fedora/openSUSE (needs rpmbuild; without it, leaves the .spec)
./glove-setup-tool.sh arch            # Arch (.pkg.tar.zst and the PKGBUILD for makepkg)
./glove-setup-tool.sh slackware       # Slackware (.tgz)
./glove-setup-tool.sh all             # all four
./glove-setup-tool.sh install         # no package: builds and installs in /usr/local
./glove-setup-tool.sh uninstall       # the reverse of "install" (or calls the package manager)
./glove-setup-tool.sh deps            # what's missing to build (apt, dnf, pacman, zypper, xbps, apk)
./glove-setup-tool.sh grub            # Glove OS wallpaper on the GRUB screen ("grub remove" undoes it)
```

Installing the package (Debian/Ubuntu/Zorin example):

```sh
sudo apt install ./pacotes/glove_VERSION_amd64.deb
```

Then, on your usual login screen (GDM, LightDM, SDDM…), choose **Glove** from the gear menu.

Glove's browser, [Jangada](https://github.com/fabioaacarneiro/jangada), has its own Debian/Ubuntu
package (`jangada_VERSION_amd64.deb`, in its release). The `glove` package recommends it (apt installs
it from Glove's repository); installing from source, `./glove-setup-tool.sh install` asks whether to
install Jangada too. Glove OS ships with it.

**Glove login screen as the main one** (from the next boot):

```sh
sudo systemctl enable --force glove-login   # turn it on (replaces GDM/LightDM/SDDM)
sudo systemctl enable --force gdm           # go back to GDM (or lightdm, sddm…)
```

`./glove-setup-tool.sh login` does the same as the first command, but remembers the previous
login screen and brings your display, scale, keyboard and theme settings to it;
`./glove-setup-tool.sh login remove` goes back. The service uses its own greetd configuration
(it doesn't touch `/etc/greetd/config.toml`); to use your own, create `/etc/glove/greetd.toml`.

**Removing:** `sudo apt remove glove` (or `rpm -e`, `pacman -R`, `removepkg`). If the Glove
login screen was the main one, removing it switches back to the previous one, so the computer
is never left without a login screen. Personal settings (`~/.config/glove`) stay.

**GRUB screen (optional).** At the end, `./glove-setup-tool.sh install` asks whether to also
change the GRUB screen (the menu shown when the computer starts) to the Glove OS wallpaper, with
white menu text. `./glove-setup-tool.sh grub` does it later and `./glove-setup-tool.sh grub remove`
undoes it. It copies the image to `/boot/grub/glove-os.png`, points `GRUB_BACKGROUND` at it (in
`/etc/default/grub.d/glove.cfg`; on distributions without that folder, in marked lines at the end
of `/etc/default/grub`) and puts the text colors in `/etc/grub.d/06_glove`. GRUB only: with another
bootloader (systemd-boot…) the command says so and changes nothing. On the Glove OS ISO this is
already done: in the boot menu of the USB stick and in the installed system's GRUB.

**Boot screen (Plymouth).** The Glove theme (light grey background, the glove logo and a spinner) shows while
the system starts and shuts down. On another distribution, install it with
`sudo ./data/install-plymouth.sh` (`--remove` goes back to the previous theme). On the Glove OS ISO
it is already done, on the USB stick and in the installed system: Plymouth is in the package list,
the theme ships in the `glove-os` package (which turns it on with
`/usr/share/glove-os/boot-screen`) and the installed system's GRUB passes `splash` to the kernel.

## Glove OS (the distribution, as an ISO)

**Glove OS** is the distribution: Debian 13 inside (same packages, repositories and updates, 100%
compatible) with Glove as the desktop and its own identity: the name "Glove OS" in `os-release`
(with `ID=debian`, for programs), the glove logo, fastfetch and neofetch with the
glove, the console and the GRUB menu. That identity comes in the `glove-os` package, which only
ships in the ISO; the `glove` package installed on another distribution does not rename it.

The ISO works on a USB stick or DVD, with Glove, Jangada (the browser) and the installer. It is a "sleeper"
system: it ships what everyday use needs (Glove's tools, a browser, video, Wi-Fi, Bluetooth and
sound firmware for desktops and laptops) and leaves out server things (datacenter network card
firmware, Apache…), which anyone who needs them installs later from the App Center or apt. Booting from the stick
logs into Glove by itself and opens **Install Glove OS**, which copies the system to the disk
(whole disk or alongside another system). How to use the installer:
[docs/USAGE.md](docs/USAGE.md#installing-glove-from-the-iso).

```sh
./glove-setup-tool.sh iso        # builds the ISO into iso/ (asks for the sudo password; 15 to 40 min)
./glove-setup-tool.sh iso test   # starts the ISO in a virtual machine (QEMU) with a test disk
```

To build the ISO: a Debian-family system (Debian, Ubuntu…) on x86_64, with `dpkg-deb`, `sudo`,
`debootstrap` installed (`sudo apt install debootstrap`; live-build requires the system's one) and
Rust 1.89 or newer. The script downloads Debian's official live-build and debootstrap into
`iso/ferramentas` (other distributions' live-build is usually too old). Everything heavy stays in
`iso/`, outside Git.

On the live system the user is `glove` and the password is **`live`** (for `sudo` and console
logins); `root` has no password.

**Updates:** Glove OS gets Glove from its own apt repository, signed and built by CI for every
version (https://fabioaacarneiro.github.io/glove), without waiting for Debian; Debian 13 keeps coming
from Debian. It notifies when a new version is out, and Preferences ▸ Software Update shows what's
new and updates. Other Debian and Ubuntu systems can use the same repository for Glove.

**Ready-made ISO:** for every new version (tag `v…`), GitHub Actions builds the ISO on Debian 13 and
publishes it, with the `.deb` packages and `SHA256SUMS`, on the [Releases](https://github.com/fabioaacarneiro/glove/releases) page
([.github/workflows/iso.yml](.github/workflows/iso.yml); the build takes about 15 minutes).

## Development session

```sh
cargo build --release
./install.sh                         # step by step: session, login screen, Plymouth
./target/release/glove --displays     # shows the display, resolution and scale the session will use
```

`./install.sh` points the session at the project's own programs, so rebuilding updates it.
Session log: `~/.local/state/glove/session.log`.

## Shortcuts (defaults, editable in Preferences)

Inside another desktop, Alt works as Super.

| Shortcut | Action |
|---|---|
| Super+Enter | New terminal |
| Super+Q | Close window |
| Super+M | Minimize |
| Super+H / Super+Alt+H | Hide the app / hide the others |
| Super+↑ | Zoom |
| Super+Tab | Switch apps |
| Alt+Tab | Switch between the front app's windows |
| Ctrl+Super+F | Full screen |
| F12 | Widget Dashboard |
| F4 | All Apps |
| Ctrl+Super+← / → | Previous / next desktop (with Shift, takes the window) |
| F9 / F10 / F11 | Exposé: all windows / app windows / show the desktop |
| Super+, | Preferences |
| Print / Shift+Print | Screenshot of the screen / of an area |
| Ctrl+Alt+Esc | Force Quit |
| Ctrl+Alt+Backspace | Quit Glove |
| Super+Space | Quick Search |
| Super+L | Lock the screen |
| Super+Alt+Space | Next keyboard layout |
| Super+Alt+8 / = / − | Screen zoom on, in, out (Ctrl+Super+Alt+8 inverts colors) |
| Ctrl+F2 | Open the menu bar from the keyboard |

## Languages

Glove follows the system language (`LANG`, which the International pane sets); `GLOVE_LANG`
forces one. The Portuguese text stays in the code and is the key (`tr!("Abrir")`); translations
live in `locales/<language>.po` (gettext format). A language without a translation falls back
to English. Dates, number separators and app names follow the language.

To add a language: copy `locales/en.po` to `locales/<code>.po` (for example `es.po`), translate
the `msgstr` lines and put it in `~/.local/share/glove/locales/` to try it without rebuilding;
to ship it, leave the file in `locales/`: every `.po` there is built into the program (the
`build.rs` of `glove-i18n`, in `ui/crates/i18n`). `cargo test -p glove-i18n`
fails if any marked text has no English translation, and `tools/i18n.py` helps mark new texts.

## Configuration

`~/.config/glove/config.toml` (created on first run). Preferences edits this file and Glove
reloads it when it changes. Everything in the file can also be set in Preferences. Examples:

```toml
[energy]
screen_off_minutes = 10   # blank the screen after N idle minutes (0 = never)
require_password = true   # ask for the password when coming back (blank screen, sleep, hibernation, lid closed)

[hot_corners]             # Exposé in the corners: "", "todas" (all), "app" or "mesa" (desktop)
bottom_right = "mesa"
```

Unlocking checks the password through PAM. `data/install-session.sh` installs the
`/etc/pam.d/glove` service; without it, Glove uses the `login` service.

## Layout

```
ui/                glove-ui submodule: glove-ui (toolkit), glove-paint (drawing, icons, themes),
                   glove-config (shared settings) and glove-i18n (translations)
crates/compositor  the compositor (`glove`)
crates/apps        `glove-apps`: one executable for every app
crates/portal      `glove-portal` (FileChooser, Settings and ScreenCast portals) and `glove-chooser`
crates/login       login screen (`glove-login`, on greetd; `--fake` to try it)
crates/art        `glove-art`: Plymouth theme, the "Glove" icon theme and its preview sheet
crates/power     battery (library used by the compositor and Preferences)
crates/installer  Install Glove OS (`glove-installer`)
crates/auth       system password: the polkit agent (`glove-auth`)
crates/…           one folder per app (files, prefs, term, editor, viewer, correio, agenda…)
data/              session, greetd, Plymouth, GRUB, wallpapers, the Glove OS identity and the ISO
ci/iso.sh          builds the ISO in continuous integration (.github/workflows/iso.yml)
tools/i18n.py      helper to mark texts for translation
```

## Login screen in development mode

With Glove installed, the login screen is the `glove-login` service (see "Installing"). Using the
project's own programs instead:

```sh
cargo build --release
sudo ./data/install-login.sh           # saves the current greetd configuration and installs
sudo ./data/install-login.sh --remove  # restores the previous configuration
```

To see the screen in a window, without installing: `glove --greeter -c "glove-login --fake"` (test
password: `glove`).

## Next steps

The full plan, in phases and steps (one commit each), is in [docs/PLANO.md](docs/PLANO.md) (in
Portuguese), with detailed analyses of each area in [docs/analise/](docs/analise/).

## Neovim with a Nerd Font

The Terminal shows Nerd Font icons by itself if one is installed (it looks for a fallback font only
when a character is missing from the main font). To install one:

```sh
mkdir -p ~/.local/share/fonts && cd ~/.local/share/fonts
curl -LO https://github.com/ryanoasis/nerd-fonts/releases/latest/download/JetBrainsMono.zip
unzip JetBrainsMono.zip && fc-cache -f
```

Then, in Preferences → Terminal, type `JetBrainsMono Nerd Font` (or leave it empty to use the
default font with icons coming from the Nerd Font).

## License

GPL-3.0-or-later (see [LICENSE](LICENSE)). The icon theme is also published separately:
[glove-icons](https://github.com/fabioaacarneiro/glove-icons).
