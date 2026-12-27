# Índice das changes do roadmap Glove OS

As changes abaixo são propostas futuras independentes. A ordem sugerida está no `openspec/ROADMAP-GLOVE-OS.md`.

1. `01-define-glove-system-architecture` — inventário, contratos, fronteiras e regras de migração. **Feita em 12/12/2026** (arquivada; referência em `docs/ARCHITECTURE.md`).
2. `02-glove-init` — PID 1 e supervisão de serviços.
3. `03-glove-boot` — integração UEFI, boot manager, kernel/initramfs, integridade e recuperação.
4. `04-glove-device` — integração de dispositivos usando interfaces Linux existentes.
5. `05-glove-packages` — pacotes, repositórios, assinatura e transações.
6. `06-glove-coreutils` — adoção seletiva de utilitários Rust e compatibilidade Unix.

## Regra de execução

A presença destas propostas não significa que estejam aprovadas para implementação imediata. O mantenedor deve selecionar uma change por vez. O agente deve inspecionar o repositório e atualizar a proposta antes de codificar se o estado real tiver divergido.

## Glove Code (`gcode`)

O editor de código e a IDE do Glove OS (Glove Code) moram desde 27/12/2026 num repositório próprio,
github.com/fabioaacarneiro/glove-code, com o roteiro e as changes `code-*` em `openspec/` lá.
