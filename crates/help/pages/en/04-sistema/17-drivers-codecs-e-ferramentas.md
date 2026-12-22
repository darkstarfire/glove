# Drivers, codecs and tools
This screen installs what Glove OS does not bring out of the box: third-party drivers and firmware, audio and video codecs and programming tools (and, on first use, games). It appears in the first-use assistant, after your picture, and you can open it again whenever you want.
## Opening it
- On first use: the Drivers and codecs, Games and Development steps come before All set.
- Later, drivers and codecs: in System Information, under the section of each part (Graphics: the video driver and codecs; Audio: the codecs; Network: the Wi-Fi firmware; Hardware: the microcode and firmware; Software: the third-party repositories), with “Installed” or the Install… button, which opens the installation in a window of its own. Preferences ▸ Software Update ▸ Drivers and Codecs… opens System Information on Graphics.
- Later, developer tools: Preferences ▸ Software Update ▸ Developer Tools…
- Nothing comes checked: check only what you want. Continuing with nothing checked installs nothing and asks no password.
## Drivers and codecs
- Third-party driver and firmware repositories: turns on Debian's contrib, non-free and non-free-firmware sections (on Ubuntu, universe, restricted and multiverse). The repository files get a copy ending in .glove-bak before the change, and only the lines of the official repository change.
- When you check the repositories, the options your computer asks for are checked along; when you uncheck them, the ones that depend on them go too.
- NVIDIA graphics driver: shows only with an NVIDIA card. On Debian, NVIDIA's own driver, for GeForce GTX 750 or newer; on Ubuntu, the driver Ubuntu itself recommends. With Secure Boot on, the screen warns that the driver only loads after its key is enrolled. On Debian, Glove also installs the pieces it needs to draw the screen with the card (GBM and EGL for Wayland), recording on the card (NVENC), and turns on the driver's display mode (modeset); restart the computer after installing. The NVIDIA panel (NVIDIA Settings) comes along, in the Applications folder, and nvidia-smi to see the card's use in Terminal.
- AMD graphics firmware, Wireless network firmware and Processor microcode: show only when the computer has the card or processor that needs each one.
- All non-free firmware: firmware for other cards and devices.
- Audio and video codecs: to play MP3, AAC, H.264, HEVC and other formats in every app.
## Games
- On first use, the Games step comes after Drivers and codecs. Later, it opens from Preferences ▸ Games.
- Steam: Valve’s game store and app, with Proton for Windows games. Turns on the system’s 32-bit (i386) packages and installs the ones it uses; with the NVIDIA driver, its 32-bit part.
- GameMode: keeps the processor at full speed while a game is in front; Glove’s game mode calls it by itself.
- MangoHud and vkcube: the pace of frames, the CPU and the card over the game, and Vulkan’s test cube. See Games.
## Development
- Build tools, Git and SSH: build-essential, make, cmake, ninja, meson, pkg-config, gdb, Git, Git LFS, the SSH client and curl.
- “Install the Glove and Rust development suite?”: installs stable Rust through rustup, with rustfmt, clippy and rust-analyzer, plus the libraries to build Glove. It checks the build tools along. Rust goes in your home folder; the cargo and rustc commands work in a new Terminal.
- Languages: Python (pip, venv and pipx), Node.js (npm), PHP (Composer), Java (JDK and Maven), Go and Ruby.
## Installing
- With something checked, the button of the Development step becomes Install. The administrator password is asked only once.
- The Installing step shows each part: turning on the repositories, updating the package list, installing the packages and setting up Rust in your account, with the progress bar.
- If something fails, the screen shows the last error message and the Try Again button. What already went in is not installed again.
- What is already installed shows checked, dimmed, with “Installed.”.
- Some drivers only take effect after restarting the computer.
## Limits
- Only for Debian and Ubuntu systems (and the ones made from them). On other systems the screen only shows a notice.
- Nothing is installed from the USB stick session: the options appear after installing Glove OS.
- To remove what was installed, use the App Center.
