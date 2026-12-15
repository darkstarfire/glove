# Startup Items

This pane chooses the applications that open by themselves when you log in to Glove and turns on or off system services that use memory without need. The same list appears in Preferences ▸ Accounts, in the Startup Items tab. It has two views: Applications and Services.

## Applications

The list shows the items that open by themselves at login, in four columns.

- Open: a checked box means the item opens at login. Click it to turn on or off without removing the item from the list.
- Item: the name of the application.
- Command: the command that is run.
- Memory: how much the item uses now; a dash when it is not open.

Below the list are two buttons.

- +: opens the “Choose an application to open at login:” sheet, with the installed apps. Choose one and click “Add”.
- −: removes the chosen item from the list. First click the item’s row, outside the box, to choose it.

System items are not deleted: removing only makes them not open. Changes take effect at the next login. Nothing here asks for a password.

## Services

The list shows services that can almost always be turned off. Only the ones installed on the computer appear.

- On: a checked box means the service is on. Click it to turn on or off.
- Service: the name of the service.
- Now: “running”, “stopped” or “changing…”.
- Memory: how much the service uses now.

Click a row to read below what the service does and which system units it controls. Turning off stops the service now and the next times the computer starts; turning on does the opposite.

Among the known services are Printing, Bluetooth, Bluetooth file transfer, 3G/4G modems, Network discovery (Avahi), AnyDesk, TeamViewer, SSH access, Docker, Virtual machines (libvirt), Apache web server, nginx web server, PostgreSQL database, MySQL/MariaDB database, Windows sharing (Samba), System mail (Exim), Automatic updates, Snap and GNOME file indexer.

## Administrator password

System services ask for the administrator password to turn on or off: the “Enter your administrator password” sheet appears, saying which service will change. Only an administrator account can change them. Services that belong only to your account, such as Bluetooth file transfer and GNOME file indexer, change without a password.
