## 1. Medição
- [x] 1.1 Servidor LSP falso para os testes (`tests/fake_lsp.rs`), que responde por um roteiro.
- [x] 1.2 Corpus de linguagens (`tests/corpus/<linguagem>/`, com marcas de posição) e o teste de
      integração com os servidores reais (pulado sem o servidor).
- [x] 1.3 Passo no `code-bench`: digitar com um servidor lento falso (resposta de 500 ms) e medir o
      quadro.

## 2. LSP
- [x] 2.1 Do mide `src/code/lsp.rs`: o cliente, os tipos e os testes. Trocar o envio do texto inteiro
      pelo incremental (`TextDocumentSyncKind::Incremental`), a partir das edições do rope.
- [x] 2.2 Do mide `bin/mide-code/lsp_ui.rs` (só a referência de comportamento): a lista do completar com
      os ícones de tipo (`icons.rs`), o painel da documentação sempre à direita, a assinatura só dentro da
      chamada, os diagnósticos alinhados à direita (as correções da revisão do mide de 03/11/2026, em
      `docs/code-revisao-2026-11-03.md` do mide).
- [x] 2.3 Referências, implementação, definição de tipo e o painel Referências.
- [x] 2.4 Símbolos do projeto (Ctrl+T, 0.15.224), semantic tokens (0.15.225), folding (0.15.226; a seleção cresce pelo kit), folding e selection ranges (alimentam a
      mudança 2).
- [x] 2.5 Hierarquia de chamadas e de tipos.
- [x] 2.6 Code lens (no `code_view`: uma linha fina acima da declaração, clicável).
- [x] 2.7 `workspace/executeCommand`, `applyEdit`, `didChangeWatchedFiles`, `configuration`, vários
      servidores por arquivo e a mesclagem dos completares.

## 3. Tree-sitter
- [x] 3.1 Do mide `src/code/syntax.rs` e `colorizer.rs`: as gramáticas WASM das extensões e as cores
      numa thread, com o `shift_spans` para não piscar.
- [x] 3.2 (pelo `foldingRange` do servidor, 0.15.226; as consultas `.scm` ficam para depois) Dobrar, expandir a seleção e recuo pelas consultas (`folds.scm`, `indents.scm`,
      `brackets.scm`).
- [x] 3.3 Testes de instantâneo das cores.

## 4. Extensões do Zed
- [x] 4.1 Do mide `src/code/extensions.rs`, `themes.rs`, `snippets.rs`: ler as extensões em
      `~/.local/share/glove/code/extensions/` e, só para leitura, as do Zed.
- [x] 4.2 Do mide `src/code/wasm_ext.rs` (o host da interface `zed:extension`, com o WIT em
      `data/zed-extension-api/` do mide): servidores das extensões, `initialization_options` e
      configurações.
- [x] 4.3 Do mide `src/code/store.rs` + `bin/mide-code/store_ui.rs` (referência): a loja em janela
      própria.
- [x] 4.4 Temas do Zed aplicados ao editor; o tema do Glove (claro e escuro) como padrão.

## 5. Servidores
- [x] 5.1 Tabela dos servidores conhecidos (do mide `config.rs` `default_servers`, mais `eslint`,
      `tailwindcss-language-server`, `emmet-language-server`, `@angular/language-server`,
      `svelte-language-server`, `@vue/language-server`, `lemminx`): como achar, como instalar e a
      versão.
- [x] 5.2 Instalar para a pasta do usuário (npm com prefixo próprio, ou o lançamento do GitHub com a
      soma conferida); atualizar; remover.
- [x] 5.3 A faixa "Instalar o servidor de X", o painel de estado dos servidores e o registro de cada um.

## 6. Painéis
- [x] 6.1 Problemas (Ctrl+Shift+M), Estrutura e o estado na barra de status.

## 7. Fim
- [x] 7.1 Corpus, testes, `code-bench`, as três extensões reais, Ajuda, traduções, versão do Glove OS.

## Feito em 0.15.212
- Cliente LSP (`core/lsp.rs`): o texto segue por mudanças (`Incremental`, o texto inteiro antes do
  `initialize`), posições em UTF-8 ou UTF-16, snippets, `applyEdit`, `configuration`, `executeCommand`,
  `$/progress`, `language/status` do jdtls, as edições dos servidores reduzidas ao que muda (`refine`: o
  rename do jdtls manda as duas linhas numa edição só) e o registro `GLOVE_CODE_LSP_TRACE=arquivo`.
