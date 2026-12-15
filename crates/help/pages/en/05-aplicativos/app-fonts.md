# Font Viewer

Font Viewer shows the installed fonts, installs new fonts in your home folder and disables the families you do not want to see in apps, without deleting anything.

## Open

- Open Font Viewer from the Applications folder in Files or from Quick Search (Super+Space).
- Double-clicking a font file (.ttf or .otf) in Files opens Font Viewer asking whether you want to install the font.

## See the fonts

- On the left are the collections: All Fonts, User (the ones you installed), Computer (the system’s) and Disabled.
- In the middle are the families of the collection; on the right, the sample of the chosen family in each style.
- At the top, choose what the sample shows: Sample (a sentence), Repertoire (letters, numbers and signs) or Custom (the text you type).
- The Size control changes the size of the sample, from 9 to 72 pt.
- The Search fonts field filters the families by name.

## Install

- File ▸ Add Fonts… (Ctrl+O), or the Add… button, and choose a .ttf, .otf or .ttc file.
- The font is copied to ~/.local/share/fonts and appears in the User collection. Apps start seeing it when they are reopened.

## Disable and enable

- Choose the family and click Disable (or Edit ▸ Disable/Enable Family, Ctrl+Shift+D). It stops appearing in apps, but the file stays where it is.
- To go back, open the Disabled collection, choose the family and click Enable.
- Open apps only change when they are reopened.
- File ▸ Reload reads the list of fonts again.

## Shortcuts

- Ctrl+O: Add Fonts…
- Ctrl+Shift+D: Disable/Enable Family.
- Ctrl+W: Close.

## Where things are

- The fonts you installed: ~/.local/share/fonts.
- The list of disabled families: ~/.config/fontconfig/conf.d/50-glove-disabled.conf. Deleting that file enables them all again.

## Limits

- Font Viewer does not delete fonts or install fonts for all users of the computer.
