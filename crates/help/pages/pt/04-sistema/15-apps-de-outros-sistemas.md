# Apps de outros sistemas
Além dos apps do Glove, dá para usar os programas feitos para o Linux em geral: GIMP, LibreOffice, Firefox, apps do KDE e do GNOME, programas em AppImage. O Glove cuida para que fiquem com a cara dele.
## O visual do Glove nos apps GTK e Qt
- Com Preferências ▸ Aparência ▸ “Usar a aparência nos apps GTK e Qt” marcada, o GIMP, o LibreOffice, o Kate e outros apps de fora ficam com o visual escolhido em Aparência: as cores, os botões, as barras de rolagem. Vem marcada.
- Ao trocar o visual ou passar de claro para escuro em Aparência, esses apps acompanham.
- Desmarcada, eles voltam ao tema que tinham antes de o Glove mexer.
- Os apps que perguntam ao sistema se o visual é claro ou escuro e qual é a cor de destaque (os do GNOME mais novos, os Qt 6, o Firefox) recebem a resposta do Glove.
- O ponteiro do mouse é o do Glove também nesses apps.
- Os apps que desenham a própria barra de título (o Firefox, os do GNOME) mostram fechar, minimizar e maximizar à esquerda, como as janelas do Glove.
- Os ícones dos apps de fora são sempre os deles.
## Diálogos, avisos e bandeja
- Quando um desses apps pede para abrir ou salvar um arquivo pelo serviço do sistema, aparece a janela de Abrir e Salvar do Glove (veja o tópico Abrir e Salvar).
- Os avisos deles chegam à central de avisos e os ícones de segundo plano, à bandeja.
## Apps X11
- Programas mais antigos, feitos para o sistema gráfico X11, abrem normalmente.
- Preferências ▸ Aplicativos Padrão ▸ “Abrir apps X11 (Xwayland, uns 20 MB a mais)” liga e desliga esse suporte. Vem ligado; desligar economiza memória se você não usa nenhum. A mudança vale na próxima sessão.
## O mouse nos jogos
- Jogos em primeira pessoa e de estratégia podem prender o mouse na janela: o ponteiro some ou não sai dela, e o movimento do mouse gira a câmera. Isso vale para jogos Wayland e X11.
- A trava só vale na janela em foco. Ela se solta ao trocar de janela (Super+Tab), minimizar, abrir o Exposé ou a Grade, abrir um menu do Glove ou bloquear a tela, e volta quando o jogo fica em foco de novo.
- Super+Esc solta o mouse a qualquer hora, e nenhum app pode tomar essa tecla. Para o jogo prender de novo, clique na janela dele.
- Na primeira vez que um app prende o mouse, um aviso no meio da tela lembra do Super+Esc.
## O teclado nos jogos
- Um jogo pode pedir todas as teclas, os atalhos do Glove também: Super, Super+Tab, F9 e os outros vão para ele, e não para o Glove.
- Em tela cheia, ele recebe todas na hora. Numa janela, um alerta pergunta antes; “Permitir” vale para aquele app até você sair da sessão, e “Não Permitir” faz o Glove não perguntar de novo nela.
- Mesmo assim, algumas teclas ficam sempre com o Glove: Super+Esc, Forçar Encerrar (o atalho dele, Ctrl+Alt+Esc de fábrica, e também Ctrl+Alt+Delete), a troca de console (Ctrl+Alt+F1…F12) e as teclas de volume e brilho.
- Super+Esc devolve os atalhos ao Glove (e solta o mouse, se o jogo o prendeu). Para devolver as teclas ao jogo, clique na janela dele.
- As teclas só vão para o jogo enquanto ele está em foco; o Exposé, a Grade ou um menu do Glove abertos as pegam de volta.
## A tela acesa
- Um app pode pedir que a tela fique acesa: enquanto ele estiver visível e pedindo, a tela não apaga, o protetor de tela não começa e o computador não entra em repouso. É o que fazem os vídeos tocando, os navegadores com vídeo e os jogos numa cena longa.
- Quando o app para de pedir (ou fecha), o tempo parado começa a contar de novo, do zero.
- Um app minimizado ou numa outra mesa não segura a tela acesa.
## O ritmo dos quadros
- O Glove diz a cada jogo e a cada vídeo a hora exata em que cada quadro dele apareceu na tela. Com isso, o jogo acerta o próprio ritmo (menos tropeços) e o vídeo casa a imagem com o som.
- Os jogos que usam o vsync do Mesa (Vulkan e OpenGL com placas Intel e AMD) deixam a fila dos quadros com o Glove: escondida ou minimizada, a janela não trava o jogo, que segue no ritmo da tela.
- Um app também pode marcar a hora em que um quadro deve aparecer, e dizer se a janela é um jogo, um vídeo ou uma foto. O tipo fica guardado na janela para os próximos ajustes de jogos do Glove.
## A sincronia explícita
- Com uma placa que a tenha (Intel e AMD com o Mesa, NVIDIA com o driver 555 ou mais novo), o jogo diz ao Glove quando cada quadro ficou pronto e o Glove avisa quando terminou de usá-lo. Sem esperas por adivinhação, os quadros saem mais certos, principalmente nos jogos do Steam (Proton) e no Xwayland.
- Sem ela (NVIDIA com o driver 550 ou mais antigo), tudo funciona como antes. Para saber se a sua placa tem, rode `glove --displays` no Terminal: a linha “Sincronia explícita” diz sim ou não, e por quê.
## A tela cheia direto na tela
- Um jogo ou vídeo em tela cheia vai do app direto para a tela, sem o Glove montar o quadro: menos atraso e menos trabalho da placa. Ao abrir o Exposé, a Grade, um menu ou um aviso por cima, o Glove volta a montar o quadro sozinho.
- Na NVIDIA, isso só vale com a sincronia explícita (driver 555 ou mais novo); antes disso, o quadro é sempre montado pelo Glove, como antes.
## A taxa de atualização variável
- Com um monitor FreeSync ou G-Sync Compatible, a tela pode acompanhar o ritmo do jogo em vez de um ritmo fixo: sem tropeços quando o jogo cai abaixo da taxa da tela. Ligue em Preferências ▸ Monitores ▸ “Taxa variável: Em jogos e vídeos em tela cheia”.
- Ela só vale com um jogo ou vídeo em tela cheia na frente (um app que diz ser jogo ou vídeo, prende o mouse, recebe todas as teclas ou aceita rasgos). Na mesa fica desligada, porque as animações tremeriam com a taxa variando.
- Para saber se o seu monitor tem, rode `glove --displays` no Terminal. Pelo HDMI, muitas placas e monitores não têm; pela DisplayPort, quase sempre.
- Um jogo pode pedir rasgos na imagem em troca de menos atraso. O Glove guarda o pedido, mas por enquanto mostra cada quadro inteiro (com vsync).
## AppImage
- Um AppImage é um programa num arquivo só. Dê dois cliques nele no Arquivos ou na mesa: abre a janela “Instalar” com o ícone do programa, uma seta e a pasta Aplicativos.
- Arraste o ícone para a pasta, ou clique em “Instalar”: o programa é copiado para a pasta Aplicativos da sua conta e passa a aparecer em Todos os Apps e na Busca Rápida, e pode ir para o Dock.
- “Abrir sem Instalar” só roda o programa desta vez. Depois de instalado, o botão vira “Abrir”.
## Navegador
- O ícone Navegador do Dock abre o Firefox, o navegador padrão do Glove OS, com o seu perfil de sempre. A Jangada, o navegador do Glove, vem instalada junto.
- Em computadores com menos de 1 GB de memória, abre o NetSurf, que é mais leve.
- Para escolher outro: Preferências ▸ Aplicativos Padrão ▸ “Programas que o Glove abre:” ▸ “Navegador”. “Automático (pela memória)” é a regra acima; a lista mostra os navegadores instalados.
- O navegador que abre os links clicados em outros apps é o da linha “Navegador” do alto do mesmo painel.
