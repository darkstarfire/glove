## Why

O que faz um editor virar IDE é a inteligência de cada linguagem: completar, erros, ir para a definição,
renomear e refatorar. Hoje isso vem pelo LSP, e as cores pelo tree-sitter. O usuário também quer as
extensões do Zed. O mide já tem um cliente LSP completo, o tree-sitter com as gramáticas do Zed e a
execução das extensões do Zed em WebAssembly. Esta mudança traz isso para o gcode, completa o que
falta e cuida de instalar os servidores.

## What Changes

1. **Cliente LSP** (do mide `lsp.rs`). Já faz:
   - completar com documentação e auto-import;
   - diagnósticos, hover, assinatura e definição;
   - renomear, formatar, code actions (Ctrl+.), símbolos do arquivo e inlay hints.

   Acrescenta:
   - referências (Shift+F12) com painel, implementação e definição de tipo;
   - símbolos do projeto (Ctrl+T);
   - semantic tokens (cores pelo servidor), folding ranges, selection ranges;
   - hierarquia de chamadas e de tipos;
   - code lens (a base do "Rodar | Testar" do Java, na mudança 4);
   - `workspace/executeCommand` e `workspace/applyEdit`, para os comandos próprios dos servidores;
   - `workspace/didChangeWatchedFiles`, configurações por servidor e vários servidores por arquivo
     (exemplo: TypeScript + ESLint + Tailwind);
   - envio incremental das mudanças, em vez do texto inteiro a cada tecla.
2. **Tree-sitter** (do mide `syntax.rs` + `colorizer.rs`): cores, dobrar, expandir a seleção e
   recuo pelas gramáticas e consultas das extensões do Zed, numa thread. O realce próprio fica como
   reserva.
3. **Extensões do Zed** (do mide `extensions.rs`, `wasm_ext.rs`, `store.rs`, `themes.rs`):
   - a loja (Ctrl+Shift+X) com o registro do Zed: instalar, atualizar e remover;
   - as linguagens, os temas, os ícones e os trechos das extensões;
   - as extensões em WASM, que dizem o servidor e o baixam;
   - a lista do que a interface de extensões do gcode suporta, com a versão.
4. **Gerenciador de servidores.** Ao abrir um arquivo sem servidor, uma faixa discreta oferece
   instalar. A instalação vai para `~/.local/share/glove/code/servers/`, sem sudo: pelo npm, pelo
   lançamento no GitHub ou pela extensão do Zed. Ele também atualiza, mostra o estado de cada
   servidor (iniciando, pronto, erro, memória) e o registro.
5. **Painéis:** Problemas (Ctrl+Shift+M), Estrutura (outline) e Referências. Na barra de status, o
   estado dos servidores.

## Fora do escopo

- Coisas próprias do Java (mudança 4) e da web (mudança 6). Aqui fica o que serve a toda linguagem.
- O depurador (DAP).

## Pronto quando

- **Corpus de linguagens:** um projeto pequeno por linguagem em `crates/code/tests/corpus/`, com
  Rust, TypeScript, Python, Go, C, JSON, YAML, HTML e CSS. Para cada um, o teste de integração liga o
  servidor real e confere:
  - completar num ponto marcado;
  - um diagnóstico esperado;
  - ir para a definição;
  - renomear em dois arquivos;
  - formatar.

  O teste é pulado quando o servidor não está instalado; na CI, os servidores são instalados antes.
- Testes do cliente com um servidor falso (pedidos, respostas e as conversões UTF-8/UTF-16), sem
  servidor real.
- Tree-sitter: as cores de um arquivo de cada linguagem batem com as capturas da consulta (teste de
  instantâneo).
- Leveza: digitar com o servidor respondendo mantém o preparo do quadro ≤ 8 ms (p99). A resposta do
  LSP nunca segura o quadro, porque chega numa thread e entra no próximo.
- Extensões: instalar pela loja e usar três extensões reais do Zed (uma linguagem com servidor em
  WASM, um tema e um tema de ícones).

## Impact

- `crates/code/src/core/lsp/`, `syntax/`, `extensions/` e `servers/`; dependências do tree-sitter e
  do `wasmtime` (as mesmas versões do mide).
- `code_view`: semantic tokens, inlay hints, code lens e as faixas de dobrar.
- Ajuda e traduções.
