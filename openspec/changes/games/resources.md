# Fontes

Endereços conferidos em 21/12/2026 (todos responderam 200).

## Protocolos (texto oficial e leitura)

- Mouse preso e confinado: https://wayland.app/protocols/pointer-constraints-unstable-v1
- Movimento relativo: https://wayland.app/protocols/relative-pointer-unstable-v1
- Atalhos para o app: https://wayland.app/protocols/keyboard-shortcuts-inhibit-unstable-v1
- Teclado do Xwayland: https://wayland.app/protocols/xwayland-keyboard-grab-unstable-v1
- Repouso: https://wayland.app/protocols/idle-inhibit-unstable-v1
- Tempo de apresentação: https://wayland.app/protocols/presentation-time
- FIFO e tempo de commit (o vsync do Mesa): https://wayland.app/protocols/fifo-v1 e
  https://wayland.app/protocols/commit-timing-v1
- Tipo de conteúdo: https://wayland.app/protocols/content-type-v1
- Sincronia explícita: https://wayland.app/protocols/linux-drm-syncobj-v1
- Sem vsync: https://wayland.app/protocols/tearing-control-v1 (não está no smithay 0.7; os XML ficam no crate
  `wayland-protocols` 0.32, já no Cargo.lock, módulo `wp::tearing_control`)

## Código de referência

- smithay 0.7.0 (a versão do compositor; código em `~/.cargo/registry/src/*/smithay-0.7.0`):
  - `src/wayland/pointer_constraints.rs`, `relative_pointer.rs`, `keyboard_shortcuts_inhibit`,
    `xwayland_keyboard_grab.rs`, `idle_inhibit`, `presentation`, `fifo`, `commit_timing`, `content_type`,
    `drm_syncobj` (com `supports_syncobj_eventfd` e o ponto de aquisição como blocker);
  - `src/backend/drm/surface/gbm.rs`: `vrr_supported`, `vrr_enabled`, `use_vrr`;
  - documentação: https://docs.rs/smithay/0.7.0/smithay/wayland/pointer_constraints/index.html e
    https://docs.rs/smithay/0.7.0/smithay/wayland/drm_syncobj/index.html
- anvil, o compositor de exemplo do smithay (como ligar cada protocolo):
  https://github.com/Smithay/smithay/tree/master/anvil
- gamescope (o que um compositor para jogos faz: scanout, VRR, tearing, mouse relativo):
  https://github.com/ValveSoftware/gamescope

## Ferramentas de verificação (Debian 13, conferidas no apt)

- `wayland-utils` 1.2.0 (`wayland-info`: lista os globais e as versões).
- `vulkan-tools` 1.4.304 (`vkcube`, `vulkaninfo`), `mesa-utils` 9.0.0 (`glxgears`, `eglgears_wayland`).
- `mangohud` 0.7.2 (tempo de cada quadro em arquivo: `MANGOHUD_CONFIG=output_folder=…,log_duration=…`):
  https://github.com/flightlessmango/MangoHud
- `gamemode` 1.8.2: https://github.com/FeralInteractive/gamemode
- `steam-installer` 1:1.0.0.83~ds-3 (contrib, precisa de i386).
- `xwayland` 24.1.6: atende `linux-drm-syncobj-v1` (sincronia explícita a partir da 24.1).
- Driver NVIDIA no Debian 13: `nvidia-driver` 550.163.01 (trixie/non-free). A sincronia explícita do driver NVIDIA
  no Wayland começa na série 555: com o 550, o Glove não pode expor o protocolo para a NVIDIA.
- O cliente de prova `crates/game-probe` (feito na fase 0), que mede o que o compositor entrega.
