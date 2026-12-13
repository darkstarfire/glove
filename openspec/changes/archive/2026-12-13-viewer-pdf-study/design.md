# Design

## Context

O Visualizador mostra imagens e PDF na mesma janela. O PDF hoje é uma figura por página, feita pelo `pdftoppm`. As fontes e as medições de partida estão no `resources.md`.

## Goals / Non-Goals

**Goals:** zoom imediato e nítido; rolagem contínua; texto; marcações e comentários gravados no PDF; caderno; consulta; tudo pela GPU.

**Non-Goals:** editar o conteúdo do PDF, formulários, outros formatos, sincronização (ver a proposta).

## Decisions

### 1. Biblioteca: poppler-glib carregada em tempo de execução
O app carrega `libpoppler-glib.so.8`, `libcairo.so.2`, `libgobject-2.0.so.0` e `libglib-2.0.so.0` com `libloading` (já usado no projeto), e declara à mão só as funções que usa.
- Não exige pacote `-dev` para compilar, nem aqui nem na CI.
- Sem a biblioteca, o PDF abre pelo `pdftoppm` como hoje, só para ler.
- O pacote do Glove passa a depender de `libpoppler-glib8t64`.

Alternativas descartadas: MuPDF (AGPL e fora da instalação), PDFium (não empacotado no Debian), continuar com o `pdftoppm` (não dá texto com posição nem grava anotações).

### 2. Uma linha de execução dona do documento
O poppler não permite duas linhas de execução no mesmo documento. Uma linha (`engine`) é dona do `PopplerDocument` e atende pedidos por um canal:
- desenhar um ladrilho (página, escala, canto, geração);
- texto e caixas de uma página;
- busca;
- ler, criar, mudar e apagar anotações;
- gravar;
- sumário e links.

Os pedidos de ladrilho têm prioridade por distância da tela, e um pedido de geração antiga é descartado sem desenhar. As respostas voltam por outro canal, e a interface as recolhe no começo do quadro.

### 3. Ladrilhos
- Cada página, numa escala, é dividida em ladrilhos de 512×512 px de tela.
- O cairo desenha o ladrilho em RGB; a linha do motor converte para o formato da GPU e aplica a cor da página (sépia, noite) ali mesmo, fora do quadro.
- A interface guarda os ladrilhos numa memória com teto (256 MB) e os desenha com `draw_sprite`: a GPU guarda a textura e a move e estica.
- **Zoom:** enquanto não chegam os ladrilhos da escala nova, os da escala anterior são desenhados esticados. Os novos entram por cima quando chegam. O pedido da escala nova só sai quando o zoom fica 80 ms parado.
- **Rolagem:** pede-se a parte visível e uma margem de um ladrilho.
- Uma figura da página inteira em escala baixa serve de fundo imediato para qualquer zoom.

### 4. Coordenadas
Tudo na interface usa pontos da página com origem no alto à esquerda (como o texto do poppler). A conversão para a origem do PDF (embaixo à esquerda) acontece num só lugar, na fronteira das anotações (`to_pdf` / `from_pdf`), com teste.

### 5. Texto
`poppler_page_get_text` e `poppler_page_get_text_layout` dão um retângulo por caractere. A interface monta linhas (caracteres com a mesma base) e palavras. A seleção é um intervalo de caracteres por página, na ordem do poppler. O realce da seleção é um retângulo por linha, desenhado pela GPU sobre o ladrilho.

### 6. Anotações
- Modelo próprio (`Annot { id, page, kind, color, quads, rect, text, author, modified }`), lido do PDF ao abrir cada página.
- Marca-texto, sublinhado e riscado viram `Highlight`, `Underline` e `StrikeOut`, com um quadrilátero por linha.
- Comentário num trecho é o `/Contents` da própria marcação. Nota solta é uma anotação `Text`.
- Depois de criar, mudar ou apagar, os ladrilhos tocados são redesenhados: quem desenha a marcação é o poppler, e o que se vê é o que os outros leitores verão.
- Para a resposta ser imediata, a interface desenha a marcação nova pela GPU até o ladrilho chegar.

### 7. Gravação
- Automática, 2 s depois da última mudança e ao fechar.
- `poppler_document_save` para um arquivo temporário na mesma pasta; depois `rename` por cima do original. O original só é trocado com o temporário completo.
- O poppler recusa gravar se o arquivo mudou no disco desde a abertura: o app avisa e oferece salvar uma cópia.
- Pasta sem escrita ou PDF que proíbe anotações: aviso e "Salvar uma Cópia…".

### 8. O que não cabe no PDF
Marcadores de página, lugar da leitura, zoom, cor da página e vocabulário ficam em `~/.local/share/glove/viewer/books/<id>.toml`. O `<id>` vem do identificador do PDF (`poppler_document_get_id`), ou do caminho quando ele não existe. Assim o arquivo pode mudar de pasta.

### 9. Consulta
- **Dicionário:** o módulo `dict` do app Dicionário vira público e é usado aqui. A palavra é procurada como está e sem flexão simples (plural, `-ing`, `-ed`).
- **Tradução:** MyMemory por `curl`, numa linha de execução, só depois da concordância guardada em `viewer.toml`. Trechos acima de 500 bytes são cortados em frases.
- **Wikipédia:** abre o endereço da busca no navegador padrão.
- A ISO passa a trazer `dict-freedict-eng-por`, `dict-freedict-por-eng` e `dict-wn`.

### 10. Organização do código
`crates/viewer/src/`:
- `main.rs`: a janela, as imagens e a escolha entre imagem e PDF;
- `pdf/ffi.rs`: as funções do poppler, cairo e glib;
- `pdf/engine.rs`: a linha de execução do documento;
- `pdf/model.rs`: páginas, texto, seleção, anotações, conversões (puro, testável);
- `pdf/store.rs`: o arquivo por livro;
- `pdf/reader.rs`: a interface de leitura;
- `pdf/lookup.rs`: dicionário, tradução e vocabulário.

### 11. Quem julga
- **Nitidez e lugar das marcações:** o `pdftoppm`, sobre o mesmo arquivo.
- **Texto e busca:** o `pdftotext`.
- **Arquivo gravado:** `pdfinfo` e `pdftotext` sem erro, e comparação de bytes com o original.
- **Tempos:** `GLOVE_PROF` na sessão oculta; o tempo dos ladrilhos é medido pelo próprio motor e escrito no registro.
- **GPU:** teste que conta os pixels de `GCmd::Image`.

## Risks / Trade-offs

- **Versão da biblioteca.** As funções usadas existem desde o poppler 0.26; o nome do arquivo (`.so.8`) é o do Debian 12 e 13. Se mudar, o app cai no caminho antigo e avisa.
- **Gravar no arquivo do usuário.** Mitigado pelo temporário + `rename`, pelo teste de original intacto e pelo aviso quando o arquivo mudou por fora.
- **PDF digitalizado (sem texto).** Não há o que selecionar: o app diz isso, e a nota solta continua valendo.
- **Memória.** O teto de ladrilhos é fixo; em zoom alto só a parte visível existe.
- **Tradução.** Sai do computador e tem limite diário; fica atrás de uma concordância explícita.

## Migration Plan

Etapas publicáveis, nesta ordem: motor e zoom; texto e busca; marcações, comentários e gravação; caderno, marcadores e lugar; consulta e cor da página.
