## ADDED Requirements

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
