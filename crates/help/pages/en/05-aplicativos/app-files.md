# Files

Files shows your folders, disks and apps. It is where you open, copy, move, rename and delete files, connect to servers and empty the Trash.

## Open

- Click the Files icon, the first one in the Dock.
- Inside Files, File ▸ New window (Ctrl+N) opens another window. The folder it starts in is chosen in Files ▸ Preferences… ▸ General.
- Double-clicking the Disk or a USB drive on the desktop also opens a window.

## The window

- At the top are the Back and Forward buttons, the three ways to view, the gear (a menu with the most used actions) and the Search field.
- On the left is the sidebar, with the Disk, the connected USB drives and servers, your folders (Desktop, Home, Applications, Documents, Downloads, Pictures, Music, Videos), the saved searches and the Network. A USB drive has the ⏏ button beside it to eject. A disk nobody mounted (a second internal disk, a Windows partition) shows in grey: a click mounts and opens it; for an internal disk, Glove asks the admin password. The window to choose a file or a folder shows the same disks.
- At the bottom, the status bar says how many items there are, how many are selected and the space available on the disk.
- View ▸ Hide Toolbar (Ctrl+Alt+T) hides the bar at the top; the same command brings it back.

## Ways to view

- as Icons (Ctrl+1): each item is an icon. Drag an icon to an empty place and it stays there. View ▸ Clean Up arranges the icons on the grid; Ctrl++ and Ctrl+- make the icons bigger and smaller.
- as List (Ctrl+2): one row per item, with Name, Date modified, Size and Kind. Click the title of a column to sort by it.
- as Columns (Ctrl+3): each open folder becomes a column next to the previous one; the last column shows the preview of the chosen file, with Kind, Size and Modified.
- View ▸ Show View Options (Ctrl+J) changes the icon view of all windows: icon size, Text size, Label position (Bottom or Right), Arrange by (Name, Date Modified, Size or Kind) and Background.
- View ▸ Show hidden files (Ctrl+H) shows the items whose name starts with a period.

## Move around the folders

- Double-click opens a folder or a file. Ctrl+↓ also opens the chosen item; Ctrl+↑ goes up to the folder above.
- Ctrl+[ goes back and Ctrl+] goes forward.
- The Go menu takes you straight to Computer, Home, Desktop, Applications, Utilities, Documents, Downloads, Pictures, Trash and Network, and keeps the Recent Folders.
- Go ▸ Go to Folder… (Ctrl+Shift+G) asks for the path of a folder; Tab completes the name.
- The arrows change the chosen item.

## Tabs

- File ▸ New Tab (Ctrl+T) opens a tab in the same folder. Each tab keeps its folder, its way of viewing and its search.
- Right-click a folder and choose Open in New Tab.
- Ctrl+Page Down and Ctrl+Page Up switch tabs. Ctrl+W closes the tab; on the last tab, it closes the window.

## Copy, move and rename

- Drag an item to a folder, to another Files window or to the sidebar. On the same disk the item is moved; to another disk it is copied.
- Ctrl+C copies, Ctrl+X cuts and Ctrl+V pastes into the folder you are in.
- When an item with the same name already exists, Files asks: Stop, Keep Both or Replace.
- To rename, choose the item and press Enter or F2. If you change the extension, Files asks which of the two to keep.
- File ▸ Duplicate (Ctrl+D) makes a copy beside it; File ▸ Make Alias (Ctrl+L) creates a shortcut to the item.
- File ▸ New folder (Ctrl+Shift+N) asks for the name, already filled in with “untitled folder”.
- File ▸ Label (or the right-click menu) gives the item a color. The names of the seven labels are yours: Files ▸ Preferences… ▸ Labels.

## Quick Look

- Choose an item and press Space: a window shows its preview (an image, text, the first page of a PDF, or the big icon with the details).
- With the preview open, the arrows move to the next item.
- Space or Esc close it. The Open button of the window opens the file in its app.

## Search

- Type part of the name in the Search field and press Enter. The results appear as a folder, “Search: ” followed by what you typed, looked for starting from the folder you were in.
- The Save button keeps the search: it then appears in the sidebar. Clear Search removes it.
- The saved searches are kept in ~/.config/glove/searches.

## Trash

