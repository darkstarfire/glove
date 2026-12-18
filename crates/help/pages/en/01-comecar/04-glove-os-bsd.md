# Glove OS BSD (preview)
Besides the usual Glove OS, every version brings a preview of Glove OS on a BSD base: the live image glove-os-bsd-X.Y.Z-amd64.iso, on the same downloads page. It opens Glove straight from the USB stick or the DVD, without installing anything and without touching the computer's disks.
## Write and start
- Write the image to a USB stick the same way as Glove OS: with Disks (Startup Disk…) or with the dd command.
- If the image comes in parts (.part00, .part01…), join them first with: cat glove-os-bsd-X.Y.Z-amd64.iso.part* > glove-os-bsd-X.Y.Z-amd64.iso
- It starts by UEFI and by BIOS. From power on until Glove shows up, the screen shows only the glove on black, and the glove comes back when shutting down.
## Graphics cards
- The driver is chosen on its own at every start: NVIDIA (GTX 900 and later, with NVIDIA's own 580 driver and full acceleration), Intel and AMD.
- With no card recognized (in a virtual machine, for example), the glove stays on the screen and Glove does not open. The text consoles are still there with Ctrl+Alt+F2.
## The live system
- The live account is glove, with the password live, and logs in on its own. The shell is zsh.
- Everything that changes (files, settings) stays in memory and is gone when shutting down.
- To keep the image small, the system goes compressed and the development tools (compiler, headers, Python, manuals) are left out, to install later only what you need (with sudo pkg install package-name, once the system is installed on the disk: on the live system, the system is read-only)
- Screen recording uses the processor (the BSD base has no compression on the NVIDIA card): it records fast and compresses after stopping.
## Good to know
- It is a preview: there is no installer to the disk yet, and wireless networks, sound and some Preferences panes do not work yet as on the usual Glove OS.
- The copyright notices and the licenses of the base system are in /COPYRIGHT and in /usr/local/share/doc/glove/BSD-NOTICES.
