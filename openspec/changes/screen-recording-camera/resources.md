# Fontes de referência

- V4L2 — `VIDIOC_QUERYCAP`, `struct v4l2_capability`, `V4L2_CAP_VIDEO_CAPTURE`:
  https://www.kernel.org/doc/html/latest/userspace-api/media/v4l/vidioc-querycap.html
- FFmpeg — entrada `v4l2` (`-input_format mjpeg`, `-video_size`, `-framerate`):
  https://ffmpeg.org/ffmpeg-devices.html#video4linux2_002c-v4l2
- FFmpeg — fonte de teste `testsrc2` (lavfi), usada no lugar da câmera na sessão oculta:
  https://ffmpeg.org/ffmpeg-filters.html#allrgb_002c-allyuv_002c-color_002c-colorchart_002c-colorspectrum_002c-haldclutsrc_002c-nullsrc_002c-pal75bars_002c-pal100bars_002c-rgbtestsrc_002c-smptebars_002c-smptehdbars_002c-testsrc_002c-testsrc2_002c-yuvtestsrc
- Smithay — `TextureRenderElement`, `ImportMem` (envio da imagem para a placa).

# Ferramentas de verificação

- Sessão oculta (Xvfb + winit) com `GLOVE_CAMERA_TEST=1` (a câmera vira `testsrc2`), capturas de tela e quadros
  extraídos do vídeo gravado com `ffmpeg -ss … -frames:v 1`.
- Registro de custo por quadro da gravação e `GLOVE_PROF`; CPU do ffmpeg da câmera por `/proc/PID/stat`.
- A câmera real (ACER HD deste computador e a do usuário): teste do usuário.
