# screen-recording Specification

## Purpose

How a screen recording is compressed, so that the desktop keeps its pace while it records, with or without a
hardware video encoder.

## Requirements

### Requirement: Recording without a hardware encoder defers the compression
When the recording is encoded by the processor, a screen recording SHALL be written with a fast, high-quality
compression while it records, and SHALL be compressed to its final size only after it stops, in the background
at the lowest priority. With a hardware encoder the file SHALL be written in its final form directly.

#### Scenario: Recording on the processor
- **WHEN** the user records the screen with the processor's encoder (x264), because there is no usable hardware
  encoder or because the user chose Processador
- **THEN** while it records the encoder uses its fastest preset, and after the user stops a background
  compression produces the final MP4 in the same place and with the same name, at the chosen quality

#### Scenario: Recording with NVENC or VA-API
- **WHEN** the recording uses a hardware encoder
- **THEN** the recording is written directly in its final form, with no compression afterwards

### Requirement: The user knows when the recording is ready
The user SHALL be told when a deferred compression starts and when the final file is ready; if the compression
fails, the recording SHALL be kept as it was recorded and the user told so.

#### Scenario: Compression finishes
- **WHEN** the deferred compression ends
- **THEN** a notice says the recording was saved, with the action to open it

#### Scenario: Compression fails
- **WHEN** the final compression cannot be done (no space, ffmpeg error)
- **THEN** the file recorded with the fast compression stays, playable, and the notice says so

### Requirement: The video card records first
In Automático, the recording SHALL use a hardware encoder of the computer's video card whenever one works for the
chosen format — NVENC on an NVIDIA card with the NVIDIA driver, VA-API on Intel and AMD cards — and SHALL use the
processor only when no hardware encoder works. Whether an encoder works SHALL be decided by a real test encoding,
not only by the ffmpeg's list. The result of the tests SHALL be kept and redone only when the ffmpeg, the video
driver or the video cards change.

#### Scenario: Intel or AMD card with VA-API
- **WHEN** the computer has an Intel or AMD card whose VA-API driver encodes H.264 and the user records in Automático
- **THEN** the recording is encoded by VA-API, and the panel shows "Placa de vídeo — Intel (VA-API)" (or AMD)

#### Scenario: NVIDIA card with the NVIDIA driver
- **WHEN** the computer has an NVIDIA card with the NVIDIA driver and NVENC encodes the chosen format
- **THEN** the recording is encoded by NVENC, and the frame converted to NV12 by the card reaches it with no
  conversion on the processor

#### Scenario: NVIDIA card with nouveau, or no hardware encoder
- **WHEN** no hardware encoder passes the test encoding for the chosen format
- **THEN** the recording uses the processor (x264), and the panel shows "Processador"

#### Scenario: The tests are not repeated
- **WHEN** the panel opens or a recording starts and nothing changed since the last tests
- **THEN** the kept result is used, with no new test encoding

### Requirement: The panel offers the recording options and remembers them
The recording panel SHALL offer: what to record (Tela inteira, Uma área, Uma janela); the system audio and the
microphone; Codificador (Automático, Placa de vídeo, Processador); Formato (H.264 always, HEVC and AV1 only when a
hardware encoder of this computer records them); Qualidade (Alta, Média, Pequena); Quadros por segundo (30 or 60);
and Mostrar o ponteiro. Every choice SHALL be remembered for the next recording, including the ones started by
the shortcuts that skip the panel. The quality levels SHALL mean comparable results in every encoder.

#### Scenario: The choices come back
- **WHEN** the user records with HEVC, Alta, 60 quadros, without the pointer and with the microphone, and opens the
  panel again later (also after logging out)
- **THEN** the panel opens with the same choices, and Alt+Shift+Super+3 records with them

#### Scenario: Format not available
- **WHEN** the remembered format is no longer recorded by this computer's card (another computer, the driver
  removed) or the user chose Processador
- **THEN** the recording uses H.264, and the panel shows H.264

#### Scenario: Without the pointer
- **WHEN** Mostrar o ponteiro is off
- **THEN** the mouse pointer does not appear in the video, on any monitor

