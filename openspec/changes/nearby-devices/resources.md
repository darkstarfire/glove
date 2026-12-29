# Fontes

Endereços conferidos em 26/12/2026 (todos responderam 200).

## Como é no Mac (a referência do comportamento)

- Controle Universal (um teclado e um mouse entre aparelhos, pela borda da tela):
  https://support.apple.com/en-us/102459
- AirDrop (achar os aparelhos perto, aceitar ou recusar, a transferência):
  https://support.apple.com/en-us/119857

## Normas

- mDNS (achar os aparelhos na rede local sem servidor): https://www.rfc-editor.org/rfc/rfc6762
- DNS-SD (anunciar o serviço `_glove._udp` e os dados dele): https://www.rfc-editor.org/rfc/rfc6763
- QUIC (o transporte das transferências e da entrada, com TLS 1.3): https://www.rfc-editor.org/rfc/rfc9000
- Noise (a alternativa estudada para o canal cifrado do pareamento): https://noiseprotocol.org/noise.html

## Código de referência

- LocalSend, protocolo aberto de envio de arquivos na rede local (a forma do pedido, do aceite e
  do envio; a compatibilidade com o app do celular): https://github.com/localsend/protocol
- lan-mouse, teclado e mouse entre computadores Linux pela rede (a captura na borda, o protocolo
  de eventos, o que acontece quando a rede cai): https://github.com/feschber/lan-mouse
- Input Leap (o sucessor do Barrier e do Synergy; a área de transferência compartilhada e os
  problemas conhecidos): https://github.com/input-leap/input-leap
- libei, a entrada emulada do Wayland (o que os outros ambientes precisam e o Glove dispensa, por
  ser o compositor): https://libinput.pages.freedesktop.org/libei/
- O portal InputCapture (idem): https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.InputCapture.html

## Bibliotecas candidatas (Rust)

- mdns-sd (mDNS e DNS-SD em Rust puro, sem o Avahi): https://github.com/keepsimple1/mdns-sd e
  https://docs.rs/mdns-sd/latest/mdns_sd/
- quinn (QUIC): https://github.com/quinn-rs/quinn
- rustls (TLS 1.3, os certificados próprios de cada aparelho): https://github.com/rustls/rustls
- snow (Noise, se o pareamento usar o padrão XX com o código das duas telas): https://docs.rs/snow/latest/snow/

## Ferramentas de verificação

- `avahi-browse -rt _glove._udp`, onde houver o Avahi, e `tools/ask.py` do glove-nearby (independentes do anúncio).
- `tc qdisc add dev lo root netem delay 20ms loss 1%` numa rede de teste: latência e perda medidas.
- Dois Glove na sessão oculta (duas sessões Xvfb com o backend winit, cada uma com o seu HOME), na
  mesma máquina pela interface `lo`, para os testes automáticos; dois computadores reais para a
  medida final de latência.
