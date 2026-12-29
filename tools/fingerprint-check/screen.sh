#!/bin/bash
# screen.sh DIR login|polkit|sudo|goodix: a hidden Glove (Xvfb) with the login screen or a password
# window, the virtual reader and an enrolled finger of "ana" (root, in polkit). Nothing shows on the real screen.
# goodix: Preferences with a Goodix reader without its driver, and then without its key (the USB
# reader, apt-get, the tool of the key and fprintd are pretended: goodix.py). Needs FPRINT_ROOT.
# app: only the program of $APP, a command line.
#   KIND=one|storage  NOFINGER=1  THEME=classic|modern-dark  SIZE=1920x1080  UILANG=en_US.UTF-8  GPU=1 (the GPU path, emulated)
#   screen.sh DIR do CMD...  drives it: glove-ctl lines ("move X Y", "click", "type x", "key
#                            enter"), "wait S", "shot F.png", "scan SCAN right"
#   screen.sh DIR film SECONDS X Y W H  what changed on that part of the screen, frame by frame
#   screen.sh DIR stop
# FPRINT_ROOT: see reader.sh; Xvfb unpacked there too.
set -u
root=$(cd "$(dirname "$0")/../.." && pwd); D=$1; what=$2; shift 2
case $what in
do) for a in "$@"; do case $a in
        "wait "*) sleep "${a#wait }";;
        "scan "*) python3 -c 'import socket,sys;s=socket.socket(socket.AF_UNIX);s.connect(sys.argv[1]);s.sendall(sys.argv[2].encode())' "$D/reader" "${a#scan }";;
        "shot "*) echo "shot $D/${a#shot }" >"$D/run/glove-ctl"; sleep .7;;
        *) echo "$a" >"$D/run/glove-ctl"; sleep .12;; esac; done; exit;;
