## ADDED Requirements

### Requirement: Repositório próprio
O Glove Code SHALL viver num repositório próprio, com o histórico de `crates/code`, versões e CI próprios, e
SHALL usar o glove-ui como submódulo.

#### Scenario: O histórico vem junto
- **WHEN** alguém roda `git log` no repositório novo
- **THEN** aparecem os commits que mexeram em `crates/code` antes da separação

### Requirement: Nada muda no Glove OS
O Glove OS SHALL continuar trazendo o gcode, com o mesmo comando, ícone, Ajuda e configurações de antes.

#### Scenario: Atualizar o sistema
- **WHEN** o usuário atualiza o Glove OS para a primeira versão com o gcode de fora
- **THEN** o gcode abre com os projetos, as contas do Claude e as preferências de antes

### Requirement: Rodar fora do Glove
Fora do Glove, o gcode SHALL ter a barra de menus dentro da janela e diálogos que funcionem em qualquer
compositor Wayland com xdg-shell.

#### Scenario: Num GNOME
- **WHEN** o gcode abre num GNOME com Wayland
- **THEN** os menus aparecem na janela, e abrir, editar e salvar um arquivo funcionam
