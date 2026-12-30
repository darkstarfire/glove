## Contexto

O monitor virtual já existe no compositor (`crates/compositor/src/virtual_head.rs`, até 4096 pontos de lado, 60 Hz), usado pelo portal
de compartilhamento de tela. As imagens dele saem hoje pela memória comum (`screencast.rs`); aqui elas ficam na placa.

## Medição no ThinkPad (29/12/2026)

T14 Gen 1, Ryzen 5 PRO 4650U (Vega 6), na bateria, Mesa 25.0.7, `ffmpeg` com VA-API, um quadro por vez (sem fila), uma
página com texto e janelas rolando:

| | por quadro | quadros por segundo |
|---|---|---|
| comprimir 1080p, H.264, 20 Mbit/s | 4,1 ms | 247 |
| comprimir 4K, H.264, 50 Mbit/s | 14,7 ms | 68 |
| comprimir 4K, HEVC, 40 Mbit/s | 14,9 ms | 67 |
| descomprimir 1080p, H.264 | 2,8 ms | |
| descomprimir 4K, HEVC | 8,7 ms | |

- O 4K cabe em 60 quadros por segundo (16,7 ms), mas quase sem folga, e a placa também desenha a mesa. Os níveis de mais
  qualidade não cabem (18 a 37 ms).
- O Wi-Fi do ThinkPad até o roteador: 2,7 ms de ida e volta em média, 4,8 ms no pior de 50, sem perda.
- **Falta medir:** a compressão no Xeon, o atraso e a vazão entre os dois, a nitidez do texto e o consumo da bateria.

### O caminho inteiro, um quadro por vez

Subir a imagem, comprimir, descomprimir e ler de volta, na mesma placa, a 60 por segundo (mediana e percentil 95):

| | comprimir | descomprimir e ler | tudo |
|---|---|---|---|
| 1080p HEVC, 15 Mbit/s | 5,4 / 5,8 ms | 8,9 / 9,8 ms | 14,9 / 15,7 ms |
| 1080p H.264, 20 Mbit/s | 9,3 / 9,6 ms | 8,4 / 9,4 ms | 18,3 / 19,4 ms |
| 4K HEVC, 40 Mbit/s | 16,1 / 16,5 ms | 29,8 / 30,6 ms | 48,3 / 49,2 ms |

- No uso real cada ponta faz só a sua metade, em placas diferentes, e o quadro descomprimido não volta para a memória comum.
- O **4K a partir do ThinkPad** fica no limite dos 16,7 ms por quadro: contar com 30 a 60 quadros por segundo, e não com 60 fixos.
- O **comando** `ffmpeg` com canos (como o gravador usa) atrasou de 1 a 9 **segundos** neste teste: ele junta quadros.

### No Xeon (GTX 1080, driver 580), com `glove-nearby-screen --measure`

| | comprimir | descomprimir e ler |
|---|---|---|
| 1080p HEVC | 3,8 ms | 2,3 ms |
| 4K HEVC | 14,8 ms | 7,7 ms |

O mesmo comando no ThinkPad deu 7 a 10 ms e 10 ms em 1080p, e 21 ms e 32 ms em 4K (texto rolando na tela inteira): o 4K que sai dele fica
perto de 45 quadros por segundo quando tudo muda.

## Decisões

- **O vídeo num programa à parte, `glove-nearby-screen`**, sem as chaves do pareamento: é ele que lê dados de vídeo da rede.
- **O compositor só entrega a mesa a ele com a seta do outro computador aqui e a permissão dada** (`Glove::nearby_shows`), e a tira na hora
  em que uma das duas acaba. Um programa qualquer que o chame não consegue nada.
- **Primeiro os quadros vão pela memória comum**, já em NV12 pela placa (1,5 byte por ponto), porque serve às três marcas. O
  caminho sem cópia fica para depois de medir o conjunto.

- **A biblioteca `libavcodec` direto, e não o comando `ffmpeg`.** A escolha da placa e do codificador continua a do `glove-recorder`.
- **HEVC primeiro**, H.264 quando um dos dois lados não o tem: em 1080p o HEVC comprimiu mais depressa e com menos dados.

