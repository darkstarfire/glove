# Bluetooth

Turns the computer’s Bluetooth on and off and takes care of wireless devices: headphones, speakers, keyboards, mice and others. Open it in Preferences ▸ Bluetooth.

Nothing here asks for a password.

## Turning Bluetooth on

- “Bluetooth on” turns the computer’s Bluetooth radio on or off.
- Right below, the sentence “This computer appears as …” shows the name that other devices see.

## The list of devices

The list shows paired devices first and then the ones found in the search. Each one has its name and its state:

- “Connected” (green light): the device is in use right now.
- “Paired, not connected” (gray light): the computer already knows the device, but it is not linked to it at the moment.
- “Found nearby” (blue light): it showed up in the search and has not been paired yet.

Click a device to choose it; the buttons below act on it.

## Buttons

- “Search” looks for devices nearby for 10 seconds. Put the device in pairing mode before clicking.
- “Pair” appears when the chosen device has not been paired yet: it pairs, marks it as trusted and connects.
- “Connect” appears for a paired, disconnected device.
- “Disconnect” appears for a connected device.
- “Forget” removes a paired device. To use it again, you will have to pair it again.

While an action is under way, the pane shows what it is doing; at the end, it says whether it worked.

## If the pane does not show the list

- “No Bluetooth adapter found (or bluetoothctl isn’t installed).”: the computer has no Bluetooth, or the system program that controls it is missing.
- “Bluetooth did not answer. Check that the Bluetooth service (bluetoothd) is running.”: there is an adapter, but the system service is stopped. The pane tries again after 30 seconds.
- “Bluetooth is off.”: check “Bluetooth on”.
- “No devices. Use “Search” to find one nearby.”: there is no paired or found device yet.
