#!/bin/bash
# check.sh FASE: confere uma fase da mudança "games" do OpenSpec numa sessão oculta
# (Xvfb + o Glove no winit, com o próprio runtime), sem tocar a tela de quem roda.
# Precisa de: cargo build --release -p glove -p game-probe; Xvfb no PATH (ou XVFB=caminho).
# Sai com 0 quando tudo passa; cada verificação imprime "ok" ou "FALHOU".
set -u
fase=${1:?uso: check.sh FASE}
G=$(cd "$(dirname "$0")/../.." && pwd)
T=$(mktemp -d "${TMPDIR:-/tmp}/game-check.XXXXXX")
XVFB=${XVFB:-$(command -v Xvfb)}
[ -x "$XVFB" ] || { echo "falta o Xvfb (XVFB=caminho)"; exit 2; }
for b in glove game-probe; do [ -x "$G/target/release/$b" ] || { echo "falta target/release/$b"; exit 2; }; done
D=:$((70 + RANDOM % 20))
mkdir -p "$T/rt" "$T/home"; chmod 700 "$T/rt"
falhas=0
pids=()
fim() {
    for p in "${pids[@]}"; do kill "$p" 2>/dev/null; done
    sleep 0.3; rm -rf "$T"
}
trap fim EXIT

"$XVFB" "$D" -screen 0 1280x800x24 -nolisten tcp >"$T/xvfb.log" 2>&1 & pids+=($!)
sleep 1
env -u WAYLAND_DISPLAY -u DBUS_SESSION_BUS_ADDRESS DISPLAY="$D" HOME="$T/home" XDG_RUNTIME_DIR="$T/rt" \
    GLOVE_BACKEND=winit GLOVE_DEBUG_CTL=1 LP_NUM_THREADS=2 PATH="$G/target/release:$PATH" \
    dbus-run-session -- "$G/target/release/glove" >"$T/glove.log" 2>&1 & pids+=($!)
for _ in $(seq 1 1000); do [ -S "$T/rt/wayland-1" ] && break; sleep 0.01; done
[ -S "$T/rt/wayland-1" ] || { echo "o Glove não subiu"; tail "$T/glove.log"; exit 1; }
# A sessão assenta (o Bem-vindo abre numa casa nova).
sleep 6

ctl() { echo "$1" >"$T/rt/glove-ctl"; sleep "${2:-0.4}"; }
# campo CAMPO: um valor do relatório do probe (listas com vírgula).
campo() { python3 -c "import json,sys;v=json.load(open('$T/probe.json'))[sys.argv[1]];print(','.join(str(x) for x in v) if isinstance(v,list) else str(v).lower())" "$1"; }
igual() { # igual NOME ESPERADO OBTIDO
    if [ "$2" = "$3" ]; then echo "ok      $1"; else echo "FALHOU  $1: esperado $2, veio $3"; falhas=$((falhas + 1)); fi
}
global() {
    env -u DISPLAY WAYLAND_DISPLAY=wayland-1 XDG_RUNTIME_DIR="$T/rt" GAME_PROBE_OUT="$T/globals.json" "$G/target/release/game-probe" globals
    if python3 -c "import json,sys;sys.exit(0 if any(g['interface']==sys.argv[1] for g in json.load(open('$T/globals.json'))['globals']) else 1)" "$1"; then
        echo "ok      global $1"; else echo "FALHOU  global $1 não existe"; falhas=$((falhas + 1)); fi
}
# Um probe novo, em foco (um clique nele), com o ponteiro no meio dele (a janela nasce no
# meio da tela).
abrir() {
    rm -f "$T/probe.json"
    env -u DISPLAY WAYLAND_DISPLAY=wayland-1 XDG_RUNTIME_DIR="$T/rt" GAME_PROBE_OUT="$T/probe.json" \
        "$G/target/release/game-probe" "$1" 60 >/dev/null 2>&1 & pids+=($!)
    for _ in $(seq 1 100); do [ -f "$T/probe.json" ] && break; sleep 0.05; done
    sleep 1.5
    ctl "move 640 380" 0.6
    ctl "click" 0.6
}
fechar() { kill "${pids[-1]}" 2>/dev/null; unset 'pids[-1]'; sleep 0.5; }

fase1() {
    global zwp_pointer_constraints_v1
    global zwp_relative_pointer_manager_v1

    abrir lock
    igual "lock: preso ao entrar na janela em foco" true "$(campo locked)"
    p0=$(campo pointer)
    for _ in 1 2 3 4 5; do ctl "rel 100 0" 0.15; done
    sleep 0.3
    igual "lock: o jogo soma o relativo" "500.0,0.0" "$(campo rel)"
    igual "lock: o relativo sem aceleração" "500.0,0.0" "$(campo rel_unaccel)"
    igual "lock: o ponteiro não anda" "$p0" "$(campo pointer)"
    ctl "key super+esc"
    igual "lock: Super+Esc solta" false "$(campo locked)"
    ctl "rel 30 0"
    igual "lock: solto, o ponteiro anda" 1 "$(campo motion_events)"
    ctl "click" 0.6
    igual "lock: um clique prende de novo" true "$(campo locked)"
    ctl "key f9" 1
    igual "lock: o Exposé solta" false "$(campo locked)"
    ctl "key esc" 1
    ctl "move 640 380" 0.6
    igual "lock: fechar o Exposé prende de novo" true "$(campo locked)"
    fechar

    abrir confine
    igual "confine: confinado na janela" true "$(campo confined)"
    for _ in 1 2 3 4 5; do ctl "rel 100 0" 0.15; done
    ctl "rel 0 -500"
    sleep 0.3
    igual "confine: encosta no canto, sem sair" "479.0,0.0" "$(campo pointer)"
    igual "confine: não saiu da janela" 0 "$(campo leave)"
    ctl "key super+esc"
    ctl "rel 0 -100"
    igual "confine: Super+Esc solta" false "$(campo confined)"
    igual "confine: solto, sai da janela" 1 "$(campo leave)"
    fechar
}

case $fase in
    1) fase1 ;;
    *) echo "fase $fase: ainda sem verificações"; exit 2 ;;
esac
grep -q "panicked" "$T/glove.log" && { echo "FALHOU  o Glove entrou em pânico"; falhas=$((falhas + 1)); }
[ "$falhas" = 0 ] && echo "fase $fase: tudo certo" || echo "fase $fase: $falhas falha(s)"
[ "$falhas" = 0 ]
