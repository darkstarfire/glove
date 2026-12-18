# screen-recording Specification

## Purpose

How a screen recording is compressed, so that the desktop keeps its pace while it records, with or without a
hardware video encoder.

## Requirements

### Requirement: Recording without a hardware encoder defers the compression
When no hardware video encoder is available, a screen recording SHALL be written with a fast, high-quality
compression while it records, and SHALL be compressed to its final size only after it stops, in the background
at the lowest priority. With a hardware encoder the file SHALL be written in its final form directly.

#### Scenario: Recording on the processor
- **WHEN** the user records the screen on a system whose video encoder is the processor (x264)
- **THEN** while it records the encoder uses its fastest preset, and after the user stops a background
  compression produces the final MP4 in the same place and with the same name

#### Scenario: Recording with NVENC or VA-API
- **WHEN** the system has a hardware encoder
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
