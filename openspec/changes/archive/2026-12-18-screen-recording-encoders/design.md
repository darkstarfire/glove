## Context

O motor (`crates/recorder`) monta a linha do `ffmpeg` (vídeo NV12 pelo pipe, áudio pelo Pulse) e escolhe o
codificador pela lista `CANDIDATOS`, com o `libx264` em primeiro. O compositor (`gravar.rs`) captura a 30 fps fixos
e o painel (`crates/screenrec`) só manda `GRAVAR modo sistema microfone`. Fontes em `resources.md`.

## Goals / Non-Goals

Goals: placa primeiro com sondagem guardada; opções no painel e lembradas; um arquivo só depois de uma queda;
espaço em disco vigiado; metas medidas no Intel de referência. Non-goals: ver "Fora do escopo" na proposta.

## Decisions

1. **Placas pelo sysfs.** `gpus()` lê `/sys/class/drm/renderD*/device/vendor` e o nome do link `driver`
   (`nvidia`, `nouveau`, `amdgpu`, `radeon`, `i915`, `xe`). NVENC só é tentado com o driver `nvidia`; VA-API só
   nos nós de render de Intel/AMD (o VA-API da NVIDIA não codifica). QSV e V4L2 M2M ficam como reserva, depois.
2. **Sondagem guardada.** Para cada (codificador, formato) possível nas placas achadas, uma codificação de 10
   quadros NV12 1280×720 por `/dev/null` (a sonda atual usava RGBA 320×240, menor que o mínimo de alguns
   codificadores). O resultado vai para `~/.cache/glove/recorder-encoders.toml` com uma chave: primeira linha do
   `ffmpeg -version`, versão do kernel, `/proc/driver/nvidia/version` e a lista (nó, fabricante, driver). Chave
   igual = sem sondar. A primeira sondagem roda em thread no painel (mostra "Verificando a placa…") e, se ainda
   não houver cache, no início da gravação (já fora do loop).
3. **Ordem.** Automático: NVENC → VA-API → QSV → processador. Placa de vídeo: igual, mas sem processador
   (se nada funcionar, cai no processador e avisa). Processador: só x264 (H.264). Formato fora da lista da placa
   escolhida → H.264.
4. **Qualidade única.** Tabela (Alta/Média/Pequena): x264 CRF final 20/23/28 (gravação ultrafast CRF 18);
   NVENC `-rc vbr -cq` 21/25/30, preset p4; VA-API `-rc_mode CQP -qp` 21/25/30 (AV1 VA-API: `-qp` na escala 0–255,
   84/100/120); QSV `-global_quality` 21/25/30. O juiz desta etapa é o tamanho por minuto e a inspeção visual;
   uma medida objetiva (VMAF) fica para a 44.2.
5. **NV12 direto.** NVENC recebe `nv12` (sem `-pix_fmt yuv420p`); VA-API `-vf hwupload` com `nv12` na entrada.
6. **Ajustes.** `RecordingSettings` (serde/toml) em `~/.config/glove/screen-recording.toml`, lido e gravado pelo
   motor; o painel salva ao clicar em Gravar e o compositor lê ao começar (também nos atalhos sem painel). O
   comando `GRAVAR` não muda (o kit glove-ui não muda).
7. **Ponteiro e fps.** `RecordingRequest.fps` passa a vir dos ajustes (30/60) e o intervalo do compositor também;
   `build_extra_elements` ganha o parâmetro `cursor`, como o `build_elements`.
8. **Um arquivo só.** Quando a placa cai, o trecho antigo para numa thread cujo `JoinHandle<Encerramento>` fica na
   nova `Gravacao`. Ao parar: espera os trechos, para o atual e junta com o filtro `concat` do ffmpeg (vídeo e,
   se houve, áudio), recodificando com o x264 na qualidade escolhida, em prioridade mínima, para o nome do
   primeiro trecho; os outros são apagados. Falhou: ficam os trechos e o aviso diz.
9. **Disco.** `statvfs` da pasta antes de começar (< 1 GiB recusa) e a cada 5 s no tique (< 300 MiB para).

## Medição (quem julga)

- Testes de unidade da escolha com placas e sondas simuladas.
- Bancada `#[ignore]` (`GLOVE_RECORDER_BENCH=1 cargo test --release -p glove-recorder bench_ -- --ignored`):
  10 s de quadros NV12 1080p que mudam, com VA-API e com x264; CPU do ffmpeg por `getrusage(RUSAGE_CHILDREN)`,
  duração pelo `ffprobe`. Leitura do cache cronometrada.
- Sessão oculta: gravação real pelo compositor com VA-API (o nó de render do Intel funciona fora da tela), o
  registro de custo por quadro comparado com o processador; capturas do painel nos temas claro e escuro.

## Risks / Trade-offs

- A sondagem leva ~0,3 s por par: no máximo ~2 s na primeira vez, em thread, guardada depois.
- A tabela de qualidade é uma aproximação entre codificadores diferentes; aceitável nesta etapa.
- Juntar recodifica tudo (lento numa gravação longa), mas só acontece depois de uma queda da placa, que é rara.
