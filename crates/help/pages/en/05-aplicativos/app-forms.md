# Glove Forms

Glove Forms draws the screens of Glove apps. Each screen is a .gform file: an XML with the parts of the screen (tela, grade, campo, botao…), which the app loads and uses by the id of each part. Glove Forms changes the file in place, without rewriting it: the comments, the order and the indentation stay as they were.

## Open

- Click Glove Forms in All Apps, or search for “Glove Forms”. A .gform file opened in Files opens in it.
- From the terminal: gforms opens a new screen; gforms screen.gform opens the file.
- In Glove Code, with a .gform open, the Open in Glove Forms button (above the screen, beside the XML) saves the file and opens it here.

## The window

- On the left, the palette with the parts, in groups: Containers (Column, Row, Grid, Panel, Scroll, Tabs), Text, Input and Others.
- In the middle, the screen as the app will have it, inside a window with its title.
- On the right, the inspector: the attributes of the selected part (or of the screen, with no selection), with the line of the file it is on.

## Build the screen

- Click a part of the palette to put it inside the selected container, or right after the selected part. With no selection, it goes to the end of the screen.
- Drag a part of the palette onto the screen: the blue line shows where it will go. In a Row or Grid, the place is by left and right; in a Column, by above and below.
- Click a part of the screen to select it; drag it to move it to another place or another container.
- Pull the blue handle on the right of the selection to change the width.
- An empty container shows dashed, with its name, to give a place to drop.

## The inspector

- Each field is an attribute. Changing a field changes only that attribute in the file; leaving it empty removes the attribute.
- id is the name the app finds the part by; dica is the text that shows with the pointer resting on it; visivel and ativo take sim and não.
- Delete (or the Delete key) removes the selected part, with what is inside it.

## Try

- Design and Try, on the top right: in Try, the screen works as in the app (the fields take text, the boxes check), and nothing changes in the file.

## File and undo

- Ctrl+S saves; Ctrl+Shift+S saves with another name; Ctrl+O opens another screen; Ctrl+N starts a new screen. The window title shows ● when there is something to save.
- Ctrl+Z undoes and Ctrl+Shift+Z redoes the changes to the screen (with the cursor out of the inspector fields; a click on the screen takes it out).
- Open in Glove Code opens the same file in the editor. What is saved there shows here at once; if there are unsaved changes here, a notice offers Reload.
- An XML with an error shows the line and the column of the error and the Open in Glove Code button.

## An app with a screen

- In Glove Code, File ▸ New Project ▸ Rust ▸ Glove Forms creates a project with the screen in screens/main.gform and the code that loads it. For another screen in the same project, use File ▸ New Screen….

## Limits

- The position of each part comes from its container (column, row, grid): there is no free position, no guides, no selecting several parts at once.
- Styles (.gcss) and backends in other languages do not exist yet.
