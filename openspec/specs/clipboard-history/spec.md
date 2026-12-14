# clipboard-history Specification

## Purpose

O histórico da área de transferência guarda o que foi copiado e deixa o usuário achar, fixar e colar
de novo, pelo painel da Busca ou pelo menu da barra.

## Requirements

### Requirement: Histórico no painel, com busca e filtro

O histórico SHALL abrir como uma tela do painel da Busca (comando "Histórico da Área de
Transferência", Tab a partir da Busca e o atalho já existente). Digitar SHALL filtrar os itens pelo
texto. Um filtro SHALL restringir por tipo: Texto, Imagens, Arquivos, Links e Cores. O menu da barra
continua existindo.

#### Scenario: Busca no histórico
- **WHEN** há 20 itens e o usuário digita "fatura"
- **THEN** só os itens cujo texto ou nome de arquivo contém "fatura" aparecem

### Requirement: Ações de um item

Um item SHALL oferecer: Colar (Enter), Copiar (Ctrl+Enter), Colar como Texto Puro, Fixar/Soltar,
Apagar e Apagar Tudo. Os dez primeiros fixados SHALL colar com Ctrl+1 a Ctrl+0. Itens fixados MUST
sobreviver a Apagar Tudo e ao prazo de guarda.

#### Scenario: Fixado sobrevive
- **WHEN** um item está fixado e o usuário escolhe Apagar Tudo
- **THEN** o histórico fica só com os fixados

### Requirement: Colar em sequência

Um atalho opcional SHALL colar os itens copiados do mais antigo da série para o mais novo, um por
toque, e avisar quando não houver mais o que colar.

#### Scenario: Três cópias
- **WHEN** o usuário copia A, B e C e aperta o atalho três vezes
- **THEN** são colados A, B e C, nessa ordem

### Requirement: Guarda entre sessões e privacidade

O usuário SHALL poder escolher guardar o histórico entre sessões, com prazo (1 dia, 1 semana, 1 mês,
3 meses, para sempre); de fábrica o histórico MUST continuar só na memória. Cópias marcadas como
senha MUST NOT entrar no histórico nem no disco. O usuário SHALL poder listar apps cujas cópias não
são guardadas. O arquivo do histórico MUST ser legível só pelo usuário (modo 0600).

#### Scenario: Senha
- **WHEN** um gerenciador de senhas copia com a marca de senha
- **THEN** o item não aparece no histórico nem no arquivo em disco

### Requirement: Metas de pronto

A tela do histórico SHALL ser desenhada pela GPU, com preparo de quadro abaixo de 2 ms e filtro de
1.000 itens de texto em menos de 8 ms por tecla.

#### Scenario: Medição
- **WHEN** a tela abre com 1.000 itens de texto e o usuário digita três letras
- **THEN** o registro de `GLOVE_PROF` mostra cada filtro abaixo de 8 ms
