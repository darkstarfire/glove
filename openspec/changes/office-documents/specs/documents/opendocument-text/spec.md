# Spec Delta

## Purpose

Permite ao Editor de Texto do Glove abrir, editar e salvar documentos OpenDocument Text (`.odt`)
de modo que eles voltem ao LibreOffice Writer e ao Microsoft Word com a formatação intacta.

## ADDED Requirements

### Requirement: Abrir documentos ODT
O Editor SHALL abrir arquivos `.odt` (pacote zip OpenDocument, versões 1.0 a 1.4) sem precisar do
LibreOffice instalado. Isso vale pelo menu Abrir, pelo Arquivos e por arrastar o arquivo para a
janela, e o documento abre no modo Texto Rico com a formatação.

#### Scenario: Documento do Writer
- **GIVEN** um `.odt` salvo pelo LibreOffice Writer com títulos, negrito, uma lista numerada e
  uma tabela
- **WHEN** o usuário o abre pelo Arquivos
- **THEN** o Editor mostra o documento com os títulos, o negrito, a lista com os números e a
  tabela com as bordas, sem pedir para converter

#### Scenario: Arquivo danificado
- **GIVEN** um `.odt` cujo zip está cortado ou cujo `content.xml` não é XML válido
- **WHEN** o usuário tenta abri-lo
- **THEN** o Editor mostra uma mensagem dizendo que o arquivo está danificado e não abre um
  documento vazio no lugar

#### Scenario: Documento protegido por senha
- **GIVEN** um `.odt` criptografado
- **WHEN** o usuário tenta abri-lo
- **THEN** o Editor diz que documentos protegidos por senha não são aceitos, sem travar

### Requirement: Formatação do ODT na tela
Ao abrir um `.odt`, o Editor SHALL mostrar cada elemento de formatação listado nos cenários como
o Writer mostra, resolvendo a herança dos estilos (padrão, estilo com nome, estilo automático e
formatação direta).

#### Scenario: Estilos de caractere e parágrafo
- **GIVEN** um parágrafo com o estilo "Citação" do documento e uma palavra com formatação direta
  em itálico, cor e marca-texto
- **WHEN** o documento abre
- **THEN** o parágrafo aparece com o recuo, a fonte e o espaçamento do estilo, e a palavra com o
  itálico, a cor e o marca-texto

#### Scenario: Listas de vários níveis
- **GIVEN** uma lista com três níveis em formatos diferentes (1., a), i.) e outra com marcadores
- **WHEN** o documento abre
- **THEN** cada nível aparece com o formato, o recuo e a continuação de numeração do arquivo

#### Scenario: Tabela com células mescladas
- **GIVEN** uma tabela com uma célula mesclada na horizontal, outra na vertical, uma linha de
  cabeçalho e células com cor de fundo
- **WHEN** o documento abre
- **THEN** a tabela aparece com as mesclagens, as cores e as bordas do arquivo

#### Scenario: Seções e páginas
- **GIVEN** um documento com a primeira página em retrato e uma seção seguinte em paisagem com
  outras margens e duas colunas
- **WHEN** o documento abre no modo página
- **THEN** as folhas aparecem com a orientação, as margens e as colunas de cada parte

#### Scenario: Cabeçalho, rodapé e notas
- **GIVEN** um documento com cabeçalho diferente na primeira página, rodapé com "Página X de Y",
  notas de rodapé e notas de fim
- **WHEN** o documento abre no modo página
- **THEN** cabeçalhos, rodapés com os números certos e as notas aparecem nos lugares do arquivo

#### Scenario: Imagens
- **GIVEN** uma imagem na linha e outra ancorada ao parágrafo com o texto em volta
- **WHEN** o documento abre
- **THEN** as duas aparecem com o tamanho do arquivo, e a ancorada fica na posição do arquivo

### Requirement: Salvar como ODT
O Editor SHALL gravar `.odt` no formato OpenDocument 1.3, com `mimetype` como primeira entrada
sem compressão, manifesto, `content.xml`, `styles.xml`, `meta.xml` e `settings.xml`. Gravar em ODT
SHALL manter toda a formatação que o Editor mostra.

#### Scenario: Documento criado no Editor
- **GIVEN** um documento novo de Texto Rico com títulos, lista, tabela, imagem, cabeçalho, rodapé
  e nota de rodapé
- **WHEN** o usuário escolhe Salvar Como ▸ OpenDocument (.odt)
- **THEN** o arquivo abre no LibreOffice Writer sem aviso de reparo, com todos esses elementos
  iguais aos do Editor

#### Scenario: Estilos viram estilos com nome
- **GIVEN** um parágrafo com o estilo "Capítulo" do Editor
- **WHEN** o documento é salvo em ODT e aberto no Writer
- **THEN** o parágrafo usa um estilo de título com nível de estrutura 1, que aparece no Navegador
  e no sumário do Writer

### Requirement: Salvar mantém o formato de origem
Ao salvar um documento aberto de um `.odt`, o Editor SHALL gravar no mesmo arquivo em ODT, sem
perguntar o formato e sem trocar a extensão.

#### Scenario: Editar e salvar
- **GIVEN** um `.odt` aberto no Editor
- **WHEN** o usuário muda uma palavra e escolhe Salvar
- **THEN** o mesmo arquivo `.odt` é regravado, com a mudança, e continua abrindo no Writer

### Requirement: Propriedades do documento ODT
O Editor SHALL ler e gravar no `meta.xml` o título, o assunto, o autor, as palavras-chave e as
datas de criação e modificação.

#### Scenario: Título preservado
- **GIVEN** um `.odt` com título "Relatório anual" nas propriedades
- **WHEN** ele é aberto e salvo no Editor
- **THEN** o Writer mostra "Relatório anual" em Arquivo ▸ Propriedades, e a data de modificação é
  a do salvamento
