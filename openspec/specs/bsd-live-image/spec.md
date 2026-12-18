# bsd-live-image Specification

## Purpose

The bootable Glove OS BSD image — what it carries and how it starts — and its production by the CI on every
version.

## Requirements

### Requirement: A live image that opens the Glove
The image SHALL boot from a USB stick or DVD (UEFI and BIOS) without installing or touching the disks, and
SHALL open the Glove session for a live user by itself, with writable home, `/tmp`, `/var` and `/etc` kept in
memory.

#### Scenario: Booting from a USB stick
- **WHEN** a computer with a supported card boots the image
- **THEN** after the boot menu the Glove session opens, with no login and no change to the disks

### Requirement: Glove OS names, BSD notices kept
The boot menu, the image's volume name and the system name shown by the Glove SHALL say Glove OS. The BSD
copyright notices SHALL be kept in the image.

#### Scenario: Boot menu
- **WHEN** the image boots
- **THEN** the boot menu shows Glove OS, not FreeBSD

### Requirement: The CI produces the image on every version
On every version tag the CI SHALL build the Glove on FreeBSD, build the image with it and publish it in the
release with its checksum. A failure of the BSD image SHALL NOT hold back the Debian ISO or the packages.

#### Scenario: New version
- **WHEN** a tag vX.Y.Z is pushed
- **THEN** the release vX.Y.Z gets `glove-os-bsd-X.Y.Z-amd64.iso` and its SHA-256, or the run shows the BSD
  job failed while the Debian ISO is published anyway
