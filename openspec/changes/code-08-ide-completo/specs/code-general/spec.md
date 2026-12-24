## ADDED Requirements

### Requirement: Servidores instalados sozinhos
Ao abrir um arquivo de uma linguagem com servidor conhecido que não está instalado, o gcode SHALL instalá-lo
em segundo plano, sem pedir senha nem clique, e SHALL ligá-lo ao terminar. Isso SHALL desligar com
`"auto_install_language_servers": false`, e então a barra de status oferece instalar.

#### Scenario: Primeiro arquivo Python
- **WHEN** o usuário abre um `.py` e o Pyright não está instalado
- **THEN** a barra de status mostra "Instalando o servidor de Python…" e, depois, o completar funciona

### Requirement: Esc volta para o editor
Numa vista da barra lateral sem nada escrito na busca, Esc SHALL mostrar a vista Arquivos e SHALL devolver o
foco ao editor.

#### Scenario: Busca vazia
- **WHEN** o usuário aperta Ctrl+Shift+F e depois Esc sem digitar
- **THEN** a vista Arquivos aparece e o cursor volta para o arquivo

### Requirement: Janelinhas fecham ao clicar fora
Uma janelinha sobre o editor SHALL fechar quando o usuário clica fora dela, e o clique SHALL valer onde caiu.

#### Scenario: Escolha da linguagem
- **WHEN** a lista das linguagens está aberta e o usuário clica no texto
- **THEN** a lista fecha e o cursor vai para onde ele clicou

### Requirement: Tab na lista do completar
Com a lista do completar aberta e `"completion_tab": "next"` (o padrão), Tab SHALL ir para o próximo item e
Shift+Tab para o anterior; Enter SHALL aceitar.

#### Scenario: Descer com Tab
- **WHEN** a lista mostra `in` e `inheritedChannel`, com `in` marcado, e o usuário aperta Tab
- **THEN** `inheritedChannel` fica marcado e nada é inserido
