# Fontes

## Código atual

- O app hoje: `crates/viewer/src/main.rs` (1529 linhas). Imagens e PDF na mesma janela; PDF por `pdfinfo` e `pdftoppm` numa linha de execução, uma página por vez, até 300 dpi.
- Dicionários: `crates/dictionary/src/dict.rs` (StarDict e dictd, `load_all`, `prefix`, `definition`).
- Figuras guardadas pela GPU e esticadas por ela: `Canvas::draw_sprite` em `ui/crates/paint/src/draw.rs`; comandos em `ui/crates/paint/src/gpu.rs` (`GCmd::Sprite`).
- Texto rico e seleção (referência de comportamento): `crates/editor/src/view.rs`.
- Pedidos de rede no projeto: `curl` como processo (`crates/prefs/src/atualizar.rs`).
- Lista de pacotes da ISO: `data/iso/package-lists/glove.list.chroot`.

## Medições de partida (13/12/2026, neste computador)

- `pdftoppm -png` de uma página A4: 331 ms (108 dpi) e 932 ms (300 dpi) num formulário simples; 653 ms e 2254 ms numa página cheia de texto. Fora o tempo de ler o PNG.
- Protótipo com `libpoppler-glib` 25.03 (`poppler_page_render` num ladrilho de 1024×1024 px): 0,6 a 4,5 ms nas escalas 1,5×, 4× e 8×.
- O mesmo protótipo criou marca-texto e nota, gravou e releu: o arquivo novo começa com os bytes do original, e `/QuadPoints` sai na ordem alto-esquerda, alto-direita, baixo-esquerda, baixo-direita.

## Externas (conferidas em 13/12/2026)

### Kindle (comportamento de referência)
- Guia do usuário do Kindle Colorsoft: https://d1ergij2b6wmg5.cloudfront.net/kug/kindle_colorsoft/v1/en-US/html/kug.html — marca-texto em quatro cores com a última lembrada, nota com ícone no fim do trecho, marcador no canto da página, consulta com cartões de dicionário, Wikipédia e tradução, vocabulário automático, busca no livro, "ir para", progresso, Page Flip.
- Caderno (marcações, notas e marcadores numa lista, filtro por cor): https://www.amazon.com/gp/help/customer/display.html?nodeId=TS3oZMNGd9T0s62hVd
- Notas: https://www.amazon.com/gp/help/customer/display.html?nodeId=TdBeNrSrTNVBE7vnyP

### Outros leitores
- Pré-Visualização do macOS, marcar texto e modo marca-texto: https://support.apple.com/guide/preview/highlight-underline-and-strike-out-text-prvw757d4d5b/mac
- Pré-Visualização, notas e lista "Destaques e Notas": https://support.apple.com/guide/preview/add-notes-and-speech-bubbles-to-a-pdf-prvw7450efd7/mac
- Evince, anotações e lista por página: https://help.gnome.org/users/evince/stable/annotations.html.en e https://help.gnome.org/users/evince/stable/annotations-navigate.html.en
- Okular: https://docs.kde.org/stable_kf6/en/okular/okular/annotations.html

### Norma do PDF (ISO 32000-1:2008)
- Cópia livre: https://opensource.adobe.com/dc-acrobat-sdk-docs/pdfstandards/PDF32000_2008.pdf
- Seções usadas: 7.5.6 (atualização incremental), 8.3.2.3 (origem embaixo à esquerda), 12.5.2 (dicionário de anotação: `/Rect`, `/Contents`, `/C`, `/M`, `/NM`), 12.5.6.2 (anotações de marcação: `/T`, `/Popup`, `/CA`), 12.5.6.4 (nota de texto), 12.5.6.10 (`Highlight`, `Underline`, `StrikeOut`, `Squiggly`, `/QuadPoints`), 12.5.6.14 (pop-up).

### poppler-glib
- Página: https://poppler.freedesktop.org/api/glib/poppler-Poppler-Page.html
- Anotação: https://poppler.freedesktop.org/api/glib/poppler-Poppler-Annotation.html
- Documento: https://poppler.freedesktop.org/api/glib/PopplerDocument.html
- Cuidados lidos no código da 25.03:
  - `get_text_layout`, seleção e `render` usam origem no alto à esquerda; anotações, links e `find_text` usam a origem do PDF (embaixo à esquerda).
  - Um documento não pode ser usado por duas linhas de execução ao mesmo tempo (o Evince usa uma trava só): https://gitlab.freedesktop.org/poppler/poppler/-/issues/666
  - `poppler_document_save` grava atualização incremental, abre o destino para escrita e falha se o arquivo mudou desde a abertura: gravar num temporário e renomear.
  - Apagar anotação guardada direto em `/Annots`: https://gitlab.freedesktop.org/poppler/poppler/-/issues/1843

### Tradução
- MyMemory: https://mymemory.translated.net/doc/spec.php e https://mymemory.translated.net/doc/usagelimits.php — `GET https://api.mymemory.translated.net/get?q=…&langpair=en|pt-BR`, até 500 bytes por pedido e 5000 caracteres por dia sem conta. O texto sai do computador e fica guardado pelo serviço: https://mymemory.translated.net/terms-and-conditions
- Sem internet não há opção empacotada: o Apertium do Debian 13 não tem o par inglês–português (https://tracker.debian.org/pkg/apertium), e o Argos Translate não está no Debian (https://github.com/argosopentech/argos-translate).

### Dicionários no Debian 13 (formato dictd, lidos pelo app sem servidor)
- `dict-freedict-eng-por` e `dict-freedict-por-eng`: https://tracker.debian.org/pkg/freedict
- `dict-gcide` (inglês, Webster 1913): https://tracker.debian.org/pkg/dict-gcide
- `dict-wn` (WordNet 3.0): https://tracker.debian.org/pkg/wordnet

## Ferramentas de verificação

- `pdftotext`, `pdfinfo`, `pdftoppm` (poppler-utils): juízes independentes do texto, da validade do arquivo gravado e do lugar das marcações.
- Sessão oculta com `GLOVE_PROF` para os tempos de quadro.
