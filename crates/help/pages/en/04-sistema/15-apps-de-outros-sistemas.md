# Apps from other systems
Besides Glove’s apps, you can use programs made for Linux in general: GIMP, LibreOffice, Firefox, KDE and GNOME apps, AppImage programs. Glove takes care to make them look like Glove.
## The Glove look in GTK and Qt apps
- With Preferences ▸ Appearance ▸ “Use the appearance in GTK and Qt apps” checked, GIMP, LibreOffice, Kate and other outside apps take on the look chosen in Appearance: the colors, the buttons, the scroll bars. It comes checked.
- When you change the look or switch from light to dark in Appearance, these apps follow.
- Unchecked, they go back to the theme they had before Glove touched it.
- Apps that ask the system whether the look is light or dark and what the accent color is (the newer GNOME apps, Qt 6 apps, Firefox) get the answer from Glove.
- The mouse pointer is Glove’s in these apps too.
- The apps that draw their own title bar (Firefox, the GNOME apps) show close, minimize and maximize on the left, like Glove’s windows.
- The icons of outside apps are always their own.
## Dialogs, notifications and tray
- When one of these apps asks to open or save a file through the system service, Glove’s Open and Save window appears (see the topic Open and Save).
- Their notifications arrive in the notification center and their background icons in the tray.
## X11 apps
- Older programs, made for the X11 graphics system, open normally.
- Preferences ▸ Default Apps ▸ “Open X11 apps (Xwayland, about 20 MB more)” turns this support on and off. It comes on; turning it off saves memory if you don’t use any. The change takes effect in the next session.
## The mouse in games
- First-person and strategy games can hold the mouse in their window: the pointer hides or does not leave it, and moving the mouse turns the camera. This works for Wayland and X11 games.
- The hold only applies to the window in focus. It lets go when you switch windows (Super+Tab), minimize, open Exposé or the grid, open a Glove menu or lock the screen, and comes back when the game is in focus again.
- Super+Esc frees the mouse at any time, and no app can take that key. To let the game hold it again, click its window.
- The first time an app holds the mouse, a notice in the middle of the screen reminds you of Super+Esc.
## The keyboard in games
- A game can ask for every key, the Glove shortcuts too: Super, Super+Tab, F9 and the others go to it, not to Glove.
- In full screen, it gets them all right away. In a window, an alert asks first; “Allow” holds for that app until you log out, and “Don’t Allow” stops Glove from asking again in this session.
- Even then, some keys always stay with Glove: Super+Esc, Force Quit (its shortcut, Ctrl+Alt+Esc out of the box, and also Ctrl+Alt+Delete), switching consoles (Ctrl+Alt+F1…F12) and the volume and brightness keys.
- Super+Esc gives the shortcuts back to Glove (and frees the mouse, if the game is holding it). To give the keys back to the game, click its window.
- The keys only go to the game while it is in focus; an open Exposé, grid or Glove menu takes them back.
## Keeping the screen on
- An app can ask for the screen to stay on: while it is visible and asking, the screen does not turn off, the screen saver does not start and the computer does not sleep. Playing videos, browsers with a video and games in a long scene do this.
- When the app stops asking (or quits), the idle time starts counting again from zero.
- A minimized app, or one on another desktop, does not keep the screen on.
## The pace of frames
- Glove tells each game and each video the exact time each of its frames reached the screen. With it, the game gets its own pace right (fewer stutters) and the video matches the picture with the sound.
- Games that use Mesa’s vsync (Vulkan and OpenGL on Intel and AMD cards) leave the queue of frames to Glove: hidden or minimized, the window does not freeze the game, which goes on at the screen’s pace.
- An app can also set the time a frame should show, and say whether the window is a game, a video or a photo. The kind is kept in the window for Glove’s next game settings.
## Explicit sync
- With a card that has it (Intel and AMD with Mesa, NVIDIA with driver 555 or newer), the game tells Glove when each frame is ready and Glove tells it when it is done with it. With no guessing waits, frames come out more evenly, mostly in Steam games (Proton) and in Xwayland.
- Without it (NVIDIA with driver 550 or older), everything works as before. To know whether your card has it, run `glove --displays` in Terminal: the “Explicit sync” line says yes or no, and why.
## Fullscreen straight to the screen
- A game or video in fullscreen goes from the app straight to the screen, without Glove putting the frame together: less delay and less work for the card. When the Exposé, the Grid, a menu or a notice opens on top, Glove puts the frame together again by itself.
- On NVIDIA, this only works with explicit sync (driver 555 or newer); before that, Glove always puts the frame together, as before.
## Variable refresh rate
- With a FreeSync or G-Sync Compatible display, the screen can follow the game’s pace instead of a fixed one: no stutters when the game drops below the screen’s rate. Turn it on in Preferences ▸ Displays ▸ “Variable refresh: In fullscreen games and videos”.
- It only applies with a fullscreen game or video in front (an app that says it is a game or video, holds the mouse, gets every key or accepts tearing). On the desktop it stays off, because animations would shake with the rate changing.
- To know whether your display has it, run `glove --displays` in Terminal. Over HDMI, many cards and displays do not; over DisplayPort, almost always.
- A game can ask for tearing in exchange for less delay. Glove keeps the request, but for now shows each frame whole (with vsync).
## AppImage
- An AppImage is a program in a single file. Double-click it in Files or on the desktop: the “Install” window opens with the program’s icon, an arrow and the Applications folder.
- Drag the icon to the folder, or click “Install”: the program is copied to the Applications folder of your account and starts appearing in All Apps and in Quick Search, and it can go to the Dock.
- “Open Without Installing” only runs the program this time. Once installed, the button becomes “Open”.
## Browser
- The Browser icon in the Dock opens Firefox, Glove OS’s default browser, with your usual profile. Jangada, Glove’s browser, comes installed alongside.
- On computers with less than 1 GB of memory, it opens NetSurf, which is lighter.
- To choose another one: Preferences ▸ Default Apps ▸ “Programs Glove opens:” ▸ “Browser”. “Automatic (by memory)” is the rule above; the list shows the installed browsers.
- The browser that opens links clicked in other apps is the one in the “Browser” row at the top of the same pane.
