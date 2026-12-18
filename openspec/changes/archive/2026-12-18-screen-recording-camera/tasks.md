## 1. Medição

- [x] 1.1 Fonte de teste `GLOVE_CAMERA_TEST=1` e o roteiro da sessão oculta (capturas, quadro do vídeo, processo da
  câmera), antes do código da bolha.

## 2. Motor

- [x] 2.1 `cameras()` por `VIDIOC_QUERYCAP`; teste com a câmera deste computador listada sem abrir o vídeo.
- [x] 2.2 Ajustes da câmera em `RecordingSettings` (limites, padrão); testes.

## 3. Compositor

- [x] 3.1 `camera.rs`: captura em thread (v4l2 ou teste), quadro compartilhado, aviso ao loop; soltar a câmera.
- [x] 3.2 Bolha: textura, recorte central, espelho, cantos pelo `cantos::Rounded`, por cima de tudo em cada monitor.
- [x] 3.3 Quando aparece (painel aberto ou gravando) com o timer que relê os ajustes.
- [x] 3.4 Arrastar a bolha (sem clique na janela embaixo), presa nos monitores, posição salva.

## 4. Painel e Ajuda

- [x] 4.1 Seção Câmera no painel (câmera, Largura, Altura, Cantos, Espelhar, aviso sem câmera), salvando a cada
  mudança e preservando a posição; en.po.
- [x] 4.2 Ajuda (pt e en).

## 5. Verificação

- [x] 5.1 Sessão oculta: as capturas e o vídeo do roteiro 1.1; custo por quadro com e sem bolha; temas claro/escuro.
- [x] 5.2 Testes, i18n, versão publicada, PLANO 44.4 (parte da bolha) marcado.

## Medições (18/12/2026, sessão oculta, llvmpipe, `GLOVE_CAMERA_TEST=1`)

- Formas conferidas por captura: redonda 240×240, 400×225 cantos vivos, pílula 400×225 redonda, 240×240 cantos 30%,
  com e sem Espelhar. Achado e corrigido: o espelho pela transformação da textura desencontrava o recorte (a
  bolha sumia); agora o programa da bolha espelha dentro do recorte.
- Arrasto: levada ao canto de cima à esquerda, presa dentro da tela, posição salva (0, 0); a janela embaixo não
  recebeu clique.
- Gravação VA-API de 7 s: a bolha está no vídeo (quadro extraído). Câmera solta (ffmpeg dela some) ao fechar o
  painel e ao parar a gravação com o painel fechado.
- Custo de captura por quadro, 4 gravações alternadas: com bolha 15,24 e 14,18 ms; sem 14,43 e 16,40 ms — igual
  dentro do ruído (o valor absoluto é do llvmpipe).
- Fica para o usuário: a câmera ACER real (lista certa: "ACER HD User Facing", /dev/video0, sem abrir a câmera) e o
  custo do ffmpeg decodificando o MJPEG dela.
