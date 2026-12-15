# Backups
Backups copies your home folder to an external disk, by itself, every hour, and keeps a timeline: you can go back to an old backup and recover a deleted or damaged file. Open it from Quick Search (Super+Space) or from All Apps.
## Get started
- Connect an external disk.
- Click Choose Disk… (or File ▸ Choose Disk…) and choose the external disk, or a folder on it.
- Click Back Up Now (Ctrl+B) to make the first backup. The first one takes longer, because it copies everything.
- The top of the window shows the date of the last backup, the chosen disk and the free space on it. With the disk out, “(disconnected)” appears.
## Automatic backups
- With Back up automatically every hour checked, Glove makes one backup per hour, by itself, while the disk is connected.
- When it finishes, a “Backup complete” notice appears in the notification center; if it goes wrong, the notice says the backup was not made.
- Without the disk connected, nothing is copied: the next backup happens when it comes back.
- During a backup, Cancel interrupts it.
## Go back in time and restore
- On the left, in Backups, choose the date and time of the backup.
- On the right appears the Home folder as it was at that time, with Name, Size and Modified. Double-click enters a folder; ‹ Up goes back.
- Choose a file or a folder and click Restore: it goes back to its original place.
- If an item with the same name already exists in that place, the restored one comes back with “(restored)” in its name. Nothing is deleted.
- Show in Files opens the backup in Files, to look at it or copy by hand.
## What is copied
- The whole home folder, except what is not worth keeping: caches, the Trash and the folders of programs, such as .cache and node_modules.
- Only what changed since the previous backup takes up new space on the disk; each backup, even so, appears complete.
- A backup only appears in the list once it is ready.
## How long backups are kept
- All the backups of the last 24 hours.
- One per day for the last month.
- One per week before that.
- With the disk almost full, the oldest backups go to make room for the new ones.
## Shortcuts
- Ctrl+B: Back Up Now.
## Settings
- The backup disk and the Back up automatically every hour box are in the window itself.
- The settings are kept in ~/.config/glove/backup.toml, together with the list of what is left out of the backups.
## Limits
- On the disk, the backups are kept in Glove Backups, in a folder named after the computer and one folder per date.
- The disk needs a Linux format (such as Ext4 or Btrfs) for the backups to take up little space. On USB drives and disks in FAT32 or exFAT, each backup takes up the whole space.
- Backups keeps your home folder, not the system or the installed programs.
