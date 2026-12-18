## Context

Ver a proposta e `resources.md`. A miniatura da captura (`shot_thumb.rs`) é o modelo de peça arrastável desenhada
pelo compositor; `cantos.rs` já arredonda texturas na placa com qualquer raio.

## Decisions

1. **Captura.** Uma thread roda `ffmpeg -f v4l2 -input_format mjpeg -video_size 1280x720 -framerate 30 -i DEV
   -vf scale='min(960,iw)':-2 -f rawvideo -pix_fmt rgba -` (sem os ajustes, se a câmera recusar) e lê quadros
   inteiros do stdout para um quadro compartilhado, avisando o compositor (canal do calloop) a cada quadro. O
   tamanho vem de `ffprobe`-free: lido da primeira linha `Stream … WxH` do stderr. A decodificação do MJPEG fica
   no processador, fora do quadro (nice 10); levá-la à placa fica para depois.
   `GLOVE_CAMERA_TEST=1` troca a câmera por `-f lavfi -i testsrc2=size=1280x720:rate=30` (testes sem ligar a câmera).
2. **Câmeras.** `glove_recorder::cameras()` percorre `/dev/video*` e pergunta `VIDIOC_QUERYCAP`: só entram os que
   têm `V4L2_CAP_VIDEO_CAPTURE` em `device_caps` (os nós de metadados ficam de fora); nome do campo `card`.
3. **Bolha.** O quadro novo vai para uma `GlesTexture` (`import_memory`, reaproveitada com `update_memory` enquanto
   o tamanho não muda) e vira `TextureRenderElement` com `src` recortado no centro para a proporção da bolha
   (cobrir sem deformar), `Transform::Flipped` para espelhar, envolto em `cantos::Rounded` com os quatro cantos e
   raio = Cantos × metade do menor lado. Vai por cima de tudo, logo abaixo do ponteiro, em cada monitor que a
   bolha cruza (também nas cenas da gravação).
4. **Quando aparece.** Um timer de 250 ms no compositor (só enquanto `camera` está ligada nos ajustes ou a bolha
   existe) relê os ajustes quando o arquivo muda e decide: ligada e (painel aberto ou gravando) → bolha e câmera;
   senão → solta a câmera. O painel salva os ajustes a cada mudança.
5. **Arrastar.** Botão esquerdo dentro da bolha começa o arrasto (o clique não vai à janela); o movimento leva a
   bolha, presa dentro da união dos monitores; ao soltar, a posição (lógica global) vai para os ajustes — o
   painel relê a posição do arquivo antes de salvar, para não desfazer o arrasto.
6. **Ajustes.** `RecordingSettings` ganha `camera`, `camera_device`, `camera_width`, `camera_height`,
   `camera_corners` (0–100), `camera_mirror`, `camera_x`, `camera_y` (`None` = canto de baixo à direita).

## Medição (quem julga)

- Sessão oculta com a fonte de teste: capturas da bolha (quadrada, redonda, retangular, espelhada), arrasto entre
  pontos e para fora da tela (presa dentro), quadro do vídeo gravado com a bolha, câmera solta ao fechar o painel
  (processo ffmpeg da câmera some).
- Custo por quadro com a bolha (registro da gravação) comparado sem a bolha; CPU do ffmpeg da câmera.

## Risks / Trade-offs

- Decodificar MJPEG 1280×720 a 30 fps no processador custa uns poucos % de um núcleo; aceitável nesta etapa.
- Câmeras que não aceitam 1280×720 MJPEG abrem no modo padrão delas (pode ser YUYV 640×480).
