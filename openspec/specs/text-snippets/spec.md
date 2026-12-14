# text-snippets Specification

## Purpose

Trechos de texto são textos guardados pelo usuário, com nome e palavra-chave, para colar em qualquer
app pelo painel da Busca.

## Requirements

### Requirement: Guardar e colar trechos

O usuário SHALL criar, editar e apagar trechos (nome, palavra-chave opcional, texto) nas Preferências
e pelo comando "Criar Trecho". O comando "Buscar Trechos" SHALL listar os trechos, filtrar por nome,
palavra-chave e conteúdo, e colar o escolhido no app em uso (Enter) ou copiá-lo (Ctrl+Enter). O texto
SHALL aceitar `{data}`, `{hora}` e `{area}` (conteúdo da área de transferência), trocados na hora de
colar. A expansão automática ao digitar a palavra-chave em qualquer app fica fora desta mudança.

#### Scenario: Trecho com data
- **WHEN** o trecho "Atenciosamente, {data}" é colado em 14/12/2026
- **THEN** o app recebe "Atenciosamente, 14/12/2026"

### Requirement: Metas de pronto

Os trechos SHALL ficar em arquivo de texto legível em `~/.config/glove/`, e a troca dos marcadores
SHALL ter teste de unidade para cada marcador.

#### Scenario: Teste dos marcadores
- **WHEN** os testes de unidade rodam
- **THEN** `{data}`, `{hora}` e `{area}` têm cada um um caso que passa
