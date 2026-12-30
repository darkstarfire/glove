## 1. Medição
- [x] 1.1 A bancada no `glove-nearby` (`tools/lab.py`): dois computadores de mentira (espaços de rede próprios, ligados por
      um cabo virtual, sem root e sem tocar na rede de verdade), com `netem` e a escuta do que passa no cabo.
- [x] 1.2 O cliente falso: outra chave com o mesmo nome, o intermediário no pareamento, e um não pareado.

## 2. Etapa 1: encontrar e parear
- [x] 2.1 `glove-nearby`: a chave e o certificado do aparelho; o anúncio e a busca `_glove._udp`; o QUIC só com chaves
      conhecidas; "Quem pode me encontrar"; o socket local.
- [x] 2.2 O pareamento com compromisso (design), a confirmação nos dois lados, a lista dos pareados, Esquecer e o aviso de "a
      chave mudou".
- [x] 2.3 Preferências ▸ Aparelhos por Perto: a lista, Parear, Esquecer, "Quem pode me encontrar" e o aviso do firewall. O
      pedido que chega abre a janela do código.
- [x] 2.4 O pacote, o início com a sessão só quando é preciso, e a versão fixada no Glove.
- [x] 2.5 As metas da descoberta e do pareamento na bancada; sessão oculta; Ajuda (pt e en), traduções e a versão.
- [x] 2.6 Dois computadores de verdade, com o mantenedor (0.16.0-teste.37: encontrados e pareados).

## 3. Etapa 2: um teclado e um mouse para todos
- [x] 3.1 Preferências ▸ Aparelhos por Perto: os quatro lugares em volta deste computador; o outro lado aprende o oposto.
- [x] 3.2 Compositor: a borda com empurrão, esconder a seta, parar de entregar a entrada e mandá-la pelo socket.
- [x] 3.3 Compositor do outro lado: injetar no caminho de entrada, com o layout de lá, e a seta entrando pela borda oposta.
- [x] 3.4 A posição acumulada nos datagramas; as teclas, os botões e a rolagem no fluxo confiável.
- [x] 3.5 A segurança: a pulsação de 250 ms e a volta em 1 s; soltar tudo ao perder a conexão; Super+Esc; o bloqueio e as janelas de
      senha do outro lado só com a opção ligada.
- [x] 3.6 As metas: latência, `netem` sem tecla presa, despertares; dois computadores reais; Ajuda, traduções e a versão.
      (Feito: 1,4 ms no 99º percentil na rede de mentira; 10 mil eventos com 20 ms e 1% de perda sem tecla presa nem clique fora do
      lugar; em repouso nada chega ao compositor; Ajuda e traduções. Nos dois computadores reais: funcionou, teste.38.)
- [x] 3.7 A força na borda (20 a 120 pontos), a caixa que desliga cada borda e um atalho para cada computador, todos de cada
      computador (pedido do mantenedor, 2026-12-30).

## 4. Etapa 3: enviar arquivos
- [x] 4.1 O pedido, o aceite e os fluxos por arquivo; gravar em `Downloads/.glove-partial/`, e mover para
      Downloads. (A integridade é a do TLS 1.3; a bancada compara os SHA-256.)
- [ ] 4.2 (Feito: o menu, o pedido, o progresso e o cancelamento. Falta: a barra lateral e "Aceitar sem perguntar".) Arquivos: "Enviar para" no menu e arrastando para o aparelho na barra lateral. O aviso de quem
      recebe, o progresso, a velocidade e o cancelamento nas duas pontas. "Aceitar sem perguntar" para os
      pareados.
- [ ] 4.3 O servidor do protocolo do LocalSend (enviar e receber com o celular).
- [ ] 4.4 Verificar as metas dos arquivos (1 GB, `iperf3`, cancelar no meio, LocalSend). Ajuda e a versão
      do Glove OS.
- [ ] 4.5 Arrastar um arquivo pela borda da etapa 2.

## 5. Etapa 4: área de transferência compartilhada
- [x] 5.1 O compositor manda ao `glove-nearby` o que foi copiado (texto, imagem e a lista de arquivos), e o
      outro lado oferece isso como a área de transferência dele, lendo sob demanda. Só com os dois
      desbloqueados.
- [x] 5.2 A opção nas Preferências. Verificar no teste de copiar e colar e no `tcpdump`. A versão do Glove
      OS.
