#!/bin/bash
# Glove OS BSD on a Linux host (the CI): starts the official FreeBSD cloud image in qemu
# (KVM when /dev/kvm is there), builds Glove inside it, then the live image
# (bsd/build-image.sh), and copies the ISO, its SHA-256 and the packages of Glove out.
#   bsd/vm/run.sh WORK_DIR OUT_DIR [REPO_DIR]
# REPO_DIR: the pkg repository of Glove (the packages, signed inside the VM with the RSA
# key in PKG_SIGNING_KEY; without the key, no repository).
# Needs: qemu-system-x86, qemu-utils, genisoimage, xz, curl, openssh-client.
set -euo pipefail

REL=${GLOVE_BSD_RELEASE:-15.2-RELEASE}
W=$(mkdir -p "${1:?work dir}" && cd "$1" && pwd)
OUT=$(mkdir -p "${2:?out dir}" && cd "$2" && pwd)
SRC=$(cd "$(dirname "$0")/../.." && pwd)
# Absolute: the script works from WORK_DIR (cd below).
REPO=${3:+$(mkdir -p "$3" && cd "$3" && pwd)}
# The maintainer in the packages: the author of the version (as in the Debian packages).
MAINTAINER=$(git -C "$SRC" log -1 --format=%ae 2>/dev/null || echo glove@localhost)
VERSION=$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$SRC/Cargo.toml" | head -1)
IMG=FreeBSD-$REL-amd64-BASIC-CLOUDINIT-zfs.qcow2
URL=https://download.freebsd.org/releases/VM-IMAGES/$REL/amd64/Latest
PORT=${GLOVE_BSD_SSH_PORT:-2223}
# Build dependencies of Glove (the image's own packages come in build-image.sh); a font
# too: glove-art draws the icon theme with the system's fonts.
BUILD_PKGS="rust git bash gsed coreutils gtk-update-icon-cache pkgconf gmake cmake rsync wayland wayland-protocols libinput libxkbcommon mesa-libs libdrm
seatd libudev-devd dbus fontconfig dejavu poppler-glib glib basu libX11 libXcursor libXrandr libXi libxcb"

say() { printf '\n== %s\n' "$*"; }
cd "$W"

say "FreeBSD $REL"
curl -fsSL -o CHECKSUM.SHA256 "$URL/CHECKSUM.SHA256"
want=$(sed -n "s/^SHA256 ($IMG.xz) = //p" CHECKSUM.SHA256)
[ -n "$want" ] || { echo "no checksum for $IMG.xz" >&2; exit 1; }
if [ ! -f "$IMG.xz" ] || [ "$(sha256sum "$IMG.xz" | cut -d' ' -f1)" != "$want" ]; then
    curl -fSL -o "$IMG.xz" "$URL/$IMG.xz"
fi
[ "$(sha256sum "$IMG.xz" | cut -d' ' -f1)" = "$want" ] || { echo "$IMG.xz does not match" >&2; exit 1; }
rm -f disk.qcow2
xz -dkc "$IMG.xz" > disk.qcow2
qemu-img resize -q disk.qcow2 80G

# Access by ssh with a key made now; cloud-init puts it in root's keys.
rm -f key key.pub known_hosts
ssh-keygen -q -t ed25519 -N '' -f key
mkdir -p seed
printf 'instance-id: glove-ci\nlocal-hostname: glove-ci\n' > seed/meta-data
cat > seed/user-data <<EOF
#cloud-config
hostname: glove-ci
users:
  - name: glove
    groups: wheel
    shell: /bin/sh
    ssh_authorized_keys:
      - $(cat key.pub)
runcmd:
  - mkdir -p /root/.ssh && chmod 700 /root/.ssh
  - cp /home/glove/.ssh/authorized_keys /root/.ssh/authorized_keys
  - sed -i '' 's/^#PermitRootLogin.*/PermitRootLogin prohibit-password/' /etc/ssh/sshd_config
  - service sshd restart
EOF
genisoimage -quiet -output seed.iso -volid cidata -joliet -rock seed/user-data seed/meta-data

