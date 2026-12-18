# Screen Recording
Screen Recording makes a video of what happens on the screen: the whole screen, an area or a window, with or without sound.
## Opening
- Press Shift+Super+5: the Screen Recording panel appears. While a recording is in progress, the same shortcut stops it.
## Recording
- In What, choose Whole screen, An area (drag) or A window (click).
- Check System audio to record the sound the computer plays, and Microphone to record your voice. You can check both.
- In Encoder, choose who encodes the video: Automatic (the video card when it can; otherwise, the processor), Video card or Processor. The line below says who will record, for example "Records with the video card: NVIDIA (NVENC)" or "Intel (VA-API)".
- In Format, choose H.264 (plays anywhere), HEVC (smaller file) or AV1 (smallest, for newer players). HEVC and AV1 only appear when the computer's video card records those formats.
- In Quality, choose High, Medium or Small: the smaller, the smaller the file. The scale is the same on any card.
- In Frames, choose 30 or 60 per second. 60 makes movement and games smoother and the file bigger.
- Uncheck Show the pointer to leave the mouse out of the video.
- Click Record (or press Enter). The panel closes, so it does not show up in the video, and the recording starts. For an area or a window, you choose on the screen first: drag the area or click the window.
- While recording, the menu bar shows a dot and the time. Click it and choose Stop Recording.
- The video goes to the folder Videos ▸ Screen Recordings, and a notice appears when it is saved.
## Shortcuts
- Shift+Super+5: open the panel or stop the recording.
- Alt+Shift+Super+3: record the whole screen right away, without the panel.
- Alt+Shift+Super+4: record an area, without the panel.
- Enter: Record.
- Esc or Ctrl+W: close the panel without recording.
## Settings
- The three shortcuts can be changed in Preferences ▸ Keyboard ▸ Keyboard Shortcuts: “Screen Recording: open or stop”, “Record the screen” and “Record an area”.
- The panel remembers everything you chose (what, the audio, the encoder, the format, the quality, the frames and the pointer), and the shortcuts that record without the panel use the same choices.
## Good to know
- The recording uses the system's ffmpeg program. In Automatic, the video card records first: NVENC on NVIDIA cards with the NVIDIA driver (nouveau has none), VA-API on Intel and AMD cards. For NVIDIA, install the driver in Drivers, Codecs and Tools.
- The first time, Glove tests what the card records ("Checking the video card…") and keeps the result; the test only runs again when ffmpeg, the driver or the card change.
- With the processor, the video is recorded fast and compressed after you stop, at low priority: the file is ready a few moments later, and a notice says when.
- The video comes out as MP4.
- If the video card stops recording partway, the recording goes on with the processor without you doing anything, and when you stop it all becomes a single file.
- The recording does not start with less than 1 GB free on the disk, and stops by itself, saving what it recorded, if the free space falls below 300 MB.
- If the recording is interrupted by an error, what was already recorded is saved and a notice appears.
