#!/bin/sh
# CPU audit of the Glove apps: what each app still paints on the CPU (sent to the GPU as
# pictures) and how long a frame takes, in a window as large as one maximized on a 4K screen
# at scale 1.5. Each app runs with GLOVE_CPU_AUDIT (glove-ui: a fixed script of frames drawn
# off screen, nothing shown, nothing sent to the compositor) and writes its report; the
# summary lists the apps by CPU pixels per frame, then the places in the code that paint
# the most.
#
#   tools/cpu-audit/audit.sh [OUT_DIR] [APP...]
#
# Builds glove-apps with line tables (the places in the code have names) in its own target
# folder, so the normal build is left as it is.
set -e
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
OUT=${1:-${TMPDIR:-/tmp}/glove-cpu-audit}
[ $# -gt 0 ] && shift
TARGET=${GLOVE_CPU_AUDIT_TARGET:-$ROOT/target/cpu-audit}
mkdir -p "$OUT"
( cd "$ROOT" && CARGO_PROFILE_RELEASE_STRIP=false CARGO_PROFILE_RELEASE_DEBUG=limited \
    cargo build --release -q -p glove-apps --target-dir "$TARGET" )
B=$TARGET/release
# Apps that do something on their own when opened (record, take a picture, end the
# session, ask for a password, install), only run as part of the session, hand the request
# to the one already open (Notes, Appearance) or need a file (Archive) or are another
# program (the browser, Jangada). gcode is another name of glove-code.
SKIP=" gcode glove-shot glove-logout glove-auth glove-login glove-installer glove-screenrec glove-voicerec glove-notes glove-apptheme glove-archive glove-browser "
if [ $# -gt 0 ]; then
    APPS="$*"
else
    APPS=$(sed -n 's/^pub const APPS: &\[&str\] = &\[\(.*\)\];/\1/p' "$ROOT/crates/apps/src/main.rs" | tr -d '" ' | tr ',' ' ')
fi
for app in $APPS; do
    case "$SKIP" in *" $app "*) continue ;; esac
    rm -f "$OUT/$app.txt"
    # GLOVE_TEST: the apps that would change the system only pretend.
    GLOVE_TEST=1 GLOVE_CPU_AUDIT="$OUT/$app.txt" timeout 120 "$B/$app" > "$OUT/$app.log" 2>&1 || true
    [ -s "$OUT/$app.txt" ] || echo "$app: sem relatório (veja $OUT/$app.log)"
done
python3 "$ROOT/tools/cpu-audit/report.py" "$OUT"
