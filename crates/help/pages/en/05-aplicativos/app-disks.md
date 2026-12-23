# Disks
Disks shows the computer’s disks (internal ones, USB drives, memory cards and disk images) and looks after them: mount and eject, format, create and change partitions, check health, save a disk in an image and make a USB drive that starts the computer. Open it from the Disks icon in the Dock or from Quick Search (Super+Space).
## The window
- On the left are the disks. Click one.
- On the right appear the data of the disk (size, serial, GPT table or MBR table) and the map of the volumes: each partition with a width proportional to its size, and the Free space.
- Click a piece of the map to see the details: Contents (with FAT16 or FAT32), Device, Size, how much it takes Of the disk, the Partition kind, the Partition name, the Flags, the Position (in MiB and in 512-byte sectors), the UUID and where it is Mounted at.
- On mounted volumes it shows how much is used and how much is free. On unmounted ones, Measure Usage measures without leaving the volume mounted.
## Mount, open and eject
- Mount makes the volume ready to use; Unmount releases it; Open (Ctrl+O) shows its files in Files.
- Mount at Startup makes the volume mount by itself every time the computer starts, in the same place as now (a disk with a Steam library keeps the same path). It asks for the administrator password once. If the disk is not connected, the computer starts all the same. Don’t Mount at Startup undoes it. The system volume always mounts and has no such button.
- Eject (Ctrl+E) releases the whole disk. Take the USB drive out only after the notice that it can be removed safely.
- Check (in the menu, Volume ▸ Check and Repair) checks the volume and repairs the errors it finds.
## Disk health
- Below the disk name appears Health: Good, Good, with warnings or Failing — copy your files now.
- Details… (or Disk ▸ Disk Health…) shows Temperature, Powered on, Bad sectors, Wear and the Last test.
- Short Test starts a test of the disk itself, of about 2 minutes; the disk stays usable and the result appears on that same window.
## Format and partitions
The buttons for the whole disk — Format Disk…, Bootable Disk… and Eject — sit right below the disk’s name. Below the map, only the buttons for the chosen piece appear: on one row, the ones to use it (Mount or Unmount, Open, Mount at Startup, Check); on the other, the ones that change the partition (Format…, Resize…, Edit…, Delete). On free space, Create Partition… and, after copying one, Paste Partition…. A disk without partitions is prepared with Format Disk…. All of them are also in the Disk and Volume menus. Each one opens a window of its own, centered over Disks; while it is open, Disks waits. Cancel, Esc or the window’s red button close it without changing anything.
- Format Disk… erases the whole disk and makes it ready to use: choose the Partitions — GPT (computers with UEFI, the recommended one), MBR (old computers and devices such as TVs and stereos) or None (the whole disk as one volume, without partitions) —, the Format and the Name. With GPT or MBR, Disks creates one partition of the whole disk already in the chosen format; with Unformatted, only the table. For USB drives and cards it suggests FAT32 (up to 32 GB) or exFAT; for internal disks, Ext4. The Overwrite with zeros box is slow and cannot be undone.
- Create Partition… appears with a Free space chosen: enter the Size (GB), how much to leave Free before (MiB) it, the Format and the Name.
- On an MBR disk, Kind chooses Primary (up to 4), Extended (only one, which holds logical partitions and is not formatted) or Logical (in the free space inside the extended one).
- The formats of the Format list, one per line below.
- Ext4 (Linux, the recommended one for Glove OS), Ext3 and Ext2 (older Linux; Ext2 has no journal).
- FAT32 (all systems, files up to 4 GB; from 33 MiB to 2 TiB) and FAT16 (older devices; from 16 MiB to 4095 MiB).
- exFAT (USB drives and cards, for Windows, Mac and Linux) and NTFS (Windows).
- Btrfs (Linux, with snapshots; from 256 MiB), XFS (large files; from 300 MiB), F2FS (flash memory), NILFS2 (keeps continuous versions; from 128 MiB) and UDF (DVD, Blu-ray and disks for all systems).
- Swap, the extra memory for Linux, and Unformatted (the partition left empty).
- A format whose program is not installed shows (not installed), and the window names the package to install. A size outside the format’s limits is also shown in red, and the confirm button is off.
- The volume Name is cut to the length the format accepts: 11 capital letters on FAT and exFAT, 12 on XFS, 15 on swap, 16 on Ext, 128 on NTFS.
- Format… erases the chosen volume and recreates it in the format and with the name you give. Overwrite with zeros writes zeros over the whole volume first (slow). The partition kind changes to match the new format, unless it is a special kind (EFI System, recovery, LVM…), which stays as it was.
- FAT32 below 512 MiB and FAT16 from 512 MiB ask for the administrator password, even on a USB drive: to pick the FAT against the default, Disks passes an option to the formatting program, and the system asks for the password for that.
- Resize… makes the volume bigger (if there is free space right after it) or smaller. The files stay; to make it smaller, the volume is unmounted and checked first. Make a copy of anything important.
- Edit… changes the Kind of the partition (Linux, Linux root and home, swap, LVM, RAID, EFI System, BIOS Boot, Windows, FAT32, FAT16, Windows Reserved and Recovery, Mac, FreeBSD…), the Name and the Flags:
- GPT: Required by the system, Bootable by legacy BIOS (legacy_boot), and, for Windows, Read-only, Hidden and Do not mount automatically.
- MBR: Active, the partition the BIOS starts.
- Generate a new UUID for the volume gives the volume a new identification number (not on F2FS). Remember to change /etc/fstab if it uses the old UUID.
- The kind and the flags only tell the systems what the partition holds; the files do not change.
- Copy Partition (Ctrl+C, in the Volume menu) keeps the chosen volume. Then choose a Free space of the same size or bigger, on this disk or another, and use Paste Partition… (Ctrl+V, or the button next to Create Partition…). The copy is made block by block, with the progress and Cancel in the footer, and verified at the end; if it is bigger, the volume fills all the space (on formats that can grow). It gets a new UUID, so it is not mistaken for the original. The source volume is unmounted first, and a system volume in use cannot be copied.
- Delete (Volume ▸ Delete Partition) deletes the partition, after confirming; the space becomes free for a new partition.
## Disk image
- Disk ▸ Create Disk Image… copies the whole disk to a file, block by block, to keep.
- Disk ▸ Restore Disk Image… writes an image back to the disk. Everything on the disk is replaced by the content of the image; Disks asks for confirmation (Erase and Restore).
- An image larger than the disk is not written.
## Create a startup disk
A startup disk is a USB drive that starts the computer, to install or try a system.
- Choose the USB drive on the left and click Startup Disk… (or Disk ▸ Create Startup Disk…).
- Choose the system image (a .iso or .img file).
- Read the warning: it says which disk will be erased. Erase and Write starts; the bottom shows the progress and has Cancel.
- Linux images (Glove OS, Debian, Ubuntu, Fedora) are written whole and checked at the end. At the end “Done: … now starts the computer.” appears.
- The Windows installer becomes a FAT32 USB drive with the files of the image, which starts on computers with UEFI, including with Secure Boot on.
- If the Windows image has an install.wim file larger than 4 GB, it is split into parts; for that the wimtools package needs to be installed.
- If the check finds differences, the USB drive may be faulty: try another one.
## Shortcuts
- Ctrl+O: Open.
- Ctrl+E: Eject.
- Ctrl+W: Close.
- Ctrl+C: Copy Partition; Ctrl+V: Paste Partition….
- Esc: closes the open window (Format, Create Partition…) without doing anything.
## Password and protection
- What changes a disk may ask for your administrator password, in a system window.
- The disk the system is running on cannot be formatted, erased or used as a startup disk, and its volumes cannot be formatted, erased or resized.
- If “The disk is in use” appears, close the files and programs that use the disk and try again.
## Limits
- Disks has no settings of its own.
- Formatting, deleting a partition, restoring an image and creating a startup disk erase data with no way back: check the name and size of the disk before confirming.
- The Windows installer USB drive does not start on old computers, with BIOS only.
- Disks only resizes the formats it knows how to resize; for the others, it warns you.
- Disks does not move the start of a partition, does not create encrypted volumes (LUKS), LVM or RAID, and only creates GPT and MBR tables.
- Copy and paste always ask for the administrator password: the disk is read and written block by block.
