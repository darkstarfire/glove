# Proposal

## Why

The Glove now compiles and opens its session on FreeBSD (0.15.154, Phase 42 of the PLANO). The user wants a
Glove OS built on FreeBSD that drives his GTX 1080 with full acceleration, as tuned on the Xeon under Debian,
and an ISO of that BSD version produced by the CI on every release. FreeBSD has NVIDIA's own driver (the 580
series is the last for Pascal cards) with GBM, EGL, Vulkan and VDPAU, but no NVENC: recording the screen there
compresses on the processor. The user accepts that if the compression happens after the recording stops, so the
desktop is never slow while it records.

## What Changes

- Screen recording without a hardware encoder records with the cheapest compression (x264 `ultrafast`, high
  quality) and compresses for real after it stops, at the lowest priority, telling the user when the file is
  ready. With a hardware encoder (NVENC, VA-API, QSV) nothing changes. Valid on Linux too.
- A live Glove OS BSD image: FreeBSD 15 base, the Glove, Intel/AMD (drm-kmod) and NVIDIA (580 driver with its
  KMS module) graphics; the card is detected at boot and its driver loaded with the display mode (modeset) on;
  the session opens by itself (seatd) for a live user; boot menu and names say Glove OS.
- The CI builds that image on every version tag (a FreeBSD VM inside GitHub Actions) and publishes it in the
  release, next to the Debian ISO, without holding the Debian one back if it fails.
- The compositor explains, on FreeBSD, how to turn the NVIDIA display mode on (the Linux hints name Debian
  commands).

## Capabilities

### New Capabilities
- `screen-recording`: how a screen recording is compressed so the desktop keeps its pace while recording.
- `bsd-graphics`: the graphics drivers of Glove OS BSD — which card gets which driver, with what acceleration.
- `bsd-live-image`: the bootable Glove OS BSD image and its production by the CI.

### Modified Capabilities

## Impact

- `crates/recorder` (encoder arguments, finishing step), `crates/compositor` (recording notices, NVIDIA hints
  per system), Help pages on screen recording (pt and en), `locales/en.po`.
- New `bsd/` directory: image build script, rc.d scripts (graphics detection, live session), loader branding,
  package list. New workflow `.github/workflows/iso-bsd.yml`.
- No change to the Debian ISO or to Linux behaviour other than the deferred compression.
