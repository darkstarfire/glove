# Proposta: Criar o Glove Device

> **Não seguir (27/12/2026).** Decidido junto com o congelamento do Glove Init (ver 02-glove-init):
> trocar peças da base do Debian por versões do Glove é imitar o que o Debian já faz bem, com custo
> permanente e sem ganho que o usuário sinta. Se a independência do systemd e do Debian virar
> objetivo do produto, o caminho é outra base (Devuan, ou o Gentoo para uma distribuição própria),
> numa proposta nova.

## Por quê

O Glove pode se beneficiar de uma camada própria de integração e apresentação de dispositivos, mas deve aproveitar os mecanismos maduros do kernel Linux e do userspace em vez de duplicá-los.

## O Que Muda

- Definir um serviço/biblioteca Rust opcional para integrar eventos e metadados de dispositivos.
- Reutilizar uevents, sysfs, devtmpfs, udev/libudev e D-Bus conforme apropriado.
- Estabelecer políticas claras de permissões, hotplug e integração com o desktop.

## Capacidades

### Novas Capacidades

- `glove-device`

### Capacidades Modificadas

- Nenhuma nesta proposta. A integração com capacidades existentes deverá ser identificada após inspeção das specs e do código.

## Fora de escopo

- Implementar automaticamente as demais fases do roadmap.
- Remover componentes Linux existentes sem plano de migração aprovado.
- Alterar a estrutura atual de `glove` e `glove-ui` sem necessidade comprovada.
