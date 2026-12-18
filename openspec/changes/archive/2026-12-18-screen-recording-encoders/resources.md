# Fontes de referência

- FFmpeg — documentação dos codificadores (opções de `h264_nvenc`/`hevc_nvenc`/`av1_nvenc`, `*_vaapi`, `*_qsv`,
  `libx264`): https://ffmpeg.org/ffmpeg-codecs.html
- FFmpeg — aceleração por hardware (VA-API, NVENC, QSV; `-vaapi_device`, `hwupload`):
  https://trac.ffmpeg.org/wiki/Hardware/VAAPI e https://trac.ffmpeg.org/wiki/HWAccelIntro
- NVIDIA — matriz de suporte do NVENC por geração (Pascal/GTX 1080: H.264 e HEVC, sem AV1):
  https://developer.nvidia.com/video-encode-and-decode-gpu-support-matrix-new
- Linux — identificação das placas por sysfs (`/sys/class/drm/renderD*/device/{vendor,driver}`):
  https://www.kernel.org/doc/html/latest/gpu/drm-uapi.html
- IDs PCI de fabricante: NVIDIA 0x10de, AMD 0x1002, Intel 0x8086 (https://pci-ids.ucw.cz/).

# Ferramentas de verificação

- `ffprobe` (duração, codec e formato dos arquivos gravados) — juiz independente dos testes.
- `getrusage(RUSAGE_CHILDREN)` / `/proc/<pid>/stat` para o tempo de CPU do ffmpeg na bancada.
- O registro `gravação: N tiques … captura média X ms, pior Y ms` do compositor, para o custo por quadro.
- Hardware de teste: este computador (Intel Alder Lake-P UHD, VA-API: H.264 e HEVC, AV1 recusado) e o PC do
  usuário (Xeon + GTX 1080, NVENC H.264/HEVC) — o NVENC é conferido pelo usuário.
