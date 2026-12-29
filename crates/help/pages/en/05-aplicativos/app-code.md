# Glove Code

Glove Code is the code editor of Glove, made for programming: a project folder with the file tree, tabs, colors for the languages, several cursors, find in the file and in the project, a command palette and a terminal in the window itself. The shortcuts are the ones of VS Code, and the settings and the shortcuts use the files of Zed.

## Opening

- Click Glove Code in All Apps, or look for “Glove Code” in Search.
- From the terminal, like the code of VS Code: gcode opens the window; gcode . opens the folder you are in; gcode folder file opens the folder as the project and the file in a tab.
- gcode file:42 opens the file at line 42; gcode file:42:7 at line 42, column 7.
- With a Glove Code already open, the command sends the request to the window of the project (and brings it to the front) and ends at once. A folder that is in no window opens in another one; -a (--add) adds the folder as one more project of the open window; -r (--reuse-window) uses the open window anyway, and -n (--new-window) always opens another.

## Windows and projects

- Arquivo ▸ Nova Janela (Ctrl+Shift+N) opens another Glove Code window, empty; in the Dock, Abrir Outra Instância (or Ctrl+click on the icon) does the same. Each window has its own projects, tabs and servers.
- A window can have several projects, as in Eclipse: Arquivo ▸ Adicionar Pasta ao Projeto… adds one more. The tree shows one row per project (in bold), which opens and closes; the project of the active file is the current one (the colored mark), the one of the Java panel, of Run and of the search. Ctrl+P finds the files of all of them.
- The right button on a project (or on its name at the top, with only one) brings Novo Arquivo, Nova Pasta, Nova Tela, Novo Arquivo Java, Executar, Testar, Abrir no Terminal, Mostrar no Arquivos, Copiar o Caminho, Atualizar, Recolher Tudo, Adicionar Pasta ao Projeto, Mover para Outra Janela (takes the project out of this window and opens another one with just it and its files) and Fechar Projeto.
- Arquivo ▸ Fechar Projeto takes the current project out of the window (saves its files and stops its servers). Arquivo ▸ Abrir Recente… (Ctrl+R) lists the projects of before; a window with no project shows the recent ones in the sidebar. Abrir Pasta… in a window that already has a project opens the folder in another window.
- gcode -w file waits for the tab of the file to close before ending (for git commit: git config --global core.editor "gcode -w").
- gcode -d a b opens both files; echo text … followed by gcode - opens the standard input in a tab.
- gcode --help shows every option; gcode --version, the version.
- Code files (Java, JavaScript, TypeScript, CSS, HTML, JSON, XML, YAML, Python, Rust and others) open in Glove Code with a double click in Files, except the types you already chose another app for.

## The window

