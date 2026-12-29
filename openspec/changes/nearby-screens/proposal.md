## Why

Separada da `nearby-devices` em 29/12/2026: é a parte mais difícil (vídeo codificado pela placa) e não é preciso dela
para usar um teclado e um mouse em dois computadores. Depende da `nearby-devices` pronta (o pareamento e a entrada).

## What Changes

1. **Monitor virtual: o celular, o tablet ou outro PC como uma tela a mais.** A ideia veio da
   análise de um app em Python de um amigo do mantenedor, revista em 27/12/2026.
   - O compositor cria uma saída virtual que vale como um monitor real: resolução, taxa,
     escala, rotação e posição (à esquerda, à direita ou espelhada).
     - A base existe: a saída de teste `fakeout` do compositor.
   - Cada quadro é desenhado na GPU e vai direto para o codificador de vídeo da placa, sem cópia
     para a CPU: NVENC na NVIDIA, VA-API na AMD e na Intel. Codificar na CPU não é aceito, pela
     regra de pintura na GPU.
   - O outro lado não instala nada:
     - o QR Code abre uma página no navegador, e o vídeo chega por WebRTC;
     - o toque e o mouse de lá voltam como ponteiro naquela tela;
     - outro Glove usa o mesmo caminho, sem navegador.
   - Preferências ▸ Monitores: criar, ajustar e encerrar a tela virtual, e os aparelhos de
     confiança.
   - O ícone de monitor que já existe na barra reúne as ações rápidas: o estado, mostrar o QR de
     novo, pausar e encerrar, e o atalho para as Preferências.
   - Quando o aparelho desconecta, as janelas daquela tela voltam para a principal. Um jogo em
     tela cheia nunca vai para a tela virtual sem o usuário pedir.
2. **Ver a mesa de outro Glove no monitor em que a pessoa está.** Revisto em 29/12/2026, com o mantenedor; vem antes do item 1,
   porque não precisa de navegador nem de WebRTC: usa a ligação dos dois Gloves.
   - Ao passar a seta pela borda (`nearby-devices`, etapa 2), a mesa do outro computador aparece no monitor de quem controla, e
     some quando a seta volta.
   - **A resolução e a escala são as do monitor de quem controla.** Do Xeon (4K), a mesa do ThinkPad é desenhada em 4K; do
     ThinkPad (1080p), a do Xeon é desenhada em 1080p. Nada é esticado nem encolhido: o controlado desenha a mesa nesse tamanho,
     num monitor virtual que toma o lugar dos reais, e as janelas voltam ao tamanho e ao lugar de antes no fim.
   - "Resolução do outro computador" espelha a tela real, para uma rede lenta.
   - O monitor do controlado fica apagado ou com o aviso "em uso por outro computador".
   - É uma opção de cada aparelho, desligada de início: com os dois monitores lado a lado, só o teclado e o mouse bastam.
   - Só entre aparelhos Glove.

**Confiança por nível.** A lista de pareados é uma só para tudo, mas não vale igual:
- um aparelho de confiança reconecta sozinho como monitor virtual;
- a mesa de um Glove só é mostrada em outro que a pessoa permitiu nele, um por um, mesmo entre pareados; de início,
  nenhum. (Não a cada sessão: a pessoa está no outro computador, longe do botão de aceitar.) Um aviso fixo fica na barra
  enquanto durar;
- o bloqueio de tela e as janelas de senha não são mostrados, a não ser com a opção que já vale para o teclado;
- "Esquecer" corta tudo na hora.

## Fora do escopo

- Ver ou controlar outro Glove pela internet: pede NAT, um servidor de encontro e outra análise de segurança.
- Jogos pela tela virtual: a latência do Wi-Fi não serve para isso.

## Pronto quando

- **Monitor virtual:**
  - um celular Android e um iPad, pelo navegador e sem app, mostram a tela a mais em 1920x1080 a
    60 quadros por segundo;
  - a latência do quadro, do compositor até a tela do aparelho, fica abaixo de 60 ms no
    percentil 95 em Wi-Fi de 5 GHz;
  - o uso de CPU do Glove com a tela virtual ligada sobe menos de 5% de um núcleo, porque a
    codificação é na GPU. Medido no PC (NVENC) e no L14 (VA-API);
  - desconectar o aparelho devolve as janelas à tela principal em menos de 1 s.
- **Tela de outro Glove:**
  - do ThinkPad (Vega 6) para um monitor 4K, 60 quadros por segundo no cabo; em 1080p, também no Wi-Fi de 5 GHz;
  - da tecla até o quadro na tela de quem controla, menos de 60 ms no percentil 95;
  - ao voltar, cada janela está no lugar e no tamanho de antes;
  - sem a permissão no lado controlado, nenhum quadro sai: o `tcpdump` não mostra fluxo de vídeo;
  - devolver a tela encerra o vídeo em menos de 1 s, e o teclado e o mouse continuam.

## Impact

- Compositor: a saída virtual, a captura das saídas na GPU e a entrega dos quadros ao codificador (NVENC ou VA-API).
- `glove-nearby`: o vídeo (WebRTC) e a página do navegador. Preferências ▸ Monitores e o ícone de monitor da barra.
