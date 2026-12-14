# emoji-picker Specification

## Purpose

O seletor de emoji e símbolos acha um caractere pelo nome e o insere no app em uso, sem abrir outro
programa.

## Requirements

### Requirement: Buscar e inserir

O comando "Emoji e Símbolos" (na Busca e com atalho próprio) SHALL abrir uma grade pesquisável por
nome em português e em inglês. Enter SHALL colar o escolhido no app em uso; Ctrl+Enter SHALL só
copiar. Com nada digitado, os mais usados pelo usuário SHALL vir primeiro. Emoji com tom de pele
SHALL oferecer as variantes.

#### Scenario: Busca por nome
- **WHEN** o usuário digita "foguete"
- **THEN** 🚀 aparece na grade, e Enter o cola no app em uso

### Requirement: Metas de pronto

A grade SHALL ser desenhada pela GPU, com preparo de quadro abaixo de 2 ms, e a busca nos nomes MUST
responder em menos de 8 ms por tecla. Emoji coloridos MUST aparecer com a fonte de emoji do sistema;
sem ela, o seletor SHALL avisar em vez de mostrar quadrados.

#### Scenario: Sem fonte de emoji
- **WHEN** o sistema não tem fonte de emoji colorido
- **THEN** o seletor mostra só os símbolos e um aviso de que falta a fonte
