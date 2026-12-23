## ADDED Requirements

### Requirement: Abrir pelo terminal
O `gcode` SHALL aceitar pastas, arquivos e `arquivo:linha:coluna`, e SHALL abrir na janela que já existe,
a não ser com `-n`.

#### Scenario: Abrir uma pasta
- **WHEN** o usuário roda `gcode .` numa pasta, sem o gcode aberto
- **THEN** a janela abre com a árvore dessa pasta, e o terminal fica livre logo em seguida

#### Scenario: Abrir na janela que já existe
- **WHEN** o gcode já está aberto e o usuário roda `gcode src/Main.java:10:5`
- **THEN** a janela existente vem para a frente com o arquivo numa aba e o cursor na linha 10, coluna 5,
  e nenhuma janela nova aparece

#### Scenario: Editor do Git
- **WHEN** o Git roda `gcode -w` para a mensagem de commit
- **THEN** o comando só termina quando a aba é fechada

### Requirement: Vários cursores
O editor SHALL editar com vários cursores ao mesmo tempo: Alt+clique, Ctrl+Alt+↑/↓ e seleção em coluna.

#### Scenario: Digitar em três linhas
- **WHEN** o usuário põe três cursores com Alt+clique e digita "abc"
- **THEN** "abc" aparece nos três lugares, e um Ctrl+Z desfaz os três de uma vez

### Requirement: Projeto
O editor SHALL mostrar a pasta numa árvore, abrir arquivos em abas, dividir em painéis, achar arquivos
pelo nome (Ctrl+P) e buscar e substituir no projeto (Ctrl+Shift+F), e SHALL reabrir o projeto e as abas
da última vez.

#### Scenario: Ir para arquivo
- **WHEN** o usuário aperta Ctrl+P e digita "usrctl"
- **THEN** `UserController.java` aparece entre os primeiros resultados

#### Scenario: Arquivo mudado por fora
- **WHEN** um arquivo aberto sem alterações muda no disco
- **THEN** a aba mostra o texto novo sem perguntar; com alterações, ela avisa e pergunta

### Requirement: Configurações como no Zed e no VS Code
O editor SHALL ler `settings.json` e `keymap.json` em `~/.config/glove/code/`, com comentários, e SHALL
importar as configurações do Zed e do VS Code quando o usuário pedir.

#### Scenario: Mudar a fonte à mão
- **WHEN** o usuário salva `"buffer_font_size": 16` no `settings.json`
- **THEN** o editor muda o tamanho na hora, sem reiniciar

### Requirement: Terminal integrado
O editor SHALL ter um terminal embaixo (Ctrl+`), com abas, que abre o shell na pasta do projeto.

#### Scenario: Abrir o terminal
- **WHEN** o usuário aperta Ctrl+`
- **THEN** um shell abre na pasta do projeto, com as cores do Terminal do Glove

### Requirement: Metas de leveza
O editor SHALL cumprir as metas medidas pelo `tools/code-bench` na sessão oculta a 2560x1440:
- a janela pronta em ≤ 250 ms, com o cache quente;
- o preparo do quadro na CPU ≤ 8 ms (p99) ao digitar num arquivo de 1 milhão de linhas;
- um arquivo de 50 MB aberto em ≤ 1 s;
- em 60 s parado, só os quadros do piscar do cursor (0 com o piscar desligado);
- ≤ 150 MB de memória com 20 abas de um projeto de 5 mil arquivos, sem os servidores de linguagem.

O desenho SHALL ser todo pela GPU.

#### Scenario: Parado não gasta
- **WHEN** o editor fica 60 s sem nada mudar, com o cursor piscando
- **THEN** o `code-bench` conta só os quadros do piscar e 0 % de CPU fora deles
