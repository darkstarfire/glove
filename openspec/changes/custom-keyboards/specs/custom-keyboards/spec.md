## ADDED Requirements

### Requirement: Teclado compatível aparece nas Preferências
Preferências ▸ Teclado SHALL mostrar a aba "Teclados Customizados" enquanto houver um teclado compatível conectado,
reconhecido pela interface de configuração e pela descrição que ele envia, sem lista de modelos. Com mais de um, o
usuário SHALL escolher qual configurar.

#### Scenario: Conectar o teclado
- **WHEN** o usuário conecta um teclado compatível com Preferências ▸ Teclado aberto
- **THEN** a aba aparece com o nome do teclado, sem reabrir as Preferências

#### Scenario: Nenhum teclado compatível
- **WHEN** só há teclados comuns conectados
- **THEN** a aba não aparece

#### Scenario: Teclado retirado durante a edição
- **WHEN** o cabo é retirado com o editor aberto
- **THEN** o editor avisa que o teclado foi desconectado, para de aceitar mudanças e relê tudo quando ele volta

### Requirement: Acesso sem Terminal e sem expor a digitação
O pacote SHALL dar ao usuário da sessão local acesso à interface de configuração, e MUST NOT dar acesso às
interfaces por onde passam as teclas digitadas.

#### Scenario: Instalação limpa
- **WHEN** o usuário conecta o teclado num Glove recém-instalado
- **THEN** o editor abre o teclado sem pedir senha nem comandos

#### Scenario: Interfaces de digitação
- **WHEN** um programa do usuário tenta abrir as outras interfaces do mesmo teclado
- **THEN** o sistema nega o acesso

### Requirement: Desenho fiel e legendas do layout em uso
O editor SHALL desenhar cada tecla na posição, no tamanho e no giro descritos pelo teclado, inclusive encoders e
opções de montagem, e SHALL mostrar as legendas conforme o layout ativo no sistema.

#### Scenario: silakka54
- **WHEN** o editor abre um silakka54
- **THEN** aparecem as 54 teclas nas duas metades e as 4 camadas

#### Scenario: Layout ABNT2
- **WHEN** o layout ativo é Português (Brasil, ABNT2)
- **THEN** a tecla que digita ç aparece com a legenda "Ç"

### Requirement: Trocar uma tecla vale na hora
O editor SHALL trocar a tecla escolhida, em qualquer camada, por uma da paleta, gravar no teclado, reler e só então
mostrar a troca como feita. Desfazer SHALL devolver a anterior. Um código desconhecido SHALL ser mostrado em
hexadecimal e preservado.

#### Scenario: Trocar uma tecla
- **WHEN** o usuário escolhe uma tecla na camada 1 e clica em Esc na paleta
- **THEN** a tecla passa a mandar Esc na hora, e continua assim depois de reconectar

#### Scenario: O teclado não confirma
- **WHEN** a gravação falha ou a releitura traz outro valor
- **THEN** o editor mostra o valor que está no teclado e diz que a troca não foi feita

### Requirement: Salvar e restaurar a configuração
O editor SHALL salvar em arquivo tudo o que sabe configurar no teclado e restaurar a partir dele, mostrando antes o
que muda. Na primeira vez que abre cada teclado, SHALL guardar uma cópia sozinho, antes de qualquer mudança.

#### Scenario: Ida e volta
- **WHEN** o usuário salva, muda várias teclas e restaura o arquivo
- **THEN** a configuração do teclado fica idêntica à salva

#### Scenario: Arquivo de outro teclado
- **WHEN** o arquivo é de um teclado com outro identificador
- **THEN** o editor avisa e nada é gravado sem o usuário confirmar

#### Scenario: Falha no meio
- **WHEN** o teclado é desconectado durante a restauração
- **THEN** o editor diz o que foi aplicado e, quando ele volta, oferece continuar ou voltar ao que era

### Requirement: Macros e teclas com mais de uma função
O editor SHALL criar, mudar e apagar macros, tap dances, combos, key overrides e teclas de repetição alternativa, até
o número que o teclado informar. O que ele não tiver SHALL ficar escondido.

#### Scenario: Macro
- **WHEN** o usuário cria uma macro com texto, uma pausa e Enter e a põe numa tecla
- **THEN** a tecla executa a sequência com a pausa

#### Scenario: Sem espaço
- **WHEN** as macros passam do espaço do teclado
- **THEN** o editor mostra o usado e o total, e não deixa gravar

#### Scenario: Recurso ausente
- **WHEN** o teclado informa zero teclas de repetição alternativa
- **THEN** essa parte não aparece

### Requirement: Desbloqueio guiado
Quando uma operação exigir desbloqueio, o editor SHALL mostrar no desenho as teclas a segurar e o andamento, e SHALL
permitir cancelar pelo mouse. Ao terminar, SHALL bloquear o teclado de novo.

#### Scenario: Gravar macros
- **WHEN** o usuário grava uma macro com o teclado bloqueado
- **THEN** as teclas a segurar ficam destacadas e a gravação segue quando o teclado desbloqueia

#### Scenario: Cancelar
- **WHEN** o usuário cancela o desbloqueio
- **THEN** nada é gravado, a edição continua na tela e o editor diz que o teclado ainda espera as teclas ou o cabo

### Requirement: Luzes, ajustes e teste das teclas
O editor SHALL oferecer as luzes e os ajustes que o teclado informar, com um botão para voltar os ajustes ao padrão,
e um teste que acende no desenho cada tecla pressionada.

#### Scenario: Teclado sem luzes
- **WHEN** o teclado não declara luzes
- **THEN** a parte Luzes não aparece

#### Scenario: Testar as teclas
- **WHEN** o usuário abre o teste e pressiona cada tecla
- **THEN** a tecla correspondente acende, e as já testadas continuam marcadas

### Requirement: Metas de qualidade
O editor SHALL mostrar o silakka54 em até 1 s, confirmar a troca de uma tecla em até 100 ms e não pintar pixels na CPU
por quadro. Dados inválidos vindos do teclado MUST NOT derrubar nem travar o app.

#### Scenario: Dados estragados
- **WHEN** o teclado simulado envia cada descrição e resposta inválida do corpus
- **THEN** o editor recusa o teclado com uma mensagem clara e continua respondendo
