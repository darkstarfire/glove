# Dictionary

Dictionary looks up words in the dictionaries installed on the computer. It reads free dictionaries in the StarDict and DICT formats and works without the internet.

## Open

- Open Dictionary from the Applications folder in Files or from Quick Search (Super+Space).

## Use

- Type the word in the Look up a word field. The entries that start with what you typed appear on the left (the exact word first) and the definition of the chosen one, on the right. Accents and capital letters do not need to be exact.
- Click another entry in the list to see its definition.
- With more than one dictionary installed, the buttons at the top choose which one to search in; All searches in all of them.
- The arrows in the bar (or Ctrl+[ and Ctrl+]) go back and forward through the entries you have already seen.
- The − and + buttons (or Ctrl+- and Ctrl++) make the letters of the definition smaller and bigger.
- Ctrl+F takes the cursor to the search field.

## Install dictionaries

- Through the system: install a dictionary package, for example with the command sudo apt install dict-freedict-por-eng in the Terminal, and then use File ▸ Reload Dictionaries.
- From a file: File ▸ Add Dictionary… and choose the .ifo (StarDict) or .index (DICT) file. The dictionary is copied to ~/.local/share/glove/dictionaries.
- Dictionary also reads the ones in ~/.stardict/dic, /usr/share/stardict/dic and /usr/share/dictd.

## Shortcuts

- Ctrl+[ or Alt+←: Back.
- Ctrl+] or Alt+→: Forward.
- Ctrl++: Bigger Font. Ctrl+-: Smaller Font.
- Ctrl+F: go to the search field.
- Ctrl+W: Close.

## Limits

- With no dictionary installed, the window shows “No dictionary installed.” and how to install one.
- The list shows up to 300 entries per search; type more letters to narrow it down.
