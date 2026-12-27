# Delta for glove-coreutils

## ADDED Requirements

### Requirement: Selective replacement

O Glove MUST substituir utilitários somente quando houver benefício ou necessidade documentada.

#### Scenario: Expected behavior

Cada utilitário substituído MUST ter escopo, compatibilidade esperada e alternativa de fallback definidos.

### Requirement: Unix compatibility

Utilitários Glove MUST documentar compatibilidade de opções, streams, códigos de saída, sinais, permissões, links e comportamento relevante.

#### Scenario: Expected behavior

Quando executado em scripts existentes, um utilitário substituto deve passar pela suíte de compatibilidade declarada.

### Requirement: Safe defaults

Ferramentas que alterem arquivos ou sistemas MUST oferecer comportamento previsível e opções de confirmação/dry-run quando apropriado.

#### Scenario: Expected behavior

Uma operação destrutiva MUST NOT ampliar silenciosamente o escopo da alteração.

