#!/bin/bash
# portal-session.sh [--hidden] [COMMAND...]: a Glove session of its own to test the portals
# (choosing files, sharing the screen), without touching the session of who runs it: its own
# home, runtime folder, D-Bus, xdg-desktop-portal, PipeWire and WirePlumber.
#
#   tools/portal-session.sh                  Glove in a window, and a shell inside its session
#                                            (what it opens talks to that Glove; `exit` ends it)
#   tools/portal-session.sh --hidden CMD...  nothing on the screen (Xvfb): runs CMD and ends
#                                            with its exit code
#
# Uses the programs of target/debug (cargo build -p glove -p glove-portal); BIN=folder uses
# others. GLOVE_SCALE, GLOVE_WINIT_SIZE and GLOVE_FAKE_EXTRA pass on to Glove (see winit.rs).
# Inside, $PORTAL_LOGS has a log of each program, and writing to $GLOVE_CTL drives Glove
# ("shot FILE", "move X Y", "click": see debug_command in input.rs).
set -u

# ---- Inside the private bus: the programs of the session, then the command. ----
if [ "${1:-}" = --inside ]; then
    shift
    pids=()
    end() {
        for p in "${pids[@]}"; do kill "$p" 2>/dev/null; done
        wait "${pids[@]}" 2>/dev/null
    }
    trap end EXIT
    glove >"$PORTAL_LOGS/glove.log" 2>&1 & pids+=($!)
    # The host's display is only for Glove itself.
    unset DISPLAY WAYLAND_DISPLAY
    for _ in $(seq 1 150); do
        for s in "$XDG_RUNTIME_DIR"/wayland-*; do [ -S "$s" ] && export WAYLAND_DISPLAY="${s##*/}"; done
        [ -n "${WAYLAND_DISPLAY:-}" ] && [ -s "$XDG_RUNTIME_DIR/glove-outputs" ] && break
        kill -0 "${pids[0]}" 2>/dev/null || break
        sleep 0.1
    done
    if [ -z "${WAYLAND_DISPLAY:-}" ]; then
        echo "portal-session: Glove did not start:" >&2
        tail -20 "$PORTAL_LOGS/glove.log" >&2
        exit 1
    fi
    pipewire >"$PORTAL_LOGS/pipewire.log" 2>&1 & pids+=($!)
    for _ in $(seq 1 50); do [ -S "$XDG_RUNTIME_DIR/pipewire-0" ] && break; sleep 0.1; done
    # The sound devices and the cameras stay with the session outside (see the conf below).
    # The apps wait for it: a screen shared before it is up is not found by who asked.
    wireplumber -p video-only >"$PORTAL_LOGS/wireplumber.log" 2>&1 & pids+=($!)
    for _ in $(seq 1 100); do wpctl status 2>/dev/null | grep -q WirePlumber && break; sleep 0.1; done
    dbus-update-activation-environment WAYLAND_DISPLAY DISPLAY 2>/dev/null
    /usr/libexec/xdg-desktop-portal -v >"$PORTAL_LOGS/portal.log" 2>&1 & pids+=($!)
    gdbus wait --session --timeout 15 org.freedesktop.portal.Desktop || {
        echo "portal-session: xdg-desktop-portal did not start:" >&2
        tail -20 "$PORTAL_LOGS/portal.log" >&2
        exit 1
    }
    "$@"
    exit $?
fi

