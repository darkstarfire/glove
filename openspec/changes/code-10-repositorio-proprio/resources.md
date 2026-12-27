# Fontes

Endereços conferidos em 27/12/2026 (todos responderam 200).

## Separar o histórico
- git filter-repo (levar só `crates/code` com os commits dele para o repositório novo):
  https://github.com/newren/git-filter-repo
- Submódulos (o glove-ui no gcode, e o gcode no Glove se for a escolha): https://git-scm.com/docs/git-submodule

## Pacotes
- Debian (o `.deb` no apt do Glove): https://www.debian.org/doc/manuals/maint-guide/
- Flatpak: https://docs.flatpak.org/en/latest/first-build.html
- AppImage: https://docs.appimage.org/packaging-guide/index.html

## Rodar fora do Glove (Wayland)
- xdg-shell (as janelas e os popups em qualquer compositor): https://wayland.app/protocols/xdg-shell
- xdg-decoration (a moldura: a do compositor ou a do app): https://wayland.app/protocols/xdg-decoration-unstable-v1

## Código de referência
- O próprio Glove: o glove-ui já é um repositório separado (`ui/`, https://github.com/fabioaacarneiro/glove-ui), com
  o mesmo modelo de versões e de submódulo que o gcode vai seguir.
- `crates/code/Cargo.toml` (as dependências de hoje: glove-ui, glove-config e glove-term) e
  `crates/apps` (o binário multicall `glove-apps`, que hoje leva o gcode).
