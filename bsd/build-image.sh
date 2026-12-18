#!/bin/sh
# Glove OS BSD: builds the live image, an ISO for DVDs and USB sticks that starts by UEFI
# and by BIOS, from the release sets of the base system, the packages of
# bsd/packages.txt, Glove itself (already built: cargo build --release) and bsd/root.
# Runs on a FreeBSD 15 host, as root:
#   sh bsd/build-image.sh [out.iso]
# GLOVE_BSD_RELEASE (15.2-RELEASE) picks the base; GLOVE_BSD_WORK (/var/tmp/glove-bsd-image)
# keeps the downloaded sets between runs.
set -eu

SRC=$(cd "$(dirname "$0")/.." && pwd)
BSD=$SRC/bsd
REL=${GLOVE_BSD_RELEASE:-15.2-RELEASE}
VERSION=$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$SRC/Cargo.toml" | head -1)
OUT=${1:-$SRC/glove-os-bsd-$VERSION-amd64.iso}
W=${GLOVE_BSD_WORK:-/var/tmp/glove-bsd-image}
R=$W/root
B=$SRC/target/release
LABEL=GLOVE_OS
DIST=https://download.freebsd.org/releases/amd64/$REL

say() { printf '\n== %s\n' "$*"; }
die() { printf 'build-image: %s\n' "$*" >&2; exit 1; }

[ "$(uname -s)" = FreeBSD ] || die "this runs on FreeBSD"
[ "$(id -u)" = 0 ] || die "run as root"
[ -n "$VERSION" ] || die "no version in $SRC/Cargo.toml"
for b in glove glove-apps glove-portal glove-chooser glove-art glove-greetd; do
    [ -x "$B/$b" ] || die "missing $B/$b (cargo build --release)"
done

release_dev() {
    umount -f "$R/var/cache/pkg" 2>/dev/null || true
    umount -f "$R/dev" 2>/dev/null || true
}
trap release_dev EXIT

say "Base system $REL"
mkdir -p "$W/dist"
fetch -q -o "$W/dist/MANIFEST" "$DIST/MANIFEST"
for f in base kernel; do
    want=$(awk -v f="$f.txz" '$1 == f { print $2 }' "$W/dist/MANIFEST")
    [ -n "$want" ] || die "$f.txz is not in the MANIFEST of $REL"
    if [ ! -f "$W/dist/$f.txz" ] || [ "$(sha256 -q "$W/dist/$f.txz")" != "$want" ]; then
        fetch -o "$W/dist/$f.txz" "$DIST/$f.txz"
    fi
    [ "$(sha256 -q "$W/dist/$f.txz")" = "$want" ] || die "$f.txz does not match the MANIFEST"
done
if [ -d "$R" ]; then
    release_dev
    chflags -R noschg "$R"
    rm -rf "$R"
fi
mkdir -p "$R"
tar -xpf "$W/dist/base.txz" -C "$R"
tar -xpf "$W/dist/kernel.txz" -C "$R"
rm -rf "$R/usr/tests" "$R/usr/lib/debug"

say "Packages"
cp /etc/resolv.conf "$R/etc/resolv.conf"
mount -t devfs devfs "$R/dev"
# The downloaded packages stay outside the image, for the next build.
mkdir -p "$W/pkg-cache" "$R/var/cache/pkg"
mount -t nullfs "$W/pkg-cache" "$R/var/cache/pkg"
pkgs=$(sed -e 's/#.*//' "$BSD/packages.txt" | xargs)
# shellcheck disable=SC2086
env ASSUME_ALWAYS_YES=yes pkg -c "$R" install -y pkg $pkgs
umount "$R/var/cache/pkg"

