# System Information

The System Information app shows what the computer has inside: processor, memory, video card, disks, network, USB devices, sound and the installed system. It is for checking the hardware or passing the data to whoever is going to give support.

## Open

- Open System Information from the Utilities folder in Files, from Quick Search (Super+Space) or with the More Info… button of About This Computer.

## Use

Click a section on the left to see the details on the right.

- Hardware: computer model, motherboard, processor, architecture, cores, logical processors, top and current speed, cache, virtualization, firmware with its date, whether the computer boots by UEFI or legacy BIOS, Secure Boot and the serial number.
- Memory: total, in use, available, cached and swap memory.
- Graphics: each video card, with the driver and its version, the driver package, the video memory, Vulkan, the PCIe link, the temperature, the power draw, the fan and whether there is explicit sync.
- Displays: each monitor, with its name and maker (read from the monitor itself), the year, the size in inches, the resolution in use and the native one, the scale, variable refresh and which one is the main one.
- Storage: each disk, with the model, the capacity, the kind (SSD, NVMe SSD, hard disk, USB stick), the connection and the partitions, with the file system, the name, where they are and how full they are.
- Network: each interface (cable or Wi-Fi), with the status, the speed, the Wi-Fi network and signal, the IP and MAC addresses, the gateway, DNS and the driver.
- Bluetooth: the adapter, whether it is on and the paired devices.
- USB: the connected devices.
- Audio: the sound cards, the output and input in use, the volume and the sound server.
- Input: the keyboards, mice, touchpads and game controllers.
- Sensors: the temperatures and fans of the processor, the disks and the other parts.
- Power: the battery (charge, state, health and cycles) and whether the computer is plugged in.
- Software: the Glove OS version, the Debian under it, the kernel, the session, Xwayland, Mesa, how many packages are installed, the computer name, the user and how long the computer has been on.

When the details do not fit in the window, scroll the area on the right.

## Drivers, codecs and firmware

Under Graphics, Audio, Network, Hardware and Software appears what can be installed for that part: the NVIDIA video driver or the AMD firmware, the audio and video codecs, the Wi-Fi firmware, the processor microcode, the non-free firmware and the third-party repositories. Only what your computer asks for appears. Each item shows “Installed” or the Install… button, which opens the installation in a window of its own and asks for the administrator password; when that window closes, the section is read again.

## The newest NVIDIA driver

With an NVIDIA card, Graphics shows where the driver comes from (Debian or NVIDIA's repository) and offers the Newest NVIDIA driver, from NVIDIA's own repository:

- Maxwell, Pascal and Volta cards (GeForce GTX 900 and 1000, for example): the 580 series, the last one NVIDIA made for them. It brings explicit sync, which Debian's 550 driver lacks. The repository of that series is signed with an old key (SHA1), which Debian 13 refuses; while that driver is on, Glove extends that rule in /etc/crypto-policies/back-ends/apt-sequoia.config.
- Turing and newer cards (GeForce RTX and GTX 16): the newest series, with the open module.
- Only the driver packages come from NVIDIA; the rest of the system stays Debian's. New versions of the same series arrive through Software Update.
- Before the switch, Glove saves the packages of the current driver. If the new module is not built for the kernel, the installation goes back to Debian's driver by itself. After restarting, if the new driver does not load, Glove goes back to Debian's and restarts again; Graphics shows a warning.
- Restart the computer after installing. To undo it, Back to Debian… reinstalls the saved driver, with no internet needed, and removes the repository and the SHA1 rule.

## The Debian channel

Software shows the Debian channel: stable, or stable + backports. Backports are newer versions of some packages, built by Debian itself for stable.

- Debian backports ▸ Turn On…: adds backports to the sources. That changes nothing by itself: apt only takes from them what is asked.
- With them on, Software shows the Linux kernel, Mesa, firmware and PipeWire that have a newer version in backports, with the current version. Use… installs the backports version of that group only; Back to Stable… goes back to stable's. Restart the computer afterwards.
- With the NVIDIA driver, a new kernel stays only if the driver builds for it; if it does not, stable's kernel stays.
- A new kernel is tested: GRUB boots it once and keeps the earlier one as its default. If Glove's login screen comes up in the new kernel, it becomes the default (Software shows “on test” until then). If it does not come up in 3 minutes, the computer restarts; if it freezes, a reset already lands in the earlier kernel. Back in it, Glove removes the new kernel and Software shows a warning. Choosing the earlier kernel in GRUB during the test counts as a failure.
- Going back to stable for the kernel removes the backports kernels, even the one in use: restart right after.
- Turn Off…: everything that came from backports goes back to stable, and they leave the sources.

The data is read when the section is opened. File ▸ Refresh (Ctrl+R) reads everything again, for example after connecting a USB drive.

## Shortcuts

- Ctrl+R: Refresh.
- Ctrl+W: Close.

## Limits

- Apart from drivers, codecs and firmware, the app only shows; for settings, use Preferences.
- A field the system does not report appears with a dash (—). The serial number, on many computers, can only be read by the administrator.
