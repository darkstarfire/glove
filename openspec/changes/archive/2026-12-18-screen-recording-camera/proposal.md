## Why

O usuário quer aparecer na gravação de tela: a webcam numa bolha por cima da tela, com o tamanho e o formato
que ele escolher (de cantos vivos até redonda) e no lugar que ele quiser, arrastando com o mouse — como nos
gravadores de tutorial. Hoje o Glove não tem nada de câmera (etapa 44.4 da Fase 44, adiantada a pedido).

## What Changes

- Painel ⇧⌘5 ganha a seção Câmera: Mostrar a câmera; qual câmera (quando há mais de uma); Largura e Altura
  (deslizadores); Cantos, de vivos a redonda (deslizador); Espelhar. Tudo lembrado com as outras escolhas.
- Com Mostrar a câmera marcado, a bolha da câmera aparece ao vivo na tela enquanto o painel está aberto (para
  posicionar e ajustar antes de gravar) e durante a gravação, e some quando a gravação para. Mudar os deslizadores
  muda a bolha na hora.
- Clicar e arrastar a bolha a leva para qualquer lugar, em qualquer monitor; o lugar fica guardado.
- A bolha é desenhada pela placa de vídeo (a imagem da câmera vira textura, recortada para preencher a bolha sem
  deformar e arredondada por um programa da placa) e entra na gravação porque faz parte da tela.
- Ajuda (pt e en).

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `screen-recording`: a câmera na gravação de tela.

## Impact

- `crates/recorder`: lista de câmeras (V4L2) e os ajustes da câmera em `RecordingSettings`.
- `crates/screenrec`: seção Câmera; salva a cada mudança.
- `crates/compositor`: módulo novo `camera.rs` (captura por `ffmpeg -f v4l2` numa thread, textura, bolha,
  arrastar); desenho em `render.rs`; clique e movimento em `input.rs`.
- Sem pacotes novos (ffmpeg já instalado; V4L2 é do kernel).

## Fora do escopo

- Gravar só a câmera ("Nova gravação de vídeo"), sombras e molduras, trocar a câmera de lugar por atalho,
  decodificar o MJPEG na placa (fica a decodificação pelo ffmpeg, fora do quadro), efeitos (desfoque do fundo).
