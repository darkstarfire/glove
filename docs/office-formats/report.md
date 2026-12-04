# Relatório final: documentos ODT e DOCX no Editor

Fechamento da mudança OpenSpec `office-documents`, em 04/12/2026. Todos os números saíram de
`office-conformance` (`README.md`), com o LibreOffice 26.8 como referência de aparência e o
ODF Validator e o Open XML SDK como validadores. O Word não entrou na medição.

## Metas da spec "Relatório de conformidade"

| Meta | Alvo | ODT | DOCX |
|---|---|---|---|
| Validadores, documentos próprios | 100% | 100% (35/35) | 100% (35/35) |
| Validadores, corpus | 100% | 100% (114/114) | 100% (267/267) |
| Ida e volta equivalente, documentos próprios | 100% | 100% (35/35) | 100% (35/35) |
| Ida e volta equivalente, corpus | 98% | 98,2% (112/114) | 100% (267/267) |
| Mesma aparência no LibreOffice (≤1% por página) | 95% | 99,3% (148/149) | 100% (302/302) |
| Editor pagina como o LibreOffice | 90% | 95,3% (142/149) | 90,7% (274/302) |
| 100 páginas abrem em ≤ 2 s | 100% | 100% (2/2) | 100% (2/2) |
| 100 páginas gravam em ≤ 1 s | 100% | 100% (2/2) | 100% (2/2) |

Todas as metas da spec foram atingidas nos dois formatos.

## Entre formatos (tarefa 7.2)

| Meta | Alvo | Resultado |
|---|---|---|
| Validadores, entre formatos | 100% | 100% (451/451) |
| Mesma aparência, documentos próprios | 90% | 91,4% (64/70) |
| Mesma aparência, corpus | 90% | 63,5% (242/381) |

O alvo de aparência no corpus é da lista de tarefas, não da spec, e não foi atingido. As
falhas por recurso e o motivo de cada uma estão em `cross.md`.

## Desempenho (tarefa 8.2)

Medido com `GLOVE_PROF=1` na sessão oculta (Xvfb, `LP_NUM_THREADS=2`), com o Editor da versão
0.15.58. "Na tela" conta desde o início da abertura até o primeiro quadro desenhado.

| Documento | Páginas | Leitura | Na tela | Gravação |
|---|---|---|---|---|
| `34-long-100-pages.docx` | 97 | 18 ms | 239 ms | 40 ms |
| `34-long-100-pages.odt` | 97 | 9 ms | 235 ms | 23 ms |
| `35-long-100-tables-images.docx` | 99 | 123 ms | 344 ms | 249 ms |
| `35-long-100-tables-images.odt` | 99 | 44 ms | 281 ms | 193 ms |

O corpus não tem documento de 100 páginas; o maior, `poi/drawing.docx`, tem 23. Por isso a
medida usa os dois documentos longos próprios. As imagens só são decodificadas ao desenhar,
e a leitura em fluxo não foi necessária.

## Teste completo na sessão oculta (tarefa 9.1)

Quatro documentos do corpus, cada um aberto no Editor da sessão oculta:

- `poi/drawing.docx`: 23 páginas, tabelas, imagens e formas;
- `libreoffice/ooxmlexport/image-comment-at-char.docx`: comentário em volta de uma imagem;
- `libreoffice/odfimport/fdo55814.odt`: tabela, seção e campos;
- `libreoffice/ooxmlexport/comments-nested.odt`: comentários aninhados.

Em cada um, o mesmo roteiro: editar o primeiro parágrafo, salvar no mesmo formato (Ctrl+S),
salvar no outro (Salvar Como) e exportar PDF (Salvar Como `.pdf`). Resultados:

- **Mesmo formato.** O juiz semântico contra o original do corpus acha uma diferença em cada
  arquivo: o texto editado. Os validadores acham nos gravados só os erros que os originais já
  tinham.
- **Outro formato.** Os quatro passam nos validadores. A folha de aviso apareceu no
  `drawing.docx`, que tem tabelas dentro de formas e etiquetas inteligentes sem equivalente no
  ODT. Nos outros três não havia o que perder. Comentários, imagens e a edição chegaram ao
  arquivo convertido.
- **PDF.** Os quatro PDFs não têm nenhum marcador de conteúdo preservado (U+FFFC), e o
  `drawing` tem as mesmas 23 páginas.
