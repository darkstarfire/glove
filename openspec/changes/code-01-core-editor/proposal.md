## Why

O Glove OS não tem um editor de código: quem programa instala o VS Code ou o Zed, que são pesados
(Electron) ou fora do visual e das regras do Glove. O mide-code mostrou que dá para ter um editor próprio,
mas a interface dele pinta pela CPU. Esta mudança monta a base do **Glove Code** (`gcode`), sobre a qual
as outras mudanças do roteiro (openspec/ROADMAP-GLOVE-CODE.md) põem a edição do VS Code, as linguagens,
o Java, o Claude, a web e o Git.

## What Changes

1. **Componente de código no glove-ui** (`ui/crates/ui`, novo `code_view`): o texto num rope, com
   desfazer por trechos. Tem vários cursores, seleção, números de linha, linha atual, decorações
   (cores, sublinhados, texto no fim da linha), linhas longas e arquivos grandes sem engasgar, e
   rolagem suave. É todo desenhado pela GPU, com só as linhas visíveis preparadas a cada quadro.
2. **O app `crates/code`** (Glove Code), com:
   - a árvore de arquivos à esquerda (criar, renomear, apagar para a Lixeira, mostrar no Arquivos);
   - abas, divisão em painéis e Ir para arquivo (Ctrl+P);
   - a paleta de comandos (Ctrl+Shift+P), Ir para linha e buscar e substituir no arquivo e no
     projeto (Ctrl+Shift+F);
   - a barra de status e o terminal integrado (Ctrl+`), com o glove-term;
   - as Preferências em janela própria, `settings.json` e `keymap.json` no formato do Zed e do
     VS Code, com importação do Zed e do VS Code;
   - a sessão: reabre o projeto e as abas.
3. **`gcode` no terminal**, como o `code` e o `zed`:
   - `gcode .`, `gcode pasta`, `gcode arquivo:linha:coluna`;
   - `gcode -n` (janela nova), `gcode -w` (espera fechar, para `git commit`);
   - `gcode -d a b` (comparar), `gcode -` (lê a entrada).
   - Com o gcode já aberto, o pedido vai à janela existente por um socket em `$XDG_RUNTIME_DIR`.
4. **Pacote:** `gcode` e `glove-code` como nomes do `glove-apps`, o `.desktop` com os tipos de arquivo
   de código, o ícone, a Ajuda (`app-code.md`, pt e en) e as traduções.

## Fora do escopo

Esta mudança não tem LSP, tree-sitter, extensões, Java, Claude, Git nem as edições próprias do VS Code:
isso vem nas mudanças 2 a 7. O realce desta mudança é o próprio do mide (`highlight.rs`), sem
tree-sitter.

## Pronto quando

- `cargo test -p glove-code` e os testes do componente no glove-ui passam.
- Na sessão oculta: `gcode pasta` abre a janela na pasta, e um segundo `gcode arquivo:10:5` abre a aba
  na janela que já existe, com o cursor na linha 10, coluna 5.
- Metas medidas pelo `tools/code-bench` (tarefa 1.1):
  - a janela pronta em ≤ 250 ms com o cache quente;
  - digitar num arquivo de 1 milhão de linhas com o preparo do quadro na CPU ≤ 8 ms (p99) a 2560x1440;
  - abrir um arquivo de 50 MB em ≤ 1 s;
  - em 60 s parado, só os quadros do piscar do cursor (0 com o piscar desligado);
  - memória ≤ 150 MB com 20 abas de um projeto de 5 mil arquivos;
  - o `tools/cpu-audit` sem pintura pela CPU.

## Impact

- glove-ui: `code_view` (novo), rope (`ropey`), versão do kit.
- Novo `crates/code` (glove-code), adicionado ao workspace e ao `glove-apps`.
- `crates/term`: expor o emulador como biblioteca, se faltar.
- Ajuda e `locales/en.po`.
