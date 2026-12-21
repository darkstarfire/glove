## Why

O usuário quer jogar no Glove OS: jogos nativos (SDL, Vulkan, OpenGL), jogos do Steam pelo Proton e jogos antigos
pelo Xwayland. Hoje o compositor atende só os protocolos de apps comuns (conferido em 21/12/2026: `compositor`,
`shm`, `dmabuf`, `seat`, `xdg_shell`, `xdg_decoration`, `kde_decoration`, `xdg_activation`, `viewporter`,
`fractional_scale`, `cursor_shape`, `pointer_gestures`, `data_device`, `output`, `xwayland_shell`). Faltam:

- **Mouse preso e relativo**: um jogo em primeira pessoa não consegue prender o mouse nem receber o movimento
  relativo. O ponteiro escapa da janela e para na borda da tela, e a câmera trava.
- **Sincronia explícita**: na NVIDIA, os buffers dos apps não têm fence implícita. Por isso o Glove compõe sempre
  todas as janelas (`udev.rs`, `scanout_for`), e um jogo em tela cheia paga a composição e o atraso de um quadro
  a mais. O log de sessão mostra "failed to create signaled syncobj".
- **Imagem direto na tela**: sem a sincronia explícita, um jogo em tela cheia não vai direto ao plano primário.
- **Ritmo e atraso**: não há `presentation-time`, `fifo`, `commit-timing`, tearing-control nem VRR. Jogos e
  camadas de tradução (DXVK, VKD3D, o WSI do Mesa) não sabem quando o quadro saiu e não podem desligar o vsync.
- **Detalhes de jogo**: um jogo não consegue receber a tecla Super nem atalhos (`keyboard-shortcuts-inhibit`,
  `xwayland-keyboard-grab`) e não impede o protetor de tela (`idle-inhibit`). Também não há Steam nem ferramentas
  de jogo na ISO.

O smithay 0.7, usado pelo compositor, já traz quase tudo (`pointer_constraints`, `relative_pointer`,
`drm_syncobj`, `presentation`, `fifo`, `commit_timing`, `content_type`, `keyboard_shortcuts_inhibit`,
`xwayland_keyboard_grab`, `idle_inhibit` e o VRR em `DrmSurface`). Só o tearing-control não existe nele.

## What Changes

A mudança é feita em fases. Cada fase sai numa versão própria do Glove OS, testada e publicada antes da próxima:

1. **Mouse dos jogos**: `zwp_pointer_constraints_v1` (prender e confinar) e `zwp_relative_pointer_manager_v1`
   (movimento relativo, sem aceleração no campo `unaccel`). O Xwayland usa os dois para os jogos X11. Um aviso
   do Glove diz como soltar o mouse (Super+Esc), e o mouse se solta sozinho ao trocar de janela.
2. **Teclado e repouso dos jogos**:
   - `zwp_keyboard_shortcuts_inhibit_manager_v1`: o jogo em foco recebe Super, Alt+Tab e os atalhos do Glove.
     Super+Esc sempre devolve o controle, e um aviso aparece na primeira vez.
   - `zwp_xwayland_keyboard_grab_manager_v1`: o mesmo para os jogos do Xwayland.
   - `zwp_idle_inhibit_manager_v1`: enquanto um app pede, a tela não apaga e o protetor não entra (vídeos
     também usam isso).
3. **Tempo dos quadros**: `wp_presentation` (quando o quadro saiu de verdade na tela), `wp_fifo_manager_v1` e
   `wp_commit_timing_manager_v1` (o vsync do Mesa sem travar o jogo) e `wp_content_type_manager_v1` (o compositor
   sabe que a janela é um jogo).
4. **Sincronia explícita**: `wp_linux_drm_syncobj_manager_v1`, exposto só quando a placa atende
   (`supports_syncobj_eventfd`). O compositor espera o ponto de aquisição antes de usar o buffer e sinaliza o de
   liberação. Na NVIDIA isso exige o driver 555 ou mais novo. Com o 550 do Debian 13, o protocolo não aparece e
   tudo continua como hoje.
