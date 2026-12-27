# Software Update

Shows what there is to update on the computer, Glove and the system packages, in a single list, and installs everything with one button. Open it in Preferences ▸ Software Update.

At the top of the pane appears the installed Glove version, as “Glove OS” followed by the number.


## The channel: Stable or Testing

Right below the version is the Channel. On Glove OS, Debian and Ubuntu, it chooses which versions of Glove the computer gets.

- Stable: the versions for everyone. This is the normal one.
- Testing: the new versions before everyone else, like “Glove OS 0.16.0~teste.3”. They may have bugs. The title of the pane shows “(Testing)”.

Changing the channel opens a window to confirm and asks for the administrator password. A new stable version does not pass over a test one: on Testing, the fixes of Stable arrive in the next test version.

To go back to Stable, the window offers two choices:

- “Wait for the next stable version” (the recommended one): nothing changes now. Meanwhile, the pane shows “Waiting for the stable version…”. When it comes out, it arrives as a normal update.
- “Go back now to the latest stable version”: installs the latest stable version, even if it is older. First, it turns off what exists only in Testing (Glove Init goes back to the previous init). Then log out and back in.

## The notifications

Two minutes after you log in, and then every hour, Glove checks by itself whether there is a new version of it or system updates. When there is, a notification appears (the bubble and the Notifications center in the menu bar), once per Glove version and once per system package. “View” opens this pane.

## The list

When you open the pane, the search runs by itself and without a password: while it lasts, “Checking for updates…” appears. Then the pane shows “Everything is up to date.” or how many updates are available, with their list.

- Each row has a label: “Glove” for what belongs to Glove and “System” for the system packages.
- A new Glove version appears on the first row, as “Glove OS”, the version number and a summary.
- Click the Glove row to read, below the list, the “What's new in version”.
- The system rows show the package name and the new version.

## The button

The pane has a single button, which changes according to the list.

- “Check for Updates” appears when the list is empty. It searches again, without a password.
- “Apply Updates” appears when there is something in the list. It installs everything in it, from Glove and the system, at once. It asks for the administrator password.

Only an administrator account can update the system.

## During the installation

- A bar shows the progress, with the percentage and what is being downloaded or installed. On systems that do not use apt, a spinning indicator appears with “Downloading and installing…”.
- At the end, the pane says “System updated.” or, when Glove changed, “Updated. Log out and back in to use the new Glove.”
- “Log Out…” appears after a Glove update, to log out and back in on the new version.
- If another program is installing at the same time (the automatic system update, for example), the pane asks you to try again in a few minutes.

After each installation the list is read again; if something is left, the button goes back to “Apply Updates”.

## Glove repository

On a system that does not yet receive Glove updates through the package manager, the “Add the Glove Repository” button appears when there is a new version. It sets the system up to receive Glove along with the other updates and asks for the administrator password.

If Glove was installed from the source code on this computer, the pane explains how to update from the source folder instead of offering the installation.

## Drivers, codecs and tools

At the end of the pane, “Drivers and Codecs…” opens System Information on Graphics: each of its sections shows the drivers, codecs and firmware of that part, with “Installed” or the Install… button. “Developer Tools…” opens the development screen of the first-use assistant. See the topic Drivers, codecs and tools.

## The Glove Init (Testes channel only)

On the Testes channel, **Glove Init (test)** shows up: Glove's own init, in place of systemd.
**Turn on** asks for the password and takes effect from the next boot.

- If the Glove Init does not reach the desktop, the computer restarts on its own and, within
  3 boots, goes back to systemd. Nobody needs to pick anything in the menu.
- The recovery entry of the GRUB menu always uses systemd.
- **Turn off**, or going back to the Stable channel, makes the boot go through systemd again.
- In the terminal: `glove-svc estado`, `glove-svc status` and `glove-svc log NAME`. The services'
  logs are in `/var/log/glove/services`.
