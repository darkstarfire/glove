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
sem_global() {
    env -u DISPLAY WAYLAND_DISPLAY=wayland-1 XDG_RUNTIME_DIR="$T/rt" GAME_PROBE_OUT="$T/globals.json" "$G/target/release/game-probe" globals
    if python3 -c "import json,sys;sys.exit(1 if any(g['interface']==sys.argv[1] for g in json.load(open('$T/globals.json'))['globals']) else 0)" "$1"; then
        echo "ok      sem o global $1"; else echo "FALHOU  o global $1 existe"; falhas=$((falhas + 1)); fi
}
# Um probe novo (abrir MODO [full]), em foco (um clique nele), com o ponteiro sobre ele: a
# janela nasce no meio da tela (em tela cheia, o Glove centraliza o quadro pequeno dele).
abrir() {
    rm -f "$T/probe.json"
    env -u DISPLAY WAYLAND_DISPLAY=wayland-1 XDG_RUNTIME_DIR="$T/rt" GAME_PROBE_OUT="$T/probe.json" \
        "$G/target/release/game-probe" "$1" 60 ${2:-} >/dev/null 2>&1 & pids+=($!)
    for _ in $(seq 1 100); do [ -f "$T/probe.json" ] && break; sleep 0.05; done
    sleep 1.5
    ctl "move 640 380" 0.6
    ctl "click" 0.6
}
# A última linha "idle:" do log (o comando de teste "idle MIN").
idle_log() { grep -a "idle: tela acesa" "$T/glove.log" | tail -1 | sed 's/.*idle: //'; }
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

fase2() {
    global zwp_keyboard_shortcuts_inhibit_manager_v1
    # (O zwp_xwayland_keyboard_grab_manager_v1 só aparece para o próprio Xwayland.)
    global zwp_idle_inhibit_manager_v1

    # Em tela cheia: todas as teclas, na hora.
    abrir inhibit-keys full
    igual "teclas: em tela cheia" true "$(campo fullscreen)"
    igual "teclas: valem na hora em tela cheia" true "$(campo keys_active)"
    ctl "key super+tab" 1
    igual "teclas: o jogo recebe Super+Tab" "125,15" "$(campo keys)"
    ctl "key super+esc"
    igual "teclas: Super+Esc devolve os atalhos" false "$(campo keys_active)"
    ctl "move 640 380"
    ctl "click" 0.6
    igual "teclas: um clique no jogo as devolve a ele" true "$(campo keys_active)"
    ctl "key f9" 1
    igual "teclas: o F9 vai para o jogo (o Exposé não abre)" "125,15,125,67" "$(campo keys)"
    igual "teclas: continuam com o jogo" true "$(campo keys_active)"
    fechar

    # Numa janela: só depois do alerta.
    abrir inhibit-keys
    igual "teclas: numa janela, esperam o alerta" false "$(campo keys_active)"
    alerta=$(grep -ac "teclas: glove.GameProbe pede todas; perguntando" "$T/glove.log")
    igual "teclas: o alerta abriu" 1 "$alerta"
    ctl "key enter" 1.5
    igual "teclas: Permitir as dá à janela" true "$(campo keys_active)"
    ctl "key super+tab" 1
    igual "teclas: a janela recebe Super+Tab" "125,15" "$(campo keys)"
    fechar

    # A tela acesa.
    abrir inhibit-idle
    ctl "idle 6"
    igual "repouso: com o pedido, sem protetor" "tela acesa pedida = true, protetor = false, tela apagada = false" "$(idle_log)"
    fechar
    # O app fechou sem desfazer o pedido: a primeira conferência zera o tempo parado.
    ctl "idle 0"
    ctl "idle 6"
    igual "repouso: sem o pedido, o protetor começa" "tela acesa pedida = false, protetor = true, tela apagada = false" "$(idle_log)"
}

# conta EXPRESSÃO: verdadeiro/falso de uma conta com os campos do relatório (Python).
conta() { python3 -c "import json,sys;d=json.load(open('$T/probe.json'));print(str(bool(eval(sys.argv[1],{},d))).lower())" "$1"; }
# quadros MODO [N]: roda o probe até o fim (os modos de quadros terminam sozinhos).
quadros() {
    rm -f "$T/probe.json"
    env -u DISPLAY WAYLAND_DISPLAY=wayland-1 XDG_RUNTIME_DIR="$T/rt" GAME_PROBE_OUT="$T/probe.json" \
        timeout 40 "$G/target/release/game-probe" "$@" >/dev/null 2>&1
}