accel="-accel tcg"
if [ -w /dev/kvm ]; then accel="-enable-kvm -cpu host"; fi
cpus=$(nproc)
mem=$(( $(awk '/MemTotal/ { print $2 }' /proc/meminfo) / 1024 * 3 / 4 ))
# shellcheck disable=SC2086
qemu-system-x86_64 $accel -smp "$cpus" -m "${mem}M" -name glove-ci \
    -drive file=disk.qcow2,if=virtio,format=qcow2 \
    -drive file=seed.iso,media=cdrom,readonly=on \
    -nic "user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:$PORT-:22" \
    -display none -serial file:serial.log -pidfile qemu.pid -daemonize

vm() { ssh -q -i key -p "$PORT" -o StrictHostKeyChecking=no -o UserKnownHostsFile=known_hosts \
    -o ConnectTimeout=10 -o ServerAliveInterval=30 root@127.0.0.1 "$@"; }
stop_vm() { vm 'shutdown -p now' 2>/dev/null || true; sleep 5; [ -f qemu.pid ] && kill "$(cat qemu.pid)" 2>/dev/null || true; }
trap stop_vm EXIT

say "Waiting for the VM"
for _ in $(seq 1 180); do
    vm true 2>/dev/null && break
    sleep 10
done
vm 'freebsd-version; sysctl -n hw.ncpu hw.physmem; df -h /'

say "Build tools"
vm "env ASSUME_ALWAYS_YES=yes pkg install -y $(echo $BUILD_PKGS)" >/dev/null

say "Glove $VERSION"
tar -C "$SRC" --exclude=./target --exclude=./ui/target --exclude=./.git --exclude=./out -cf - . \
    | vm 'rm -rf /build && mkdir -p /build/glove && tar -C /build/glove -xf -'
vm 'cd /build/glove && cargo build --release 2>&1 | tail -5'

say "Live image"
# The glove package brings the repository of Glove only when it is published (signed).
with_repo=""
[ -n "$REPO" ] && [ -n "${PKG_SIGNING_KEY:-}" ] && with_repo=1
vm "cd /build/glove && GLOVE_MAINTAINER='$MAINTAINER' GLOVE_PKG_REPO='$with_repo' sh bsd/build-image.sh /build/glove-os-bsd-$VERSION-amd64.iso"
for f in "glove-os-bsd-$VERSION-amd64.iso" "glove-os-bsd-$VERSION-amd64.iso.sha256"; do
    vm "cat /build/$f" > "$OUT/$f"
done
(cd "$OUT" && sha256sum -c "glove-os-bsd-$VERSION-amd64.iso.sha256")
# The packages of Glove (the same ones in the image), for installing by hand.
vm 'tar -C /var/tmp/glove-bsd-image/packages -cf - .' | tar -C "$OUT" -xf -

if [ -n "$REPO" ]; then
    if [ -z "${PKG_SIGNING_KEY:-}" ]; then
        echo "::warning::No PKG_SIGNING_KEY: the pkg repository of Glove is not made."
    else
        say "Repository"
        # The key goes in through ssh's input, never on the command line, and is gone
        # right after signing.
        printf '%s\n' "$PKG_SIGNING_KEY" | vm 'umask 077; cat > /root/glove-pkg.key'
        vm 'rm -rf /build/repo && mkdir -p /build/repo/All && cp /var/tmp/glove-bsd-image/packages/*.pkg /build/repo/All/ &&
            pkg repo /build/repo rsa:/root/glove-pkg.key; rc=$?; rm -f /root/glove-pkg.key; exit $rc'
        rm -rf "$REPO" && mkdir -p "$REPO"
        vm 'tar -C /build/repo -cf - .' | tar -C "$REPO" -xf -
        # It must verify with the public key that goes in the glove package.
        vm 'set -e; rm -rf /tmp/rc; mkdir -p /tmp/rc/repos /tmp/rc/db
            printf "Glove: { url: \"file:///build/repo\", signature_type: \"pubkey\", pubkey: \"/build/glove/bsd/keys/glove-pkg.pub\", enabled: yes }\n" > /tmp/rc/repos/Glove.conf
            pkg -o REPOS_DIR=/tmp/rc/repos -o PKG_DBDIR=/tmp/rc/db update -f -r Glove
            pkg -o REPOS_DIR=/tmp/rc/repos -o PKG_DBDIR=/tmp/rc/db rquery -r Glove "%n %v"'
        ls -lR "$REPO"
    fi
fi
ls -lh "$OUT"
