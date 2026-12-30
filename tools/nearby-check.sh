#!/bin/bash
# nearby-check.sh DIR: two computers of pretend in a network of their own (nothing goes to the real
# one): a hidden Glove running $APP (default: Preferences > Nearby Devices) and "Quarto", which is
# only glove-nearby. Needs FPRINT_ROOT (see fingerprint-check/reader.sh) and glove-nearby built.
#   nearby-check.sh DIR say ORDER   Quarto obeys (pair, yes, cancel, forget, open, everyone, paired, show, hide, view...),
#                                   and says how it is
# TWO=1: Quarto has a hidden Glove too (DIR.quarto), running $APP2 (default: a text editor), of SIZE2 and SCALE2 (the first: SIZE and GLOVE_SCALE).
# The screen: fingerprint-check/screen.sh DIR do CMD...; stop: fingerprint-check/screen.sh DIR stop
set -eu
here=$(cd "$(dirname "$0")" && pwd); D=$1; bin=${NEARBY:-$here/../../glove-nearby/target/debug}
if [ "${2:-}" = say ]; then
    exec python3 - "$D.quarto/run/glove-nearby.sock" "$3" <<'P'
import json,socket,sys,time
s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); f=s.makefile("rw"); st=json.loads(f.readline()); o=sys.argv[2]
def say(**k): f.write(json.dumps(k)+"\n"); f.flush()
if o=="pair": say(do="pair",id=next(d["id"] for d in st["devices"] if not d["paired"]))
elif o=="yes": say(do="answer",yes=True)
elif o=="cancel": say(do="cancel")
elif o=="forget": say(do="forget",id=next(d["id"] for d in st["devices"] if d["paired"]))
elif o in("left","right","top","bottom"): say(do="place",id=next(d["id"] for d in st["devices"] if d["paired"]),side=o)
elif o in("edge","noedge"): say(do="edge",id=next(d["id"] for d in st["devices"] if d["paired"]),value=o=="edge")
elif o.startswith("keys="): say(do="keys",id=next(d["id"] for d in st["devices"] if d["paired"]),value=o[5:])
elif o.startswith("push="): say(do="push",value=int(o[5:]))
elif o.startswith("lines="): say(do="lines",id=next(d["id"] for d in st["devices"] if d["paired"]),value=int(o[6:]))
elif o in("show","hide","view","noview"): say(do="show" if o in("show","hide") else "view",id=next(d["id"] for d in st["devices"] if d["paired"]),value=o in("show","view"))
elif o in("locked","unlocked"): say(do="locked",value=o=="locked")
elif o in("everyone","paired","nobody"): say(do="visibility",value=o)
s.settimeout(1.2)
try:
    while 1: st=json.loads(f.readline())
except Exception: pass
print(json.dumps({k:st[k] for k in("devices","pairing","last")},ensure_ascii=False))
P
fi
if [ -z "${INSIDE:-}" ]; then exec env INSIDE=1 unshare -Urn --kill-child -pf --mount-proc "$0" "$@"; fi
rm -rf "$D.quarto"; mkdir -p "$D.quarto/run"
ip link set lo up; unshare -n sleep infinity & n=$!; sleep .3
ip link add name va type veth peer name vb netns $n; ip addr add 10.9.0.1/24 dev va; ip link set va up; ip route add default dev va
nsenter -t $n -n sh -c 'ip link set lo up; ip addr add 10.9.0.2/24 dev vb; ip link set vb up; ip route add default dev vb'
if [ -n "${TWO:-}" ]; then
    PATH=$bin:$PATH SIZE=${SIZE2:-1280x800} GLOVE_SCALE=${SCALE2:-} GLOVE_NEARBY_NAME=Quarto APP="glove-nearby & ${APP2:-glove-edit}" NOFINGER=1 \
        nsenter -t $n -n "$here/fingerprint-check/screen.sh" "$D.quarto" app >"$D.quarto.log" 2>&1 &
else XDG_RUNTIME_DIR=$D.quarto/run GLOVE_NEARBY_DIR=$D.quarto/data GLOVE_NEARBY_NAME=Quarto GLOVE_NEARBY_WINDOW=true nsenter -t $n -n "$bin/glove-nearby" >"$D.quarto/log" 2>&1 &
fi
for _ in $(seq 100); do [ -S "$D.quarto/run/glove-nearby.sock" ] && break; sleep .1; done
"$0" "$D" say everyone >/dev/null
export PATH=$bin:$PATH GLOVE_NEARBY_NAME=Sala APP=${APP:-glove-prefs nearby} NOFINGER=1
"$here/fingerprint-check/screen.sh" "$D" app
