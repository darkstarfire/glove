# Spec Delta

## Purpose

Define como se mede, sem o Microsoft Word, que os documentos ODT e DOCX do Editor são compatíveis
com o Word e o LibreOffice Writer: validadores das normas, corpus de documentos reais, testes de
ida e volta, comparação com o LibreOffice e metas numéricas que dizem quando o trabalho está pronto.

## ADDED Requirements

### Requirement: Arquivos gravados passam nos validadores
Todo `.odt` gravado pelo Editor SHALL passar no ODF Validator para OpenDocument 1.3 sem erros.
Todo `.docx` gravado SHALL passar no validador do Open XML SDK (formato do Office 2019 ou
posterior) sem erros.

#### Scenario: Documentos de teste do repositório
- **WHEN** a verificação de conformidade roda sobre os documentos de teste do repositório,
  abrindo e salvando cada um em ODT e em DOCX
- **THEN** os dois validadores não relatam nenhum erro em nenhum arquivo gravado

#### Scenario: Corpus
- **WHEN** a verificação roda sobre o corpus externo
- **THEN** todo arquivo gravado pelo Editor passa nos validadores, mesmo quando o original não
  passava (os erros que já vinham no original ficam no relatório, à parte)

### Requirement: Ida e volta sem perda
Abrir um documento e salvá-lo no mesmo formato sem editar SHALL dar um documento equivalente ao
original. "Equivalente" quer dizer: mesmo texto, mesma estrutura (parágrafos, listas, tabelas,
seções, notas), mesmas propriedades de caractere e de parágrafo depois de resolver os estilos, e
os itens preservados com o mesmo conteúdo.

#### Scenario: Meta nos documentos do repositório
- **WHEN** a ida e volta roda sobre os documentos de teste do repositório
- **THEN** 100% deles saem equivalentes ao original

#### Scenario: Meta no corpus
- **WHEN** a ida e volta roda sobre o corpus externo
- **THEN** pelo menos 98% dos documentos saem equivalentes. Cada um que não sair aparece no
  relatório com a diferença e a causa

### Requirement: Mesma aparência no LibreOffice
O LibreOffice SHALL desenhar o arquivo gravado pelo Editor igual ao original. A comparação é
página a página, por imagem, com o LibreOffice sem tela.

#### Scenario: Meta visual
- **WHEN** a comparação visual roda sobre o corpus e os documentos do repositório
- **THEN** em pelo menos 95% dos documentos o número de páginas é o mesmo e cada página difere do
  original em no máximo 1% dos pixels. Os outros aparecem no relatório com as páginas lado a lado

### Requirement: Editor desenha como o LibreOffice
O Editor SHALL paginar os documentos abertos como o LibreOffice: o mesmo número de páginas e o
mesmo texto em cada página.

#### Scenario: Meta de paginação
- **WHEN** a verificação compara o PDF exportado pelo Editor com o PDF do LibreOffice para o mesmo
  original
- **THEN** em pelo menos 90% dos documentos o número de páginas é igual e cada página começa e
  termina nas mesmas palavras

### Requirement: Regras de compatibilidade do Word
Cada elemento que o Editor grava em DOCX SHALL seguir as notas de implementação da Microsoft para
a norma (MS-OI29500) onde o Word se afasta dela. Cada regra seguida SHALL ter um teste que cita a
seção das notas.

#### Scenario: Regra com teste
- **GIVEN** uma regra das notas de implementação que afeta um elemento gravado pelo Editor
- **WHEN** os testes rodam
- **THEN** há um teste que verifica o elemento gravado e cita a seção das notas

### Requirement: Corpus fixo e reproduzível
A verificação SHALL usar uma lista fixa de documentos de teste públicos, cada um com endereço,
licença e hash SHA-256. Eles são baixados para um cache do usuário fora do repositório. Documentos
cujo hash não confere SHALL ser recusados. Sem rede, a verificação SHALL usar o que já está no
cache.

#### Scenario: Hash diferente
- **GIVEN** um documento do corpus cujo conteúdo baixado não confere com o hash da lista
- **WHEN** a verificação prepara o corpus
- **THEN** o documento fica de fora, e o relatório diz qual foi e por quê

#### Scenario: Sem rede
- **GIVEN** o corpus já baixado uma vez
- **WHEN** a verificação roda sem internet
- **THEN** ela roda com o cache, sem erro

### Requirement: Relatório de conformidade
A verificação SHALL produzir um relatório com, para cada documento e formato, o resultado de cada
critério (validadores, ida e volta, visual, paginação), as metas atingidas ou não e a lista dos
recursos que mais causam falhas. O relatório SHALL ser o critério de "pronto" desta mudança.

#### Scenario: Pronto
- **WHEN** a verificação roda sobre o repositório e o corpus
- **THEN** o relatório mostra todas as metas atingidas, e só então a mudança pode ser publicada
  como completa

### Requirement: Documentos grandes sem travar
O Editor SHALL abrir um documento de 100 páginas, com tabelas e imagens, em até 2 segundos no
computador de referência do projeto, e salvá-lo em até 1 segundo, sem a janela parar de responder.

#### Scenario: Documento de 100 páginas
- **GIVEN** um `.docx` de 100 páginas do corpus
- **WHEN** o usuário o abre e depois salva
- **THEN** ele aparece em até 2 segundos, e o salvamento termina em até 1 segundo
