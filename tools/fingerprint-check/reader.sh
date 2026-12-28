#!/bin/bash
# The real fprintd with a virtual fingerprint reader (the one libfprint has for its tests), on
# a private bus: nothing of the computer's own fprintd, PAM or fingers is touched, and no
# administrator password is needed.
#
#   reader.sh up DIR [storage]   starts it; DIR/env has the variables to talk to it, and
#                                DIR/reader is the socket of the reader. "storage": a reader
#                                that looks for the finger among all (the other kind compares
#                                one at a time)
#   reader.sh scan DIR CMD...    what the finger does: "SCAN name" (the print called name),
#                                "RETRY 0" (a bad reading), "UNPLUG"
#   reader.sh down DIR           stops it
#
# FPRINT_ROOT: where the packages fprintd, libfprint-2-2 and python3-dbusmock are unpacked
# (dpkg-deb -x), when they are not installed.
set -eu
cmd=$1; mkdir -p "$2"; T=$(cd "$2" && pwd); shift 2
R=${FPRINT_ROOT:-}
case $cmd in
up)
    if [ -n "$R" ]; then
        export LD_LIBRARY_PATH=$R/usr/lib/x86_64-linux-gnu PYTHONPATH=$R/usr/lib/python3/dist-packages
        export GI_TYPELIB_PATH=$R/usr/lib/x86_64-linux-gnu/girepository-1.0:/usr/lib/x86_64-linux-gnu/girepository-1.0
    fi
    kind=FP_VIRTUAL_DEVICE
    [ "${1:-}" = storage ] && kind=FP_VIRTUAL_DEVICE_STORAGE
    export DBUS_SYSTEM_BUS_ADDRESS=unix:path=$T/bus
    cat >"$T/bus.conf" <<END
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig><type>system</type><listen>unix:path=$T/bus</listen><auth>EXTERNAL</auth>
<policy context="default"><allow user="*"/><allow own="*"/><allow send_type="method_call"/><allow send_destination="*" eavesdrop="true"/><allow receive_sender="*"/></policy></busconfig>
END
    wait_for() { for _ in $(seq 100); do busctl --address="$DBUS_SYSTEM_BUS_ADDRESS" status "$1" >/dev/null 2>&1 && return; sleep .05; done; echo "reader.sh: $1 did not start (logs in $T)" >&2; exit 1; }
    mkdir -p "$T/state"; : >"$T/pids"
    dbus-daemon --config-file="$T/bus.conf" --nofork >"$T/bus.log" 2>&1 & echo $! >>"$T/pids"
    for _ in $(seq 100); do [ -S "$T/bus" ] && break; sleep .05; done
    # A polkit that says yes to everything: here nobody asks for passwords.
    python3 -m dbusmock --system --template polkitd >"$T/polkit.log" 2>&1 & echo $! >>"$T/pids"
    wait_for org.freedesktop.PolicyKit1
    busctl --address="$DBUS_SYSTEM_BUS_ADDRESS" call org.freedesktop.PolicyKit1 /org/freedesktop/PolicyKit1/Authority org.freedesktop.DBus.Mock AllowUnknown b true
    env $kind="$T/reader" STATE_DIRECTORY="$T/state" "$R/usr/libexec/fprintd" -t >"$T/fprintd.log" 2>&1 & echo $! >>"$T/pids"
    wait_for net.reactivated.Fprint
    echo "export DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SYSTEM_BUS_ADDRESS GLOVE_FPRINT_SOCK=$T/reader GLOVE_FPRINT_KIND=${1:-one}" >"$T/env"
    ;;
scan)
    python3 - "$T/reader" "$@" <<'END'
import socket, sys, time
for a in sys.argv[2:]:
    s = socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); s.sendall(a.encode()); s.close(); time.sleep(0.05)
END
    ;;
down)
    [ -f "$T/pids" ] && while read -r p; do kill "$p" 2>/dev/null || true; done <"$T/pids"
    rm -f "$T/pids" "$T/bus" "$T/env" "$T/reader"
    ;;
esac