#### Scenario: Sixty frames
- **WHEN** the user chooses 60 quadros por segundo and the screen changes continuously
- **THEN** the video has 60 frames per second (with a tolerance for frames the desktop did not draw), and the
  desktop keeps every frame under 16.7 ms while it records

### Requirement: A failure of the video card leaves one file
If the hardware encoder stops in the middle of a recording, the recording SHALL continue on the processor without
the user doing anything, and when the user stops it the parts SHALL become one file, in the name of the first. If
joining fails, the parts SHALL be kept as they are and the user told so.

#### Scenario: The card fails in the middle
- **WHEN** NVENC or VA-API stops while the user records, and the user stops the recording later
- **THEN** one video is saved with everything recorded before and after the failure, and the notice says the
  recording continued on the processor

### Requirement: The disk space is watched
A recording SHALL NOT start with less than 1 GB free in the destination folder, and SHALL stop by itself, saving
what was recorded, when the free space falls under 300 MB; in both cases the user SHALL be told why.

#### Scenario: Disk almost full
- **WHEN** the free space of the folder Gravações de tela falls under 300 MB while recording
- **THEN** the recording stops, the file is saved and playable, and the notice says the disk is almost full

#### Scenario: No space to start
- **WHEN** the user starts a recording with less than 1 GB free
- **THEN** nothing is recorded and a notice says there is not enough space

### Requirement: Measured goals of the hardware recording
The hardware recording SHALL meet, on the reference Intel computer (Alder Lake-P UHD, VA-API) with a 1920×1080 area
at 30 fps for 10 s of continuously changing frames: the ffmpeg's processor time at most 40% of the processor
encoder's (x264, recording preset) for the same input; the file's duration within 0.5 s of the recorded time, as
read by ffprobe; and the compositor's capture cost per frame (the recording log) unchanged within 10% of the
processor encoder's. Reading the kept encoder tests SHALL take under 50 ms.

#### Scenario: Bench on the reference computer
- **WHEN** the recording bench runs with VA-API and with x264 on the same input
- **THEN** the numbers meet the goals above and are reported

### Requirement: The camera appears over the screen
With Mostrar a câmera on, the camera's live picture SHALL appear in a bubble over everything on the screen (under
the mouse pointer) while the recording panel is open and while recording, and SHALL disappear when neither is the
case. The bubble SHALL be part of the recorded video. The picture SHALL fill the bubble without being stretched
(cut at the sides or at the top and bottom), mirrored when Espelhar is on.

#### Scenario: Positioning before recording
- **WHEN** the user opens the panel and checks Mostrar a câmera
- **THEN** the bubble appears at once with the live camera, where it was last left (the first time, at the
  bottom right of the main screen)

#### Scenario: In the video
- **WHEN** the user records with the camera on
- **THEN** the video shows the bubble where it was on the screen, and it is gone from the screen after stopping

#### Scenario: No camera
- **WHEN** the computer has no camera or it cannot be opened
- **THEN** the panel says so under Mostrar a câmera and the recording goes on without the bubble

### Requirement: The bubble's size and shape are chosen
The panel SHALL offer Largura and Altura (from 120 to 800 points) and Cantos, a slider from square corners to
fully round (the radius reaching half of the smaller side: a circle when width and height are equal). Changes SHALL
show on the bubble at once, without reopening the camera.

#### Scenario: From square to round
- **WHEN** the user sets Largura and Altura to 240 and moves Cantos all the way to Redonda
- **THEN** the bubble is a circle of 240 points; with Cantos at Vivos it is a square

### Requirement: The bubble is dragged anywhere
Pressing the mouse on the bubble and moving SHALL carry it, on any monitor, without the click reaching the window
under it; the place SHALL be remembered for the next time. The bubble SHALL stay whole inside the screens.

#### Scenario: Dragging
- **WHEN** the user drags the bubble to the top left corner of a monitor and records later
- **THEN** the bubble is there in the next recording, and the window under it received no click

### Requirement: The camera costs little
The bubble SHALL be drawn by the video card (one texture per camera frame, rounded and cut by a GPU program), and
the camera SHALL be read only while the bubble is shown. With the bubble shown, the compositor's frame time SHALL
stay under 16.7 ms.

#### Scenario: Camera closed when not needed
- **WHEN** the panel closes without recording, or the recording stops
- **THEN** the camera is released (its light goes off) within a second