# ---- Outside: the folders and the environment. ----
root=$(cd "$(dirname "$0")/.." && pwd)
self=$root/tools/$(basename "$0")
bin=${BIN:-$root/target/debug}
hidden=
[ "${1:-}" = --hidden ] && { hidden=1; shift; }
if [ $# -eq 0 ]; then
    [ -n "$hidden" ] && { echo "usage: portal-session.sh --hidden COMMAND..." >&2; exit 2; }
    set -- "${SHELL:-/bin/bash}"
fi
for b in glove glove-portal glove-chooser; do
    [ -x "$bin/$b" ] || { echo "missing $bin/$b (cargo build -p glove -p glove-portal)" >&2; exit 2; }
done
for c in dbus-run-session gdbus pipewire wireplumber wpctl ${hidden:+Xvfb}; do
    command -v "$c" >/dev/null || { echo "missing $c" >&2; exit 2; }
done

T=$(mktemp -d "${TMPDIR:-/tmp}/glove-portal-session.XXXXXX")
xvfb=
# What was started inside and did not end with the bus: by its runtime folder, which no
# other session has.
sweep() {
    local e
    for e in /proc/[0-9]*/environ; do
        grep -qzxF "XDG_RUNTIME_DIR=$T/run" "$e" 2>/dev/null && kill "$1" "$(basename "${e%/environ}")" 2>/dev/null
    done
}
finish() {
    sweep -TERM
    sleep 0.3
    sweep -KILL
    [ -n "$xvfb" ] && kill "$xvfb" 2>/dev/null
    # The documents portal mounts its files here and takes them out when it ends; if it did
    # not, never delete into them.
    grep -qF " $T/run/doc " /proc/self/mounts && fusermount3 -u "$T/run/doc"
    rm -rf --one-file-system "$T"
}
trap finish EXIT
mkdir -p "$T"/{run/dbus-1/services,logs,home/.config/glove,portals}
chmod 700 "$T/run"
echo 'welcome_done = true' >"$T/home/.config/glove/config.toml"

# No cameras: an app that does not find its screen would get the picture of one instead.
mkdir -p "$T/home/.config/wireplumber/wireplumber.conf.d"
echo 'wireplumber.profiles = { video-only = { hardware.video-capture = disabled } }' \
    >"$T/home/.config/wireplumber/wireplumber.conf.d/no-cameras.conf"

# The portals as a real session has them. The interfaces are the ones Glove declares.
interfaces=$(sed -n 's/.*\[portal\]\\nDBusName=[^\\]*\\nInterfaces=\([^\\]*\)\\n.*/\1/p' "$root/crates/compositor/src/state.rs")
[ -n "$interfaces" ] || { echo "portal-session: no glove.portal in state.rs" >&2; exit 1; }
name=org.freedesktop.impl.portal.desktop.glove
printf '[portal]\nDBusName=%s\nInterfaces=%s\nUseIn=Glove\n' "$name" "$interfaces" >"$T/portals/glove.portal"
{ echo '[preferred]'; echo 'default=none'; tr ';' '\n' <<<"$interfaces" | sed '/./s/$/=glove;/;/^$/d'; } >"$T/portals/glove-portals.conf"
# In the runtime folder: the first one D-Bus looks in, before the services a Glove session
# leaves in the home of the user (which dbus-daemon reads whatever $HOME says).
services=$T/run/dbus-1/services
printf '[D-BUS Service]\nName=%s\nExec=%s\n' "$name" "$bin/glove-portal" >"$services/$name.service"

if [ -n "$hidden" ]; then
    # Xvfb picks a free display and writes its number.
    Xvfb -displayfd 3 -screen 0 1280x800x24 -nolisten tcp 3>"$T/display" >"$T/logs/xvfb.log" 2>&1 & xvfb=$!
    for _ in $(seq 1 50); do [ -s "$T/display" ] && break; sleep 0.1; done
    [ -s "$T/display" ] || { echo "portal-session: Xvfb did not start" >&2; exit 1; }
    screen=(-u WAYLAND_DISPLAY DISPLAY=":$(cat "$T/display")" LP_NUM_THREADS=2)
elif [ -n "${WAYLAND_DISPLAY:-}" ]; then
    case $WAYLAND_DISPLAY in /*) host=$WAYLAND_DISPLAY ;; *) host=$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY ;; esac
    screen=(WAYLAND_DISPLAY="$host")
elif [ -n "${DISPLAY:-}" ]; then
    screen=(XAUTHORITY="${XAUTHORITY:-$HOME/.Xauthority}")
else
    echo "portal-session: no display to open the window on (use --hidden)" >&2
    exit 2
fi

env -u DBUS_SESSION_BUS_ADDRESS -u XDG_CONFIG_HOME -u XDG_DATA_HOME -u XDG_CACHE_HOME -u XDG_STATE_HOME \
    -u PIPEWIRE_REMOTE -u PIPEWIRE_RUNTIME_DIR -u PULSE_SERVER \
    "${screen[@]}" HOME="$T/home" XDG_RUNTIME_DIR="$T/run" PATH="$bin:$PATH" \
    XDG_CURRENT_DESKTOP=Glove XDG_SESSION_TYPE=wayland XDG_DESKTOP_PORTAL_DIR="$T/portals" \
    GLOVE_BACKEND=winit GLOVE_DEBUG_CTL=1 GLOVE_CTL="$T/run/glove-ctl" PORTAL_LOGS="$T/logs" \
    dbus-run-session -- "$self" --inside "$@"
