# Administrator password
Some actions change the whole system and not just your account: installing and updating programs, formatting a disk, changing the login screen, turning on the firewall. Before them, Glove asks for a password.
## The Authentication window
- The title is “Authentication Required”. Right below comes what is about to be done, written by the program that asked.
- “Enter the password for … to continue.” says whose password is asked: that of an administrator account.
- Type it in “Password:” and click “Authenticate” (or press Enter). “Cancel” gives up: the action doesn’t happen.
- While the password is checked, “Checking…” appears. Wrong password: “Wrong password. Try again.”.
## Who asks
- Glove apps that need administrator permission, such as Software Update, the App Center and Disks.
- Preferences panes: System Screens (login screen and system startup) and Security (firewall), among others.
- Programs from other systems that ask for permission through the standard Linux service (polkit), such as Flatpak and the disk utilities.
## The same window for other passwords
- It also works as a form when you need to type the password of a Wi-Fi network, or change the password of the account or of the keychain. When changing, the new password and the confirmation must match.
## Security
- The password is checked by the system itself. Glove doesn’t store the password: it uses only what was typed in the window, at that moment.
- Read the text of the window before typing. If you didn’t ask for anything that needs an administrator, click “Cancel”.
## If it doesn’t work
- Only an administrator account can authorize. The accounts are in Preferences ▸ Accounts.
- “The polkit helper (polkit-agent-helper-1) is not installed.” means a piece of the system that checks the password is missing.
