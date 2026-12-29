# Security

Changes the password, enrolls fingerprints, protects the computer when you step away and controls the firewall, which blocks connections coming from outside. Open it in Preferences ▸ Security.

## Password

“Change Password…” changes the password of this account: it asks for the current one and for the new one, twice. The password is used to log in, unlock the screen and as administrator. In an account without a password, the button is “Create Password…” and does not ask for the current one.

## Fingerprint

Shows when the computer has a fingerprint reader. The drawing of the hands shows the enrolled fingers in green.

- “Add Finger…” opens the enrollment. Click the tip of the finger you want to use, click “Continue” and confirm the password of the account. Then touch and lift the finger as many times as the window asks: the drawing of the fingerprint takes color, and turns green when the finger is enrolled. If a reading is not good, the window says what to do.
- “Add Another Finger”, at the end of the enrollment, starts another one. It is worth having more than one, for when a finger is wet or hurt.
- “Test Fingerprint…” opens a window that says whether the finger was recognized. It is only a test: nothing is unlocked.
- “Remove” takes out the finger chosen in the list.

The account needs a password to enroll a finger. The images of the fingers do not go through Glove: the system service (fprintd) keeps and compares the fingerprints, on this computer.

The Goodix readers of some ThinkPads (27c6:55b4) use a driver made by the community. The Glove OS ISO already installs it in those computers; otherwise, use “Install the Driver…”. If the reader was used in Windows, “Prepare the Reader…” shows: it writes the key of the driver and erases for good the pairing with Windows, where the fingerprint stops working.

## Logging in and unlocking with a finger

With a finger enrolled, the login screen (after you choose your name) and the lock screen show the drawing of a fingerprint in the place of the password: touch the reader to enter.

- “Use the password” shows the password field. So does starting to type. “Use the fingerprint” goes back to the drawing.
- After three wrong fingers in the login, or five in the lock screen, only the password enters.
- If the reader fails or is disconnected, the screen asks for the password.
- After a few minutes with nobody there, the reader goes on and off, so that it does not get hot. Rest your finger on it for a moment.
- After logging in with a finger, the keychain asks for the password the first time a program needs it: a fingerprint cannot open it.

The windows that ask for the password to change the system (in Preferences, the App Center, Files and the system programs) also take a finger, with the “Use the password” button beside it. The drawing takes color while the reader reads, and turns green when the finger is recognized. Enrolling or removing a finger always asks for the password.

In the Terminal, sudo takes both in the same line: touch the reader, or type the password and press Enter. Enter alone goes to the usual question, and Ctrl+C gives up. After three wrong fingers or one minute, only the password. Over SSH, and in the scripts that use sudo -S or sudo -n, nothing changes.

Removing every finger puts the screens back as they were.

If the service is not installed, the “Install…” button installs it. If the pane says that the driver of the reader is missing, the system does not know how to use that model yet.

## Lock and inactivity

- “Require password to wake from sleep or screen saver” requires your password to use the computer again. It comes on.
- “Log out after a period of inactivity” logs out of your account by itself when the computer sits idle. It comes off; when turned on, it starts at 1 hour.
- “After:” appears with the option above on and sets the idle time, from 1 minute to 3 hours. Moving the control to “Never” turns the option off.

Before logging out, a countdown warning appears (moving the mouse cancels).

These options take effect right away and do not ask for a password.

## Firewall

The pane shows the state of the system firewall (ufw):

- “On: incoming connections are blocked (the ones you open go through).”
- “Off: the computer accepts incoming connections.”

The button changes according to the state:

- “Turn the firewall on” turns the protection on.
- “Turn the firewall off” turns the protection off.

Turning the firewall on or off asks for the administrator password. Only an administrator account can change the firewall.

If the firewall is not installed, the pane warns you and shows the command to install it from the Terminal: sudo apt install ufw
