# Network

This pane shows the state of the network connections, connects to Wi-Fi networks and adjusts the IP address. To open it, go to Preferences ▸ Network or, in the Wi-Fi menu of the bar, “Open Network Preferences…”. The pane uses the system’s NetworkManager; if it does not answer, the pane warns you and shows nothing else.

## Show

The “Show:” menu chooses between “Network Status” and each network interface of the computer (Wi-Fi, Ethernet…).

## Network Status

The list shows each interface with a light and a sentence.

- Green light: connected and with an IP address. The sentence gives the address and, on Wi-Fi, the network name.
- Yellow light: connecting, or connected but still without an IP address.
- Red light: cable unplugged, interface off or no network at all.
- Double-click an interface to configure it.

## Wi-Fi

The Wi-Fi tab appears on wireless interfaces.

- Wi-Fi on: turns Wi-Fi on or off.
- The list shows the networks in range, with a padlock on the ones that ask for a password and the signal bars. The network in use appears with ✓.
- Find Networks: looks for networks again.
- Disconnect: leaves the network in use.
- Connect…: joins the network chosen in the list. Double-clicking the network does the same.

Open networks and ones already used connect directly. The others ask for the Wi-Fi network password, in a window with the “Connect” button. It is the network password, not the administrator one.

## TCP/IP

- Configure IPv4: “Using DHCP”, where the router gives the address by itself, or “Manually”.
- IP Address, Subnet Mask, Router and DNS Servers: with DHCP, they only show the values in use; in “Manually”, they become fields to type in. Several DNS servers are separated by commas.
- MAC Address: the physical address of the interface, for reference only.
- Apply: saves what was changed in this tab. Here the change does not take effect right away: you have to click “Apply”.
- Revert: undoes what was typed and goes back to the values in use.

Both buttons are only available after a change and with the interface connected to a network. An address or mask that is not valid is refused with an example of the right format (192.168.0.20 and 255.255.255.0).

## At the bottom of the pane

- The progress and result of the last action appear here, like “Connecting to…” or “It didn’t work:” with the reason.
- Show Wi-Fi in the menu bar: it comes on.
