# Tasks

## 1. Deferred compression of recordings

- [x] 1.1 `EncoderConfig` carries the finishing arguments; x264 records with `ultrafast -crf 18` and finishes
  with `medium -crf 23`; hardware encoders have none (tests).
- [x] 1.2 After stop, the recorder compresses at the lowest priority and replaces the file only on success;
  otherwise the fast file is kept, unfragmented (test with a real ffmpeg).
- [x] 1.3 The compositor tells when the compression starts and when the file is ready; translations in
  `locales/en.po`.
- [x] 1.4 Help pages on screen recording (pt and en).

## 2. NVIDIA and graphics on FreeBSD

- [x] 2.1 The compositor's modeset hint names the FreeBSD loader tunable on FreeBSD (test).
- [x] 2.2 rc.d script choosing the graphics driver at boot (NVIDIA 580 with modeset, i915, amdgpu/radeon).

## 3. The live image

- [x] 3.1 `bsd/packages.txt` and `bsd/build-image.sh`: base, kernel, packages, Glove staged in `/usr/local`.
- [x] 3.2 Live file systems (read-only root, memory copies) and the session started by itself (seatd, live user).
- [x] 3.3 Boot branding (loader brand/logo, label GLOVE_OS) and BIOS + UEFI + USB hybrid ISO.
- [x] 3.4 Build the image in the lab VM and boot it in qemu: menu, live file systems, graphics script message.

## 4. CI

- [x] 4.1 `bsd/vm/` scripts (FreeBSD cloud-init VM in qemu, ssh, build) shared by the lab and the CI.
- [x] 4.2 Workflow `iso-bsd.yml`: on tags and by hand, publish the ISO and its SHA-256 in the release.

## 5. Finish

- [ ] 5.1 PLANO (Phase 42), version, publish, archive the change.
