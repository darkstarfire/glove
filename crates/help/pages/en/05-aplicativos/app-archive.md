# Archive Manager

Archive Manager packs items into a .zip file and expands compressed files. It has no window of its own to open: it appears by itself, as a small progress window, when you compress or expand something in Files.

## Compress

- In Files, choose one or more items and use File ▸ Compress (or the right-click menu).
- With one item, the file created has its name followed by .zip (the folder Photos becomes Photos.zip). With several items, the name is Archive.zip.
- The .zip stays in the same folder as the items. If a file with that name already exists, the new one gets a number: Photos 2.zip.

## Expand

- In Files, double-click the compressed file.
- Accepted types: .zip, .tar, .tar.gz, .tgz, .tar.xz, .txz, .tar.bz2, .tbz2, .tar.zst, .tzst, .gz, .xz, .bz2 and .zst.
- The content appears next to the file. If there is only one item inside, that item goes straight into the folder; if there are several, they go together into a folder named after the file.
- Nothing is replaced: when the name already exists, the expanded item gets a number (photo 2.png).

## The progress window

- The window shows what is being compressed or expanded, the progress bar and how many items are done.
- The Stop button interrupts the work without leaving leftovers: the half-made file is deleted.
- When it finishes, the window closes by itself. If something goes wrong, a notice says why.

## Limits

- It only creates .zip files.
- It only expands the types in the list above; others, such as .rar and .7z, are not supported.