5. **Imagem direto na tela**: uma janela em tela cheia, opaca e sem nada por cima vai ao plano primário (scanout
   direto). Na NVIDIA só com sincronia explícita; sem ela, continua composta. O Glove mede e registra quando cada
   tela está em scanout.
6. **VRR e sem vsync**:
   - VRR (FreeSync/G-Sync compatível) nas telas que atendem, ligado só para a janela em tela cheia que é jogo ou
     vídeo, com a opção em Preferências ▸ Telas;
   - `wp_tearing_control_v1`, que não está no smithay 0.7 e é implementado no Glove com page flip assíncrono do
     DRM, quando a placa atende.
7. **Jogos no sistema**: Steam (`steam-installer`, com i386 habilitado), `gamemode`, `mangohud` e `vulkan-tools`
   na ISO ou como opção do instalador; a página "Jogos" na Ajuda; um modo jogo no compositor (tela cheia sem
   animações, avisos adiados, sem efeitos por cima).

## Pronto quando

O que conta como pronto em cada fase, medido sem olhar o código novo:

- **Protocolos**: `wayland-info` (pacote wayland-utils) lista, na sessão oculta, os globais de cada fase com as
  versões esperadas (tabela no design). Um teste automático do compositor confere a mesma lista.
- **Mouse**: o cliente de prova `game-probe` (feito nesta mudança) prende o mouse e recebe pelo menos 99% do
  movimento enviado pela sessão oculta como relativo (a soma dos deltas bate com a soma enviada, ±1 ponto). O
  ponteiro não sai da janela enquanto está preso. Super+Esc solta em menos de 1 quadro.
- **Teclado**: com o atalho inibido, a tecla Super chega ao `game-probe` e o Glove não abre a Busca Rápida. Com
  Super+Esc, o Glove volta a responder.
- **Repouso**: com `idle-inhibit` ativo, o protetor não entra depois do tempo configurado. Sem ele, entra.
- **Tempo**: o `game-probe` recebe `presented` para pelo menos 99% dos quadros enviados, e o tempo informado bate
  com o relógio do compositor (±1 ms, CLOCK_MONOTONIC).
- **Sincronia e scanout** (máquina do usuário, que testa e informa; ver design):
  - numa placa com syncobj, `vkcube` em tela cheia aparece no log como "scanout direto", sem quadros rasgados;
  - na NVIDIA com o 550, o protocolo não é exposto e nada muda.
- **VRR**: numa tela que atende, o log mostra VRR ligado com um jogo em tela cheia e desligado ao sair dele.
- **Regressão**: os testes do compositor passam, a sessão oculta abre os apps de sempre, e o `gpu-audit` e o
  `cpu-audit` não pioram.

## Fora do escopo

- O próprio gamescope e um compositor separado só para jogos (o gamescope não está no Debian 13).
- Controles (gamepads): já funcionam pelo kernel e pelo SDL, sem o compositor.
- HDR e gerenciamento de cor (`color-management-v1`): ficam para uma mudança própria.
- Trocar o driver NVIDIA do Debian 13 pelo 555 ou mais novo: o Glove só detecta e avisa, não instala.
- Glove OS BSD (congelado).

## Capabilities

### New Capabilities

- `games`: o que o Glove oferece aos jogos: mouse preso e relativo, atalhos e repouso, tempo dos quadros,
  sincronia explícita, scanout direto, VRR e tearing, e o Steam no sistema.

### Modified Capabilities

- Nenhuma.

## Impact

- Compositor:
  - `state.rs` (estados novos);
  - `handlers/` (os handlers dos protocolos novos);
  - `input.rs` (deltas relativos e Super+Esc);
  - `lock.rs` e `saver.rs` (idle-inhibit);
  - `udev.rs` (syncobj, scanout, VRR e page flip assíncrono);
  - `shell.rs` (modo jogo).
- Cliente de prova novo: `crates/game-probe` (não vai para os pacotes).
- ISO e pacotes:
  - `data/iso/package-lists/glove.list.chroot`, com i386 habilitado no build da ISO;
  - `glove-setup-tool.sh` (recomendados).
- Preferências ▸ Telas (VRR) e a Ajuda (página Jogos, pt e en).
