# Jogos
O Glove OS roda os jogos do Linux e, pelo Steam com o Proton, a maior parte dos jogos do Windows. O Glove cuida do mouse, do teclado, do ritmo dos quadros e da tela enquanto você joga.
## Steam e Proton
- O Steam, o GameMode e o MangoHud não vêm de fábrica: só quem vai jogar instala. Eles ficam na tela Jogos do assistente do primeiro uso e, depois, em Preferências ▸ Jogos ▸ Instalar Apps de Jogos…. Marque o que quiser e clique em Instalar (pede a senha de administrador).
- O Steam liga os pacotes de 32 bits do sistema e instala os que ele e os jogos antigos usam; com o driver da NVIDIA, a parte de 32 bits dele vem junto.
- Depois, abra o Steam pela Busca Rápida (Super+espaço) ou por Todos os Apps: na primeira vez, ele baixa o resto dele (uns 300 MB) e pede para entrar na sua conta.
- Para os jogos do Windows: no Steam, Configurações ▸ Compatibilidade ▸ “Ativar o Steam Play para todos os outros títulos”. Cada jogo pode escolher a versão do Proton em Propriedades ▸ Compatibilidade.
- O MangoHud (se instalado) mostra o ritmo dos quadros por cima do jogo: nas Propriedades do jogo, em Opções de inicialização, escreva mangohud %command%. No Terminal, mangohud vkcube mostra o mesmo num cubo de teste.
## O modo jogo
- Com um jogo em tela cheia na frente, o Glove entra no modo jogo: sem as animações do Glove, e os avisos vão direto para a central, sem balões por cima do jogo (os urgentes aparecem). Ao sair do jogo, um aviso diz quantos chegaram.
- No modo jogo, as bordas da tela são do jogo: encostar no alto não mostra a barra de menu nem o Dock, e os cantos ativos não agem (Alt+Tab ou a tecla Super saem do jogo). Uma janela nova de outro programa (a Steam, um aviso) abre atrás do jogo, sem tirar dele o teclado e o mouse; as janelas do próprio jogo abrem na frente.
- No modo jogo, a seta some ao entrar no jogo e só aparece quando você mexe o mouse; parado por 3 segundos, ela some de novo (clicar ou rolar não a traz de volta). A seta é a do jogo: o Glove não troca pela dele, nem pela de espera enquanto o jogo carrega.
- As janelas escondidas atrás do jogo desenham no máximo uma vez por segundo (um vídeo ou uma página animada atrás do jogo não gastam a placa de vídeo). Ao sair do jogo, voltam ao ritmo normal na hora.
- Ao sair do modo jogo, o Glove guarda um resumo da partida em Informações do Sistema ▸ Jogos: o tempo jogado, a média de quadros por segundo e o 1% low (os quadros mais lentos), os engasgos (quadros com mais que o dobro do tempo normal), quantos quadros foram direto do jogo para a tela, sem o Glove compor, o tempo que o Glove gastou em cada quadro e se o processador ficou no máximo. Partidas de menos de 20 segundos não deixam resumo. O mesmo resumo vai para o registro da sessão.
- Com o GameMode instalado, o Glove o chama para o jogo: o processador fica no máximo enquanto o jogo está na frente e volta ao normal quando você sai dele.
- Conta como jogo um jogo do Steam (os nativos do Linux também, como o Counter-Strike 2, e os abertos pelo Heroic e pelo Lutris com o umu), um programa do Windows (pelo Proton ou pelo Wine) e uma janela que diz ser jogo, que prende o mouse, que recebe todas as teclas ou que aceita rasgos na imagem. Enquanto a mesma janela continua na frente em tela cheia, o modo não sai quando o jogo solta o mouse (nos menus, por exemplo). Abrir o Exposé, a Grade ou um menu do Glove sai do modo jogo; voltar ao jogo entra de novo.
- Um jogo do Windows que abre numa janela do tamanho do monitor inteiro (a tela cheia antiga dos jogos do Unreal 3, como o BioShock Infinite) fica em tela cheia de verdade, sem a barra de menu e sem sobrar para fora da tela. Se um jogo abrir preto e se minimizar sozinho, escolha nas opções de vídeo dele a tela cheia em janela (sem bordas) no lugar da tela cheia exclusiva.
## A placa NVIDIA
- O driver da NVIDIA vem pelo Bem-vindo (Drivers, codecs e ferramentas ▸ “Driver de vídeo da NVIDIA”). Com o Steam marcado junto, vem também a parte de 32 bits do driver, que o Steam precisa; se o driver já estava instalado, ela vem ao instalar o Steam.
- O driver mais novo da NVIDIA, do repositório da própria NVIDIA, fica em Informações do Sistema ▸ Gráficos (a série 580 para as GeForce GTX 900 e 1000, a mais nova para as RTX). Ele traz a sincronia explícita; veja Informações do Sistema.
- Com o driver 550 ou mais antigo, a sincronia explícita e a tela cheia direto na tela ficam desligadas, e o Glove monta cada quadro, como sempre. Do 555 em diante, as duas ligam sozinhas.
## O mouse nos jogos
- Jogos em primeira pessoa e de estratégia podem prender o mouse na janela: o ponteiro some ou não sai dela, e o movimento do mouse gira a câmera. Isso vale para jogos Wayland e X11.
- A trava só vale na janela em foco. Ela se solta ao trocar de janela (Super+Tab), minimizar, abrir o Exposé ou a Grade, abrir um menu do Glove ou bloquear a tela, e volta quando o jogo fica em foco de novo.
- Super+Esc solta o mouse a qualquer hora, e nenhum app pode tomar essa tecla. Para o jogo prender de novo, clique na janela dele.
- Na primeira vez que um app prende o mouse, um aviso no meio da tela lembra do Super+Esc.
- Com o mouse preso, a seta do Glove não aparece, mesmo que o jogo deixe o cursor do sistema ligado: ela ficaria parada no meio do jogo.

