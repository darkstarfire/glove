# Video
Video plays movies and videos in a single window, the IINA way: the picture fills the whole window, with the title bar and the controls panel on top of it (play and pause, back and forward, the time bar, the volume and full screen). Open it from Quick Search (Super+Space), from All Apps or by double-clicking a video in Files.
## The window
- When a video opens, the window takes its shape, at its size on the screen (at most 80% of the screen).
- While the video plays, the title bar and the panel show when the mouse moves and fade out after a few seconds with the mouse still. With the mouse on them, they stay. Paused, they do not hide.
- Double-clicking the picture enters and leaves full screen; Esc leaves it. Dragging the picture moves the window.
- Scrolling over the picture changes the volume; scrolling sideways goes back and forward.
- The volume, the jumps, the speed and Repeat show in a notice at the top corner, which goes away by itself.
- The panel's speaker turns Mute on and off; the slider beside it changes the volume.
- The full screen button shows the arrows pointing out; in full screen they point at each other, to go back to the size before.
- At the end of the video, Play starts it again from the beginning.
- While the video plays, the screen stays on: it does not turn off and the screen saver does not start. Paused, the time counts again.
- In fullscreen, with variable refresh on (Preferences ▸ Displays) and a display that has it, the screen follows the video’s pace.
- With no video, the window shows “Open a video” in the middle, with Open Video…, Open Address… and the recent videos. Stop (Ctrl+period) goes back to it.
- Dragging a video into the window opens it; dragging a subtitle adds it to the open video.
## Opening a video
- File ▸ Open… (Ctrl+O) chooses a file.
- File ▸ Open Location… (Ctrl+L) opens a link or the path of a file.
- File ▸ Open Recent lists the last ten videos; Clear Menu empties the list.
- File ▸ Show in Files opens the video's folder.
## Controls
- Space plays and pauses; Ctrl+period stops.
- ← and → go back and forward 10 seconds; Shift+← and Shift+→, 1 minute; Home goes to the start.
- Ctrl+← and Ctrl+→ open the previous and the next video in the same folder.
- Controls ▸ Speed goes from 0.5× to 2×; the [ and ] keys make it slower and faster.
- Controls ▸ Loop plays the video again when it ends.
- ↑ and ↓ change the volume; M turns Mute on and off.
## Picture
- Video ▸ Full Screen (Ctrl+F), or the full screen button on the panel (the two arrows, on the right), puts the picture in and out of full screen.
- Video ▸ Size: Half Size (Ctrl+0), Actual Size (Ctrl+1) and Double Size (Ctrl+2).
- Video ▸ Aspect Ratio: Automatic, 16:9, 4:3, 2.35:1 or 1:1.
- Video ▸ Capture Frame (Ctrl+Shift+S) saves the image of the moment in the Pictures folder.
## Audio and subtitles
- Audio ▸ Audio Track chooses the track (dubbed, original). Delay Audio 0.1 s and Advance Audio 0.1 s match the sound to the picture; Reset Audio Delay undoes it.
- Subtitles ▸ Show Subtitles (V key) turns them on and off; Subtitle Track chooses which one.
- Subtitles ▸ Load Subtitles… opens a subtitle file.
- Delay Subtitles 0.1 s, Advance Subtitles 0.1 s and Reset Subtitle Delay adjust the timing; Larger Subtitles and Smaller Subtitles change the size.
## Shortcuts
- Ctrl+O: Open…
- Ctrl+L: Open Location…
- Ctrl+W: Close.
- Space: Play or Pause.
- Ctrl+period: Stop.
- ← and →: Back 10 s and Forward 10 s.
- Shift+← and Shift+→: Back 1 min and Forward 1 min.
- Home: Go to Beginning.
- Ctrl+← and Ctrl+→: Previous Video in Folder and Next Video in Folder.
- [ and ]: slower and faster.
- ↑ and ↓: Increase Volume and Decrease Volume.
- M: Mute.
- V: Show Subtitles.
- Ctrl+F: Full Screen.
- Ctrl+0, Ctrl+1 and Ctrl+2: half, actual and double size.
- Ctrl+Shift+S: Capture Frame.
- Ctrl+comma: Preferences…
## Settings
The Video Preferences open from the menu with the app's name ▸ Preferences… (Ctrl+comma).
- Playback: Resume where you left off; When finished, play the next video in the folder; Use the graphics card to decode (lighter).
- Subtitles and audio: Load subtitles from the folder with a similar name; the preferred languages for subtitles and audio, as codes and in order (pt, en, es). Changes apply from the next video.
- The volume is also remembered.
## Limits
- Video uses mpv: its library (the libmpv2 package) puts the picture inside the window. Without the library it uses the mpv program, in a window of its own, with the controls panel pinned on it. Without either, the notice “Video needs mpv.” appears, with the way to install it.
