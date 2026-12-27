# Proposta: Evoluir as ferramentas de linha de comando do Glove

> **Não seguir (27/12/2026).** Decidido junto com o congelamento do Glove Init (ver 02-glove-init):
> trocar peças da base do Debian por versões do Glove é imitar o que o Debian já faz bem, com custo
> permanente e sem ganho que o usuário sinta. Se a independência do systemd e do Debian virar
> objetivo do produto, o caminho é outra base (Devuan, ou o Gentoo para uma distribuição própria),
> numa proposta nova.

## Por quê

O Glove pode reduzir dependências e desenvolver ferramentas de sistema próprias em Rust, mas precisa manter compatibilidade com scripts, convenções Unix e ferramentas Linux existentes.

## O Que Muda

- Inventariar utilitários usados pelo Glove e pela geração da ISO.
- Avaliar uutils/coreutils e outras implementações Rust maduras.
- Substituir ferramentas seletivamente, com testes de compatibilidade e fallback.

## Capacidades

### Novas Capacidades

- `glove-coreutils`

### Capacidades Modificadas

- Nenhuma nesta proposta. A integração com capacidades existentes deverá ser identificada após inspeção das specs e do código.

## Fora de escopo

- Implementar automaticamente as demais fases do roadmap.
- Remover componentes Linux existentes sem plano de migração aprovado.
- Alterar a estrutura atual de `glove` e `glove-ui` sem necessidade comprovada.
