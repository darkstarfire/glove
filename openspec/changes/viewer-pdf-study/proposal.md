# Proposta: o Visualizador como livro de estudo para PDF

## Why

O Visualizador (`crates/viewer`) abre PDF, mas só como figura:
- **Zoom lento.** Cada mudança de zoom chama o `pdftoppm`, que desenha a página inteira, grava um PNG e o app lê de volta. Medido em 13/12/2026: 0,3 a 2,3 s por página, e a nitidez para em 300 dpi.
- **Uma página por vez.** Não há rolagem contínua.
- **O texto não existe.** Não dá para selecionar, copiar nem buscar.
- **Não há marca-texto nem comentário.** Só a caneta, que serve para imagens.

O pedido do usuário: abrir um PDF de estudo no Visualizador e fazer nele o que se faz num livro de verdade. Isso inclui marca-texto com escolha de cor, comentários presos ao texto, dicionário e tradutor, com inspiração no Kindle. O zoom deve ampliar na hora e ficar nítido logo em seguida.

## What Changes

- **Motor de PDF dentro do app.** O Visualizador passa a usar a biblioteca do poppler (`libpoppler-glib`), carregada na abertura do PDF, numa linha de execução própria. Sem a biblioteca, o caminho antigo (`pdftoppm`) continua valendo, só para ler.
- **Zoom na hora, nítido em seguida.** A página é guardada em ladrilhos pela GPU. Durante o zoom a placa estica os ladrilhos que já tem. Quando o gesto para, só a parte visível é redesenhada na nova resolução. O limite de 300 dpi sai.
- **Rolagem contínua.** As páginas ficam uma abaixo da outra, com miniaturas, sumário do PDF, "ir para a página" e ajuste à largura ou à página.
- **Texto de verdade.** Selecionar arrastando, por palavra (clique duplo) e por linha (clique triplo); copiar; buscar no documento com os achados marcados; links internos e externos clicáveis.
- **Marca-texto.** Com a seleção feita, uma barra pequena oferece marca-texto em seis cores mais "Outra Cor…", sublinhar e riscar. Um modo marca-texto aplica a cor escolhida a cada nova seleção. Clicar numa marcação permite trocar a cor, comentar ou apagar.
- **Comentários.** Num trecho marcado ou em qualquer ponto da página: abre uma caixa de texto, o usuário escreve e salva, e a anotação aparece no PDF (um ícone de nota; o texto aparece ao passar o mouse e ao clicar).
- **Gravado no próprio PDF.** Marcações e comentários são anotações padrão do PDF (ISO 32000), gravadas como atualização incremental. Outros leitores as mostram, e as anotações feitas em outros leitores aparecem e podem ser editadas aqui. A gravação é automática; se o arquivo não puder ser escrito, o app oferece salvar uma cópia.
- **Caderno.** Um painel lista marcações, comentários e marcadores de página, por página e com filtro por cor. Clicar leva ao lugar. O caderno pode ser exportado em Markdown ou texto.
- **Marcadores de página e lugar da leitura.** Um marcador no canto da página (como a fita do livro). O app lembra onde a leitura parou em cada PDF e mostra o progresso.
- **Consulta sem sair da página.** Com uma palavra ou trecho selecionado: definição no dicionário (os mesmos dicionários do app Dicionário), tradução, e busca na Wikipédia pelo navegador. As palavras consultadas ficam numa lista de vocabulário no caderno.
- **Cor da página.** Branca, sépia ou noite, para ler por muito tempo.
- **Tudo pela GPU.** Ladrilhos, seleção, marcações e painéis são desenhados pela placa.

Fontes: `resources.md`.

## Capabilities

### New Capabilities
- `viewer-pdf`: leitura e estudo de PDF no Visualizador — motor, zoom, rolagem, texto, marcações, comentários, gravação no PDF, caderno, marcadores, consulta e cor da página.

### Modified Capabilities
- Nenhuma.

## Pronto quando

- **Zoom.** Na sessão oculta, com o PDF de teste: o quadro seguinte a um passo de zoom já mostra a página no tamanho novo, e os ladrilhos nítidos da parte visível chegam em menos de 150 ms depois de o gesto parar. O preparo do quadro na CPU durante o zoom e a rolagem fica abaixo de 2 ms em média.
- **Nitidez.** Um teste compara um ladrilho em zoom de 800% com a mesma região desenhada pelo `pdftoppm` na mesma resolução: diferença média por canal abaixo de 2%.
- **Texto.** Um teste seleciona um trecho conhecido do PDF de teste e confere o texto copiado, caractere por caractere. Outro confere que a busca acha todas as ocorrências que o `pdftotext` acha.
- **Anotações gravadas.** Um teste cria marca-texto, sublinhado, riscado e comentário, grava, reabre e confere tipo, cor, texto e retângulos. O arquivo gravado começa com os bytes exatos do original (atualização incremental). O `pdftotext` e o `pdfinfo` leem o arquivo sem erro, e o `pdftoppm` desenha a marcação no lugar certo (cor medida no pixel).
- **Não perder o original.** Um teste mostra que uma gravação interrompida ou recusada deixa o arquivo original intacto.
- **Caderno.** Um teste confere a exportação em Markdown de um conjunto conhecido de anotações.
- **GPU.** Um teste conta 0 pixels pintados na CPU nas peças novas (barra da seleção, marcações, caixa de comentário, caderno); os ladrilhos das páginas são a exceção anotada na spec `gpu-drawing` (desenhados pelo poppler fora do quadro).
- **Visual.** Capturas conferidas nos temas light, graphite, modern e modern-dark.
- **Testes.** Os testes do glove-view, do glove-dictionary e do glove-i18n passam.

## Fora do escopo

- Editar o conteúdo do PDF (texto, imagens, páginas), formulários e assinaturas.
- EPUB, MOBI e outros formatos de livro.
- Sincronizar anotações entre computadores.
- X-Ray, Word Wise e cartões de memorização do Kindle (o vocabulário fica como lista).
- Leitura em voz alta.
- Tradução sem internet (não há par inglês–português empacotado no Debian 13; ver `resources.md`).
