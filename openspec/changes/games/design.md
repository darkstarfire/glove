## Contexto

O compositor (Rust, smithay 0.7) roda no DRM/KMS (`udev.rs`) na máquina real e no winit dentro do Xvfb na sessão
oculta de testes (`GLOVE_BACKEND=winit`, `GLOVE_DEBUG_CTL=1`). A sessão oculta não tem DRM: tudo que é de
protocolo e de entrada se testa nela; o que é de tela (scanout, VRR, page flip assíncrono, syncobj de verdade) só
na máquina do usuário (GTX 1080, driver 550, 4K a 1,5×), que testa e informa. Regras do projeto valem aqui:
nada de testar na tela do usuário, sem sudo, tudo desenhado pela GPU.

## Quem julga

- `wayland-info`: os globais e as versões, independente do código novo.
- `game-probe` (fase 0): um cliente Wayland pequeno em Rust (wayland-client e wayland-protocols, como o
  `embed.rs` do Vídeo). Ele prende o mouse, soma os deltas relativos, pede para inibir os atalhos e o repouso,
  manda quadros com `wp_presentation_feedback` e escreve um relatório em JSON. O teste do compositor e a sessão
  oculta usam o relatório. Ele só fala o protocolo e não lê nada do compositor por dentro.
- `vkcube`, `glxgears` (Xwayland) e MangoHud na máquina do usuário: o tempo dos quadros e o aspecto.
- O log de sessão (`~/.local/state/glove/session.log`): o compositor registra cada mudança de estado de jogo
  (mouse preso e solto, atalhos inibidos, scanout ligado e desligado por tela, VRR ligado e desligado, tearing).

## Decisões

### Fase 0: o cliente de prova e o comando de teste

- `crates/game-probe`, um binário fora dos pacotes, com subcomandos: `lock`, `confine`, `relative`, `inhibit-keys`,
  `inhibit-idle`, `present N` e `globals`. Cada um escreve o relatório em `$GAME_PROBE_OUT`.
- O comando de teste da sessão oculta ganha `rel DX DY`, um movimento relativo, como o do mouse do libinput. Hoje
  `move` posiciona em pontos absolutos. O `windows` passa a contar também os estados de jogo.

### Fase 1: mouse

- `PointerConstraintsState` e `RelativePointerManagerState` no `state.rs`, ligados como no anvil.
- No `input.rs`, em `InputEvent::PointerMotion`, sempre se manda `relative_motion(delta, delta_unaccel)` ao
  ponteiro antes do movimento absoluto.
- Com uma trava ativa na superfície em foco:
  - **lock**: o ponteiro não se move, e só vai o relativo;
  - **confine**: o ponteiro fica preso à região, cortado a cada movimento.
- A trava se ativa quando o ponteiro está na superfície e ela tem o foco. Ela se desativa ao perder o foco, ao
  minimizar, ao abrir o Exposé ou o seletor de apps, e com Super+Esc.
- Ao soltar com o lock, o ponteiro vai para a dica de posição (`cursor_position_hint`), se o app deu uma.
- Super+Esc solta a trava e mostra o aviso "O mouse está livre". Na primeira trava de cada app, um aviso diz
  "Super+Esc solta o mouse", desenhado pela GPU como os outros avisos (`key_osd`).
- Xwayland: o smithay 0.7 repassa ao Xwayland. Confirmar com `glxgears` e um jogo X11 que usa o
  `XWarpPointer`. A busca pela origem fica nas tarefas.

### Fase 2: teclado e repouso

- `KeyboardShortcutsInhibitState`:
  - a inibição é ativada automaticamente só para janelas em tela cheia;
  - em janela, só depois de o usuário aceitar um alerta (janela própria, como manda a regra dos diálogos);
  - enquanto ativa, o `on_key` passa tudo ao cliente, menos Super+Esc, Ctrl+Alt+Delete (Forçar Encerrar) e as
    teclas de volume e brilho.
- `XWaylandKeyboardGrabState`: o mesmo, para janelas do Xwayland que pedem.
- `IdleInhibitManagerState`: enquanto existir um inibidor numa superfície visível, `lock.rs` não conta o tempo
  para apagar a tela nem para o protetor. O Vídeo novo (libmpv) já pede isso pelo mpv, se o mpv estiver
  ligado ao protocolo. Se não estiver, o Vídeo pede pelo seu próprio `wl_surface`.

### Fase 3: tempo dos quadros

- `PresentationState` com o relógio `CLOCK_MONOTONIC`. No `udev.rs`, no `frame_submitted` (o vblank do DRM),
  `presented` vai com a hora do vblank, a sequência e as marcas `VSYNC`, `HW_CLOCK`, `HW_COMPLETION` e, com
  scanout, `ZERO_COPY`. No winit, com a hora do fim do quadro, sem `VSYNC`.
