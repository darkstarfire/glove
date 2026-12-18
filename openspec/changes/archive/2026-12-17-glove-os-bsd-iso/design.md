# Design

## Context

Glove compiles and opens its session on FreeBSD 15.2 (lab VM, Xvfb). FreeBSD offers NVIDIA's 580 driver for
Pascal cards (the 620 lists the GTX 1080 as `legacybranch: 580.xx`), with `nvidia-drm-612-kmod-580` for KMS,
GBM (`nvidia-drm_gbm.so`, `libnvidia-egl-gbm`), EGL, Vulkan, VDPAU and `nvidia-smi`, but no NVENC, NVDEC or
CUDA. drm-kmod has i915, amdgpu and radeon only: no virtual card of qemu has KMS (the emulated Radeon 7000
panics the kernel), so the real session is tested on hardware, and the VM tests the image's boot and the rest.
greetd is not packaged for FreeBSD; seatd, pam_xdg, xwayland, egl-wayland, ffmpeg and firefox are.

## Decisions

1. **Deferred compression only for software x264.** While recording: `-preset ultrafast -crf 18` (about a
   third of superfast's CPU, larger file). After stop: `ffmpeg -c:v libx264 -preset medium -crf 23 -c:a copy
   -movflags +faststart` at nice 19 (and the disk's idle class on Linux), replacing the file only when it
   succeeds; failing that, the old step (copy without fragments) keeps the fast file. Hardware encoders keep
   their single pass. The finishing arguments travel in `EncoderConfig` (empty = none), so the decision is made
   where the encoder is chosen.
2. **Image as FreeBSD's own release media do it**: `base.txz` + `kernel.txz` of the release, packages installed
   with `pkg -r` (chroot with devfs), Glove staged in `/usr/local`, then `makefs -t cd9660` with BIOS
   (`cdboot`) and UEFI (a FAT ESP with `loader.efi`) boot images and the hybrid GPT for USB sticks (`pmbr`,
   `isoboot`, the ESP inside the ISO) — the same layout as `release/amd64/mkisoimages.sh`, written anew in
   `bsd/`.
3. **Live root read-only, writable copies in memory**: `root_rw_mount=NO`; an early rc.d script mounts a tmpfs
   and binds copies of `/etc`, `/root`, `/home` and `/usr/local/etc` over them with nullfs; `/tmp` and `/var`
   by the system's own `tmpmfs`/`varmfs` + `populate_var`.
4. **Graphics chosen at boot** by an rc.d script reading `pciconf -l` (class 0x03): vendor 0x10de → `kenv
   hw.nvidiadrm.modeset=1` then `nvidia-drm` (580); 0x8086 → `i915kms`; 0x1002 → `amdgpu`, falling back to
   `radeonkms`. Both stacks live together through libglvnd (Mesa and NVIDIA EGL vendors).
5. **Session without a login screen**: an rc.d script after seatd starts `glove-session` as the live user
   (groups `video`, `wheel`), with `XDG_RUNTIME_DIR` made for it, `LANG=pt_BR.UTF-8`, on `ttyv0`'s seat. If
   the compositor stops, the console stays usable.
6. **Branding**: the loader's brand and logo in Lua (`/boot/lua/gloveos-brand.lua`), `loader_brand="gloveos"`,
   volume label `GLOVE_OS`, `/var/run/os-release` NAME is left to FreeBSD but the Glove shows "Glove OS". The
   BSD notices stay in `/usr/share/doc` and `COPYRIGHT`.
7. **CI**: a separate workflow `iso-bsd.yml` on tags and by hand. It boots the official FreeBSD 15.2
   BASIC-CLOUDINIT image in qemu/KVM on the Ubuntu runner (the same scripts as the lab, `bsd/vm/`), builds the
   Glove there, builds the image as root and copies it out; publishing goes to the same release (`ci/release.sh`),
   split above 2 GB as the Debian one. Its failure does not touch `iso.yml`.

## Risks

- The NVIDIA session itself is only verified on the user's GTX 1080; the VM cannot do KMS.
- Image size (base + Firefox + NVIDIA + Mesa) may pass 2 GB: split like the Debian ISO.
- GitHub runners: KVM present on `ubuntu-latest`; without it the job is slow (TCG) — timeout 180 min.
