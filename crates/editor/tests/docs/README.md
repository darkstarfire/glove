# Documentos próprios de teste

Cada arquivo testa um recurso das specs de `openspec/changes/office-documents`.
As fontes ficam em `src/*.fodt` (ODT plano, escrito à mão); os `.odt` e `.docx` saem delas pelo
LibreOffice, num perfil isolado, com:

    cargo run -p glove-edit --example office-conformance -- fixtures

| Arquivo | O que testa |
|---|---|
| 01-paragraph-styles | Estilos de parágrafo com herança |
| 02-character-formatting | Formatação de caractere direta e por estilo |
| 03-paragraph-formatting | Alinhamento, recuos, espaçamento e entrelinha |
| 04-tabs | Paradas de tabulação à esquerda, centro, direita, decimal e com preenchimento |
| 05-bullet-list | Lista com marcadores em três níveis |
| 06-numbered-multilevel | Lista numerada multinível 1.1.1 com formatos diferentes por nível |
| 07-list-restart | Numeração que continua depois de um parágrafo e outra que recomeça |
| 08-table-simple | Tabela 3×4 com cabeçalho em negrito |
| 09-table-merged | Células mescladas na horizontal e na vertical |
| 10-table-borders-shading | Bordas diferentes por lado, sombreamento e alinhamento vertical |
| 11-table-nested | Tabela dentro de célula de outra tabela |
| 12-sections-columns | Seção de duas colunas com separador entre texto de uma coluna |
| 13-page-orientation | Página retrato seguida de página paisagem (duas páginas-mestras) |
| 14-page-margins | Margens assimétricas e papel Carta |
| 15-header-footer | Cabeçalho e rodapé com número de página e total |
| 16-header-first-page | Primeira página sem cabeçalho, demais com cabeçalho |
| 17-header-even-odd | Cabeçalhos diferentes em páginas pares e ímpares |
| 18-footnotes | Notas de rodapé, uma com dois parágrafos e formatação |
| 19-endnotes | Notas de fim |
| 20-image-inline | Imagem na linha do texto |
| 21-image-floating | Imagem flutuante ancorada no parágrafo, com texto em volta |
| 22-fields | Campos: página, total, data, título, autor, contagem de palavras |
| 23-table-of-contents | Sumário gerado a partir dos títulos |
| 24-hyperlinks-bookmarks | Hiperligação externa, marcador e referência cruzada |
| 25-comments | Comentário sobre um trecho e resposta |
| 26-tracked-changes | Alterações controladas: inserção, exclusão e mudança de formato |
| 27-textbox | Caixa de texto ancorada no parágrafo, com borda |
| 28-shape | Formas: retângulo com texto e linha |
| 29-breaks | Quebra de página, quebra de linha e espaço não separável |
| 30-document-properties | Propriedades do documento: título, assunto, palavras-chave, autor, datas |
| 31-scripts-rtl-cjk | Texto em árabe (direita para a esquerda), hebraico e chinês |
| 32-styled-runs-in-table-list | Lista e formatação dentro de células de tabela |
| 33-table-repeat-header | Tabela longa que atravessa páginas, com linha de cabeçalho repetida |
| 34-long-100-pages | Documento longo (cerca de 100 páginas) para medir tempo de abrir e salvar |