- `FifoManagerState` e `CommitTimingManagerState`: os blockers do smithay seguram o commit até o próximo vblank
  ou a hora pedida. São eles que deixam o vsync do Mesa sem travar o cliente quando a janela está escondida.
- `ContentTypeState`: o tipo `game` marca a janela para o modo jogo (fase 7) e o VRR (fase 6).

### Fase 4: sincronia explícita

- No `udev.rs`, com o dispositivo de renderização, `supports_syncobj_eventfd(&fd)` decide.
  `DrmSyncobjState::new` fica guardado no estado e é desfeito com a placa.
- O ponto de aquisição vira um blocker do commit (como no anvil). O de liberação é sinalizado quando o buffer
  sai da tela.
- Na NVIDIA com o driver 550, o protocolo não é exposto, e o log diz por quê ("sincronia explícita: driver sem
  suporte"). O aviso "failed to create signaled syncobj" deixa de ser um erro solto.

### Fase 5: scanout direto

- Hoje `scanout_for` desliga o primário e os overlays na NVIDIA. Passa a decidir por janela: uma janela em tela
  cheia, opaca, sem nada por cima (menus, avisos, Dock escondido) e com buffer dmabuf num formato que o plano
  aceita vai ao primário.
- Na NVIDIA, isso só vale se a superfície usa syncobj (fase 4). Sem ele, continua composta, como hoje.
- O cursor continua no plano de cursor.
- O log registra "tela X: scanout direto (app)" ao entrar e "composta (motivo)" ao sair, sem repetir a cada
  quadro.

### Fase 6: VRR e tearing

- VRR:
  - só em telas com `vrr_supported` e só enquanto a janela de cima está em tela cheia e é jogo ou vídeo;
  - na área de trabalho, desligado, porque animações com taxa variável tremem;
  - Preferências ▸ Telas ganha "Taxa de atualização variável: Desligada / Em jogos e vídeos em tela cheia".
- Tearing:
  - implementar `wp_tearing_control_manager_v1` à mão, com os XML do `wayland-protocols` 0.32, porque o smithay
    0.7 não tem;
  - com a dica `async` e em scanout direto, o page flip vai com `DRM_MODE_PAGE_FLIP_ASYNC`, se o driver tiver
    `DRM_CAP_ASYNC_PAGE_FLIP` (e `DRM_CAP_ATOMIC_ASYNC_PAGE_FLIP` no atômico);
  - se não tiver, a dica é ignorada sem erro.

### Fase 7: jogos no sistema

- Os jogos são uma escolha, como as ferramentas de programar (decisão do usuário em 2026-12-22: nem todo mundo
  joga no Glove): a ISO não traz nada de jogos. As Preferências ganham o painel Jogos, com o que está instalado e
  o botão que abre a tela Jogos do Bem-vindo (que também aparece no primeiro uso), com três opções:
  - Steam: `dpkg --add-architecture i386`, a licença aceita pelo debconf, `steam-installer`, `steam-devices` e as
    recomendações do `steam-libs` nomeadas nas duas arquiteturas (o sistema instala sem recomendações); com o
    driver NVIDIA, `nvidia-driver-libs:i386` e `nvidia-vulkan-icd:i386`;
  - GameMode: `gamemode`;
  - MangoHud e vkcube: `mangohud`, `vulkan-tools`, `mesa-vulkan-drivers`.
- Modo jogo no compositor: com uma janela em tela cheia do tipo jogo (ou com a inibição de atalhos ativa):
  - sem animações de janela;
  - avisos guardados para depois;
  - sem a sombra por cima;
  - prioridade do compositor mantida;
  - `gamemode` chamado se estiver instalado.
- A Ajuda ganha a página "Jogos" (pt e en): Steam e Proton, o mouse preso, Super+Esc, VRR, o driver NVIDIA.

## Riscos

- O driver 550 impede as fases 4 e 5 na máquina do usuário. Elas são feitas e testadas nas placas com syncobj
  (Mesa), e na NVIDIA ficam desligadas sozinhas. Uma tela que se apaga ou trava com o scanout é o pior caso: o
  `GLOVE_NO_SCANOUT=1`, que já existe, continua desligando tudo.
- Mouse preso sem saída: Super+Esc é tratado antes de qualquer inibição e não pode ser pedido pelo cliente.

## Ordem e versões

Cada fase vira uma versão (`Glove OS X.Y.Z` + tag), com a Ajuda, as traduções (`tools/i18n.py`) e os testes. As
fases 1 e 2 já tornam a maioria dos jogos jogável. A 5 é a que mais reduz o atraso. As 4 a 6 dependem de
hardware, e o usuário confirma na máquina dele antes de a fase ser dada como feita.
