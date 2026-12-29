# Glove Code

O Glove Code é o editor de código do Glove, feito para programar: uma pasta de projeto com a árvore de arquivos, abas, cores para as linguagens, vários cursores, busca no arquivo e no projeto, paleta de comandos e terminal na própria janela. Os atalhos são os do VS Code, e as configurações e os atalhos usam os arquivos do Zed.

## Abrir

- Clique em Glove Code em Todos os Apps, ou procure por “Glove Code” na Busca.
- Pelo terminal, como o code do VS Code: gcode abre a janela; gcode . abre a pasta em que você está; gcode pasta arquivo abre a pasta como projeto e o arquivo numa aba.
- gcode arquivo:42 abre o arquivo na linha 42; gcode arquivo:42:7 na linha 42, coluna 7.
- Com um Glove Code já aberto, o comando manda o pedido para a janela do projeto (e a traz para a frente) e termina na hora. Uma pasta que não está em nenhuma janela abre noutra; -a (--add) põe a pasta como mais um projeto da janela aberta; -r (--reuse-window) usa a janela aberta assim mesmo, e -n (--new-window) abre sempre outra.

## Janelas e projetos

- Arquivo ▸ Nova Janela (Ctrl+Shift+N) abre outra janela do Glove Code, vazia; no Dock, Abrir Outra Instância (ou Ctrl+clique no ícone) faz o mesmo. Cada janela tem os seus projetos, as suas abas e os seus servidores.
- Uma janela pode ter vários projetos, como no Eclipse: Arquivo ▸ Adicionar Pasta ao Projeto… acrescenta mais um. A árvore mostra uma linha por projeto (em negrito), que abre e fecha; o projeto do arquivo ativo é o atual (a marca colorida), o do painel Java, do Executar e da busca. Ctrl+P acha os arquivos de todos.
- O botão direito num projeto (ou no nome dele no alto, com um só) traz Novo Arquivo, Nova Pasta, Nova Tela, Novo Arquivo Java, Executar, Testar, Abrir no Terminal, Mostrar no Arquivos, Copiar o Caminho, Atualizar, Recolher Tudo, Adicionar Pasta ao Projeto, Mover para Outra Janela (tira o projeto desta janela e abre outra só com ele e os arquivos dele) e Fechar Projeto.
- Arquivo ▸ Fechar Projeto tira o projeto atual da janela (salva os arquivos dele e desliga os servidores dele). Arquivo ▸ Abrir Recente… (Ctrl+R) lista os projetos de antes; a janela sem projeto mostra os recentes na barra lateral. Abrir Pasta… numa janela que já tem projeto abre a pasta noutra janela.
- gcode -w arquivo espera a aba do arquivo fechar para terminar (para o git commit: git config --global core.editor "gcode -w").
- gcode -d a b abre os dois arquivos; echo texto … seguido de gcode - abre a entrada padrão numa aba.
- gcode --help mostra todas as opções; gcode --version, a versão.
- Os arquivos de código (Java, JavaScript, TypeScript, CSS, HTML, JSON, XML, YAML, Python, Rust e outros) passam a abrir no Glove Code com um clique duplo no Arquivos, menos os tipos para os quais você já escolheu outro app.

## A janela

