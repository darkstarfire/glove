#!/bin/bash
# box.sh CMD...: runs CMD as "root" in a box (bwrap) where pam_glove.so, its helper and the
# PAM services of Glove are installed, with the real fprintd, a virtual reader and a private
# system bus. Nothing leaves the box. The password there is "glove".
# See reader.sh for FPRINT_ROOT. PROFILE=release: the optimized build. KIND=one: the reader that compares one finger at a time. PASSWD: another /etc/passwd. BIND: more arguments for bwrap.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
if [ "${1:-}" = --inside ]; then
    shift
    r=$root/tools/fingerprint-check/reader.sh
    FPRINT_ROOT="" "$r" up "$BOX" "${KIND:-storage}"
    trap 'FPRINT_ROOT="" "$r" down "$BOX"' EXIT
    ln -s "$BOX/bus" /run/dbus/system_bus_socket
    [ -d "$BOX/bin" ] && export PATH=$BOX/bin:$PATH
    . "$BOX/env"
    "$@"
    exit
fi
export BOX=$(mktemp -d)
trap 'rm -rf "$BOX"' EXIT
mkdir -p "$BOX/pam.d" "$BOX/glove" "$BOX/state"
cp "$root/target/${PROFILE:-debug}/libpam_glove.so" "$BOX/glove/pam_glove.so"
cp "$root/target/${PROFILE:-debug}/glove-fingerprint-check" "$BOX/glove/"
printf '#!/bin/sh\n[ "$(tr -d "\\0")" = glove ]\n' >"$BOX/glove/password"; chmod 755 "$BOX/glove/password"
printf 'auth required pam_exec.so quiet expose_authtok /run/dbus/glove/password\nauth required pam_permit.so\naccount required pam_permit.so\nsession required pam_permit.so\n' >"$BOX/pam.d/greetd"
sed 's|/usr/lib/glove/|/run/dbus/glove/|g' "$root/data/pam/glove-login.debian" >"$BOX/pam.d/glove-login"
sed 's|/usr/lib/glove/|/run/dbus/glove/|g; s|^@include common-auth|@include greetd|; /^@include common-/d; /^session/d' "$root/data/pam/polkit-1.debian" >"$BOX/pam.d/polkit-1"
# The real sudo, called by uid 1000 as far as it knows (see user.c): SUDO=1.
sudo=()
if [ -n "${SUDO:-}" ]; then
    cc -shared -fPIC -o "$BOX/glove/user.so" "$root/tools/fingerprint-check/user.c"
    cp /usr/bin/sudo /usr/libexec/sudo/sudoers.so "$BOX/glove/"; chmod 755 "$BOX/glove/sudo"
    echo "Plugin sudoers_policy /run/dbus/glove/sudoers.so" >"$BOX/sudo.conf"
    mkdir -p "$BOX/sudoers.d" "$BOX/bin"
    [ -f "$root/data/sudoers-glove" ] && install -m 440 "$root/data/sudoers-glove" "$BOX/sudoers.d/glove"
    chmod 644 "$BOX/sudo.conf"
    printf '#!/bin/sh\nLD_PRELOAD=/run/dbus/glove/user.so exec /run/dbus/glove/sudo "$@"\n' >"$BOX/bin/sudo"; chmod 755 "$BOX/bin/sudo"
    printf 'Defaults env_reset, !use_pty\n#1000 ALL=(ALL:ALL) ALL\n@includedir /etc/sudoers.d\n' >"$BOX/sudoers"; chmod 440 "$BOX/sudoers"
    # As Debian's common-auth: a wrong password is "wrong", not an error of the system.
    { printf 'auth [success=1 default=ignore] pam_exec.so quiet expose_authtok /run/dbus/glove/password\nauth requisite pam_deny.so\n'; tail -n +2 "$BOX/pam.d/greetd"; } >"$BOX/pam.d/sudo"
    [ -f "$root/data/pam/glove-sudo" ] && sed 's|/usr/lib/glove/|/run/dbus/glove/|g' "$root/data/pam/glove-sudo" >"$BOX/pam.d/glove-sudo"
    cp "$BOX/pam.d/sudo" "$BOX/pam.d/sudo-i"
    for f in glove-terminal glove-terminal-i; do sed 's|/usr/lib/glove/|/run/dbus/glove/|g' "$root/data/pam/$f" >"$BOX/pam.d/$f"; done
    sudo=(--ro-bind "$BOX/sudo.conf" /etc/sudo.conf --ro-bind "$BOX/sudoers" /etc/sudoers --ro-bind "$BOX/sudoers.d" /etc/sudoers.d --tmpfs /run/sudo)
fi
# logind's files: who is at the screen (the box's only account, and this session is local).
mkdir -p "$BOX/logind/seats" "$BOX/logind/sessions"
printf 'ACTIVE=1\nACTIVE_UID=0\n' >"$BOX/logind/seats/seat0"
session=$(sed -n 's|.*/session-\([^/]*\)\.scope.*|\1|p' /proc/self/cgroup | head -1)
echo REMOTE=0 >"$BOX/logind/sessions/${session:-none}"
args=()
[ -n "${FPRINT_ROOT:-}" ] && args=(--overlay-src /usr --overlay-src "$FPRINT_ROOT/usr" --ro-overlay /usr)
bwrap --unshare-user --unshare-pid --uid 0 --gid 0 --dev-bind / / --proc /proc "${args[@]}" --overlay-src /var/lib --tmp-overlay /var/lib --bind "$BOX/state" /var/lib/fprint \
    ${PASSWD:+--ro-bind "$PASSWD" /etc/passwd} --tmpfs /run/systemd --bind "$BOX/logind" /run/systemd --tmpfs /run/dbus --bind "$BOX/glove" /run/dbus/glove --bind "$BOX/pam.d" /etc/pam.d "${sudo[@]}" ${BIND:-} --die-with-parent \
    "$root/tools/fingerprint-check/box.sh" --inside "$@"
