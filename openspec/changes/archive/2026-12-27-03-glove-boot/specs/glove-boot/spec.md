# Delta for glove-boot

## ADDED Requirements

### Requirement: Boot chain clarity

A documentação MUST distinguir firmware UEFI, boot manager, bootloader, kernel, initramfs e init.

#### Scenario: Expected behavior

Cada etapa MUST ter responsabilidade, formato de entrada/saída e estratégia de falha documentados.

### Requirement: Boot entry management

As ferramentas Glove Boot MUST permitir gerenciar entradas suportadas sem destruir entradas de outros sistemas.

#### Scenario: Expected behavior

Quando uma atualização criar uma nova entrada, a entrada anterior funcional MUST permanecer disponível até validação da nova.

### Requirement: Recovery and integrity

O processo de boot MUST documentar validação de integridade, assinatura quando habilitada e caminho de recuperação.

#### Scenario: Expected behavior

Uma falha de atualização ou entrada inválida MUST ter um caminho documentado para inicializar uma versão conhecida.

