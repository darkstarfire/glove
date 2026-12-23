## 1. Medição
- [ ] 1.1 `tests/git_corpus.rs`: cria o repositório de teste (mudanças, conflito, ramos, stash) numa pasta
      temporária e confere cada ação pelo `git` (porcelain, `diff --cached`, `log`).

## 2. Núcleo
- [ ] 2.1 `core/git/`: status (`--porcelain=v2 -z`), diff, aplicar trechos (`git apply --cached`), commit,
      ramos, stash, tags, push/pull/fetch, numa thread, com vigia do `.git/`.
- [ ] 2.2 Margem: do mide `src/code/gitdiff.rs`; o trecho antigo, desfazer e preparar o trecho.

## 3. Interface
- [ ] 3.1 Painel Controle de Versão: listas, preparar/despreparar/descartar, mensagem, commit e amend,
      push/pull/fetch, à frente/atrás na barra.
- [ ] 3.2 Diff lado a lado e junto (`code_view`), preparar por trecho e por linha.
- [ ] 3.3 Ramos pela barra de status, stash e tags.
- [ ] 3.4 Conflitos: marcadores com as três escolhas, lista, terminar o merge e o rebase.
- [ ] 3.5 Histórico do arquivo e da linha, blame na linha e na margem, abrir um commit.
- [ ] 3.6 "Mensagem pelo Claude" (mudança 5).

## 4. Fim
- [ ] 4.1 Corpus Git, `code-bench` no repositório grande, Ajuda "Git no Glove Code" (pt e en),
      traduções, versão do Glove OS.
