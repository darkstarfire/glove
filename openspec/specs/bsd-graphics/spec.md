# bsd-graphics Specification

## Purpose

Which graphics driver each card gets on Glove OS BSD and with what acceleration, so the Glove draws through
the card (Intel, AMD and NVIDIA, including Pascal cards such as the GTX 1080).

## Requirements

### Requirement: The card's driver is chosen at boot
At boot, Glove OS BSD SHALL detect the display card and load its driver: NVIDIA cards the NVIDIA driver of the
580 series with its KMS module and the display mode (modeset) on; Intel cards i915; AMD cards amdgpu, or radeon
for older ones. A system without a supported card SHALL boot to the text console with a message.

#### Scenario: GTX 1080
- **WHEN** the image boots on a computer with a GeForce GTX 1080
- **THEN** the NVIDIA 580 driver and its KMS module load with modeset on, and the Glove session opens drawn by
  the card (GBM of NVIDIA, not the processor)

#### Scenario: Intel or AMD
- **WHEN** the image boots on a computer with Intel or AMD graphics
- **THEN** the matching drm-kmod driver loads and the session opens drawn by the card

### Requirement: Full acceleration of the NVIDIA card
With an NVIDIA card, the image SHALL carry the pieces that draw the screen and the apps through the card:
GBM (`nvidia-drm_gbm`, `libnvidia-egl-gbm`), EGL for Wayland apps, OpenGL, Vulkan and VDPAU video decoding,
and the `nvidia-smi` tool.

#### Scenario: Apps on the card
- **WHEN** an OpenGL, Vulkan or Wayland EGL app runs on a GTX 1080
- **THEN** it renders on the NVIDIA card, not on llvmpipe

### Requirement: The display mode explained on each system
When the NVIDIA driver is loaded without its display mode, the compositor SHALL explain how to turn it on with
the commands of the running system (Debian on Linux, the loader tunable on FreeBSD).

#### Scenario: FreeBSD without modeset
- **WHEN** the compositor cannot take the screen on FreeBSD with the NVIDIA driver loaded without modeset
- **THEN** the message names `hw.nvidiadrm.modeset=1` in `/boot/loader.conf`
