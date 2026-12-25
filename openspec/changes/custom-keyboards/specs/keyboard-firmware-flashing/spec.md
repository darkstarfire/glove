## ADDED Requirements

### Requirement: Gravação separada e sempre escolhida pelo usuário
A gravação de firmware SHALL ficar em "Avançado", fora da edição das teclas, e SHALL usar só um arquivo escolhido pelo
usuário. O Glove MUST NOT baixar, sugerir nem gravar firmware sozinho.

#### Scenario: Abrir a gravação
- **WHEN** o usuário clica em Avançado ▸ Gravar Firmware…
- **THEN** abre um assistente em janela própria, e nada é gravado antes da confirmação final

### Requirement: Alerta bem visível dos riscos
Antes de gravar, o assistente SHALL mostrar um alerta destacado com o teclado, o arquivo e os riscos: o teclado pode
parar de funcionar até ser gravado de novo, a configuração pode ser apagada, o firmware atual não é copiado e ele
não digita durante a gravação. SHALL mostrar também como recuperar. Gravar SHALL ficar desligado até o usuário
digitar o nome do modelo (a última palavra do nome do teclado; RP2040 quando não há nome), e a confirmação SHALL poder
ser feita só com o mouse, em teclas na própria janela.

#### Scenario: Confirmação
- **WHEN** o nome digitado não é o do teclado
- **THEN** Gravar continua desligado

#### Scenario: Só há um teclado
- **WHEN** o teclado a gravar é o único conectado
- **THEN** o alerta já recomenda conectar outro, e tudo pode ser concluído pelo mouse

### Requirement: Cópia da configuração antes de gravar
O assistente SHALL salvar e conferir a configuração antes de gravar, e oferecer restaurá-la depois. Se não conseguir
salvar, SHALL parar; seguir sem a cópia SHALL exigir uma confirmação própria.

#### Scenario: A cópia falha
- **WHEN** o teclado não responde à leitura da configuração
- **THEN** o assistente explica que as teclas e macros podem se perder e não segue sem a confirmação própria

### Requirement: Só arquivos válidos para o chip
O assistente SHALL aceitar só UF2 completo, da família RP2040 e com endereços dentro da flash, e SHALL recusar os outros
antes de qualquer escrita, com o motivo. Quando não puder confirmar que o arquivo é daquele modelo, SHALL dizer isso
claramente.

#### Scenario: Arquivo de outro chip
- **WHEN** o usuário escolhe um UF2 de outra família
- **THEN** o assistente diz que o arquivo é de outro chip e não deixa continuar

#### Scenario: Arquivo cortado
- **WHEN** falta um bloco no arquivo
- **THEN** ele é recusado como incompleto

### Requirement: Só o disco do teclado é gravado
O assistente SHALL gravar apenas num disco de gravação RP2040 surgido depois que ele pediu o modo de gravação. Com mais
de um, SHALL pedir que fique só um. MUST NOT escrever em nenhum outro disco.

#### Scenario: Pendrive conectado
- **WHEN** um pendrive comum é conectado durante o assistente
- **THEN** ele é ignorado e nada é escrito nele

### Requirement: Resultado conferido e recuperação
Depois de copiar, o assistente SHALL esperar o teclado voltar e responder antes de dizer que deu certo. Se ele não
voltar em 30 s, SHALL mostrar os passos de recuperação e permitir gravar de novo.

#### Scenario: O disco some no fim da cópia
- **WHEN** o chip reinicia antes de o sistema confirmar a cópia, e o teclado volta e responde
- **THEN** o assistente informa sucesso e oferece restaurar a configuração

#### Scenario: O teclado não volta
- **WHEN** passam 30 s sem o teclado responder
- **THEN** o assistente não diz que deu certo, e mostra como entrar de novo no modo de gravação

### Requirement: Teclados divididos
O assistente SHALL perguntar se o teclado é dividido e guiar uma metade por vez. SHALL avisar para tirar o USB antes de
ligar ou desligar o cabo entre as metades.

#### Scenario: Duas metades
- **WHEN** a primeira metade termina
- **THEN** o assistente manda tirar o USB, passar para a outra metade e repete a gravação com o mesmo arquivo

#### Scenario: Restaurar num teclado dividido
- **WHEN** a segunda metade termina e a configuração mudou
- **THEN** o assistente avisa que cada metade guarda a sua, pede o USB na metade de sempre e espera a troca do cabo
