# Sharing

Gives the computer a name and turns on or off the services that let other computers on the network use this one. Open it in Preferences ▸ Sharing.

## Computer name

- “Computer Name” is the name that identifies this computer. Write the new name and click “Change”. The button is only available when the written name differs from the current one.
- Below the field, “On the network: ….local” shows the address other computers on the network use to find this one.

## Services

The list shows only the services installed on the system. Click a service’s row to turn it on or off; a checked box means it is on.

- “Remote Login”: other computers log in to this one over SSH. When on, the row shows how to log in, in the format ssh user@address.
- “File Sharing”: folders shared with Windows and others (Samba).
- “Printer Sharing”: other computers use this one’s printers.

If none is installed, the pane says “No sharing service installed.” and suggests installing OpenSSH (remote login) or Samba (files) through the system.

## Administrator permission

Changing the computer name and turning a service on or off are system changes: the system may ask for the administrator password. If permission is not given, the pane warns: “It didn’t work: the system asked for administrator permission and it wasn’t given.”

While the change is being made “Applying…” appears; at the end, the pane says what changed.
