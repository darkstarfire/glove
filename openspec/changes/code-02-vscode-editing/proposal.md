## Why

Quem vem do VS Code tem as mãos acostumadas a uma série de comportamentos de edição: o Tab Out, fechar
os pares sozinho, o Ctrl+D, dobrar blocos e o Emmet. Sem eles, o editor parece "quebrado", mesmo com o
resto certo. O usuário pediu esses recursos explicitamente (Tab Out "e etc."). Esta mudança põe no
gcode a edição do VS Code, com os mesmos atalhos.

## What Changes

**Pares e Tab Out**
- Fechar `()`, `[]`, `{}`, aspas e crases ao abrir, e pular o fechamento quando ele é digitado.
- Apagar o par vazio com um Backspace.
- Envolver a seleção ao digitar um par.
- **Tab Out:** com o cursor antes de `) ] } " ' \`` ou `>`, Tab pula para depois dele. Funciona
  também dentro de trechos (snippets) e com vários cursores. Fora desses casos, Tab recua normalmente.
  Liga e desliga em `"tab_out": true`.
- Fechar e renomear as tags de HTML, JSX e Vue juntas (a de abrir e a de fechar).

**Seleção e cursores**
- Ctrl+D: a próxima ocorrência. Ctrl+Shift+L: todas. Ctrl+K Ctrl+D: pular uma.
- Ctrl+U: desfazer o último cursor.
- Expandir e encolher a seleção (Shift+Alt+→/←).
- Ctrl+L: selecionar a linha. Ctrl+Shift+K: apagar a linha.
- Alt+↑/↓: mover linhas. Shift+Alt+↑/↓: copiar linhas.
- Ctrl+Enter e Ctrl+Shift+Enter: linha nova abaixo ou acima.
- Recuo automático e manter o recuo ao colar.

**Ver o código**
- Dobrar blocos (Ctrl+Shift+[ / ], e na margem), por recuo agora e pelo LSP e tree-sitter na mudança 3.
- Guias de recuo e pares de colchetes coloridos.
- Destacar o par do colchete e as outras ocorrências da palavra.
- Sticky scroll: o cabeçalho do bloco atual fica preso no alto.
- Minimapa.
- Quebra de linha (Alt+Z).
- Espaços em branco visíveis e réguas.
- Modo Zen e tela cheia.
- Breadcrumbs (o caminho e, com LSP, o símbolo).

**Escrever mais rápido**
- Trechos (snippets) no formato do VS Code e do Zed, com `$1`, `${2:padrão}`, escolhas e variáveis
  (vem do mide).
- **Emmet** em HTML, JSX, TSX, Vue, Svelte, Angular, CSS e SCSS, expandido por Tab, por um motor
  próprio do núcleo.
- Comentar linha (Ctrl+/) e bloco (Shift+Alt+A).
- Maiúsculas e minúsculas, ordenar linhas, juntar linhas e tirar os espaços no fim.

**Arquivo**
- Formatar o documento e a seleção (Shift+Alt+F): pelo LSP na mudança 3; aqui o mecanismo e o
  "formatar ao salvar" e ao colar.
- `.editorconfig` (recuo, tamanho, fim de linha, espaço final, linha final).
- Detectar o recuo do arquivo.
- Salvar automático ao trocar de foco ou após um tempo.

**Navegação**
- Voltar e avançar pelas posições (Alt+← / Alt+→).
- Ir para o par do colchete (Ctrl+Shift+\\).
- Marcadores (bookmarks).

## Fora do escopo

- O modo Vim. Fica para depois, como opção.
- A formatação de cada linguagem: esta mudança só faz o mecanismo; os formatadores vêm com os
  servidores na mudança 3 (Prettier e o formatador do Java, nas mudanças 6 e 4).

## Pronto quando

- Cada item acima tem um teste no núcleo (sem janela). O **corpus de comportamento** é a tabela
  `tests/vscode_behaviour.rs`: texto inicial, cursores, teclas, texto e cursores esperados. Os casos
  foram escritos a partir do comportamento documentado do VS Code (resources.md), e todos passam.
- Tab Out: os 12 casos da tabela (pares, aspas, tags, dentro de trecho, vários cursores, Tab normal
  sem par) passam.
- Emmet: as 40 abreviações da tabela (`ul>li*3`, `div.a#b`, `a[href]`, `p{texto}`, `.x>.y^.z`,
  `m10-20` no CSS…) dão o mesmo texto do Emmet de referência.
- Sticky scroll, minimapa e guias mantêm as metas de leveza da mudança 1 (mesmo `code-bench`).

## Impact

- `ui/crates/ui/src/code/`: dobrar, guias, sticky scroll, minimapa e os pares coloridos no `code_view`.
- `crates/code/src/core/`: os comandos de edição, o Emmet, o `.editorconfig` e os trechos.
- Ajuda `app-code.md` (atalhos) e traduções.
