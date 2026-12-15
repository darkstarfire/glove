# Install Glove OS
The installer copies Glove OS from the USB drive to the computer’s disk. It works on the live Glove OS, which is the system running straight from the USB drive or DVD of the ISO.
## Open
- Start the computer from the Glove OS USB drive. The live Glove comes in by itself and opens Install Glove OS.
- You can use the live Glove before installing and open the installer later, from Quick Search (Super+Space).
- On an already installed Glove, the installer only shows the notice “The installer only works on the Glove OS live system.”
## The steps
Continue moves forward and Back goes back; nothing on the disk is touched before the last step.
- Introduction: what is going to happen. Make a copy of your files first: if you choose to erase a disk, everything on it will be lost.
- Language and Keyboard: the language of the system and the kind of keyboard, with a field to test the keys.
- Time Zone: use Search city and choose the city closest to you.
- Disk: where to install (see below).
- Account: Full name, User name, Password, Confirm password and Computer name. This is your administrator account.
- Appearance: the look of the whole system. It also applies to the login screen, the startup and shutdown of the system, the lock and the logout, as when changing it in Preferences. The Modern looks bring the Genie Effect when minimizing. You can change it later in Preferences.
- Summary: check everything, check “I understand. Install.” and click Install.
## Where to install
- Erase the whole disk and install Glove OS: the warning shows which disk will be erased. Everything on it is lost.
- Install alongside the current system: uses the free space on the disk and keeps the other system (Windows, for example). The computer needs to start by UEFI, and the disk needs an EFI partition and 20 GB free.
- Install on a chosen partition (only it is erased): the rest of the disk stays as it is. It needs UEFI, an EFI partition on the disk and a partition of 20 GB or more.
- The page shows what the disk has today and whether the computer starts by UEFI or by BIOS mode (legacy).
- To make free space, click Prepare the disk with Disks…: in Disks, choose the partition that will shrink and use Resize… When you close Disks, the installer’s list of disks updates by itself.
## The installation
- The installer shows each stage (Preparing the disk, Copying the system, Setting up the system, Installing the boot loader) and the log of what it is doing. It takes a few minutes.
- At the end “Glove OS is installed. Remove the USB stick and restart.” appears. Click Restart.
- The installed system already comes with the language, keyboard, time zone, account and appearance you chose.
- If something fails, the installer stops, says which stage failed and shows the log. Nothing else is changed after the error.
## Rules for the fields
- The password needs at least 4 characters, and the two passwords must be the same.
- The user name uses only lowercase letters, numbers, - and _, starting with a letter.
- The computer name uses only unaccented letters, numbers and -.
## Limits
- A disk of at least 8 GB is needed, not counting the live Glove OS USB drive.
- The installer has no menus or shortcuts of its own.
- To see all the pages without changing anything, on any system, open it from the Terminal with glove-installer --dry-run: the window shows SIMULATION and no command is run.
- To write the ISO to a USB drive, see the topic Disks (Create a startup disk).