- On the left, the sidebar with the tabs ARQUIVOS (the tree of the folder, Ctrl+Shift+E), BUSCAR (the project search, Ctrl+Shift+F) and, in a Java project, JAVA (Ctrl+Shift+J). Esc in the search goes back to the editor and, with nothing searched, to the files. Ctrl+B shows or hides the sidebar, which slides from the edge (the terminal, with Ctrl+`, slides up and down the same way); drag its edge to change its width.
- In the middle, the tabs and the editor. The active tab has a line in the system color; a ● in place of the × marks a file with changes not saved. The × shows on the active tab and under the mouse; the middle button also closes; with many tabs, the mouse wheel scrolls the strip; a double click on the empty part opens a new file.
- The small windows over the editor (the language choice, Go to File, the palette, the completion list, the documentation) close with a click outside them, and the click counts where it fell.
- At the bottom, the status bar: the line and column of the cursor (or the number of cursors), the indentation (Espaços: 4 or Tabulação), the encoding, the line ending (LF or CRLF) and the language. A click on the line and column opens Go to Line; on the indentation it switches spaces and tabs; on the line ending it switches LF and CRLF; on the language it picks another.
- Opened again with no folder and no file, Glove Code comes back to the folder and the files of the last time (Preferences ▸ Arquivos ▸ Ao abrir).

## The file tree

- A click opens the file, or opens and closes the folder. Generated folders (.git, node_modules, target, .gradle) are left out; the list is in Preferences ▸ Arquivos ▸ Esconder na árvore.
- The right button brings Novo Arquivo…, Nova Pasta…, Renomear…, Mover para a Lixeira, Copiar o Caminho, Copiar o Caminho Relativo, Mostrar no Arquivos and Abrir no Terminal. The name is typed in the tree itself; Enter confirms and Esc gives up.
- Nova Tela… (New Screen, also in the File menu) shows in the projects with Glove Forms screens: type the name, such as “Options Screen”, and options_screen.gform is born with the base structure and opens in the design.
- The tree follows the disk: a file created, deleted or renamed by another program shows at once.

## Editing

- The editing shortcuts are the ones of VS Code: Ctrl+Z undoes, Ctrl+Shift+Z or Ctrl+Y redoes; Ctrl+X, Ctrl+C and Ctrl+V with nothing selected cut, copy and paste the whole line.
- Several cursors: Alt+click adds one; Ctrl+Alt+↑ and Ctrl+Alt+↓ add one on the line above or below; Ctrl+D selects the next occurrence of the word (one more cursor); Ctrl+Shift+L puts a cursor on every occurrence. Shift+Alt+drag selects a column. Esc goes back to a single cursor.
- A double click selects the word; a triple click, the line; Ctrl+L selects the line (again, the next one).
- Ctrl+/ comments or uncomments the lines; Alt+↑ and Alt+↓ move the lines; Shift+Alt+↑ and Shift+Alt+↓ copy the lines up or down; Ctrl+Shift+K deletes the lines; Ctrl+Enter and Ctrl+Shift+Enter open a line below or above; Ctrl+] and Ctrl+[ indent and outdent; Tab and Shift+Tab too, with lines selected.
- Enter keeps the indentation of the line, and one level more after {, ( or [. Backspace in the indentation deletes a whole level.
- Pairs: opening (, [, {, quotes or a backtick closes it by itself; typing the closing one that is already ahead goes over it; with text selected, the pair wraps the text; Backspace in an empty pair deletes both. Quotes right after a letter do not close (it is an apostrophe). use_autoclose in settings.json turns it off.
- Tab Out: with the cursor right before ), ], }, >, quotes, a backtick or ;, Tab jumps after it (in|) becomes in)|). tab_out in settings.json turns it off.
- The indentation of each file is found when it opens (spaces or tabs, and how many).
- Ctrl+= and Ctrl+- make the font bigger and smaller; Ctrl+0 goes back to the size of the Preferences. The font is chosen in Preferences ▸ Editor ▸ Font, in a window with the installed fonts (the fixed-width ones; Show all brings the others), each with a line of code in it.
- Lines (Edit ▸ Lines): Join Lines, Sort (A–Z and Z–A), Sort and Remove Duplicates and Trim Trailing Spaces (Ctrl+K Ctrl+X). Edit ▸ Upper and Lower Case changes the selected text. Shift+Alt+A adds or removes a block comment (/* */, <!-- -->).
- Selection: Shift+Alt+→ expands the selection (the word, what is between quotes or brackets, the line, the file) and Shift+Alt+← goes back one step. Ctrl+K Ctrl+D skips the selected occurrence and moves to the next; Ctrl+U undoes the last cursor move.
- Pasting several lines moves the block to the cursor's indent, keeping its shape (auto_indent_on_paste in settings.json turns it off).
- Two-key shortcuts (Ctrl+K, then another key) show in the status bar that they are waiting for the second key.

## Writing faster

- Snippets: type a snippet's name (def, fn, for, main, psvm, sout…) and pick it in the list; Tab goes to the next field and Shift+Tab back; Esc ends it. Snippets live in ~/.config/glove/code/snippets, one file per language (python.json), in the VS Code and Zed format; Edit ▸ Configure Snippets… opens the one of the file's language. The Zed and VS Code snippets already on the computer work too.
- Emmet, in HTML, CSS and JSX: ul>li.item*3 and Tab (or picking it in the list) writes the whole list; div#top.box, p{Hello}, a[href=#], lorem10, h$*3 and groups with () work too. In CSS, m10 becomes margin: 10px;.
- Tags: typing the > of a tag closes it (<div> becomes <div>|</div>); typing </ completes the open tag; renaming a tag renames the other end with it. auto_close_tags and linked_edits in settings.json turn these off.
- The project's .editorconfig applies: each file's indent, line ending (LF or CRLF), trailing spaces and final newline.

## Viewing the code

- Folding: the arrow in the gutter, next to the number, folds or unfolds the block (by the indent and, with the language server, also the imports and long comments); clicking the ⋯ unfolds too. Ctrl+Shift+[ folds and Ctrl+Shift+] unfolds; Ctrl+K Ctrl+0 folds everything, Ctrl+K Ctrl+1, 2 and 3 fold a level, Ctrl+K Ctrl+J unfolds everything (View ▸ Fold).
- Alt+Z wraps long lines at the editor's width. The arrows move by screen lines.
- The minimap, on the right, shows the whole file; clicking or dragging on it scrolls the editor.
- Sticky headers: the top of the editor keeps the class, method and block the screen is in; clicking one goes to it.
- Indent guides mark the levels, and the cursor's block guide is stronger. Bracket pairs get a color per level, and the cursor's pair gets a box.
- The path at the top (breadcrumbs) shows the file's folders and the cursor's blocks; clicking a block goes to it.
- Ctrl+K Z enters Zen mode: only the editor, centered on the screen. Esc leaves it.
- Bookmarks: Ctrl+Alt+K marks or unmarks the line (blue in the gutter); Ctrl+Alt+L and Ctrl+Alt+J go to the next and the previous (Go ▸ Bookmarks). Ctrl+Shift+\ goes to the matching bracket.
- View turns the minimap, sticky headers, breadcrumbs and guides on and off; the choice is saved.

## Going to

- Ctrl+P (or Ctrl+E) opens Go to File: type part of the name (the letters in order are enough, like usrctl for UserController.java). With nothing typed, the list starts with the open files.
- Ctrl+Shift+P (or F1) opens the palette with every command and its shortcut. Commands are also found by their English name in Zed (for example, dupl finds Copiar a Linha para Baixo).
- Ctrl+G opens Go to Line: 42, or 42:7 for the column. In the Go to File box, > switches to the commands and : to the line.
- Ctrl+Shift+O (or @ in the box) lists the symbols of the file (classes, methods, fields, functions), each indented; type to filter and Enter goes to it. Ctrl+T (or #) searches the symbols of the whole project by name and opens the file of each. Both come from the language server.
- Alt+← and Alt+→ go back and forward through the places visited.
- Ctrl+Tab and Ctrl+Page Down go to the next tab; Ctrl+Shift+Tab and Ctrl+Page Up, to the previous one.

## Programming with the language server

- For Java, TypeScript, JavaScript, CSS, HTML, JSON, YAML, Python, Bash and others, Glove Code uses the language server (LSP), the same as VS Code: it suggests as you type, marks the errors and knows the whole project.
- The first time a file of the language opens, Glove Code installs the server by itself, in your folder, with no password and no click (the status bar shows the progress); auto_install_language_servers: false in settings.json makes the status bar offer Install the server of… instead. For Java, it is the Eclipse JDT (jdtls), with Lombok and, when the system Java is older than 25, a Java of its own just to run the server (the project keeps using the system JDK). The npm servers (TypeScript, CSS, HTML, JSON, YAML, Pyright, Bash) need Node.js. Rust, Go and C come from the system (rustup, go install, apt).
- After that the server starts by itself when the project opens; what it is doing (Importing Maven project…) shows in the status bar.
- Completion: the list opens as you type (and after a dot). ↑ and ↓ (or Tab and Shift+Tab) choose, Enter accepts, Esc closes (completion_tab: "accept" in settings.json makes Tab accept, as in VS Code); Ctrl+Space opens the list at any time. The item's documentation shows at its side. In Java, accepting a class adds its import at the top of the file, and a method comes in with its arguments, the first one selected.
- The method signature shows above the line when the parentheses open, with the current parameter highlighted (Ctrl+Shift+Space shows it again).
- Errors are underlined in red and warnings in yellow; the status bar counts the file's (a click goes to the next) and shows the one of the cursor line. F8 and Shift+F8 go to the next and the previous; Ctrl+Shift+M (View ▸ Problems) lists those of every file in the sidebar. The worst problem of each line is written at its end, on the right, in its color, without covering the code (Settings ▸ Languages, or "diagnostics": {"inline": {"enabled": false}} in settings.json, turns it off).
- Resting the mouse on a name shows its documentation and type, with the errors at that place. Ctrl+K Ctrl+I shows the same for the name at the cursor (the signature, the type, the Javadoc), and the box stays open until Esc, a click or the cursor moving.
- Lines with problems get a lamp in the gutter, as in Eclipse: red for an error, yellow for a warning, blue for information. The mouse over it shows the messages; a click opens the quick fixes of the line.
- Ctrl+click (or F12, or Go ▸ Go to Definition) opens the definition; with Ctrl held, the name under the mouse gets a blue background and an underline and the pointer becomes the hand. A class of a library opens in a read-only tab, with the code the server shows. Shift+F12 lists the references in the sidebar; Ctrl+F12 goes to the implementations. In Glove F12 opens the Dashboard; use Ctrl+click or the Go menu.
- At the end of a declaration line the server's counts show in grey (3 references, 1 implementation; in Rust, Run and Debug): a click opens the list in the sidebar. code_lens: false in settings.json turns them off.
- The server also gives the color of each name (type, field, parameter, method, annotation) over the syntax colors, as in VS Code; semantic_tokens: false in settings.json keeps only the syntax ones.
- Ctrl+. opens the quick fixes of the line: import the missing class, create the method, add the types, and the server's others.
- Shift+Alt+O organizes the imports (removes the unused ones, adds the missing ones, in order). Ctrl+Shift+I (or Shift+Alt+F) formats the file; with Format on save (format_on_save in settings.json) Ctrl+S formats before saving; with Format pasted text (format_on_paste, or editor.formatOnPaste imported from VS Code) the pasted text comes out formatted.
- F2 renames the name under the cursor in the whole project.
- A file can have more than one server: in a project with an ESLint configuration, ESLint goes along with the TypeScript and JavaScript one; in a project that uses Tailwind CSS, the Tailwind one goes along in HTML, CSS and scripts. The errors of all of them show together, the completion list joins the suggestions (the Tailwind classes inside class="", for example) and Ctrl+. joins the fixes (ESLint's with TypeScript's).
- Another program for a server, as in Zed: "lsp": {"rust": {"binary": {"path": "~/bin/rust-analyzer", "arguments": []}}} in settings.json (the name is the one in the File ▸ Language Servers… list).
- File ▸ Language Servers… shows every server (Glove Code's and the extensions'): those running and in which project, what they are doing, the installed ones, the missing ones and those that stopped (a click on the line shows the last lines of the server's log), with Install, Reinstall and Restart.
- Command palette ▸ Restart the Language Server, when the server gets lost. In settings.json, enable_language_server, hover_popover_enabled and show_completions_on_input turn on and off the server, the documentation when the mouse rests and the list as you type.

## Extensions

- File ▸ Extensions… (Ctrl+Shift+X) opens the store in its own window: the Zed extensions, the same as in its store. Type and press Enter to search; Install, Update and Remove work without blocking the editor. Installed lists yours.
- An extension can bring a new language (colors from its grammar, comments, file extensions), the language server (installed on its own when a file opens, like the others), themes and snippets. A language Glove Code already knows gets its colors from the extension's grammar, more precise.
- File ▸ Color Theme… (Ctrl+K Ctrl+T) picks between the Glove theme and the extensions' themes (and those in ~/.config/zed/themes). A dark theme is used in dark mode and a light one in light mode; picking one of the other mode switches the mode. In settings.json it is as in Zed: "theme": { "mode": "system", "light": "…", "dark": "…" }.
- The files in the tree, the search and the recent projects have the icon of their kind (Java, Rust, Python, Markdown, the Maven pom.xml, package.json, pictures…), with the Glove folders; the pictures are the Material Icon Theme's and come with Glove Code.
- The icon themes of the extensions (Material Icon Theme, for example) change the icons of the tree, the search and the recent projects: Settings ▸ Look ▸ Icon theme, or "icon_theme" in settings.json.
- The TypeScript and JavaScript server uses the project's TypeScript (node_modules) and, without it, the one installed by Glove Code; TypeScript 7 runs as the server itself (tsc --lsp), faster.
- Extensions with Zed's 0.6 or 0.7 interface work, and those with no code (only languages, themes, snippets); the others show as Incompatible.
- Extensions installed in Zed itself work here too, read only (update and remove them in Zed). Glove Code's own live in ~/.local/share/glove/code/extensions.

## Java in Glove Code

Glove Code does for Java what you expect of Eclipse, IntelliJ and VS Code: the Java server (the same Eclipse JDT as VS Code, with Lombok) completes, points out the errors as you type, organizes the imports, generates and refactors the code; Maven, Gradle, Eclipse and IntelliJ projects open without conversion; the tests, Spring Boot and the dependencies are in the Java panel. The server installs from the status bar the first time a .java file opens, with no password.


- File ▸ New Project… (or the New Project… button when no folder is open) opens the projects window, like the one of Eclipse: Java Project (src, bin, lib and the .project and .classpath files of Eclipse), Maven Project (pom.xml), Gradle Project (build.gradle) and Spring Boot.
- Type the name of the project and the folder it goes in; the package follows the group and the name (com.example and my-api give com.example.myapi), and you can type it too. The Java version lists the JDKs of the system.
- Spring Boot comes from the Spring Initializr (start.spring.io), the same as in IntelliJ and VS Code: pick Maven or Gradle, the Spring Boot version and the dependencies (the search finds Web, JPA, Security, Lombok and the others). It needs the internet.
- Create opens the project with its main class in a tab; the Java server imports the project by itself (the Maven and Gradle libraries download the first time).
- File ▸ New Java File… (or right-click a folder of src in the tree) creates a class, interface, enum, record, annotation or JUnit test, with the package of the folder; the cursor goes inside the class.
- Run ▸ Run (F5) runs the class with main of the open file, or the one of the project (the Spring Boot one, for example), in the terminal below, with the libraries the Java server knows. Running again stops what is running (Ctrl+C) and starts again in the same terminal.
- Run ▸ Test (Ctrl+Shift+F10) runs the tests with Maven or Gradle (the project's mvnw and gradlew when it has them): those of the open class if it is a test class, otherwise all of them.
- A green ▶ in the gutter, beside main, runs the class; beside a @Test it runs only that test, and the double ▶ on the line of the class runs all its tests.
- Ctrl+click on a line of the terminal that points to the code (the stack of an exception, at com.example.App.main(App.java:6), or an error of javac and Maven) opens the file at that line.
- Alt+Insert (Edit ▸ Generate…) shows only what generates code, on any line of the class; Alt+Enter also opens the light bulb, as in IntelliJ.
- Ctrl+. on the line of the class or of a field brings Generate: Getters and Setters…, Constructors…, toString()…, hashCode() and equals()…, Override/Implement Methods… and Delegate Methods… (the methods of a field that the class passes on to it) open a window with the fields (or the methods) to tick; the generated code comes formatted.
- Ctrl+. with some code selected brings the refactorings: extract to a variable, field, constant or method, surround with try/catch and the others. After an extraction, Rename opens on the new name: type it and press Enter.
- Run ▸ Run Configurations… keeps, per project, the arguments of the program and of the VM, the environment variables, the Spring profiles (dev, local) and the JDK of each configuration; Run uses the chosen one. A project with the .vscode/launch.json of the VS Code comes with its configurations.
- New Java File… also creates the package-info.java of a package and the module-info.java of the project.
- Ctrl+Alt+H (or Shift+Alt+H) shows the call hierarchy of the method at the cursor: its callers and its callees, each level opened with the triangle. Ctrl+Alt+U shows the type hierarchy of the class: the subtypes and the supertypes. A click opens the place.

## Running and testing the other languages

- Run ▸ Run (F5) and Test (Ctrl+Shift+F10) also work outside Java, by the project of the open file: in Rust, cargo run (the binary of src/bin or the example of examples, if the file is one of them) and cargo test; in Go, go run . and go test .; in Python, python3 with the file (the one of the .venv, if the project has one) and pytest; in JavaScript, node, and in TypeScript, npx tsx (the test is npm test, or the project's vitest, jest or node --test); in C and C++, the make of the Makefile, or the cc and c++ that compile the file alone and run it; and shell, PHP, Ruby and Lua scripts with their program.
- In the gutter, the green ▶ sits at the main, at each test and at their group (the mod tests of Rust, the TestSomething class of Python, the describe of JavaScript): the click runs only that one, in the terminal below.
- Run ▸ Task… (Ctrl+Shift+R) lists the tasks of the project: the ones of .zed/tasks.json and .vscode/tasks.json (with their variables, such as ${file}, ${workspaceFolder}, $ZED_FILE and $ZED_WORKTREE_ROOT), the scripts of package.json (by npm, or by the project's pnpm, yarn or bun), the cargo targets and the Makefile ones. Run the Last Task (Ctrl+Alt+R) runs the same one again.
- The PROJECT tab of the sidebar, in a project that is not Java, shows these tasks by where they come from, with the command in grey: the click runs it.

## Refactoring

- F2 on the name of a class also renames its file (the tab follows), and every reference in the project.
- Ctrl+. ▸ Move… on a class opens the window with the packages of the project (those of the main code first, then those of the tests); type the name of a package that does not exist yet and it is created. The package line and the imports of the classes that use it change too. On a method or a static member, Move… takes it to another class.
- Ctrl+. ▸ Change signature, on the name of a method, opens a window with the name, the visibility, the return type, the parameters (add, remove, reorder with ↑ and ↓, change the type and the name) and the exceptions. A new parameter asks for the value the calls pass. Every call in the project changes; ticking Keep the old method leaves the old one calling the new one.
- Ctrl+. ▸ Inline on a variable, a method or a constant puts its value in place of each use; Introduce Parameter turns the selected code into a new parameter of the method, and Rename opens on it.
- The refactorings that change other files save those files.

## Existing projects

- Open the folder of the project: Maven (pom.xml) and Gradle (build.gradle) import by themselves, and so do the Eclipse ones (.project and .classpath, with the .jar files of the lib folder).
- A project of IntelliJ only, with no Maven or Gradle (the .idea folder and the .iml files), opens too: Glove Code reads from the modules the folders of the code and of the tests, the libraries (those of the module and those of the .idea/libraries folder) and the output folder, and passes them to the Java server. When an .iml changes, the server gets the folders again.

## The Java panel

The JAVA tab of the side bar shows in Java projects:

- MAVEN or GRADLE: the phases and tasks used the most (clean, compile, test, package, install, spring-boot:run, bootRun); a click runs it in the terminal below. With Gradle, Read All Tasks lists every task of the project.
- TESTS: the test classes and their tests, colored by the last result (green passed, red failed, grey not run yet). Run All, Rerun Failed, and the ▶ of each class or test (it shows under the mouse). A click on a failed test opens the line of the error; the message shows beside it. The gutter of the editor turns red on the tests that failed too.
- SPRING BOOT: the application, whether it runs and on which port, with Run, Stop, Restart and Open in Browser; the endpoints of the controllers (GET /api/clientes…) and the beans (@Service, @Repository, @Component, @Configuration, @Bean), each one opening its place in the code.
- DEPENDENCIES: the JDK and the libraries of the project (from Maven, Gradle, Eclipse or IntelliJ), with the group and the version. The triangle of a library shows its packages, and that of a package its classes; a click on a class opens its code in a read-only tab (the decompiled one when the library has no sources). Change the pom.xml or the build.gradle and save: the Java server imports again and the list updates.

## Spring Boot properties

- In application.properties and application.yml (and in those of the profiles, such as application-dev.properties) the Glove Code completes the Spring keys (server.port, spring.datasource.url…) with their type, documentation and default value, read from the libraries of the project. After the key come the known values (true and false, the log levels).
- In YAML, the chosen key goes in already nested (spring:, datasource:, url:).
- A key no library knows gets a warning, and a deprecated one says which to use instead. The mouse over a key shows its documentation.

## Claude in Glove Code

- Ctrl+Alt+I (or Ctrl+?) opens the agent panel at the right: a conversation with Claude Code about the open project. It reads the files (with what is not saved yet), changes the code, runs commands and tests, and the panel shows each step: the text, the plan, the tools (a click opens what each one did) and the thinking, closed.
- The first time, Glove Code installs the Claude Code adapter (npm, in your folder, no password); no Node.js? It uses claude itself (claude -p), with fewer features. The login is Claude Code's: run claude in the terminal (Ctrl+J), or write /login in the panel.
- Enter sends; Shift+Enter breaks the line. @ mentions a file or folder of the project, a symbol of the file, the selection, the problems, the terminal or the output of the last test; / shows the Claude Code commands. Pasting a picture (a picture file) sends it along. Stop interrupts the answer.
- At the top, the mode (Manual asks permission for each change; Accept edits; Plan; Auto), the model and the effort; the choice holds for the next conversations. The + starts another conversation, and ≡ shows the earlier ones to go on with.
- Permissions show up in the conversation, with the change or the command, and the buttons Claude Code offers.
- What the agent changes shows up in the editor to review: the lines it took out in red, the ones it put in green, and Accept or Reject on each part. Reject puts back the text from before (and saves, when the change went to the disk). Agent changes, at the bottom of the panel, lists the files with Accept all and Reject all; a click opens the file at its first change. Follow opens in the editor the file the agent works on.
- Ctrl+I asks for a change in the selection (or the line): write what you want and Enter; the change shows up in place, and Enter accepts, Esc discards.
- Claude: Ask About the Selection (Ctrl+Shift+P) takes the selection and its problems to the conversation; Claude: Ask About the Problems and Claude: Ask About the Test Output take the errors of the project and what the last test (or run) showed.
- The agent also asks Glove Code through MCP: the problems of the language servers, the open files, the selection, the symbols, the terminal output, and opening a file at a line.
- Preferences ▸ Claude shows the Claude Code accounts: the main one (the system's, ~/.claude) and the others you add, each with the e-mail, plan and organization of who is logged in. The selected one is the one the panel uses; selecting another (when one runs out of its limit, say) starts the conversation over with it. Sign In… opens the login in the editor's terminal; Sign Out logs out; Add Account… creates a new account (a Claude Code folder of its own, with its login, settings and history) and opens the login. The remembered mode, model and effort are there too, with Back to Claude Code's.
- Another agent that speaks ACP (Agent Client Protocol) comes in through "agent_servers" in settings.json, as in Zed: { "My agent": { "command": "…", "args": [], "env": {} } }.

## Web in Glove Code

- File ▸ New Project… ▸ Web Project creates the project with the official creator, with no questions in the terminal: Next.js, Vite (React, Vue, Svelte, Preact, Solid, Lit or plain JavaScript), Angular, SvelteKit or Nuxt, with TypeScript, Tailwind CSS and ESLint when the creator has them, and the npm, pnpm, yarn or bun that is installed. The creator runs in the terminal below, and the project opens when it ends. The window warns when Node.js is too old for the chosen creator.
- Full stack creates a Spring Boot in backend/ (by the Spring Initializr, with Spring Web) and the front-end in frontend/, already wired: the development server forwards /api to port 8080, Spring allows CORS in the dev profile, and Run all (in PROJECT in the sidebar) opens the back-end and the front-end, each in its own terminal.
- PROJECT, in the sidebar, shows the scripts of the package.json of the project and of each package (npm, yarn and pnpm workspaces, or a frontend/ with its own); a click runs the script in the terminal. When the development server is up, the terminal shows Open localhost:5173 in the browser, while the port answers. Compound tasks live in .glove/code/run.json, and VS Code tasks with dependsOn also run together.
- Ctrl+click on a file:line:column in the terminal (from tsc, Vite, Next, ESLint) opens the file at that place.
- Vue, Svelte and Angular have their servers, installed by themselves; the Vue one works together with the TypeScript one, and template errors show up. Tailwind CSS (also version 4, with @import "tailwindcss") completes classes in .vue and .svelte too.
- On save: with "code_actions_on_format": { "source.fixAll.eslint": true } in settings.json (or VS Code's editor.codeActionsOnSave), ESLint fixes what it can first; and in a project with Prettier (its configuration, or it in package.json), the project's own Prettier formats instead of the server, also with Ctrl+Shift+I.
- package.json, tsconfig.json, .eslintrc, .prettierrc, angular.json and other configuration files complete keys and show errors by the schema of each one.
- Renaming a file in the tree fixes the imports of the other files (left unsaved).
- CSS colors (and Tailwind classes) have a swatch in the gutter; a click opens the Colors panel, and the chosen color is written the way the file already wrote it (#hex, rgb()…).
- Ctrl+Shift+V opens the Markdown preview beside it, following the typing (links open, the project's images show), and also that of an SVG. Pictures (PNG, JPEG, WebP, GIF) open in a tab that shows the picture and its size. .env files have their own colors.

## Find and replace

- Ctrl+F opens the find bar of the file, at the top right, with the selected word already in it. The places found are marked in the text and the bar shows “3 de 12”. Enter goes to the next and Shift+Enter to the previous; F3 and Shift+F3 too, with the bar closed.
- Aa matches case (Alt+C), W finds whole words (Alt+W) and .* uses a regular expression (Alt+R), with $1 in the replacement.
- Ctrl+H also shows the replace field: Substituir replaces the selected place and goes to the next; Tudo (Ctrl+Alt+Enter) replaces all of them at once, undone with one Ctrl+Z.
- Ctrl+Shift+F opens BUSCAR in the sidebar: type and press Enter to find in every file of the project, grouped by file; a click opens the file at the place. Trocar replaces in every file (open files with changes not saved are left out).

## Terminal

- Ctrl+` (or Ctrl+' and Ctrl+J) opens the terminal below the editor, with the shell in the folder of the project. Again, with the terminal in use, it hides the panel.
- The keyboard goes to the terminal while it is in use; a click in the editor gives it back to the editor. Ctrl+P, Ctrl+Shift+P, Ctrl+B and Ctrl+` keep working in the terminal.
- The + of the panel (or Ctrl+Shift+`) opens another shell; the × closes the shell; the ˅ hides the panel. Drag the top edge of the panel to change its height.
- The terminal has the colors of the editor theme (its background and text, light or dark), without transparency.

## Saving

- Ctrl+S saves; Ctrl+Shift+S saves with another name; Ctrl+Alt+S saves every file. The file keeps the permissions and the links it had, and the line ending (CRLF) it opened with.
- Ctrl+W closes the tab; Ctrl+Shift+T reopens the last closed tab. Closing with changes asks: Não Salvar, Cancelar or Salvar.
- A file changed by another program is reloaded at once when it has no changes here; when it has, Glove Code asks whether to keep yours or reload from the disk.
- Saving by itself is in Preferences ▸ Arquivos: after a pause or when switching tabs.

## Shortcuts

The default shortcuts, as in VS Code. Settings ▸ Shortcuts (Ctrl+,) lists every command, with its shortcuts now and whether you changed it, with nothing cut. A click on a command opens its window: Change… records the new keys (one, or two in a row, like Ctrl+K Ctrl+D), Restore Default goes back to the factory one and Clear leaves the command with no shortcut.

- File: Ctrl+N New File · Ctrl+O Open File… · Ctrl+R Open Recent… · Ctrl+Shift+N New Window · Ctrl+S Save · Ctrl+Shift+S Save As… · Ctrl+Alt+S Save All · Ctrl+W or Ctrl+F4 Close Tab · Ctrl+Shift+T Reopen Closed Tab
- Window: Ctrl+Q Quit Glove Code · Ctrl+Shift+P or F1 Show All Commands · Ctrl+, Preferences · Ctrl+Shift+X Extensions · Ctrl+K Ctrl+T Color Theme…
- Go: Ctrl+P or Ctrl+E Go to File… · Ctrl+G Go to Line… · Ctrl+Shift+O Go to Symbol in File… · Ctrl+T Go to Symbol in Project… · Alt+Left Back · Alt+Right Forward · Ctrl+Tab or Ctrl+PageDown Go to Next Tab · Ctrl+Shift+Tab or Ctrl+PageUp Go to Previous Tab · Ctrl+Shift+\ Go to Matching Bracket · Ctrl+Alt+K Toggle on the Line · Ctrl+Alt+L Go to Next · Ctrl+Alt+J Go to Previous
- Find: Ctrl+F Search · Ctrl+H Replace · F3 Next · Shift+F3 Previous · Ctrl+Shift+F Find in Project
- View: Ctrl+Shift+E Files · Ctrl+Shift+J Java · Ctrl+B Show or Hide the Sidebar · Ctrl+` or Ctrl+' or Ctrl+J Terminal · Ctrl+Shift+` New Terminal · Ctrl+= or Ctrl++ Bigger Font · Ctrl+- Smaller Font · Ctrl+0 Normal Font Size · Ctrl+Shift+[ Fold Region · Ctrl+Shift+] Unfold Region · Ctrl+K Ctrl+L Toggle Fold of the Region · Ctrl+K Ctrl+0 Fold All · Ctrl+K Ctrl+1 Fold Level 1 · Ctrl+K Ctrl+2 Fold Level 2 · Ctrl+K Ctrl+3 Fold Level 3 · Ctrl+K Ctrl+J Unfold All · Alt+Z Toggle Soft Wrap · Ctrl+K Z Zen Mode
- Edit: Ctrl+/ Toggle Line Comment · Shift+Alt+Down Copy Line Down · Shift+Alt+Up Copy Line Up · Alt+Down Move Line Down · Alt+Up Move Line Up · Ctrl+Shift+K Delete Line · Ctrl+Enter New Line Below · Ctrl+Shift+Enter New Line Above · Ctrl+] Indent · Ctrl+[ Outdent · Ctrl+D Add Cursor to Next Occurrence · Ctrl+Shift+L Cursors on All Occurrences · Ctrl+K Ctrl+D Skip to Next Occurrence · Alt+Shift+Right Expand Selection · Alt+Shift+Left Shrink Selection · Ctrl+U Undo the Last Cursor Move · Alt+Shift+A Block Comment · Ctrl+K Ctrl+X Trim Trailing Whitespace
- Language: Ctrl+K Ctrl+F Format Selection · Ctrl+Space Suggest (Code Completion) · Ctrl+Shift+Space Show Signature · Ctrl+K Ctrl+I Show Documentation · F12 Go to Definition · Ctrl+F12 Go to Implementations · Shift+F12 or Alt+Shift+F12 Find All References · Ctrl+Alt+H or Shift+Alt+H Call Hierarchy · Ctrl+Alt+U Type Hierarchy · Ctrl+. or Alt+Enter Quick Fix and Actions (the light bulb)… · Alt+Insert Generate… · Alt+Shift+O Organize Imports · Ctrl+Shift+I or Alt+Shift+F Format Document · F2 Rename Symbol · F8 Go to Next Problem · Shift+F8 Go to Previous Problem · Ctrl+Shift+M Problems
- Run and Java: F5 or Ctrl+F5 Run · Ctrl+Shift+R Task… · Ctrl+Alt+R Run the Last Task · Ctrl+Shift+F10 Test
- Claude: Ctrl+Alt+I or Ctrl+Shift+? Show the Agent Panel · Ctrl+I Ask for a Change in the Selection

## Settings

- Ctrl+, (or Arquivo ▸ Preferências…) opens the Settings in a window of their own, with the sections Editor, Edição, Completar, Linguagens, Aparência, Arquivos, Terminal, Atalhos and Importar. Each change counts at once.
- The search at the top finds an option by its name or by its key in settings.json (minimap, tab_size), in all the sections; the number next to each section says how many were found there.
- Editor: the font (in a window with the installed fonts), the size, the line height, the indentation, wrapping long lines, the rulers, the line numbers, the indent guides, the minimap, the sticky header, the fold arrows, colored brackets and the path above the editor.
- Edição and Completar: closing brackets and quotes, Tab Out, Emmet, the HTML tags, the completion list while typing, Tab in the list, the words and the snippets.
- Linguagens: the language servers, installing by themselves, the documentation under the mouse, code lens and the colors of the server. In Por linguagem, each language can have its own indentation, spaces or tabs, format on save, line wrapping and rulers; what stays "Como o geral" follows the other sections. In settings.json it is as in Zed: "languages": { "Python": { "tab_size": 4 } }.
- Aparência: the theme (the one of Glove, light or dark) and the color theme of each mode.
- Arquivos: saving by itself, the line break at the end and the spaces at the end of the lines on save, format on save, reopening the last session and what the tree hides.
- Atalhos: every command with its shortcuts, searchable by name or by shortcut. Mudar records the next keys pressed (Esc gives up); if the shortcut belonged to another command, it now belongs to this one. Tirar leaves the command without a shortcut, and Padrão goes back to the default. Everything goes to keymap.json.
- Importar: brings from VS Code or Zed the settings, the options of each language ("[python]" in VS Code) and the shortcuts (VS Code's keybindings.json, for the commands Glove Code has, and Zed's keymap.json); opens settings.json and keymap.json.
- Everything is in ~/.config/glove/code/settings.json, in the format of Zed (the keys Glove Code does not use are kept). The shortcuts are in ~/.config/glove/code/keymap.json, in the format of the keymap.json of Zed: the name of the Zed action or the one of the Glove Code command; an empty action removes the shortcut. Both count as soon as they are saved in Glove Code itself.

## Outside Glove OS

Glove Code has its own repository and package (github.com/fabioaacarneiro/glove-code): on Glove OS it comes with the system and updates with it; on Debian and Ubuntu, the .deb on its page installs the same editor, with the gcode command and the icon in the menu.
