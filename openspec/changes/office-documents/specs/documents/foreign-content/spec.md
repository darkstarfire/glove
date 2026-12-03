# Spec Delta

## Purpose

Garante que abrir e salvar um documento ODT ou DOCX no Editor nunca perde o que o Editor não sabe
desenhar ou editar, e que o usuário sabe que esse conteúdo existe.

## ADDED Requirements

### Requirement: Conteúdo desconhecido gravado de volta
Ao salvar no mesmo formato de origem, o Editor SHALL gravar de volta, no lugar em que estavam,
todo elemento, atributo e parte do pacote que ele não desenha ou não edita, sem alterar o
conteúdo. A única diferença permitida é a forma de escrever o XML (espaços, ordem de atributos,
prefixos de namespace).

#### Scenario: Comentários e controle de alterações
- **GIVEN** um `.docx` com dois comentários e uma inserção e uma exclusão controladas
- **WHEN** o usuário o abre, muda uma palavra em outro parágrafo e salva
- **THEN** o Word e o Writer mostram os dois comentários e as duas alterações controladas como
  antes, com autor e data

#### Scenario: Caixa de texto e forma
- **GIVEN** um `.odt` com uma caixa de texto e uma forma desenhada ancoradas num parágrafo
- **WHEN** o usuário o abre e salva sem mexer naquele parágrafo
- **THEN** a caixa de texto e a forma continuam no Writer com a mesma posição, o mesmo tamanho e o
  mesmo conteúdo

#### Scenario: Partes extras do pacote
- **GIVEN** um `.docx` com tema, glossário, partes XML personalizadas e uma miniatura
- **WHEN** ele é aberto e salvo
- **THEN** essas partes existem no pacote gravado com os mesmos bytes, e as relações delas
  continuam válidas

### Requirement: Conteúdo desconhecido marcado na tela
O Editor SHALL mostrar no lugar de cada item preservado embutido no texto um marcador discreto,
que ao passar o mouse diz o que ele é ("Caixa de texto", "Comentário"…). O marcador não aparece
no PDF nem na impressão.

#### Scenario: Marcador de comentário
- **GIVEN** um parágrafo com um comentário do Word
- **WHEN** o documento abre
- **THEN** há um marcador no ponto do comentário, e passar o mouse sobre ele mostra "Comentário de
  <autor>"

#### Scenario: PDF sem marcadores
- **GIVEN** um documento com itens preservados
- **WHEN** o usuário exporta como PDF
- **THEN** o PDF não tem os marcadores

### Requirement: Aviso de conteúdo preservado
Ao abrir um documento com itens preservados, o Editor SHALL mostrar no rodapé da janela quantos
itens o documento tem que o Editor mantém mas não edita. Clicar no aviso SHALL listar os tipos e
as quantidades.

#### Scenario: Aviso ao abrir
- **GIVEN** um `.docx` com três comentários e uma forma
- **WHEN** o documento abre
- **THEN** o rodapé mostra "4 itens que o Editor mantém mas não edita", e clicar nele lista
  "Comentários: 3" e "Formas: 1"

### Requirement: Edição em volta do conteúdo preservado
Apagar um trecho que contém um item preservado SHALL apagar o item junto, e desfazer SHALL
trazê-lo de volta intacto. Copiar e colar dentro do mesmo documento SHALL levar o item junto.

#### Scenario: Apagar e desfazer
- **GIVEN** um parágrafo com uma caixa de texto ancorada nele
- **WHEN** o usuário seleciona o parágrafo, apaga e depois escolhe Desfazer
- **THEN** a caixa de texto volta e, ao salvar, está no arquivo como antes

### Requirement: Salvar em outro formato avisa o que se perde
Ao salvar um documento com itens preservados num formato diferente do de origem, o Editor SHALL
avisar antes de gravar quais tipos de item não vão para o formato escolhido. Ele SHALL converter
os que têm equivalente direto: comentários, controle de alterações e caixas de texto entre ODT e
DOCX.

#### Scenario: DOCX para RTF
- **GIVEN** um `.docx` com comentários aberto no Editor
- **WHEN** o usuário escolhe Salvar Como ▸ RTF
- **THEN** uma folha avisa que os comentários não vão para o RTF, com Cancelar e Salvar

#### Scenario: DOCX para ODT
- **GIVEN** um `.docx` com comentários e uma inserção controlada
- **WHEN** o usuário escolhe Salvar Como ▸ OpenDocument
- **THEN** o `.odt` gravado tem os comentários e a inserção controlada, visíveis no Writer
