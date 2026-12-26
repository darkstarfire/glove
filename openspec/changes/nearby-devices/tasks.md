## 1. Medição
- [ ] 1.1 Duas sessões ocultas com HOME próprio na mesma máquina (`tools/nearby-pair.sh`), mais o cliente
      falso: outro certificado, código errado e não pareado.
- [ ] 1.2 Os testes das metas:
      - descoberta (com `avahi-browse`);
      - 1 GB com SHA-256 e a comparação com o `iperf3`;
      - 10 mil eventos com `netem`, contando os "apertou" e os "soltou";
      - a latência da entrada (percentis);
      - `tcpdump` sem texto em claro;
      - os despertares do compositor parado.

## 2. Etapa 1: aparelhos por perto e pareamento
- [ ] 2.1 `glove-nearby`:
      - a chave Ed25519 e o certificado do aparelho;
      - o anúncio e a busca `_glove._tcp` (mdns-sd);
      - o QUIC (quinn e rustls) com o pinning;
      - o socket local para o compositor e as Preferências.
- [ ] 2.2 O pareamento: o código de 6 dígitos tirado dos dois certificados, a confirmação nos dois lados, a
      lista dos pareados e o aviso de "a chave mudou".
- [ ] 2.3 Preferências ▸ Aparelhos por Perto: a lista, Parear e Esquecer, e "Deixar os outros me acharem"
      (Ninguém, Só os pareados, Todos). O aviso de firewall e de rede isolada.
- [ ] 2.4 Verificar as metas da descoberta e do pareamento (cliente falso). Ajuda, traduções e a versão do
      Glove OS.

## 3. Etapa 2: enviar arquivos
- [ ] 3.1 O pedido, o aceite e os fluxos por arquivo; gravar em `Downloads/.glove-partial/`, conferir o
      SHA-256 e mover para Downloads.
- [ ] 3.2 Finder: "Enviar para" no menu e arrastando para o aparelho na barra lateral. O aviso de quem
      recebe, o progresso, a velocidade e o cancelamento nas duas pontas. "Aceitar sem perguntar" para os
      pareados.
- [ ] 3.3 O servidor do protocolo do LocalSend (enviar e receber com o celular).
- [ ] 3.4 Verificar as metas dos arquivos (1 GB, `iperf3`, cancelar no meio, LocalSend). Ajuda e a versão
      do Glove OS.

## 4. Etapa 3: área de transferência compartilhada
- [ ] 4.1 O compositor manda ao `glove-nearby` o que foi copiado (texto, imagem e a lista de arquivos), e o
      outro lado oferece isso como a área de transferência dele, lendo sob demanda. Só com os dois
      desbloqueados.
- [ ] 4.2 A opção nas Preferências. Verificar no teste de copiar e colar e no `tcpdump`. A versão do Glove
      OS.

## 5. Etapa 4: um teclado e um mouse para os dois
- [ ] 5.1 Preferências ▸ Monitores: o aparelho pareado como uma tela a mais, de que lado ele fica e o
      alinhamento.
- [ ] 5.2 Compositor: a borda virtual, esconder a seta e parar de entregar a entrada, mandar os eventos
      relativos e as teclas (evdev) pelo socket, e não cruzar com um jogo prendendo o mouse.
- [ ] 5.3 Compositor do outro lado: injetar os eventos no caminho de entrada (o layout de teclado de lá),
      com a seta entrando pela borda certa.
- [ ] 5.4 Segurança:
      - a pulsação a cada 250 ms e a volta em 1 s;
      - soltar as teclas e os botões ao perder a conexão;
      - Ctrl+Alt+Esc;
      - a tela de bloqueio do outro lado só com a opção ligada.
- [ ] 5.5 Arrastar um arquivo de uma tela para a outra, pela etapa 2.
- [ ] 5.6 Verificar as metas da entrada: latência, `netem` sem tecla presa e despertares. A medida em dois
      computadores reais. Ajuda "Aparelhos por Perto" (pt e en), traduções e a versão do Glove OS.
