#!/bin/sh
# Glove OS BSD: the packages of Glove for pkg(8), from the built tree (cargo build --release):
#   glove-VERSION.pkg            Glove itself: the session, the apps, the login service and
#                                the boot services, the repository of Glove (its updates)
#   glove-mide-icons-1.0.pkg     the Mide icon theme (the modern alternative to Glove's icons)
# The image installs both (bsd/build-image.sh), and the CI publishes them in the pkg
# repository of Glove, signed: "pkg upgrade" brings every new version.
# Runs on FreeBSD:
#   sh bsd/make-packages.sh OUT_DIR
# GLOVE_MAINTAINER: the maintainer in the packages (by default, glove@localhost).
# GLOVE_PKG_REPO=1: the package brings the repository of Glove (only when it is published).
# GLOVE_PKG_ROOT: the system the dependencies are read from (the image being built; by
# default, this one).
set -eu

SRC=$(cd "$(dirname "$0")/.." && pwd)
BSD=$SRC/bsd
OUT=$(mkdir -p "${1:?out dir}" && cd "$1" && pwd)
B=$SRC/target/release
VERSION=$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$SRC/Cargo.toml" | head -1)
MAINTAINER=${GLOVE_MAINTAINER:-glove@localhost}
WWW=https://fabioaacarneiro.github.io/glove
S=$(mktemp -d /tmp/glove-pkg.XXXXXX)
trap 'rm -rf "$S"' EXIT

die() { printf 'make-packages: %s\n' "$*" >&2; exit 1; }
[ "$(uname -s)" = FreeBSD ] || die "this runs on FreeBSD"
[ -n "$VERSION" ] || die "no version in $SRC/Cargo.toml"
for b in glove glove-apps glove-portal glove-chooser glove-art glove-greetd; do
    [ -x "$B/$b" ] || die "missing $B/$b (cargo build --release)"
done

# The plist of a staged prefix: every file and link, relative to /usr/local.
plist() {
    (cd "$1/usr/local" && find . \( -type f -o -type l \) | sed 's|^\./||' | sort)
}

pkg_query() {
    if [ -n "${GLOVE_PKG_ROOT:-}" ]; then pkg -c "$GLOVE_PKG_ROOT" query "$@"; else pkg query "$@"; fi
}

# The dependencies (name, origin and version of what is installed there) of the packages
# marked "glove" in bsd/packages.txt: what Glove itself needs to run.
deps() {
    printf 'deps: {\n'
    awk '$2 == "glove" { print $1 }' "$BSD/packages.txt" | while read -r p; do
        pkg_query '  "%n": { origin: "%o", version: "%v" }' "$p" || die "$p is not installed (pkg install $p)"
    done
    printf '}\n'
}

# --- glove ------------------------------------------------------------------------------
G=$S/glove
P=$G/usr/local
mkdir -p "$P/bin" "$P/sbin" "$P/etc/rc.d" "$P/etc/pam.d" "$P/etc/pkg/repos" "$P/share/glove" \
    "$P/share/wayland-sessions" "$P/share/glib-2.0/schemas" "$P/share/glove/wallpapers" "$P/share/doc/glove"
install -m 755 "$B/glove" "$B/glove-apps" "$B/glove-portal" "$B/glove-chooser" "$P/bin/"
install -m 755 "$SRC/data/glove-session" "$P/bin/glove-session"
for a in $(sed -n 's/^ *"\(glove-[a-z]*\)" => .*/\1/p' "$SRC/crates/apps/src/main.rs" | sort); do
    ln -sf glove-apps "$P/bin/$a"
