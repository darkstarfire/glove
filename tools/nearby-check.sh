#!/bin/bash
# nearby-check.sh DIR: two computers of pretend in a network of their own (nothing goes to the real
# one): a hidden Glove running $APP (default: Preferences > Nearby Devices) and "Quarto", which is
# only glove-nearby. Needs FPRINT_ROOT (see fingerprint-check/reader.sh) and glove-nearby built.
#   nearby-check.sh DIR say ORDER   Quarto obeys (pair, yes, cancel, forget, open, everyone, paired),
#                                   and says how it is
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
XDG_RUNTIME_DIR=$D.quarto/run GLOVE_NEARBY_DIR=$D.quarto/data GLOVE_NEARBY_NAME=Quarto GLOVE_NEARBY_WINDOW=true nsenter -t $n -n "$bin/glove-nearby" >"$D.quarto/log" 2>&1 &
for _ in $(seq 40); do [ -S "$D.quarto/run/glove-nearby.sock" ] && break; sleep .1; done
"$0" "$D" say everyone >/dev/null
export PATH=$bin:$PATH GLOVE_NEARBY_NAME=Sala APP=${APP:-glove-prefs nearby} NOFINGER=1
"$here/fingerprint-check/screen.sh" "$D" app
