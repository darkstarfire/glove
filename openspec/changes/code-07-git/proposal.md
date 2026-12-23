## Why

O controle de versão é parte do dia a dia em qualquer IDE. Quem usa o VS Code ou o IntelliJ faz commit,
prepara trechos, troca de ramo e resolve conflitos sem abrir o terminal. O mide só tem as marcas na margem.
Sem isso, o gcode não substitui os outros.

## What Changes

1. **Na margem:** as linhas novas, mudadas e apagadas (do mide `gitdiff.rs`). Um clique na marca
   mostra o trecho antigo, com "Desfazer o trecho" e "Preparar o trecho".
2. **Painel Controle de Versão** (Ctrl+Shift+G):
   - os arquivos preparados e os não preparados, com preparar e despreparar o arquivo e descartar;
   - a mensagem e o commit (com "Corrigir o último", o amend);
   - push, pull e fetch, com o número de commits à frente e atrás na barra de status.
3. **Diff:** lado a lado ou junto, com o `code_view` e as cores da linguagem. Preparar e despreparar
   **por trecho e por linha** no próprio diff.
4. **Ramos:** criar, trocar (pela barra de status, como no VS Code), juntar e apagar; stash (guardar
   e aplicar); tags.
5. **Conflitos:** os marcadores com "Aceitar o atual / o que chega / os dois"; a lista dos arquivos
   em conflito; terminar o merge ou o rebase.
6. **Histórico e autoria:**
   - o histórico do arquivo e da linha;
   - o blame na linha atual, discreto no fim da linha, e o blame do arquivo na margem;
   - abrir um commit e ver o diff dele.
7. **`gcode` como ferramenta do Git:** `gcode -w` como editor da mensagem, e `gcode -d` como difftool
   (da mudança 1).
8. **Mensagem de commit pelo Claude:** um botão no painel pede ao Claude a mensagem a partir do diff
   preparado, pela mudança 5.

## Fora do escopo

- GitHub e GitLab (pull requests, issues). O Claude Code e o `gh` cobrem isso pelo terminal por enquanto.
- O rebase interativo com interface própria.

## Pronto quando

- **Corpus Git:** um repositório de teste gerado pelo próprio teste, com arquivos mudados, um conflito,
  ramos e stash. Para cada ação do painel, o teste confere o resultado com o próprio `git`
  (`git status --porcelain`, `git diff --cached`, `git log`). Preparar só um trecho dá o mesmo
  `git diff --cached` do `git add -p` com o mesmo trecho.
- Resolver o conflito pelo painel e terminar o merge deixa `git status` limpo e o arquivo com o texto
  esperado.
- Leveza: o painel e a margem num repositório de 50 mil arquivos (o corpus da mudança 1 com
  `git init`) não seguram o quadro. O Git roda numa thread, e a margem só recalcula o arquivo aberto
  ao mudar.

## Impact

- `crates/code/src/core/git/`, pelo `git` da linha de comando com `--porcelain=v2`, sem biblioteca
  nova. É simples, e é o mesmo Git do usuário, com a configuração e as credenciais dele.
- O diff no lugar e lado a lado no `code_view` (compartilhado com a mudança 5).
- Ajuda "Git no Glove Code" (pt e en). Traduções.
