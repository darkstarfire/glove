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

## Decisões

- **Compressão na placa, por VA-API (AMD e Intel) e NVENC (NVIDIA), sem fila e sem quadros B.** Nunca no processador.
- **O Glove OS passa a trazer o `mesa-va-drivers`.** Ele não vem hoje, e sem ele a placa AMD não comprime nem descomprime
  vídeo.
- **Só vai quadro quando algo mudou.** Uma mesa parada não gasta rede nem placa. Depois de parada, um quadro de mais qualidade
  acerta o texto.
- **Se não couber, a taxa de quadros cai antes da resolução**: 4K a 30 é melhor para ler que 1080p esticado. A resolução só cai se
  a rede não der conta.
- **O vídeo vai pela ligação QUIC dos pareados**, num fluxo próprio por quadro, para um quadro perdido não segurar o seguinte.
  As teclas têm prioridade.

## Riscos

- A placa integrada desenhando e comprimindo 4K ao mesmo tempo: medir com a mesa em uso antes de prometer 60.
- A tampa fechada suspende o ThinkPad: enquanto a mesa dele é usada de outro lugar, ele não suspende.
- Reorganizar as janelas para outro tamanho e voltar: alguns apps não voltam ao tamanho exato sozinhos; o compositor guarda o de antes.
