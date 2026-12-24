## A. O que o usuário apontou (24/12/2026)
- [x] A.1 Instalar o servidor sozinho ao abrir um arquivo da linguagem (`auto_install_language_servers`),
      em segundo plano, e ligar ao terminar; sem o Node, avisar uma vez.
- [x] A.2 Abas do editor planas, como as do IntelliJ e do Eclipse (linha de destaque, traço suave,
      × na ativa e ao passar o mouse), no tema claro e no escuro.
- [x] A.3 A barra lateral com abas (ARQUIVOS, BUSCAR, JAVA); Ctrl+Shift+E, F e J; Esc sem busca volta
      para Arquivos e para o editor.
- [x] A.4 As janelinhas fecham ao clicar fora (linguagem, fim de linha, codificação, paleta, Ir para
      arquivo, menu de contexto, completar, documentação).
- [x] A.5 Tab e Shift+Tab andam na lista do completar (`completion_tab`).
- [x] A.6 Pares automáticos e Tab Out (mudança 2: 2.1 e 2.2).
- [x] A.7 Arquivo ▸ Fechar Projeto (salva a sessão, desliga os servidores do projeto e volta à janela
      vazia) e Arquivo ▸ Abrir Recente com os projetos de antes.
- [x] A.8 Várias janelas: Arquivo ▸ Nova Janela (Ctrl+Shift+N), `gcode -n pasta`, e abrir uma pasta
      que não está em nenhuma janela abre uma janela nova (a mesma pasta volta para a janela dela).
- [x] A.9 Vários projetos na mesma janela, como no Eclipse: Arquivo ▸ Adicionar Pasta ao Projeto…,
      cada pasta é uma raiz da árvore (com o seu servidor, o seu painel Java e a sessão), e o menu de
      contexto da raiz: Nova Classe/Arquivo/Pasta, Executar, Testar, Abrir no Terminal, Mostrar nos
      Arquivos, Copiar o Caminho, Atualizar, Recolher Tudo, Mover para Outra Janela (tira desta e abre
      uma janela nova com ele) e Fechar Projeto (remover desta janela).

## B. Edição (o resto da mudança 2)
- [x] B.1 As tarefas abertas de `code-02-vscode-editing/tasks.md`, na ordem.

## C. Linguagens e extensões (o resto da mudança 3)
- [x] C.1 As tarefas abertas de `code-03-languages-extensions/tasks.md`, na ordem.

## D. Configurações
- [x] D.1 A janela Configurações (Ctrl+,) com categorias e busca, gerada da tabela das opções.
- [x] D.2 As opções por linguagem (`languages` no `settings.json`).
- [x] D.3 Os atalhos numa tabela editável (`keymap.json`).
- [x] D.4 Importar as configurações do Zed e do VS Code (com as opções por linguagem e os atalhos; 0.15.228).

## E. Outras linguagens
- [x] E.1 Executar e Testar para Rust, Go, Python, Node, C/C++ e os arquivos soltos.
- [x] E.2 As tarefas do `.zed/tasks.json` e do `.vscode/tasks.json`.
- [x] E.3 O painel do projeto genérico (scripts do npm, alvos do cargo e do make).
- [x] E.4 O ▶ na margem para as outras linguagens.

## F. Fim
- [x] F.1 Os critérios do proposal, Ajuda (pt e en), traduções, versão do Glove OS.

## Feito (etapa A)
- A.1: `auto_install_language_servers` (padrão ligado): o servidor que falta instala sozinho ao abrir um
  arquivo da linguagem, um de cada vez (fila), e liga ao terminar. Conferido com o Pyright num `.py`.
- A.2: `app/tabbar.rs`: abas planas com a linha de destaque na cor do sistema, traço suave entre elas,
  × na ativa e ao passar o mouse, ● de modificado, botão do meio fecha, roda rola com muitas abas,
  duplo clique no vazio abre um arquivo novo, o caminho ao parar o mouse.
- A.3: as vistas da barra lateral como abas; Ctrl+Shift+E, F e J; Esc no campo da busca devolve o foco
  ao editor e, sem busca, volta para Arquivos (`Ui::focus_token` no glove-ui).
- A.4: a paleta (linguagem, Ir para arquivo, comandos) fecha com um clique fora, que vale onde caiu; o
  completar, a documentação, a assinatura e as correções fecham com um clique no texto.
- A.5: `completion_tab` (`next` ou `accept`).
- A.6: no glove-ui (`CodeDoc::type_char`, `tab_out`): pares por linguagem (`use_autoclose`), envolver a
  seleção, digitar por cima do fechamento, Backspace no par vazio, Tab Out (`tab_out`); testes.
- A.7: Arquivo ▸ Fechar Projeto e Abrir Recente (Ctrl+R; também na janela vazia).
- A.8: cada janela com o seu socket (`glove-code-<pid>.sock`): `gcode pasta` vai para a janela do
  projeto e a traz para a frente (FRENTE para o Glove); pasta de ninguém ou `gcode` sozinho com
  projeto em todas abrem uma janela nova; Arquivo ▸ Nova Janela (Ctrl+Shift+N); `gcode -a pasta`.
- A.9: vários projetos na árvore (uma linha por projeto, a atual marcada); o menu do projeto;
  Mover para Outra Janela; Ir para arquivo em todos; a sessão guarda os projetos.

## Feito (etapas E e F)
- E (0.15.229): `core/runner.rs` (os comandos de Executar e Testar e o ▶ por linguagem), `core/tasks.rs`
  (tasks.json do Zed e do VS Code, npm, cargo, make), a paleta de tarefas e a aba PROJETO.
- F (0.15.230): os critérios conferidos na sessão oculta: o `.ts` sem servidor (o TypeScript 7 nativo,
  `tsc --lsp`, e os diagnósticos pedidos, `textDocument/diagnostic`, juntos com os enviados); o tema claro
  e o escuro (o terminal embutido com as cores do editor); três extensões reais pela loja (php com o
  servidor em WASM, catppuccin, material-icon-theme, com os temas de ícones na árvore); Rust, Go, Python,
  Node e C rodando e testando; a auditoria de CPU: 0 pixels pintados na CPU, quadro médio de 2,2 ms.
