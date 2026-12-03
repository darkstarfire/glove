# Spec Delta

## Purpose

Permite ao Editor de Texto do Glove abrir, editar e salvar documentos do Word (`.docx`, Office Open
XML) de modo que eles voltem ao Microsoft Word e ao LibreOffice Writer com a formatação intacta.

## ADDED Requirements

### Requirement: Abrir documentos DOCX
O Editor SHALL abrir arquivos `.docx` e `.dotx` (pacote OOXML WordprocessingML Transitional, e
Strict só para leitura) sem precisar do LibreOffice instalado. Isso vale pelo menu Abrir, pelo
Arquivos e por arrastar o arquivo para a janela, e o documento abre no modo Texto Rico com a
formatação.

#### Scenario: Documento do Word
- **GIVEN** um `.docx` salvo pelo Word com estilos de título, uma lista com marcadores, uma tabela
  e uma imagem
- **WHEN** o usuário o abre pelo Arquivos
- **THEN** o Editor mostra o documento com essa formatação, sem pedir para converter

#### Scenario: Modelo do Word
- **GIVEN** um `.dotx`
- **WHEN** o usuário o abre
- **THEN** o Editor abre um documento novo, sem título, com o conteúdo e os estilos do modelo

#### Scenario: Arquivo com macro ou senha
- **GIVEN** um `.docm` ou um `.docx` criptografado
- **WHEN** o usuário tenta abri-lo
- **THEN** o `.docm` abre com as macros guardadas e nunca executadas, e o criptografado mostra que
  documentos protegidos por senha não são aceitos

### Requirement: Formatação do DOCX na tela
Ao abrir um `.docx`, o Editor SHALL mostrar cada elemento de formatação listado nos cenários como
o Word mostra, resolvendo a ordem dos estilos do Word (padrões do documento, estilo de tabela,
numeração, estilo de parágrafo, estilo de caractere e formatação direta) e as cores e fontes do
tema.

#### Scenario: Fontes e cores do tema
- **GIVEN** um documento do Word com o corpo em "fonte do tema (Corpo)" e títulos na cor de
  destaque 1 do tema
- **WHEN** o documento abre
- **THEN** o texto aparece com as fontes e as cores que o tema do arquivo define

#### Scenario: Numeração do Word
- **GIVEN** uma lista multinível com formato "1.1.1", outra com letras e uma que reinicia a
  contagem no meio do documento
- **WHEN** o documento abre
- **THEN** cada item mostra o número que o Word mostra

#### Scenario: Tabelas do Word
- **GIVEN** uma tabela com estilo de tabela do Word (faixas alternadas), células mescladas na
  vertical e na horizontal, alinhamento vertical nas células e linha de cabeçalho repetida
- **WHEN** o documento abre no modo página e a tabela passa de uma página
- **THEN** as cores das faixas, as mesclagens e o alinhamento aparecem, e o cabeçalho se repete na
  página seguinte

#### Scenario: Seções do Word
- **GIVEN** um documento com uma quebra de seção para uma página em paisagem e outra com duas
  colunas
- **WHEN** o documento abre no modo página
- **THEN** cada seção aparece com a orientação, as margens e as colunas do arquivo

#### Scenario: Cabeçalhos, rodapés e campos
- **GIVEN** cabeçalhos de primeira página, de páginas pares e de ímpares, e um rodapé com os campos
  PAGE e NUMPAGES
- **WHEN** o documento abre no modo página
- **THEN** cada página mostra o cabeçalho que lhe cabe e o rodapé com os números certos

### Requirement: Salvar como DOCX
O Editor SHALL gravar `.docx` em OOXML Transitional. O arquivo SHALL marcar a compatibilidade do
Word atual, para o Word não abrir em "Modo de Compatibilidade", e manter toda a formatação que o
Editor mostra.

#### Scenario: Documento criado no Editor
- **GIVEN** um documento novo de Texto Rico com títulos, lista numerada, tabela, imagem,
  cabeçalho, rodapé com número de página e nota de rodapé
- **WHEN** o usuário escolhe Salvar Como ▸ Word (.docx)
- **THEN** o arquivo passa no validador do Open XML SDK sem erros, abre no LibreOffice Writer sem
  aviso de reparo e tem todos esses elementos iguais aos do Editor

#### Scenario: Sem modo de compatibilidade
- **WHEN** um documento é salvo em DOCX pelo Editor
- **THEN** o `settings.xml` declara a compatibilidade do Word 2013 ou posterior
  (`compatibilityMode` 15)

#### Scenario: Estilos viram estilos do Word
- **GIVEN** parágrafos com os estilos Título, Capítulo e Seção do Editor
- **WHEN** o documento é salvo em DOCX
- **THEN** eles usam os estilos internos do Word "Title", "Heading 1" e "Heading 2" (com nível de
  estrutura), que aparecem no Painel de Navegação e no sumário do Word

### Requirement: Salvar mantém o formato de origem
Ao salvar um documento aberto de um `.docx`, o Editor SHALL gravar no mesmo arquivo em DOCX, sem
perguntar o formato e sem trocar a extensão. Um documento aberto de `.dotx` SHALL pedir um nome
novo e oferecer `.docx`.

#### Scenario: Editar e salvar
- **GIVEN** um `.docx` aberto no Editor
- **WHEN** o usuário muda uma palavra e escolhe Salvar
- **THEN** o mesmo `.docx` é regravado, com a mudança, e continua passando no validador

### Requirement: Propriedades do documento DOCX
O Editor SHALL ler e gravar em `docProps/core.xml` e `docProps/app.xml` o título, o assunto, o
autor, as palavras-chave, as datas e a contagem de páginas e palavras.

#### Scenario: Título preservado
- **GIVEN** um `.docx` com título "Relatório anual" nas propriedades
- **WHEN** ele é aberto e salvo no Editor
- **THEN** o título continua "Relatório anual" no `core.xml`, e a data de modificação é a do
  salvamento
