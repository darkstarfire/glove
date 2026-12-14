# Fontes de referência

Endereços conferidos em 14/12/2026.

| Fonte | Onde | Para quê |
|---|---|---|
| Tinycast, repositório | https://github.com/abue-ammar/tinycast | Referência de produto (Swift, AGPL-3.0; código não reaproveitado) |
| Tinycast, painel e teclas | https://tinycast.dev/docs/palette/ | Enter, segunda ação, menu de ações, Esc, Tab |
| Tinycast, ações do sistema | https://tinycast.dev/docs/launcher/system-actions/ | Lista das ações e quais pedem confirmação |
| Tinycast, busca de arquivos | https://tinycast.dev/docs/features/file-search/ | Recentes, filtro, ações por arquivo |
| Tinycast, área de transferência | https://tinycast.dev/docs/features/clipboard/ | Fixar, filtro, colar em sequência, prazo |
| Tinycast, janelas | https://tinycast.dev/docs/features/window-management/ | Lista de posições e tamanhos, folga, restaurar |
| Busca Rápida atual | `crates/compositor/src/search.rs` | Ponto de partida |
| Histórico atual | `crates/compositor/src/clipboard.rs` | Ponto de partida |
| Olhada Rápida | `crates/files/src/quicklook.rs` | Pré-visualização a reusar |
| Dados de emoji | https://unicode.org/Public/emoji/latest/emoji-test.txt | Lista e nomes dos emoji (conferir o endereço ao baixar) |

Não lidas (só citadas no índice do site): calculadora, emoji, trechos, atalhos web e comandos do
Tinycast. O comportamento dessas partes nesta proposta é definido aqui, não copiado de lá.

Ferramentas de verificação: testes de unidade (`cargo test`), sessão oculta (Xvfb + winit +
`GLOVE_DEBUG_CTL`) para capturas em todos os temas, `GLOVE_PROF=1` para os tempos de quadro.
