# Glove Code (`gcode`): roteiro

O editor de código e a IDE do Glove OS, exclusivo do Glove: `crates/code` neste repositório. Ele sai em
cada versão do Glove OS como um nome a mais do executável único `glove-apps` (`gcode` e `glove-code`).

**Meta:** substituir o VS Code, o Zed, o Eclipse e o IntelliJ no dia a dia de quem programa em Java
(Spring Boot) com front-end web (Next/React, Angular, Svelte, Vue, CSS). Deve ser leve e rápido como o
resto do Glove, desenhado todo pela GPU.

**Para os agentes:** leia este arquivo e depois só a mudança em andamento. A primeira tarefa sem [x] no
`tasks.md` dela é a próxima. Cada tarefa diz de onde vem a peça (um arquivo do mide, um crate do Glove ou
código novo), para ninguém pesquisar de novo.

## Ordem das mudanças

| # | Mudança | O que entrega | Depende de |
|---|---------|---------------|------------|
| 1 | `code-01-core-editor` | Janela, `gcode` no terminal, componente de código no glove-ui (rope, vários cursores), árvore, abas, paleta, Ir para arquivo, configurações, sessão, terminal integrado, pacote | — |
| 2 | `code-02-vscode-editing` | Edição como no VS Code: Tab Out, fechar pares, Ctrl+D, dobrar, guias, sticky scroll, minimapa, Emmet, formatar ao salvar, .editorconfig… | 1 |
| 3 | `code-03-languages-extensions` | LSP completo, tree-sitter, extensões e temas do Zed, gerenciador de servidores, Problemas, Estrutura | 1 |
| 4 | `code-04-java-ide` | IDE Java: importar Eclipse/Maven/Gradle/IntelliJ, criar projetos (como o Eclipse), Spring Boot, gerar código, refatorar, rodar e testar | 3 |
| 5 | `code-05-claude-agent` | Claude nativo: painel do agente (ACP, como no Zed), revisão das mudanças, assistente na seleção | 3 |
| 6 | `code-06-web-stack` | Criar e rodar projetos Next, React, Angular, Svelte, Vue e os full stack com Spring; scripts do npm; ESLint, Prettier, Tailwind | 3, 4 |
| 7 | `code-07-git` | Controle de versão: alterações, preparar por trecho, commit, ramos, diff, blame, conflitos | 1 |
| 8 | `code-08-ide-completo` | O uso de 24/12: servidores sozinhos, abas, barra lateral, Tab Out, completar com Tab; o resto da 2 e da 3; janela de Configurações; rodar e testar Rust, Go, Python, Node, C | 2, 3, 4 |

Cada mudança termina publicável: o usuário recebe uma versão do Glove OS com o que ela entrega.

**Fora do roteiro por enquanto** (pedido do usuário):
- depurador (DAP, java-debug);
- desenvolvimento remoto (SSH, contêineres);
- edição colaborativa;
- notebooks.

## O que já existe e o que falta

### Do mide-code (github.com/fabioaacarneiro/mide), para trazer

O núcleo (`src/code/`) não depende de interface e tem testes. A interface (`src/bin/mide-code/`) é sobre o
mide-ui, que pinta pela CPU (tiny-skia), e por isso é **refeita** no glove-ui, usando a do mide só como
referência de comportamento.

| Peça do mide | Linhas | Destino |
|--------------|-------:|---------|
| `src/code/lsp.rs`: cliente LSP (completar, diagnósticos, definição, hover, assinatura, renomear, formatar, code actions, símbolos, inlay hints, UTF-8/16) | 996 | `crates/code/src/lsp.rs` (mudança 3) |
| `src/code/syntax.rs` + `colorizer.rs` + `highlight.rs` + `lang.rs`: tree-sitter das gramáticas do Zed, cores numa thread, realce próprio de reserva | 1200 | mudança 3 (`lang`/`highlight` já na 1) |
| `src/code/extensions.rs`, `wasm_ext.rs`, `store.rs`, `themes.rs`, `snippets.rs`: extensões do Zed (WASM), loja, temas, trechos | 1130 | mudança 3 |
| `src/code/settings_json.rs`, `jsonc.rs`, `zed.rs`, `config.rs`: `settings.json` e `keymap.json` no formato do Zed, importar do Zed | 1170 | mudança 1 |
| `src/code/edit.rs`, `panes.rs`, `project.rs`, `search.rs`, `session.rs`: edições de linhas, divisão, Ir para arquivo, busca no projeto, sessão | 700 | mudança 1 |
| `src/code/gitdiff.rs`: Git na margem | 104 | mudança 7 |
| `src/code/icons.rs` + `file_icons_gen.rs`: ícones de arquivos (Material Icon Theme, MIT) | 4590 | mudança 1 |
| `src/bin/mide-code/agent.rs`: Claude Code por `claude -p --output-format stream-json` com pedido de licença | 539 | reserva da mudança 5 |
| `src/bin/mide-code/tools.rs`, `lsp_ui.rs`, `tree.rs`, `store_ui.rs`, `main.rs` | 4700 | só referência (interface refeita) |

