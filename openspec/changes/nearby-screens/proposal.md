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
2. **Ver e controlar a tela de outro Glove, sob demanda.**
   - Durante o controle pela borda (`nearby-devices`, etapa 2), o Glove controlado pergunta ao controlador se ele quer
     receber a tela.
     - Recusar ou ignorar deixa só o teclado e o mouse, sem vídeo.
     - Aceitar transmite a tela real do controlado pelo codificador da etapa 1. A tela é
       capturada direto, sem criar um monitor espelhado, que gastaria mais e mexeria no layout
       das janelas.
   - O controlador pode devolver a tela a qualquer momento e seguir só no teclado e no mouse.
   - Só entre aparelhos Glove, ou com um agente do Glove do outro lado.

**Confiança por nível.** A lista de pareados é uma só para tudo, mas não vale igual:
- um aparelho de confiança reconecta sozinho como monitor virtual;
- ver a tela ou controlar outro Glove pede confirmação no lado controlado a cada sessão, mesmo
  entre pareados. Um aviso fixo fica na barra enquanto a sessão durar;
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
  - sem o aceite no lado controlado, nenhum quadro sai: o `tcpdump` não mostra fluxo de vídeo;
  - devolver a tela encerra o vídeo em menos de 1 s, e o teclado e o mouse continuam.

## Impact

- Compositor: a saída virtual, a captura das saídas na GPU e a entrega dos quadros ao codificador (NVENC ou VA-API).
- `glove-nearby`: o vídeo (WebRTC) e a página do navegador. Preferências ▸ Monitores e o ícone de monitor da barra.
