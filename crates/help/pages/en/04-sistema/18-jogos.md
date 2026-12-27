# Games
Glove OS runs Linux games and, through Steam with Proton, most Windows games. Glove takes care of the mouse, the keyboard, the pace of frames and the screen while you play.
## Steam and Proton
- Steam, GameMode and MangoHud do not come preinstalled: only who plays installs them. They are on the Games screen of the first-use assistant and, later, in Preferences ▸ Games ▸ Install Game Apps…. Check what you want and click Install (it asks for the administrator password).
- Steam turns on the system’s 32-bit packages and installs the ones it and older games use; with the NVIDIA driver, its 32-bit part comes along.
- Then open Steam from Quick Search (Super+space) or All Apps: the first time, it downloads the rest of itself (about 300 MB) and asks you to sign in.
- For Windows games: in Steam, Settings ▸ Compatibility ▸ “Enable Steam Play for all other titles”. Each game can choose its Proton version in Properties ▸ Compatibility.
- MangoHud (if installed) shows the pace of frames over the game: in the game’s Properties, under Launch Options, write mangohud %command%. In Terminal, mangohud vkcube shows the same on a test cube.
## Game mode
- With a fullscreen game in front, Glove enters game mode: no Glove animations, and notifications go straight to the center, with no bubbles over the game (urgent ones show). When you leave the game, a notice says how many arrived.
- In game mode, the screen edges belong to the game: touching the top does not show the menu bar or the Dock, and hot corners do nothing (Alt+Tab or the Super key leave the game). A new window from another program (Steam, a notice) opens behind the game, without taking the keyboard and the mouse from it; the game's own windows open in front.
- In game mode, the arrow hides when you enter the game and shows only when you move the mouse; after 3 seconds still, it hides again (clicking or scrolling does not bring it back). The arrow is the game's own: Glove does not put its own in its place, nor the waiting one while the game loads.
- Windows hidden behind the game draw at most once a second (a video or an animated page behind the game does not use the graphics card). When you leave the game, they go back to their normal pace at once.
- When game mode ends, Glove keeps a summary of the game in System Information ▸ Games: the time played, the average frames per second and the 1% low (the slowest frames), the hitches (frames that took more than twice the usual time), how many frames went straight from the game to the screen, without Glove composing, how long Glove spent on each frame and whether the processor ran at full speed. Games under 20 seconds leave no summary. The same summary goes to the session log.
- With GameMode installed, Glove calls it for the game: the processor runs at full speed while the game is in front, and goes back to normal when you leave it.
- A Steam game (the native Linux ones too, like Counter-Strike 2, and those started by Heroic and Lutris through umu), a Windows program (through Proton or Wine) and a window that says it is a game, holds the mouse, gets every key or accepts tearing count as games. While the same window stays in front in fullscreen, the mode does not leave when the game lets the mouse go (in its menus, for example). Opening the Exposé, the Grid or a Glove menu leaves game mode; going back to the game enters it again.
- A Windows game that opens in a window the size of the whole monitor (the old full screen of Unreal 3 games, like BioShock Infinite) goes into real full screen, without the menu bar and without spilling past the screen. If a game opens black and minimizes itself, pick windowed full screen (borderless) in its video options instead of exclusive full screen.
## NVIDIA cards
- The NVIDIA driver comes through Welcome (Drivers, codecs and tools ▸ “NVIDIA graphics driver”). With Steam chosen too, the 32-bit part of the driver that Steam needs comes along; if the driver was already installed, it comes when you install Steam.
- The newest NVIDIA driver, from NVIDIA's own repository, is in System Information ▸ Graphics (the 580 series for GeForce GTX 900 and 1000, the newest one for RTX). It brings explicit sync; see System Information.
- With driver 550 or older, explicit sync and fullscreen straight to the screen stay off, and Glove puts each frame together, as always. From 555 on, both turn on by themselves.
## The mouse in games
- First-person and strategy games can hold the mouse in their window: the pointer hides or does not leave it, and moving the mouse turns the camera. This works for Wayland and X11 games.
- The hold only applies to the window in focus. It lets go when you switch windows (Super+Tab), minimize, open Exposé or the grid, open a Glove menu or lock the screen, and comes back when the game is in focus again.
- Super+Esc frees the mouse at any time, and no app can take that key. To let the game hold it again, click its window.
- The first time an app holds the mouse, a notice in the middle of the screen reminds you of Super+Esc.
- With the mouse held, Glove's arrow does not show, even if the game leaves the system cursor on: it would stand still in the middle of the game.

## The resolution in games
- With the screen scaled (1.5× on a 4K screen, for example), Wine and Proton games and the other X11 apps see the monitor at its true resolution (3840 × 2160), not the one reduced by the scale (2560 × 1440). The game then offers the monitor's real resolution.
- Steam follows the screen's scale, and so does the cursor of X11 apps.
- This is in Preferences ▸ Default Apps ▸ “X11 apps and games at the screen's real resolution”, which comes on. Off, X11 apps are drawn small and enlarged by Glove (a little blurry, and the game only sees the reduced resolution). The change takes effect in the next session.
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
- Without it (NVIDIA with driver 550 or older), everything works as before. To know whether your card has it, run glove --displays in Terminal: the “Explicit sync” line says yes or no, and why.
- Without it, the Steam pages (the store, the library) could show garbled: Glove opens Steam with -cef-disable-gpu-compositing, which builds those pages without the card. If Steam was already open, quit it (Steam ▸ Exit) and open it again.
## Fullscreen straight to the screen
- A game or video in fullscreen goes from the app straight to the screen, without Glove putting the frame together: less delay and less work for the card. When the Exposé, the Grid, a menu or a notice opens on top, Glove puts the frame together again by itself.
- On NVIDIA, this only works with explicit sync (driver 555 or newer); before that, Glove always puts the frame together, as before.
## Variable refresh rate
- With a FreeSync or G-Sync Compatible display, the screen can follow the game’s pace instead of a fixed one: no stutters when the game drops below the screen’s rate. Turn it on in Preferences ▸ Displays ▸ “Variable refresh: In fullscreen games and videos”.
- It only applies with a fullscreen game or video in front (an app that says it is a game or video, holds the mouse, gets every key or accepts tearing). On the desktop it stays off, because animations would shake with the rate changing.
- To know whether your display has it, run glove --displays in Terminal. Over HDMI, many cards and displays do not; over DisplayPort, almost always.
- A game can ask for tearing in exchange for less delay. Glove keeps the request, but for now shows each frame whole (with vsync).
## More
- To check the card and the display, run glove --displays in Terminal: it says whether there is explicit sync and variable refresh rate.
- vulkaninfo --summary shows the cards Vulkan games see.
