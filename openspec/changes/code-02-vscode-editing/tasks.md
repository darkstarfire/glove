## 1. Medição
- [x] 1.1 `crates/code/tests/vscode_behaviour.rs`: a tabela de casos (texto com marcas `|` para os
      cursores e `[..]` para a seleção, teclas, resultado esperado) e o executor. Os casos vêm da
      documentação do VS Code (resources.md).
- [x] 1.2 Tabela do Emmet (40 abreviações → texto esperado), conferida uma vez com o Emmet de referência.

## 2. Pares e Tab Out
- [x] 2.1 Fechar, pular e apagar pares; envolver a seleção; por linguagem (`autoclose_before`, aspas
      dentro de palavra não fecham). Casos na tabela.
- [x] 2.2 Tab Out (`"tab_out"`), com os 12 casos; Shift+Tab volta para antes do par.
- [x] 2.3 Fechar tag e renomear o par da tag (HTML, JSX/TSX, Vue, Svelte, XML).

## 3. Seleção e linhas
- [x] 3.1 Ctrl+D, Ctrl+Shift+L, Ctrl+K Ctrl+D, Ctrl+U.
- [x] 3.2 Expandir e encolher a seleção (palavra, aspas, colchetes, linha, bloco; pelo tree-sitter na
      mudança 3).
- [x] 3.3 Linhas: do mide `src/code/edit.rs` (comentar, duplicar, mover), mais apagar, juntar,
      ordenar, maiúsculas e minúsculas, espaço final, nova linha acima e abaixo, comentário de bloco.
- [x] 3.4 Recuo automático, ao colar, e detectar o recuo do arquivo.

## 4. Ver o código (glove-ui `code_view`)
- [x] 4.1 Dobrar por recuo; a API para o LSP e o tree-sitter darem as faixas; ícones na margem.
- [x] 4.2 Guias de recuo, pares coloridos, destacar o par e as ocorrências.
- [x] 4.3 Sticky scroll.
- [x] 4.4 Minimapa (desenhado pela GPU a partir das cores das linhas, em escala).
- [x] 4.5 Quebra de linha, espaços visíveis, réguas, modo Zen e breadcrumbs.
- [x] 4.6 Medir com o `code-bench` (metas da mudança 1).

## 5. Escrever mais rápido
- [x] 5.1 Trechos: do mide `src/code/snippets.rs` e o `expand_snippet` do `lsp.rs`; pular entre os
      campos com Tab, escolhas e variáveis (`$TM_FILENAME`, `$CURRENT_YEAR`…).
- [x] 5.2 Emmet: `crates/code/src/core/emmet.rs`, o analisador de abreviações e a saída HTML/JSX/CSS.
      Tabela da tarefa 1.2.

## 6. Arquivo e navegação
- [x] 6.1 `.editorconfig` e salvar automático.
- [x] 6.2 O mecanismo de formatar (documento, seleção, ao salvar, ao colar), chamando quem a linguagem
      tiver (o LSP na mudança 3).
- [x] 6.3 Voltar e avançar, ir para o par, marcadores.

## 7. Fim
- [x] 7.1 Ajuda (a tabela de atalhos, pt e en), traduções, testes, `code-bench`, versão do Glove OS.

## Feito (0.15.219)
- 1.1: `crates/code/tests/vscode_behaviour.rs`, 51 casos (pares, Tab Out, digitar e apagar, linhas,
  seleção, colar). Dois achados corrigidos: Enter entre `{}` leva o `}` para a linha de baixo, e
  expandir a seleção com o cursor no fim de uma palavra pega a palavra.
- 1.2: a tabela do Emmet fica nos testes de `core/emmet.rs` (conferida com a saída do Emmet do VS Code).
- 3.2: expandir e encolher por palavra, aspas, colchetes, linha e arquivo; o tree-sitter entra na mudança 3.
- 3.4: colar várias linhas leva o bloco ao recuo do cursor (`auto_indent_on_paste`).
- 4.1: dobrar por recuo e por colchetes, a coluna de dobras na margem, o "⋯" na linha dobrada.
- 6.2: formatar o documento e a seleção (Ctrl+K Ctrl+F, `rangeFormatting`), e ao salvar. Formatar ao
  colar fica para quando houver um formatador que não seja o LSP.
- Pendentes: 4.6 (o `tools/code-bench`) e 7.1 vão com a etapa F do code-08.

## Feito em 0.15.233
- 1.2: a tabela do Emmet tem 43 casos (`core/emmet.rs`, `the_table_of_abbreviations`).
- 4.6: medido com o `tools/code-bench` (os números no code-03, 0.15.232): o preparo do quadro com
  p99 abaixo de 3,5 ms ao digitar e rolar no arquivo de 1 milhão de linhas, com o minimapa, as
  guias, o sticky scroll e as dobras ligados.
- 6.2: formatar ao colar (`format_on_paste`, `editor.formatOnPaste` do VS Code): o kit diz a faixa
  colada (`CodeResponse.pasted`) e o servidor formata só ela. Os servidores de CSS, HTML e JSON do
  VS Code só formatam com `provideFormatter` no início: agora vai, e o Ctrl+Shift+I passa a
  formatar esses arquivos também.
- 7.1: a seção Atalhos na Ajuda (pt e en), gerada da tabela dos comandos; traduções; versão.
