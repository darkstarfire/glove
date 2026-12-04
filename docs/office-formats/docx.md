# Conformidade DOCX: etapa pronta

Execução de `office-conformance run --format docx` (tarefa 6.4 da mudança OpenSpec
`office-documents`) em 03/12/2026, com o leitor e o gravador DOCX nativos do Editor.

## Como foi medido

Do mesmo jeito que o ODT (`odt.md`):

1. o Editor abre o DOCX original, grava de novo e faz o PDF dele;
2. o LibreOffice converte o original e o gravado para ODT plano e para PDF.

Os juízes são os da linha de base (`baseline.md`), com estes acertos:

- **Validadores.** O Open XML SDK julga o arquivo gravado. Só conta o erro que o original não
  tem. Um erro igual ao do original num elemento do mesmo tipo conta como do original, mesmo que
  a posição tenha mudado (por exemplo, `w:r[2]` em vez de `w:r[1]`). Isso acontece quando os
  trechos de um parágrafo regravado se dividem de outro jeito.
- **Ruído do LibreOffice.** Duas coisas não contam como diferença:
  - o número aleatório que o LibreOffice põe no nome do indicador de um comentário a cada
    importação (`__Annotation__412_2391474985____`);
  - a pasta num link relativo a um arquivo, que não é a mesma para o original e para a cópia
    gravada (`../in/a.jpg` e `../saved/a.jpg`).

Os documentos foram 303: 34 próprios e 269 do corpus. Rodou com `--jobs 3` em cerca de 13
minutos. O relatório completo fica em `target/office-conformance/report.{md,html}` e não vai
para o git.

## Resultado

| Meta | Alvo | Primeira execução | Agora | Documentos |
|---|---|---|---|---|
| Validadores, documentos próprios | 100% | 100% | 100% | 35/35 |
| Validadores, corpus | 100% | 96,7% | 100% | 267/267 |
| Ida e volta equivalente, documentos próprios | 100% | 2,9% | 100% | 35/35 |
| Ida e volta equivalente, corpus | 98% | 88,8% | 100% | 267/267 |
| Mesma aparência no LibreOffice (≤1% por página) | 95% | 96,7% | 100% | 302/302 |
| Editor pagina como o LibreOffice | 90% | 64,7% | 90,7% | 274/302 |
| 100 páginas abrem em ≤ 2 s | 100% | 100% | 100% | 2/2 |
| 100 páginas gravam em ≤ 1 s | 100% | 100% | 100% | 2/2 |

Medido de novo em 04/12/2026, com 35 documentos próprios. A paginação subiu de 64,7% para
90,7% com as regras da tarefa 8.1 (`REFERENCES.md`, "Paginação"). Os dois danificados do corpus
(abaixo) saem de todas as metas, porque nada foi gravado.

Os 2 documentos do corpus fora da conta não chegam a ser gravados. O Editor os recusa como danificados, com aviso:

- `math-malformed_xml.docx` tem XML malformado (`</m:sPre>` onde devia vir `</m:t>`);
- `deep-table-cell.docx` é um teste de estresse do Apache POI com 5000 tabelas aninhadas, mais
  de 15 mil níveis de XML. O leitor recusa acima de 1000 níveis para não estourar a pilha.

Todos os arquivos que o Editor grava passam no validador.

## O gravador

`crates/editor/src/docx/write.rs` grava Office Open XML Transitional:

- `document.xml`, com o `w:sectPr` de cada seção e o da última no fim do corpo;
- `styles.xml`, com `docDefaults` e os estilos dos papéis ("Title", "Heading 1–3" com
  `outlineLvl`);
- `numbering.xml`, onde as definições ficam antes das instâncias e um recomeço ganha um
  `w:num` com `startOverride`;
- `settings.xml`, com `compatibilityMode` 15 num documento novo;
- `fontTable.xml`, cabeçalhos e rodapés, notas com os separadores, imagens em
  `word/media`, `docProps/core.xml` e `app.xml`.

