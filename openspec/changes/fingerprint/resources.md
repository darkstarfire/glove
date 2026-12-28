# Fontes

Endereços conferidos em 28/12/2026.

- fprintd (cadastro e conferência pelo D-Bus):
  - Interface Device: https://fprint.freedesktop.org/fprintd-dev/Device.html
  - Interface Manager: https://fprint.freedesktop.org/fprintd-dev/Manager.html
  - Código e simulações usadas nos testes dele: https://gitlab.freedesktop.org/libfprint/fprintd
  - Leitores que o libfprint conhece: https://fprint.freedesktop.org/supported-devices.html
- PAM:
  - pam_fprintd(8): https://manpages.debian.org/trixie/libpam-fprintd/pam_fprintd.8.en.html
  - A conversa: https://www.man7.org/linux/man-pages/man3/pam_conv.3.html
  - `/usr/share/pam-configs/` do pacote `libpam-fprintd` 1.94.5-2: o perfil dele vem desligado (`Default: no`).
- greetd:
  - Protocolo: https://manpages.debian.org/trixie/greetd/greetd-ipc.7.en.html
  - Configuração: https://manpages.debian.org/trixie/greetd/greetd.5.en.html
- polkit:
  - Agentes: https://www.freedesktop.org/software/polkit/docs/latest/polkit-agents.html
  - pkexec: https://www.freedesktop.org/software/polkit/docs/latest/pkexec.1.html
- O leitor do L14 (Goodix 27c6:55b4):
  - Driver (LGPL-2.1; versão vista: v1.94.100.m11, de 18/12/2026): https://github.com/TheWeirdDev/libfprint-goodix55b4-milan
  - Relatos por aparelho: https://github.com/jedbillyb/linux-fingerprint-drivers
- Referência do fluxo: Windows 11, Configurações ▸ Contas ▸ Opções de entrada ▸ Reconhecimento de impressão digital
  (só o fluxo; o desenho é do Glove).
- No repositório: `crates/auth/src/main.rs`, `crates/login/src/greetd.rs`, `crates/compositor/src/lock.rs`,
  `crates/prefs/src/contas.rs`, `ui/crates/ui/src/admin.rs`, `ui/crates/config/src/senha.rs`.
