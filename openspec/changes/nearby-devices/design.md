## Contexto

As fontes ficam em `resources.md`. Este é o desenho de cada peça e de como as metas são medidas.

## Decisões

### Um serviço, `glove-nearby`, e o compositor só para a entrada

- O `glove-nearby` (projeto próprio, com o seu `.deb`; a sessão só o inicia se houver algum pareado ou a visibilidade for "Todos") faz o mDNS, o pareamento, as
  transferências e a área de transferência. Ele cai e volta sem levar o compositor junto.
- O compositor faz só o que precisa estar no caminho da entrada: a borda virtual, a captura e a
  injeção. Ele conversa com o `glove-nearby` por um socket Unix no `XDG_RUNTIME_DIR`, e os
  eventos de entrada passam por esse socket sem cópia de dados grandes.
- **Por quê:** a rede nunca segura o quadro, e um erro na rede não derruba a sessão.

### Descoberta: mDNS e DNS-SD, `_glove._udp`

- `_udp`, porque o QUIC é UDP (RFC 6763, seção 7). O nome na rede é sorteado a cada início.
- **Todos na rede:** o anúncio leva o nome do computador, a versão do protocolo e os 8 primeiros bytes do SHA-256 da chave.
  Não leva o nome da pessoa.
- **Só os pareados:** o anúncio não tem nome nem chave, para ninguém seguir o aparelho de rede em rede. Leva um sal sorteado e,
  para cada pareado, `HMAC(segredo do par, sal)` cortado em 6 bytes: só o par sabe conferir.
- **Ninguém:** sem anúncio, e a porta não aceita conexões.
- A tela Aparelhos por Perto aberta vale como "Todos" enquanto estiver aberta, menos com "Ninguém" escolhido.
- Biblioteca mdns-sd, em Rust puro. **Quem julga:** uma consulta DNS escrita à parte (`tools/ask.py`), sem nada do código novo.

### Pareamento: 6 dígitos com compromisso

- Cada aparelho tem uma chave Ed25519 em `~/.local/share/glove/nearby/` (0600), e um certificado autoassinado com ela.
- A primeira versão tirava o código do hash dos dois certificados. Isso é fraco: um intermediário gera certificados até os 6
  dígitos coincidirem (cerca de um milhão de tentativas, menos de um segundo). Corrigido com a forma da comparação numérica do
  Bluetooth:
  1. os dois abrem o canal QUIC e cada um conhece a chave do outro;
  2. A sorteia `na` e manda só o compromisso, `SHA-256(chaves, na)`;
  3. B sorteia `nb` e o manda;
  4. A revela `na`, e B confere o compromisso;
  5. o código sai de `SHA-256(chave A, chave B, na, nb)`. Ninguém pode mais escolher nada depois de ver o que o outro
     sorteou: a chance de enganar é de uma em um milhão por tentativa, e cada tentativa pede a pessoa.
- Só com a confirmação dos dois lados o par é guardado, com um segredo tirado de `na` e `nb`.
- Depois, só a chave guardada é aceita. Um aparelho com o nome de um pareado e outra chave aparece com o aviso.
- **Quem julga:** o intermediário falso dos testes, e um cliente com outra chave.

### Transporte: QUIC (quinn e rustls)

- Uma conexão por par de aparelhos, com fluxos separados:
  - controle;
  - cada arquivo;
  - área de transferência;
  - entrada, que vai como datagrama QUIC, sem retransmitir o movimento velho, e com as teclas
    num fluxo confiável.
- **Por quê:** o QUIC cifra tudo e não deixa o arquivo grande atrasar o mouse. Ele também segue
  a mesma conexão se o IP mudar, como ao trocar o Wi-Fi pelo cabo.

### Arquivos: o modelo do LocalSend

- O pedido leva a lista (nomes, tamanhos e tipos) e a prévia das imagens. O aceite volta, e os
  arquivos vão em fluxos paralelos.
- Grava em `Downloads/.glove-partial/`, confere o SHA-256 e só então move o arquivo para
  Downloads.
- Um servidor HTTPS do protocolo do LocalSend (a versão de resources.md) responde aos celulares
  com o app. Os pedidos dele passam pelo mesmo aviso de Aceitar ou Recusar.

### Copiar num computador e colar no outro

- O que foi copiado vai **junto com a seta**, e não a cada cópia: nada sai deste computador sem que a pessoa vá para o outro. O que se
  copia lá volta com ela. O que um gerenciador de senhas marca não vai.
- Texto e imagem (até 32 MB) vão inteiros. De arquivos vai só que existem: eles são **trazidos quando a pessoa cola**, para
  `~/.cache/glove/nearby`, e o Arquivos e a mesa os movem dali, sem segunda cópia. Os outros apps recebem os caminhos de lá.