- Tabela dos servidores (`core/servers.rs`): jdtls, TypeScript, CSS, HTML, JSON, YAML, Bash, Pyright,
  Dockerfile (npm com prefixo próprio), Rust, Go, clangd, Kotlin, lemminx (do sistema). Instalar pela
  barra de status, sem senha.
- No app (`app/ide.rs`): a lista do completar com os ícones de tipo, filtro e ordem (o nome igual ao
  digitado primeiro), a documentação ao lado (pedida com `completionItem/resolve`), os imports que o
  item traz; a assinatura com o parâmetro atual; os diagnósticos sublinhados, contados na barra de
  status, F8/Shift+F8 e o painel Problemas (Ctrl+Shift+M); o hover depois de 500 ms parado; definição
  (Ctrl+clique, F12), definição do tipo, implementações, referências na barra lateral; correção rápida
  (Ctrl+.), organizar imports (Shift+Alt+O), formatar (Ctrl+Shift+I) e ao salvar, renomear (F2).
- Medido: com o jdtls parado, o gcode gasta 0,3% de um núcleo (o cursor piscando) e o jdtls 0%.
- Ficam: o 1 (servidor falso por roteiro além do teste do cliente, corpus, `code-bench`), 2.2 (o
  painel da documentação "sempre à direita": hoje à direita, à esquerda, embaixo ou nenhum), 2.4–2.6,
  2.7 (`didChangeWatchedFiles`, vários servidores por arquivo), 3, 4, 5.1 (eslint, tailwind, emmet,
  angular, svelte, vue), 5.2 (atualizar e remover), 5.3 (o painel de estado dos servidores).

## Feito em 0.15.232
- 1.2: `tests/corpus/<linguagem>/` (Python, TypeScript, Rust, CSS, HTML), o texto com as marcas
  `⟨nome⟩` e um `expect.json` (o completar tem tal item, um problema começa na marca, a definição vai
  para a linha, o hover diz tal coisa). `tests/lang_corpus.rs` sobe o servidor real como o Glove Code
  (`servers::launch`) e pula a linguagem sem ele: `cargo test --release -p glove-code --test
  lang_corpus -- --ignored --nocapture` (`XDG_DATA_HOME` diz onde estão os servidores). As cinco
  passam em 12 s. O corpus achou que o servidor de CSS do VS Code não dava os erros sem as
  configurações dele (quebrava no `validProperties`): o CSS, o HTML e o JSON recebem os padrões do
  VS Code.
- 1.3: `tools/code-bench/bench.py` (também o 1.1 do code-01) e `slow_lsp.py` (responde em 500 ms). O
  gcode registra cada passada com `GLOVE_CODE_TRACE=arquivo` (A: o preparo do quadro, P: uma região
  pintada). O servidor lento entra pelo `"lsp": {"go": {"binary": …}}` do settings.json (como no
  Zed), numa pasta de casa só do bench. Na sessão oculta (1280x800, GPU emulada), preparo do
  quadro p50/p99/máx em ms:
  - 1 milhão de linhas: digitar 2,9/3,2/3,6, rolar 2,9/3,0/3,2, 237 MB;
  - 50 MB: digitar 4,0/4,5/5,2, rolar 3,5/4,4/4,5, 189 MB;
  - projeto de 5 mil arquivos: 0,5/0,8/0,9 e 0,7/0,8/0,9, 135 MB;
  - servidor lento: digitar 2,7/4,8/5,1, 135 MB;
  - janela pronta em 0,3 s; 0 quadros parado (sem o cursor piscando).
  O bench achou dois custos no quadro, consertados: o ▶ da margem copiava e lia o texto inteiro a
  cada tecla (p99 de 178 ms no arquivo de 1 milhão de linhas; agora quando a digitação para, e nada
  acima de 4 milhões de caracteres), e o pedido das cores copiava o texto (agora vai o rope).
- 2.2: a documentação do completar fica à direita da lista (mais estreita quando falta espaço);
  o problema mais grave de cada linha escrito no fim dela, à direita, sem cobrir o código
  (`diagnostics.inline.enabled`); os ícones de tipo e a assinatura só dentro da chamada já
  estavam.
- 2.7: os servidores extras (ESLint, Tailwind CSS) seguem o arquivo; a lista do completar junta as
  sugestões de todos (cada item volta ao seu servidor para o resolve e o aceitar) e o Ctrl+. junta
  as correções. No Tailwind, o `-` faz parte da palavra no HTML e no CSS.
