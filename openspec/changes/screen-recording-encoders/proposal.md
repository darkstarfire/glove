## Why

A auditoria da gravação de tela (Fase 44 do PLANO) achou que ela nunca usa a placa de vídeo: o libx264 vem
primeiro na lista e o ffmpeg do Debian sempre o tem, então NVENC (NVIDIA), VA-API (Intel e AMD) e QSV nunca são
escolhidos — a Ajuda promete o contrário. O painel ⇧⌘5 não tem opções (formato, qualidade, quadros por segundo,
ponteiro) e esquece até o que foi marcado; uma queda da placa no meio deixa dois arquivos; e nada impede gravar até
o disco encher. Esta é a etapa 44.1: a escolha do codificador e as opções, base das etapas seguintes (quadro direto
da placa, captura para outros apps, câmera).

## What Changes

- O Glove conhece as placas de vídeo do computador (fabricante e driver: NVIDIA proprietário ou nouveau, AMD, Intel)
  e sonda, com uma codificação de verdade, o que cada uma grava (H.264, HEVC, AV1). O resultado fica guardado e só
  é refeito quando o ffmpeg, o driver ou as placas mudam.
- No Automático a gravação usa a placa primeiro (NVENC na NVIDIA, VA-API na Intel e na AMD) e o processador (x264)
  só como reserva; o painel diz qual foi escolhido ("Placa de vídeo — Intel (VA-API)").
- Painel com as opções: Codificador (Automático, Placa de vídeo, Processador), Formato (H.264, HEVC e AV1 quando a
  placa grava), Qualidade (Alta, Média, Pequena — a mesma escala em todos os codificadores), Quadros por segundo
  (30 ou 60) e Mostrar o ponteiro. Tudo, incluindo o quê gravar e o áudio, é lembrado para a próxima vez.
- O quadro em NV12 que a placa já converteu vai ao NVENC sem conversão no processador.
- Se a placa falhar no meio, a gravação continua pelo processador e, ao parar, os trechos viram **um arquivo só**.
- Pouco espaço em disco: a gravação não começa com menos de 1 GB livre e para sozinha (salvando) com menos de
  300 MB, avisando o motivo.
- A Ajuda da Gravação de tela conta as opções e corrige o que dizia sobre a placa.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `screen-recording`: escolha do codificador pela placa, opções do painel lembradas, um arquivo só depois de uma
  queda da placa, limite de espaço em disco.

## Impact

- `crates/recorder`: módulo novo de placas e sondagem (com cache), escolha ordenada pela placa, escala de qualidade,
  ajustes guardados; junção de trechos.
- `crates/screenrec` (painel): opções novas e lembradas; depende do `glove-recorder` para mostrar o codificador.
- `crates/compositor/src/gravar.rs` e `render.rs`: fps e ponteiro vindos dos ajustes, trechos anteriores guardados
  para a junção, conferência de espaço em disco.
- `crates/help` (pt e en) e `locales/en.po`.
- Sem pacotes novos: o `ffmpeg` do Debian já traz NVENC, VA-API e QSV; os drivers VA-API e o `libnvidia-encode1`
  já vêm de Drivers, Codecs e Ferramentas (Fase 40/41).

## Fora do escopo

- Quadro direto da placa ao codificador sem passar pela memória (44.2), janela gravada pela superfície e escolha de
  monitor (44.2), captura para outros apps (44.3), câmera (44.4), pausar/contagem/cortar (44.5).
- Glove OS BSD (congelado).