- File ▸ Move to Trash (Ctrl+Backspace) sends the chosen items to the Trash.
- Go ▸ Trash shows what is in it. There, File ▸ Put Back takes the item back to where it came from.
- File ▸ Empty Trash… (Ctrl+Shift+Backspace) or the Empty button deletes everything for good, after asking. The warning can be turned off in Files ▸ Preferences… ▸ Advanced.
- A folder that is on another disk may not go to the Trash; Files warns you when that happens.

## Compress and expand

- Choose one or more items and use File ▸ Compress. Archive Manager creates a .zip in the same folder.
- Double-clicking a compressed file (.zip, .tar, .tar.gz, .gz, .xz, .bz2, .zst and similar) expands the content beside it.

## Get Info and Open With

- File ▸ Get Info (Ctrl+I) opens a window for the item, with the sections General (kind, size, where it is, dates), Name and extension, Open with, Permissions and Comments.
- In Open with you choose the app that opens that file; “Use for all of this kind” applies to all files of the same kind.
- Only the owner of the item can change the permissions. Some disks do not keep comments.
- To open a file once in another app, right-click it and use Open With.

## Programs and launchers that came from outside
- A program (a Linux executable file, like a downloaded game) or an app launcher (.desktop) that is not part of an installed app asks before opening. Open it only if you trust where it came from: it can do everything your account can.
- Check “Always trust this application” so it opens straight the next times. If the file changes (another version with the same name), it asks again.
- In Get Info ▸ General, “Trust this application” shows whether it opens without asking; uncheck it to be asked again. The system’s programs and the launchers of installed apps always open without asking.

## Applications

- Go ▸ Applications (Ctrl+Shift+A) shows the installed apps; the system ones are in Utilities (Ctrl+Shift+U). Double-click opens the app.
- Double-clicking an AppImage file opens a window with two choices: Open Without Installing, or Install (also by dragging the icon to the Applications folder). The installed app is copied to ~/Aplicativos and starts appearing in All Apps and in Quick Search.

## Servers and disks

- Go ▸ Connect to Server… (Ctrl+K) asks for the Server address (smb, sftp, ftp, webdav). If the server asks, a window asks for name, password and domain, or lets you in as Guest. The addresses can be kept in Favorite servers.
- Go ▸ Network (Ctrl+Shift+K) shows the Network folder.
- File ▸ Eject (Ctrl+E) ejects the USB drive or the server of the chosen item. Eject before disconnecting the disk.

## Preferences

Files ▸ Preferences… (Ctrl+comma) opens the Files Preferences window. What you change takes effect right away, in the open windows and on the desktop.

- General: what appears on the desktop (System disk, USB drives and external disks, Connected servers) and the folder new windows open in (Home, Desktop, Documents or Computer).
- Labels: the names of the labels.
- Sidebar: which items appear in the sidebar.
- Advanced: Show all filename extensions and Show warning before emptying the Trash.
- The settings are kept in ~/.config/glove/config.toml. The place where you left each icon is kept in ~/.local/state/glove/icon-places.

## Shortcuts

- Ctrl+N: New window. Ctrl+T: New Tab. Ctrl+Shift+N: New folder.
- Ctrl+O or Ctrl+↓: Open. Space: Quick Look (in the menu, Ctrl+Y).
- Enter or F2: Rename. Ctrl+D: Duplicate. Ctrl+L: Make Alias. Ctrl+I: Get Info.
- Ctrl+X, Ctrl+C, Ctrl+V: Cut, Copy, Paste.
- Ctrl+Backspace: Move to Trash. Ctrl+Shift+Backspace: Empty Trash…
- Ctrl+E: Eject. Ctrl+K: Connect to Server…
- Ctrl+1, Ctrl+2, Ctrl+3: as Icons, as List, as Columns.
- Ctrl++ and Ctrl+-: Make Icons Bigger and Make Icons Smaller.
- Ctrl+H: Show hidden files. Ctrl+J: Show View Options. Ctrl+Alt+T: show or hide the toolbar.
- Ctrl+[ and Ctrl+]: Back and Forward. Ctrl+↑: Enclosing Folder.
- Ctrl+Shift+C: Computer. Ctrl+Shift+H: Home. Ctrl+Shift+D: Desktop. Ctrl+Shift+A: Applications. Ctrl+Shift+U: Utilities. Ctrl+Shift+O: Documents. Ctrl+Shift+L: Downloads. Ctrl+Shift+K: Network.
- Ctrl+Shift+G: Go to Folder…
- Ctrl+Page Down and Ctrl+Page Up: Next Tab and Previous Tab. Ctrl+W: Close Tab or Close window.
- Ctrl+comma: Preferences…
