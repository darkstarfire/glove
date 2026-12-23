Referência do mide: clone raso em uma pasta temporária (`git clone --depth 1
https://github.com/fabioaacarneiro/mide`). "mide:" abaixo é o caminho dentro dele.

## 1. Medição
- [ ] 1.1 (pendente: medido à mão em 0.15.211, ver 5.2) `tools/code-bench` (novo): gera o corpus (1 milhão de linhas, 50 MB, projeto de 5 mil
      arquivos), roda o gcode na sessão oculta pelo `GLOVE_DEBUG_CTL` e mede a janela pronta, o preparo
      do quadro na CPU (p50/p99) ao digitar e rolar, a memória e os quadros parado. Escreve um relatório
      em texto. O gcode registra os tempos com `GLOVE_CODE_TRACE=1`.

## 2. O componente de código no glove-ui
- [x] 2.1 `ui/crates/ui/src/code/doc.rs`: documento em `ropey`, cursores (`Vec<Selection>`, o primeiro é
      o principal), desfazer por edições agrupadas (do mide-ui `kit/textarea.rs`: `Change`,
      `last_change`), versão e modificado. Testes sem janela.
- [x] 2.2 Movimentos e edições com vários cursores: caractere, palavra, linha, página, início e fim,
      seleção por Shift, apagar, colar com vários cursores (um trecho por cursor quando o número bate).
      Testes.
- [x] 2.3 `code_view`: só as linhas visíveis, o cache de linhas moldadas por (linha, versão), números de
      linha, linha atual, seleção, cursores piscando (sem redesenhar parado: o piscar usa um timer),
      rolagem suave pela GPU e linhas longas em pedaços.
- [x] 2.4 Decorações: cores por trecho, sublinhados ondulados, texto no fim da linha, marcas na margem e
      a API para os outros pedirem (como o `Decorations` do mide-ui).
- [x] 2.5 Mouse: clique, arrastar, clique duplo e triplo, Alt+clique (mais um cursor) e
      Shift+Alt+arrastar (seleção em coluna).
- [x] 2.6 Versão do kit, testes do kit, push do glove-ui.

## 3. O app
- [x] 3.1 `crates/code` (glove-code) no workspace e no `glove-apps` (nomes `gcode` e `glove-code`);
      `core/` e `ui/` como no design.
- [x] 3.2 Do mide: `src/code/project.rs` (Ir para arquivo), `search.rs` (busca no projeto), `edit.rs`
      (comentar, duplicar e mover linhas), `panes.rs` (divisão), `session.rs`, `lang.rs` +
      `highlight.rs` (realce próprio), `icons.rs` + `file_icons_gen.rs`. Ajustar ao rope e manter os
      testes.
- [x] 3.3 Do mide: `config.rs`, `settings_json.rs`, `jsonc.rs`, `zed.rs`. Pasta `~/.config/glove/code/`
      e importação também do `settings.json` do VS Code (só as chaves equivalentes; tabela no código).
- [x] 3.4 Janela: árvore de arquivos (referência: mide `bin/mide-code/tree.rs`), abas, divisão, barra de
      status (linha:coluna, linguagem, recuo, fim de linha, codificação), vigiar a pasta (inotify) e
      recarregar o arquivo mudado por fora quando não há alterações.
- [x] 3.5 Paleta de comandos (Ctrl+Shift+P), Ir para arquivo (Ctrl+P), Ir para linha (Ctrl+G), buscar e
      substituir no arquivo (Ctrl+F e Ctrl+H, com expressão regular, diferenciar maiúsculas e palavra
      inteira) e no projeto (Ctrl+Shift+F). Os atalhos do VS Code são o padrão.
- [x] 3.6 Preferências em janela própria (`open_dialog_window`), seções numa barra lateral como nas IDEs
      grandes; gravam no `settings.json`; "Abrir settings.json".
- [x] 3.7 Terminal integrado (Ctrl+`) com o emulador do `crates/term` (expor como biblioteca se faltar),
      com abas e o shell na pasta do projeto.
- [x] 3.8 Arquivos: salvar mantendo permissões e links (como o Editor, v0.15.202), Salvar como,
      codificação e fim de linha, salvar automático (opção), pedir ao fechar com alterações (diálogo em
      janela própria).

## 4. Linha de comando
- [x] 4.1 Os argumentos `.`, pasta, `arquivo:linha:coluna`, `-n`, `-r`, `-w`, `-d a b`, `-` (entrada
      padrão), `--version`, `--help`. Testes do analisador.
- [x] 4.2 O socket em `$XDG_RUNTIME_DIR/glove-code.sock`, o pedido em JSON e a resposta do `--wait`; o
      socket morto é apagado. Teste com dois processos.

## 5. Fim
- [x] 5.1 `.desktop` (tipos de código e "Abrir com"), ícone, Ajuda `app-code.md` (pt e en),
      traduções em `locales/en.po`.
- [x] 5.2 Verificar as metas do proposal com o `tools/code-bench` e anotar os números aqui; cpu-audit;
      testes; versão do Glove OS.

## Feito em 0.15.211
- Medido à mão na sessão oculta (llvmpipe, pintura na CPU): parado com o cursor piscando 0,4% de
  um núcleo; abrir e colorir 200 mil linhas (10 MB) 0,23 s de CPU; 8 letras digitadas nesse
  arquivo 0,35 s de CPU no total (as cores do arquivo inteiro de novo; o incremental vem com o
  tree-sitter no code-03); memória 130–190 MB.
- Ficou para o code-02: a divisão do editor (panes) e o `tools/code-bench` (1.1).
- O realce de 3.2 é o próprio (lang.rs + highlight.rs); os ícones de arquivo são os do glove-paint.
