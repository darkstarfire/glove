# Nearby Devices

Finds the other computers with Glove on the same network, pairs this one with them, uses one keyboard and mouse on all of them, and takes files from one to the other. It only works between computers with Glove. Open it in Preferences ▸ Nearby Devices.

## Pairing two computers

- Open Preferences ▸ Nearby Devices on both.
- On one of them, click the other’s name and then “Pair…”.
- The same 6-digit code appears on both screens. Compare them.
- If they are the same, click “The Codes Match” on both. If they are different, click “Cancel”: another device may be in the middle.

You only need to do this once. After that, the two recognize each other on their own, even if their network address changes, and what they say to each other is encrypted.

## The list

- “Paired, keyboard and mouse connected” (green light): it has a place beside this one, and the pointer can go there.
- “Paired, nearby” (green light): it is on and on the same network.
- “Paired, away or turned off” (gray light): it has been paired, but isn’t on the network now.
- “Found on the network” (blue light): it hasn’t been paired yet.
- “Has the name of a paired computer, but isn’t it” (orange light): this happens when Glove was reinstalled on the other computer. If that is the case, forget the old one and pair again. If it isn’t, don’t pair.

“Forget…” undoes the pairing on both computers. If the other one is off, this one stops accepting it right away.

## One keyboard and mouse for all

- Pair the computers and, in the drawing on this screen, choose which one is to the left, to the right, above or below this one. Doing it on one is enough: the other learns the opposite side and shows a notice.
- Push the pointer against that side of the screen: it goes to the other computer, at the same height, and the keyboard goes with it. A light touch is not enough, the corners don’t count, and it doesn’t go with a mouse button held down.
- To come back, push the pointer against the side it came in by.
- “Push at the edge” is how far you need to push, from 20 to 120 points. Raise it if the pointer goes by accident; lower it if it is hard to go.
- The box beside the name says whether pushing that edge passes the pointer. Uncheck it to use only the shortcut.
- In “Shortcut to”, click the field and press the keys, such as Super+F1. The shortcut takes you to the other computer from wherever the pointer is, and the same shortcut brings you back. “Remove” clears it.
- Super+Esc brings everything back at once. On the other computer’s keyboard, Super+Esc sends away the pointer that came from here.

The push, the box and the shortcut only count on the computer where they were chosen. If the edge is unchecked here and checked on the other one, you go by the shortcut and can come back by pushing its edge.

Keys follow the keyboard layout chosen on the other computer. If the network fails or the other one is turned off, the keyboard and mouse return to this one in about a second, and no key stays stuck.

Both computers must be on, logged in and running the same version of Glove. When the other one’s screen is locked, the pointer doesn’t go in, and a password asked for there is typed on its own keyboard. To allow both, turn on “Accept the others’ keyboard on the lock screen and for passwords too” on that computer.

## See the other computer’s screen here

While the pointer is on the other computer, its desktop can appear on the monitor you are using, at the size and scale of this monitor: from a 4K monitor, the laptop’s desktop appears in 4K.

- On the computer that will be seen, check “Let “name” show this computer’s screen”. It starts unchecked, and only counts for that computer.
- On the computer you are using, leave “Show the screen of “name” here while the pointer is there” checked. Uncheck it to take only the keyboard and the mouse.
- Push the pointer to the other computer: its desktop comes in from the side where it is, and yours leaves by the other. When you come back, this monitor shows your own desktop again.

On the other computer’s monitor, the desktop leaves towards the one you are using, and comes back from there. Meanwhile, that monitor stays dark, and its windows go back to their places at the end. The picture is encrypted and goes straight from one to the other. When a password is asked there or its screen is locked, the picture stops and the desktop goes back to the monitor there; later it appears here again. Checking “Accept the others’ keyboard on the lock screen and for passwords too” on that computer changes this.

Both need a video card that compresses video. On a slow network the picture is a little less smooth, but it does not fall behind. The pointer is drawn on this computer and answers at once.

If scrolling pages or moving windows is slow, choose a lower resolution in “Resolution of that picture”. The other computer makes the picture, and in 4K it is four times the work of 1920 × 1080.

- “This monitor’s”: the sharpest. It is the default.
- “2560 × 1440”: on a 4K monitor, almost as sharp, with less than half the work.
- “1920 × 1080” and “1280 × 720”: the lightest. On a larger monitor, everything looks bigger and less sharp.

You choose it on the computer you are using, one for each other computer, and it counts the next time the pointer goes there. The picture never has more than the resolution of this monitor.

## Copy here, paste there

- Copy text, a picture, files or folders on this computer (Ctrl+C).
- Move the pointer to the other computer and paste there (Ctrl+V), in Files, on the desktop or in another app.
- It also works the other way: what you copy there comes back with the pointer.

Files are only brought over when you paste. If it takes a while, a window shows how much is left and has a “Cancel” button. The originals stay where they are, even if you used “Cut”. The computer they come from must stay on until the end.

What a password manager copies doesn’t go to the other computer. To take nothing along, turn off “Take along what was copied”.

## Sending files

- In Files, right-click the files or folders, choose “Send To” and the computer. It must be paired and nearby, but it doesn’t need a place beside this one.
- On the other computer, a window shows what is about to arrive. The files only go after someone clicks “Accept”, and they arrive in the Downloads folder.
- Both screens show the progress, and “Cancel” on either one stops it.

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
