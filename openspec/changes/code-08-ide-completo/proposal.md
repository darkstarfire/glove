## Why

O uso real do Glove Code (24/12/2026) mostrou que ele parece uma IDE só de Java:
- o servidor da linguagem precisa de um clique para instalar;
- as abas têm um contorno preto duro, que não parece parte da IDE;
- ARQUIVOS, BUSCAR e JAVA na barra lateral não parecem abas;
- não há Tab Out nem pares automáticos;
- Tab e Shift+Tab não andam na lista do completar;
- Esc na busca vazia não volta para os arquivos e para o editor;
- as janelinhas (a escolha da linguagem) não fecham ao clicar no editor;
- faltam as extensões do Zed (o mide tinha);
- as configurações são poucas, e para outras linguagens quase nada funciona além de colorir.

Esta mudança junta numa bateria só o que falta para o gcode servir a qualquer projeto: as correções
apontadas, o resto da mudança 2 (edição como no VS Code), o resto da mudança 3 (tree-sitter, extensões
e temas do Zed, servidores), uma janela de Configurações completa e o rodar e testar das outras
linguagens.

## What Changes

**Etapa A, o que o usuário apontou:**
1. **Servidores sozinhos.** Abriu um arquivo de uma linguagem com servidor conhecido e ele não está
   instalado: o gcode instala sozinho, em segundo plano, sem senha (`"auto_install_language_servers":
   true`, como o Zed), e liga ao terminar. Sem o Node para um servidor de npm, avisa uma vez só.
2. **Abas do editor como as do IntelliJ e do Eclipse:** planas, sem contorno preto. A ativa tem o
   fundo do editor e uma linha de destaque na cor do sistema; as outras, o fundo da faixa, separadas
   por um traço suave; o × aparece na ativa e ao passar o mouse; o ● de modificado.
3. **A barra lateral com abas de verdade:** ARQUIVOS, BUSCAR e JAVA (e as que vierem) desenhadas como
   abas, com a linha de destaque. Atalhos Ctrl+Shift+E, Ctrl+Shift+F e Ctrl+Shift+J. Esc numa vista,
   sem busca, volta para Arquivos e devolve o foco ao editor.
4. **Janelinhas fecham ao clicar fora:** a escolha da linguagem, do fim de linha, da codificação, a
   paleta, o Ir para arquivo, o menu de contexto, a lista do completar e a documentação.
5. **Lista do completar:** Tab desce e Shift+Tab sobe (`"completion_tab": "next"`, ou `"accept"` como
   o VS Code); Enter aceita.
6. **Tab Out e pares automáticos** (tarefas 2.1 e 2.2 da mudança 2).
7. **Fechar Projeto** no menu Arquivo, e Abrir Recente com os projetos de antes.
8. **Várias janelas** do gcode, cada uma com os seus projetos (hoje só abre uma).
9. **Vários projetos numa janela**, como no Eclipse, com o menu de contexto do projeto e "Mover para
   Outra Janela".

**Etapa B, o resto da mudança 2** (`code-02-vscode-editing/tasks.md`): seleção de ocorrências, linhas,
recuo, dobrar, guias, pares coloridos, sticky scroll, minimapa, quebra de linha, breadcrumbs, trechos,
Emmet, `.editorconfig`, voltar e avançar.

**Etapa C, o resto da mudança 3** (`code-03-languages-extensions/tasks.md`): o tree-sitter com as
gramáticas do Zed, as extensões do Zed (linguagens, temas, ícones, trechos e os servidores em WASM), a
loja em janela própria, os temas aplicados ao editor, mais servidores (ESLint, Tailwind, Emmet,
Angular, Svelte, Vue), atualizar e remover, o painel de estado dos servidores.

**Etapa D, as Configurações:**
- uma janela Configurações (Ctrl+,) com as categorias à esquerda e a busca, para todas as opções, sem
  precisar abrir o `settings.json`;
- as opções por linguagem (`"languages": {"Python": {"tab_size": 4}}`, como o Zed);
- os atalhos (`keymap.json`) numa tabela que se edita apertando a tecla;
- importar do Zed e do VS Code.

**Etapa E, as outras linguagens:**
- Executar (F5) e Testar para Rust (cargo), Go, Python, Node (os scripts do `package.json`), C e C++
  (make, cmake) e os arquivos soltos de qualquer linguagem com intérprete;
- as tarefas (`.zed/tasks.json` e `.vscode/tasks.json`) no menu Executar;
- o painel do projeto genérico (como o JAVA): os scripts do npm, os alvos do cargo e do make;
- o ▶ na margem para `fn main`, `#[test]`, `func Test…`, `def test_…` e `if __name__`.

## Fora do escopo

- O depurador (DAP), o desenvolvimento remoto, a edição colaborativa e os notebooks (como no roteiro).
- O agente Claude (mudança 5), a web completa (mudança 6) e o Git (mudança 7).

## Pronto quando

- Abrir um `.py`, um `.ts` e um `.rs` sem servidor instala sozinho e o completar funciona, sem clique.
- As abas, a barra lateral e as janelinhas conferidas na sessão oculta com o tema claro e o escuro.
- A tabela de casos de edição (mudança 2, 1.1) passa, com Tab Out e pares.
- Três extensões reais do Zed instaladas pela loja: uma linguagem com servidor em WASM, um tema e um
  tema de ícones.
- Cada opção do `settings.json` aparece na janela Configurações, e mudar lá muda o arquivo.
- Um projeto Rust, um Go, um Python e um Node rodam e testam pelo gcode, com o ▶ na margem.
- Leveza: o quadro ≤ 8 ms digitando e 0% de CPU parado, com tree-sitter e extensões.
