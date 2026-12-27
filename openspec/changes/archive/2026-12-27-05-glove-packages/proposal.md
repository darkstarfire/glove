# Proposta: Criar o Glove Packages

> **Não seguir (27/12/2026).** Decidido junto com o congelamento do Glove Init (ver 02-glove-init):
> trocar peças da base do Debian por versões do Glove é imitar o que o Debian já faz bem, com custo
> permanente e sem ganho que o usuário sinta. Se a independência do systemd e do Debian virar
> objetivo do produto, o caminho é outra base (Devuan, ou o Gentoo para uma distribuição própria),
> numa proposta nova.

## Por quê

Uma plataforma Glove com mais componentes próprios pode futuramente precisar de uma camada própria de gerenciamento e integração de pacotes, mas deve preservar o ecossistema e os formatos de distribuição existentes durante a transição.

## O Que Muda

- Especificar metadados, repositórios, assinaturas, dependências e transações.
- Avaliar um frontend/serviço próprio sobre APT/dpkg antes de propor um formato novo.
- Definir rollback, atualização segura e integração com ISO.

## Capacidades

### Novas Capacidades

- `glove-packages`

### Capacidades Modificadas

- Nenhuma nesta proposta. A integração com capacidades existentes deverá ser identificada após inspeção das specs e do código.

## Fora de escopo

- Implementar automaticamente as demais fases do roadmap.
- Remover componentes Linux existentes sem plano de migração aprovado.
- Alterar a estrutura atual de `glove` e `glove-ui` sem necessidade comprovada.
