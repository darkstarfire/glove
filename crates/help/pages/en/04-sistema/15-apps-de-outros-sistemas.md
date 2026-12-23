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
## AppImage, .deb and .rpm
- Double-click an AppImage, a Debian package (.deb) or an RPM package in Files or on the desktop: the “Install” window opens, with the program’s icon, an arrow and the Applications folder.
- Drag the icon onto the folder to install. A bar shows the progress, and at the end the program already shows in All Apps and Quick Search, outside the folders, and can go to the Dock.
- AppImage: copied into your account’s Applications folder, no password. “Open Without Installing” only runs the program this once; once installed, the button becomes “Open”.
- .deb: installed in the system by apt, with what it needs from the Debian repositories, asking the administrator password once. Only install packages from people you trust: the package runs as administrator while installing.
- .rpm: made for other distributions (Fedora, openSUSE). Glove converts it to .deb with alien (installed right then, if missing) and installs it; not every RPM package works this way.

## Browser
- The Browser icon in the Dock opens Firefox, Glove OS’s default browser, with your usual profile. Jangada, Glove’s browser, comes installed alongside.
- On computers with less than 1 GB of memory, it opens NetSurf, which is lighter.
- To choose another one: Preferences ▸ Default Apps ▸ “Programs Glove opens:” ▸ “Browser”. “Automatic (by memory)” is the rule above; the list shows the installed browsers.
- The browser that opens links clicked in other apps is the one in the “Browser” row at the top of the same pane.
