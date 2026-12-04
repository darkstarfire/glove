# Entre formatos: ODT ↔ DOCX

Execução de `office-conformance run --cross` (tarefa 7.2 da mudança OpenSpec `office-documents`)
em 04/12/2026. O Editor abre cada documento e grava no outro formato: o ODT como DOCX, o DOCX
como ODT. O LibreOffice faz o PDF do original e do convertido.

## Como foi medido

Neste modo valem dois juízes:

- **Validadores.** O arquivo convertido não pode trazer erro novo no validador do formato de
  destino.
- **Aparência.** Cada página do PDF do convertido difere em até 1% dos pixels da página do
  original, com o mesmo número de páginas.

A ida e volta semântica não entra: os dois formatos dizem a mesma coisa com estruturas
diferentes (estilos, seções, âncoras), e o juiz acusaria essas diferenças.

Os documentos foram 453: 70 próprios (os 35 em cada formato) e 383 do corpus. Os 2 do corpus
que o Editor recusa como danificados ficam fora das metas.

## Resultado

| Meta | Alvo | Resultado | Documentos |
|---|---|---|---|
| Validadores, entre formatos | 100% | 100% | 451/451 |
| Mesma aparência, documentos próprios | 90% | 91,4% | 64/70 |
| Mesma aparência, corpus | 90% | 63,5% | 242/381 |
| Mesma aparência, tudo | 90% | 67,8% | 306/451 |

Por sentido:

| Sentido | Próprios | Corpus |
|---|---|---|
| DOCX → ODT | 33/35 | 176/267 (65,9%) |
| ODT → DOCX | 31/35 | 66/114 (57,9%) |

Todo arquivo convertido abre e passa no validador. A meta de aparência vale para os documentos
próprios. No corpus ela não é alcançável sem que o Editor passe a modelar recursos que hoje
apenas guarda.

## Por que o corpus fica abaixo

O corpus é feito de testes de regressão do LibreOffice, do Apache POI e do python-docx. Cada
arquivo exercita de propósito um recurso de canto. Quando esse recurso não tem equivalente no
outro formato, ou quando o Editor só o guarda (`Foreign`) sem modelar, a cópia guardada é
marcação do formato de origem. Essa marcação não pode ir para o outro formato e fica de fora,
com aviso ao salvar.

| Recurso | Documentos | Falham | Proporção | Causas vistas nos casos analisados |
|---|---|---|---|---|
| imagem | 34 | 19 | 56% | imagens SVG e imagens dentro de grupos de formas |
| alterações controladas | 30 | 15 | 50% | não analisado caso a caso |
| seção | 36 | 16 | 44% | não analisado caso a caso |
| forma | 59 | 26 | 44% | grupos de formas e gráficos, guardados como `Foreign` |
| caixa de texto | 30 | 13 | 43% | âncoras das extensões do LibreOffice e texto vertical (`btlr`) |
| estilo | 123 | 52 | 42% | estilos condicionais de tabela, bordas que um formato dobra e o outro não, fundo diferente por página |
| nota | 20 | 8 | 40% | notas de fim numa página própria no ODT |
| campo | 74 | 21 | 28% | não analisado caso a caso |
| cabeçalho e rodapé | 29 | 8 | 28% | não analisado caso a caso |
| lista | 38 | 10 | 26% | não analisado caso a caso |
| tabela | 43 | 11 | 26% | bordas dobradas e estilos condicionais |
| comentário | 22 | 3 | 14% | comentário em nota ou cabeçalho, que o Word não aceita |

Um documento entra em mais de uma linha.

## Nos documentos próprios

Os 6 que falham são diferenças dos próprios formatos, não perdas:

- **Notas de fim** (`19-endnotes.odt`): o Writer põe as notas de fim do ODT numa página própria e
  as do DOCX logo depois do texto. Por isso são 2 páginas contra 1.
- **Linhas a frações de ponto** (`34`, `35`, `33-table-repeat-header.odt`): o LibreOffice
  posiciona as linhas de um DOCX importado frações de ponto diferente das de um ODT (3,9% a
  5% dos pixels, com o texto deslocado menos de um pixel). As quebras de página são as mesmas.
- **Colunas** (`12-sections-columns.docx`): o espaço entre colunas no ODT é dividido entre as
  duas colunas, e no DOCX fica todo à direita da primeira.

## O que muda daqui

Cada linha da tabela de recursos é um trabalho próprio: modelar o recurso em vez de só
guardá-lo. As linhas "não analisado caso a caso" pedem antes uma leitura dos relatórios
(`target/office-conformance/report.html`, seção "Between formats").
