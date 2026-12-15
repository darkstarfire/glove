# Sound

This pane chooses the alert sound, the sound output and input devices and the volumes. It has three tabs and, below all of them, the output volume.

## Sound Effects

- Choose an alert sound: Drop, Bell, Glass, Bubble, Ring or Blow. Clicking an alert chooses it and plays it; clicking the chosen one again plays it once more. The default is Glass.
- Alert volume: from “Low” to “High”. The default is 70%.
- Play feedback when volume is changed: a short sound when the volume changes. It comes on.

## Output

- Choose a device for sound output: the list shows the name and type of each output (Internal, HDMI, USB, Bluetooth or Virtual). Click a row to send the sound to it.

## Input

- Choose a device for sound input: the list shows the name and type of each input. Click a row to use it.
- Input volume: from “Low” to “High”, for the input in use.

## Below all the tabs

- Output volume: the computer’s overall volume. Raising the volume while muted unmutes it.
- Mute: silences the sound output without touching the volume.
- Show volume in the menu bar: puts the volume control in the bar. It comes on.

## When the list does not appear

The Output and Input tabs depend on PipeWire, the system’s sound service. If it does not respond, the pane shows “PipeWire didn’t respond (the pw-dump command isn’t available).” and the volumes are unusable. With no device at all, the list shows “No device found.”.