done
# The login service runs as root (rc.d/glove_login).
install -m 755 "$B/glove-greetd" "$P/sbin/"
install -m 555 "$BSD"/rc.d/glove_* "$P/etc/rc.d/"
# The helpers that run as root (Bluetooth, removable media) and their sudo rules.
mkdir -p "$P/libexec" "$P/etc/sudoers.d"
install -m 555 "$BSD/libexec/glove-bluetooth" "$BSD/libexec/glove-media" "$P/libexec/"
install -m 440 "$BSD/sudoers.d/glove-bluetooth" "$BSD/sudoers.d/glove-media" "$P/etc/sudoers.d/"
# USB drives, SD cards and discs mount by themselves (devd calls glove-media).
mkdir -p "$P/etc/devd"
install -m 644 "$BSD/devd/glove-media.conf" "$P/etc/devd/"
# Unlocking the screen and the login screen check the password (OpenPAM reads
# /usr/local/etc/pam.d too); the login screen also wants the account usable.
printf '# Glove screen unlock\nauth\t\trequired\tpam_unix.so\t\tno_warn try_first_pass\naccount\t\trequired\tpam_unix.so\n' > "$P/etc/pam.d/glove"
printf '# Glove login screen\nauth\t\trequired\tpam_unix.so\t\tno_warn try_first_pass\naccount\t\trequired\tpam_nologin.so\naccount\t\trequired\tpam_unix.so\n' > "$P/etc/pam.d/glove-login"
# The repository of Glove, signed with its key (the updates of Glove come from it; the
# rest of the system, from the repositories of the base system). Only when the CI
# publishes it (GLOVE_PKG_REPO=1, with the signing key): an enabled repository that is not
# there stops every pkg install and upgrade.
install -m 644 "$BSD/keys/glove-pkg.pub" "$P/share/glove/glove-pkg.pub"
if [ -n "${GLOVE_PKG_REPO:-}" ]; then
    cat > "$P/etc/pkg/repos/Glove.conf" <<EOF
