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

The data is read when the section is opened. File ▸ Refresh (Ctrl+R) reads everything again, for example after connecting a USB drive.

## Shortcuts

- Ctrl+R: Refresh.
- Ctrl+W: Close.

## Limits

- The app only shows; nothing is changed by it. For settings, use Preferences.
- A field the system does not report appears with a dash (—). The serial number, on many computers, can only be read by the administrator.
