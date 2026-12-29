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

## 2. Ver e controlar a tela de outro Glove
- [ ] 2.1 O pedido "receber a tela?", feito durante o controle pela borda, e o aceite no lado controlado a
  cada sessão, com o aviso fixo na barra.
- [ ] 2.2 A transmissão da tela real, sem um monitor espelhado, e "devolver a tela" mantendo o teclado e o
  mouse.
- [ ] 2.3 Verificar: sem aceite não sai nenhum quadro (`tcpdump`); devolver encerra o vídeo em menos de 1 s.
