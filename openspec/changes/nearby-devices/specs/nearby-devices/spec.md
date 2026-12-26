## ADDED Requirements

### Requirement: Achar os aparelhos por perto
Cada Glove SHALL se anunciar na rede local por mDNS/DNS-SD (`_glove._tcp`) com o nome do computador, e SHALL
mostrar os outros em Preferências ▸ Aparelhos por Perto. O anúncio MUST NOT conter o nome do usuário nem o
e-mail, e o usuário SHALL escolher quem o acha: Ninguém, Só os pareados ou Todos na rede.

#### Scenario: Dois Glove na mesma rede
- **WHEN** dois computadores com o Glove estão na mesma rede e com "Todos na rede"
- **THEN** cada um aparece na lista do outro em menos de 3 s, e `avahi-browse -rt _glove._tcp` mostra os dois

#### Scenario: Escondido
- **WHEN** o usuário escolhe "Ninguém"
- **THEN** o aparelho some da lista dos outros, e nenhum pedido de fora chega a ele

### Requirement: Parear com o código das duas telas
O pareamento SHALL mostrar o mesmo código de 6 dígitos nos dois aparelhos e SHALL só valer depois da
confirmação nos dois. Depois, cada aparelho SHALL aceitar só a chave guardada do outro.

#### Scenario: Código confirmado
- **WHEN** o usuário clica em "Parear…" no Glove A, e confirma o código em A e em B
- **THEN** os dois passam a se mostrar como pareados, e se reconhecem nas próximas vezes sem pedir o código

#### Scenario: Outro aparelho com o mesmo nome
- **WHEN** um aparelho com o mesmo nome do B, mas outra chave, tenta falar com A como se fosse o B
- **THEN** A recusa a conexão e avisa que a chave do B mudou

### Requirement: Enviar arquivos
O Finder SHALL ter "Enviar para" com os aparelhos por perto. Quem recebe SHALL ver um aviso com quem envia,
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
Em Preferências ▸ Monitores, o aparelho pareado SHALL poder ficar ao lado de uma das telas. A seta que passa
dessa borda SHALL ir para o outro aparelho com o teclado, e voltar pela borda SHALL devolver os dois. A
entrada MUST NOT ficar presa no outro lado.

#### Scenario: Passar para o outro
- **WHEN** B está à direita de A, e o usuário leva a seta para além da borda direita de A
- **THEN** a seta aparece na borda esquerda de B, e o mouse e o teclado de A passam a mexer em B

#### Scenario: A rede cai
- **WHEN** a seta está em B e a conexão cai
- **THEN** em até 1 s a seta volta para A, e B solta todas as teclas e botões que estavam apertados

#### Scenario: Atalho de volta
- **WHEN** a seta está em B, e o usuário aperta Ctrl+Alt+Esc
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
