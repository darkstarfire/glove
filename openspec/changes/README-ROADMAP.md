# Índice das changes do roadmap Glove OS

As changes abaixo são propostas futuras independentes. A ordem sugerida está no `openspec/ROADMAP-GLOVE-OS.md`.

1. `01-define-glove-system-architecture` — inventário, contratos, fronteiras e regras de migração. **Feita em 12/12/2026** (arquivada; referência em `docs/ARCHITECTURE.md`).
2. `02-glove-init` — congelada em 27/12/2026 (o Glove continua no systemd; ver a proposta).
3. `03-glove-boot` — **feita em 27/12/2026** (arquivada; no Estável na 0.15.261): o tema do GRUB com a cara do Glove.
4. `04-glove-device` — não seguir (arquivada em 27/12/2026).
5. `05-glove-packages` — não seguir (arquivada em 27/12/2026).
6. `06-glove-coreutils` — não seguir (arquivada em 27/12/2026).
7. `glove-ui-android` — proposta de 27/12/2026, para depois do nearby-devices e da globalização: o glove-ui e o Glove Forms no Android, e o APK pelo gcode.
8. `glove-forms-studio` — proposta de 27/12/2026, **a próxima a fazer** (é o RAD; vem antes do nearby-devices): o motor de disposição por regras (como o ConstraintLayout), o desenhador no nível do Android Studio e os modos Código, Dividido e Desenho no `gforms` e no gcode.
9. `fingerprint` — proposta de 28/12/2026: a impressão digital (cadastro em Preferências ▸ Segurança, login, bloqueio e janelas de senha) e a senha da conta em Segurança.
10. `nearby-devices` — **em andamento** (revista em 29/12/2026): encontrar e parear, um teclado e um mouse pela borda, arquivos e área de transferência.
11. `nearby-screens` — separada dela em 29/12/2026, para depois: o monitor virtual e a tela de outro Glove.

## Regra de execução

A presença destas propostas não significa que estejam aprovadas para implementação imediata. O mantenedor deve selecionar uma change por vez. O agente deve inspecionar o repositório e atualizar a proposta antes de codificar se o estado real tiver divergido.

## Glove Code (`gcode`)

O editor de código e a IDE do Glove OS (Glove Code) moram desde 27/12/2026 num repositório próprio,
github.com/fabioaacarneiro/glove-code, com o roteiro e as changes `code-*` em `openspec/` lá.