fase3() {
    global wp_presentation
    global wp_fifo_manager_v1
    global wp_commit_timing_manager_v1
    global wp_content_type_manager_v1

    quadros present 300
    igual "apresentação: 300 quadros respondidos (≥ 297)" true "$(conta 'presented + discarded >= 297')"
    igual "apresentação: quase todos apresentados" true "$(conta 'presented >= 290')"
    igual "apresentação: as horas sempre crescem" true "$(campo times_grow)"
    igual "apresentação: o tempo de um quadro da tela" true "$(conta 'refresh_ns > 0')"

    # Sem o fifo, 60 commits de uma vez virariam um quadro só (59 descartados).
    quadros fifo 60
    igual "fifo: os 60 quadros saem um por um" true "$(conta 'presented >= 57')"
    # Cada um num quadro composto seu (no winit, sem vsync, os quadros vêm mais rápido que a
    # tela; o ritmo de 60 Hz só se vê no DRM).
    igual "fifo: cada um no seu quadro" true "$(conta 'span_ms >= 59 * 1.0')"

    # No winit não há vblank: a hora do quadro é a do fim dele, então pode vir um pouco antes.
    quadros timing
    igual "hora marcada: o quadro sai perto da hora pedida" true "$(conta 'timing_delay_ms is not None and -refresh_ns/1e6 <= timing_delay_ms <= 3*refresh_ns/1e6')"

    abrir content
    ctl windows
    igual "tipo do conteúdo: a janela é um jogo" 1 "$(grep -a 'janela: glove.GameProbe' "$T/glove.log" | tail -1 | grep -c 'tipo \"jogo\"')"
    fechar
}

# A sincronia explícita é do DRM: no winit, o global não existe. Na placa de quem roda,
# "glove --displays" (só lê a placa) diz se ela tem e, se não, por quê.
fase4() {
    sem_global wp_linux_drm_syncobj_manager_v1
    linha=$("$G/target/release/glove" --displays 2>/dev/null | grep -a "Sincronia explícita" | sed 's/^ *//')
    if [ -n "$linha" ]; then echo "ok      a placa daqui: $linha"; else echo "FALHOU  glove --displays não diz a sincronia"; falhas=$((falhas + 1)); fi
    # As fases anteriores continuam valendo com o gancho novo do commit.
    quadros present 60
    igual "apresentação: os quadros continuam saindo" true "$(conta 'presented >= 57')"
}

# O scanout direto é do DRM: aqui só a decisão (os testes do compositor) e a tela cheia
# continuando a funcionar com ela. Na tela de verdade, o log diz "scanout direto (app)".
fase5() {
    if (cd "$G" && cargo test -q -p glove scanout >"$T/testes.log" 2>&1); then
        echo "ok      a decisão do scanout (testes do compositor)"; else echo "FALHOU  testes do scanout"; tail "$T/testes.log"; falhas=$((falhas + 1)); fi
    abrir inhibit-keys full
    igual "tela cheia: a janela continua em tela cheia" true "$(campo fullscreen)"
    fechar
}

# A taxa variável e o page flip são do DRM: aqui, o protocolo dos rasgos e a decisão.
fase6() {
    global wp_tearing_control_manager_v1
    abrir tearing
    ctl windows
    igual "rasgos: a dica async fica na janela" 1 "$(grep -a 'janela: glove.GameProbe' "$T/glove.log" | tail -1 | grep -c 'rasgos true')"
    fechar
    abrir content
    ctl windows
    igual "rasgos: sem a dica, vsync" 1 "$(grep -a 'janela: glove.GameProbe' "$T/glove.log" | tail -1 | grep -c 'rasgos false')"
    fechar
    if (cd "$G" && cargo test -q -p glove vrr >"$T/testes.log" 2>&1); then
        echo "ok      a decisão da taxa variável (testes do compositor)"; else echo "FALHOU  testes da taxa variável"; tail "$T/testes.log"; falhas=$((falhas + 1)); fi
}

# modo_jogo: a última linha "modo jogo:" do log.
modo_jogo() { grep -a "modo jogo:" "$T/glove.log" | tail -1 | sed 's/.*modo jogo: //'; }
fase7() {
    # Uma janela que não é jogo, em tela cheia: sem modo jogo.
    abrir inhibit-idle
    igual "modo jogo: não com uma janela comum" "" "$(modo_jogo)"
    fechar
    abrir content full
    igual "modo jogo: um jogo em tela cheia liga" "ligado (glove.GameProbe)" "$(modo_jogo)"
    ctl "run notify-send Teste Oi" 1.5
    ctl "key f9" 1
    igual "modo jogo: o Exposé desliga, com o aviso guardado" 1 "$(modo_jogo | grep -c '1 avisos guardados')"
    ctl "key esc" 1
    ctl "move 640 380" 0.6
    igual "modo jogo: de volta ao jogo, liga de novo" "ligado (glove.GameProbe)" "$(modo_jogo)"
    fechar
    sleep 0.5
    igual "modo jogo: o jogo fechou, desliga" 1 "$(modo_jogo | grep -c '^desligado')"
}

case $fase in
    1) fase1 ;;
    2) fase2 ;;
    3) fase3 ;;
    4) fase4 ;;
    5) fase5 ;;
    6) fase6 ;;
    7) fase7 ;;
    *) echo "fase $fase: ainda sem verificações"; exit 2 ;;
esac
grep -q "panicked" "$T/glove.log" && { echo "FALHOU  o Glove entrou em pânico"; falhas=$((falhas + 1)); }
[ "$falhas" = 0 ] && echo "fase $fase: tudo certo" || echo "fase $fase: $falhas falha(s)"
[ "$falhas" = 0 ]