# The repository of Glove OS: Glove and its icons (the rest comes from the base system's).
Glove: {
  url: "$WWW/bsd/\${ABI}",
  signature_type: "pubkey",
  pubkey: "/usr/local/share/glove/glove-pkg.pub",
  enabled: yes,
  priority: 10
}
EOF
fi
sed "s|^Exec=.*|Exec=/usr/local/bin/glove-session|" "$SRC/data/glove.desktop" > "$P/share/wayland-sessions/glove.desktop"
install -m 644 "$SRC/data/glib/90_glove.gschema.override" "$P/share/glib-2.0/schemas/"
"$B/glove-art" icons "$P/share/icons/Glove" >/dev/null
install -m 644 "$SRC"/data/wallpapers/*.png "$P/share/glove/wallpapers/"
install -m 644 "$SRC/README.md" "$SRC/LICENSE" "$P/share/doc/glove/"
# The base system's license notices stay where they are (/COPYRIGHT and the licenses of
# each package in /usr/local/share/licenses); this says where.
printf 'Glove OS is built on a BSD operating system. Its copyright and license notices are\nin /COPYRIGHT; those of each package, in /usr/local/share/licenses.\n' > "$P/share/doc/glove/BSD-NOTICES"

{
    cat <<EOF
name: glove
version: "$VERSION"
origin: "x11-wm/glove"
comment: "Glove: the desktop of Glove OS"
www: "$WWW"
maintainer: "$MAINTAINER"
prefix: /usr/local
licenselogic: single
licenses: [ "GPLv3" ]
categories: [ "x11-wm" ]
desc: <<EOD
Glove, the desktop of Glove OS: a Wayland compositor with the menu bar, the Dock and
the Finder of the classic Mac OS X, its apps (Preferences, Terminal, Activity Monitor,
Help and the others), the login screen and the installer.
EOD
EOF
    deps
    cat <<'EOF'
scripts: {
  post-install: <<EOD
/usr/local/bin/glib-compile-schemas /usr/local/share/glib-2.0/schemas >/dev/null 2>&1 || true
/usr/local/bin/gtk-update-icon-cache -q -f /usr/local/share/icons/Glove >/dev/null 2>&1 || true
# The account of the login screen: it reaches the graphics cards (video) and may turn
# the computer off (operator), and nothing else.
if ! pw usershow greeter >/dev/null 2>&1; then
  pw useradd greeter -u 950 -c "Glove login screen" -d /var/cache/glove-greeter -s /usr/sbin/nologin -G video,operator
fi
mkdir -p /var/cache/glove-greeter
chown greeter:greeter /var/cache/glove-greeter
# The devd rule of glove-media (USB drives): a running devd reads it again.
if service devd status >/dev/null 2>&1; then service devd restart >/dev/null 2>&1 || true; fi
EOD
  post-deinstall: <<EOD
/usr/local/bin/glib-compile-schemas /usr/local/share/glib-2.0/schemas >/dev/null 2>&1 || true
EOD
}
EOF
} > "$S/glove.ucl"
plist "$G" > "$S/glove.plist"
pkg create -M "$S/glove.ucl" -p "$S/glove.plist" -r "$G" -o "$OUT"

# --- glove-mide-icons -------------------------------------------------------------------
# The same commit and the same install.sh as the glove-mide-icons package of the Debian
# base (glove-setup-tool.sh).
mide_repo=$(sed -n 's/^mide_icons_repo="\(.*\)"/\1/p' "$SRC/glove-setup-tool.sh")
mide_commit=$(sed -n 's/^mide_icons_commit=\(.*\)/\1/p' "$SRC/glove-setup-tool.sh")
mide_version=$(sed -n 's/^mide_icons_version=\(.*\)/\1/p' "$SRC/glove-setup-tool.sh")
[ -n "$mide_repo" ] && [ -n "$mide_commit" ] && [ -n "$mide_version" ] || die "no mide-icons commit in glove-setup-tool.sh"
M=$S/mide
icons=$M/usr/local/share/icons
mkdir -p "$icons" "$M/usr/local/share/doc/glove-mide-icons"
git init -q "$S/mide-src"
git -C "$S/mide-src" fetch -q --depth 1 "$mide_repo" "$mide_commit"
git -C "$S/mide-src" checkout -q FETCH_HEAD
# install.sh is written for GNU tools (sed -i without a suffix, cp -r keeping the links):
# the GNU ones (gsed, coreutils) go first in its PATH, under their plain names.
mkdir -p "$S/gnu"
for g in /usr/local/bin/gsed $(pkg info -l coreutils | grep -o '/usr/local/bin/g[a-z0-9]*$'); do
    [ -x "$g" ] && ln -sf "$g" "$S/gnu/$(basename "$g" | cut -c2-)"
done
(cd "$S/mide-src" && PATH="$S/gnu:$PATH" bash ./install.sh -n mide -d "$icons" >/dev/null) || die "mide-icons install.sh failed"
# The names in the Preferences list (without Apple names in the description); the caches
# are made where the package is installed.
for v in mide:Mide mide-light:"Mide Claro" mide-dark:"Mide Escuro"; do
    dir=${v%%:*}
    [ -f "$icons/$dir/index.theme" ] || die "no $dir icon theme"
    sed -i '' "s/^Name=.*/Name=${v#*:}/; s/^Comment=.*/Comment=Modern icons from the Mide project (a WhiteSur fork)/" "$icons/$dir/index.theme"
    rm -f "$icons/$dir/icon-theme.cache"
done
cp "$S/mide-src/COPYING" "$S/mide-src/AUTHORS" "$M/usr/local/share/doc/glove-mide-icons/"
printf 'mide-icons %s\nfrom %s (a fork of WhiteSur by Vince Liuice, GPL-3.0)\n' "$mide_commit" "$mide_repo" > "$M/usr/local/share/doc/glove-mide-icons/SOURCE"
cat > "$S/mide.ucl" <<EOF
name: glove-mide-icons
version: "$mide_version"
origin: "x11-themes/glove-mide-icons"
comment: "Mide icon theme for Glove (modern alternative)"
www: "$mide_repo"
maintainer: "$MAINTAINER"
prefix: /usr/local
licenselogic: single
licenses: [ "GPLv3" ]
categories: [ "x11-themes" ]
desc: <<EOD
The mide-icons theme from the Mide project, a fork of the WhiteSur icon theme by Vince
Liuice (GPL-3.0) without Apple artwork: Mide, Mide Claro and Mide Escuro. Glove offers
it in Preferences > Appearance as the modern alternative to its own icons.
EOD
scripts: {
  post-install: <<EOD
for t in mide mide-light mide-dark; do
  /usr/local/bin/gtk-update-icon-cache -q -f /usr/local/share/icons/\$t >/dev/null 2>&1 || true
done
EOD
  pre-deinstall: <<EOD
rm -f /usr/local/share/icons/mide/icon-theme.cache /usr/local/share/icons/mide-light/icon-theme.cache /usr/local/share/icons/mide-dark/icon-theme.cache
EOD
}
EOF
plist "$M" > "$S/mide.plist"
pkg create -M "$S/mide.ucl" -p "$S/mide.plist" -r "$M" -o "$OUT"

ls -l "$OUT"
