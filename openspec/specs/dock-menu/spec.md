# dock-menu Specification

## Purpose

TBD - created by archiving change dock-menu-and-stack-polish. Update Purpose after archive.

## Requirements

### Requirement: Bico do menu na cor do menu
O bico do menu de um ícone do Dock SHALL ter a mesma cor de fundo do menu, em todos os temas, e a borda do bico SHALL ter o mesmo tom da borda do menu.

#### Scenario: Moderno Escuro
- **WHEN** o usuário abre o menu de um ícone do Dock no tema Moderno Escuro
- **THEN** o bico é escuro como o menu, sem branco

### Requirement: Nome longo no Dock
Com o Dock embaixo, o nome do ícone sob o mouse SHALL caber na largura do Dock: um nome maior MUST ser cortado com "…", e MUST NOT derrubar a sessão. Um nome que cabe fica inteiro.

#### Scenario: Janela minimizada com título longo
- **WHEN** o mouse passa sobre uma janela minimizada cujo título é mais largo que o Dock
- **THEN** o nome aparece cortado com "…", dentro do Dock, e a sessão continua