## A resolução nos jogos
- Com a tela em escala (1,5× numa tela 4K, por exemplo), os jogos do Wine e do Proton e os outros apps X11 veem o monitor na resolução de verdade (3840 × 2160), e não na reduzida pela escala (2560 × 1440). O jogo oferece então a resolução real do monitor.
- O Steam acompanha a escala da tela, e o cursor dos apps X11 também.
- Isso fica em Preferências ▸ Aplicativos Padrão ▸ “Apps X11 e jogos na resolução real da tela”, que vem ligado. Desligado, os apps X11 são desenhados pequenos e ampliados pelo Glove (ficam um pouco borrados, e o jogo só vê a resolução reduzida). A mudança vale na próxima sessão.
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
- Sem ela (NVIDIA com o driver 550 ou mais antigo), tudo funciona como antes. Para saber se a sua placa tem, rode glove --displays no Terminal: a linha “Sincronia explícita” diz sim ou não, e por quê.
- Sem ela, as páginas do Steam (a loja, a biblioteca) podiam aparecer embaralhadas: o Glove abre o Steam com -cef-disable-gpu-compositing, que monta essas páginas sem a placa. Se o Steam já estava aberto, saia dele (Steam ▸ Sair) e abra de novo.
## A tela cheia direto na tela
- Um jogo ou vídeo em tela cheia vai do app direto para a tela, sem o Glove montar o quadro: menos atraso e menos trabalho da placa. Ao abrir o Exposé, a Grade, um menu ou um aviso por cima, o Glove volta a montar o quadro sozinho.
- Na NVIDIA, isso só vale com a sincronia explícita (driver 555 ou mais novo); antes disso, o quadro é sempre montado pelo Glove, como antes.
## A taxa de atualização variável
- Com um monitor FreeSync ou G-Sync Compatible, a tela pode acompanhar o ritmo do jogo em vez de um ritmo fixo: sem tropeços quando o jogo cai abaixo da taxa da tela. Ligue em Preferências ▸ Monitores ▸ “Taxa variável: Em jogos e vídeos em tela cheia”.
- Ela só vale com um jogo ou vídeo em tela cheia na frente (um app que diz ser jogo ou vídeo, prende o mouse, recebe todas as teclas ou aceita rasgos). Na mesa fica desligada, porque as animações tremeriam com a taxa variando.
- Para saber se o seu monitor tem, rode glove --displays no Terminal. Pelo HDMI, muitas placas e monitores não têm; pela DisplayPort, quase sempre.
- Um jogo pode pedir rasgos na imagem em troca de menos atraso. O Glove guarda o pedido, mas por enquanto mostra cada quadro inteiro (com vsync).
## Mais
- Para conferir a placa e o monitor, rode glove --displays no Terminal: ele diz se há sincronia explícita e taxa de atualização variável.
- vulkaninfo --summary mostra as placas que os jogos Vulkan veem.