say "Trimming"
# What only builds use: headers, static libraries, the compiler of the numeric libraries
# that came with the image formats (libjxl -> openexr -> Imath -> numpy, boost, gcc) and,
# of LLVM, all but the shared library the graphics drivers (Mesa) load.
env ASSUME_ALWAYS_YES=yes pkg -c "$R" delete -fy py312-numpy openblas gcc14 binutils boost-libs py312-boost-libs >/dev/null 2>&1 || true
# Python and Perl only came for scripts and development tools (glib's code generators,
# libinput's measuring tools, LLVM's utilities): nothing in the session loads them.
env ASSUME_ALWAYS_YES=yes pkg -c "$R" delete -fy python312 'py312-*' perl5 >/dev/null 2>&1 || true
rm -f "$R"/usr/local/lib/libPyImath*
for l in "$R"/usr/local/llvm[0-9]*; do
    [ -d "$l" ] || continue
    rm -rf "$l/bin" "$l/include" "$l/share" "$l/libexec" "$l/lib/clang" "$l/lib/cmake"
    # Of the libraries, only LLVM itself (clang, MLIR and lldb are for compiling and debugging).
    find "$l/lib" -mindepth 1 -maxdepth 1 ! -name 'libLLVM*' -exec rm -rf {} +
done
rm -rf "$R/usr/local/include" "$R/usr/local/lib32" "$R/usr/local/share/doc" "$R/usr/local/share/gtk-doc" "$R/usr/local/share/examples" \
    "$R/usr/local/share/man" "$R/usr/local/share/info" "$R/usr/local/share/gir-1.0" "$R/usr/local/share/aclocal"
find "$R/usr/local" -name '*.a' -type f -delete
# Translations: Portuguese and English, the languages of Glove.
for d in "$R"/usr/local/share/locale/*/; do
    case $(basename "$d") in pt | pt_* | en | en_*) ;; *) rm -rf "$d" ;; esac
done
# The base system's compiler, debugger and binary tools, its headers, static libraries and
# manuals (the Tools screen installs what is needed to develop).
rm -rf "$R/usr/include" "$R/usr/lib/clang" "$R/usr/share/man" "$R/usr/share/openssl/man" "$R/usr/share/examples" "$R/usr/share/doc"
rm -f "$R"/usr/lib/*.a "$R"/usr/lib/libprivatellvm.* "$R"/usr/lib/libprivateclang.* "$R"/usr/lib/libprivatelldb.* "$R"/usr/lib/libprivatelld.*
for t in addr2line ar c++ c++filt cc clang clang++ clang-cpp clang-scan-deps cpp gcov ld ld.lld lldb lldb-server \
    llvm-addr2line llvm-ar llvm-cov llvm-cxxfilt llvm-nm llvm-objcopy llvm-objdump llvm-profdata llvm-ranlib \
    llvm-readelf llvm-readobj llvm-size llvm-strings llvm-strip llvm-symbolizer nm objcopy objdump ranlib readelf size strip; do
    rm -f "$R/usr/bin/$t"
done
# The package catalogue is downloaded again by the first "pkg install".
rm -rf "$R/var/db/pkg/repos"
du -sh "$R"
kldxref "$R/boot/kernel" "$R/boot/modules"

say "Glove $VERSION"
bin=$R/usr/local/bin
share=$R/usr/local/share
install -m 755 "$B/glove" "$B/glove-apps" "$B/glove-portal" "$B/glove-chooser" "$bin/"
# The login service (as root, from rc.d/glove_login).
install -m 755 "$B/glove-greetd" "$R/usr/local/sbin/"
for a in $(sed -n 's/^ *"\(glove-[a-z]*\)" => .*/\1/p' "$SRC/crates/apps/src/main.rs" | sort); do
    ln -sf glove-apps "$bin/$a"
