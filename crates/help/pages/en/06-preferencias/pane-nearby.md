# Nearby Devices

Finds the other computers with Glove on the same network and pairs this one with them. Open it in Preferences ▸ Nearby Devices.

Pairing is the base for what comes next: using one keyboard and mouse on more than one computer, and sending files straight from one to the other. For now, paired computers find and recognize each other.

## Pairing two computers

- Open Preferences ▸ Nearby Devices on both.
- On one of them, click the other’s name and then “Pair…”.
- The same 6-digit code appears on both screens. Compare them.
- If they are the same, click “The Codes Match” on both. If they are different, click “Cancel”: another device may be in the middle.

You only need to do this once. After that, the two recognize each other on their own, even if their network address changes, and what they say to each other is encrypted.

## The list

- “Paired, nearby” (green light): it is on and on the same network.
- “Paired, away or turned off” (gray light): it has been paired, but isn’t on the network now.
- “Found on the network” (blue light): it hasn’t been paired yet.
- “Has the name of a paired computer, but isn’t it” (orange light): this happens when Glove was reinstalled on the other computer. If that is the case, forget the old one and pair again. If it isn’t, don’t pair.

“Forget…” undoes the pairing on both computers. If the other one is off, this one stops accepting it right away.

## Who can find me

- “Nobody”: this computer doesn’t show up on any other.
- “Only paired computers”: the default. While this screen is open, everyone on the network finds this computer, so that you can pair; when it is closed, only the paired ones recognize it.
- “Everyone on the network”: any computer with Glove on the network sees this one’s name and can ask to pair, even with this screen closed. The request opens a window with the code.

On hotel, café and airport networks, prefer “Only paired computers” or “Nobody”.

## If the other computer doesn’t show up

- Check that both are on the same network. Some guest networks don’t let devices talk to each other.
- Keep this screen open on both.
- If the firewall is on, this screen shows the “Allow in Firewall…” button, which asks for the administrator password. Do it on both. The firewall is in Preferences ▸ Security.
- “The program that finds nearby computers (glove-nearby) isn’t installed”: install it from the Terminal, with sudo apt install glove-nearby.
