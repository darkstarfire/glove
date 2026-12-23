## ADDED Requirements

### Requirement: Tab Out
Com o cursor logo antes de um fechamento (`)`, `]`, `}`, aspas, crase ou `>`), Tab SHALL pular para depois
dele em vez de recuar. Isso SHALL funcionar com vários cursores e SHALL desligar com `"tab_out": false`.

#### Scenario: Sair dos parênteses
- **WHEN** o texto é `foo(bar|)` e o usuário aperta Tab
- **THEN** o cursor vai para `foo(bar)|` e nada é inserido

#### Scenario: Tab normal
- **WHEN** o cursor está no começo de uma linha sem par à frente e o usuário aperta Tab
- **THEN** a linha recua, como sempre

#### Scenario: Dentro de um trecho
- **WHEN** um trecho está com campos a preencher
- **THEN** Tab vai para o próximo campo, e o Tab Out só vale depois do último

### Requirement: Pares automáticos
Ao digitar um caractere que abre um par, o editor SHALL inserir o fechamento. Ao digitar o fechamento que
já está à frente, SHALL pular por ele. Com uma seleção, SHALL envolvê-la.

#### Scenario: Envolver com aspas
- **WHEN** `nome` está selecionado e o usuário digita `"`
- **THEN** o texto vira `"nome"`, com `nome` ainda selecionado

### Requirement: Seleção de ocorrências
Ctrl+D SHALL acrescentar um cursor na próxima ocorrência da seleção, e Ctrl+Shift+L SHALL pôr um em todas.

#### Scenario: Renomear à mão em três lugares
- **WHEN** o usuário seleciona `user`, aperta Ctrl+D duas vezes e digita `cliente`
- **THEN** as três primeiras ocorrências viram `cliente`

### Requirement: Emmet
Nos arquivos HTML, JSX, TSX, Vue, Svelte, Angular, CSS e SCSS, Tab depois de uma abreviação do Emmet SHALL
expandi-la.

#### Scenario: Lista
- **WHEN** o usuário digita `ul>li.item*3` num HTML e aperta Tab
- **THEN** aparece um `<ul>` com três `<li class="item"></li>` recuados, e o cursor fica no primeiro

### Requirement: Ver o código
O editor SHALL dobrar blocos e SHALL ter guias de recuo, pares coloridos, sticky scroll, minimapa e
breadcrumbs, cada um com opção para desligar, e todos SHALL manter as metas de leveza da mudança 1.

#### Scenario: Sticky scroll
- **WHEN** o usuário rola para o meio de um método longo
- **THEN** a assinatura da classe e a do método ficam presas no alto do editor

### Requirement: EditorConfig
O editor SHALL obedecer ao `.editorconfig` do projeto: recuo, tamanho, fim de linha, espaço no fim e
linha final.

#### Scenario: Projeto com tabs
- **WHEN** o `.editorconfig` diz `indent_style = tab` e o usuário aperta Enter dentro de um bloco
- **THEN** a linha nova recua com tabulação

### Requirement: Comportamento conferido
Os comandos de edição SHALL passar a tabela `tests/vscode_behaviour.rs`, escrita a partir do
comportamento documentado do VS Code, e a tabela do Emmet.

#### Scenario: Tabela inteira
- **WHEN** roda `cargo test -p glove-code vscode_behaviour`
- **THEN** todos os casos passam