done
install -m 755 "$SRC/data/glove-session" "$bin/glove-session"
mkdir -p "$share/wayland-sessions" "$share/glib-2.0/schemas" "$share/glove/wallpapers" "$share/doc/glove"
sed "s|^Exec=.*|Exec=/usr/local/bin/glove-session|" "$SRC/data/glove.desktop" > "$share/wayland-sessions/glove.desktop"
install -m 644 "$SRC/data/glib/90_glove.gschema.override" "$share/glib-2.0/schemas/"
"$B/glove-art" icons "$share/icons/Glove" >/dev/null
install -m 644 "$SRC"/data/wallpapers/*.png "$share/glove/wallpapers/"
install -m 644 "$SRC/README.md" "$SRC/LICENSE" "$share/doc/glove/"
# The base system's license notices stay where they are (/COPYRIGHT and the licenses of
# each package in /usr/local/share/licenses); this says where.
printf 'Glove OS is built on a BSD operating system. Its copyright and license notices are\nin /COPYRIGHT; those of each package, in /usr/local/share/licenses.\n' > "$share/doc/glove/BSD-NOTICES"
# Unlocking the screen checks the password only.
printf '# Glove screen unlock\nauth\t\trequired\tpam_unix.so\t\tno_warn try_first_pass\naccount\t\trequired\tpam_unix.so\n' > "$R/etc/pam.d/glove"
# The login screen (glove-greetd): the password, and the account must be usable.
printf '# Glove login screen\nauth\t\trequired\tpam_unix.so\t\tno_warn try_first_pass\naccount\t\trequired\tpam_nologin.so\naccount\t\trequired\tpam_unix.so\n' > "$R/etc/pam.d/glove-login"
# The installer opens on its own in the live session and stays in Quick Search (the
# installer removes both from the installed system).
mkdir -p "$R/etc/xdg/autostart" "$share/applications"
printf '[Desktop Entry]\nType=Application\nName=Instalar o Glove OS\nName[en]=Install Glove OS\nExec=glove-installer\nOnlyShowIn=Glove;\n' > "$R/etc/xdg/autostart/glove-installer.desktop"
printf '[Desktop Entry]\nType=Application\nName=Instalar o Glove OS\nName[en]=Install Glove OS\nExec=glove-installer\nIcon=drive-harddisk\nCategories=System;\n' > "$share/applications/glove-installer.desktop"
chroot "$R" /usr/local/bin/glib-compile-schemas /usr/local/share/glib-2.0/schemas
chroot "$R" /usr/local/bin/fc-cache -s >/dev/null 2>&1 || true
[ -x "$R/usr/local/bin/gtk-update-icon-cache" ] && chroot "$R" /usr/local/bin/gtk-update-icon-cache -q /usr/local/share/icons/Glove || true

say "Mide icons"
# The modern icon theme, the same commit and the same install.sh as the glove-mide-icons
# package of the Debian base (glove-setup-tool.sh).
mide_repo=$(sed -n 's/^mide_icons_repo="\(.*\)"/\1/p' "$SRC/glove-setup-tool.sh")
mide_commit=$(sed -n 's/^mide_icons_commit=\(.*\)/\1/p' "$SRC/glove-setup-tool.sh")
[ -n "$mide_repo" ] && [ -n "$mide_commit" ] || die "no mide-icons commit in glove-setup-tool.sh"
rm -rf "$W/mide"
git init -q "$W/mide"
git -C "$W/mide" fetch -q --depth 1 "$mide_repo" "$mide_commit"
git -C "$W/mide" checkout -q FETCH_HEAD
# install.sh is written for GNU tools (sed -i without a suffix, cp -r keeping the links):
# the GNU ones (gsed, coreutils) go first in its PATH, under their plain names.
mkdir -p "$W/gnu"
for g in /usr/local/bin/gsed $(pkg info -l coreutils | grep -o '/usr/local/bin/g[a-z0-9]*$'); do
    [ -x "$g" ] && ln -sf "$g" "$W/gnu/$(basename "$g" | cut -c2-)"
done
(cd "$W/mide" && PATH="$W/gnu:$PATH" bash ./install.sh -n mide -d "$share/icons" >/dev/null) || die "mide-icons install.sh failed"
for d in mide mide-light mide-dark; do [ -f "$share/icons/$d/index.theme" ] || die "no $d icon theme"; done
for v in mide:Mide mide-light:"Mide Claro" mide-dark:"Mide Escuro"; do
    dir=${v%%:*}
    sed -i '' "s/^Name=.*/Name=${v#*:}/; s/^Comment=.*/Comment=Modern icons from the Mide project (a WhiteSur fork)/" "$share/icons/$dir/index.theme"
    chroot "$R" /usr/local/bin/gtk-update-icon-cache -q "/usr/local/share/icons/$dir" || true
done
mkdir -p "$share/doc/glove-mide-icons"
cp "$W/mide/COPYING" "$W/mide/AUTHORS" "$share/doc/glove-mide-icons/"
rm -rf "$W/mide"

say "Glove OS"
cp -R "$BSD/root/" "$R/"
mkdir -p "$R/boot/images"
install -m 644 "$BSD/boot/logo.png" "$R/boot/images/glove-logo.png"
install -m 644 "$BSD/boot/splash.png" "$R/boot/images/glove-splash.png"
# /etc, /var, /root and /home in memory (rc.initdiskless, from /conf/base).
touch "$R/etc/diskless"
# The first console belongs to the session; the others keep their login.
sed -i '' 's/^\(ttyv0[[:space:]].*\)onifexists/\1off/' "$R/etc/ttys"
sed -i '' 's|im=\\r\\n%s/%m (%h) (%t)|im=\\r\\nGlove OS (%h) (%t)|' "$R/etc/gettytab"
printf '\nGlove OS %s\n\n' "$VERSION" > "$R/etc/issue"
# No message of the day made from the kernel's name at boot.
rm -f "$R/etc/motd"
: > "$R/etc/motd"
rm -f "$R/etc/os-release"
cat > "$R/etc/os-release" <<EOF
NAME="Glove OS"
VERSION="$VERSION"
VERSION_ID="$VERSION"
ID=gloveos
ID_LIKE=freebsd
PRETTY_NAME="Glove OS $VERSION"
HOME_URL="https://fabioaacarneiro.github.io/glove"
EOF
ln -sf ../../etc/os-release "$R/usr/lib/os-release" 2>/dev/null || true

say "Live user"
# zsh, the default shell (as on the Mac), with the starting .zshrc of the Glove OS.
install -m 644 "$SRC/data/glove-os/zshrc" "$R/usr/share/skel/dot.zshrc"
pw -R "$R" useradd -D -s /usr/local/bin/zsh >/dev/null
pw -R "$R" useradd glove -u 1000 -c "Glove" -d /home/glove -m -s /usr/local/bin/zsh -G wheel,video,operator
echo live | pw -R "$R" usermod glove -h 0
mkdir -p "$R/usr/local/etc/sudoers.d" "$R/home/glove/.config/glove"
printf '%%wheel ALL=(ALL:ALL) NOPASSWD: ALL\n' > "$R/usr/local/etc/sudoers.d/glove-live"
chmod 440 "$R/usr/local/etc/sudoers.d/glove-live"
# No welcome assistant and no password when the screen comes back (nobody knows the
# password of the live account, "live").
printf 'welcome_done = true\n\n[energy]\nrequire_password = false\n' > "$R/home/glove/.config/glove/config.toml"
printf 'LANG=pt_BR.UTF-8\n' > "$R/home/glove/.config/glove/environment.conf"
chown -R 1000:1000 "$R/home/glove"
# The account of the login screen: it reaches the graphics cards (video) and may turn the
# computer off (operator), and nothing else.
pw -R "$R" useradd greeter -u 950 -c "Glove login screen" -d /var/cache/glove-greeter -s /usr/sbin/nologin -G video,operator
mkdir -p "$R/var/cache/glove-greeter"
chown 950:950 "$R/var/cache/glove-greeter"

release_dev
rm -f "$R/etc/resolv.conf"

say "Compressed /usr"
# How many entries the installer copies (its progress bar).
find "$R" -xdev | wc -l | tr -d ' ' > "$R/etc/glove/live-files"
# Almost all of the system is under /usr (and the graphics drivers, moved there: they load
# only after it is mounted). It goes into one compressed image, /usr.uzip, which
# /etc/rc.d/glove_usr mounts right after the root; the disc keeps uncompressed only what
# starts the system (loader, kernel, /bin, /sbin, /lib, /etc).
mkdir -p "$R/usr/local/boot"
mv "$R/boot/modules" "$R/usr/local/boot/modules"
ln -s ../usr/local/boot/modules "$R/boot/modules"
makefs -t ffs -B little -o version=2 -o minfree=0 -o label=GLOVE_USR "$W/usr.ufs" "$R/usr"
rm -f "$R/usr.uzip"
mkuzip -A zstd -C 19 -d -s 131072 -j "$(sysctl -n hw.ncpu)" -o "$R/usr.uzip" "$W/usr.ufs" >/dev/null
rm -f "$W/usr.ufs"
chflags -R noschg "$R/usr"
find "$R/usr" -mindepth 1 -maxdepth 1 -exec rm -rf {} +
printf '/usr: %s compressed\n' "$(du -h "$R/usr.uzip" | cut -f1)"

say "Image"
esp=$W/esp.img
rm -rf "$W/esp" "$esp"
# The loader reads /efi/freebsd/loader.env before anything else: graphics mode and black
# text from the first line (only key=value lines: a comment there makes it skip the whole
# file). FAT tells no case apart, so it goes under the same EFI folder, its name in lower
# case; a copy on the disc itself too.
mkdir -p "$W/esp/EFI/BOOT" "$W/esp/EFI/freebsd" "$R/efi/freebsd"
cp "$R/boot/loader.efi" "$W/esp/EFI/BOOT/BOOTX64.EFI"
cp "$BSD/esp/loader.env" "$W/esp/EFI/freebsd/loader.env"
cp "$BSD/esp/loader.env" "$R/efi/freebsd/loader.env"
makefs -t msdos -o fat_type=12 -o sectors_per_cluster=4 -o volume_label=EFISYS -s 4096k "$esp" "$W/esp"
echo "/dev/iso9660/$LABEL / cd9660 ro 0 0" > "$R/etc/fstab"
rm -f "$OUT"
makefs -D -t cd9660 -o rockridge -o label="$LABEL" -o publisher="Glove OS" \
    -o bootimage="i386;$R/boot/cdboot" -o no-emul-boot \
    -o bootimage="i386;$esp" -o no-emul-boot -o platformid=efi \
    "$OUT" "$R"
# USB sticks: a protective MBR and a GPT with the BIOS boot code and the EFI partition
# (the one already inside the ISO) in the system area of the image.
espparam=""
for entry in $(etdump --format shell "$OUT"); do
    eval "$entry"
    if [ "${et_platform:-}" = efi ]; then
        espparam="-p efi::$((et_sectors * 512)):$((et_lba * 2048))"
        break
    fi
done
[ -n "$espparam" ] || die "no EFI boot image in $OUT"
# shellcheck disable=SC2086
mkimg -s gpt --capacity "$(stat -f %z "$OUT")" -b "$R/boot/pmbr" -p freebsd-boot:="$R/boot/isoboot" $espparam -o "$W/hybrid.img"
dd if="$W/hybrid.img" of="$OUT" bs=32k count=1 conv=notrunc 2>/dev/null
rm -f "$W/hybrid.img" "$esp"
sha256 -r "$OUT" | sed "s| .*/| |" > "$OUT.sha256"

say "$(basename "$OUT"): $(du -h "$OUT" | cut -f1)"
