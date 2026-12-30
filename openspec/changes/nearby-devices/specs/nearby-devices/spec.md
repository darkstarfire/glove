## ADDED Requirements

### Requirement: Achar os aparelhos por perto
Cada Glove SHALL se anunciar na rede local por mDNS/DNS-SD (`_glove._udp`) e SHALL mostrar os outros em Preferências ▸
Aparelhos por Perto. Com essa tela aberta, ele SHALL aparecer para todos (menos com "Ninguém"). Com "Só os pareados", o
anúncio MUST NOT ter o nome nem a chave. O anúncio MUST NOT conter o nome do usuário nem o
e-mail, e o usuário SHALL escolher quem o acha: Ninguém, Só os pareados ou Todos na rede.

#### Scenario: Dois Glove na mesma rede
- **WHEN** a tela Aparelhos por Perto está aberta em dois computadores da mesma rede
- **THEN** cada um aparece na lista do outro em menos de 3 s, e uma consulta DNS-SD de outro programa mostra os dois

#### Scenario: Escondido
- **WHEN** o usuário escolhe "Ninguém"
- **THEN** o aparelho some da lista dos outros, e nenhum pedido de fora chega a ele

### Requirement: Parear com o código das duas telas
O pareamento SHALL mostrar o mesmo código de 6 dígitos nos dois aparelhos e SHALL só valer depois da
confirmação nos dois. Depois, cada aparelho SHALL aceitar só a chave guardada do outro.

#### Scenario: Código confirmado
- **WHEN** o usuário clica em "Parear…" no Glove A, e confirma o código em A e em B
- **THEN** os dois passam a se mostrar como pareados, e se reconhecem nas próximas vezes sem pedir o código

#### Scenario: Um intermediário
- **WHEN** um aparelho no meio se passa por B para A e por A para B
- **THEN** os códigos das duas telas são diferentes, e ele não tem como escolher chaves para igualá-los

#### Scenario: Outro aparelho com o mesmo nome
- **WHEN** um aparelho com o mesmo nome do B, mas outra chave, tenta falar com A como se fosse o B
- **THEN** A recusa a conexão e avisa que a chave do B mudou

### Requirement: Enviar arquivos
O Arquivos SHALL ter "Enviar para" com os aparelhos por perto. Quem recebe SHALL ver um aviso com quem envia,
quantos arquivos e o tamanho, com Aceitar e Recusar, e os arquivos SHALL chegar inteiros em Downloads.

#### Scenario: Aceitar
- **WHEN** A envia 3 arquivos para B, e B clica em Aceitar
- **THEN** os 3 chegam em Downloads de B com o mesmo SHA-256, com o progresso nas duas telas

#### Scenario: Cancelar no meio
- **WHEN** um dos lados cancela uma transferência pela metade
- **THEN** nenhum arquivo pela metade fica em Downloads

#### Scenario: Do celular
- **WHEN** um celular com o app LocalSend envia uma foto para o Glove
- **THEN** aparece o mesmo aviso, e a foto chega em Downloads ao aceitar

### Requirement: Área de transferência compartilhada
Entre aparelhos pareados e com a opção ligada, o que se copia num SHALL poder ser colado no outro (texto,
imagem e arquivos), e só com os dois desbloqueados.

#### Scenario: Copiar e colar
- **WHEN** o usuário copia um texto no A e cola no B
- **THEN** o texto colado no B é o mesmo

### Requirement: Um teclado e um mouse para os dois
Em Preferências ▸ Aparelhos por Perto, cada um dos quatro lados SHALL poder ter um aparelho pareado. A seta que empurra
essa borda SHALL ir para o outro aparelho com o teclado, e voltar pela borda SHALL devolver os dois. A
entrada MUST NOT ficar presa no outro lado.

#### Scenario: Passar para o outro
- **WHEN** B está à direita de A, e o usuário leva a seta para além da borda direita de A
- **THEN** a seta aparece na borda esquerda de B, e o mouse e o teclado de A passam a mexer em B

#### Scenario: Só pelo atalho
- **WHEN** a borda de B está desmarcada em A, e o usuário empurra a seta contra ela
- **THEN** a seta fica em A, e o atalho de B leva a seta para B

#### Scenario: Cada um com a sua escolha
- **WHEN** a borda está desmarcada em A e marcada em B, e o usuário foi de A para B pelo atalho
- **THEN** empurrar a borda de B, com a força escolhida em B, devolve a seta para A

#### Scenario: Encostar sem querer
- **WHEN** a seta só encosta na borda, sem continuar empurrando
- **THEN** ela fica neste computador

#### Scenario: A rede cai
- **WHEN** a seta está em B e a conexão cai
- **THEN** em até 1 s a seta volta para A, e B solta todas as teclas e botões que estavam apertados

#### Scenario: Atalho de volta
- **WHEN** a seta está em B, e o usuário aperta Super+Esc
- **THEN** a seta volta para A na hora

#### Scenario: Jogo prendendo o mouse
- **WHEN** um jogo em A prende o mouse
- **THEN** a seta não vai para B pela borda enquanto o jogo prende

### Requirement: Metas dos Aparelhos por Perto
O recurso SHALL cumprir as metas medidas da proposta:
- a descoberta em menos de 3 s;
- 1 GB com o mesmo SHA-256 e acima de 80% da velocidade do `iperf3`;
- a entrada abaixo de 15 ms no percentil 99 em cabo;
- nenhuma tecla presa com 20 ms de atraso e 1% de perda;
- nada em claro num `tcpdump`;
- no máximo um despertar por segundo do compositor com o recurso parado.

#### Scenario: Nada em claro
- **WHEN** o teste captura com `tcpdump` uma sessão com arquivos, área de transferência e teclas
- **THEN** a captura não contém nenhum nome de arquivo, texto copiado ou tecla em claro