- **Compressão na placa, por VA-API (AMD e Intel) e NVENC (NVIDIA), sem fila e sem quadros B.** Nunca no processador.
- **O Glove OS passa a trazer o `mesa-va-drivers`.** Ele não vem hoje, e sem ele a placa AMD não comprime nem descomprime
  vídeo.
- **Só vai quadro quando algo mudou.** Uma mesa parada não gasta rede nem placa. Depois de parada, um quadro de mais qualidade
  acerta o texto.
- **Se não couber, a taxa de quadros cai antes da resolução**: 4K a 30 é melhor para ler que 1080p esticado. A resolução só cai se
  a rede não der conta.
- **O vídeo vai pela ligação QUIC dos pareados**, num fluxo só, com menos prioridade que as teclas. Um fluxo por quadro não ajudaria:
  cada quadro precisa do anterior. O atraso é evitado de outro jeito: quem mostra pede cada quadro, com no máximo 3 a caminho, e quem
  envia só o faz na hora, da mesa como ela está. Rede lenta dá menos quadros, e não quadros velhos; se demorarem, a taxa cai.
- **A seta não vai no vídeo: quem tem o mouse a desenha** (`far_arrow.rs`). No uso real em 4K, com a seta dentro do vídeo, o ThinkPad
  mandava de 10 a 32 quadros por segundo e a seta esperava por eles. Agora ela anda na hora, e mover só a seta não gera quadro. O
  computador que é visto faz a mesma conta com os mesmos passos do mouse, e só fala quando a seta de lá MUST aparecer diferente: outra
  forma, ou um lugar a que não chegou. O cursor que um app desenha vai como imagem pequena (até 128 × 128 e 6 KB). O de espera, um
  grande demais e o zoom do Acesso Universal ficam no vídeo, como antes.
- **As duas mesas deslizam juntas** (`far_slide.rs`), como se estivessem lado a lado: a do outro computador MUST entrar pelo lado em
  que ele está, e sair por ele na volta. Dura 350 ms, começa no primeiro quadro do vídeo, segue "Reduzir efeitos" e a seta vai com
  a mesa em que está. Voltar no meio continua de onde parou. Com a tela bloqueada não há movimento: o bloqueio aparece na hora.
- **No computador controlado, a mesa sai na direção de quem a assume** (`far_leave.rs`), e não some de repente: com quem controla à
  esquerda, ela MUST sair pela esquerda e voltar por ela. Como a mesa toma na hora o tamanho do outro monitor, o que sai é uma foto
  dela como estava; o que volta é a mesa de verdade. Com a tela bloqueada, o bloqueio aparece na hora.
- **A pessoa escolhe a resolução da imagem**, para cada computador, em quem controla: a do monitor (como vem), 1440, 1080 ou 720
  linhas, e nunca mais do que o monitor tem. (Antes era uma caixa, "mais fluida", só para 4K; quem a tinha marcada fica com 1440.)
  A escala cai junto, até 1: enquanto dá, a mesa tem o mesmo espaço (4K em 1,5 vira 2560 × 1440 em 1); daí para baixo ela tem menos
  espaço e aparece ampliada, com o texto legível. O serviço diz ao compositor o tamanho dela em pontos (`room`), e a seta
  MUST cair no mesmo lugar da mesa, qualquer que seja a resolução. Comprimir leva 17 ms em 4K e 9 em 1440 no ThinkPad (os registros
  do mantenedor, 2026-12-30), e em 4K ele não passa de umas 32 imagens por segundo.
- **Uma versão antiga do outro lado** não conhece o pedido e só fecha aquele fluxo: o teclado e o mouse continuam.
  As teclas têm prioridade.

## Riscos

- A placa integrada desenhando e comprimindo 4K ao mesmo tempo: medir com a mesa em uso antes de prometer 60.
- A tampa fechada suspende o ThinkPad: enquanto a mesa dele é usada de outro lugar, ele não suspende.
- Reorganizar as janelas para outro tamanho e voltar: alguns apps não voltam ao tamanho exato sozinhos; o compositor guarda o de antes.
