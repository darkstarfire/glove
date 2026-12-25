# Fontes

Endereços conferidos em 25/12/2026.

- Acesso ao dispositivo:
  - hidraw, documentação do kernel: https://docs.kernel.org/hid/hidraw.html
  - Tabelas de uso HID 1.5 (USB-IF): https://www.usb.org/document-library/hid-usage-tables-15
  - Regras do udev: https://www.freedesktop.org/software/systemd/man/latest/udev.html
  - `/usr/lib/udev/rules.d/60-fido-id.rules` (Debian 13): modelo de regra que lê o descritor por um programa.
- Firmware QMK, documentação oficial:
  - Interface de configuração (raw HID): https://docs.qmk.fm/features/rawhid
  - Códigos das teclas: https://docs.qmk.fm/keycodes
  - Tap dance: https://docs.qmk.fm/features/tap_dance
  - Combos: https://docs.qmk.fm/features/combo
  - Key overrides: https://docs.qmk.fm/features/key_overrides
  - Teclados divididos: https://docs.qmk.fm/features/split_keyboard
  - Gravação: https://docs.qmk.fm/flashing
- Formato das posições das teclas: https://github.com/ijprest/keyboard-layout-editor
- Legendas pelo layout do sistema (libxkbcommon): https://xkbcommon.org/doc/current/
- Gravação do RP2040:
  - Formato UF2: https://github.com/microsoft/uf2
  - Manual do RP2040 (modo de gravação na ROM):
    https://datasheets.raspberrypi.com/rp2040/rp2040-datasheet.pdf
- Mensagens do protocolo: tabela em `design.md`, com as leituras conferidas no silakka54.
- Ferramentas de verificação: `evtest`, `libinput debug-events`, `tools/cpu-audit`.
