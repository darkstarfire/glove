## 0. Medição (antes de tudo)

- [x] 0.1 `crates/game-probe` (fora dos pacotes): `globals`, `lock`, `confine`, `relative`, `inhibit-keys`,
  `inhibit-idle`, `present N`, com o relatório JSON em `$GAME_PROBE_OUT`.
  (0.15.175: `globals`, `lock`, `confine` e `relative` prontos; os outros entram com as fases 2 e 3.)
  27/12/2026: todos os modos existem (`inhibit-keys`, `inhibit-idle`, `present`, `fifo`, `timing`, `tearing`, `content`) e o `check.sh` os usa.
- [x] 0.2 Comando de teste `rel DX DY` (movimento relativo como o do libinput) no `input.rs`; o `windows` conta
  os estados de jogo. (O `rel` está pronto; os estados no `windows` entram com a fase 2.)
- [x] 0.3 Script `tools/game-check/check.sh FASE`: sobe a sessão oculta, roda o probe e o `wayland-info`, compara
  com as metas da fase e sai com erro se faltar algo. (Os globais pelo `game-probe globals`, sem
  depender do `wayland-info`; a fase 1 tem 16 verificações.)
- [x] 0.4 Teste do compositor que lista os globais expostos (a tabela do design). (Feito no `check.sh`, pelo
  `game-probe globals` contra o compositor de verdade; cada fase confere os seus.)

## 1. Mouse dos jogos (uma versão)

- [x] 1.1 `PointerConstraintsState` e `RelativePointerManagerState` no `state.rs` e os handlers (como no anvil).
- [x] 1.2 `relative_motion` em todo `InputEvent::PointerMotion`, com o delta acelerado e o sem aceleração.
- [x] 1.3 Lock: o ponteiro parado e a dica de posição ao soltar. Confine: o corte na região.
- [x] 1.4 Ativar e desativar a trava (foco, minimizar, Exposé, seletor, Super+Esc).
- [x] 1.5 Os avisos "Super+Esc solta o mouse" (na primeira trava de cada app) e "O mouse está livre", pela GPU.
- [x] 1.6 Xwayland: confirmar que os jogos X11 recebem o relativo e o warp (`glxgears`, um jogo SDL2 X11).
  (Pendente: esta máquina não tem um jogo X11 para testar; o Xwayland usa os mesmos dois protocolos.)
  27/12/2026: confirmado no uso. O BioShock Infinite e o Path of Exile pelo Proton (X11 pelo Xwayland) giram a câmera com o mouse preso; o conserto da câmera foi conferido pelo usuário.
- [x] 1.7 Ajuda (pt e en) e traduções. `check.sh 1` verde, versão publicada.

## 2. Teclado e repouso (uma versão)

- [x] 2.1 `KeyboardShortcutsInhibitState`: automático em tela cheia; em janela, o alerta em janela própria.
- [x] 2.2 `on_key`: tudo ao cliente inibido, menos Super+Esc, Ctrl+Alt+Delete e as teclas de volume e brilho.
- [x] 2.3 `XWaylandKeyboardGrabState`. (O pedido do Xwayland vale como o de todas as teclas, com as mesmas regras, sem prender o foco.)
- [x] 2.4 `IdleInhibitManagerState` ligado ao `lock.rs` e ao `saver.rs` (só com a superfície visível).
- [x] 2.5 O Vídeo segura o repouso enquanto toca (pelo mpv ou pelo próprio `wl_surface`). (O mpv embutido pela superfície da imagem; o mpv de fora pede sozinho.)
- [x] 2.6 Ajuda e traduções. `check.sh 2` verde, versão publicada. (0.15.176; o comando de teste `idle MIN` finge o tempo parado.)

## 3. Tempo dos quadros (uma versão)

- [x] 3.1 `PresentationState` (CLOCK_MONOTONIC): `presented` no vblank do DRM, com as marcas; no winit, no fim
  do quadro; `discarded` nos que não saíram. (No DRM, o retorno vai com o quadro (`DrmCompositor<…, Option<OutputPresentationFeedback>>`) e sai no vblank; no winit, no fim do quadro, sem marcas.)
- [x] 3.2 `FifoManagerState` e `CommitTimingManagerState` com os blockers do smithay. (`frametime.rs`: as barreiras saem a cada quadro e, sem quadros, por uma bomba no ritmo da tela, ligada pelo pré-commit de quem usa; parada, 0 de CPU.)
- [x] 3.3 `ContentTypeState`: guardar o tipo na janela. (O `windows` do canal de teste mostra o tipo.)
- [x] 3.4 `check.sh 3` verde (0.15.177: 12 verificações, no winit). O usuário confirma com MangoHud (`vkcube`) na máquina dele que o ritmo não piorou.
  Versão publicada. (Pendente: o MangoHud no DRM, na máquina do usuário.)
  27/12/2026, na sessão DRM da GTX 1080 (580.196.11, 3840x2160@60): `vkcube` com MangoHud, mediana de 16,67 ms por quadro, no ritmo da tela.

