# Pages of Glove Help

Every feature, setting and shortcut of Glove has a page here. A version that adds or changes
one updates its page in the same delivery, in Portuguese (`pt/`) and in English (`en/`).

## Layout

    pages/<lang>/<NN-section>/_section.md   one line: "# Name of the section"
    pages/<lang>/<NN-section>/<NN-slug>.md  one page

The numbers give the order in the list. `en/` mirrors `pt/` file by file (same paths); a
page missing in `en/` is shown in Portuguese. The app embeds the pages when it is built
(`build.rs`): adding a file is all it takes.

Fixed names, checked by the tests of `glove-help`:

- an app of Glove: `app-<crate>.md` (the folder name in `crates/`, e.g. `app-files.md`);
- a pane of Preferences: `pane-<id>.md` (the `id` of its `PaneInfo`, e.g. `pane-dock.md`).

## Format of a page

    # Title of the page
    A paragraph: one line of text, as long as needed.
    ## A subtitle
    - An item of a list (one line).
    Another paragraph.

Only these four kinds of line exist (title, subtitle, item, paragraph) plus blank lines,
which are ignored. No bold, links, tables, numbered lists or nested items.

The line `{{shortcuts}}` alone is replaced by the list of every shortcut with its key at
the moment (read from the user's configuration).

## Writing

- For someone who has never used the feature: what it is for, how to open it, how to use
  it, its shortcuts, where its settings are and how to change them.
- Names exactly as they appear on the screen; paths with ▸ (Preferências ▸ Teclado ▸ Atalhos
  de Teclado); keys as Super+espaço, Ctrl+K, Shift+Super+V; quotes as “ ”.
- Only what the code does today. Nothing planned, nothing guessed.
