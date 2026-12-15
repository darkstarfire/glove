# Security

Protects the computer when you step away and controls the firewall, which blocks connections coming from outside. Open it in Preferences ▸ Security.

## Password and inactivity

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
