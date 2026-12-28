# Keyboard

This pane adjusts key repeat and the keyboard layout, changes keyboard shortcuts and chooses the Input Menu layouts. It has three tabs, and a fourth when a custom keyboard is connected.

## Keyboard

- Key Repeat Rate: from “Slow” to “Fast”, how many times per second a held key repeats. The default is 30 per second.
- Delay Until Repeat: from “Long” to “Short”, how long to hold the key until it starts repeating. The default is 300 milliseconds.
- Type here to test: a field to type in and feel the two settings.
- Keyboard layout: the layout in use. Applies to all apps right away. The default is “Portuguese (Brazil, ABNT2)”. The list also has English (US), English (US, international), Portuguese (Portugal), Spanish (Latin America), Spanish (Spain), English (UK), French, German and Italian, plus the ones you add.
- The / ? key of Brazilian ThinkPads: it sits in the place of the right Ctrl and works by itself with the “Portuguese (Brazil, ABNT2)” layout, with nothing to set. On an external keyboard, the right Ctrl is still Ctrl.
- Turn Num Lock on when the session starts: it comes off.
- Show a notice on the screen when the layout changes and when Caps Lock, Num Lock or Scroll Lock is switched; while Caps Lock is on, its sign stays in the menu bar: it comes on. The login screen notice is in Preferences ▸ System Screens.
- Add Layout…: opens the “Add Keyboard” window.

## Add Keyboard

The window searches the system’s keyboard catalog. Type the language or the keyboard name (for example abnt, german or dvorak) in the “Search keyboards” field and click a result: it joins the list of layouts and becomes the layout in use. The ones already in the list appear with ✓.

## Keyboard Shortcuts

The tab lists the Glove shortcuts in six groups. Click a group’s triangle to open or close it.

- Windows: close, minimize, zoom, full screen, switch between apps and windows, Exposé, Widget Dashboard and All Apps.
- Arranging windows: halves, quarters and thirds of the screen.
- Size and display of the window: maximize, center, bigger and smaller, move to another display and restore.
- Desktops: go to the previous or the next desktop and take the window along.
- Applications: open the Terminal, Preferences and Quick Search, hide the app and hide the others.
- System: screenshots and screen recording, clipboard history, emoji, text snippets, force quit, lock the screen, next keyboard layout, zoom, invert the colors and log out of Glove.

The complete list, with the key of each one at the moment, is on the shortcuts page of this Help.

## How to change a shortcut

- Open the shortcut’s group.
- Click the field next to the shortcut name.
- Press the new key combination. It is saved and takes effect right away.
- To give up, press Esc: the shortcut stays as it was.

## Restore the default shortcuts

The “Restore defaults” button, at the end of the tab, puts all the shortcuts of all the groups back to their original combinations, all at once. There is no way to restore just one shortcut.

## Input Menu

The Input Menu switches keyboard layouts from the menu bar or from the keyboard.

- Check in the list the layouts you use. Each row shows the layout name and the abbreviation that appears in the bar. At first Portuguese (Brazil, ABNT2) and English (US) come checked.
- The menu bar and the “Next keyboard layout” shortcut (Super+Alt+Space, if not changed) cycle through the checked layouts.
- Show the Input Menu in the menu bar: it comes off.
- Show clipboard history in menu bar: it comes on.

## Custom Keyboards

Some custom keyboards (split, ortholinear, with layers) keep inside them what each key does. With a compatible keyboard connected by the USB cable, the “Custom Keyboards” tab appears, and “Configure…” opens the editor. The changes stay in the keyboard: they work on any computer, without Glove.

- The drawing shows the keyboard as it is, with the letters of the layout in use in the system.
- Layers are keyboards on top of each other: a layer key changes what the others do. ▽ on a key means that it uses the one of the layer below.
- The keyboard is recognized on its own, without a password. If the tab does not appear, its firmware does not accept configuration over USB.

## How to change a key

- Choose the layer at the top of the window.
- Click the key in the drawing.
- Click, below, the key that should go in its place. The change applies right away and is kept in the keyboard.
- “Use the chosen key” puts the key together with a modifier (Together with Ctrl) or gives it a second use when held (When held, Ctrl; When held, layer 1).
- “Search keys” looks in all of them by what is written on the key or by its name in English.
- “Assembly” appears on keyboards that can be put together in more than one way (a split space bar, for example): choose yours, and the drawing follows.
- “Undo”, or Ctrl+Z, takes back the last change. If a key you need goes missing from the keyboard, everything can be done with the mouse.

## Macros