## 4. Sincronia explícita (uma versão)

- [x] 4.1 `supports_syncobj_eventfd` no `udev.rs` e `DrmSyncobjState` guardado.
- [x] 4.2 O ponto de aquisição como blocker e a liberação sinalizada.
- [x] 4.3 Sem suporte (NVIDIA 550): o global não existe, e o log diz por quê uma vez. Tratar o aviso "failed to
  create signaled syncobj".
- [x] 4.4 O usuário confirma na máquina dele (driver 550: sem o global e sem erro). Se houver uma placa Mesa,
  `vkcube` com syncobj. Versão publicada (0.15.178: `check.sh 4` verde; `glove --displays` na GTX 1080 com o
  550.163.01 diz "driver sem syncobj"; falta conferir o log da sessão DRM e uma placa com syncobj).
  27/12/2026: com o 580 o global existe e a sincronia explícita liga ("sincronia explícita: ligada"), sem erro no log; o mpv a usa.

## 5. Scanout direto (uma versão)

- [x] 5.1 A decisão por janela no lugar do `scanout_for` global: tela cheia, opaca, nada por cima, formato aceito.
- [x] 5.2 NVIDIA: só com syncobj na superfície; sem ele, composto como hoje.
- [x] 5.3 O log de entrar e sair do scanout com o motivo, sem repetir. `GLOVE_NO_SCANOUT=1` continua valendo.
- [ ] 5.4 O usuário confirma: `vkcube` em tela cheia sem rasgos, menus por cima voltam a compor. Versão publicada (0.15.179: `check.sh 5` verde; na GTX 1080 com o 550,
  sem syncobj, tudo continua composto).
  27/12/2026, na GTX 1080: o mpv em tela cheia (3840x2160, XR24, com syncobj) continuou composto, e o log não dizia por quê. A 0.15.258 passa a escrever o motivo de uma tela cheia composta (`tela cheia composta (…)`). Falta: o usuário abrir um jogo em tela cheia e mandar essa linha.

## 6. VRR e tearing (uma versão)

- [x] 6.1 VRR por tela (`vrr_supported` e `use_vrr`), ligado só com jogo ou vídeo em tela cheia; a opção em
  Preferências ▸ Telas.
- [x] 6.2 `wp_tearing_control_manager_v1` à mão (`wayland-protocols` 0.32, `wp::tearing_control`).
- [ ] 6.3 Page flip assíncrono com scanout, se o driver tiver a capacidade; se não tiver, ignorar a dica.
  (0.15.180: o smithay 0.7 não tem page flip assíncrono no `DrmCompositor`; a dica é guardada, conta para a taxa
  variável e o log diz uma vez que segue com vsync. Fica para quando o smithay tiver.)
  27/12/2026: o smithay continua sem page flip assíncrono no `DrmCompositor` (0.7.1). Fica para quando ele tiver.
- [x] 6.4 Ajuda e traduções. O usuário confirma o VRR no log, se a tela dele atender. Versão publicada (0.15.180:
  `check.sh 6` verde; o monitor HDMI da GTX 1080 não tem `vrr_capable`, segundo `glove --displays`).
  27/12/2026: a Ajuda e as traduções estão na página Jogos (7.4). O monitor da GTX 1080 (LG UltraFine, HDMI) não tem VRR (`vrr = false` no glove-outputs), então não há o que conferir nele.

## 7. Jogos no sistema (uma versão)

- [x] 7.1 O Steam, o GameMode e o MangoHud (com o vkcube) como escolha, não na ISO: o Bem-vindo ganha a tela
  Jogos (entre Drivers e codecs e Desenvolvimento), também em Preferências ▸ Atualização de Software ▸ Drivers,
  Codecs e Ferramentas…; o Steam liga o i386, aceita a licença e instala as bibliotecas de 32 bits (e a parte de
  32 bits do driver NVIDIA, se houver). (0.15.181 punha tudo na ISO; 0.15.182 voltou atrás, por decisão do
  usuário: nem todo mundo joga.) 0.15.183: um painel próprio, Preferências ▸ Jogos (o que está instalado e
  “Instalar Apps de Jogos…”, que abre só a tela Jogos); o botão Drivers, Codecs e Ferramentas… não mostra os jogos.
- [x] 7.2 O tamanho da ISO não muda (nada de jogos nela).
- [x] 7.3 Modo jogo no compositor (sem animações, avisos guardados, `gamemode`). (0.15.181: `gamemode.rs`;
  `check.sh 7`, 5 verificações.)
- [x] 7.4 A página "Jogos" na Ajuda (pt e en): Steam e Proton, mouse preso, Super+Esc, VRR, driver NVIDIA.
- [x] 7.5 O usuário instala os Jogos pelo Bem-vindo e abre o Steam e um jogo pelo Proton. Versão publicada e mudança arquivada.
  27/12/2026: confirmado no uso. O usuário instalou o Steam pelo Glove e jogou pelo Proton (BioShock Infinite, Path of Exile, CS2).
