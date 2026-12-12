# notes Specification

## Purpose

TBD - created by archiving change notes-on-desktop. Update Purpose after archive.

## Requirements

### Requirement: Lembretes na camada da mesa
Uma janela de lembrete SHALL ficar acima do papel de parede e dos ícones da mesa, e abaixo de todas as outras janelas. Isso SHALL valer também quando ela recebe o clique ou o foco do teclado. Os lembretes SHALL aparecer em todas as mesas virtuais. Eles SHALL NOT entrar no Exposé nem na troca de janelas (Cmd+Tab mostra o app, não cada nota).

#### Scenario: Clique num lembrete coberto
- **WHEN** uma janela do Arquivos cobre metade de um lembrete e o usuário clica na parte visível do lembrete
- **THEN** o lembrete recebe o foco do teclado, e a janela do Arquivos continua por cima dele

#### Scenario: Janela nova
- **WHEN** um app abre uma janela no lugar onde há um lembrete
- **THEN** a janela fica por cima do lembrete

#### Scenario: Trocar de mesa virtual
- **WHEN** o usuário troca para outra mesa virtual
- **THEN** os lembretes continuam no mesmo lugar da tela, e as janelas da mesa anterior saem

### Requirement: O lembrete fica onde foi deixado
O Glove SHALL gravar o lugar de cada lembrete (monitor e posição) quando o usuário termina de arrastá-lo, e SHALL reabri-lo no mesmo lugar. O tamanho e o estado recolhido SHALL ser guardados junto com a nota.

Se o monitor gravado não existir, o lembrete SHALL abrir no monitor principal, inteiro dentro da área visível. Um lembrete novo SHALL aparecer perto do centro da tela do mouse, em cascata em relação aos outros novos.

#### Scenario: Reabrir no mesmo lugar
- **WHEN** o usuário arrasta um lembrete para o canto de baixo à direita, fecha a sessão e entra de novo
- **THEN** o lembrete aparece exatamente no mesmo ponto, com o mesmo tamanho

#### Scenario: Monitor que saiu
- **WHEN** um lembrete foi deixado num monitor externo que não está mais ligado
- **THEN** ele aparece inteiro no monitor principal

### Requirement: Os lembretes voltam com a sessão
Os lembretes que estavam na mesa ao sair SHALL reabrir sozinhos quando a sessão começa, sem o usuário abrir o app. Fechar um lembrete no × SHALL tirá-lo da mesa e guardá-lo. "Apagar lembrete" SHALL removê-lo de vez, depois de confirmar. Abrir o app Lembretes (Dock, Launchpad) SHALL trazer de volta à mesa todos os lembretes guardados; se não houver nenhum, SHALL criar um novo.

#### Scenario: Entrar na sessão
- **WHEN** havia dois lembretes na mesa e um fechado no ×, e o usuário entra na sessão
- **THEN** os dois aparecem nos seus lugares, e o fechado não aparece

#### Scenario: Abrir pelo Dock
- **WHEN** o usuário clica em Lembretes no Dock
- **THEN** todos os lembretes guardados voltam à mesa, inclusive o que tinha sido fechado

### Requirement: Texto rico
O lembrete SHALL ser editado como texto rico, com estes recursos:
- negrito, itálico, sublinhado e tachado;
- tamanho da letra (maior e menor);
- cor do texto;
- listas com marcadores;
- desfazer, refazer, recortar, copiar, colar e selecionar tudo.

O conteúdo SHALL ser gravado em RTF a cada mudança, sem perder texto se o computador desligar.

#### Scenario: Formatação guardada
- **WHEN** o usuário escreve "Comprar pão", põe "pão" em negrito e vermelho, fecha a sessão e entra de novo
- **THEN** o lembrete mostra "pão" em negrito e vermelho

