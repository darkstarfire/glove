# Disks
Disks shows the computer’s disks (internal ones, USB drives, memory cards and disk images) and looks after them: mount and eject, format, create and change partitions, check health, save a disk in an image and make a USB drive that starts the computer. Open it from the Disks icon in the Dock or from Quick Search (Super+Space).
## The window
- On the left are the disks. Click one.
- On the right appear the data of the disk (size, serial, GPT table or MBR table) and the map of the volumes: each partition with a width proportional to its size, and the Free space.
- Click a piece of the map to see the details: Contents, Device, Size, how much it takes Of the disk and where it is Mounted at.
- On mounted volumes it shows how much is used and how much is free. On unmounted ones, Measure Usage measures without leaving the volume mounted.
## Mount, open and eject
- Mount makes the volume ready to use; Unmount releases it; Open (Ctrl+O) shows its files in Files.
- Eject (Ctrl+E) releases the whole disk. Take the USB drive out only after the notice that it can be removed safely.
- Check (in the menu, Volume ▸ Check and Repair) checks the volume and repairs the errors it finds.
## Disk health
- Below the disk name appears Health: Good, Good, with warnings or Failing — copy your files now.
- Details… (or Disk ▸ Disk Health…) shows Temperature, Powered on, Bad sectors, Wear and the Last test.
- Short Test starts a test of the disk itself, of about 2 minutes; the disk stays usable and the result appears on that same sheet.
## Format and partitions
The buttons at the bottom change according to the piece chosen on the map. All of them are also in the Disk and Volume menus.
- Format Disk… erases the whole disk and creates a new table: GPT (computers with UEFI, the recommended one), MBR (old computers and devices such as TVs and stereos) or None. The Overwrite with zeros box is slow and cannot be undone.
- Create Partition… appears with a Free space chosen: enter the Size (GB), the Format and the Name.
- The formats: Ext4 (Linux, the recommended one for Glove OS), FAT32 (all systems, files up to 4 GB), exFAT (USB drives and cards, for Windows, Mac and Linux), NTFS (Windows) and Btrfs (Linux).
- Format… erases the chosen volume and recreates it in the format and with the name you give.
- Resize… makes the volume bigger (if there is free space right after it) or smaller. The files stay; to make it smaller, the volume is unmounted and checked first. Make a copy of anything important.
- Edit… changes the Kind of the partition and the Name. The kind only tells the systems what the partition holds; the files do not change.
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
- Esc: closes the open sheet without doing anything.
## Password and protection
- What changes a disk may ask for your administrator password, in a system window.
- The disk the system is running on cannot be formatted, erased or used as a startup disk, and its volumes cannot be formatted, erased or resized.
- If “The disk is in use” appears, close the files and programs that use the disk and try again.
## Limits
- Disks has no settings of its own.
- Formatting, deleting a partition, restoring an image and creating a startup disk erase data with no way back: check the name and size of the disk before confirming.
- The Windows installer USB drive does not start on old computers, with BIOS only.
- Disks only resizes the formats it knows how to resize; for the others, it warns you.