Os filhos de cada elemento de propriedades seguem a ordem do esquema. O Word recusa o arquivo
fora dela.

O que veio de um DOCX e não mudou volta como estava:

- os parágrafos e tabelas ninguém editou (a marcação lida);
- o `w:sectPr` da última seção quando a seção é a mesma (sem `w:sectPr` no original, nenhum
  de novo);
- as partes de estilos, numeração, configurações, cabeçalhos, rodapés, notas, comentários,
  tema e imagens, com os mesmos bytes;
- as notas não editadas, pelo mesmo `w:id`.

O que mudou é escrito de novo. Uma propriedade que o arquivo escrevia de outro jeito (cor de
tema, `w:beforeAutospacing`) volta na grafia original enquanto disser a mesma coisa.

Testes (`docx::tests`):

- **`writer`**: ida e volta dos 34 documentos próprios de três jeitos: gravado sobre o
  original, com todo parágrafo e tabela reescrito, e sem o original. Também verifica:
  - as partes intocadas byte a byte;
  - comentários e alterações controladas depois de editar em volta;
  - parágrafos divididos em quebras de página;
  - um documento novo do Editor.
- **`rules`**: uma regra por teste, citando a seção da Parte 1 do ECMA-376 que o MS-OI29500
  anota. Cobre:
  - a ordem de `w:pPr` e `w:rPr`;
  - o `w:sectPr` como último filho do corpo;
  - a célula que termina num parágrafo;
  - os espaços com `xml:space`;
  - as definições de numeração antes das instâncias;
  - o modo de compatibilidade 15;
  - o estilo padrão e os níveis de título;
  - os campos equilibrados;
  - os separadores das notas;
  - o pacote inteiro (tipos de conteúdo e relações);
  - os marcadores órfãos.

## O que fez a ida e volta chegar lá

Na primeira execução, 33 dos 34 documentos próprios falhavam por uma diferença só: o gravador
acrescentava `dcterms:created` a quem não tinha. Agora o `core.xml` parte do original e só
troca o que mudou, mais `dcterms:modified`.

No corpus, as correções foram estas:

- **Controle de conteúdo em volta de blocos.** O fecho saía perdido quando um indicador vinha
  logo depois dele, e o XML ficava inválido.
- **Relação duplicada.** Um arquivo que escreve o tipo da relação do `core.xml` de outro jeito
  ganhava uma segunda relação para a mesma parte.
- **Última seção.** O `w:sectPr` era sempre escrito de novo. A página do arquivo sem
  `w:sectPr`, que o Word e o LibreOffice leem como Carta, virava A4.
- **Indicadores entre parágrafos.** Um `bookmarkEnd` logo depois de um `bookmarkStart` ia para
  o parágrafo anterior e invertia a ordem.
- **Marcadores sem par desde a leitura.** O fim de um intervalo de movimentação fica entre as
  linhas da tabela, onde o Editor não guarda marcador. Esses inícios não são órfãos de verdade,
  ninguém apagou o par, e voltam.
- **Tabelas.** Uma tabela com outra tabela numa célula, ou com o espaço de uma célula mesclada
  na vertical, volta como estava. O mesmo vale para uma tabela dentro de um cabeçalho ou
  rodapé.
- **Parágrafos com quebra de página no meio.** A primeira parte guarda a marcação, a outra diz
  que vai com ela. O parágrafo volta inteiro enquanto as duas partes estiverem iguais.

## O que ainda falha

**Aparência (2 documentos).** São os mesmos 2 que o Editor recusa.

**Paginação (107 documentos).** A paginação não depende do gravador. O que se compara é o PDF do
próprio Editor com o do LibreOffice. As causas são as do ODT:

- texto de caixas de texto e de formas que o Editor não desenha;
- rótulos de lista em formatos que ele não numera;
- quebras um pouco antes ou depois.

A meta fica para o grupo 8 do `tasks.md` (tarefa 8.1), medida junto com a do ODT.
