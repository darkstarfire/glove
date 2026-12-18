## 1. Medição

- [ ] 1.1 Bancada `#[ignore]` no `glove-recorder`: 10 s de quadros NV12 1920×1080 que mudam, por um codificador
  escolhido; CPU do ffmpeg (getrusage dos filhos), duração pelo ffprobe; relatório no stderr.
- [ ] 1.2 Rodar a bancada com x264 (antes) e guardar os números no fim deste arquivo.

## 2. Placas e sondagem

- [ ] 2.1 `gpus()` pelo sysfs (fabricante, driver, nó de render) e os candidatos por placa; testes com sysfs falso.
- [ ] 2.2 Sonda NV12 1280×720 por (codificador, formato) e o cache com chave (ffmpeg, kernel, driver NVIDIA, placas);
  testes do cache (chave igual não sonda; chave diferente sonda de novo).
- [ ] 2.3 Escolha ordenada (Automático, Placa de vídeo, Processador; formato fora da lista → H.264), escala de
  qualidade por codificador, NV12 direto ao NVENC; testes da escolha e dos argumentos.

## 3. Ajustes e painel

- [ ] 3.1 `RecordingSettings` em `~/.config/glove/screen-recording.toml` (modo, áudio, codificador, formato,
  qualidade, fps, ponteiro), com padrão e testes.
- [ ] 3.2 Painel: as opções novas, "Verificando a placa…" e o codificador escolhido; salva ao gravar; en.po.
- [ ] 3.3 Compositor: fps e ponteiro dos ajustes (também nos atalhos sem painel), `build_extra_elements` com `cursor`.

## 4. Queda da placa e disco

- [ ] 4.1 Trechos guardados quando a placa cai e a junção num arquivo só ao parar; teste da junção.
- [ ] 4.2 Espaço em disco: recusa com < 1 GiB, para com < 300 MiB; teste com a pasta num tmpfs pequeno.

## 5. Ajuda e verificação

- [ ] 5.1 Ajuda da Gravação de tela (pt e en): opções, a placa primeiro, um arquivo só, espaço em disco.
- [ ] 5.2 Bancada com VA-API no Intel: metas da spec (CPU ≤ 40% do x264, duração ±0,5 s, cache < 50 ms).
- [ ] 5.3 Sessão oculta: gravação pelo compositor com VA-API e com o processador, custo por quadro comparado (±10%),
  60 fps, sem ponteiro; capturas do painel nos temas claro e escuro.
- [ ] 5.4 Testes do workspace, i18n sem faltas, versão publicada; PLANO 44.1 marcado.
