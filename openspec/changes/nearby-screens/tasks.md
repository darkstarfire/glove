# Tarefas

## 1. Monitor virtual
- [ ] 1.1 Compositor: a saída virtual de verdade, a partir do `fakeout`:
  - a resolução, a taxa, a escala, a rotação e a posição, e o modo espelhado;
  - as janelas voltando à tela principal quando ela some;
  - os jogos em tela cheia ficando fora dela.
- [ ] 1.2 A captura na GPU e o codificador da placa: NVENC (PC, GTX 1080) e VA-API (L14, Vega 6), sem
  cópia para a CPU.
- [ ] 1.3 O WebRTC e a página do navegador, com o QR Code levando a impressão digital da chave, e o toque e o
  mouse voltando como ponteiro.
- [ ] 1.4 Preferências ▸ Monitores (criar, ajustar e encerrar) e as ações no ícone de monitor da barra.
- [ ] 1.5 Verificar as metas: 1080p60 num Android e num iPad, menos de 60 ms no p95, menos de 5% de CPU e a
  volta das janelas em menos de 1 s.

## 2. A mesa de outro Glove no monitor de quem controla (vem antes da 1)
- [x] 2.1 Medir a compressão e a descompressão no ThinkPad, em 1080p e em 4K (design).
- [ ] 2.2 (Xeon medido.) Medir o atraso e a vazão entre os dois; a nitidez do texto; com a mesa em uso ao mesmo tempo.
- [x] 2.2a Escolher o caminho do vídeo pelo atraso: `libavcodec` direto, e não o comando `ffmpeg` (design).
- [x] 2.2b A opção de cada aparelho, em quem controla: mostrar a tela dele aqui ou só o teclado e o mouse. (Desligada no meio do uso,
  a imagem sai na hora; ligada, vale na próxima vez que a seta passa.)
- [x] 2.3 `mesa-va-drivers` no Glove OS e no instalador.
- [ ] 2.4 Compositor: o monitor virtual no lugar dos reais, com a resolução e a escala de quem controla; guardar e devolver o lugar
  das janelas; o monitor real apagado ou com o aviso; sem suspender pela tampa.
  (Feito em `far_desk.rs`, só com o comando de teste `fardesk`: 1080p, 4K e uma tela menor, e as janelas voltam ao lugar, ampliadas
  ou não. Falta: um computador de verdade, com o monitor apagado, a tampa e um monitor ligado ou tirado no meio.)
- [x] 2.5 Os quadros do compositor para o codificador, só quando algo muda e só com a permissão. (Pela memória comum, em NV12; sem
  cópia, depois.)
- [x] 2.6 `glove-nearby`: o vídeo pela ligação dos pareados, com os quadros e a taxa seguindo a rede. (A resolução fica a do monitor.)
- [x] 2.7 Quem controla: descomprimir na placa e mostrar em tela cheia, com a seta certa; sumir ao voltar.
- [x] 2.8 Preferências ▸ Aparelhos por Perto: permitir, por aparelho, que a mesa daqui apareça lá; mostrar a de lá aqui. Ajuda e
  traduções.
- [x] 2.7a A seta desenhada por quem controla, fora do vídeo, com a forma certa (também a que um app desenha).
- [x] 2.7b A opção de imagem mais fluida num monitor 4K.
- [x] 2.7c A passagem: a mesa do outro vem do lado em que ele está, e a daqui sai pelo oposto; a volta ao contrário.
- [x] 2.7d No computador controlado, a mesa sai do monitor na direção de quem a assume, e volta por lá.
- [x] 2.7e A resolução da imagem à escolha, por computador, no lugar da opção "mais fluida".
- [ ] 2.8a O aviso, no monitor apagado de quem é visto, de quem está usando este computador.
- [ ] 2.9 Verificar as metas entre os dois computadores. (Na cena escondida: sem a permissão o vídeo nem começa; voltar o encerra em
  0,1 s; uma senha pedida lá tira a imagem, e ela volta depois.)
