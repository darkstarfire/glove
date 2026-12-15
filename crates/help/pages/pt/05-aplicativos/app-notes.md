# Lembretes

Os Lembretes são notas adesivas que ficam na mesa, embaixo das outras janelas. Cada lembrete é uma folha colorida com texto formatado, salva sozinha a cada mudança.

## Abrir

- Clique no ícone dos Lembretes no Dock. Todos os lembretes guardados voltam para a mesa; se não houver nenhum, um lembrete novo é criado.
- Os lembretes que estavam na mesa voltam sozinhos, no mesmo lugar, quando você inicia a sessão.

## Usar

- Arquivo ▸ Novo lembrete (Ctrl+N) cria outra folha.
- Clique na folha e escreva. Não é preciso salvar.
- Arraste a folha pela faixa do alto para mudar de lugar; arraste as bordas para mudar o tamanho.
- Com o mouse sobre a folha aparecem, na faixa do alto: o × (tira o lembrete da mesa), as bolinhas de cor e, à direita, o botão que recolhe a folha.
- Recolhida, a folha mostra só a faixa do alto com a primeira linha do texto. Clique duplo na faixa também recolhe e abre.
- O × (ou Arquivo ▸ Tirar da mesa, Ctrl+W) guarda o lembrete sem apagar: ele volta quando você abrir os Lembretes pelo Dock.
- Arquivo ▸ Apagar lembrete… apaga o texto de vez, depois de confirmar.

## Formatar

- Menu Formatar: Negrito, Itálico, Sublinhado, Tachado, Maior, Menor, Cor do Texto… e Lista com Marcadores.
- Menu Cor: o papel pode ser Amarelo, Azul, Verde, Rosa, Roxo ou Cinza; Outra Cor… abre o painel de cores para qualquer outra.

## Importar e exportar

- Arquivo ▸ Importar texto… (Ctrl+Shift+I) põe no lembrete o conteúdo de um arquivo .rtf, .txt ou .md.
- Arquivo ▸ Exportar… (Ctrl+Shift+E) grava o lembrete num arquivo .rtf, com a formatação. Se você der um nome terminado em .txt ou .md, vai só o texto.

## Atalhos

- Ctrl+N: Novo lembrete. Ctrl+W: Tirar da mesa.
- Ctrl+Shift+I: Importar texto… Ctrl+Shift+E: Exportar…
- Ctrl+Z: Desfazer. Ctrl+Shift+Z: Refazer. Ctrl+X, Ctrl+C, Ctrl+V: Recortar, Copiar, Colar. Ctrl+A: Selecionar tudo.
- Ctrl+B, Ctrl+I, Ctrl+U: Negrito, Itálico, Sublinhado. Ctrl+Shift+X: Tachado.
- Ctrl+= e Ctrl+-: Maior e Menor.
- Ctrl+Shift+T: Cor do Texto… Ctrl+Shift+L: Lista com Marcadores. Ctrl+Shift+C: Outra Cor… (a cor do papel).

## Onde ficam

- Em ~/.local/share/glove/notes/, três arquivos pequenos por lembrete: o texto (.rtf), a cor do papel (.color) e o tamanho e o estado (.meta).
