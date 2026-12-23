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
## AppImage, .deb e .rpm
- Dê dois cliques num AppImage, num pacote do Debian (.deb) ou num pacote RPM no Arquivos ou na mesa: abre a janela “Instalar”, com o ícone do programa, uma seta e a pasta Aplicativos.
- Arraste o ícone até a pasta para instalar. Uma barra mostra o andamento, e no fim o programa já aparece em Todos os Apps e na Busca Rápida, fora das pastas, e pode ir para o Dock.
- AppImage: é copiado para a pasta Aplicativos da sua conta, sem senha. “Abrir sem Instalar” só roda o programa desta vez; depois de instalado, o botão vira “Abrir”.
- .deb: instala no sistema pelo apt, com o que ele precisa dos repositórios do Debian, e pede a senha de administrador uma vez. Instale só pacotes de quem você confia: o pacote roda como administrador ao instalar.
- .rpm: é feito para outras distribuições (Fedora, openSUSE). O Glove o converte para .deb com o alien (instalado na hora, se faltar) e instala; nem todo pacote RPM funciona assim.

## Navegador
- O ícone Navegador do Dock abre o Firefox, o navegador padrão do Glove OS, com o seu perfil de sempre. A Jangada, o navegador do Glove, vem instalada junto.
- Em computadores com menos de 1 GB de memória, abre o NetSurf, que é mais leve.
- Para escolher outro: Preferências ▸ Aplicativos Padrão ▸ “Programas que o Glove abre:” ▸ “Navegador”. “Automático (pela memória)” é a regra acima; a lista mostra os navegadores instalados.
- O navegador que abre os links clicados em outros apps é o da linha “Navegador” do alto do mesmo painel.
