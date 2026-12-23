## 1. Medição
- [ ] 1.1 Servidor LSP falso para os testes (`tests/fake_lsp.rs`), que responde por um roteiro.
- [ ] 1.2 Corpus de linguagens (`tests/corpus/<linguagem>/`, com marcas de posição) e o teste de
      integração com os servidores reais (pulado sem o servidor).
- [ ] 1.3 Passo no `code-bench`: digitar com um servidor lento falso (resposta de 500 ms) e medir o
      quadro.

## 2. LSP
- [ ] 2.1 Do mide `src/code/lsp.rs`: o cliente, os tipos e os testes. Trocar o envio do texto inteiro
      pelo incremental (`TextDocumentSyncKind::Incremental`), a partir das edições do rope.
- [ ] 2.2 Do mide `bin/mide-code/lsp_ui.rs` (só a referência de comportamento): a lista do completar com
      os ícones de tipo (`icons.rs`), o painel da documentação sempre à direita, a assinatura só dentro da
      chamada, os diagnósticos alinhados à direita (as correções da revisão do mide de 03/11/2026, em
      `docs/code-revisao-2026-11-03.md` do mide).
- [ ] 2.3 Referências, implementação, definição de tipo e o painel Referências.
- [ ] 2.4 Símbolos do projeto (Ctrl+T), semantic tokens, folding e selection ranges (alimentam a
      mudança 2).
- [ ] 2.5 Hierarquia de chamadas e de tipos.
- [ ] 2.6 Code lens (no `code_view`: uma linha fina acima da declaração, clicável).
- [ ] 2.7 `workspace/executeCommand`, `applyEdit`, `didChangeWatchedFiles`, `configuration`, vários
      servidores por arquivo e a mesclagem dos completares.

## 3. Tree-sitter
- [ ] 3.1 Do mide `src/code/syntax.rs` e `colorizer.rs`: as gramáticas WASM das extensões e as cores
      numa thread, com o `shift_spans` para não piscar.
- [ ] 3.2 Dobrar, expandir a seleção e recuo pelas consultas (`folds.scm`, `indents.scm`,
      `brackets.scm`).
- [ ] 3.3 Testes de instantâneo das cores.

## 4. Extensões do Zed
- [ ] 4.1 Do mide `src/code/extensions.rs`, `themes.rs`, `snippets.rs`: ler as extensões em
      `~/.local/share/glove/code/extensions/` e, só para leitura, as do Zed.
- [ ] 4.2 Do mide `src/code/wasm_ext.rs` (o host da interface `zed:extension`, com o WIT em
      `data/zed-extension-api/` do mide): servidores das extensões, `initialization_options` e
      configurações.
- [ ] 4.3 Do mide `src/code/store.rs` + `bin/mide-code/store_ui.rs` (referência): a loja em janela
      própria.
- [ ] 4.4 Temas do Zed aplicados ao editor; o tema do Glove (claro e escuro) como padrão.

## 5. Servidores
- [ ] 5.1 Tabela dos servidores conhecidos (do mide `config.rs` `default_servers`, mais `eslint`,
      `tailwindcss-language-server`, `emmet-language-server`, `@angular/language-server`,
      `svelte-language-server`, `@vue/language-server`, `lemminx`): como achar, como instalar e a
      versão.
- [ ] 5.2 Instalar para a pasta do usuário (npm com prefixo próprio, ou o lançamento do GitHub com a
      soma conferida); atualizar; remover.
- [ ] 5.3 A faixa "Instalar o servidor de X", o painel de estado dos servidores e o registro de cada um.

## 6. Painéis
- [ ] 6.1 Problemas (Ctrl+Shift+M), Estrutura e o estado na barra de status.

## 7. Fim
- [ ] 7.1 Corpus, testes, `code-bench`, as três extensões reais, Ajuda, traduções, versão do Glove OS.
