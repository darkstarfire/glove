# Games

Installs the apps for playing on Glove: Steam, GameMode and MangoHud. They do not come preinstalled, because not everyone plays: install only what you will use. Open it in Preferences ▸ Games.

## What is installed

The pane shows each one, with “Installed” or “Not installed”:

- Steam: Valve’s game store and app, with Proton for Windows games.
- GameMode: keeps the processor at full speed while a game is in front.
- MangoHud and vkcube: the pace of frames over the game and Vulkan’s test cube.

## GameMode without permission

GameMode can only change the processor for people in the “gamemode” group. Glove takes care of it when it installs GameMode. If it came another way, the pane says “Installed, but not allowed to change the processor”: click “Fix…” and give the administrator password. It works at once, without restarting.

## Installing

- “Install Game Apps…” opens the Games window: check what you want and click Install. The administrator password is asked once, and the progress shows in the same window.
- Steam turns on the system’s 32-bit packages and installs the ones it and older games use; with the NVIDIA driver, its 32-bit part comes along.
- With everything installed, the button becomes “Show Game Apps…”.
- On a system without apt (such as Glove OS BSD), the pane says games come from the system’s app store.

## The rest

- Glove’s game mode (no animations and no notification bubbles over a fullscreen game) always applies, with or without these apps.
- Variable refresh rate is in Preferences ▸ Displays.
- See also the topic Games.
