## 1. Medição

- [x] 1.1 Bancada `#[ignore]` no `glove-recorder`: 10 s de quadros NV12 1920×1080 que mudam, por um codificador
  escolhido; CPU do ffmpeg (getrusage dos filhos), duração pelo ffprobe; relatório no stderr.
- [x] 1.2 Rodar a bancada com x264 (antes) e guardar os números no fim deste arquivo.

## 2. Placas e sondagem

- [x] 2.1 `gpus()` pelo sysfs (fabricante, driver, nó de render) e os candidatos por placa; testes com sysfs falso.
- [x] 2.2 Sonda NV12 1280×720 por (codificador, formato) e o cache com chave (ffmpeg, kernel, driver NVIDIA, placas);
  testes do cache (chave igual não sonda; chave diferente sonda de novo).
- [x] 2.3 Escolha ordenada (Automático, Placa de vídeo, Processador; formato fora da lista → H.264), escala de
  qualidade por codificador, NV12 direto ao NVENC; testes da escolha e dos argumentos.

## 3. Ajustes e painel

- [x] 3.1 `RecordingSettings` em `~/.config/glove/screen-recording.toml` (modo, áudio, codificador, formato,
  qualidade, fps, ponteiro), com padrão e testes.
- [x] 3.2 Painel: as opções novas, "Verificando a placa…" e o codificador escolhido; salva ao gravar; en.po.
- [x] 3.3 Compositor: fps e ponteiro dos ajustes (também nos atalhos sem painel), `build_extra_elements` com `cursor`.

## 4. Queda da placa e disco

- [x] 4.1 Trechos guardados quando a placa cai e a junção num arquivo só ao parar; teste da junção.
- [x] 4.2 Espaço em disco: recusa com < 1 GiB, para com < 300 MiB; teste pelo limite (`conferir_espaco` com o mínimo
  maior que o livre), já que montar um tmpfs pequeno exige root.

## 5. Ajuda e verificação

- [x] 5.1 Ajuda da Gravação de tela (pt e en): opções, a placa primeiro, um arquivo só, espaço em disco.
- [x] 5.2 Bancada com VA-API no Intel: metas da spec (CPU ≤ 40% do x264, duração ±0,5 s, cache < 50 ms).
- [x] 5.3 Sessão oculta: gravação pelo compositor com VA-API e com o processador, custo por quadro comparado (±10%),
  60 fps, sem ponteiro; capturas do painel nos temas claro e escuro.
- [x] 5.4 Testes do workspace, i18n sem faltas, versão publicada; PLANO 44.1 marcado.

## Medições (18/12/2026, Intel Alder Lake-P UHD, VA-API; 1920×1080, 10 s, quadros que mudam)

| Codificador | fps | CPU do ffmpeg | Quadros no arquivo | Duração |
|---|---|---|---|---|
| x264 (gravação ultrafast) | 30 | 7,43 s | 300/300 | 10,00 s |
| VA-API H.264 | 30 | 1,87 s (25%) | 302/300 | 10,07 s |
| VA-API HEVC | 30 | 1,91 s (26%) | 300/300 | 10,00 s |
| x264 | 60 | 14,60 s | 603/600 | 10,05 s |
| VA-API H.264 | 60 | 4,13 s (28%) | 602/600 | 10,03 s |
| VA-API HEVC | 60 | 4,24 s (29%) | 603/600 | 10,05 s |

- Meta CPU ≤ 40% do x264: cumprida (25–29%). Duração ±0,5 s: cumprida. Leitura do cache: < 50 ms (teste).
- Defeito antigo achado pela bancada: sem `-r` na saída, o FFmpeg usava os 25 fps padrão da entrada crua e
  descartava o resto (toda gravação saía a 25 fps). Agora a saída é CFR nos fps escolhidos.
- Sessão oculta (llvmpipe): custo de captura por quadro do compositor 21,09 ms (VA-API) × 21,92 ms (processador),
  4% de diferença (meta ±10%); o valor absoluto é do llvmpipe. Gravação HEVC 60 fps saiu com a tag hvc1; queda do
  ffmpeg da placa no meio (morto à mão): a gravação seguiu pelo processador, o tempo na barra continuou, e ao parar
  ficou um arquivo só de 84,3 s com o nome do primeiro trecho. O atalho sem painel usou os ajustes guardados.
  Painel conferido nos temas Clássico, Moderno e Moderno escuro.
- Fica para o hardware do usuário: NVENC na GTX 1080 e o ponteiro (na sessão oculta o cursor é do Xvfb, não do
  Glove, então não aparece em nenhum vídeo).