- Só pode ser buscado o que a pessoa copiou por último ou enviou, pelo número, e só pelo computador a que se destina.
- Passando de 0,7 s, uma janela própria mostra o progresso e o Cancelar.
- A integridade é a do TLS 1.3 do QUIC; não há um SHA-256 por arquivo. Os atalhos são criados por último, para nada ser gravado
  através deles, e os nomes não saem da pasta de chegada.

### Entrada: a borda de cada lado

- Um aparelho por lado (em cima, embaixo, à esquerda, à direita), só nas bordas de fora: onde há um monitor ao lado, a seta passa
  para ele, como hoje.
- **O empurrão:** a seta encosta e anda para fora 60 pontos, esquecendo 60 por segundo: um empurrão rápido passa em menos de 0,1 s,
  um lento, em pouco mais de 1 s, e só encostar não passa. Um mouse manda passos inteiros, muitos por segundo, e numa diagonal
  parte deles é só ao longo da borda: eles descontam um pouco, e não recomeçam a conta (a regra de 40 pontos em 0,3 s
  recomeçava, e às vezes a seta não ia ou não voltava; visto pelo mantenedor no teste.39). Os cantos (24 pontos) não contam, nem
  com um botão apertado, com um jogo prendendo o mouse, ou com a tela bloqueada. Um menu aberto não impede.
- **A força, a borda e o atalho são de cada computador:** a força vai de 20 a 120 pontos; a caixa ao lado do nome desliga a borda, para
  ir e para o que veio de lá voltar; e o atalho vai e volta. Nada disso passa pela rede: quem foi pelo atalho, com a borda daqui
  desligada, MUST poder voltar empurrando a borda do outro, se lá ela está ligada. Uma espera na borda, como a do Dock, foi
  pensada e recusada pelo mantenedor: a força basta.
- **O atalho:** é visto antes dos apps, com as teclas que a mão segura, onde quer que a seta esteja. Pela ida do atalho, a seta volta
  para onde estava. O atalho do computador controlado, digitado de quem controla, devolve a seta. Ele fica com o
  aparelho, e não com o lado.
- **Os dois mouses:** com a seta de outro computador aqui, o mouse daqui também pode ir para lá: ela volta primeiro, e o outro
  passa a ser o controlado.
- **Ao cruzar:** este lado esconde a seta e para de entregar a entrada aos apps; o outro injeta os eventos no seu próprio
  caminho de entrada, com o layout de teclado dele.
- **O movimento** vai em datagramas com a soma de tudo o que andou desde que cruzou, e não só o último passo: um pacote perdido é
  coberto pelo seguinte, sem desvio. As teclas, os botões e a rolagem vão num fluxo confiável.
- **A ordem entre os dois caminhos:** cada tecla, botão ou rolagem leva junto a posição da seta naquele momento, e cada datagrama diz
  quantos deles vieram antes. Assim um clique cai onde foi dado, mesmo que o movimento seguinte chegue primeiro.
- **O lugar de cada um** é combinado pelos dois: cada mudança leva um número que só cresce, e vale a mais nova. O outro lado guarda o
  oposto e avisa na tela. Um lado só tem um computador: quem estava ali sai.
- **Os sockets:** o compositor abre `glove-input-$WAYLAND_DISPLAY` e só aceita o `glove-nearby` instalado ao lado dele.
- **Segurança da entrada:**
  - uma pulsação a cada 250 ms. Sem resposta em 1 s, a entrada volta, e o outro lado solta tudo o que estava apertado;
  - Super+Esc sempre volta, e nunca vai para o outro lado;
  - o bloqueio e as janelas de senha do outro lado só aceitam a entrada remota com a opção ligada (padrão: desligada).
- **Quem julga:** 10 mil eventos com `netem`: "apertou" e "soltou" batem, e a posição final é a mesma.

### Medida da latência

- Os dois lados do teste rodam na mesma máquina, então o relógio é o mesmo. O tempo vai do evento
  saindo do compositor A até ele entrar no B (o carimbo de tempo dentro do evento).
- No par de computadores reais, a medida usa o relógio do PTP ou o NTP local, e mostra o erro do
  relógio junto do resultado.

## Riscos

- **Firewall e redes de visitante** (isolamento entre aparelhos): as Preferências mostram o
  motivo quando um aparelho não aparece ("a rede não deixa os aparelhos se verem").
- **Atalhos do sistema no outro lado** (Exposé, trocar de app): eles vão para o outro Glove, menos
  o Super+Esc.
- **Jogos em tela cheia** deste lado: a borda não leva a seta embora enquanto um jogo prende o
  mouse.
