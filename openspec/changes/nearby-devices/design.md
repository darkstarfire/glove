## Contexto

As fontes ficam em `resources.md`. Este é o desenho de cada peça e de como as metas são medidas.

## Decisões

### Um serviço, `glove-nearby`, e o compositor só para a entrada

- O `glove-nearby` (binário do `glove-apps`, iniciado pela sessão) faz o mDNS, o pareamento, as
  transferências e a área de transferência. Ele cai e volta sem levar o compositor junto.
- O compositor faz só o que precisa estar no caminho da entrada: a borda virtual, a captura e a
  injeção. Ele conversa com o `glove-nearby` por um socket Unix no `XDG_RUNTIME_DIR`, e os
  eventos de entrada passam por esse socket sem cópia de dados grandes.
- **Por quê:** a rede nunca segura o quadro, e um erro na rede não derruba a sessão.

### Descoberta: mDNS e DNS-SD, `_glove._tcp`

- O anúncio tem o nome do computador, o modelo do ícone, a versão do protocolo e a impressão
  digital da chave do aparelho (os 8 primeiros bytes do SHA-256). Não leva o nome do usuário nem
  o e-mail.
- Biblioteca mdns-sd, em Rust puro. Ela convive com o Avahi na porta 5353. **Quem julga:**
  `avahi-browse`, que é independente do código novo.

### Pareamento: código de 6 dígitos e chaves guardadas

- Cada aparelho tem um par de chaves Ed25519, criado na primeira vez e guardado em
  `~/.local/share/glove/nearby/`. O certificado TLS é autoassinado com essa chave.
- **Ao parear:**
  1. os dois abrem um canal QUIC e trocam os certificados;
  2. os dois mostram um código de 6 dígitos tirado do hash dos dois certificados, e o usuário
     confirma nos dois lados que o código é o mesmo, como no Bluetooth;
  3. depois, cada lado aceita só o certificado guardado do outro (pinning).
- **Quem julga:** um cliente de teste com outro certificado é recusado pelos dois lados.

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

### Entrada: a borda virtual

- Preferências ▸ Monitores guarda de que lado do layout o outro Glove fica (esquerda, direita,
  em cima ou embaixo) e o alinhamento.
- **Ao cruzar a borda:**
  1. o compositor esconde a seta deste lado e mantém a posição;
  2. ele para de entregar a entrada aos apps daqui e manda pelo socket os movimentos relativos,
     os botões, a rolagem e as teclas (código evdev, sem o layout);
  3. o outro Glove injeta os eventos no seu próprio caminho de entrada, como se viessem de um
     mouse dele, com o layout de teclado dele.
- **Ao voltar:** a seta sai pela borda do outro lado, e a entrada volta para cá.
- **Segurança da entrada:**
  - uma pulsação a cada 250 ms. Sem resposta em 1 s, a entrada volta para cá, e o outro lado
    solta todas as teclas e botões que tinha apertados;
  - Ctrl+Alt+Esc sempre volta, e nunca vai para o outro lado;
  - a tela de bloqueio e a de senha do outro lado só aceitam a entrada remota se o usuário tiver
    ligado essa opção. O padrão é desligado.
- **Quem julga:** um teste que manda 10 mil eventos com `netem` (atraso e perda) confere que a
  contagem de "apertou" e "soltou" bate do outro lado.

### Medida da latência

- Os dois lados do teste rodam na mesma máquina, então o relógio é o mesmo. O tempo vai do evento
  saindo do compositor A até ele entrar no B (o carimbo de tempo dentro do evento).
- No par de computadores reais, a medida usa o relógio do PTP ou o NTP local, e mostra o erro do
  relógio junto do resultado.

## Riscos

- **Firewall e redes de visitante** (isolamento entre aparelhos): as Preferências mostram o
  motivo quando um aparelho não aparece ("a rede não deixa os aparelhos se verem").
- **Atalhos do sistema no outro lado** (Exposé, trocar de app): eles vão para o outro Glove, menos
  o Ctrl+Alt+Esc.
- **Jogos em tela cheia** deste lado: a borda não leva a seta embora enquanto um jogo prende o
  mouse.
