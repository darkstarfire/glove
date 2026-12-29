## Why

Instalar e tirar apps ainda tem pontas soltas (23/12/2026, depois de instalar o Subway Surfers por AppImage):

- Na janela de instalar o AppImage, o nome fica parado embaixo enquanto o ícone é arrastado, e os botões
  Instalar e Fechar sobram: arrastar para Aplicativos já diz tudo.
- O AppImage instalado aparece na pasta Utilitários do Todos os Apps: o atalho que o Glove escreve diz
  `Categories=Utility`.
- Não há como desinstalar um app pelo Todos os Apps.
- Um `.deb` (o Glove OS é Debian) ou um `.rpm` com dois cliques não instala: abre outro app ou nada.
- Um programa (binário ELF) com dois cliques abre no navegador (o `xdg-open` não sabe o que fazer com ele) em
  vez de rodar. E um programa que veio de fora não deveria rodar sem perguntar, como os atalhos `.desktop`
  desde a 0.15.201.

## What Changes

Em fases, cada uma numa versão:

1. **Confiança**: um binário ou um atalho `.desktop` que não é de um app instalado pergunta antes de rodar, com
   "Sempre confiar neste aplicativo". Confiado, abre direto da próxima vez. Obter Informações mostra
   "Confiar neste aplicativo" para desmarcar (ou marcar).
2. **O instalador**: a janela do AppImage fica só com o ícone, a seta e a pasta. Soltar o ícone na pasta instala,
   com uma barra de progresso como a da Atualização de Software; o único botão é "Abrir sem Instalar". O app
   instalado fica fora das pastas (com as categorias dele, sem a de utilitário). A mesma janela instala um
   `.deb` (pelo apt, com as dependências, a senha uma vez) e um `.rpm` (convertido pelo `alien`).
3. **Desinstalar**: no Todos os Apps, o botão direito num app mostra "Excluir"; no modo de edição, arrastar um
   app para o alto mostra a Lixeira, e soltar nela desinstala. Pergunta antes; pede a senha quando o app é do
   sistema (pacote do Debian, Flatpak do sistema); tira o pacote, o Flatpak ou o AppImage. Os apps do próprio
   Glove não podem sair.
4. **O resto da auditoria**: o uso da CPU com a tela parada, o compositor que não cai inteiro por um erro numa
   parte, e a revisão dos apps grandes (Editor, Mail, Navegador).

## Impact

- `crates/files`: `trust.rs` (nova: a pergunta e a lista dos confiados), `appimage.rs` vira `install.rs`
  (o instalador de AppImage, `.deb` e `.rpm`), `info.rs` (o quadro de confiança), `main.rs` e `mesa.rs`
  (abrir um programa).
- `crates/compositor/src/grade.rs` (o menu e a Lixeira do Todos os Apps), `search/mod.rs` (de onde vem cada app).
- glove-ui: `admin` (a senha e o progresso do apt) já serve.
- Os `.deb` e `.rpm` rodam scripts como administrador ao instalar: a janela diz isso e só instala depois da
  senha. BSD: nada muda (congelado).
