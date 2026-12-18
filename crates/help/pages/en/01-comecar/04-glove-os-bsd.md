# Glove OS BSD
Besides the usual Glove OS, every version brings Glove OS on a BSD base: the image glove-os-bsd-X.Y.Z-amd64.iso, on the same downloads page. It opens Glove straight from the USB stick or the DVD, without touching the disks, and installs the system on the computer whenever you want.
## Write and start
- Write the image to a USB stick the same way as Glove OS: with Disks (Startup Disk…) or with the dd command.
- If the image comes in parts (.part00, .part01…), join them first with: cat glove-os-bsd-X.Y.Z-amd64.iso.part* > glove-os-bsd-X.Y.Z-amd64.iso
- It starts by UEFI and by BIOS. From power on until Glove shows up, the screen shows only the glove on black, and the glove comes back when shutting down.
## Install on the computer
- The installer opens on its own when the live system starts and stays in Quick Search (Install Glove OS). The steps are the same as for the usual Glove OS: language and keyboard, time zone, disk, your account and the appearance.
- The disk can be used whole or shared with another system (in the free space or in a chosen partition). Next to another system, the computer must start by UEFI and have an EFI partition.
- The system is installed on ZFS, the BSD's own disk format: everything compressed and checked against errors, with the system apart from the personal folders. Booting uses the system's own loader, with no GRUB.
- After installing, the Glove login screen opens at every start. Your account is an administrator: what asks for permission uses your password.
## Graphics cards
- The driver is chosen on its own at every start: NVIDIA (GTX 900 and later, with NVIDIA's own 580 driver and full acceleration), Intel and AMD.
- With no card recognized (in a virtual machine, for example), the glove stays on the screen and Glove does not open. The text consoles are still there with Ctrl+Alt+F2.
## Network
- The wired network connects on its own.
- Wi-Fi shows in the menu bar and in Preferences > Network, with the networks nearby, the password and the saved networks. The image brings the firmware of the Wi-Fi cards the system drives (Intel, Realtek, MediaTek and Qualcomm).
## Updates and programs
- Preferences > Software Update searches everything in one list, without asking for the password: Glove (from Glove's own repository), the packages (from pkg, the package manager of BSD) and the fixes of the base system (from freebsd-update). Apply Updates installs it all with your password.
- Drivers, Codecs and Tools (in the same pane) installs through pkg the compiler and the headers of the base system, Git, Python, Node.js, PHP, Java, Go, Ruby, Rust, the GStreamer codecs and the processor microcode. The compiler comes back from the official set of the base system, checked by its signature, and gets the fixes right after.
- App Center searches and installs the programs of pkg (more than 30 thousand FreeBSD packages).
## Preferences
- Sound: the sound cards of the system (OSS, FreeBSD's own sound) show in Output and Input; choosing one makes it the card that plays and records. Volume, mute and the volume keys work without a password.
- Date & Time: automatic time (with the system's ntpd), date and time by hand and the time zone (with tzsetup). Each change asks for the administrator password.
- Accounts: the password changes with passwd, as always. The name and the picture ask for the administrator password: the picture also goes to the login screen (in /var/db/glove/faces).
- Login Items > Services: the installed rc.d services (printing, system Bluetooth, SSH, Samba, web servers, databases) turn on and off now and at the next boots.
- Sharing: the computer name (the hostname in rc.conf) and Remote Login (SSH), files (Samba) and printers, turned on through rc.d.
- Security > Firewall: turns on the system's ipfw with the workstation rules (blocks what comes from outside, lets through what this computer opens). SSH and Samba turned on in Sharing stay reachable.
- Startup Disk: the boot options of the firmware (UEFI), read at every boot; Restart in It and Always Use ask for the password.
- Energy Saver: the battery comes from the system's ACPI; the screen brightness changes with the keys and the menu (FreeBSD's backlight).
- Speech: the voices of speech-dispatcher with eSpeak NG.
- Bluetooth: turns the USB adapter on and off, looks for devices nearby, pairs, connects, disconnects and forgets, with no password on administrator accounts. Mice and keyboards work in the session (through bthidd); headphones and speakers play the sound of the system (through virtual_oss). Pairing is the classic one, by PIN (0000, which most devices accept): put the device in pairing mode before Pair. Bluetooth LE only devices (some new mice and keyboards) do not work on FreeBSD yet.
## USB drives and disks
- USB drives, memory cards and USB disks mount on their own when plugged in (and the ones already plugged in, when the session starts), in /media/your-account/volume-name, and show up on the desk and in Files. FAT, exFAT, NTFS, Ext4, UFS and CDs and DVDs work. Eject (on the desk, in Files or in Disk Utility) unmounts everything and lets the device go. None of this asks for a password.
- Disk Utility: shows the disks, partitions and volumes read from FreeBSD itself (GEOM), mounts, unmounts, ejects, formats (UFS, FAT32, exFAT, NTFS or Ext4, and the whole disk as GPT or MBR), creates, deletes and changes partitions, checks and repairs volumes, grows UFS volumes and grows or shrinks Ext4 and NTFS, and makes bootable USB drives. What changes a disk asks for the administrator password once. Internal disks mount through Disk Utility, also with the password. Disk Health (SMART, through smartctl) shows the state, the temperature, the time powered on, the bad sectors and, on NVMe SSDs, the wear and the disk's own warnings, and starts the disk's short self-test, with no password; virtual disks and most USB drives have no SMART.
## The live system
- The live account is glove, with the password live, and logs in on its own. The shell is zsh.
- Everything that changes (files, settings) stays in memory and is gone when shutting down.
- To keep the image small, the system goes compressed and the development tools (compiler, headers, Python, manuals) are left out, to install later only what you need, in Drivers, Codecs and Tools or with sudo pkg install package-name, on the installed system (on the live system, the system is read-only).
- About This Computer, System Information and Activity Monitor show the processor, the memory, the cards, the disks and the processes, read from the system itself.
- Screen recording uses the processor (the BSD base has no compression on the NVIDIA card): it records fast and compresses after stopping.
## Good to know
- The copyright notices and the licenses of the base system are in /COPYRIGHT and in /usr/local/share/doc/glove/BSD-NOTICES.
