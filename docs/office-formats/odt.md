# Conformidade ODT: etapa pronta

Execução de `office-conformance run --format odt` (tarefa 4.4 da mudança OpenSpec
`office-documents`) em 03/12/2026, com o leitor e o gravador ODT nativos do Editor.

## Como foi medido

Desta vez o Editor abre e grava cada documento ele mesmo, sem passar por RTF:

1. o Editor abre o ODT original, grava de novo e faz o PDF dele;
2. o LibreOffice converte o original e o gravado para ODT plano e para PDF.

Os juízes são os mesmos da linha de base (`baseline.md`), com duas mudanças:

- **Validadores.** O ODF Validator 0.13.0 julga o arquivo gravado com conformidade estendida
  (`-c` sem `-1.3`). O motivo é que os atributos `loext:` do original voltam como vieram. Conta
  só o erro que o original não tem. Um documento novo do Editor continua passando em
  `-1.3 -c`.
- **Data de criação.** Num documento sem `meta:creation-date`, o LibreOffice põe a hora em que
  abriu o arquivo. Essa data não conta como diferença.

Os documentos foram 148: 34 próprios e 114 do corpus. Rodou com `--jobs 3` em cerca de 4
minutos. O relatório completo fica em `target/office-conformance/report.{md,html}` e não vai
para o git.

## Resultado

| Meta | Alvo | Linha de base | Agora | Documentos |
|---|---|---|---|---|
| Validadores, documentos próprios | 100% | 1,5% | 100% | 35/35 |
| Validadores, corpus | 100% | 13,8% | 100% | 114/114 |
| Ida e volta equivalente, documentos próprios | 100% | 0% | 100% | 35/35 |
| Ida e volta equivalente, corpus | 98% | 0% | 98,2% | 112/114 |
| Mesma aparência no LibreOffice (≤1% por página) | 95% | 51,2% | 99,3% | 148/149 |
| Editor pagina como o LibreOffice | 90% | 58,3% | 95,3% | 142/149 |
| 100 páginas abrem em ≤ 2 s | 100% | — | 100% | 2/2 |
| 100 páginas gravam em ≤ 1 s | 100% | — | 100% | 2/2 |

A linha de base contava ODT e DOCX juntos. Os números de agora são só os do ODT, medidos de
novo em 04/12/2026 com os 35 documentos próprios (o 35, de 100 páginas com tabelas e imagens,
entrou depois). A paginação subiu de 68,2% para 95,3% com as regras da tarefa 8.1
(`REFERENCES.md`, "Paginação").

## O que fez a ida e volta chegar lá

A primeira execução com o gravador nativo deu 51,8% no corpus. Quase toda a distância vinha de
coisas que o Editor lia certo mas escrevia de outro jeito.

- **Programa que fez o arquivo.** O `meta:generator` do original é mantido. O LibreOffice
  escolhe opções de compatibilidade por ele. Um exemplo é se `start` é lido como `left`. Com
  outro nome de programa, o mesmo arquivo era lido de outro jeito.
- **Grafia original dos valores.** Cada atributo que o Editor lê guarda também o texto que o
  arquivo tinha. Esse texto volta no lugar da grafia do Editor enquanto disser a mesma coisa.
  Exemplos: `left` em vez de `start`, `fine-dashed`, `fo:border` em vez dos quatro lados, e o
  `normal` explícito que o estilo já daria.
- **Caracteres do parágrafo.** A formatação que o estilo automático do parágrafo tinha volta no
  parágrafo. Só o resto do texto vai para trechos, como no original.
- **Tabelas.** Voltam as propriedades que o Editor não lê, da tabela, da linha e da célula:
  escrita vertical, quebra depois e "pode quebrar entre linhas". Volta o valor da célula (data,
  número, fórmula) enquanto o texto for o mesmo. Volta também o resto do estilo da célula:
  formato de número e as propriedades de parágrafo e de caractere.
- **Estrutura do corpo.** Mantêm-se:
  - `text:h` e `text:p` como vieram;
  - seções de uma coluna (protegidas, ocultas) em volta dos seus parágrafos;
  - cabeçalhos de lista e parágrafos de continuação dentro da lista;
  - o estilo de lista do parágrafo;
  - a página-mestra do primeiro parágrafo;
  - a ordem das páginas-mestras;
  - o link em volta de um quadro;
  - vários quadros ancorados na página seguidos.
- **Validade.** Num arquivo anterior ao ODF 1.3, cada `draw:id` ganha o `xml:id` que o 1.3
  exige. Num arquivo 1.4, `office:version` continua 1.4.

## O que ainda falha

**Ida e volta (2 documentos).**

- `Word2010AsCharShape.odt` não tem página-mestra `Standard`. O LibreOffice usa a página
  padrão dele, com margens de 2 cm. O Editor usa a primeira página-mestra do arquivo e grava
  uma `Standard` com as margens dela, de 2,54 cm.
- `unreferenced_stream.odt` não chega a ser julgado, porque o LibreOffice não converte o
  original.

**Aparência (1 documento).** A pior página fica com 0,3% de diferença, dentro do limite. O
documento que não passa é `unreferenced_stream.odt`, pelo mesmo motivo de cima.

**Paginação (47 documentos).** A paginação não depende do gravador. O que se compara é o PDF
do próprio Editor com o do LibreOffice. As diferenças vêm do desenho na tela:

- texto de caixas de texto e de formas que o Editor não desenha (a página do Editor começa
  vazia, a do LibreOffice com o texto do quadro);
- rótulos de lista em formatos que o Editor ainda não numera (`01.`, chinês, árabe com zeros);
- campos de data e hora sem o formato do arquivo;
- quebras um pouco antes ou depois (viúvas e órfãs, tabelas que não quebram, contorno de
  imagens).

Essa meta é a mesma do grupo 8 do `tasks.md` ("Paginação fina", tarefa 8.1). As regras que
faltam estão listadas lá. A meta de paginação do ODT fica para o grupo 8, medida de novo
junto com a do DOCX. As outras metas do ODT foram atingidas nesta etapa.