### Do Glove, para reaproveitar

- **glove-ui** (`ui/`): janelas, menus, `open_dialog_window`, `text_area` com `TextBuffer`, tema e GPU.
  O `TextBuffer` tem **um cursor só** e o texto numa `String`. O editor de código precisa de um
  componente novo no kit (mudança 1).
- **glove-term** (`crates/term`): o emulador do Terminal, para o terminal integrado.
- **glove-help**: páginas da Ajuda (`app-code.md`, pt e en). **locales/en.po**: traduções.
- **glove-apps**: o executável único; o `gcode` é mais um nome dele.
- **Boas-vindas ▸ extras**: oferece o JDK, o Node e o Claude Code, sem pô-los na ISO.

### O que falta em todo lugar (código novo)

- **Editor**: texto em rope com desfazer por trechos; vários cursores e seleção em coluna; arquivos
  grandes; dobrar; guias de recuo; pares de colchetes coloridos; sticky scroll; minimapa; Tab Out;
  fechar e envolver pares; Emmet; `.editorconfig`; busca com expressão regular.
- **Linha de comando**: `gcode .`, `gcode arquivo:linha:coluna`, `--wait`, `--diff`, `--new-window`
  e abrir na janela que já está aberta.
- **LSP**: referências, símbolos do projeto, semantic tokens, hierarquia de chamadas, e os comandos
  próprios de cada servidor (`workspace/executeCommand`).
- **Java**: tudo o que é próprio dele. A pasta de trabalho do jdtls, abrir o código dos `.jar`,
  importar IntelliJ (`.iml`), criar projetos, Spring Initializr, Spring Tools LS, Lombok, gerar
  código, refatorar, rodar e testar (code lens + JUnit), Maven e Gradle, escolher o JDK.
- **Web**: criar projetos pelos CLIs oficiais, scripts do npm, ESLint, Prettier, Tailwind, Angular,
  Svelte e Vue LS, e abrir o navegador na porta do servidor.
- **Claude**: o cliente ACP (o protocolo do Zed), a revisão das mudanças por trecho, o assistente na
  seleção, as menções (@arquivo, @símbolo, @problemas).
- **Git**: o painel inteiro. O mide só tem a margem.

## O que é "substituir" (critério final do roteiro)

O usuário consegue fazer, **sem abrir outro editor**, o fluxo inteiro abaixo. Cada passo é verificado
na sessão oculta com os projetos de referência da mudança 4 e da 6:

1. Rodar `gcode ~/proj` no terminal, e a janela abre no projeto.
2. Criar um projeto Spring Boot (Initializr) com um front-end Next (ou Angular, Svelte, Vue) ao lado.
3. Escrever um controller com completar, imports automáticos e geração de getters/construtor;
   renomear uma classe em todo o projeto.
4. Rodar a aplicação e os testes JUnit pelo code lens, e o front-end pelo script `dev`.
5. Editar o front-end com completar de TypeScript, CSS e Tailwind, Emmet, e formatar ao salvar.
6. Pedir ao Claude uma mudança, revisar o diff por trecho, aceitar uma parte e recusar outra.
7. Fazer commit de só alguns trechos, trocar de ramo e resolver um conflito.
8. Abrir um projeto Eclipse antigo e um do IntelliJ, e ambos compilam sem erro de classpath.

Metas de leveza (mudança 1, medidas em toda mudança):
- abrir a janela em ≤ 250 ms;
- digitar com o quadro pronto em ≤ 8 ms;
- 0 % de CPU parado;
- ≤ 150 MB de memória sem os servidores de linguagem, e ≤ 1/3 do que o VS Code usa no mesmo projeto.
