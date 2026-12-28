# Design: Criar a camada Glove Boot


## Princípio

Começar por integração e gerenciamento de boot, não por um bootloader próprio. O componente `glove-boot` pode inicialmente ser um conjunto de ferramentas Rust que configura, valida e diagnostica uma cadeia UEFI baseada em tecnologias existentes.

## Avaliação técnica

Comparar GRUB, systemd-boot e UKI considerando o estado atual do Glove, suporte a firmware, Secure Boot, dual boot, criptografia, recuperação e manutenção. Não assumir que uma opção é universalmente superior.

## Funcionalidades-alvo

- Inventário de entradas UEFI e artefatos de boot.
- Geração/validação de configuração de entradas.
- Integração com kernel e initramfs.
- Histórico de versões e fallback.
- Diagnóstico de falhas e validação de artefatos.
- Suporte a UKI quando compatível com a estratégia de distribuição.

## Segurança

Assinatura e verificação devem usar ferramentas e formatos estabelecidos. Não implementar criptografia própria. Nunca sobrescrever entradas EFI ou partições sem validação e autorização explícita. Testar em OVMF/QEMU e máquinas virtuais antes de hardware.

## Não objetivos

- Não escrever imediatamente um bootloader UEFI/BIOS completo.
- Não remover GRUB ou outro mecanismo atual sem migração validada.
- Não alterar NVRAM/EFI da máquina do desenvolvedor durante testes comuns.