- À esquerda, a barra lateral com as abas ARQUIVOS (a árvore da pasta, Ctrl+Shift+E), BUSCAR (a busca no projeto, Ctrl+Shift+F) e, num projeto Java, JAVA (Ctrl+Shift+J). Esc na busca volta para o editor e, sem nada buscado, para os arquivos. Ctrl+B mostra ou esconde a barra, que desliza da borda (e o terminal, com Ctrl+`, sobe e desce do mesmo jeito); a borda dela se arrasta para mudar a largura.
- No meio, as abas e o editor. A aba ativa tem uma linha na cor do sistema; um ● no lugar do × marca o arquivo com mudanças por salvar. O × aparece na aba ativa e ao passar o mouse; o botão do meio também fecha; com muitas abas, a roda do mouse rola a faixa; um clique duplo no vazio abre um arquivo novo.
- As janelinhas sobre o editor (a escolha da linguagem, Ir para Arquivo, a paleta, a lista do completar, a documentação) fecham com um clique fora delas, e o clique vale onde caiu.
- Embaixo, a barra de status: a linha e a coluna do cursor (ou o número de cursores), o recuo (Espaços: 4 ou Tabulação), a codificação, o fim de linha (LF ou CRLF) e a linguagem. Um clique na linha e coluna abre Ir para Linha; no recuo troca espaços por tabulação; no fim de linha troca LF por CRLF; na linguagem escolhe outra.
- Ao abrir de novo sem pasta nem arquivo, o Glove Code volta à pasta e aos arquivos da última vez (Configurações ▸ Arquivos).

## A árvore de arquivos

- Um clique abre o arquivo ou abre e fecha a pasta. As pastas geradas (.git, node_modules, target, .gradle) ficam de fora; a lista está em Configurações ▸ Arquivos ▸ Esconder na árvore.
- O botão direito traz Novo Arquivo…, Nova Pasta…, Renomear…, Mover para a Lixeira, Copiar o Caminho, Copiar o Caminho Relativo, Mostrar no Arquivos e Abrir no Terminal. O nome se digita na própria árvore; Enter confirma e Esc desiste.
- Nova Tela… (também no menu Arquivo) aparece nos projetos com telas do Glove Forms: digite o nome, como “Tela de Opções”, e o tela_de_opcoes.gform nasce com a estrutura base e abre no desenho.
- A árvore acompanha o disco: um arquivo criado, apagado ou renomeado por outro programa aparece na hora.

## Editar

- Os atalhos de edição são os do VS Code: Ctrl+Z desfaz, Ctrl+Shift+Z ou Ctrl+Y refaz; Ctrl+X, Ctrl+C e Ctrl+V sem nada escolhido recortam, copiam e colam a linha inteira.
- Vários cursores: Alt+clique põe mais um; Ctrl+Alt+↑ e Ctrl+Alt+↓ põem um na linha de cima ou de baixo; Ctrl+D escolhe a próxima ocorrência da palavra (mais um cursor); Ctrl+Shift+L põe um cursor em cada ocorrência. Shift+Alt+arrastar escolhe uma coluna. Esc volta a um cursor só.
- Clique duplo escolhe a palavra; clique triplo, a linha; Ctrl+L escolhe a linha (de novo, a próxima).
- Ctrl+/ comenta ou tira o comentário das linhas; Alt+↑ e Alt+↓ movem as linhas; Shift+Alt+↑ e Shift+Alt+↓ copiam as linhas para cima ou para baixo; Ctrl+Shift+K apaga as linhas; Ctrl+Enter e Ctrl+Shift+Enter abrem uma linha abaixo ou acima; Ctrl+] e Ctrl+[ recuam e desfazem o recuo; Tab e Shift+Tab também, com linhas escolhidas.
- Enter mantém o recuo da linha, e um a mais depois de {, ( ou [. Backspace no recuo apaga um nível inteiro.
- Pares: abrir (, [, {, aspas ou crase fecha sozinho; digitar o fechamento que já está à frente passa por cima dele; com texto escolhido, o par envolve o texto; Backspace num par vazio apaga os dois. As aspas depois de uma letra não fecham (é um apóstrofo). use_autoclose no settings.json desliga.
- Tab Out: com o cursor logo antes de ), ], }, >, aspas, crase ou ;, Tab pula para depois dele (in|) vira in)|). tab_out no settings.json desliga.
- O recuo de cada arquivo é descoberto ao abrir (espaços ou tabulação, e quantos).
- Ctrl+= e Ctrl+- aumentam e diminuem a fonte; Ctrl+0 volta ao tamanho das Preferências. A fonte se escolhe em Configurações ▸ Editor ▸ Fonte, numa janela com as fontes instaladas (as de largura fixa; Mostrar todas traz as outras), cada uma com uma linha de código nela.
- Linhas (Editar ▸ Linhas): Juntar as Linhas, Ordenar (A–Z e Z–A), Ordenar e Tirar as Repetidas e Tirar os Espaços do Fim (Ctrl+K Ctrl+X). Editar ▸ Maiúsculas e Minúsculas muda o texto escolhido. Shift+Alt+A põe ou tira um comentário de bloco (/* */, <!-- -->).
- Seleção: Shift+Alt+→ expande a seleção (a palavra, o que está entre aspas ou entre os colchetes, a linha, o arquivo) e Shift+Alt+← volta um passo. Ctrl+K Ctrl+D pula a ocorrência escolhida e vai para a próxima; Ctrl+U desfaz o último movimento do cursor.
- Colar várias linhas leva o bloco ao recuo do cursor, mantendo o desenho dele (auto_indent_on_paste no settings.json desliga).
- Os atalhos com duas teclas (Ctrl+K e depois outra) mostram na barra de baixo que estão esperando a segunda.

## Escrever mais rápido

- Trechos: digite o nome de um trecho (def, fn, for, main, psvm, sout…) e escolha-o na lista; Tab vai para o próximo campo e Shift+Tab volta; Esc termina. Os trechos ficam em ~/.config/glove/code/snippets, um arquivo por linguagem (python.json), no formato do VS Code e do Zed; Editar ▸ Configurar os Trechos… abre o da linguagem do arquivo. Os trechos do Zed e do VS Code que já estiverem no computador também valem.
- Emmet, no HTML, no CSS e no JSX: ul>li.item*3 e Tab (ou escolher na lista) escreve a lista inteira; div#topo.caixa, p{Olá}, a[href=#], lorem10, h$*3 e os grupos com () também valem. No CSS, m10 vira margin: 10px;.
- Tags: digitar o > de uma tag a fecha (<div> vira <div>|</div>); digitar </ completa a tag aberta; mudar o nome de uma tag muda o da outra ponta junto. auto_close_tags e linked_edits no settings.json desligam.
- O .editorconfig do projeto vale: o recuo, a quebra de linha (LF ou CRLF), os espaços do fim e a linha final de cada arquivo.

## Ver o código

- Dobrar: a seta na margem, ao lado do número, dobra ou desdobra o bloco (pelo recuo e, com o servidor da linguagem, também os imports e os comentários longos); clicar no ⋯ também desdobra. Ctrl+Shift+[ dobra e Ctrl+Shift+] desdobra; Ctrl+K Ctrl+0 dobra tudo, Ctrl+K Ctrl+1, 2 e 3 dobram um nível, Ctrl+K Ctrl+J desdobra tudo (Visualizar ▸ Dobrar).
- Alt+Z quebra as linhas longas na largura do editor. As setas andam pelas linhas da tela.
- O minimapa, à direita, mostra o arquivo inteiro; clicar ou arrastar nele rola o editor.
- Os cabeçalhos fixos: no alto do editor ficam a classe, o método e o bloco onde a tela está; clicar num deles vai até ele.
- As guias de recuo marcam os níveis, e a do bloco do cursor fica mais forte. Os pares de colchetes ganham cores por nível, e o par do cursor ganha uma moldura.
- O caminho no alto (breadcrumbs) mostra as pastas do arquivo e os blocos do cursor; clicar num bloco vai até ele.
- Ctrl+K Z entra no modo Zen: só o editor, no centro da tela. Esc sai.
- Marcadores: Ctrl+Alt+K marca ou desmarca a linha (fica azul na margem); Ctrl+Alt+L e Ctrl+Alt+J vão para o próximo e o anterior (Ir ▸ Marcadores). Ctrl+Shift+\ vai para o par do colchete.
- Visualizar liga e desliga o minimapa, os cabeçalhos fixos, o caminho no alto e as guias; a escolha fica salva.

## Ir para

- Ctrl+P (ou Ctrl+E) abre Ir para Arquivo: digite parte do nome (as letras em ordem bastam, como usrctl para UserController.java). Sem nada digitado, a lista começa pelos arquivos abertos.
- Ctrl+Shift+P (ou F1) abre a paleta com todos os comandos e os atalhos de cada um. Os comandos também se acham pelo nome em inglês do Zed (por exemplo, dupl acha Copiar a Linha para Baixo).
- Ctrl+G abre Ir para Linha: 42, ou 42:7 para a coluna. Na caixa de Ir para Arquivo, > muda para os comandos e : para a linha.
- Ctrl+Shift+O (ou @ na caixa) lista os símbolos do arquivo (classes, métodos, campos, funções), com o recuo de cada um; escreva para filtrar e Enter vai até ele. Ctrl+T (ou #) busca os símbolos do projeto inteiro pelo nome e abre o arquivo de cada um. Os dois vêm do servidor da linguagem.
- Alt+← e Alt+→ voltam e avançam pelos lugares visitados.
- Ctrl+Tab e Ctrl+Page Down vão para a próxima aba; Ctrl+Shift+Tab e Ctrl+Page Up, para a anterior.

## Programar com o servidor da linguagem

- Para Java, TypeScript, JavaScript, CSS, HTML, JSON, YAML, Python, Bash e outras, o Glove Code usa o servidor da linguagem (LSP), o mesmo do VS Code: ele sugere enquanto você digita, marca os erros e conhece o projeto inteiro.
- Na primeira vez que um arquivo da linguagem abre, o Glove Code instala o servidor sozinho, na sua pasta, sem senha e sem clique (a barra de status mostra o andamento); auto_install_language_servers: false no settings.json faz a barra de status oferecer Instalar o servidor de… em vez disso. Para Java, vem o Eclipse JDT (jdtls), com o Lombok e, quando o Java do sistema é anterior ao 25, um Java próprio só para rodar o servidor (o projeto continua usando o JDK do sistema). Os servidores de npm (TypeScript, CSS, HTML, JSON, YAML, Pyright, Bash) precisam do Node.js. Rust, Go e C vêm do sistema (rustup, go install, apt).
- Depois disso o servidor começa sozinho ao abrir o projeto; o que ele está fazendo (Importando o projeto Maven…) aparece na barra de status.
- Completar: a lista abre enquanto você digita (e depois de um ponto). ↑ e ↓ (ou Tab e Shift+Tab) escolhem, Enter aceita, Esc fecha (completion_tab: "accept" no settings.json faz o Tab aceitar, como no VS Code); Ctrl+Espaço abre a lista a qualquer momento. Ao lado aparece a documentação do item. Em Java, aceitar uma classe acrescenta o import dela no alto do arquivo, e um método entra com os argumentos, o primeiro já escolhido.
- A assinatura do método aparece acima da linha ao abrir os parênteses, com o parâmetro atual em destaque (Ctrl+Shift+Espaço mostra de novo).
- Os erros ficam sublinhados em vermelho e os avisos em amarelo; a barra de status conta os do arquivo (um clique vai para o próximo) e mostra o da linha do cursor. F8 e Shift+F8 vão para o próximo e o anterior; Ctrl+Shift+M (Visualizar ▸ Problemas) lista os de todos os arquivos na barra lateral. O problema mais grave de cada linha aparece escrito no fim dela, à direita, na cor dele, sem cobrir o código (Configurações ▸ Linguagens, ou "diagnostics": {"inline": {"enabled": false}} no settings.json, tira).
- Deixar o mouse parado sobre um nome mostra a documentação e o tipo dele, com os erros daquele lugar. Ctrl+K Ctrl+I mostra o mesmo para o nome do cursor (a assinatura, o tipo, o Javadoc), e a janelinha fica aberta até o Esc, um clique ou o cursor andar.
- As linhas com problema ganham uma lâmpada na margem, como no Eclipse: vermelha para erro, amarela para aviso, azul para informação. O mouse sobre ela mostra as mensagens; o clique abre as correções rápidas da linha.
- Ctrl+clique (ou F12, ou Ir ▸ Ir para a Definição) abre a definição; com o Ctrl apertado, o nome sob o mouse fica com fundo azul e sublinhado e o ponteiro vira a mãozinha. Uma classe de uma biblioteca abre numa aba só de leitura, com o código que o servidor mostra. Shift+F12 lista as referências na barra lateral; Ctrl+F12 vai para as implementações. No Glove o F12 abre o Painel; use o Ctrl+clique ou o menu Ir.
- No fim da linha de uma declaração aparecem, em cinza, as contagens do servidor (3 referências, 1 implementação; no Rust, Executar e Depurar): um clique abre a lista na barra lateral. code_lens: false no settings.json tira.
- O servidor também dá as cores de cada nome (tipo, campo, parâmetro, método, anotação) por cima das cores da sintaxe, como no VS Code; semantic_tokens: false no settings.json deixa só as da sintaxe.
- Ctrl+. abre as correções rápidas da linha: importar a classe que falta, criar o método, acrescentar os tipos, e as outras do servidor.
- Shift+Alt+O organiza os imports (tira os que sobram, põe os que faltam, em ordem). Ctrl+Shift+I (ou Shift+Alt+F) formata o arquivo; com Formatar ao salvar (format_on_save no settings.json) o Ctrl+S formata antes de salvar; com Formatar o que é colado (format_on_paste, ou editor.formatOnPaste importado do VS Code) o texto colado sai formatado.
- F2 renomeia o nome do cursor em todo o projeto.
- Um arquivo pode ter mais de um servidor: num projeto com a configuração do ESLint, o ESLint vai junto com o do TypeScript e do JavaScript; num projeto que usa o Tailwind CSS, o do Tailwind vai junto no HTML, no CSS e nos scripts. Os erros de todos aparecem juntos, a lista do completar junta as sugestões (as classes do Tailwind dentro de class="", por exemplo) e o Ctrl+. junta as correções (as do ESLint com as do TypeScript).
- Outro programa para um servidor, como no Zed: "lsp": {"rust": {"binary": {"path": "~/bin/rust-analyzer", "arguments": []}}} no settings.json (o nome é o da lista de Arquivo ▸ Servidores das Linguagens…).
- Arquivo ▸ Servidores das Linguagens… mostra todos os servidores (os do Glove Code e os das extensões): os que estão rodando e em qual projeto, o que estão fazendo, os instalados, os que faltam e os que pararam (um clique na linha mostra as últimas linhas do registro do servidor), com Instalar, Reinstalar e Reiniciar.
- Paleta de comandos ▸ Reiniciar o Servidor da Linguagem, quando o servidor se perde. No settings.json, enable_language_server, hover_popover_enabled e show_completions_on_input ligam e desligam o servidor, a documentação ao parar o mouse e a lista enquanto se digita.

## Extensões

- Arquivo ▸ Extensões… (Ctrl+Shift+X) abre a loja numa janela própria: as extensões do Zed, as mesmas da loja dele. Escreva e Enter busca; Instalar, Atualizar e Remover trabalham sem travar o editor. Instaladas lista as suas.
- Uma extensão pode trazer uma linguagem nova (as cores pela gramática dela, os comentários, as extensões dos arquivos), o servidor da linguagem (que ela instala sozinha ao abrir o arquivo, como os outros), temas e trechos. As cores de uma linguagem que o Glove Code já conhece passam a vir da gramática da extensão, mais precisas.
- Arquivo ▸ Tema de Cores… (Ctrl+K Ctrl+T) escolhe entre o tema do Glove e os temas das extensões (e os de ~/.config/zed/themes). Um tema escuro vale para o modo escuro e um claro para o claro; escolher um do outro modo troca o modo. No settings.json fica como no Zed: "theme": { "mode": "system", "light": "…", "dark": "…" }.
- Os arquivos da árvore, da busca e dos projetos recentes têm o ícone do seu tipo (Java, Rust, Python, Markdown, o pom.xml do Maven, o package.json, as imagens…), com as pastas do Glove; os desenhos são os do Material Icon Theme e vêm com o Glove Code.
- Os temas de ícones das extensões (o Material Icon Theme, por exemplo) mudam os ícones da árvore, da busca e dos projetos recentes: Configurações ▸ Aparência ▸ Tema de ícones, ou "icon_theme" no settings.json.
- O servidor do TypeScript e do JavaScript usa o TypeScript do projeto (node_modules) e, sem ele, o instalado pelo Glove Code; o TypeScript 7 roda como o servidor ele mesmo (tsc --lsp), mais rápido.
- Valem as extensões com a interface 0.6 ou 0.7 do Zed, e as sem código (só linguagens, temas, trechos); as outras aparecem como Incompatível.
- As extensões instaladas no próprio Zed também valem aqui, só para leitura (atualize e remova pelo Zed). As do Glove Code ficam em ~/.local/share/glove/code/extensions.

## Java no Glove Code

O Glove Code faz para o Java o que se espera do Eclipse, do IntelliJ e do VS Code: o servidor do Java (o mesmo Eclipse JDT do VS Code, com o Lombok) completa, aponta os erros enquanto se digita, organiza os imports, gera e refatora o código; o Maven, o Gradle, o Eclipse e o IntelliJ abrem sem conversão; os testes, o Spring Boot e as dependências ficam no painel Java. O servidor se instala pela barra de status na primeira vez que um arquivo .java abre, sem senha.


- Arquivo ▸ Novo Projeto… (ou o botão Novo Projeto… quando nenhuma pasta está aberta) abre a janela dos projetos, como a do Eclipse: Projeto Java (src, bin, lib e os arquivos .project e .classpath do Eclipse), Projeto Maven (pom.xml), Projeto Gradle (build.gradle) e Spring Boot.
- Escreva o nome do projeto e a pasta onde ele fica; o pacote acompanha o grupo e o nome (com.exemplo e minha-api dão com.exemplo.minhaapi), e se escreve à mão também. A versão do Java lista os JDKs do sistema.
- Spring Boot vem do Spring Initializr (start.spring.io), o mesmo do IntelliJ e do VS Code: escolha Maven ou Gradle, a versão do Spring Boot e as dependências (a busca acha Web, JPA, Security, Lombok e as outras). Precisa da internet.
- Criar abre o projeto com a classe principal numa aba; o servidor do Java importa o projeto sozinho (as bibliotecas do Maven e do Gradle baixam na primeira vez).
- Arquivo ▸ Novo Arquivo Java… (ou o botão direito numa pasta de src na árvore) cria uma classe, interface, enum, record, anotação ou teste do JUnit, já com o package da pasta; o cursor fica dentro da classe.
- Executar ▸ Executar (F5) roda a classe com main do arquivo aberto, ou a do projeto (a do Spring Boot, por exemplo), no terminal embaixo, com as bibliotecas que o servidor do Java conhece. Executar de novo para o que está rodando (Ctrl+C) e começa outra vez no mesmo terminal.
- Executar ▸ Testar (Ctrl+Shift+F10) roda os testes pelo Maven ou pelo Gradle (o mvnw e o gradlew do projeto quando ele tem): os da classe aberta, se ela é de testes, senão todos.
- Um ▶ verde na margem, ao lado do main, roda a classe; ao lado de um @Test roda só aquele teste, e o ▶ duplo na linha da classe roda todos os testes dela.
- Ctrl+clique numa linha do terminal que aponta para o código (a pilha de uma exceção, at com.exemplo.App.main(App.java:6), ou um erro do javac e do Maven) abre o arquivo naquela linha.
- Alt+Insert (Editar ▸ Gerar…) mostra só o que gera código, em qualquer linha da classe; Alt+Enter também abre a lâmpada, como no IntelliJ.
- Ctrl+. na linha da classe ou de um campo traz o Gerar: Getters e Setters…, Construtores…, toString()…, hashCode() e equals()…, Sobrescrever ou Implementar Métodos… e Métodos Delegados… (os métodos de um campo que a classe repassa a ele) abrem uma janela com os campos (ou os métodos) para marcar; o código gerado já vem formatado.
- Ctrl+. com um trecho escolhido traz as refatorações: extrair para variável, campo, constante ou método, envolver com try/catch e as outras. Depois de extrair, o Renomear abre no nome novo: escreva e tecle Enter.
- Executar ▸ Configurações de Execução… guarda, por projeto, os argumentos do programa e da VM, as variáveis de ambiente, os perfis do Spring (dev, local) e o JDK de cada configuração; o Executar usa a escolhida. Um projeto com o .vscode/launch.json do VS Code já chega com as configurações dele.
- Novo Arquivo Java… cria também o package-info.java de um pacote e o module-info.java do projeto.
- Ctrl+Alt+H (ou Shift+Alt+H) mostra a hierarquia de chamadas do método do cursor: quem chama e o que ele chama, abrindo cada nível com o triângulo. Ctrl+Alt+U mostra a hierarquia de tipos da classe: os subtipos e os supertipos. Um clique abre o lugar.

## Executar e testar as outras linguagens

- Executar ▸ Executar (F5) e Testar (Ctrl+Shift+F10) servem também fora do Java, pelo projeto do arquivo aberto: no Rust, cargo run (o binário de src/bin ou o exemplo de examples, se o arquivo for um deles) e cargo test; no Go, go run . e go test .; no Python, python3 com o arquivo (o da .venv, se o projeto tiver uma) e o pytest; no JavaScript, node, e no TypeScript, npx tsx (o teste é o npm test, ou o vitest, o jest ou o node --test do projeto); no C e no C++, o make do Makefile, ou o cc e o c++ que compilam o arquivo sozinho e o rodam; e os scripts de shell, PHP, Ruby e Lua com o seu programa.
- Na margem, o ▶ verde fica no main, em cada teste e no grupo deles (o mod tests do Rust, a classe TestAlgo do Python, o describe do JavaScript): o clique roda só aquele, no terminal embaixo.
- Executar ▸ Tarefa… (Ctrl+Shift+R) lista as tarefas do projeto: as do .zed/tasks.json e do .vscode/tasks.json (com as variáveis deles, como ${file}, ${workspaceFolder}, $ZED_FILE e $ZED_WORKTREE_ROOT), os scripts do package.json (pelo npm, ou pelo pnpm, yarn ou bun do projeto), os alvos do cargo e os do Makefile. Executar a Última Tarefa (Ctrl+Alt+R) roda a mesma outra vez.
- A aba PROJETO da barra lateral, num projeto que não é Java, mostra essas tarefas por onde vêm, com o comando em cinza: o clique roda.

## Refatorar

- F2 no nome de uma classe renomeia também o arquivo dela (a aba acompanha), e todas as referências do projeto.
- Ctrl+. ▸ Mover… numa classe abre a janela dos pacotes do projeto (os do código principal primeiro, depois os dos testes); escreva o nome de um pacote que ainda não existe e ele é criado. O package e os imports de quem usa a classe mudam juntos. Num método ou num membro estático, Mover… leva para outra classe.
- Ctrl+. ▸ Mudar a assinatura, no nome de um método, abre uma janela com o nome, a visibilidade, o tipo de retorno, os parâmetros (acrescentar, tirar, trocar a ordem com ↑ e ↓, mudar o tipo e o nome) e as exceções. Um parâmetro novo pede o valor que as chamadas passam. Todas as chamadas do projeto mudam; marcar Manter o método antigo deixa o antigo chamando o novo.
- Ctrl+. ▸ Inline numa variável, num método ou numa constante põe o valor no lugar de cada uso; Introduzir Parâmetro transforma o trecho escolhido num parâmetro novo do método, e o Renomear abre nele.
- As refatorações que mudam outros arquivos já salvam esses arquivos.

## Projetos que já existem

- Abra a pasta do projeto: o Maven (pom.xml) e o Gradle (build.gradle) se importam sozinhos, e o mesmo vale para os do Eclipse (.project e .classpath, com os .jar da pasta lib).
- Um projeto só do IntelliJ, sem Maven nem Gradle (a pasta .idea e os arquivos .iml), também abre: o Glove Code lê dos módulos as pastas do código e dos testes, as bibliotecas (as do módulo e as da pasta .idea/libraries) e a pasta de saída, e passa ao servidor do Java. Mudou um .iml: o servidor recebe as pastas de novo.

## O painel Java

A aba JAVA da barra lateral aparece nos projetos Java:

- MAVEN ou GRADLE: as fases e tarefas mais usadas (clean, compile, test, package, install, spring-boot:run, bootRun); um clique roda no terminal de baixo. No Gradle, Ler Todas as Tarefas lista todas as do projeto.
- TESTES: as classes de teste e os seus testes, com a cor do último resultado (verde passou, vermelho falhou, cinza ainda não rodou). Rodar Todos, Repetir as Falhas, e o ▶ de cada classe ou teste (aparece com o mouse em cima). Um clique num teste que falhou abre a linha do erro; a mensagem aparece ao lado. A margem do editor também fica vermelha nos testes que falharam.
- SPRING BOOT: a aplicação, se está rodando e em que porta, com Executar, Parar, Reiniciar e Abrir no Navegador; os endpoints dos controllers (GET /api/clientes…) e os beans (@Service, @Repository, @Component, @Configuration, @Bean), cada um abrindo o seu lugar no código.
- DEPENDÊNCIAS: o JDK e as bibliotecas do projeto (do Maven, do Gradle, do Eclipse ou do IntelliJ), com o grupo e a versão. O triângulo de uma biblioteca mostra os pacotes dela, e o de um pacote as classes; um clique numa classe abre o código dela numa aba só de leitura (o descompilado quando a biblioteca não traz o código-fonte). Mudou o pom.xml ou o build.gradle e salvou: o servidor do Java importa de novo e a lista se atualiza.

## Propriedades do Spring Boot

- No application.properties e no application.yml (e nos dos perfis, como application-dev.properties) o Glove Code completa as chaves do Spring (server.port, spring.datasource.url…) com o tipo, a documentação e o valor padrão, lidos das bibliotecas do projeto. Depois da chave vêm os valores conhecidos (true e false, os níveis do log).
- No YAML, a chave escolhida entra já aninhada (spring:, datasource:, url:).
- Uma chave que nenhuma biblioteca conhece ganha um aviso, e uma obsoleta diz qual usar no lugar. O mouse em cima de uma chave mostra a documentação dela.

## Claude no Glove Code

- Ctrl+Alt+I (ou Ctrl+?) abre o painel do agente à direita: uma conversa com o Claude Code sobre o projeto aberto. Ele lê os arquivos (com o que ainda não foi salvo), muda o código, roda comandos e testes, e o painel mostra cada passo: o texto, o plano, as ferramentas (um clique abre o que cada uma fez) e o pensamento, fechado.
- A primeira vez, o Glove Code instala o adaptador do Claude Code (npm, na sua pasta, sem senha); falta o Node.js? Ele usa o próprio claude (claude -p), com menos recursos. O login é o do Claude Code: rode claude no terminal (Ctrl+J), ou escreva /login no painel.
- Enter envia; Shift+Enter quebra a linha. @ menciona um arquivo ou pasta do projeto, um símbolo do arquivo, a seleção, os problemas, o terminal ou a saída do último teste; / mostra os comandos do Claude Code. Colar uma imagem (um arquivo de imagem) a manda junto. Parar interrompe a resposta.
- No alto, o modo (Manual pede licença para cada mudança; Aceitar as edições; Planejar; Auto), o modelo e o esforço; a escolha vale para as próximas conversas. O + começa outra conversa, e ≡ mostra as anteriores para continuar.
- As licenças aparecem na conversa, com a mudança ou o comando, e os botões que o Claude Code oferece.
- O que o agente muda aparece no editor para revisar: as linhas que ele tirou em vermelho, as que pôs em verde, e Aceitar ou Recusar em cada trecho. Recusar devolve o texto de antes (e salva, quando a mudança foi para o disco). Mudanças do agente, embaixo do painel, lista os arquivos com Aceitar tudo e Recusar tudo; um clique abre o arquivo na primeira mudança. Seguir abre no editor o arquivo em que o agente mexe.
- Ctrl+I pede uma mudança na seleção (ou na linha): escreva o que quer e Enter; a mudança aparece no lugar, e Enter aceita, Esc descarta.
- Claude: Perguntar Sobre a Seleção (Ctrl+Shift+P) leva a seleção e os problemas dela para a conversa; Claude: Perguntar Sobre os Problemas e Claude: Perguntar Sobre a Saída do Teste levam os erros do projeto e o que o último teste (ou execução) mostrou.
- O agente também consulta o Glove Code pelo MCP: os problemas dos servidores das linguagens, os arquivos abertos, a seleção, os símbolos, a saída do terminal, e abrir um arquivo numa linha.
- Preferências ▸ Claude mostra as contas do Claude Code: a principal (a do sistema, ~/.claude) e as outras que você adicionar, cada uma com o e-mail, o plano e a organização de quem está conectado. A marcada é a que o painel usa; marcar outra (quando o limite de uma acaba, por exemplo) começa a conversa de novo com ela. Entrar… abre o login no terminal do editor; Sair desconecta; Adicionar Conta… cria uma conta nova (uma pasta própria do Claude Code, com o login, as configurações e o histórico dela) e abre o login. Ali também ficam o modo, o modelo e o esforço lembrados, com Voltar aos do Claude Code.
- Outro agente que fala o ACP (Agent Client Protocol) entra pelo "agent_servers" do settings.json, como no Zed: { "Meu agente": { "command": "…", "args": [], "env": {} } }.

## Web no Glove Code

- Arquivo ▸ Novo Projeto… ▸ Projeto Web cria o projeto pelo criador oficial, sem perguntas no terminal: Next.js, Vite (React, Vue, Svelte, Preact, Solid, Lit ou JavaScript puro), Angular, SvelteKit ou Nuxt, com TypeScript, Tailwind CSS e ESLint quando o criador tem, e o npm, pnpm, yarn ou bun que estiverem instalados. O criador roda no terminal embaixo, e o projeto abre quando ele termina. A janela avisa quando o Node.js é velho demais para o criador escolhido.
- Full stack cria um Spring Boot em backend/ (pelo Spring Initializr, com Spring Web) e o front-end em frontend/, já ligados: o servidor de desenvolvimento repassa /api para a porta 8080, o Spring libera o CORS no perfil dev, e Rodar tudo (no PROJETO da barra lateral) abre o back-end e o front-end, cada um no seu terminal.
- PROJETO, na barra lateral, mostra os scripts do package.json do projeto e de cada pacote (as workspaces do npm, do yarn e do pnpm, ou um frontend/ com o seu); um clique roda o script no terminal. Quando o servidor de desenvolvimento sobe, o terminal mostra Abrir localhost:5173 no navegador, enquanto a porta responde. As tarefas compostas ficam em .glove/code/run.json, e as do VS Code com dependsOn também rodam juntas.
- Ctrl+clique num arquivo:linha:coluna do terminal (do tsc, do Vite, do Next, do ESLint) abre o arquivo no lugar.
- O Vue, o Svelte e o Angular têm os seus servidores, instalados sozinhos; o do Vue trabalha junto com o do TypeScript, e os erros do template aparecem. O Tailwind CSS (também o 4, com @import "tailwindcss") completa as classes também no .vue e no .svelte.
- Ao salvar: com "code_actions_on_format": { "source.fixAll.eslint": true } no settings.json (ou o editor.codeActionsOnSave do VS Code), o ESLint corrige o que sabe antes; e num projeto com o Prettier (a configuração dele, ou ele no package.json), o Prettier do próprio projeto formata no lugar do servidor, também com Ctrl+Shift+I.
- O package.json, o tsconfig.json, o .eslintrc, o .prettierrc, o angular.json e outros arquivos de configuração completam as chaves e mostram os erros pelo esquema de cada um.
- Renomear um arquivo na árvore conserta os import dos outros arquivos (ficam por salvar).
- As cores do CSS (e das classes do Tailwind) têm uma amostra na margem; um clique abre o painel Cores, e a cor escolhida é escrita do jeito que o arquivo já escrevia (#hex, rgb()…).
- Ctrl+Shift+V abre a prévia do Markdown ao lado, que acompanha a digitação (os links abrem, as imagens do projeto aparecem), e também a de um SVG. As imagens (PNG, JPEG, WebP, GIF) abrem numa aba que mostra a imagem e o tamanho dela. Os .env têm cores próprias.

## Buscar e substituir

- Ctrl+F abre a busca no arquivo, no alto à direita, já com a palavra escolhida. Os lugares achados ficam marcados no texto e a barra mostra “3 de 12”. Enter vai para o próximo e Shift+Enter para o anterior; F3 e Shift+F3 também, com a barra fechada.
- Aa diferencia maiúsculas (Alt+C), W busca a palavra inteira (Alt+W) e .* usa expressão regular (Alt+R), com $1 na substituição.
- Ctrl+H mostra também o campo de substituir: Substituir troca o lugar escolhido e vai para o próximo; Tudo (Ctrl+Alt+Enter) troca todos de uma vez, desfeitos com um Ctrl+Z.
- Ctrl+Shift+F abre BUSCAR na barra lateral: digite e tecle Enter para achar em todos os arquivos do projeto, agrupados por arquivo; um clique abre o arquivo no lugar. Trocar substitui em todos os arquivos (os abertos com mudanças por salvar ficam de fora).

## Terminal

- Ctrl+` (ou Ctrl+' e Ctrl+J) abre o terminal embaixo do editor, com o shell na pasta do projeto. De novo, com o terminal em uso, esconde o painel.
- O teclado vai para o terminal enquanto ele está em uso; um clique no editor o devolve ao editor. Ctrl+P, Ctrl+Shift+P, Ctrl+B e Ctrl+` continuam valendo no terminal.
- O + do painel (ou Ctrl+Shift+`) abre outro shell; o × fecha o shell; o ˅ esconde o painel. A borda de cima do painel se arrasta para mudar a altura.
- O terminal tem as cores do tema do editor (o fundo e o texto dele, claros ou escuros), sem transparência.

## Salvar

- Ctrl+S salva; Ctrl+Shift+S salva com outro nome; Ctrl+Alt+S salva todos os arquivos. O arquivo guarda as permissões e os links que já tinha, e o fim de linha (CRLF) com que abriu.
- Ctrl+W fecha a aba; Ctrl+Shift+T reabre a última aba fechada. Fechar com mudanças pergunta: Não Salvar, Cancelar ou Salvar.
- Um arquivo mudado por outro programa é recarregado na hora quando não tem mudanças aqui; quando tem, o Glove Code pergunta se mantém as suas ou recarrega do disco.
- Salvar sozinho fica em Configurações ▸ Arquivos: depois de uma pausa ou ao trocar de aba.

## Atalhos

Os atalhos de fábrica, como no VS Code. Configurações ▸ Atalhos (Ctrl+,) lista todos os comandos, com os atalhos de agora e se você mudou o atalho, sem cortar nada. Um clique num comando abre a janela dele: Trocar… grava as teclas novas (uma, ou duas em seguida, como Ctrl+K Ctrl+D), Restaurar o Padrão volta ao de fábrica e Limpar deixa o comando sem atalho.

- Arquivo: Ctrl+N Novo Arquivo · Ctrl+O Abrir Arquivo… · Ctrl+R Abrir Recente… · Ctrl+Shift+N Nova Janela · Ctrl+S Salvar · Ctrl+Shift+S Salvar Como… · Ctrl+Alt+S Salvar Tudo · Ctrl+W ou Ctrl+F4 Fechar a Aba · Ctrl+Shift+T Reabrir a Aba Fechada
- Janela: Ctrl+Q Sair do Glove Code · Ctrl+Shift+P ou F1 Mostrar Todos os Comandos · Ctrl+, Preferências · Ctrl+Shift+X Extensões · Ctrl+K Ctrl+T Tema de Cores…
- Ir: Ctrl+P ou Ctrl+E Ir para Arquivo… · Ctrl+G Ir para Linha… · Ctrl+Shift+O Ir para o Símbolo no Arquivo… · Ctrl+T Ir para o Símbolo no Projeto… · Alt+Left Voltar · Alt+Right Avançar · Ctrl+Tab ou Ctrl+PageDown Ir para a Próxima Aba · Ctrl+Shift+Tab ou Ctrl+PageUp Ir para a Aba Anterior · Ctrl+Shift+\ Ir para o Par do Colchete · Ctrl+Alt+K Marcar ou Desmarcar a Linha · Ctrl+Alt+L Ir para o Próximo · Ctrl+Alt+J Ir para o Anterior
- Buscar: Ctrl+F Buscar · Ctrl+H Substituir · F3 Próximo · Shift+F3 Anterior · Ctrl+Shift+F Buscar no Projeto
- Visualizar: Ctrl+Shift+E Arquivos · Ctrl+Shift+J Java · Ctrl+B Mostrar ou Esconder a Barra Lateral · Ctrl+` ou Ctrl+' ou Ctrl+J Terminal · Ctrl+Shift+` Novo Terminal · Ctrl+= ou Ctrl++ Aumentar a Fonte · Ctrl+- Diminuir a Fonte · Ctrl+0 Tamanho Normal da Fonte · Ctrl+Shift+[ Dobrar a Região · Ctrl+Shift+] Desdobrar a Região · Ctrl+K Ctrl+L Dobrar ou Desdobrar a Região · Ctrl+K Ctrl+0 Dobrar Tudo · Ctrl+K Ctrl+1 Dobrar o Nível 1 · Ctrl+K Ctrl+2 Dobrar o Nível 2 · Ctrl+K Ctrl+3 Dobrar o Nível 3 · Ctrl+K Ctrl+J Desdobrar Tudo · Alt+Z Quebrar as Linhas Longas · Ctrl+K Z Modo Zen
- Editar: Ctrl+/ Comentar a Linha · Shift+Alt+Down Copiar a Linha para Baixo · Shift+Alt+Up Copiar a Linha para Cima · Alt+Down Mover a Linha para Baixo · Alt+Up Mover a Linha para Cima · Ctrl+Shift+K Apagar a Linha · Ctrl+Enter Linha Nova Abaixo · Ctrl+Shift+Enter Linha Nova Acima · Ctrl+] Recuar · Ctrl+[ Desfazer o Recuo · Ctrl+D Mais um Cursor na Próxima Ocorrência · Ctrl+Shift+L Cursores em Todas as Ocorrências · Ctrl+K Ctrl+D Pular para a Próxima Ocorrência · Alt+Shift+Right Expandir a Seleção · Alt+Shift+Left Encolher a Seleção · Ctrl+U Desfazer o Último Movimento do Cursor · Alt+Shift+A Comentário de Bloco · Ctrl+K Ctrl+X Tirar os Espaços do Fim das Linhas
- Linguagem: Ctrl+K Ctrl+F Formatar a Seleção · Ctrl+Espaço Sugerir (Completar o Código) · Ctrl+Shift+Espaço Mostrar a Assinatura · Ctrl+K Ctrl+I Mostrar a Documentação · F12 Ir para a Definição · Ctrl+F12 Ir para as Implementações · Shift+F12 ou Alt+Shift+F12 Achar Todas as Referências · Ctrl+Alt+H ou Shift+Alt+H Hierarquia de Chamadas · Ctrl+Alt+U Hierarquia de Tipos · Ctrl+. ou Alt+Enter Correção Rápida e Ações (a lâmpada)… · Alt+Insert Gerar… · Alt+Shift+O Organizar os Imports · Ctrl+Shift+I ou Alt+Shift+F Formatar o Documento · F2 Renomear o Símbolo · F8 Ir para o Próximo Problema · Shift+F8 Ir para o Problema Anterior · Ctrl+Shift+M Problemas
- Executar e Java: F5 ou Ctrl+F5 Executar · Ctrl+Shift+R Tarefa… · Ctrl+Alt+R Executar a Última Tarefa · Ctrl+Shift+F10 Testar
- Claude: Ctrl+Alt+I ou Ctrl+Shift+? Mostrar o Painel do Agente · Ctrl+I Pedir uma Mudança na Seleção

## Configurações

- Ctrl+, (ou Arquivo ▸ Preferências…) abre as Configurações numa janela própria, com as seções Editor, Edição, Completar, Linguagens, Aparência, Arquivos, Terminal, Atalhos e Importar. Cada mudança vale na hora.
- A busca no alto (Buscar configuração) acha a opção pelo nome ou pela chave do settings.json (minimap, tab_size), em todas as seções; o número ao lado de cada seção diz quantas acharam lá.
- Editor: a fonte (numa janela com as fontes instaladas), o tamanho, a altura da linha, o recuo, quebrar as linhas longas, as réguas, os números de linha, as guias do recuo, o minimapa, o cabeçalho fixo, as setas de dobrar, os parênteses coloridos e o caminho acima do editor.
- Edição e Completar: fechar parênteses e aspas, Tab Out, Emmet, as tags do HTML, a lista do completar ao digitar, Tab na lista, as palavras e os trechos.
- Linguagens: os servidores das linguagens, instalar sozinho, a documentação sob o mouse, code lens e as cores do servidor. Em Por linguagem, cada linguagem pode ter o seu recuo, recuar com espaços ou tabulações, formatar ao salvar, quebrar as linhas e as réguas; o que fica "Como o geral" segue as outras seções. No settings.json fica como no Zed: "languages": { "Python": { "tab_size": 4 } }.
- Aparência: o tema (o do Glove, claro ou escuro) e o tema de cores de cada modo.
- Arquivos: salvar sozinho, a quebra de linha no fim e os espaços do fim das linhas ao salvar, formatar ao salvar, reabrir a última sessão e o que a árvore esconde.
- Atalhos: todos os comandos com os seus atalhos, e a busca pelo nome ou pelo atalho. Mudar grava as próximas teclas apertadas (Esc desiste); se o atalho era de outro comando, passa a ser deste. Tirar deixa o comando sem atalho, e Padrão volta ao de fábrica. Tudo vai para o keymap.json.
- Importar: traz do VS Code ou do Zed as configurações, as opções de cada linguagem ("[python]" no VS Code) e os atalhos (o keybindings.json do VS Code, para os comandos que o Glove Code tem, e o keymap.json do Zed); abre o settings.json e o keymap.json.
- Tudo fica em ~/.config/glove/code/settings.json, no formato do Zed (as chaves que o Glove Code não usa são mantidas). Os atalhos ficam em ~/.config/glove/code/keymap.json, no formato do keymap.json do Zed: o nome da ação do Zed ou o do comando do Glove Code; uma ação vazia tira o atalho. Os dois valem assim que são salvos no próprio Glove Code.

## Fora do Glove OS

O Glove Code tem repositório e pacote próprios (github.com/fabioaacarneiro/glove-code): no Glove OS ele vem com o sistema e se atualiza junto; no Debian e no Ubuntu, o .deb da página dele instala o mesmo editor, com o comando gcode e o ícone no menu.