film) exec python3 "$root/tools/fingerprint-check/film.py" "$D/fb/Xvfb_screen0" "$@";;
stop) touch "$D/stop"; exit;;
login|polkit|sudo|goodix|app)
    rm -rf "$D"; mkdir -p "$D"; D=$(cd "$D" && pwd)
    # polkit's helper asks for the owner of the process, which in the box is root.
    [ "$what" = polkit ] || export SUDO=1 PASSWD=$root/tools/fingerprint-check/passwd
    if [ "$what" = goodix ]; then
        mkdir -p "$D/usb/1-1"; echo 27c6 >"$D/usb/1-1/idVendor"; echo 55b4 >"$D/usb/1-1/idProduct"; echo "Goodix FingerPrint Device" >"$D/usb/1-1/product"
        l=$FPRINT_ROOT/usr/lib/libfprint-goodix55b4; mkdir -p "$l" "$D/stub"; : >"$l/key.py"; : >"$l/apt-get"
        printf '#!/bin/sh\necho "$@" >>%s/apt.log; sleep 1; case "$*" in *install*) touch %s/driver;; esac\n' "$D" "$D" >"$D/stub/apt-get"
        printf '#!/bin/sh\nsleep 1; [ -e %s/refuse ] && { echo "stop firmware GF3268_RTSEC_APP_10037"; exit 1; }; touch %s/key; echo written\n' "$D" "$D" >"$D/stub/key.py"
        chmod 755 "$D"/stub/*
        export BIND="--ro-bind $D/usb /sys/bus/usb/devices --ro-bind $D/stub/apt-get /usr/bin/apt-get --ro-bind $D/stub/key.py /usr/lib/libfprint-goodix55b4/key.py" NOFINGER=1
    fi
    exec "$root/tools/fingerprint-check/box.sh" "$0" "$D" inside "$what";;
inside) ;;
esac
mode=$1; T=$D; who=ana; [ "$mode" = polkit ] && who=root
mkdir -p "$T/run" "$T/fb" "$T/home/.config/glove"; chmod 700 "$T/run"
[ "${THEME:-}" = classic ] && t= || t="theme = \"${THEME:-modern}\""
printf 'welcome_done = true\n%s\n[appearance]\nsystem_theme = true\n' "$t" >"$T/home/.config/glove/config.toml"
ln -s "$BOX/reader" "$T/reader"
if [ -z "${NOFINGER:-}" ]; then
    fprintd-enroll -f right-index-finger $who >"$T/enroll.log" 2>&1 & p=$!; sleep .6
    for _ in 1 2 3 4 5 6 7 8; do kill -0 $p 2>/dev/null || break; "$0" "$T" do "scan SCAN right"; sleep .15; done; wait $p
fi
if [ "$mode" = goodix ]; then
    kill "$(tail -1 "$BOX/pids")"; sleep .3
    python3 -W ignore "$root/tools/fingerprint-check/goodix.py" "$T" >"$T/goodix.log" 2>&1 &
fi
Xvfb -displayfd 3 -screen 0 ${SIZE:-1280x800}x24 -nolisten tcp -fbdir "$T/fb" 3>"$T/display" >"$T/xvfb.log" 2>&1 & X=$!
for _ in $(seq 50); do [ -s "$T/display" ] && break; sleep .1; done
export DISPLAY=:$(cat "$T/display") LP_NUM_THREADS=2 HOME=$T/home XDG_RUNTIME_DIR=$T/run PATH=$root/target/debug:$PATH LANG=${UILANG:-pt_BR.UTF-8}
export GLOVE_WINIT_SIZE=${SIZE:-1280x800} GLOVE_BACKEND=winit GLOVE_DEBUG_CTL=1 GLOVE_CONFIG_DIR=$T/home/.config/glove
[ -n "${GPU:-}" ] && export GLOVE_GPU_PAINT_SOFTWARE=1
unset WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS GLOVE_GREETER; args=
if [ "$mode" = login ]; then
    python3 -W ignore -u "$root/tools/fingerprint-check/greetd.py" "$T/run/greetd" >"$T/greetd.log" 2>&1 &
    export GREETD_SOCK=$T/run/greetd GLOVE_FINGERPRINT=1 GLOVE_USERS=1; args=--greeter
fi
dbus-run-session -- "$root/target/debug/glove" $args >"$T/glove.log" 2>&1 & G=$!
[ "$mode" = polkit ] && busctl --address="$DBUS_SYSTEM_BUS_ADDRESS" call org.freedesktop.PolicyKit1 /org/freedesktop/PolicyKit1/Authority org.freedesktop.DBus.Mock AddMethod sssss \
    org.freedesktop.PolicyKit1.Authority AuthenticationAgentResponse2 "us(sa{sv})" "" ""
[ "$mode" = login ] || (
    until ls "$T"/run/wayland-? >/dev/null 2>&1; do sleep .1; done; sleep 2.5
    export WAYLAND_DISPLAY=$(basename "$(ls "$T"/run/wayland-? | head -1)")
    # One request after the other, each when "next" is touched.
    export GLOVE_AUTH_MESSAGE="Instalar as atualizações do sistema." GLOVE_AUTH_ACTION=org.example.action GLOVE_AUTH_USER=$who GLOVE_AUTH_NAME="Ana Souza" GLOVE_AUTH_COOKIE=c1 GLOVE_AUTH_SESSION=1
    [ "$mode" = goodix ] && { glove-prefs security >>"$T/prefs.log" 2>&1; exit; }
    [ "$mode" = app ] && { sh -c "$APP" >>"$T/app.out" 2>&1; exit; }
    a=--ask; [ "$mode" = sudo ] && a=--sudo
    while [ ! -e "$T/stop" ]; do
        if [ -e "$T/next" ]; then rm "$T/next"; date +%s.%N >"$T/opened"; glove-auth $a </dev/null >>"$T/auth.out" 2>>"$T/auth.err"; echo "$? $(date +%s.%N)" >>"$T/auth.log"; fi
        sleep .03
    done ) &
while [ ! -e "$T/stop" ] && kill -0 $G 2>/dev/null; do sleep .3; done
kill $G $X 2>/dev/null