A macro types a text or presses a sequence of keys. The “Macros” page appears if the keyboard has them.

- Choose a macro in the list (M0, M1…) and use “+ Text”, “+ Key” and “+ Wait” to say what it does, in order.
- For a key, click “choose” and then the key below. “Press the key” and “Release the key” hold a key while others are tapped.
- The text is kept as keys of the layout in use in the system (Ç, accents). With another layout, the macro types other letters.
- Click “Write Macros”. The keyboard asks you to hold the keys highlighted in the drawing until the bar fills: it is its protection, and only the mouse works in the window meanwhile. If you cancel, nothing is written, but the keyboard keeps waiting: hold the keys at the next change or reconnect the cable.
- To use the macro, go to the “Keys” page and put M0 on a key, from the “Macros and Taps” group.
- Do not keep passwords in macros: anyone with the keyboard can read them.

## Keys with more than one use

The changes on these pages are written to the keyboard at once. Only the ones it has appear. “Empty” clears the open line.

- Taps: a key that does one thing when tapped, another when held, another when tapped twice. To use it, put TD0 on a key, from the “Macros and Taps” group.
- Combos: two to four keys pressed together do another. J and K together can be Esc.
- Overrides: a key with a modifier becomes another. Shift with Backspace can be Delete; in “Hide these”, mark Shift so that the computer does not get it too.
- Repeat: what the alternate repeat key does after each key.

## Lights

The “Lights” page appears if the keyboard says it has lights. Choose the effect in the list and move the color, saturation, brightness and speed: the keyboard shows it at once, and the choice is kept in it when you let the mouse go.

## Keyboard settings

The “Settings” page changes how the keyboard decides what to do, without writing another firmware. Only the settings it has appear.

- Tap and hold: how long until a key counts as held. If the wrong key comes out when you type fast, increase the time.
- Combos: how close together the keys have to be pressed to count as one.
- Auto Shift: holding a letter types the capital one.
- Key swaps: Caps Lock as Ctrl, Alt in the place of Super and others.
- “Reset All to Default” resets the settings, not the keys nor the macros. “Undo” brings back the ones that were there.

## Testing the keys

The “Test” page shows which keys the keyboard notices: each one lights up when pressed and stays marked. Click “Start the Test” and hold the highlighted keys until the bar fills. The keyboard only tells what is pressed while it is unlocked, so that no program can spy on what you type; when you finish, change pages or close the window, it is locked again.

## Saving and restoring the configuration

- The first time it sees a keyboard, Glove keeps a copy of its configuration in ~/.local/share/glove/keyboards.
- Changes are already written to the keyboard: there is no need to save for them to apply.
- “Save a Copy…” keeps on the computer a .glovekbd file with the configuration as it is now. It changes nothing in the keyboard.
- “Restore a Copy…” opens a file and highlights in the drawing the keys that change, in each layer. Nothing is written before you click “Restore”.
- If the cable comes out halfway, connect it again and choose “Continue” or “Go back to how it was”.

## Writing firmware (advanced)

The firmware is the program that runs inside the keyboard. To change keys, macros, lights and settings, there is no need to replace it. “Write Firmware…”, under “Advanced”, writes a .uf2 file you already have, to keyboards with the RP2040 chip.

It can leave the keyboard not working. Before you start:

- Experimental: writing has not been tested on a real keyboard yet, only on a simulated one.
- Have the original firmware of the keyboard at hand: the present one is not copied.
- Use only a file made for your model. Glove refuses files that are damaged or for another chip, but it cannot always tell whether the file is for your keyboard.
- Connect another keyboard, if you have one. Without one, everything can be done with the mouse.

Glove saves and checks a copy of the configuration, and only allows the writing when you type the name of the keyboard. Then unplug the cable, hold the BOOT button and plug the cable in: the writing starts by itself. Do not unplug the cable until the keyboard comes back.

- For a split keyboard, check “It is split in two halves”: each one is written through its own USB. Never connect or disconnect the cable between the halves with the USB plugged in, because it can burn the keyboard.
- Each half keeps its own configuration. To restore, use the USB in the usual half.

## If the keyboard does not come back

- Unplug the cable and plug it in again while holding the BOOT button. This mode is in the chip itself: a wrong firmware does not erase it.
- In Preferences, “Custom Keyboards” appears even if the keyboard has no name. Click “Write Firmware…” and choose the original file.
- If the keyboard was already in writing mode before, unplug it and plug it in again when Glove asks.
- With the keyboard working, use “Restore Copy…” with the latest “before-firmware” file.