#### Scenario: Atalhos
- **WHEN** o usuário seleciona uma palavra e aperta Ctrl+B, Ctrl+I ou Ctrl+U
- **THEN** a palavra fica em negrito, itálico ou sublinhada, e o mesmo atalho desfaz o estilo

### Requirement: Links com cara de link
Um endereço escrito no lembrete (`http://`, `https://`, `www.`, `mailto:`) e um texto com link SHALL aparecer em azul e sublinhado, o ponteiro SHALL virar a mão sobre ele, e um clique simples SHALL abrir o endereço no app padrão.

#### Scenario: Endereço digitado
- **WHEN** o usuário digita `www.exemplo.com.br` no meio de uma frase
- **THEN** só o endereço fica azul e sublinhado, e clicar nele abre o navegador

#### Scenario: Clique fora do link
- **WHEN** o usuário clica no texto comum ou na área vazia abaixo do texto
- **THEN** nada é aberto e o cursor de texto vai para o ponto clicado

### Requirement: Importar, exportar e notas antigas
Importar SHALL aceitar `.rtf` e `.txt`, e exportar SHALL gerar `.rtf` ou `.txt`. Um lembrete antigo em texto simples SHALL ser convertido uma vez para RTF, mantendo o texto intacto.

#### Scenario: Nota antiga
- **WHEN** existe um lembrete gravado por uma versão anterior como `.txt`
- **THEN** ele abre com o mesmo texto e passa a ser gravado em RTF

### Requirement: Cor do lembrete
O usuário SHALL poder trocar a cor do papel por uma das seis cores prontas ou por qualquer cor do Painel de Cores, pelo menu Cor e pelas bolinhas no cabeçalho da nota. A cor SHALL ser guardada com a nota.

#### Scenario: Trocar a cor pelo cabeçalho
- **WHEN** o usuário passa o mouse no alto da nota e clica na bolinha verde
- **THEN** o papel fica verde na hora e continua verde depois de reiniciar a sessão

### Requirement: Visual atual
O lembrete SHALL ter:
- folha com cantos arredondados;
- papel com um leve degradê;
- sombra suave;
- cabeçalho fino, cujos botões (fechar, cores, recolher) aparecem só com o mouse sobre a nota.

Recolhido, o lembrete SHALL mostrar só o cabeçalho, com a primeira linha do texto. O lembrete SHALL ficar legível e coerente nos temas clássico e moderno, claro e escuro.

#### Scenario: Nota parada
- **WHEN** o mouse está fora da nota
- **THEN** aparecem só o papel e o texto, sem botões

#### Scenario: Recolher
- **WHEN** o usuário dá um clique duplo no cabeçalho
- **THEN** a nota vira uma faixa com a primeira linha do texto; outro clique duplo a abre de novo no tamanho de antes

### Requirement: Lembrete desenhado pela GPU
A moldura, o cabeçalho e os botões do lembrete SHALL ser gravados como comandos da GPU, com nenhum pixel pintado na CPU. O texto SHALL usar as camadas de ladrilhos do kit, como no Glove Writer.

#### Scenario: Digitar
- **WHEN** o usuário digita num lembrete
- **THEN** o preparo do quadro na CPU fica abaixo de 2 ms em média, e só o ladrilho do parágrafo que mudou é refeito

### Requirement: Metas de pronto dos lembretes
A mudança SHALL ser considerada pronta só quando passarem todas as verificações listadas em "Pronto quando" da proposta:
- testes de ordem das janelas, do RTF, da migração e da moldura;
- na sessão oculta, a nota voltando ao mesmo ponto e o preparo ao digitar;
- capturas nos 4 temas.

#### Scenario: Verificação final
- **WHEN** a mudança é verificada antes de publicar
- **THEN** a nota arrastada volta com 0 px de diferença, o RTF preserva os sete estilos, a moldura tem 0 pixels pintados na CPU, o preparo médio ao digitar fica abaixo de 2 ms, e os resultados ficam anotados no tasks.md
