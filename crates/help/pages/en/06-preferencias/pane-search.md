# Quick Search

Adjusts Quick Search (Super+Space): what appears in the results, the folders left out, shortcuts to websites, custom commands, the clipboard history, window arranging and text snippets. Open it in Preferences ▸ Quick Search.

Everything here takes effect right away and does not ask for a password.

## Results

Under “Show in results:” check what Quick Search can bring. All the options come on.

- “Applications”: the installed apps.
- “Preferences”: the panes of Preferences.
- “Folders and files”: your folders and files.
- “Sums and unit conversions”: the result of a sum or conversion typed in the search line.
- “System actions (lock, sleep, volume, Trash…)”: actions found by name.

Under “Privacy: search doesn’t look in these folders.” is the list of folders the search ignores. It comes empty.

- “Add”: write the folder path in the field (e.g.: ~/Private) and click to put it in the list.
- “Remove”: takes the chosen folder out of the list.

## Quicklinks

A quicklink is a name that opens an address. Type the quicklink name in Quick Search to open the address. With {texto} in the address, whatever comes after the name goes in its place: with a “wiki” quicklink for a Wikipedia address ending in {texto}, typing “wiki tiger” opens the page about the tiger.

- “Name”: the word you will type in the search.
- “Address”: the address the quicklink opens.
- “Add” saves the quicklink. It is only available with the name and address filled in. A name that already exists replaces the old quicklink.
- “Remove” deletes the quicklink chosen in the list.

## Commands

A custom command is a name that runs a command line. Type the name of the command in Quick Search to run it. With {texto} in the line, what comes after the name goes in its place. The command runs as you, never as administrator.

- “Name”: the word you will type in the search.
- “Command line”: what will be run.
- “Add” saves the command. A name that already exists replaces the old command.
- “Remove” deletes the command chosen in the list.

## Clipboard

Adjusts the history of what you copy (Shift+Super+V).

- “Keep the history”: “This session only”, “1 day”, “1 week”, “1 month”, “3 months” or “Forever”. It comes at “This session only”: the history disappears when you end the session.

Other than “This session only”, what you copy is kept on disk, in a folder only you can read. Passwords copied from password managers never enter the history.

Under “Privacy: what is copied in these applications stays out of the history.” is the list of excluded apps. It comes empty.

- “Add”: write the application name, or part of it (e.g.: keepass), and click to put it in the list.
- “Remove”: takes the chosen app out of the list.

## Windows

The commands to arrange the window in use (Left Half, First Third, Maximize…) are in Quick Search; the shortcuts are in Preferences ▸ Keyboard ▸ Keyboard Shortcuts. By default, Super+← and Super+→ move the window to the left half and the right half.

- “Gap between windows”: the space left between the arranged windows and up to the edges of the usable area, from 0 to 64 pt, in steps of 2. It comes at 0 pt.
- “Repeating Left or Right Half cycles through half, one third and two thirds”: asking for the same half again changes the window width to one third and then to two thirds. It comes off.

## Snippets

A snippet is ready-made text that you paste through Quick Search, in “Search Snippets”. The list shows the saved snippets, with the keyword next to the name. Click one to bring it into the fields and change it.

- “Name”: the name of the snippet.
- “Keyword”: a short word to find the snippet. It is optional.
- “Text”: the text that will be pasted. It can have several lines.
- “Save” saves the snippet. It is only available with the name and text filled in. With a snippet chosen in the list, it saves the changes to it; a name that already exists replaces the old snippet.
- “New” clears the fields to write another snippet.
- “Remove” deletes the snippet chosen in the list.

In the text, {data}, {hora} and {area} become the date, the time and whatever is copied at the moment of pasting.

The shortcut for “Search Snippets” comes with no key; set one in Preferences ▸ Keyboard ▸ Keyboard Shortcuts.
