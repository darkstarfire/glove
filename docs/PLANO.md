# Plano do Glove

Mapa do que falta para o Glove ficar fiel ao Mac OS X da era Aqua "gel", do 10.0 ao **10.4 Tiger**
(Cheetah, Puma, Jaguar, Panther e Tiger), **no comportamento, nas proporções e na linguagem visual**,
sempre com arte própria desenhada por código (sem logotipos, ícones ou código da Apple) e com nomes
próprios para os recursos (ex.: "Busca Rápida", não o nome da Apple).

**Base: Tiger (10.4)**, o último da era antes da virada do 10.5 Leopard (Dock 3D, janelas cinza lisas,
barra de menu translúcida). As fases 0 e 1 foram feitas olhando o 10.0–10.3; a etapa 2.0 compara
o Glove com o Tiger e decide o que muda.

Depois de cumprir tudo da era (fases 1 a 9.11), vem a **Fase 10**: o Glove "como deveria ter sido",
com ferramentas de luxo e recursos modernos, mantendo o visual gel.

O levantamento comparou 334 capturas de referência com o Glove atual. As análises
completas, com medidas, cores e arquivos de referência, estão em [`docs/analise/`](analise/):

| Análise | Área |
|---|---|
| [1-shell.md](analise/1-shell.md) | Barra de menu, menus, Dock, janelas, controles, alternador, Forçar Encerrar |
| [2-arquivos.md](analise/2-arquivos.md) | Arquivos (Finder), Abrir/Salvar, lixeira, cópia, Obter Informações |
| [3-preferencias.md](analise/3-preferencias.md) | Preferências: grade "Mostrar Todos" e cada painel, com o serviço Linux de cada um |
| [4-sessao-login.md](analise/4-sessao-login.md) | Tela de login, splash, desligar/reiniciar, bloqueio, primeiro uso, utilitários |
| [5-apps.md](analise/5-apps.md) | Apps existentes e apps que faltam |
| [6-tiger.md](analise/6-tiger.md) | Tiger (10.4) comparado ao Glove: o que muda com o Tiger como base |

As capturas de referência ficam em [`referencias/`](../referencias/) (com as fontes de cada uma). Origem:
use as páginas da [512pixels](https://512pixels.net/projects/aqua-screenshot-library/) (10.0–10.2) e da
[GUIdebook](https://guidebookgallery.org/screenshots/macosx103) (10.3).

## Como cada etapa é feita

1. Implementar a etapa (uma por vez, na ordem abaixo).
2. Compilar com `./build.sh` (apaga antes os restos de compilações antigas). A compilação usa 6
   núcleos (`.cargo/config.toml`), para a máquina continuar usável.
3. Testar: `cargo test --release` e capturas de tela comparadas com as referências.
4. Medir a memória quando a etapa mexer em processo residente (meta: máquina de 500 MB).
5. Marcar `[x]` aqui e fazer **um commit por etapa**, enviado ao GitHub.
6. Subir a versão (`version` em `[workspace.package]` do `Cargo.toml`) e criar a tag `vX.Y.Z`, também
   enviada ao GitHub. Esquema: **0.(fase).(etapa)**: `v0.9.0` = fases 1 a 9.9 completas; cada etapa da
   9.10 sobe o último número (9.10.1 → `v0.9.1`, …, 9.10.11 → `v0.9.11`); a Fase 10 começa em
   `v0.10.0` (10.1 → `v0.10.1`…). Da Fase 11 em diante, as etapas seguem numa sequência só: a Fase 11 usou
   `v0.11.x` e as fases 12 a 15 continuam em `v0.12.x` (cada etapa sobe o último número). Cada tag
   publica a ISO e os pacotes na release do GitHub (`.github/workflows/iso.yml`). Correções soltas entre
   etapas não mudam a versão.

**Regra forte — tudo pela GPU.** O Glove é desenhado e renderizado pela placa de vídeo, inteiro ou
quase. Toda peça nova (compositor, apps, tela de login, protetores, efeitos) nasce como lista de
comandos da GPU; animação é a placa mexendo em texturas já prontas. A CPU só pinta o que a placa não
consegue, fora do quadro e como reserva, anotado na spec `gpu-drawing` com o motivo. Toda mudança
visual mede o preparo na CPU antes e depois.

Legenda de esforço: **P** pequeno (horas), **M** médio (1–2 dias), **G** grande (vários dias).

---

## Fase 0 — Feito

- [x] Sessão própria (DRM/KMS + libinput), Monitor/Mouse/Trackpad nas Preferências
- [x] 0.1 Dock: ampliação entra e sai suave (sem salto no primeiro movimento)
- [x] 0.2 `build.sh` limpa compilações antigas; referências baixadas

## Fase 1 — Acabamento visual rápido (o que mais salta aos olhos)

- [x] 1.1 Rótulo do Dock: texto branco em negrito com contorno escuro, sem pílula (P)
- [x] 1.2 Prateleira do Dock listrada e encostada na borda; ícones sem a sombra elíptica (P)
- [x] 1.3 Papel de parede: tirar a faixa clara (emenda do degradê) (P)
- [x] 1.4 Menus: listras opacas, cantos retos, sombra forte, itens de 19 pt, atalhos em 2 colunas (P)
- [x] 1.5 Janela inativa: botões só com contorno e barra translúcida; botões de título desabilitáveis (P)
- [x] 1.6 Calculadora com visor verde-claro e botões neutros, como a referência (P)
- [x] 1.7 "Sobre o Glove" com memória, processador e versão (P)
- [x] 1.8 **Tema "Claro"** (padrão, visual do Tiger): barra de menu em degradê liso, menus com separador em linha e
  destaque azul liso, Dock liso, janelas em degradê cinza; Listras fica como o visual 10.0–10.2 (M)

## Fase 2 — glove-kit: os controles que faltam (destrava as outras fases)

- [x] 2.0 Referências do Tiger em `referencias/tiger/` (512pixels) e análise das diferenças ([6-tiger.md](analise/6-tiger.md)) (M)
- [x] 2.1 Barra de rolagem em gel genérica (listas, tabelas, colunas) (M)
- [x] 2.2 Barra de progresso com listras animadas (indeterminada) e giratório (M)
- [x] 2.3 Alerta padrão com ícones originais de Pare/Cuidado/Nota e botão padrão pulsante (M)
- [x] 2.4 Controle segmentado com glifos; barra de ferramentas com ícone + rótulo; campo de busca em cápsula (M)
- [x] 2.5 Formulário com rótulos à direita (`form_row`), caixa com abas (`tab_box`), slider com marcas e polegar em gota (M)
- [x] 2.6 Tabela com cabeçalho em gel, colunas ordenáveis e triângulos de expansão (`table`); Monitor ordena e mostra em hierarquia (M)
- [x] 2.7 Triângulo de abrir/fechar seção (`disclosure`) e janela que muda de altura pelo app (`set_window_size`, animada); Atalhos em grupos (P)
- [x] 2.8 Redesenho parcial no kit: só a área que mudou vai para a tela (hoje cada quadro refaz a janela inteira; o pulso do alerta custa ~7% de um núcleo, e digitar/rolar também ficaria mais leve) (M)

## Fase 3 — Menus e sessão (comportamento do sistema)

- [x] 3.1 Submenus nos menus (▸), com navegação por teclado (M)
- [x] 3.2 Menu principal da era: Sobre, Preferências, Dock ▸, Itens Recentes ▸, Forçar Encerrar, Repouso, Reiniciar, Desligar, Encerrar Sessão (M)
- [x] 3.3 Desligar/Reiniciar/Encerrar com alerta e contagem de 120 s, apps avisados antes de sair, tela de desligando (M)
- [x] 3.4 Menu do app completo (Sobre, Preferências, Ocultar Outros, Mostrar Todos, Encerrar) e menu Janela do compositor (M)
- [x] 3.5 Forçar Encerrar desenhado pelo compositor, com detecção de "não responde" (ping) e cursor de espera original (M)
- [x] 3.6 Extras na barra de menu: volume, bateria e monitor, com menus próprios; teclas de volume e brilho (M)
- [x] 3.7 Ociosidade: apagar a tela (DPMS), bloqueio de tela no compositor (senha via PAM) e tampa do notebook (G)
- [x] 3.8 Painel "Iniciando sessão…" com barra de progresso ao entrar (P)
- [x] 3.9 **Busca Rápida** (como o Spotlight do 10.4): lupa no canto direito da barra de menu e
  Super+Espaço; acha apps instalados (`.desktop`), Preferências e arquivos (índice leve em segundo
  plano), Enter abre o primeiro resultado. Resolve o "abrir apps" apontado no uso real (M)
- [x] 3.10 **Exposé** (10.3): F9/F10/F11 ou canto da tela espalha todas as janelas, só as do app,
  ou mostra a mesa; clique traz a janela à frente. Feito no compositor (M)

## Fase 4 — Dock completo

- [x] 4.1 Super+Tab no estilo do Tiger: faixa de ícones grandes no meio da tela, com o nome do app (M)
- [x] 4.2 Ícone pula ao abrir um app (M)
- [x] 4.3 Animação de minimizar até o Dock (Escala) e miniatura viva da janela minimizada (G)
- [x] 4.4 Menu de contexto do Dock com bico apontando para o ícone (Manter, Mostrar no Arquivos, Encerrar) (M)
- [x] 4.5 Ocultar automaticamente, posição esquerda/direita, ampliação até 112 (M)

## Fase 5 — Tela de login e inicialização

Arquitetura escolhida (ver [4-sessao-login.md](analise/4-sessao-login.md)): **greetd** cuida de PAM e logind; o
Glove roda em modo quiosque (`glove --greeter`) e o app `glove-login` (glove-kit) conversa com o greetd.
Meta: tela de login inteira abaixo de 25 MB.

- [x] 5.1 Modo quiosque do compositor (`--greeter`: sem Dock nem menus) (M)
- [x] 5.2 Cliente do protocolo do greetd e `glove-login`: lista de usuários com fotos, senha, painel que balança no erro, Reiniciar/Desligar (G)
- [x] 5.3 Avatares originais desenhados por código; `data/greetd/` + `install-login.sh` (com volta ao gerenciador anterior) (M)
- [x] 5.4 Splash de boot e desligamento: tema Plymouth com arte gerada por código (`glove-arte`) (M)
- [x] 5.5 Assistente de primeiro uso (teclado, data e hora, tema, foto) (M)

## Fase 6 — Arquivos

- [x] 6.1 Janela do Tiger: barra de ferramentas unida ao título em metal, Voltar/Avançar, segmentado de visualização, engrenagem, busca em cápsula e **barra lateral** (discos, Mesa, Início, Aplicativos, Documentos…) (G)
- [x] 6.2 Lixeira: Esvaziar com alerta, Devolver, ícone cheia/vazia no Dock (M)
- [x] 6.3 Ícones de pastas especiais (Mesa, Documentos, Música, Imagens, Vídeos…), de tipos e emblema de atalho (M)
- [x] 6.4 Copiar/colar/mover/arrastar com janela de progresso e alerta de substituição (G)
- [x] 6.5 Renomear no lugar, menu de contexto, Duplicar, Criar atalho (M)
- [x] 6.6 Obter Informações (Ctrl+I) com seções Geral, Nome, Abrir com, Permissões, Comentários (G)
- [x] 6.7 Menu Ir completo, "Ir para a pasta…" com Tab, pasta Aplicativos/Utilitários (M)
  - Apontamento (sessão no hardware): falta um jeito de achar e abrir os apps instalados no Linux.
    No 10.0–10.3 não havia Launchpad (10.7) nem Spotlight (10.4): os apps ficavam na pasta
    **Aplicativos** (Ir ▸ Aplicativos, Ctrl+Shift+A), no Dock e em Itens Recentes. A pasta
    Aplicativos do Glove deve listar os `.desktop` instalados (XDG), com os ícones do sistema,
    e permitir arrastar para o Dock (ver 4.4 "Manter no Dock"). A Busca Rápida (3.9) usa a mesma lista
- [x] 6.8 Lista ordenável com expansão e datas "Hoje/Ontem"; status com seleção e "somente leitura" (M)
- [x] 6.9 Diálogo Abrir/Salvar em colunas (`kit::filebrowser`), usado no Editor, Visualizador e Lembretes (G)
- [x] 6.11 Atualização automática (inotify), seleção múltipla e retângulo elástico; pendrives na mesa (M)
- [x] 6.12 Pastas inteligentes (10.4): buscas salvas da Busca Rápida que aparecem como pastas (M)
- [x] 6.13 Compactar: "Compactar item" no menu do Arquivos e clique duplo em .zip/.tar.gz abre
  (utilitário de arquivo com janela de progresso, como o do 10.3) (M)

## Fase 7 — Preferências

- [x] 7.1 Janela "Mostrar Todos": grade em 4 categorias, barra com favoritos, altura muda por painel (M)
- [x] 7.2 Refazer no layout da era: Aparência (destaque, duplo clique minimiza), Mesa, Dock, Teclado (+ aba Atalhos), Mouse, Trackpad, Monitores (M)
- [x] 7.3 Som: volume, mudo, entrada/saída (PipeWire/PulseAudio) (M)
- [x] 7.4 Economizador de Energia: repouso, tela, ações (logind, UPower) (M)
- [x] 7.5 Rede e Wi-Fi (NetworkManager) (G)
- [x] 7.6 Data e Hora: fuso, NTP (timedated), aba Relógio da barra (M)
- [x] 7.7 Itens de Início (autostart XDG) e Menu de Entrada (vários layouts) (M)
- [x] 7.8 Acesso Universal: cursor grande, zoom, cores invertidas (no compositor) (M)
- [x] 7.9 Protetor de Tela com protetores originais (G)
- [x] 7.10 Contas/Minha Conta (AccountsService), Internacional (idioma e formatos) (G)
- [x] 7.11 Compartilhamento, Mídia Removível, Aplicativos Padrão, Bluetooth (M cada)
- [x] 7.12 Baixa: Atualização de Software, Disco de Inicialização, Fala, Impressão
- Pular: ColorSync, QuickTime, Classic, .Mac/iDisk, AppleTalk, reconhecimento de fala

## Fase 8 — Apps

- [x] 8.1 Navegador que caiba em 500 MB (NetSurf abaixo de 1 GB de RAM, Firefox acima) (P)
- [x] 8.2 Lembretes com moldura própria (faixa colorida) e um processo só para todas as notas (M)
- [x] 8.3 Editor: régua, alinhamento, Localizar/Substituir (M)
- [x] 8.4 Visualizador: barra de ferramentas, miniaturas, PDF (M)
- [x] 8.5 Monitor: ordenar, filtrar, abas CPU/Memória/Disco/Rede (M)
- [x] 8.6 Busca: colunas Data/Tamanho/Tipo, painel de caminho; Discos em dois painéis (M)
- [x] 8.7 Música (Rust puro, meta ~10 MB) (G)
- [x] 8.8 Contatos (vCard) e Agenda (.ics) (G)
- [x] 8.9 Painel de Fontes e Painel de Cores no kit (M)
- [x] 8.10 Calculadora científica, Caracteres em modo Teclado, Captura de seleção (M)
- [x] 8.11 Vídeo (mpv com controles próprios), Registros, Informações do Sistema, Ajuda (M cada)
- [x] 8.12 Correio (por último) (G)
- [x] 8.13 Dicionário (10.4) com dicionários livres (formato DICT/StarDict) (M)
- [x] 8.14 Livro de Fontes (10.3): ver, instalar e desativar fontes (M)

## Fase 9 — Sessão avançada

- [x] 9.1 Vários monitores ao mesmo tempo (estender/espelhar) (G)
- [x] 9.2 Apps X11 (XWayland) (M)
- [x] 9.3 Troca rápida de usuário (Baixa)

## Fase 9.9 — Correções do uso real (05/11/2026, antes da Fase 10)

Defeitos vistos usando a sessão no dia a dia (17 capturas de tela), todos corrigidos:

- [x] 9.9.1 Janelas encolhiam até os controles se sobreporem (Monitor, Discos, Música, Correio, Agenda):
  `WindowOptions::min_size`; sem ele, o mínimo é 3/4 do tamanho inicial (era 1/2)
- [x] 9.9.2 Visualizador: miniaturas roladas passavam por cima da barra de ferramentas (recorte na lateral)
- [x] 9.9.3 Monitores: "Ajustar o monitor" escolhe qualquer monitor ligado; resolução, frequência e
  escala de cada um (`[monitor.others]` na configuração); o compositor usa o ajuste de cada tela
- [x] 9.9.4 Cliques atravessavam menus: o menu da engrenagem do Arquivos media 120 px (tem ~177) e
  "Mostrar arquivos ocultos" caía na coluna de trás; `ui.reserve`/`ui.unreserved` no kit reservam a
  área do menu, e clique fora só fecha. `set_active(true)` apagava o bloqueio do pop-up aberto
  (Captura: "Uma área" caía no pop-up "Quando"); soltar na margem do pop-up agora fecha
- [x] 9.9.5 Som: alertas curtos se perdiam com a saída em repouso (folga de silêncio no WAV); clicar no
  alerta escolhido toca de novo; sliders gravam a configuração no máximo a cada 150 ms (antes, a cada
  quadro: todos os apps recarregavam), `wpctl` numa fila só com o último volume, `wpctl status` em thread
- [x] 9.9.6 "Abrir com": os apps do Glove que abrem arquivos se registram em `~/.local/share/applications`
  (`glove-*.desktop`, fora dos menus) e viram padrão dos tipos sem padrão; clique duplo segue o padrão
  do tipo do arquivo
- [x] 9.9.7 Coluna de detalhes do Arquivos mostra a foto (prévia numa thread); Visualizador e prévia
  leem PNG, JPEG e **WebP**, pelo conteúdo (fotos da web costumam ser WebP com nome .jpg)
- [x] 9.9.8 Caracteres: visão **Fonte** (lista das fontes instaladas, os caracteres que a fonte tem, prévia
  grande com linha de base, altura do x, maiúsculas, subida e descida) e **Instalar Fonte…** (Ctrl+Shift+I)
- [x] 9.9.9 Menu de monitores da barra: a resolução não mudava (o compositor mudava a memória antes de
  gravar e a recarga não via diferença); lista também os outros monitores
- [x] 9.9.10 Apps demorando ~25 s para abrir: o portal GTK saía com "cannot open display"; a sessão passa
  `WAYLAND_DISPLAY`/`DISPLAY` ao systemd e ao D-Bus e grava `glove-portals.conf`; GTK/Qt/SDL caem no
  Xwayland quando não têm Wayland
- [x] 9.9.11 Lembretes: o botão de abrir a nota recolhida ficava sob o puxador e sumia com a nota inativa;
  × (fechar) e –/+ (recolher/abrir) sempre à vista; reabrir travava o app (canto arredondado com
  tamanho negativo na animação: `rrect4` ignora áreas vazias)
- [x] 9.9.12 Tela de login grande demais: monitores que gravam a proporção no lugar do tamanho
  (160 × 90 mm) davam escala 2,25 (`auto_scale` desconfia de telas minúsculas e densas); o instalador
  copia a configuração do usuário (escala, monitor, teclado, tema) para `/etc/glove/login`;
  escolha do **ambiente gráfico** (wayland-sessions e xsessions; X11 pelo `startx`), lembrando a última
- [x] 9.9.13 Arquivos mais perto do Finder do Tiger: lateral branca com linhas de 30 e ícones de 24 por
  lugar, lateral e conteúdo como painéis encaixados no metal, visão de ícones em 64; pasta redesenhada
  (fundo com aba e frente clara listrada); Dock em vidro cinza-lilás com os ícones passando da borda
- [x] 9.9.14 Vídeo: o app existe (8.11) e usa o mpv para a imagem; o instalador oferece o mpv e os
  outros programas que faltarem
- [x] 9.9.15 `./install.sh`: instalador que pergunta cada passo (compilar, programas que faltam, sessão,
  tela de login com greetd e troca do gerenciador, tema do Plymouth); `--remove` desfaz
- [x] 9.9.16 Dock refeito para o do Tiger: vidro cinza-lilás quase opaco (o tom não depende do papel de
  parede), ícones crescidos até encher a vaga e quase encostados (2 px), dentro da prateleira
- [x] 9.9.17 Som: em português o `pw-play` lia "0.50" como 0 (vírgula decimal) e só o volume máximo
  tocava; roda com `LC_NUMERIC=C`
- [x] 9.9.18 Prévia de imagens enche a coluna de detalhes sem distorcer, com −, +, Ajustar, rodinha e
  arrastar a foto ampliada; mostra as dimensões
- [x] 9.9.19 Menus de contexto: nomes compridos encurtados com "…"; com vários escolhidos, o botão
  direito mantém a seleção e o menu vale para todos ("Mover 3 itens para a Lixeira", "Abrir 3 itens")
- [x] 9.9.20 Arquivos mais rápido: metal escovado guardado depois da primeira vez (era calculado pixel a
  pixel a cada quadro, inclusive no fundo todo), pasta Aplicativos guardada por 5 s (relia todos os
  .desktop várias vezes por quadro), abrir arquivo fora da linha principal
- [x] 9.9.21 Arrastar de verdade (protocolo do Wayland): o ícone segue o mouse (o compositor desenha o
  ícone do arrasto), a pasta de destino acende, solta em outra janela do Arquivos ou em outro app;
  mesmo disco move, outro disco copia; apertar num dos vários escolhidos arrasta todos
- [x] 9.9.22 Copiar copia o arquivo (não o caminho): `text/uri-list`, `x-special/gnome-copied-files`
  e, para uma imagem, a imagem em PNG; colar aceita esses formatos de outros apps
  (`ui.copy_files`, `ui.request_paste_files`, `ui.start_drag_files`, `ui.take_drop` no kit)
- [x] 9.9.24 Dock: ícones dentro da prateleira com folga igual em cima e embaixo, sombra com a forma de
  cada ícone (guardada por tamanho), borda clara fina e suave
- [x] 9.9.25 Visualizador: barra de rolagem na lateral de miniaturas
- [x] 9.9.26 "Salvar como" do navegador com a janela do Glove: portal FileChooser próprio
  (`glove-portal`, D-Bus, sob demanda) que abre `glove-escolher` (Abrir, Salvar e Escolher pasta, a
  folha do kit); a sessão registra o portal sem instalar nada no sistema (XDG_DESKTOP_PORTAL_DIR) e
  exporta GTK_USE_PORTAL=1 para os apps GTK3 (Firefox)
- [x] 9.9.27 Terminal pronto para o Neovim e CLIs modernas: fundo das células alinhado aos pixels
  (sem as listras entre colunas), fundos antes das letras, caracteres de bloco e de linhas
  (█ ▀ ░ ─ │ ┌ ╭ ═ ╬…) desenhados como retângulos exatos
- [x] 9.9.28 Janela "Salvar" do navegador ocupa a janela toda (sem as bordas cinza da folha); aviso do
  Vídeo como janela de alerta (sem folha numa janela pequena)
- [x] 9.9.29 Visualizador: botão direito com Copiar Imagem (o arquivo/PNG), Mover para a Lixeira (e
  mostra a próxima), Girar, Mostrar no Arquivos; Ctrl+C e Delete
- [x] 9.9.30 Wi-Fi: o Glove não inicia mais o ícone de rede do GNOME (nm-applet, que pedia a senha e o
  chaveiro nas janelas dele); rede salva que pede senha abre a folha de senha das Preferências
- [x] 9.9.31 Botões em vidro polido (Aqua): reflexo forte com borda definida, cor funda sob o reflexo,
  brilho que atravessa o vidro embaixo, borda fina e sombrinha; azul-céu como o OK do Tiger
- [x] 9.9.32 Captura de uma janela (a janela sob o mouse fica azulada; o clique a traz para a frente e
  fotografa com a barra de título; Ctrl+Shift+J); captura de área em qualquer monitor (a película e o
  retângulo aparecem em todos; a foto de outro monitor sai na escala dele)
- [x] 9.9.33 Arrastar janela em zoom: sai do zoom e volta ao tamanho de antes, com o ponto agarrado sob o
  mouse, sem soltar o arrasto; entrando num monitor em que não cabe, encolhe para 80% dele e continua
- [x] 9.9.34 Minimizar com o efeito Lâmpada Mágica (a janela em 64 faixas: os lados entortam num funil até
  o ícone e ela escorre para dentro do Dock); escolha em Preferências ▸ Dock
- [x] 9.9.35 Temas do Terminal (Básico, Pro, Homebrew, Oceano, Grama, Novela, Areia Vermelha, Manual,
  Noite), escolhidos por amostras nas Preferências e trocados na hora; fonte numa lista das de largura fixa
- [x] 9.9.36 Temas de ícones do sistema (freedesktop, PNG e SVG com herança): os apps de fora mostram o
  ícone de verdade (no Dock, Super+Tab, Forçar Encerrar, Aplicativos, Busca); em Preferências ▸ Aparência
  dá para trocar os ícones do Glove por um tema instalado (com prévia)
- [x] 9.9.37 Tudo do config.toml ajustável nas Preferências: Terminal do atalho, navegador do app
  Navegador, onde a Lixeira abre e os apps X11 (em Aplicativos Padrão)
- [x] 9.9.38 Metal escovado do Tiger: claro e suave (de ~230 a ~200), riscos longos e fracos, um brilho
  sutil no meio da janela; título e barra de ferramentas numa peça só (sem a linha entre eles); cantos
  de baixo arredondados no Arquivos (com a sombra acompanhando)
- [x] 9.9.39 Puxador de redimensionar como o do Tiger: quatro ranhuras diagonais nítidas, sem caixa
- [x] 9.9.40 Lâmpada Mágica sem serrilhado: a foto da janela é deformada pela placa de vídeo (shader que
  acha, para cada pixel, de onde ele vem na janela), com curvas contínuas e bordas suaves
- [x] 9.9.23 Sombra das janelas cobre também os cantos de cima arredondados (antes o pedaço recortado
  ficava sem sombra e o canto parecia vivo sobre outra janela)
- [x] 9.9.41 Janela maximizada encosta exatamente no Dock, em qualquer tamanho: a área útil usa a
  espessura real da prateleira na tela (inclusive quando o Dock encolhe para caber) e as janelas em
  zoom se reajustam quando o Dock muda
- [x] 9.9.42 Arrastar arquivos ou pastas para o Terminal escreve o caminho completo (entre aspas quando
  tem espaço), como no Terminal do Mac; o arrastar vira "copiar", nunca "mover"
- [x] 9.9.43 Abrir mais de uma instância do mesmo app pelo Dock: Ctrl+clique (ou Super+clique) no ícone,
  ou "Abrir Outra Instância" no menu do ícone (o clique simples continua trazendo o app para a frente)

## Fase 9.10 — O que faltou do Tiger (levantamento de 05/11/2026)

Segunda passada nas 91 capturas de `referencias/tiger/` contra o Glove atual, depois do uso real
mostrar que a mesa não era o Finder. Tudo aqui é do 10.4 e vem antes da Fase 10.

- [x] 9.10.1 **Mesa como o Arquivos** (`Desktop`): os itens da pasta Mesa (`XDG_DESKTOP_DIR`, com
  nome e ícone dos atalhos `.desktop`) além dos discos, numa grade a partir do canto superior direito,
  nomes em até duas linhas; menu do fundo (Nova Pasta, Obter Informações, Colar, Alterar Fundo da
  Mesa…, Limpar, Organizar por ▸, Mostrar Opções de Visualização); menu do ícone (Abrir, Mover para a
  Lixeira, Obter Informações, Renomear, Compactar, Duplicar, Criar Atalho, Copiar); clique duplo abre;
  retângulo e Shift/Ctrl escolhem vários; arrastar pela mesa (posição guardada em
  `~/.config/glove/mesa-posicoes`), para pastas e discos da mesa, para o Lixo e os apps do Dock e para
  janelas (arrastar do sistema), e das janelas do Arquivos para a mesa (cai onde foi solto); Alt copia;
  renomear no lugar (Enter; a pasta nova já nasce renomeando); atalhos do Arquivos (Ctrl+N,
  Ctrl+Shift+N, Ctrl+O, Ctrl+I, Ctrl+D, Ctrl+L, Ctrl+J, Ctrl+A, Ctrl+C/V, Ctrl+Backspace, setas,
  digitar o nome); com a mesa em foco a barra mostra Arquivos, Arquivo, Editar, Visualizar e Ir.
  Opções de Visualização (Ctrl+J): tamanho dos ícones e do texto, nome embaixo ou à direita, manter
  organizado por, discos e pendrives na mesa (`[desk]` no config.toml). O glove-files ganhou
  `--abrir`, `--transferir`, `--duplicar`, `--lixo` e `--opcoes-mesa`. "Abrir com ▸" e Rótulo ficam
  com a 9.10.3 (G)
- [x] 9.10.2 **Painel de Widgets** (`Dashboard`, F12 ou canto ativo "Painel de Widgets"): a tela escurece
  e os widgets aparecem (com transição); desenhados pelo compositor, com arte própria
  (`paint/widgets.rs`): Relógio (cidade do fuso), Calendário (mês com setas), Calculadora (mouse e
  teclado, memória), Clima (Open-Meteo pelo `curl` numa thread: agora, máx/mín e 6 dias; clique na
  cidade para trocar), Lembrete (texto guardado), Monitor (processador e memória) e Dicionário (Enter
  abre o Dicionário). O "+" no canto abre a barra de widgets (clique põe o widget no espaço livre mais
  perto do meio) e mostra o × de fechar em cada um; arrastar move; clique fora, Esc ou F12 fecham.
  Widgets e posições em `~/.config/glove/painel.toml`; atalho editável em Preferências ▸ Teclado e
  opção nos cantos ativos. Conversor de unidades fica para depois (G)
- [x] 9.10.3 Arquivos: **Preferências do Arquivos** (Arquivos ▸ Preferências…, Ctrl+,): Geral (discos e
  pendrives na mesa, pasta das janelas novas), Rótulos (os sete nomes), Barra Lateral (o que aparece)
  e Avançado (extensões, aviso ao esvaziar o Lixo, que vale também para o Dock). **Rótulos de cor**
  gravados no próprio arquivo (atributo `user.glove.rotulo`): pílula do nome na vista de ícones e na
  mesa, linha colorida na lista e nas colunas, submenu "Rótulo ▸" com as bolinhas das cores no menu de
  contexto do Arquivos, no da mesa e em Arquivo ▸ Rótulo. **Abrir com ▸** (o padrão primeiro) nos menus
  de contexto do Arquivos e da mesa, pelos `.desktop` do sistema (`glove_config::arquivos`, que também
  acha o tipo pela extensão sem abrir o arquivo). **Opções de Visualização** (Ctrl+J): tamanho dos
  ícones e do texto, nome embaixo ou à direita, organizar por e fundo da vista de ícones. Tudo em
  `[files]` no config.toml, valendo na hora nas janelas abertas e na mesa (M)
- [x] 9.10.4 Arquivos: **Ejetar** (`glove_config::discos`: desmonta as partições do disco e desliga o
  aparelho pelo udisksctl, sem root; "disco em uso" vira um alerta claro): botão ⏏ ao lado de cada
  pendrive na barra lateral, Arquivo ▸ Ejetar (Ctrl+E) no Arquivos e na mesa, "Ejetar “disco”" no menu
  do ícone; arrastar o pendrive para o Lixo ejeta, e durante o arraste o Lixo do Dock vira o ⏏. Aviso
  "disco não foi ejetado corretamente" (`Finder-Eject-Warning`) só quando o aparelho some sem ter sido
  ejetado pelo Glove ou pelo Discos. `GLOVE_MOUNTS_FILE` simula montagens nos testes (M)
- [x] 9.10.5 Arquivos: **Conectar ao Servidor** (Ir ▸ Conectar ao Servidor…, Ctrl+K; `Finder-Connect-to-Server`):
  endereço (sem esquema vale smb://), "+" para os favoritos, os últimos usados, Remover, Navegar e
  Conectar; monta pelo gvfs (`gio mount`, sem root) para smb, sftp, ftp, webdav…, com a folha de login
  do Glove (usuário registrado ou convidado, senha, domínio no smb; senha recusada avisa e pede de
  novo). O servidor conectado abre numa janela e aparece na barra lateral e na mesa com o ⏏ para
  desconectar (opção "Servidores conectados" nas Preferências do Arquivos). Item **Rede** na barra
  lateral (Ctrl+Shift+K) com as máquinas que o gvfs vê na rede (`network:///`, pelo Avahi/Samba);
  clicar numa conecta. Testado com um servidor FTP local que pede senha (M)
- [x] 9.10.6 Arquivos: **pastas com mola**: segurar o arrastado (de qualquer app ou da mesa) sobre uma
  pasta por 0,9 s abre a pasta na janela, e dá para continuar descendo até soltar; na mesa, segurar
  sobre uma pasta abre uma janela dela (P)
- [x] 9.10.7 Janelas: **botão-pílula** no canto do título nos apps com barra de ferramentas (o app põe o
  item `toggle-toolbar` nos menus; no Arquivos esconde a barra e a lateral, também em Visualizar ▸
  Ocultar Barra de Ferramentas, Ctrl+Alt+T); **ponto no botão fechar** com alterações não salvas
  (`ui.set_edited`, no Editor); **ícone do documento** no título (`ui.set_document`, no Editor, no
  Visualizador e na pasta do Arquivos): arrastar leva o arquivo, Ctrl+clique (ou botão direito) mostra
  as pastas do caminho e abre a escolhida; **Ctrl+`** alterna as janelas do mesmo app (atalho editável
  nas Preferências) (M)
- [x] 9.10.8 **Imprimir** (Arquivo ▸ Imprimir…, Ctrl+P) como folha do kit (`kit::print`, `Print`): impressora
  (as do CUPS, a padrão primeiro; sem nenhuma, "Adicionar…" abre Preferências ▸ Impressão), cópias,
  páginas (todas ou de/até), Salvar PDF… (folha de salvar do kit) e Pré-visualizar (abre o PDF no
  Visualizador); imprime pelo `lp`. Texto vira PDF A4 no próprio kit (Helvetica com acentos, quebra nas
  palavras, rodapé com nome e página); imagens vão direto ao CUPS e viram PDF para salvar. No Editor,
  no Visualizador (imagem ou PDF) e no Correio (a mensagem aberta, com De/Para/Data/Assunto). O
  Navegador (Firefox/NetSurf) já tem o imprimir dele (M)
- [x] 9.10.9 **Acesso às Chaves** (`glove-chaves`, `Keychain-Access`, em Utilitários): chaveiros à esquerda
  (o "login" primeiro), as senhas guardadas numa tabela com busca (nome, tipo — senha de rede, de
  Wi-Fi, de app — e data), detalhes com conta e onde, Mostrar senha, Copiar senha, Apagar (com
  alerta), Trancar/Destrancar e Mudar a Senha do Chaveiro (folha com senha atual, nova e confirmação).
  Fala com o Secret Service pelo D-Bus (zbus; sessão local "plain"); `GLOVE_CHAVES_TESTE=1` mostra
  itens de mentira e `--contar` só conta chaveiros e itens (diagnóstico sem dados pessoais) (M)
- [x] 9.10.10 **Utilitário de Rede** (`glove-utilrede`, `Network-Utility`, em Utilitários): abas Informações
  (cada interface, as de verdade primeiro: tipo, estado, endereço físico, IPs, velocidade, pacotes e
  erros), Ping, Lookup (host/dig, com o tipo de registro), Traceroute (traceroute ou tracepath),
  Whois (protocolo falado direto: IANA e o servidor indicado), Finger (porta 79) e Portas (varredura TCP
  de/até, 64 de cada vez, com o nome do serviço); saída em fonte fixa que acompanha o fim, botão Parar.
  O kit agora liga o relógio do `App::tick` também quando o app só passa a pedir depois de aberto (M)
- [x] 9.10.11 Preferências que faltavam: **Segurança** (senha ao sair do repouso e do protetor; encerrar a
  sessão depois de N minutos parado, com o aviso de contagem do glove-sair; firewall pelo ufw, com o
  estado lido de /etc/ufw/ufw.conf e Ligar/Desligar pelo pkexec), **Busca Rápida** (categorias
  Aplicativos, Preferências e Arquivos; Privacidade: pastas que a busca não olha), **CDs e DVDs** no painel
  Mídia Removível (CD/DVD de dados: abrir no Arquivos ou nada; DVD de vídeo: abrir no Vídeo, no Arquivos
  ou nada) e **Exposé e Painel** num painel próprio (os quatro cantos ativos e as teclas F9–F12; a Mesa
  ganhou o botão "Cantos Ativos…" que leva até lá). Configuração em `[security]`, `[search]` e `[media]` (M)
- Pular: Classic, .Mac/iDisk, AirPort, iSync, Internet Connect (coberto por Rede), Automator e
  Editor de Scripts (não há AppleScript no Linux); iChat fica na 10.9 (Mensagens)

## Fase 9.11 — Ícones no estilo do Tiger (comparação de 05/11/2026)

Comparando lado a lado os ícones do Glove (`cargo run -p glove-paint --example icones -- folha.png`) com
os do 10.4, todos ficaram fora da linguagem do Tiger: estão num estilo vetorial plano, de frente, com
degradês lisos, luz fraca, a elipse cinza de sombra embaixo e pouco detalhe. Os do Tiger são objetos
"de verdade": em perspectiva (vistos um pouco de cima e de lado), com materiais (metal escovado com
reflexo forte, vidro, couro, madeira, papel), luz de cima com brilhos marcados, sombra no formato do
objeto e muitos detalhes pequenos, ocupando o quadro todo.

Ordem: primeiro desenhar todos os ícones no código; só depois de aprovados vira o tema (9.11.6).

Regra: **arte própria**, com os ícones da Apple só como referência de estilo (luz, perspectiva,
materiais, paleta). Nenhum arquivo deles entra no projeto, e nenhum desenho decalca ou copia a
composição de um ícone da Apple nem usa marcas (rosto do Finder, bússola do Safari, a maçã).

- [x] 9.11.1 Base no glove-paint (`paint/src/tiger.rs`): medidas relativas ao quadrado do ícone, objetos
  inclinados (transformação dos caminhos), sombra macia no formato do objeto no lugar da elipse,
  materiais reutilizáveis (riscos de metal escovado, grão de couro, brilho de vidro, metal claro) feitos
  com um caminho só por cor (rápido: ~1,5 ms por ícone em 128 px) (G)
- [x] 9.11.2 Primeiro lote: Arquivos/pastas (azul translúcido com folhas dentro e espessura; as pastas
  especiais herdam), Terminal (monitor de alumínio escovado), Calculadora (alumínio com visor verde e teclas
  de gel), Relógio (de mesa, cromado), Correio (envelope inclinado com selo picotado e carimbo), Agenda
  (bloco de mesa com argolas e a ponta virada), Contatos (caderno de couro verde com relevo dourado,
  elástico e fita) e Lixo vazio/cheio (aço escovado furadinho, com papéis amassados). Aguardando a
  aprovação da direção para seguir (G)
- [x] 9.11.3 Os outros apps do Dock e de Aplicativos/Utilitários (Navegador, Editor, Lembretes, Busca,
  Caracteres, Captura, Monitor, Xadrez, Música, Vídeo, Registros, Informações, Ajuda, Dicionário, Livro de
  Fontes, Acesso às Chaves, Utilitário de Rede, Discos, Preferências) (G) — v0.9.13: redesenhados; Música e
  Chaves ficaram como estavam (aprovados); o Lixo cheio ganhou papéis amassados em facetas
- [x] 9.11.4 Documentos e tipos de arquivo, pastas especiais, discos, pendrives e servidores (M) — v0.9.14:
  folha com a dobra, foto, áudio, vídeo, zíper, PDF, código; HD de 3,5", pendrive, CD/DVD, servidor e Ejetar
  (`icons::mount_icon` escolhe pelo aparelho). Pedidos do teste: Terminal e Monitor viraram monitores de tubo
  com vidro brilhante, lupa com vidro de verdade, engrenagens de aço polido, pasta com margem; o app
  Arquivos ganhou ícone próprio (pasta de gel azul com um rosto sorrindo de frente)
- [x] 9.11.5 Painéis das Preferências e os ícones pequenos (barra lateral, menus, mesa) (M) — v0.9.15:
  todos os painéis redesenhados (`tiger_prefs.rs`), mouse, trackpad, chaves, clipe, janela e genérico;
  ícones próprios para Utilitário de Rede, Visualizador, Utilitário de Disco e Utilitário de Arquivo;
  Lixo de tela de arame que enche aos poucos (um papel por item, cheio com 20); relevo das pastas
  especiais reforçado nos tamanhos pequenos; Dock com mais espaço entre os ícones e os sliders de
  tamanho mostrando os pixels
- [x] 9.11.6 Depois de todos aprovados: **tema de ícones "Glove"** gerado a partir do código pelo
  `glove-arte` (PNGs de 16 a 256 px, 1× e 2×, nomes no padrão freedesktop), instalado em
  `~/.local/share/icons/Glove` e usado pelo Glove (desenhando na hora só o que muda, como o relógio do
  Dock) e pelos apps GTK/Qt; publicado num **repositório próprio** no GitHub (M) — v0.9.15:
  `glove-arte icones <pasta>` gera 84 ícones em 16 tamanhos (1.344 PNGs) com os nomes comuns do
  freedesktop/GNOME como atalhos; o tema é publicado em github.com/fabioaacarneiro/glove-icons

## Fase 9.12 — Ícones mais realistas (pedido de 07/11/2026)

Menos "desenho animado": nada de contorno preto grosso; luz de cima, chanfros, rebaixos e textura de
material. Os ícones-símbolo do Mac servem de homenagem (lembrar, sem copiar forma, marca ou composição).

- [x] 9.12.1 Disco, Terminal, Monitor de Atividade, Navegador e Arquivos (`paint/src/tiger_real.rs`) (M)
  — v0.9.16: HD em perspectiva de verdade (tampa de alumínio com os rebaixos do prato e da etiqueta,
  parafusos Torx, frente com as fendas e a luz acesa); monitor de tubo bege de frente (moldura funda,
  queixo com plaqueta, tecla de ligar e alto-falante, sobre o pé) para o Terminal e o Monitor;
  bússola de bolso cromada com coroa, mostrador azul com meridianos e agulha vermelha e prata;
  rosto em dois tons do Arquivos (perfil com nariz olhando para a direita, olhos redondos, sem traço
  preto). Correção: a janela que o app pede para abrir maximizada (porque fechou assim) agora ocupa a
  área útil certinha, e "restaurar" a devolve a 2/3 da tela, centralizada
- [x] 9.12.2 Segundo lote, pelas referências do Tiger e do Mac (M) — v0.9.17: Preferências (placa de
  alumínio escovado com o poço e a engrenagem de cinco raios); Utilitário de Disco (o HD com um
  estetoscópio; os discos nas outras telas continuam só o HD); Lixo de tela preta em losangos com aro e
  cinta cromados (o enchimento de papéis continua igual); Música (CD com a nota de vidro verde);
  Editor (carta escrita com caneta-tinteiro); Xadrez (cavalo de madeira dourada com volume, colarinho e base bojuda, na casa da ponta de um tabuleiro 2×2 cinza e branco); Fontes ("F"
  serifado de metal com tipos móveis); Visualizador (fotos com uma lupa de vidro que aumenta o pedaço de baixo); Captura (câmera
  sobre fotos impressas); Dicionário em couro vinho com "Aa"
- [x] 9.12.3 Os que ainda não seguiam as referências (M) — v0.9.18: Xadrez com o cavalo como peça
  torneada (pé, bojo e anel com as elipses na inclinação do tabuleiro; pescoço entrando no anel) e a
  cabeça redesenhada do zero (duas orelhas, focinho com a boca, bochecha, garganta recortada e crina);
  Contatos em couro marrom com costura e "@" dourado em relevo; Correio como selo picotado com
  andorinha, valor e carimbo; na barra lateral do Arquivos, Início vira uma casinha e Aplicativos um
  compasso de desenho em forma de "A" e Rede o globo de rede (os outros lugares já tinham ícone próprio)
- [x] 9.12.4 Fecho dos ícones e tema mais leve (M) — v0.9.19: o Xadrez passa a ser uma torre torneada
  (pé, bojo, coluna, anel e coroa com ameias) no tabuleiro 2×2; claquete do Vídeo com volume (lousa com
  reflexo, ripas chanfradas, giz e a sombra da ripa aberta). Tema: PNG sem perda com compressão máxima e
  as versões 2× que têm os mesmos pixels de um tamanho 1× viram atalhos para ele (840 imagens em vez de
  1.344; 7,5 MB → 4,0 MB)

## Fase 9.13 — Mais leve (pedido de 07/11/2026)

Estudo completo em `docs/MEMORIA.md`.

- [x] 9.13.1 Medição e as mudanças que valem (M) — v0.9.20: comandos `mem`/`trim` no modo de teste e a
  opção `memstats` (conta as alocações do Rust); um executável só para os 32 apps (`glove-apps`, os
  outros viram atalhos: o código fica uma vez na memória e no disco, 166 MB → 44 MB); fontes mapeadas
  do arquivo (divididas entre todos os processos). Três apps abertos: 35,0 MB → 26,0 MB. O resto da
  memória do compositor é da Mesa (custo fixo do OpenGL); parado, o Glove usa 0,1% de um núcleo

## Fase 9.14 — Instalação e pacotes (o `instalador.sh` virou `glove-setup-tool.sh` na 9.15.7) (pedido de 07/11/2026)

- [x] 9.14.1 `instalador.sh` (M) — v0.9.21: menu ou comandos para instalar em qualquer Linux (instala o
  que falta para compilar pelo apt, dnf, pacman, zypper, xbps ou apk; compila; põe os programas, a
  sessão, o PAM do desbloqueio, o tema de ícones e a documentação no prefixo, com a lista do que foi
  instalado), desinstalar (pela lista, ou pelo gerenciador quando veio de pacote) e gerar os pacotes
  .deb (Debian/Ubuntu), .tgz (Slackware, com slack-desc), .rpm (receita; o pacote sai onde houver
  rpmbuild) e Arch (.pkg.tar.zst com .PKGINFO e .MTREE, e o PKGBUILD para o makepkg). `DESTDIR=` testa
  sem mexer no sistema. A licença GPL-3 passa a acompanhar o projeto (LICENSE); os pacotes e o
  `instalar` trazem tudo, inclusive a tela de login como o serviço `glove-login` (greetd com
  configuração própria; o greetd vira dependência): ativar com `sudo systemctl enable --force
  glove-login` ou `./instalador.sh login` (guarda a anterior; `login remover` volta); ao remover o
  pacote com ela ativa, volta sozinha a tela de login anterior. Documentado no README
- [x] 9.14.2 Pacotes completos (P) — v0.9.22: a tela de login entra em todos os formatos (serviço
  `glove-login` + `lib/glove/glove-login-greetd`), com os passos de pós-instalação e pré-remoção de
  cada formato (deb, rpm, Arch `.INSTALL`, Slackware `doinst.sh`)

## Fase 9.15 — Internacionalização (pedido de 07/11/2026)

O texto em português fica no código e é a chave (`tr!("Abrir")`); as traduções ficam em
`locales/<idioma>.po` (formato do gettext). Idioma pelo `LANG` (o painel Internacional grava),
`GLOVE_LANG` força um; idioma sem tradução cai no inglês. `cargo test -p glove-i18n` acusa
qualquer texto marcado sem tradução em inglês; `tools/i18n.py` marca textos e registra as
traduções. Cuidado: texto que também é chave na lógica (ex.: comparar com "Cancelar") compara
com a tradução ou com outra coisa (o caminho, um identificador).

- [x] 9.15.1 Base e o glove-kit (M) — v0.9.23: crate `glove-i18n` (sem dependências; catálogos
  embutidos e em /usr/share/glove/locales ou ~/.local/share/glove/locales), `tr!` exposto pelo
  glove-config; Abrir/Salvar, impressão, painéis de fontes e cores e o alerta traduzidos; o menu
  Janela dos apps vai ao compositor como `@window` (não depende do idioma)
- [x] 9.15.2 Compositor: barra de menu, menu principal, Dock, Exposé, Painel, avisos e diálogos (M)
  — v0.9.24: menus da barra, do Dock, da mesa e dos extras (bateria, relógio, Wi-Fi, monitores),
  Busca Rápida (também acha as Preferências pelo nome traduzido; a coluna de categorias se ajusta
  ao idioma), Forçar Encerrar, bloqueio de tela, Painel, protetor de tela, encerramento, início da
  sessão e o relatório do `--monitores`; datas e números no formato de cada idioma (ordem da data,
  vírgula decimal); nomes de apps lidos dos .desktop no idioma em uso; chaves com contexto
  (`"Monitor|tela"`) quando a mesma palavra tem dois sentidos
- [x] 9.15.3 Preferências (G) — v0.9.25: todos os painéis; a busca de painéis entende os dois idiomas;
  listas fixas (painéis, idiomas, serviços, regiões) traduzidas onde são mostradas; nomes de apps dos
  .desktop no idioma em uso; `tools/i18n.py candidatos|aplicar` marca uma pasta inteira e separa os
  textos que também são chave da lógica
- [x] 9.15.4 Arquivos (M) — v0.9.26: janelas, barra lateral, Obter Informações, transferências, Lixeira,
  servidores e preferências; separador decimal do idioma (`virgula()`) em todos os apps; todos os apps
  passam a depender do glove-config (para o `tr!`); `tools/i18n.py consertar` desfaz o `tr!` onde o
  compilador não aceita (listas fixas e padrões de match)
- [x] 9.15.5 Os outros apps (G) — v0.9.27: os 30 apps restantes (Correio, Editor, Visualizador, Monitor,
  Agenda, Contatos, Fontes, Caracteres, Dicionário, Utilitário de Rede, Discos, Terminal, Busca,
  Lembretes, Música, Xadrez, Captura, Vídeo, Ajuda com os textos de ajuda, Registros, Calculadora…);
  datas por extenso e meses abreviados (também no ícone da Agenda) na ordem de cada idioma; a tecla
  decimal das calculadoras mostra o separador do idioma; protocolos (IMAP, SMTP, vCard, iCalendar,
  datas de e-mail) continuam no formato padrão
- [x] 9.15.6 Nomes do Dock e dos apps (configuração), tela de login e boas-vindas (M) — v0.9.27: os nomes
  gravados na configuração continuam em português e são traduzidos ao mostrar (Dock, barra de menu,
  Busca Rápida); atalhos, layouts de teclado, cores, rótulos e sons de alerta também
- [x] 9.15.7 Instalador vira `glove-setup-tool.sh` em português e inglês; README em inglês (M) — v0.9.28:
  mensagens, menu, perguntas ([S/n] ou [Y/n]) e ajuda no idioma do sistema; comandos também em
  inglês (install, uninstall, deps, all, login remove, help); descrições dos pacotes e scripts dentro
  deles em inglês; `README.en.md`

## Fase 9.16 — glove-ui: a biblioteca dos apps (pedido de 07/11/2026)

O instalador do sistema (Fase 11) vai ser feito com ela.

- [x] 9.16.1 Repositório próprio (M) — v0.9.29: o glove-kit vira **glove-ui**, e vai junto com o
  glove-paint, o glove-config e o glove-i18n para github.com/fabioaacarneiro/glove-ui; o Glove usa
  como submódulo em `ui/` (compila sem internet; cada versão do Glove aponta para uma versão exata);
  os catálogos de tradução são somados na compilação (`locales/` da glove-ui + `GLOVE_LOCALES` do app)
- [x] 9.16.2 Documentação, exemplos e modelo de app (M) — v0.9.30 (glove-ui v0.2.1): guia em português e
  inglês (`docs/GUIA.md`, `docs/GUIDE.md`), exemplos `ola`, `formulario` e `lista`, e a pasta `modelo/`
  (app pronto para copiar, com menus e traduções; compila baixando a glove-ui do GitHub); a glove-ui
  re-exporta `tr!` e as configurações; um app escrito em outra língua pode trazer `pt.po`

## Fase 10 — O "Tiger" "como deveria ter sido" (depois de cumprir toda a era)

Ideias para depois das fases 1 a 9.11: o que veio depois do Tiger (ou nunca veio), redesenhado no
visual gel. Cada uma será detalhada antes de começar.

- [x] 10.1 Grade de apps em tela cheia, com pasta e busca (M) — v0.10.1: "Todos os Apps" abre pelo
  Dock (ícone novo, logo depois do Arquivos; configurações antigas ganham o ícone), pela tecla F4 ou
  por um canto ativo. Desenhada pelo compositor (`grade.rs`) sobre a tela escurecida: campo de busca
  no alto (digitar já filtra), ícones grandes em páginas com pontinhos, e a pasta **Utilitários**
  (mesma regra do Arquivos: categorias System/Utility/Settings/Monitor e os utilitários do Glove).
  Setas escolhem, Enter abre, Esc limpa a busca, sai da pasta ou fecha; roda do mouse, dois dedos
  no touchpad e Page Up/Down trocam de página; clicar fora fecha. O campo e a grade são texturas
  separadas (o cursor pisca sem redesenhar os ícones) e são soltas ao fechar.
- [x] 10.2 Mesas virtuais integradas ao Exposé (M) — v0.10.2: 4 mesas por padrão (1 a 9 em
  Preferências ▸ Exposé e Painel; 1 desliga). Ctrl+Super+←/→ trocam de mesa (as janelas deslizam de
  lado e um aviso mostra as mesas); com Shift, a janela da frente vai junto. No Exposé (F9), uma faixa
  no alto mostra cada mesa com as janelas dela em miniatura: clicar vai até a mesa, arrastar uma
  janela até outra mesa leva a janela para lá. O Dock, a troca de apps e o menu Janela (que lista as
  janelas das outras mesas com o número) vão até a mesa da janela. As janelas das outras mesas saem
  do espaço como as ocultas (`mesas.rs`), sem custo de desenho.
- [x] 10.3 Olhada Rápida no Arquivos (M) — v0.10.3: Espaço (ou Arquivo ▸ Olhada Rápida, Ctrl+Y) abre
  uma janela escura com a prévia do item escolhido: imagens (com as dimensões), a primeira página do PDF
  (pelo `pdftoppm`), texto e código (o começo do arquivo, com rolagem) e, nos outros, o ícone grande. Ela
  segue a escolha: as setas, nela ou no Arquivos, passam de item. Espaço ou Esc fecham; Abrir abre no app
  do tipo. Na glove-ui, `ui.redraw_all_windows()` redesenha as outras janelas do app.
- [x] 10.4 Central de avisos (M) — v0.10.4: o Glove atende o serviço padrão de notificações do Linux
  (`org.freedesktop.Notifications`, o do `notify-send`, Firefox, Thunderbird…) numa thread (zbus) e mostra
  cada aviso num balão fumê no canto de cima à direita (6 s; críticos ficam até clicar). O balãozinho
  na barra de menu mostra quantos não foram lidos e abre a central, com os últimos 60 avisos, Não
  perturbe (sem balões, menos os críticos) e Limpar. Clicar num aviso responde ao app ("default") e traz o
  app à frente; o × dispensa. Se outro serviço já atende (dentro de outro desktop), o Glove não interfere.
- [x] 10.5 Gestos de trackpad com vários dedos (P) — v0.10.5: na sessão própria (libinput), 3 dedos para
  cima abrem o Exposé e para baixo as janelas do app (com o Exposé aberto, voltam); 3 dedos para os lados
  trocam de mesa virtual (o conteúdo acompanha os dedos; no Exposé, troca e continua nele); pinçar com 4
  dedos abre Todos os Apps e abrir os 4 dedos mostra a mesa. Liga e desliga em Preferências ▸ Trackpad
  (`gestos.rs`). Voltar/avançar com dois dedos fica com cada app (é rolagem horizontal).
- [x] 10.6 Abas no Arquivos, no Editor e no Terminal; janelas em tela cheia (G) — v0.10.6:
  - **Tela cheia**: Ctrl+Super+F ou Janela ▸ Entrar em Tela Cheia (e o pedido dos apps, como o F11 do
    Firefox ou o vídeo): a janela ocupa o monitor sem barra de título; a barra de menu e o Dock saem
    de cena e aparecem quando o mouse encosta no alto. O mesmo atalho volta ao tamanho de antes.
  - **Abas**: faixa de abas da glove-ui (`ui.tab_strip`, com × e +), que só aparece com mais de uma.
    Terminal (Ctrl+Shift+T, cada aba com o seu shell; a glove-ui observa vários descritores com
    `ui.watch_fd`), Editor (Ctrl+Shift+T; Abrir… abre numa aba nova; fechar uma aba com alterações
    pergunta antes) e Arquivos (Ctrl+T na mesma pasta, "Abrir em Nova Aba" no menu de uma pasta; cada aba
    com a sua navegação). Ctrl+Page Up/Down trocam e o Fechar fecha a aba.
- [x] 10.7 Cópias de Segurança (G) — v0.10.7: app novo (`glove-copias`, em Utilitários). Escolhe-se um
  disco externo (ou pasta); a pasta pessoal é copiada para `Glove Backups/<computador>/<data>`. Arquivos
  iguais aos da cópia anterior viram links fixos: cada cópia parece completa e só o que mudou ocupa espaço.
  Ficam todas as das últimas 24 h, uma por dia no último mês e uma por semana antes disso; com o disco
  quase cheio, as mais velhas saem. O Glove chama `glove-copias --auto` de hora em hora (10 min depois de
  entrar): copia se estiver ligado, com o disco conectado e sem cópia na última hora, e avisa na central.
  A janela tem a linha do tempo à esquerda, o conteúdo da cópia escolhida (sem os ocultos), Restaurar
  (volta ao lugar de origem; se já existir, com "(restaurado)" no nome) e Mostrar no Arquivos. Ficam de
  fora caches e lixeiras (`~/.config/glove/copias.toml`).
- [x] 10.8 Central de Apps (G) — v0.10.8: app novo (`glove-central`). Abas Buscar (Flatpak e apt juntos;
  no apt, o nome que começa com a busca primeiro e bibliotecas por último), Instalados (os apps com janela
  do apt, pelos donos dos `.desktop`, e os Flatpaks) e Atualizações (apt e Flatpak, com Procurar
  Atualizações e Atualizar Tudo). Instalar, Remover e Abrir no app escolhido; sem nenhum remoto do
  Flatpak, Ativar o Flathub (na conta do usuário). O apt pede a senha numa folha da janela e roda com
  `sudo -S` (o Glove não tem agente do polkit): a senha vai só para o sudo, nunca para a tela ou o disco.
- [x] 10.9 Fotos, Gravador e Mensagens (G) — v0.10.9: três apps novos, com ícones próprios.
  - **Fotos** (`glove-fotos`): a pasta Imagens em miniaturas por mês (feitas em duas threads; só as que
    aparecem ficam na memória), álbuns pelas subpastas, tamanho das miniaturas, a foto grande com setas,
    Apresentação (Espaço) e Abrir no Visualizador.
  - **Gravador** (`glove-gravador`): grava em WAV pelo `pw-record` (ou `parecord`/`arecord`) em Música ▸
    Gravações, com o tempo, os LEDs de nível e a onda; ouvir, mover para a Lixeira, mostrar no Arquivos.
  - **Mensagens** (`glove-mensagens`): IRC (Libera.Chat por padrão, com TLS), conversas na lateral com as
    não lidas, balões (os seus em azul), /join, /part, /msg, /me, /nick; mensagem particular ou com o seu
    apelido, com a janela no fundo, vira aviso na central.

## Fase 11 — Instalador do sistema e ISO Debian (depois da Fase 10; testada antes de fechar)

- [x] 11.1 Instalador do sistema (G) — v0.11.1, **a testar numa máquina virtual**: `glove-instalador`,
  assistente da glove-ui (Introdução, Idioma e Teclado, Fuso Horário, Disco, Conta, Resumo, Instalação).
  Disco inteiro (GPT: EFI de 512 MiB + ext4; no modo BIOS, a partição de 1 MiB do GRUB + ext4) ou ao lado
  de outro sistema no maior espaço livre (UEFI, GPT, reaproveitando a partição EFI dele). Copia o sistema
  com `unsquashfs` da imagem do pendrive, grava fstab (UUIDs), nome, idioma, fuso e teclado, cria a conta
  (grupo sudo; a senha vai pelo `chpasswd`, nunca nos argumentos), tira o que é do sistema ao vivo
  (login automático, instalador no início, pacotes live-*), refaz o initramfs e instala o GRUB (UEFI,
  com a cópia em `EFI/BOOT` para máquinas que esquecem a entrada, ou BIOS). Só instala no Glove ao vivo;
  em outro sistema abre só com `--simular`, que mostra os comandos sem executar nenhum. A tela de login
  ganhou login automático opcional (`/etc/glove/autologin`, usado pela ISO).
- [x] 11.2 `glove-setup-tool.sh iso` (G) — v0.11.2, **a testar**: gera o .deb, baixa o live-build e o
  debootstrap oficiais do Debian (a versão mais nova do repositório) para `iso/ferramentas` e monta
  com eles uma ISO Debian 13 (trixie) híbrida (pendrive ou DVD, UEFI e BIOS) em `iso/`, fora do Git:
  o Glove, o Firefox ESR, PipeWire, NetworkManager, firmwares comuns, Flatpak (com o Flathub) e o
  instalador. O sistema ao vivo entra sozinho no Glove (usuário `glove`, em português com teclado ABNT2)
  e abre o instalador. `glove-setup-tool.sh iso testar` liga a ISO no QEMU (UEFI se houver o OVMF),
  com um disco virtual de 32 GB para testar o instalador. A lista de pacotes e o ajuste do sistema ao
  vivo ficam em `data/iso/`.
- [x] 11.3 Bateria que o firmware não reconhece (M) — v0.11.3: a leitura da bateria vira a biblioteca
  `glove-energia` (vinda do Mide), usada pela barra e pelas Preferências. Três caminhos: o kernel; o
  arquivo do serviço `cros-ec-battery` e o EC do Chromebook (`/dev/cros_ec`), quando o firmware diz
  "bateria ausente". Remendos para baterias paralelas: carga pela energia quando falta `capacity`,
  estado "Unknown" decidido pelo adaptador (inclusive carregador USB-C), corrente com sinal, saúde
  escondida quando o chip informa uma capacidade de projeto absurda. Tempo até acabar e até carregar
  pela potência suavizada ou, sem potência, pela queda da carga nos últimos minutos. O menu da bateria
  mostra também "na tomada, sem carregar", a potência, a saúde e os ciclos. Corrigidas as chaves de
  tradução com contexto da Fase 10 (em português apareciam "Avisos", "Gravador" e "Instalador" no
  lugar de "Limpar", "Gravação" e "Voltar"; a pasta das gravações passa a ser Música ▸ Gravações).
- [x] 11.4 Todos os Apps como deveria ter sido (G) — v0.11.4 (glove-ui v0.2.5): ícone novo (disco de
  alumínio com aro de vidro azul e um foguete retrô, arte própria); a grade fica sobre o papel de
  parede desfocado, com o Dock na frente e sem a barra de menu, janelas e ícones da mesa. Pastas
  abrem numa faixa de tecido escuro que separa a grade, com bico e brilho azul, e nome editável.
  Modo de edição: segurar faz os ícones balançarem; arrastar muda a ordem e vira a página na
  borda; app sobre app cria pasta; sobre pasta, entra nela; para fora da faixa, sai (pasta vazia
  some). A arrumação fica em `grade.json`. Os ícones viram imagens prontas e a grade só as compõe,
  então o balanço custa pouco. Na glove-ui, a folha Abrir/Salvar faz a janela crescer quando ela é
  pequena demais (e voltar depois): o painel do Vídeo abria a folha espremida; ele também passa a
  ser redimensionável.
- [x] 11.5 Glove OS (G) — v0.11.5 (glove-ui v0.2.6): a ISO vira a distro **Glove OS**, Debian 13 por
  dentro. Pacote `glove-os` (só na ISO): desvia o `os-release` e o `/etc/issue` do Debian (ficam com
  `.debian`) e escreve os do Glove OS, refeitos depois de cada apt (`NAME="Glove OS"`,
  `PRETTY_NAME="Glove OS 0.11.5 (Debian 13 trixie)"`, mas `ID=debian`, `VERSION_ID` e o codinome do
  Debian, para os programas); logo da luva de gel mordida (ícones hicolor `glove-os`), fastfetch e
  neofetch com a luva em blocos, `GRUB_DISTRIBUTOR="Glove OS"`, papel de parede do Glove OS como
  padrão onde ele existe. A logo substitui a bolinha na barra de menu, no Sobre (que mostra "Glove
  OS" e a base Debian no Glove OS), no login, nas boas-vindas e no instalador. A ISO se chama
  `glove-os-VERSÃO-amd64.iso`, o menu de boot diz "Glove OS" e tem imagem de fundo própria.
- [x] 11.6 Vídeo e Música completos (G) — v0.11.6 (glove-ui v0.2.7): **Vídeo** com menus Arquivo
  (abrir, abrir endereço, recentes, mostrar no Arquivos), Controles (pulos de 10 s e 1 min, anterior e
  próximo da pasta, velocidade, repetir, volume, sem som), Vídeo (tela cheia, tamanho, proporção,
  capturar quadro), Áudio (faixa, atraso) e Legendas (mostrar, faixa, carregar legenda, atraso,
  tamanho), lidos do mpv pelo soquete JSON, e Preferências (continuar de onde parou, próximo da pasta
  ao terminar, placa de vídeo, idiomas). **Música** com barra lateral (Biblioteca, Tocadas
  Recentemente, listas M3U), navegador de Artistas e Álbuns, aleatório e repetir (todas ou uma),
  pastas extras de biblioteca, etiquetas pelas pastas quando faltam, aviso de música nova e
  preferências guardadas. A luva entra no lugar da bolinha também na tela de encerramento, no painel
  "Iniciando sessão", no tema do Plymouth e na Ajuda.
- [x] 11.7 Correções (P) — v0.11.7 (glove-ui v0.2.8): apps Chromium/Electron (VS Code) voltavam
  congelados depois de minimizar: a janela minimizada continuava "ativa" e, ao voltar, não recebia
  configuração nova (o Chromium só volta a desenhar com ela). Agora minimizar desativa e restaurar
  sempre manda uma configuração. A folha Abrir/Salvar numa janela que cresceu para ela ocupa a
  janela inteira (sem margem cinza). Preferências do Vídeo e da Música maiores e redimensionáveis.
- [x] 11.8 Papel de parede do Glove OS (P) — v0.11.8 (glove-ui v0.2.9): a imagem "Glove OS" (a luva
  sobre o azul) vem no pacote glove, em `share/glove/papeis/glove-os.png`; é o padrão de quem ainda
  não escolheu um e o primeiro de Preferências ▸ Mesa ▸ Imagens do Glove.
- [x] 11.9 Placa de vídeo para os apps e correções (M) — v0.11.9 (glove-ui v0.2.10): o Glove anuncia o
  **linux-dmabuf** (v4, com a placa principal; nos dois modos), então mpv, Firefox, VS Code, jogos e o
  XWayland desenham pela placa de vídeo (antes o Mesa não achava a placa: caía no llvmpipe, o OpenGL
  no processador, ou o mpv nem abria). O ícone do Navegador abre o Firefox com o perfil de sempre do
  usuário (antes, um perfil separado do Glove). As Preferências ganham rolagem (`scroll_view` na
  glove-ui) quando o painel não cabe, a janela que cresce sozinha sobe para não passar do Dock, e os
  nomes dos atalhos cabem na coluna (rótulo maior que a coluna termina em "…"). O
  `glove-setup-tool.sh` sincroniza a glove-ui (pasta `ui/`) antes de compilar: depois de um
  `git pull`, a glove-ui velha fazia a compilação falhar.
- [x] 11.10 Correções (P) — v0.11.10 (glove-ui v0.2.11): a ampliação do Dock travava porque a cada
  movimento do mouse o Dock inteiro era redesenhado na CPU (~6 ms por quadro em 1×, ~23 ms em 2×; as
  sombras dos ícones saíam de um cache de 96 itens que a ampliação esgotava). Agora a GPU monta o
  Dock em peças: cada ícone com a sombra é desenhado uma vez por faixa de tamanho e só é posicionado
  e escalado; a prateleira só é refeita quando muda de tamanho (preparar o quadro: ~5 ms → ~0,2 ms).
  O painel de senha da tela bloqueada aparece no monitor onde está o mouse. A grade "Mostrar Todos"
  das Preferências ocupa a largura toda dentro da área com rolagem (nada cortado à esquerda nem
  embaixo) e a janela fica da altura da grade. `GLOVE_PROF=1` faz o compositor registrar a cada 2 s
  quadros por segundo e o tempo de preparar e desenhar.
- [x] 11.11 Correções (P) — v0.11.11 (glove-ui v0.2.12): Alt+Tab alterna as janelas do mesmo app
  (antes Ctrl+`; configurações com o padrão antigo são atualizadas), juntando pelo app_id (ou pela
  classe nos apps X11), não pelo processo: apps que abrem um processo por janela também entram.
  "Todos os Apps": trocar de página desliza as páginas de lado (a nova entra pela direita indo para a
  frente, pela esquerda voltando; só as imagens prontas andam, nada é redesenhado) e as bolinhas
  ficam paradas. Ícone do Lixo: o fundo do cesto curva para baixo, como deve ser na perspectiva.
- [x] 11.12 Correções (P) — v0.11.12 (glove-ui v0.2.13): a folha de Salvar travava porque relia
  do disco, a cada quadro, o conteúdo de todas as pastas das colunas; agora lê uma vez. Nova Pasta
  não funcionava: o teclado ficava no "Salvar como:" e o Enter salvava o arquivo. Agora o campo pega
  o teclado, o nome padrão vem marcado e a primeira tecla o troca, Esc desiste e, criada a pasta, o
  teclado volta ao nome do arquivo. Instalador: troca os programas pelo nome (dá para instalar com o
  Glove aberto), arquivos com dono root, e oferece remover o pacote .deb/.rpm/Arch se houver.

## Fase 12 — Editor de documentos (pedido de 09/11/2026)

Um Editor de Texto bom o bastante para livro, trabalhos da faculdade, formulários e relatórios, sem
precisar de um Word. RTF é o formato padrão (abre no Word, LibreOffice e TextEdit); `.txt` continua
texto simples, com Formatar > Converter em Texto Rico / Simples. Atalhos com Ctrl por enquanto (a troca para o
Command do Mac, quando decidida, vale para todos os apps). O usuário testa a fase inteira no fim.

- [x] 12.1 Base do texto rico (G) — v0.12.1 (glove-ui v0.2.14): estilo de cada trecho (fonte, tamanho, negrito, itálico, sublinhado,
  tachado, cor, marca-texto) e de cada parágrafo (alinhamento, recuos, espaçamento, tabulações) junto
  com o texto; desfazer/refazer e copiar/colar mantêm o estilo dentro do Editor
- [x] 12.2 Caracteres (M) — v0.12.2: aplicar ao trecho selecionado (ou ao que se vai digitar); menu Formatar >
  Fonte (Mostrar Fontes, Negrito, Itálico, Sublinhado, Tachado, Maior, Menor, Mostrar Cores); painel de
  Fontes e de Cores agindo na seleção; linhas com fontes misturadas
- [x] 12.3 Parágrafos (M) — v0.12.3: alinhamento (esquerda, centro, direita, justificado) por parágrafo; régua
  com recuo da primeira linha, esquerdo, direito e tabulações arrastáveis; espaçamento entre linhas e
  antes/depois (Formatar > Texto > Espaçamento)
- [x] 12.4 RTF (G) — v0.12.4: gravar e ler (padrão dos documentos novos); abre RTF do Word, LibreOffice e TextEdit
  (fontes, cores, parágrafos, ignorando o que não conhece); Converter em Texto Simples / Rico
- [x] 12.5 Páginas (G) — v0.12.5: modo página (folhas A4 ou Carta sobre fundo cinza), margens, Configurar
  Página, quebra de página (Inserir > Quebra de Página); o modo "ajustar à janela" continua existindo
- [x] 12.6 Cabeçalho, rodapé e notas (M) — v0.12.6: cabeçalho e rodapé com número de página, total, título e
  data; primeira página diferente (capa sem número); notas de rodapé numeradas no pé da página
- [x] 12.7 Estilos e listas (M) — v0.12.7: Título, Capítulo, Seção, Subseção, Corpo, Citação; listas com
  marcadores e numeradas (Tab aprofunda); sumário gerado dos capítulos; modelo ABNT (margens 3/2 cm,
  Times 12, 1,5, recuo de parágrafo, número de página no canto, capa sem número)
- [x] 12.8 Tabelas (G) — v0.12.8: inserir tabela, acrescentar/remover linhas e colunas, juntar células, bordas e
  largura das colunas (formulários e relatórios); gravadas e lidas no RTF
- [x] 12.9 Imprimir e exportar (G) — v0.12.9 (revisto na v0.12.10): PDF vetorial gerado pelo próprio
  Editor (as mesmas folhas da tela, com cabeçalho, rodapé, notas, tabelas e listas; fontes embutidas
  e texto que se copia); Imprimir usa esse PDF. O formato do Editor é só o RTF (pedido do usuário):
  .docx e .odt, que dependiam do LibreOffice, saíram. Guia de uso em docs/USO.md e docs/USAGE.md.
- [x] 12.10 Imagens (M) — v0.12.11: Inserir > Imagem… (PNG, JPEG e WebP) ou arrastar o arquivo para o
  documento; a imagem fica na linha, com o alinhamento do parágrafo, e diminui para caber na coluna;
  clique seleciona e o canto redimensiona (sem deformar; Desfazer volta). Gravada dentro do RTF
  (\pict com \pngblip/\jpegblip, como o Word); as imagens de RTFs do Word e do LibreOffice aparecem
  no Editor. No PDF e na impressão: JPEG como está, PNG com transparência.
- [x] 12.11 Zoom à mão (P) — v0.12.12: barra no pé da janela com − / porcentagem / + (e Ajustar à
  Largura), a página do cursor e as palavras; Ctrl + roda amplia em volta do ponteiro; Ctrl+Shift+.
  e Ctrl+Shift+, aumentam e diminuem, Ctrl+0 = 100%; barra de rolagem horizontal quando a folha não cabe.

## Fase 13 — Computadores mais simples (pedido de 09/11/2026)

O usuário notou o Glove mais pesado que o XFCE num dual-core com vídeo integrado e 4 GB.
O que mais pesa: os apps desenham tudo no processador (tiny-skia) e redesenhavam a janela
inteira a cada movimento do mouse, mesmo sem mudar nada; e os efeitos do compositor
(sombras, animações, ampliação do Dock) gastam o vídeo integrado.

- [x] 13.1 Mouse passando não redesenha (G) — v0.12.14: o kit guarda as áreas que reagem ao mouse
  em cada quadro; movimento sem entrar nem sair de nenhuma (e sem botão) não pede quadro. Quem lê
  a posição direto (arrastar, seguir o ponteiro) continua recebendo todo movimento. Áreas que, ao
  serem cruzadas, não mudaram nenhum pixel são aprendidas como mudas. Medido na sessão oculta, 80
  movimentos: Editor 80 → 0 quadros, Arquivos 80 → 10, Preferências 80 → 6; Terminal, em 40 movimentos, 40 → 0.
- [x] 13.2 Reduzir efeitos (M) — v0.12.14: Preferências > Aparência. Animações do compositor
  (minimizar, Exposé, mesas, Todos os Apps) terminam no quadro seguinte; sem ampliação do Dock, sem
  pulo ao abrir, sem sombras de janela; nos apps, sem o pulso do botão do alerta, progresso e
  giratório mais lentos, sem animação de redimensionar. Vale na hora (o Config::load liga o ajuste).
- [ ] 13.3 Medir no computador do usuário (P): `GLOVE_PROF=1` na sessão e nos apps, para escolher
  o próximo passo com números (o que ainda pesa: compositor, apps, fontes).
- [x] 13.6 O que abre sozinho (M, v0.12.18; painel próprio na grade das Preferências na v0.12.22): Contas ▸ Itens de Início ganhou as abas Aplicativos e
  Serviços. Aplicativos mostra quanto cada item gasta agora (RSS dos processos da conta, pelo nome
  do programa). Serviços lista os do systemd que costumam pesar e quase sempre podem ser desligados
  (impressão, Bluetooth, modems, Avahi, AnyDesk, SSH, Docker, servidores de desenvolvimento, Exim,
  atualizações automáticas, indexador do GNOME…), só os instalados, com estado e memória
  (`systemctl show`); ligar/desligar é `enable/disable --now`, com a senha de administrador numa folha da janela e `sudo -S` nos do sistema (v0.12.23: o Glove não tem agente do polkit e o pkexec ficava esperando para sempre), numa
  linha à parte. Monitor de Atividade ▸ Processo ▸ Itens de Início…/Serviços…; `glove-prefs
  servicos`. O Glove deixa de abrir pasystray, xapp-sn-watcher e o applet de impressora (volume já
  é dele; não há bandeja para os ícones).
- [ ] 13.4 Guardar desenhado o que não muda (G): fundo listrado e barras das janelas como imagem
  pronta, redesenhando só o conteúdo.
- [x] 13.5.1 Correção crítica (v0.12.24, glove-ui 0.2.25): juntar as áreas mudadas custava o cubo
  da quantidade (`merge_rects`). Com a tela do Terminal cheia e rolando (um `ls`, ou um comando
  longo voltando do histórico) eram milhares de letras mudadas: um quadro levava de 2,6 a 10 s de
  CPU. Agora, com muitos pedaços, uma passada linear junta os vizinhos (letras viram trechos) e
  depois faixas; a busca do melhor par só roda com até 24. O mesmo quadro: ~8 ms.
- [~] 13.5 Menos desenho por tecla e clique (G). Feito na v0.12.15, medido no Editor digitando:
  14,2 → 4,2 ms por letra. (a) Ui::settled: o app avisa que o quadro já saiu certo e o kit pula a
  segunda passada (antes, todo quadro com teclado ou clique era desenhado duas vezes); o Editor usa
  quando nada acima do documento mudou (barra, régua, abas). (b) Imagens do documento copiadas
  direto (Canvas::blit_pixmap), sem transformação: 1,5 ms → quase nada; e certas em HiDPI (antes
  sairiam com metade do tamanho). (c) A folha: sombra só nas beiradas e contorno em fios (2 → ~0,5 ms).
  Na v0.12.16: o Arquivos também (teclado e menus são tratados antes de desenhar; sem renomear,
  menu ou folha abertos, o quadro já sai certo): seta 8,2 → 4,3 ms; e o brilho do metal calculado
  numa linha só e repetido (Canvas::metal_sheen), idêntico na tela: 4,3 → ~3,2 ms, e vale para todos
  os apps de metal. Terminal (0,7 ms) e Notas (0,9 ms) já eram baratos.
  Na v0.12.17: o arrasto de janelas dava um tranco por segundo. A rede de segurança do compositor
  (vblank perdido) liberava a cada 1 s toda tela com quadro esperando, descartando o flip em curso;
  agora a tela guarda desde quando espera (Head.pending: Option<Instant>) e só é liberada após 1 s
  de espera real. Achado por darkstarfire (PR #1).
  Na v0.12.19, o redesenho parcial para todo app (glove-ui 0.2.22), sem o app precisar dizer o que
  mudou: (a) o Canvas anota cada operação de desenho (área em pixels + impressão digital dos
  parâmetros: caminho, tinta, texto, pixels da imagem); (b) a cada quadro o app roda primeiro só
  anotando, sem pintar (Canvas::start_record(true)); (c) a lista é comparada com a do quadro
  anterior (diff_ops, tolera operações que entram ou saem) e as áreas diferentes são juntadas em até
  3 retângulos (merge_rects); (d) o app roda de novo pintando só nelas (Canvas::set_region, que vale
  junto com o set_clip do app, em superfícies encaixadas com 3 px de folga). Rascunhos (Ui::clipped,
  editor de texto) entram na lista operação por operação (begin_sub/end_sub). Janela nova ou de
  tamanho novo pinta tudo de uma vez, já anotando. `GLOVE_FULL_REDRAW=1` volta ao jeito antigo;
  `GLOVE_CHECK_DAMAGE=1` pinta também o quadro inteiro e avisa se o parcial sair diferente.
  Medido (antes → agora, por tecla): Editor 6,7 → 0,9 ms; Notas 1,6 → 0,45 ms; Arquivos em ícones
  4,6 → 2,2 ms; em lista (pasta com 400 itens) 15,4 → 7,8 ms. No Arquivos, a lista de cada pasta
  passou a ser compartilhada (Rc) em vez de copiada a cada consulta.
  Falta: no Arquivos o que sobra é a conta do próprio app a cada quadro (ordenar e montar as linhas),
  não mais o desenho.

## Fase 14 — Captura de tela com desenho (pedido de 10/11/2026)

- [x] 14.1 Captura (v0.12.20): a janela abre em "Uma área" (depois Uma janela e Tela inteira).
  Toda captura vai para a área de transferência: quem guarda é o compositor
  (Glove::copy_file_to_clipboard, com image/png além da lista de arquivos), então vale sem
  nenhum app aberto. Os apps pedem o mesmo com Ui::copy_file_kept ("COPIAR" no canal dos menus).
- [x] 14.2 Desenhar no Visualizador (v0.12.20): a captura abre com `glove-view --desenhar`. Faixa
  com 8 cores e 4 espessuras, Desfazer, Limpar e Salvar; os traços ficam em pixels da imagem e só
  entram nela ao salvar (PNG por cima; JPEG ou imagem reduzida, num arquivo novo ao lado), girar ou
  copiar. Fechar ou trocar de imagem com desenhos não salvos pergunta antes. Glifo novo
  (Glyph::Pencil) e Canvas::stroke_pen na glove-ui 0.2.23.
- [x] 14.4 Seta de redimensionar (v0.12.21): na borda das janelas (e enquanto se redimensiona,
  inclusive pelo puxador do app) a seta vira a de duas pontas: ↔, ↕, ⤡ ou ⤢, desenhadas por código
  (chrome::cursor_resize). A até 18 px de um canto, a borda redimensiona na diagonal.
  `GLOVE_SHOT_CURSOR=1` põe o cursor nas capturas (depuração).
  Falta: os apps do Glove pedirem a própria seta (texto, mão, puxador) ao compositor.
- [x] 14.5 Monitor desconectado (v0.12.25): `rescue_windows` passou a saber de onde veio cada
  janela (`snapshot_outputs` guarda os monitores antes da mudança). As do monitor que saiu vão
  para o centro do principal; maiores que ele encolhem para 90% da área útil; em zoom continuam
  em zoom na área útil dele (antes iam com o tamanho e o lugar do monitor antigo); em tela cheia,
  na tela inteira. As do monitor que ficou acompanham a posição nova dele. Vale para minimizadas,
  ocultas e de outras mesas. Teste: comando `fakeout add L A [left]` / `to` / `remove` do modo
  de depuração (monitor de mentira no backend winit).
- [x] 14.6 Janelas novas no centro (v0.12.26): `place_new_window` não usa mais cascata nem o
  terço de cima; `centered()` põe a janela no meio da área útil, igual para Wayland e X11.
  `recenter_if_fresh`: por 2,5 s depois de abrir, se o app muda o tamanho e a janela ainda está
  onde o Glove a pôs, ela é centralizada de novo (apps X11 que aparecem pequenos e crescem).
- [x] 14.6.1 Cascata só entre janelas do mesmo app (v0.12.27): `new_window_loc` vê em que
  degraus (26 px) estão as outras janelas do app em relação ao centro delas (`cascade_slot`,
  com folga de 6 px) e usa o primeiro livre (`cascade_step`, 6 degraus). Diálogos (com janela
  dona) ficam no centro.
- [x] 14.7 Abrir/Salvar redimensionável (v0.12.28, glove-ui 0.2.26): o `glove-escolher` (janela
  do portal) era criado com `fixed: true`; agora tem mínimo de 480×300 e cresce à vontade. A
  folha dentro dos apps ganhou um puxador no canto (`sheet_fit`, `FileBrowser::sheet_size`):
  cresce dos dois lados, até a janela do app.
- [x] 14.8 Tela do GRUB com o papel de parede do Glove OS (v0.12.29): `glove-setup-tool.sh grub
  [remover]` (e a pergunta no fim do `instalar`) copia a imagem para `/boot/grub`, define o
  `GRUB_BACKGROUND` e põe `data/grub/06_glove` (texto branco) em `/etc/grub.d`. Na ISO é automático:
  o pacote `glove-os` leva o `GRUB_BACKGROUND` e o `06_glove`, e o menu de boot ao vivo usa o papel
  de parede (`data/iso/includes.binary`) com o menu embaixo da luva (`data/iso/bootloaders`: tema do
  GRUB e `stdmenu.cfg` do syslinux, que o live-build copia por cima dos dele).
- [x] 14.9 Preferências redimensionável (v0.12.30, glove-ui 0.2.27): a janela deixou de ser
  `fixed`. `Ui::set_window_min_size` (no lugar de `set_window_size`) manda o tamanho do painel
  como mínimo a cada quadro: a janela acompanha o mínimo (com a animação de sempre) até o usuário
  aumentar; o que ele aumentou é guardado por eixo (`chosen_size`/`floor_size`) e continua nos
  outros painéis. No kit, o tamanho que o compositor repete nas configurações (foco) só vale
  quando muda: antes desfazia o tamanho que o app tinha escolhido depois.
- [x] 14.9.1 Os painéis acompanham a janela (v0.12.31): `grow()` (glove-prefs) dá a altura que
  sobra além do tamanho natural do painel; a caixa de abas e a lista principal de cada painel
  somam esse valor (Contas, Itens de Início, Mesa e Protetor, Internacional, Som, Rede, Data e
  Hora, Teclado, Energia, Acesso, Busca, Bluetooth, Compartilhamento, Monitores, Atualização,
  Disco de Inicialização, Fala, Impressão). O mínimo da janela é o tamanho sem esse crescimento
  (`pane_natural`). Painéis que são só formulário ficam como estavam (sobra espaço embaixo).
- [x] 14.10 Bloqueio antes de qualquer repouso ou hibernação (v0.12.32; falha achada no uso real
  em 12/11/2026: tampa fechada com HDMI, o HDMI saiu, o logind suspendeu e hibernou, e a sessão
  voltou sem senha). `watch_sleep` (lock.rs) acompanha o `PrepareForSleep` do logind numa thread
  (zbus, barramento do sistema) e segura o repouso com `Inhibit(sleep, delay)` por 300 ms, para o
  quadro do bloqueio ir para a tela antes. `lid_alone` (udev.rs): monitor externo saiu com a tampa
  fechada = apaga e bloqueia, em vez de religar a tela embutida. Teste: `sleepev going|woke` no
  modo de depuração; o caminho do monitor só tem teste de unidade (precisa do hardware).
- [x] 14.11 Tela de início (Plymouth) na ISO (v0.12.33): `plymouth` e `plymouth-label` na lista da
  ISO; o tema (`data/plymouth/glove`) vai no pacote `glove-os`, que o ativa com
  `/usr/share/glove-os/tela-de-inicio` (uma vez só, com o Plymouth já configurado; anota o tema
  anterior e o `postrm` volta para ele). O gancho da ISO chama o mesmo script com
  `--sem-initramfs` (o live-build refaz o initramfs depois dos ganchos, em `chroot_hacks`; o
  instalador já refazia o do sistema instalado). `glove-os.cfg` do GRUB acrescenta `splash` à
  linha do kernel (a menos que já tenha `splash` ou `nosplash`). Falta conferir numa ISO montada.
- [x] 14.11.1 A luva no tema do Plymouth (v0.12.34): a arte guardada em `data/plymouth/glove` era
  de antes da logo virar a luva (mostrava o orbe azul); regenerada com `glove-arte plymouth`. O
  teste `tema_do_repositorio_em_dia` (glove-arte) falha se a arte guardada ficar diferente da que
  o código gera.
- [ ] 14.3 Outras ferramentas (se pedirem): seta, retângulo, texto, borrar um trecho.

## Fase 15 — Papel de parede moderno (pedido de 14/11/2026)

Recurso que o Tiger não tinha, no visual da era: escolher o papel de cada monitor, uma imagem
panorâmica atravessando vários monitores e papel animado.

- [x] 15.1 Monitores e ajuste (G) — v0.12.35 (glove-ui v0.2.28): `wallpaper_mode` "igual" (a mesma
  imagem em cada monitor, cada um no tamanho dele), "por_tela" (`wallpapers`, um papel por conector)
  ou "panorama" (uma imagem só cobrindo o retângulo de todos os monitores, pela posição real deles:
  lado a lado, um em cima do outro, em L; cada um mostra o seu pedaço). `wallpaper_fit`: preencher,
  ajustar, esticar, centralizar, lado a lado. O papel aceita PNG, JPEG e WebP (o leitor de imagens
  foi para o glove-paint). `papel.rs` (compositor) prepara a textura de cada tela e só refaz o que
  muda; `chrome.wallpaper` segue sendo a imagem parada da principal (bloqueio, login, Exposé). O
  arquivo de monitores ganhou a posição e o tamanho lógico de cada um (`rect`).
- [x] 15.2 Papel animado (G) — v0.12.35: vídeo ou GIF (mp4, webm, mkv, mov, gif...) tocado pelo
  ffmpeg em laço, já reduzido ao tamanho da tela (ou da área do panorama) e ao ritmo escolhido (12
  a 60 quadros por segundo; 24 por padrão), com a opção leve (metade da resolução, a placa amplia).
  Para (SIGSTOP) com a tela bloqueada ou apagada, com "Reduzir efeitos", e, se pedido, na bateria
  e com app em tela cheia. Medido: vídeo 720p a 24 q/s no modo leve, ~36% de um núcleo no ffmpeg.
  O primeiro quadro (cache em `~/.cache/glove/papel`) vale para a miniatura e enquanto o vídeo não
  começa. ffmpeg recomendado no pacote e incluído na ISO.
- [x] 15.3 Preferências ▸ Mesa (M) — v0.12.35: com mais de um monitor, o modo e a disposição dos
  monitores em miniatura (cada um com o seu papel ou o seu pedaço do panorama; clicar escolhe o
  monitor no modo por monitor), o ajuste, a coleção "Vídeos e Animações" (pastas Vídeos e Imagens)
  e as opções do animado. A Pasta Imagens mostra também JPEG e WebP.
- [x] 15.4 Papel animado leve (M) — v0.12.36: na primeira vez, o vídeo é convertido numa thread de
  prioridade baixa para uma cópia já no tamanho da tela (ou da área do panorama) e no ritmo
  escolhido (x264, CRF 17: diferença invisível; o original não muda), em `~/.cache/glove/papel`
  (até 1 GB, saem as menos usadas). Enquanto isso, toca o original; quando a cópia fica pronta,
  passa para ela. Medido (vídeo 720p, 640×400 a 24 q/s): o ffmpeg foi de 32% para 6% de um núcleo,
  mais 6% do Glove trocando a textura. A placa de vídeo decodifica (`-hwaccel auto`) o original e a
  conversão; a cópia pequena toca melhor no processador com uma thread (com a placa, 11%: trazer o
  quadro de volta da placa custa mais que decodificar um vídeo pequeno).
- [x] 15.5 ISO pela integração contínua (M) — v0.12.37: a cada tag `v…`, o GitHub Actions
  (`.github/workflows/iso.yml`) monta a ISO num contêiner Debian trixie privilegiado (`ci/iso.sh`:
  dependências, Rust pelo rustup e `./glove-setup-tool.sh iso`), confere a versão do Cargo.toml com
  a tag e publica a ISO, os `.deb` e o `SHA256SUMS` na release da versão (ISO acima de 2 GB vai em
  partes). Rodado à mão, deixa os arquivos como artefato por 7 dias. `glove-arte previa` gera a
  folha de amostra do tema de ícones (o preview do glove-icons, atualizado com os 89 ícones).
  v0.12.38: o live-build exige o debootstrap do sistema (mesmo usando o baixado): instalado no
  contêiner, e o `iso` avisa quando falta.
  v0.12.39 (primeira ISO da CI testada no QEMU): caía no login de texto do tty7. (1) O pacote
  greetd ativa o greetd.service dele (agreety) como display-manager e o `enable` do glove-login,
  sem `--force`, falhava calado; o gancho agora desliga o greetd, ativa com `--force` e para a
  montagem se o display-manager não for o glove-login. (2) Faltavam os atalhos dos apps (glove-files,
  glove-instalador…): o Cargo novo da CI põe o OUT_DIR mais fundo e o `build.rs` do glove-apps os
  criava na pasta errada. O pacote agora tira os nomes de `crates/apps/src/main.rs`, e o `build.rs`
  procura a pasta `build`. O gancho confere `/usr/bin/glove-instalador`. Senha do usuário ao vivo
  (`live`) no USO/USAGE. Rust: `rust-version = "1.89"` no workspace (o mínimo das dependências;
  com um Rust mais velho o Cargo dá um erro claro) e o `glove-setup-tool.sh` confere a versão antes de
  compilar e indica o rustup. Conferido que o Rust 1.100.0 compila o Glove inteiro.
  Testado no QEMU (UEFI, ISO da release): entra sozinho no Glove e abre o Instalar o Glove OS.
  v0.12.40: o menu de boot da ISO esperava o Enter para sempre (`timeout 0` do live-build); agora
  entra sozinho em 5 s (GRUB e isolinux).


## Fase 16 — Discos completo e senha do sistema (pedido de 15/11/2026)

O Glove OS tem que bastar: as ferramentas nativas dão o que se precisa, sem ir atrás de outras.
O Discos chega ao nível do gnome-disks e serve para preparar o disco da instalação. Tudo pelo
udisks2 (o serviço de discos do sistema, pelo D-Bus), com a senha pedida pelo polkit.

- [x] 16.1 Agente do polkit (`glove-senha`) (M) — v0.12.41: a janela de senha do sistema. Sem ele,
  nenhum programa que pede permissão pelo polkit funcionava no Glove (Discos, gnome-disks, Flatpak,
  NetworkManager…). O serviço registra o objeto `/org/glove/PolkitAgent` para a sessão do logind
  (`RegisterAuthenticationAgent`) e sobe com a sessão (startup.rs; não no login nem aninhado). Cada
  pedido abre `glove-senha --pedir` (dados pelo ambiente, nunca na linha de comando), que confere a
  senha pelo `polkit-agent-helper-1` (cookie e senha pela entrada dele) e permite tentar de novo.
  Prefere a própria conta; senão, o primeiro administrador que o polkit aceita. `CancelAuthentication`
  fecha a janela. polkitd e udisks2 na ISO e nas recomendações do pacote. Testado no Glove
  aninhado com `pkexec`: janela, senha errada (aviso e nova tentativa) e Cancelar ("Not authorized").
- [x] 16.2 Discos sobre o udisks2 (G) — v0.12.42: `udisks.rs` lê tudo do `GetManagedObjects`
  (aparelhos, blocos, tabelas, partições, sistemas de arquivos, imagens loop); a lista mostra os
  aparelhos e as imagens em uso (sem os snaps); o mapa desenha as partições proporcionais (com
  largura mínima), os espaços livres (buracos de 1 MiB ou mais) e, no MBR, as lógicas numa segunda
  fileira. Detalhes do volume (tamanho, conteúdo, dispositivo, tipo de partição pelo GUID/código,
  UUID, montagem e uso). Montar, Desmontar, Abrir e Ejetar pelo D-Bus numa linha à parte (a janela
  de senha não trava o app). Atualiza a cada 2 s.
- [x] 16.2.1 Bateria do Chromebook no Glove OS (M) — v0.12.42: o `glove-energia` lia o arquivo do
  serviço `cros-ec-battery` (chromebook-linux-fixes), que o Glove OS não instala, e o `/dev/cros_ec`
  é só do root: no live de um Chromebook com firmware que não reconhece a bateria, ela não aparecia.
  `glove-bateria` (binário pequeno do crate energia, em Rust, port do serviço em Python) roda como
  root pelo `glove-bateria.service` (só onde existe `/sys/class/chromeos/cros_ec`, e não junto com o
  cros-ec-battery): carrega o cros_ec_chardev, grava `/run/cros-ec-battery.json` a cada 5 s no mesmo
  formato, desliga na bateria com 4% (ou tensão baixa) e o gancho `system-sleep` acorda a cada hora
  suspenso para conferir (desliga com 15%, ou volta a suspender com a tampa fechada). Ajustes em
  `/etc/default/glove-bateria` (ou o do chromebook-linux-fixes). Ativado pelo postinst do pacote.
- [x] 16.2.3 Ícones pelo tema em arquivos (P) — v0.12.43 (glove-ui 0.2.30): as Preferências tinham
  "Glove (desenhados)" e "Glove" (o tema PNG gerado dos mesmos desenhos, que gasta 30 a 40 MB a
  menos). O tema "Glove" passa a ser o padrão (`icons::DEFAULT_THEME`; `icon_theme` vazio = ele,
  se instalado) e a opção dos desenhados saiu. Os desenhos ficam para o que o tema não tem, para
  os ícones vivos (Agenda com o dia, Relógio, níveis do Lixo) e para gerar o tema. O `glove-arte`
  gera calendários com data fixa (17/07, `fix_calendar_date`), e o glove-icons foi regenerado.
- [x] 16.2.2 Instalador: o campo "Teste o teclado aqui" não guardava o texto (uma variável nova a
  cada quadro); agora guarda, e no Glove ao vivo o teclado escolhido já vale na sessão.
- [x] 16.3 Formatar (M) — v0.12.45: o disco (`Block.Format` gpt/dos/empty, com `erase=zero`
  opcional) e o volume (ext4, FAT32, exFAT, NTFS, btrfs, com nome; FAT em 11 letras maiúsculas).
- [x] 16.4 Partições (M) — v0.12.45: criar no espaço livre (`CreatePartitionAndFormat`, tipo pelo
  formato e pela tabela), apagar (com confirmação), Editar o tipo (Linux, Windows, FAT32, EFI,
  troca, BIOS boot; GPT ou MBR) e o nome do volume (`SetLabel`; o nome da partição GPT só sem volume).
- [x] 16.5 Redimensionar (M) — v0.12.45: `Manager.CanResize` (marcas 2/4/8/16: diminuir e aumentar,
  desmontado e montado). Aumentar até o fim do espaço livre logo depois (partição, depois o sistema
  de arquivos ocupando tudo); diminuir: desmonta, `Repair`, sistema de arquivos 4 MiB abaixo do
  novo tamanho, partição, e o sistema de arquivos ocupa o resto. Mínimo pelo uso quando montado;
  desmontado, o programa de redimensionar recusa tamanhos menores que os arquivos (montar só para
  medir abria a janela do volume). Volumes do sistema em uso ficam de fora.
  Testado num disco de imagem de 2 GB: GPT, Ext4 de 1 GB e FAT32 de 1,1 GB criadas; Ext4 diminuída
  para 500 MB e aumentada de volta (Check do udisks: íntegro); FAT32 apagada; nome mudado.
  **Defeito achado no teste e corrigido** (glove-ui 0.2.31): as folhas não bloqueavam os cliques —
  o `set_active(true)` dos botões desfazia o `set_enabled(false)` (o mesmo campo). Um clique no
  campo Nome da folha caiu no "Formatar Disco…" de trás e o disco de teste foi formatado. Agora
  o bloqueio de folha (`sheet_blocked`) e o de fora da `scroll_view` (`clip_blocked`) são campos à
  parte, que o `set_active` não desfaz (vale para todos os apps); o Discos bloqueia a janela e os
  atalhos com qualquer folha ou aviso aberto.
- [x] 16.6 Disco inicializável (G) — v0.12.44: `gravar.rs`. ISO híbrida (assinatura 55 AA no MBR):
  `OpenForRestore` do udisks (senha pelo polkit), cópia em blocos de 4 MiB com andamento e
  Cancelar, `sync_all` e conferência lendo de volta pelo `OpenForBackup`. Instalador do Windows (sem
  55 AA, com sources/install.wim|esd ou bootmgr.efi e efi/boot/bootx64.efi): a ISO ligada como loop
  só de leitura (`LoopSetup`) e montada; o pendrive formatado em GPT, uma partição "dados básicos"
  FAT32 com o nome da ISO (11 letras), os arquivos copiados e o install.wim > 4 GB dividido com
  `wimlib-imagex split` (partes de 3800 MB, andamento pelo tamanho das .swm). Formatar e criar a
  partição não pedem senha em disco que não é do sistema (polkit: modify-device = yes). Discos do
  sistema em uso nunca são oferecidos. `glove-disks --gravar <iso> <dispositivo>` para scripts.
  Testado com um "pendrive" loop de 3 GB e uma ISO UDF com a estrutura do Windows (GPT, FAT32 e
  conteúdo idêntico); a gravação inteira tem teste de unidade (precisa da senha para o real).
  wimtools, exfatprogs, ntfs-3g e btrfs-progs na ISO e nas recomendações do pacote.
- [x] 16.6.1 Imagem de disco (M) — v0.12.47: Disco ▸ Criar Imagem do Disco… (`OpenForBackup`, cópia
  com andamento para um `.img`; apaga o arquivo se der erro ou Cancelar) e Restaurar Imagem no
  Disco… (bloco a bloco, sem olhar o tipo, com conferência).
- [x] 16.7 Saúde, reparo e uso (M) — v0.12.47: saúde do `Drive.Ata` (SmartFailing, setores ruins,
  atributos falhando, horas, temperatura, último teste) e do `NVMe.Controller` (avisos críticos,
  horas, temperatura, desgaste pelo `SmartGetAttributes`), no cabeçalho e na folha Detalhes…, com o
  Teste Rápido (`SmartSelftestStart short`). Verificar e Consertar (`Check`, e `Repair` se preciso).
  Uso de cada volume: faixa no mapa e barra nos detalhes, e a porcentagem do disco; os montados pelo
  statvfs, os desmontados por Medir o Uso (montagem só de leitura **silenciosa**: o Discos anota o
  aparelho em `glove-silenciosos` e a mesa não mostra o ícone nem abre a janela; desmonta tentando
  de novo enquanto o udisks está ocupado). O rótulo já era o Editar (16.4).
- [x] 16.9.1 ISO "sleeper" (P) — v0.12.47: `--firmware-chroot false` e a lista de firmwares de uso
  diário (vídeo AMD/NVIDIA/Intel, Wi-Fi, Bluetooth e som); os de servidor (Netronome, Cavium, QLogic,
  Myricom, NetXtreme…) saem, uns 160 MB instalados a menos.
  v0.12.49: a ISO da v0.12.47 não montou: o `firmware-ipw2x00` (Wi-Fi Intel PRO/Wireless de 2004)
  pede para aceitar a licença numa pergunta do debconf, e na montagem não há quem responda (antes
  ele vinha pelo `--firmware-chroot`, que aceita sozinho). Saiu da lista.
- [x] 16.8 Instalador (P) — v0.12.46: botão "Preparar o disco com o Discos…" na página Disco; o
  instalador acompanha o Discos aberto por ele (tique de 1 s) e, quando ele fecha, relê os discos
  mantendo o escolhido. O caminho de instalar ao lado do Windows fica: Discos ▸ diminuir o NTFS ▸
  fechar ▸ "Instalar ao lado, no espaço livre".
- [x] 16.8.1 Instalar numa partição escolhida (M) — v0.12.48: `Modo::Particao(n)` no motor (desmonta,
  `wipefs` e `mkfs.ext4` só nela, tipo Linux pelo `sfdisk --part-type`, a EFI do disco reaproveitada);
  na página Disco, a terceira opção com a lista das partições possíveis (UEFI, GPT com EFI, 20 GB
  ou mais, não a EFI) e o aviso de que só ela é apagada; Resumo diz qual. Teste de unidade do plano.
- [ ] 16.9 ISO e pacote (P): udisks2, polkitd, exfatprogs, ntfs-3g, btrfs-progs e dosfstools.

## Fase 17 — Atualizações do Glove OS (pedido de 15/11/2026)

O Glove OS atualiza o que é dele (o `glove` e o `glove-os`) no próprio ritmo, sem depender do Debian 13.

- [x] 17.1 Repositório apt (M) — v0.12.50: o trabalho `repositorio` da CI (depois da ISO, só em tag)
  monta com `apt-ftparchive` a suíte `glove` (componente `main`, amd64 e all) com os `.deb` da versão,
  assina o `Release` (InRelease e Release.gpg) com a chave do segredo `APT_SIGNING_KEY` (Ed25519,
  "Glove OS (repositorio apt)", gerada em 15/11/2026; cópia de segurança com o usuário) e publica no
  GitHub Pages com a chave pública, o `novidades.json` (versão, data e o texto do commit) e uma
  página com os comandos. Sem o segredo ou sem o Pages, não publica e a ISO sai do mesmo jeito.
  O pacote `glove-os` traz o `glove-os.sources` (deb822, `Signed-By`) e a chave em
  `/usr/share/keyrings/glove-os-repositorio.gpg`. Testado localmente: assinatura conferida pelo gpgv
  e o apt lendo o repositório (candidato `glove 0.12.49`).
- [x] 17.2 Aviso e painel (M) — v0.12.50: `glove-prefs --verificar-atualizacao` (a sessão inicia; 2 min
  depois de entrar e a cada 6 h) lê o `novidades.json`, compara com a versão instalada
  (`dpkg-query`) e, se for nova e ainda não avisada, manda o aviso pelo `notify-send` com a ação
  "Ver", que abre o painel. Preferências ▸ Atualização de Software ganhou a seção Glove OS: versão
  instalada e nova, o que há de novo, Atualizar o Glove (só o índice do repositório do Glove e
  `apt-get install --only-upgrade glove glove-os`, com a senha pela folha do sudo) e Encerrar
  Sessão. Fora do Glove OS, Adicionar o Repositório do Glove. `GLOVE_REPO` troca o endereço.
- [x] 17.1.1 Ordem da CI (P): a ISO da v0.12.50 falhou porque o pacote glove-os já traz o
  repositório e o apt da montagem tentou lê-lo antes de ele existir. Agora são três trabalhos:
  `pacotes` (compila e gera os .deb no trixie, `ci/pacotes.sh`), `repositorio` (publica) e `iso`
  (usa os mesmos .deb com `GLOVE_USAR_PACOTES`, sem compilar de novo). Com o repositório fora do ar
  (fork sem a chave), `GLOVE_SEM_REPOSITORIO` tira o glove-os.sources da imagem em vez de falhar.
- [x] 17.4 Pacotes para Fedora, Arch e Slackware na release (M) — v0.12.73 (glove-ui 0.2.44; pedido
  de 16/11/2026): o fluxo `pacotes-distros.yml` (chamado pelo `iso.yml` a cada tag; também roda à
  mão) compila o Glove num contêiner de cada distribuição (`ci/fedora.sh` no Fedora 44, `ci/arch.sh`
  no Arch, `ci/slackware.sh` no Slackware 15.0, que serve também para o -current), gera o pacote com
  o `glove-setup-tool.sh` e o confere ali mesmo: instala com o gerenciador da distribuição (que
  resolve as dependências declaradas) e vê com o `ldd` se os programas acham as bibliotecas. O
  trabalho `publicar-distros` põe os pacotes na release e soma ao `SHA256SUMS`; uma distribuição que
  falha fica de fora sem derrubar a ISO nem as outras. `ci/release.sh` cria a release (notas com a
  tabela de instalação) para quem publicar primeiro.
  - Slackware: o contêiner é a instalação mínima e não há resolução de dependências; a lista de
    pacotes do `ci/slackware.sh` foi fechada com o `ldd`, e a `libseat` (que o 15.0 não traz) é
    compilada do código do seatd só para ligar.
  - Arch: no CI o pacote é montado direto do código da versão (`GLOVE_SEM_MAKEPKG`); o makepkg não
    roda como root e a receita baixaria o código de novo pela tag.
  - Achado do teste: o Glove não abria no Fedora. As fontes eram procuradas só nas pastas do Debian
    e do Arch/Slackware; agora há as do Fedora e, se nenhuma existir, o fontconfig responde
    (`font::load`, `font::font_file`; o PDF do Editor usa o mesmo para a Liberation). O `.rpm`
    passou a pedir também a `dejavu-sans-mono-fonts` (a fonte do Terminal).
- [x] 17.5 Atualização no Fedora, no Arch e no Slackware (M) — v0.12.75 (pedido de 17/11/2026). O
  aviso de versão nova já aparecia em qualquer distribuição, mas o painel só sabia do apt (oferecia
  "Adicionar o Repositório" do apt no Fedora).
  - Repositórios no GitHub Pages, montados por `ci/repositorios.sh` (o mesmo script do apt, agora
    fora do YAML e testável): `fedora/` (createrepo_c; o índice `repomd.xml` assinado, `repo_gpgcheck`;
    `glove.repo` na raiz) e `arch/` (o índice do `repo-add`, feito no trabalho do Arch, e a
    assinatura `.sig` do pacote). A chave é a do apt. Distribuição sem pacote na versão: fica o
    repositório que está no ar (`manter`, pela lista `arquivos.txt`).
  - `atualizar::pacote()` descobre com que pacote o Glove está instalado (dpkg, rpm, pacman,
    pkgtools ou nenhum) e daí saem a versão instalada, se há repositório e os comandos:
    `script_repo_dnf`/`script_repo_pacman` (a chave vem no pacote, em
    `/usr/share/glove/glove-os-repositorio.asc`; no pacman, `--lsign-key` pela impressão digital
    fixada) e `script_atualizar` (dnf com conferência da versão; `pacman -U` do pacote da versão,
    sem renovar os índices do sistema; no Slackware, o `.tgz` da release conferido pelo
    `SHA256SUMS` e o `upgradepkg`). A versão vem da rede e vai para um comando de administrador:
    só números e pontos (`versao_valida`).
  - Testado em contêineres com um repositório assinado por uma chave de teste: instalar pelo dnf e
    pelo pacman; índice ou pacote adulterado e chave desconhecida recusados; 0.12.73 → 0.12.74
    pelos comandos do painel no Fedora, no Arch e no Slackware (este, contra a release de verdade).
    Falta ver o painel em si numa dessas distribuições (a tela), e a primeira publicação de verdade.
- [ ] 17.3 Ligar no GitHub (usuário): o segredo `APT_SIGNING_KEY` e o Pages com origem "GitHub
  Actions" (feitos em 15/11/2026), e no ambiente `github-pages` a regra de tag `v*` (ele só
  aceitava publicar do ramo master). O token do gh desta máquina não tem permissão para isso.

## Fase 18 — Tela cheia que empurra (pedido de 15/11/2026)

- [x] 18.1 Barra e Dock empurram a janela (M) — v0.12.52: em tela cheia, encostar no alto fazia a
  barra de menu e o Dock aparecerem por cima da janela. Agora `fullscreen_peek` dá à janela (que
  continua em tela cheia, sem moldura) o retângulo entre a barra e a prateleira do Dock (o Dock
  aparece mesmo com "ocultar sozinho"), de uma vez, e devolve a tela inteira quando eles saem;
  `chrome.peek` (0 a 1, 0,2 s, nada com Reduzir efeitos) desliza a barra de cima para baixo e o
  Dock (pelo `dock_pos`, junto com o `dock_hide`) de baixo para cima. Só no monitor principal (os
  outros não têm barra nem Dock). Testado no Glove aninhado com o Editor.

- [x] 11.13 Ao vivo sem senha ao voltar (P) — v0.12.53: no teste num computador real, o sistema ao
  vivo apagou a tela e pediu a senha (a `live`, que ninguém sabe). O modelo de configuração do ao
  vivo (`/etc/skel/.config/glove/config.toml`, que o instalador apaga) leva
  `[energy] require_password = false`; o Super+L continua pedindo.

## Fase 19 — Achados do teste em computador real (15/11/2026)

- [x] 19.1 Disco inicializável sem pedir a senha (P) — v0.12.54: a gravação falhava porque a sessão
  em uso era anterior ao `glove-senha` (instalado por cima, sem entrar de novo): ninguém respondia ao
  polkit e o udisks negava. O Discos inicia o `glove-senha` ao abrir (com outro agente registrado,
  ele sai sozinho).
- [x] 19.2 Submenu na borda (P) — v0.12.54: no Arquivos, o submenu (Rótulo, Abrir com) era empurrado
  para dentro da janela e cobria o próprio menu. Agora abre à esquerda quando não cabe à direita
  (`sub_x_in`, com teste), e o menu sobe só o necessário perto do rodapé. Os menus ainda são
  desenhados dentro da janela do app; menus que saem da janela (xdg_popup) ficam para depois.
- [x] 19.3 Captura: temporizador e tela congelada (M) — v0.12.54: o temporizador vale para área e
  janela (`request_screenshot_area_in`/`window_in`, glove-ui 0.2.33). Ao começar a escolha, o
  compositor fotografa a tela (`grab`, sem a película) e a mostra por baixo da película
  (`Frozen`); o recorte sai dessa imagem (`shot_from_freeze`), ou ao vivo se a área for noutro
  monitor. Testado no Glove aninhado com fundo animado: quadros idênticos durante a escolha e o
  recorte de 400×300 certo.
- [x] 19.5 A central de controle congelava a tela (G) — v0.12.72 (glove-ui 0.2.43; relato de
  16/11/2026, num Slackware): `open_control` rodava `bluetoothctl show` na linha principal do
  compositor, e sem o bluetoothd esse comando nunca termina (reproduzido: 8 s de limite, sem
  resposta). A tela inteira parava; desligando à força, o disco ficou com erro. Agora:
  `glove_config::comando::output_within` roda o comando com limite e o encerra; a central abre com o
  que já se sabe (`quick_control_info`) e lê Wi-Fi, Bluetooth e volume numa linha à parte
  (`refresh_control` → `control_arrived`, uma leitura por vez, canal único); `wpctl`, `loginctl` e as
  consultas do `nmcli` ganharam limite. No painel Bluetooth das Preferências: sem adaptador não
  pergunta; sem resposta, avisa e só tenta de novo em 30 s.
- [x] 19.6 `instalar` parava com a compilação pela metade (P) — 17/11/2026: o script só olhava se
  o `glove` e o `glove-apps` existiam; com eles prontos e um programa novo ainda não compilado (o
  `glove-bateria`), não compilava e parava ao copiar. Pior: depois de um `git pull`, perguntava
  "Compilar de novo?" com "não" de padrão e instalava os programas velhos com os arquivos novos.
  Agora `stage` sempre chama o cargo (que só refaz o que falta ou mudou) e confere que todos os
  programas existem; a pergunta saiu. A receita do Arch, que compila antes, pula isso (`_stage`).
- [x] 19.4 `glove-setup-tool.sh` com sudo (P): sem cargo, como root vindo do sudo, diz para rodar sem
  o sudo; a mensagem do Rust mínimo dizia 1.85 (é 1.89).

## Fase 20 — Pedidos do teste no Glove OS (15/11/2026)

- [x] 20.1 Arquivos em lista por padrão (P) — v0.12.55.
- [x] 20.2 Nome inteiro ao passar o mouse (M) — v0.12.55 (glove-ui 0.2.34): `Ui::tooltip` e
  `tooltip_if_cut` (meio segundo parado; balão por cima de tudo no fim do quadro; acorda sozinho
  na hora). Na tabela (nome cortado da primeira coluna: Arquivos em lista e todo app com tabela),
  nas colunas e nos ícones do Arquivos e nas folhas Abrir/Salvar (`file_sheet`).
- [x] 20.3 Nome do sistema sem o Debian (P) — v0.12.55: `PRETTY_NAME="Glove OS 0.12.55"`, /etc/issue
  e o Sobre o Glove; `ID=debian` e a versão do Debian continuam nos outros campos.
- [x] 20.4 Luz do teclado (M) — v0.12.55: Ctrl + teclas de brilho e as teclas XF86KbdBrightness/
  KbdLightOnOff; `/sys/class/leds/*::kbd_backlight` (o do Chromebook primeiro), pelo logind
  (`SetBrightness("leds")`), passos de 10% (como no Mide); aviso na tela com o desenho de teclado.
- [x] 20.5 Central de controle (G) — v0.12.55: ícone na barra (ExtraKind::Control, ao lado do
  relógio); painel (`chrome::control_panel`, `controle.rs`) com Wi-Fi (nmcli, nome da rede),
  Bluetooth (bluetoothctl, rfkill unblock), Não perturbe e trilhos de brilho, luz do teclado (se
  houver) e som; comandos em linhas à parte, no máximo a cada 40 ms ao arrastar.
- [x] 20.6 "Mostrar na pasta" (M) — v0.12.55: o `glove-portal` atende o `org.freedesktop.FileManager1`
  (ShowItems/ShowFolders/ShowItemProperties; ativado pelo D-Bus como o portal), e o Arquivos ganhou
  `--mostrar ARQUIVO`; o Arquivos é o app padrão de `inode/directory`. Testado: abre a pasta com o
  arquivo escolhido.
- [x] 20.7 Botões das janelas GTK (P) — v0.12.55: na entrada, `gtk-decoration-layout=close,minimize,
  maximize:` no settings.ini do GTK 3 e 4 (e o button-layout do GNOME, se ainda for o padrão), sem
  mexer numa escolha feita. O Firefox passa a mostrar os três botões.
- [x] 20.8 Ctrl/Shift na lista do Arquivos (P) — v0.12.55: a lista usa o `multi_click` das colunas, e
  a tabela destaca as escolhidas a mais (`TableStyle::also`).
- [x] 20.9 Pastas padrão na barra lateral (P) — v0.12.55: `xdg-user-dirs` na ISO e nas recomendações,
  e a sessão roda o `xdg-user-dirs-update` ao entrar.
- [x] 20.10 Tema do Glove para o Firefox (M) — v0.12.57: `glove-arte firefox` gera o tema (manifest e
  o metal escovado do tema Metal, 3840 px); o pacote glove-os o leva em
  `/usr/share/glove-os/firefox/glove-tema.xpi`, instala e liga para todos os perfis pelas políticas
  (`/etc/firefox/policies/policies.json`: ExtensionSettings normal_installed e
  `extensions.activeThemeID`) e libera o tema sem assinatura da Mozilla
  (`/etc/firefox-esr/glove-os.js`). Testado no firefox-esr do trixie: perfil novo já abre com ele.
  O usuário ainda pode trocar de tema no Firefox.
- [x] 20.11 AppImage (M) — v0.12.57: o Arquivos (e a mesa) mandam o AppImage (extensão ou o ELF com
  "AI\x02") para `glove-files --appimage`: uma janela como as do Mac, com o ícone do programa (tirado
  do `--appimage-extract`) e a pasta Aplicativos; arrastar o ícone para a pasta (ou Instalar) copia
  para `~/Aplicativos`, torna executável e cria o atalho em Todos os Apps; "Abrir sem Instalar" só
  roda. Sem a libfuse2, roda com `APPIMAGE_EXTRACT_AND_RUN=1`; a libfuse2t64 vai na ISO e nas
  recomendações.
- [x] 20.5b Ícone da central de controle (P) — v0.12.57: dois botões como os do Mac (em cima a pílula
  clara com contorno e a bolinha escura à direita; embaixo a pílula escura com a bolinha clara à
  esquerda).
- [x] 20.12 Menus vazios em apps X11 (Arduino IDE 1.8 e outros apps Java) — v0.12.60: os menus,
  dicas e listas override-redirect (`x11_overlays`) não recebiam o frame callback, e o Xwayland
  só manda o próximo quadro depois dele: o menu ficava no primeiro, um retângulo vazio (cinza ou
  preto). Agora recebem junto com as janelas. Testado no Arduino 1.8.19: menus, submenus e dicas.
  O erro de segmentação da versão em .zip fica para quando houver o relato com a versão.
  v0.12.63: menus que ficavam parados no meio da tela ao arrastar ou redimensionar a janela (ideia
  do PR #4 de darkstarfire). No começo do arraste (`dismiss_menus_for_move`), os popups xdg da
  janela recebem `popup_done`; os menus X11 do mesmo app (mesmo pid) saem de `x11_overlays` (o
  compositor não pode fechar nem mover um override-redirect, e o Java não fecha o menu ao perder o
  foco: testado), e o app os fecha no próximo clique; se ele os mapear de novo, voltam. Os de outros
  apps ficam.
- [x] 20.13 Atualização de Software sem Terminal (M) — v0.12.56: a consulta ao `novidades.json` pede
  a resposta fresca (`?t=` e `Cache-Control: no-cache`; o GitHub Pages guarda por 10 min, e logo depois
  de uma versão o painel dizia "em dia"). Verificar Agora roda o `apt update` como administrador
  (folha de senha do sudo) e relê o Glove e a lista do sistema. Atualizar o Glove e Instalar Tudo
  (`apt full-upgrade`) rodam com `APT::Status-Fd` e `admin::run_stream`: a barra junta baixar (0 a
  50%) e instalar (50 a 100%) com o texto do apt; aviso claro se outro programa segura o apt. Sem
  apt, continua o Terminal.
  v0.12.62: aviso também das atualizações do sistema. O glove-os liga o
  `APT::Periodic::Update-Package-Lists "1"` (o apt-daily renova a lista como root, sem instalar), e o
  verificador lê `apt list --upgradable` de hora em hora (sem rede e sem senha; o Glove e o glove-os
  ficam com o aviso deles) e avisa quando aparece pacote ainda não avisado. Na central de avisos, um
  aviso com ações continua valendo depois que o balão some (o balão não manda mais
  NotificationClosed; só ao sair da central): clicar nele lá abre o painel.
- [x] 20.16 Pasta do Launchpad fluida (M) — v0.12.64: abrir ou fechar uma pasta redesenhava a grade
  inteira na CPU (todos os ícones, o tecido, os brilhos) e mandava a imagem para a GPU a cada quadro.
  Agora `build_fold_gpu` desenha uma vez a página (sem a pasta), a pasta, a faixa aberta de todo e a
  borda de baixo, e `fold_gpu_parts` só move, recorta e esmaece as camadas a cada quadro (`mem_part`).
  Sem arrastar, editar, renomear ou buscar; nesses casos continua o desenho de antes.
- [x] 20.17 Painel de Fontes (P) — v0.12.64 (glove-ui 0.2.37): a linha cortada no alto da lista
  rolada passava por cima do campo de busca; a lista agora é recortada na área dela.
- [x] 20.18 Formas no desenho (M) — v0.12.65 (glove-ui 0.2.38): no Visualizador, ao desenhar, a barra
  ganha **Forma** (livre, linha, tracejado, seta, retângulo, elipse; glifos novos no glove-paint).
  Cada `PenStroke` guarda a forma; tudo vira linhas no `path` (o tracejado em pedaços, a seta com a
  ponta), então a tela e a imagem salva desenham igual. Shift: quadrado, círculo, linha a 45°.
- [x] 20.19 Cabeçalho, rodapé, número de página e sumário como elementos (G) — v0.12.66: o menu Inserir
  não repete mais o que estava no Formatar (Cabeçalho e Rodapé saiu de lá); Cabeçalho…, Rodapé…,
  Número de Página… e Sumário… ficam marcados quando existem e abrem a janela de cada um (pôr,
  configurar, remover), também com duplo clique na área deles (`DocView::hf_zone`) ou no sumário.
  `HeaderFooter` ganhou letra, tamanho, negrito, itálico, cor, distância da borda, recuo e fio;
  `PageNumber` (no alto/embaixo, alinhamento, 5 formatos, início, primeira folha) e `TocOptions`
  (título, nível, páginas) são novos. No RTF: `\*\glovestyle`, `\*\glovepagenum`, `\*\glovetoc`
  (exatos para o Editor) e, para o Word, o número entra como campo PAGE no cabeçalho ou rodapé.
- [→] 20.14 Variante escura (G): passou para a Fase 21 (Moderno Escuro).
- [~] 20.15 Papéis de parede em gel, 4K — feitos na v0.12.58 (gerados pelo `glove-arte`, pacote
  glove-papeis) e retirados na v0.12.61: não ficaram bons; fica só o papel original do Glove OS. O
  glove-os tem `Conflicts: glove-papeis` (a atualização remove o pacote) e quem estava com um deles
  volta para o original (glove-ui 0.2.36).

## Fase 21 — Aparência Moderna e ícones do Mide (pedido de 15/11/2026)

O visual da época (Tiger) continua o padrão. Para quem quiser algo mais atual, uma aparência
**Moderno**, em **Moderno Claro** e **Moderno Escuro**, inspirada na geração de 2021 do sistema da
maçã (leve e moderna perto dos originais, mas sem chegar ao visual mais novo, que é o do Mide: o
Glove não pode tornar o MideOS desnecessário). Sem nomes nem arte da Apple na interface.

- [x] 21.1 Ícones do Mide nativos (M) — v0.12.67: o pacote `glove-icones-mide` (o mide-icons, fork do
  WhiteSur sem arte da Apple, num commit fixo; temas Mide, Mide Claro e Mide Escuro, em SVG) é gerado
  na CI, vai na ISO e é recomendado pelo glove e pelo glove-os (vem junto nas atualizações). v0.12.71:
  renomeado para `glove-mide-icons` (substitui o antigo) e virou dependência do glove-os, porque só
  como recomendação as atualizações não o instalavam. Em
  Preferências › Aparência, como alternativa moderna aos ícones do Glove; nos apps do Glove, o tema
  usa os desenhos próprios do Mide (`mide-files`, `mide-terminal`…) antes dos nomes freedesktop.
- [x] 21.2 Aparência Moderno Claro e Moderno Escuro (G) — v0.12.69 (glove-ui 0.2.41): duas variantes
  novas (`Variant::Moderno`/`ModernoEscuro`) com a paleta delas (`Theme::modernize`: texto, listas,
  controles, separadores) e um estilo global do processo (`theme::set_style`, ligado onde o tema
  principal é montado, para os desenhos que não recebem o tema). Restilizados: barra de título lisa
  (cantos de 10, semáforo plano, título sem relevo), sombras maiores e macias, barra de menu
  translúcida com realce arredondado, menus arredondados com o realce por dentro, Dock em vidro fosco
  arredondado com o pontinho, o Arquivos sem metal, e no kit: `gel_rect`/`gel_circle` lisos (todos os
  botões, caixas, rádios, teclas e pílulas de uma vez), barra de progresso fina, barras de rolagem
  finas sem setas, segmentados lisos, texto branco no botão principal. Nas janelas dos apps (só
  nelas, nunca nos ícones nem nas imagens), os degradês cinza-claros fixos viram lisos e, no Escuro,
  o texto escuro clareia e os fundos e degradês cinza-claros escurecem (`Canvas::dark_remap`,
  `draw::set_grad_remap`), o que vale para os apps sem mexer em cada um.
  - [ ] 21.2.1 Revisar app por app no Escuro (cores vivas e cinzas médios fixos que o remapeamento
    não pega: a mesa do Discos, a grade das Preferências, os painéis do Painel de Widgets).
  - [x] 21.2.2 Campos de texto (v0.12.70): lisos e arredondados, com o anel de foco só no campo em
    uso; as listas suspensas já ficam lisas pelo `gel_rect`. Falta: abas lisas.
  - [x] 21.2.4 Moderno mais liso (v0.12.74, glove-ui 0.2.45): sem listras em lugar nenhum
    (`pinstripes` vira fundo liso), tabelas com cabeçalho liso (a coluna ordenada em negrito com uma
    divisa, sem o azul) e linhas alternadas em cinza bem leve (a Busca e o Monitor mudam junto), e
    linhas finas e contornos que escurecem no Escuro. Ícones como nos sistemas de hoje: na barra
    lateral (Arquivos, Abrir/Salvar) os de contorno do tema na cor de destaque, numa lateral cinza
    encostada na lista, sem moldura; nas listas, os coloridos do Mide também pequenos.
  - [x] 21.2.5 Visual por app no glove-ui (v0.2.45): `set_visual(Visual::Classic | Modern | System)`
    fixa o visual de um app sem mudar a estrutura dele (documentado no guia).
  - [x] 21.2.3 Painéis do compositor (v0.12.70): a central de controle, a central de avisos, a Busca
    Rápida, Forçar Encerrar e o volume escurecem no Moderno Escuro (`draw::PanelStyle`, guarda que liga
    o remapeamento só enquanto o painel se desenha). A grade de apps já é escura.
- [x] 21.3 Janela do cabeçalho do Editor de Texto (P) — v0.12.68: rótulos curtos numa coluna medida,
  os controles encolhem com a folha e as explicações vão ao lado só se couberem (cortadas com "…");
  testado com a janela no tamanho mínimo.
- [x] 21.4 Zoom no Visualizador e na captura (M) — v0.12.68 (glove-ui 0.2.40): Ctrl + roda aumenta e
  diminui em volta do ponteiro (o ponto embaixo dele fica no lugar), sempre com a mesma escala nos
  dois eixos; Shift + roda vai para os lados; maior que a área, aparecem as barras de rolagem em gel
  (`Ui::vscrollbar_in` e `hscrollbar`, ligadas ao mesmo deslocamento do arrasto). Vale desenhando.
- [x] 21.5 Discos (P) — v0.12.68: o nome e o tamanho dos volumes no mapa (gel azul) em texto escuro.
- [x] 21.6 Ícone do Xadrez (P) — v0.12.68: o peão torneado (pé, base, anel, corpo, colarinho e a
  cabeça redonda) no lugar da torre com defeitos; o glove-icons foi regenerado.
- [x] 21.7 Ajustes do uso real (v0.12.75, glove-ui 0.2.46; pedido de 17/11/2026):
  - Alt+Tab com a faixa das janelas do app (`WinSwitcher`, switcher.rs): o mesmo fundo da troca de
    apps, com as miniaturas das janelas (`push_scaled_window`, nas casas de
    `chrome::window_switcher_layout`) e o título da escolhida; soltar o Alt traz a janela, Q a
    fecha, Esc cancela. Substitui o `cycle_app_windows`, que trocava sem mostrar nada.
  - Ícones dos painéis das Preferências no tema escolhido (`Icon::pref_name`, nomes freedesktop de
    "preferências"); no tema do Glove continua o desenho.
  - Moderno: o seletor (`Ui::popup`) sem a ponta de gel, com as setas num quadradinho liso.
  - Favoritas no papel de parede (`wallpaper_favorites` na configuração): grade, a casa "+
    Adicionar…" (a folha Abrir), botão direito nas outras coleções junta, "×" tira.
  - Senha de administrador numa janela própria: `glove-senha --sudo` confere com o sudo e devolve a
    senha pela saída (`glove_config::senha::Pedido`); a folha dentro da janela fica só como
    reserva. As folhas que continuam (Discos, Agenda, senha nova…) usam `Ui::sheet_panel`, com a
    sombra em degradê no lugar do retângulo cinza.
  - Dock com os ícones do Mide: a sombra (no formato do ícone) era guardada sem o tema na chave e
    ficava a do desenho antigo; o tema entrou na chave (`icons::theme_name`).
  - As 28 frases da gravação de tela (PR #5) ganharam a tradução em inglês.
  - Arquivos no modo lista: apertar uma linha não começava o arrasto (só nos ícones e nas colunas)
    e a pasta sob o mouse não virava destino; agora arrasta para pastas, outras janelas e apps.
  - Compositor: sem o inotify (o limite de vigias do sistema cheio), as Preferências não tinham
    efeito; agora confere a data do config.toml a cada 2 s nesse caso.
  - Os atalhos da gravação de tela (PR #5) entraram no grupo Sistema do painel Atalhos.
  - A janela de senha (glove.Senha) tem nome e o ícone do chaveiro no Dock e na barra.
- [x] 21.8 Repouso que apaga o monitor (v0.12.76; pedido de 17/11/2026): `Glove::sleep` bloqueia, deixa
  a tela de bloqueio 3 s à vista (`SLEEP_SHOW_LOCK`), apaga o monitor (`screen_off`) e só então
  chama o `systemctl suspend` (o erro dele vai para o registro). Antes, se a suspensão não
  acontecia, ficava tudo aceso. Dentro de outro desktop não suspende (só bloqueia e apaga).
- [x] 21.9 Atualização de Software: versão e rolagem (v0.12.77; relato de 17/11/2026):
  - A versão instalada vinha do dpkg mesmo com o pacote já removido (estado "deinstall ok
    config-files": mostrava 0.11.9). A 0.12.75 já olhava o estado; agora pela terceira palavra
    dele (`dpkg_instalado`), que também aceita o pacote segurado ("hold ok installed").
  - Lentidão ao rolar: o painel rodava o dpkg e shells (`command -v`) a cada quadro. A versão e o
    repositório são lidos ao abrir e depois de cada operação; o gerenciador de pacotes e o nome
    do sistema, uma vez.
  - Barra de rolagem solta no meio da janela: a área que rola das Preferências passa a ocupar a
    janela toda abaixo da barra (`PANE_PAD` por dentro), e a barra fica encostada na borda.
- [x] 21.10 Ajustes de 18/11/2026 (v0.12.78, glove-ui 0.2.47):
  - Ocultação automática do Dock ligada ou desligada: as janelas em zoom não acompanhavam a área
    útil nova (o reajuste só via o Dock mudar de tamanho). `chrome.last_work_area` compara a área
    de um quadro com a do anterior e chama `refit_zoomed` sempre que ela muda.
  - Todas as senhas em janela própria: `glove-senha --campos` (`glove_config::senha::Formulario`)
    mostra um formulário (campos escondidos ou não, confirmação de senha nova, aviso de erro) e
    devolve os valores pela saída. Usado na senha do Wi-Fi, na troca de senha da conta e do
    Chaveiro; o Instalador pede a de administrador pelo `--sudo`. A folha fica só de reserva.
    O login do "Conectar ao Servidor" (Arquivos) já é uma janela própria.
  - Lâmpada Mágica em duas etapas, como no Mac: primeiro a parte de baixo da janela estica até o
    ícone e afina no funil, com o topo parado (40% do tempo); depois a janela escorre pelo funil.
  - Ícone da central de controle na barra: as duas chaves só no contorno, com a bolinha cheia
    (nada pintado de branco: no tema escuro virava um bloco branco).
- [x] 21.11 As últimas senhas pelo Terminal (v0.12.79): o Disco de Inicialização e o "Instalar no
  Terminal…" da Atualização de Software (fora do apt) abriam o Terminal para o sudo pedir a senha.
  Agora usam a janela de senha (`admin::Prompt`) e rodam em segundo plano (`upgrade_all`: dnf,
  pacman, zypper sem perguntas; efibootmgr e, no "Reiniciar Nele", o `systemctl reboot` depois).
  Ficam campos de senha só em formulários que não são pedidos: a conta de e-mail no Correio, a
  conta nova no Instalador, a tela de login e o "Conectar ao Servidor" (já uma janela própria).
- [x] 21.12 Popups fora da janela (v0.12.80, glove-ui 0.2.48; trabalho começado por outra sessão em
  17/11/2026 e terminado em 19/11): o 19.2 tinha deixado os menus desenhados dentro da janela.
  - Kit: a lista suspensa (`Ui::popup`) abre num xdg_popup próprio (`ListPopup`, platform.rs): o item
    atual sobre o botão, desliza para dentro da tela e, alta demais, encolhe e rola (setas, rodinha,
    mouse parado na seta); teclado e Esc. `GLOVE_POPUP_IN_WINDOW=1` volta ao desenho dentro da janela.
  - Compositor: grab de popup (`XdgShellHandler::grab`, `popup_grab`, `end_popup_grab`): o teclado
    vai para o popup, clicar fora fecha e o foco volta à janela na hora; popups acima da barra de
    título e fora das bordas no `surface_under`; não cobrem a barra de menu nem o Dock.
  - Testado na sessão oculta: lista do Teclado passando da janela, escolha pelo teclado e pelo mouse,
    Esc, clicar fora, lista de 40 itens rolando (rodinha e seta), e a lista suspensa do GTK (zenity).

## Fase 22 — Lista de 21/11/2026

- [x] 22.1 Dock no Moderno (v0.12.82): bordas finas em cima e dos lados, faixa de baixo mais alta
  com o pontinho de app aberto no meio dela, com folga do ícone e da borda.
- [x] 22.2 Mesa (v0.12.82): as miniaturas dos papéis de parede rolam (roda e barra) quando não
  cabem, em todas as coleções.
- [x] 22.3 (v0.12.89) Confirmações e senhas sempre em janela própria (regra: nunca dentro da janela
  do app). `Ui::alert` abre uma janela filha (sem barra, com sombra e, no Moderno, os quatro cantos
  arredondados), centrada sobre a dona perto do alto; a dona fica parada até a resposta. Vale para
  todo app sem mudar nada nele (GLOVE_ALERT_SHEET=1 volta à folha). As senhas já eram janela
  própria (glove-senha, v0.12.78). Botão azul do Moderno com texto branco.
  - [x] 22.3.1 (v0.12.91) Revisão das cores do Moderno Escuro em 13 apps: sem metal escovado
    no Moderno (`brushed_metal` vira faixa lisa, que escurece; a barra do Música), visor da
    Calculadora neutro (escuro no Escuro), a sigla do teclado na barra legível no Escuro. As
    abas segmentadas já estavam certas.
- [x] 22.4 (v0.12.83) Capturas na pasta Imagens/Capturas de tela (criada se não existir); o Visualizador
  salva ali por padrão.
- [x] 22.5 (v0.12.87) Busca Rápida no Moderno: no centro da tela, no visual moderno (campo grande,
  cantos arredondados, sombra macia, seleção em pílula; o Escuro pelo PanelStyle).
- [x] 22.6 (v0.12.85) Moderno: os quatro cantos arredondados em todas as janelas (no compositor, com um
  programa de textura que recorta os cantos de baixo de cada superfície: vale para qualquer app).
- [x] 22.7 (v0.12.90, glove-web 1.0.0) Navegador próprio do Glove (base Chromium), leve para
  máquinas fracas: `crates/web` (workspace à parte), o CEF 156 sem janela (a página desenhada numa
  janela do glove-ui), abas, barra de endereço com busca, menu de contexto solto do Glove,
  downloads, alert/confirm como alertas do Glove, uma instância só (socket). Sem o processo da GPU,
  até 4 processos de página, sem cache de voltar e sem rede de fundo. Pacote `glove-web` (o motor
  em /usr/lib/glove-web), dependência do glove-os e na ISO; a CI só recompila quando a versão dele
  muda. O ícone do Navegador (glove-navegador) abre ele primeiro.
  - [x] 22.7.1 Cursores (mão nos links): v0.12.94. O resto foi para a 22.13.
- [x] 22.8 (v0.12.88) Menus de contexto soltos (acima de tudo, fora da janela); o submenu abre ao lado do
  item, alinhado com a primeira opção; só sobe se faltar espaço no monitor. O app pede o menu ao
  Glove (`Ui::context_menu`, protocolo `CTX … CTXEND` no socket dos menus) e o compositor o desenha
  como os da barra; a escolha volta como ação de menu. Arquivos (com as bolinhas dos rótulos) e
  Visualizador já usam; fora do Glove, o menu antigo dentro da janela continua.
- [x] 22.9 (v0.12.86; tempos na v0.12.95) Lâmpada Mágica: 500 ms em duas fases (funil de 200 ms sem
  mexer no topo da janela, depois 300 ms sugada para o ícone); restaurar é o inverso.
- [x] 22.10 (v0.12.84) Mesa: opção de mostrar a mesa (como o F11) ao clicar numa área livre dela.
- [x] 22.11 (v0.12.93) O Firefox sai da ISO: o navegador do Glove OS é o glove-web. Quem quiser outro
  instala pela Central de Apps (o Firefox instalado continua ganhando o tema do Glove).
- [x] 22.12 (v0.12.94, Jangada 1.2.1) O navegador virou a **Jangada**, em repositório próprio
  (github.com/fabioaacarneiro/jangada, com o histórico), pacote `jangada` (substitui o glove-web,
  navegador padrão do sistema), publicado na release dela e trazido pelo CI do Glove (versão fixa
  em `jangada_version`). Ícone próprio (a jangada no mar redondo) no Dock, no tema e no pacote; o
  Dock migra o Navegador para ela. Visual e comportamento do Safari: barra com só o site e o
  cadeado, recarregar dentro dela, início, abas com o ícone dos sites, página inicial e de erro
  próprias, Sobre a Jangada; o user agent diz Jangada. No Glove todo: cursor de mãozinha e de
  texto (protocolo cursor-shape no compositor e `Ui::set_cursor`).
- [x] 22.13 (Jangada 1.2.1) Abas como as do Safari (iguais, a escolhida em destaque, ícone e
  título no meio, × ao passar o mouse); Preferências (Geral, Busca, Privacidade, Extensões,
  Avançado); favoritos (estrela, barra, menu, página inicial); histórico no menu; buscar na página;
  salvar como PDF; bloqueador de anúncios e rastreadores, modo escuro nas páginas, Não Rastrear/GPC,
  bloqueio de janelas sozinhas, apagar cookies; buscador escolhido; reabrir as abas; zoom padrão.
- [x] 22.14 (v0.12.95, Jangada 1.3.0) Jangada completa: janela sem barra de título (os botões da
  janela na barra dela, `use_own_frame_main`/`Ui::window_buttons`/`Ui::toolbar_drag`; o compositor
  dá sombra e cantos às janelas sem moldura, no clássico só os de cima), campo de endereço mais
  baixo, abas sempre à vista com um só + depois da última e as de fundo um tom acima da faixa,
  botão do meio (aba por trás; fecha a aba) e rolagem lateral, Reabrir a Última Aba Fechada,
  Reabrir as Abas da Última Sessão, janela Histórico, janela Downloads, Imprimir pela folha do
  Glove. Desempenho: a página vai do motor direto para a imagem da aba só nas áreas que mudaram,
  e para a janela em faixas com chave (sem conferir bytes); a janela só é refeita quando algo
  muda (`App::tick_redraw`). Medido na mesma página: ~13% → ~3,5% de CPU no processo da janela.
  - [ ] 22.14.1 Ainda falta a entrada de idiomas (IME). Feitos depois: senhas e autopreenchimento
    (Jangada 1.4.0), extensões no formato do Chrome com scripts nas páginas e armazenamento
    (1.11.0; as da loja com script de fundo continuam fora: o motor sem janela não as carrega) e as
    ferramentas do desenvolvedor (1.12.0).
- [x] 22.15 (v0.12.95) Menus de contexto no monitor do clique (e o submenu no da janela-mãe),
  desenhados também nos monitores extras; ícone da central com a bolinha de cima à esquerda e a de
  baixo à direita; logo da barra de menus chapado no Moderno (preto no claro, branco no escuro);
  **Usar a aparência em todo o sistema** (Aparência): abertura da sessão, bloqueio e tela de saída
  no Moderno, e, com a senha de administrador, a tela de login (/etc/glove/login) e os temas do
  Plymouth glove-moderno e glove-moderno-escuro (`glove-prefs --tema-sistema`); Monitor com o % de
  CPU dos processos como fatia da máquina inteira (a soma bate com o resumo embaixo).
- [x] 22.16 (v0.12.96, Jangada 1.3.1) A luva chapada redesenhada em vetor (palma, quatro dedos com
  os vãos, polegar, punho e a mordida), no lugar da silhueta tirada da imagem de gel; ícone da
  central como nos sistemas de hoje (de cima só o contorno, bolinha à esquerda; de baixo cheio, com
  a bolinha vazada à direita); o glove-ui não chama mais o app nas passadas de pintura da janela de
  alerta (o "Sobre" da Jangada piscava e o OK sumia); Jangada: iniciar a sessão no Google
  (Preferências ▸ Contas e menu Jangada) com o user agent de um Chrome comum; o atualizador do Glove
  também atualiza a Jangada.
- [x] 22.17 (v0.12.97, Jangada 1.4.0) Preferências › Telas do Sistema: tema próprio para a sessão
  (abertura, bloqueio, saída), a tela de login e a abertura do sistema (`screen_session`,
  `screen_login`, `screen_boot`; "" segue a opção "em todo o sistema"); o comando de administrador
  usava o caminho do glove-apps (o multi-call não sabia que era o glove-prefs) e o login nunca
  mudava: agora usa o atalho e confere o arquivo depois. Jangada 1.4.0: escudos com o motor do Brave
  (`adblock`: rede e cosmético, contagem por aba, por site, cookies de terceiros, WebRTC),
  gerenciador de senhas no chaveiro (guardar ao entrar, preencher), importar do Chrome, Chromium,
  Brave, Edge e Vivaldi (favoritos, histórico, cookies, senhas; AES-128-CBC com a chave do
  chaveiro), menu Extensões, passkeys desligadas (travavam o login do Facebook), Contas sem piscar.
- [x] 22.18 (v0.12.98, Jangada 1.5.0 a 1.10.0) Sliders com um só padrão (botão redondo; o trilho
  acompanha o moderno) e alça de redimensionar moderna; Teclado ▸ Adicionar Layout (janela com
  busca no catálogo do sistema); Telas do Sistema com a prévia do bloqueio, da saída e do início no
  tema escolhido. Jangada: sugestões do histórico e dos favoritos na barra, janela privada (tudo na
  memória), Ver Código-Fonte, página inicial personalizável, permissões dos sites (câmera,
  microfone, localização, notificações; guardadas por site) e pacotes para Fedora, Arch e
  Slackware, cada um conferido instalando na própria distribuição.
- [x] 22.19 (v0.12.99, Jangada 1.11.0 e 1.12.0) Barra de menu e Dock em todos os monitores (mesa
  estendida): a barra pintada na largura de cada monitor, o mouse traduzido para o item
  equivalente do principal e os menus abertos no monitor do clique; só o Dock sob o mouse amplia;
  a barra dos monitores sem a janela ativa esmaecida; zoom nos extras entre a barra e o Dock deles;
  Preferências ▸ Monitores liga ou desliga cada um (`[monitor] menubar_all`, `dock_all`,
  `dim_inactive`). A Jangada entra nos repositórios dnf e pacman do Glove (assinados pela mesma
  chave) e o instalador a instala no Fedora, Arch e Slackware. Jangada 1.11.0: extensões no formato
  do Chrome (pasta, .zip ou GitHub; linha de comando e Preferências ▸ Instaladas). Jangada 1.12.0:
  ferramentas do desenvolvedor (o inspetor do motor numa aba, pela porta local de depuração,
  desligada por padrão) e um teste que exige tradução para todo texto.
  - [x] 22.19.1 (v0.13.1) A central de controle, o volume e a Busca Rápida abrem no monitor da
    barra em que foram clicados.
- [x] 22.20 (v0.13.0) Tela de login nos temas modernos com layout próprio: o papel de parede
  desfocado na tela inteira (pintado em 1/4, desfocado em caixa e ampliado), os usuários lado a lado
  com fotos redondas, a senha embaixo da foto escolhida com a seta de entrar e Cancelar, Repouso,
  Reiniciar e Desligar no pé da tela; o Glove da tela de login estica na tela toda a janela que não
  é de tamanho fixo. Telas do Sistema ▸ **Ver a Tela de Login…** abre o login de verdade numa janela,
  em modo de teste e no tema escolhido (`glove-login --fake --tema TEMA`). Internacional ▸ **Instalar
  Este Idioma…** (pela senha de administrador; `glove-prefs --instalar-idioma`), conferido no Debian,
  Ubuntu, Arch e Fedora.
  - [x] 22.20.1 (v0.13.2, Jangada 1.13.0) O painel "Iniciando sessão" aparece de verdade: o relógio
    dele começa no primeiro quadro desenhado e a mesa é preparada por etapas enquanto ele cobre a
    tela (antes o primeiro quadro preparava tudo e o painel passava com a tela preta). Com o Dock em
    todos os monitores, o que some sozinho sobe só no monitor do mouse, o Dock dos monitores sem
    foco fica esmaecido como a barra, e cada barra acende o próprio menu (as outras não piscam). A
    Lâmpada Mágica também com o Dock à esquerda ou à direita (o shader gira o funil). Login escuro:
    bolinhas da senha e ícones de Repouso, Reiniciar e Desligar brancos (o kit desenha as bolinhas
    sem o remapeamento do escuro, o que vale para todo campo de senha). Jangada 1.13.0: a placa de
    vídeo desenha as páginas por padrão (se não subir, o motor volta ao processador sozinho).
  - [x] 22.20.2 (v0.13.3, Jangada 1.14.0) A miniatura das minimizadas não sobe no Dock do principal
    quando o Dock que some sozinho é revelado em outro monitor. Jangada 1.14.0: na sessão Wayland
    (sem DISPLAY) a placa de vídeo nunca subia (o EGL sem tela não acha configuração); agora o
    motor usa o ANGLE sobre o Vulkan, que sobe sem tela, e é atendido na hora em que pede para
    trabalhar (antes esperava tiques de 16 ms fora do compasso da tela: a rolagem dava trancos).
    Kit: a janela entrega o quadro sem copiar a mesma área várias vezes.
  - [x] 22.20.3 (v0.13.4) Bandeja de ícones na barra de menu: o Glove atende
    `org.kde.StatusNotifierWatcher` (e se registra como host) no D-Bus da sessão; os ícones dos
    apps (StatusNotifierItem: IconPixmap ou IconName pelo tema, relidos a cada sinal) viram extras
    à esquerda dos do sistema (`Extra::Tray` no kit). Clique = `Activate` (ou o menu, se o app só
    tem menu ou não diz: os da appindicator); botão direito = o menu do app
    (`com.canonical.dbusmenu`: GetLayout vira menu do Glove, Event "clicked" no item). Os ícones
    saem quando o app deixa o barramento. Sem a bandeja, o Telegram encerrava ao fechar a janela.
    Conferido com um item de teste e com o `nm-applet` num D-Bus próprio.
  - [x] 22.20.4 (v0.13.5, Jangada 1.15.0) Feeds longos sem travar: os scripts de página da Jangada
    liam a página inteira a cada 0,7 s (escudos genéricos) e regravavam a folha de estilo toda a cada
    resposta; o de senhas procurava o campo de senha a cada mudança. Agora só o que chegou, quando o
    navegador está livre, cada resposta numa folha nova, e senhas no máximo 1×/s. Num feed simulado
    (45 s): de 43 tarefas longas (6,9 s travado) para nenhuma. Com as Jangadas de verdade e os
    escudos ligados (página servida num domínio falso): 1.14 com 7,9 s travado e pior quadro de
    317 ms; 1.15 com 0,17 s e 83 ms.
  - [x] 22.20.5 (v0.13.6, Jangada 1.15.1) Clicar numa sugestão da barra de endereço abre o site.
    O campo da barra perdia o foco no apertar do botão (fora dele), a lista sumia no mesmo quadro e
    o soltar não achava mais a sugestão; o clique ia para a página. Agora a escolha vale no apertar
    e a página não recebe esse clique até o botão subir. Conferido na sessão oculta: 1.15.0 deixa o
    clique na página, 1.15.1 abre a sugestão.

## Fase 23 — Jangada com vídeos H.264 e mais fluida: o motor WebKitGTK (23/11/2026)

- [x] 23.0 Decisão (23/11/2026): trocar o motor em vez de compilar o Chromium. Compilar o
  CEF com os codecs custaria ~30 GB de código e uma compilação quase inteira por mês (cada
  atraso deixava falhas conhecidas sem correção); o WebKitGTK é o motor que as distribuições
  mantêm, com as correções de segurança pelo gerenciador de pacotes, e os vídeos pelo GStreamer.
  A Jangada 1.x (CEF) fica na branch `cef`.
- [x] 23.1 Motor com H.264/AAC (Jangada 2.0.0). O GStreamer do sistema decodifica H.264, AAC,
  VP9, AV1 e Opus (no Fedora, o H.264 pelo OpenH264); com o VA-API, pela placa de vídeo.
  Conferido: YouTube tocando, WhatsApp Web aceitando o navegador (os sites veem o Safari).
- [x] 23.2 Página direto da placa (Jangada 2.0.0). A página é um widget do WebKitGTK dentro da
  janela, embaixo do desenho do glove-ui (o backend GTK do kit: as barras em texturas por cima,
  transparentes onde a página aparece, e o mouse passa por elas): a placa de vídeo desenha a página
  direto na tela, sem cópia pelo processador. Parada, a Jangada não gasta processador.
- [x] 23.3 Tudo da 1.x no motor novo: abas, sugestões, favoritos, histórico, sessões, downloads,
  buscar na página, PDF e impressão, alertas e permissões em janela própria, menu de contexto do
  Glove, janela privada (sessão efêmera do motor), senhas e extensões num mundo isolado, escudos
  (as mesmas listas convertidas para os filtros nativos do WebKit, sem script na página), Não
  Rastrear/GPC, modo escuro nas páginas, inspetor do WebKit, tela cheia, gestos do touchpad.
- [x] 23.4 (v0.14.0) Bordas pelo protocolo da KDE no compositor (o GTK pede por ele): as janelas do GTK que
  querem as do servidor ganham a barra do Glove (as Preferências da Jangada, outros apps GTK).
- [x] 23.5 (v0.14.0, Jangada 2.0.0) Pacotes: deb (3,7 MB em vez de 110 MB), rpm e Arch dependem do WebKitGTK, do GTK 4 e
  do GStreamer da distribuição. Slackware -current: o WebKitGTK compilado no CI vai junto no
  pacote (o Slackware não o tem). Slackware 15.0: fica na Jangada 1.15.1 (GTK 4 e compilador
  velhos demais para o WebKitGTK atual); o instalador escolhe sozinho.
- [x] 23.6 (v0.14.1, Jangada 2.0.1) A janela da Jangada com a sombra e os quatro cantos
  arredondados do Glove também fora do zoom. O GTK guarda em volta das janelas sem barra uma
  margem invisível (para redimensionar), e o Glove não as reconhecia como janelas sem moldura. Agora
  o app pede a moldura do Glove pelo canal dos menus (MOLDURA glove), e o arredondamento aceita a
  superfície que contém a janela. A janela privada se vê de longe (grafite e o selo Privada), e o
  endereço se edita: o primeiro clique escolhe o endereço inteiro, o segundo põe o cursor.
- [x] 23.7 (v0.14.1) A aparência no instalador (página Aparência, depois de Conta): vale para o
  sistema inteiro: janelas, ícones, tela de login, abertura e desligamento. A regra dos ícones é
  uma só (`glove_config::icones_da_aparencia`): Mide no Moderno Claro, Mide Escuro no Moderno Escuro
  e os do Glove nas clássicas. Nas Preferências, com "Usar a aparência em todo o sistema", trocar
  a aparência troca os ícones, e a tela de login ganha os mesmos ícones.
- [x] 23.8 (v0.14.2, Jangada 2.0.2) A Jangada nítida em telas HiDPI (1,25, 1,5, 2). As barras
  borravam em escala fracionária: o backend GTK do glove-ui mandava o desenho pelo nó de
  textura com filtro, que o GTK reamostra. Com o nó de textura simples, cada pixel do desenho
  cai num pixel da tela: conferido pixel a pixel (diferença 0) em 1,25, 1,5 e 2, no GTK 4.14 e
  no 4.18. Para testar escalas numa tela comum: `GLOVE_ESCALA=1.5 glove --winit`.
- [x] 23.9 (v0.14.3, Jangada 2.0.3) Revisão da Jangada 2 (estabilidade, compatibilidade, desempenho,
  HiDPI), cada falha reproduzida na sessão oculta antes e depois:
  - Quedas: `prompt()` e sair de uma página com aviso de saída (`beforeunload`: Gmail, editores,
    formulários) derrubavam a Jangada inteira (falha de segmentação: o diálogo era fechado dentro
    do sinal do motor, que o soltava de novo em seguida).
  - Abas: fechar uma aba aberta por outra (window.open, login em janelinha) matava o processo que
    as duas dividem, e a que abriu caía ("A página parou de responder"); `window.close()` não
    fechava a aba; fechar uma aba antes da escolhida trocava a escolhida. A aba comum continua
    soltando o processo na hora (a memória volta já).
  - Downloads: o que o motor não sabe mostrar e não vem marcado como anexo (`.zip`, `.deb`,
    `application/octet-stream`) era ignorado sem aviso; sem a pasta Downloads todo download
    falhava como "Cancelado" (agora a pasta é criada, e a falha diz "Falhou").
  - Barra: carregar pelo endereço, por uma sugestão ou por um favorito não mostrava a faixa azul
    nem o botão de parar, e um endereço inválido não mostrava a página de erro (os avisos do
    motor chegavam com a página ainda emprestada e se perdiam).
  - Histórico: regravado inteiro a cada troca de título (um site que pisca o título: 167
    gravações de 219 KB em 10 s; agora 8, em lote).
  - Menu do botão direito: abria no canto da página com o mouse parado sobre uma aba nova; e
    "Salvar Página como PDF" abria Imprimir.
  - Janela: abria maior que a tela em 1366 × 768 ou com a tela em 150% (agora cabe na menor tela).
  - Senhas: o chaveiro é consultado fora da linha principal (trancado, congelava a Jangada).
  - Extensões: com dois scripts na página, só o primeiro recebia as respostas do armazenamento;
    um erro de escrita num script derrubava os outros; instalar de novo com o manifesto mudado
    deixava duas cópias; o pedido de armazenamento aceitava caminhos no lugar do nome. A API
    atende por `jangada` (e por `chrome`), com `storage.local.clear`.
  - Documentação: o README dizia "extensões no formato do Chrome" e prometia `run_at`; agora diz
    que é um formato próprio (não roda as da loja do Chrome), com o guia `docs/EXTENSOES.md` e o
    exemplo mínimo `exemplos/ola/` em JavaScript; e lista o que ainda não funciona.
- [x] 23.10 (v0.14.4, Jangada 2.0.4) O que tinha ficado da revisão, conferido na sessão oculta:
  - Abas abertas por trás carregam com a página no tamanho certo (era `innerWidth` 0): as abas
    escondidas saem da tela mas ficam com o lugar marcado no `NativeHost`.
  - Os scripts das extensões e o das senhas entram quando o documento fica pronto (um script de
    usuário do motor avisa a Jangada), sem esperar a página acabar de carregar.
  - `prompt()` numa janela própria com o campo do texto (Esc e fechar a janela cancelam; fechar a
    aba com a pergunta aberta não derruba nada).
  - Ler a área de transferência por script: a pergunta numa faixa no alto da página (Negar, Só
    desta vez, Permitir). Prender o mouse: a Jangada permite (o aviso "Esc solta" sai quando
    prende de fato).
  - A faixa de abas rola quando não cabem todas (setas nas pontas, a roda, acompanha a escolhida).
  - Reabrir as abas da última vez: cada uma carrega ao ser escolhida, já com o título guardado
    (16 abas reabertas: 1 processo de página em vez de 16).
  - As opções da linha de comando da Jangada em inglês (`--install`, `--extensions`, `--remove`,
    `--private`, `--debug`, `--yes`, com `--help` e `--version`); as de antes continuam aceitas.
  - CI do Slackware: o Rust do sistema serve (o script lia `~/.cargo/env`, que só existe com o
    rustup, e o pacote falhava depois de três horas compilando o motor); o motor vai para o cache
    assim que existe, mesmo que um passo de depois falhe.
- [ ] 23.11 Pendências da Jangada:
  - (M) Prender o mouse no Glove: o compositor ainda não oferece os protocolos de travar o
    ponteiro e de movimento relativo (pointer-constraints e relative-pointer); sem eles o pedido
    da página falha, mesmo com a Jangada permitindo.
  - (P) Honrar `run_at: document_start` nas extensões (hoje todas entram com o documento pronto).
  - (G) Chamadas de vídeo: o WebKitGTK do Debian 13 vem sem WebRTC (e sem DRM). Só muda com o
    motor compilado à parte, como já é no Slackware.
  - (motor) Em 125% e 150% o WebKitGTK desenha a página em 200% e o GTK reduz: acompanhar a
    escala fracionária no motor.
  - (P) O desenho do kit ocupa a janela inteira (transparente sobre a página): em 4K são dezenas
    de MB; limitar às barras.
  - (P) O kit ainda chama `glove-senha --campos` e `glove-prefs impressao` pelos nomes de antes
    (que continuam aceitos): trocar na próxima versão do kit.
  - (decisão) Os nomes dos próprios programas em português (`glove-senha`, `glove-chaves`,
    `glove-sair`, `glove-arquivo`, `glove-instalador`, `glove-escolher`… uns 25): passar para o
    inglês mexe nos pacotes, nos atalhos, no Dock de quem já usa e nos identificadores das
    janelas; só com a decisão do usuário, e com atalhos de compatibilidade.
- [x] 23.12 (v0.14.5) A linha de comando em inglês em todas as ferramentas do Glove (regra do
  projeto: comandos e opções sempre em inglês). Os nomes de antes, em português, continuam aceitos
  em silêncio (atalhos e scripts antigos), e as chamadas entre os componentes já usam os novos.
  - `glove`: `--session`, `--window`, `--displays` (eram `--sessao`, `--janela`, `--monitores`).
  - `glove-files`: `--open`, `--transfer move|copy`, `--view-options`, `--desktop-view-options`,
    `--preferences`, `--connect [--now]`, `--eject`, `--eject-warning`, `--duplicate`, `--trash`,
    `--empty-trash`, `--show`.
  - `glove-prefs`: `--join`, `--install-language`, `--system-theme`, `--check-updates`, e os
    painéis pelo nome em inglês (`glove-prefs network`, `sound`, `displays`, `date-time`,
    `login-items`, `software-update`…; o nome de dentro, guardado nos favoritos, não mudou).
  - `glove-sair shutdown|restart|logout|quit` (e `cancelled`, `failed`); `glove-arquivo
    compress|expand`; `glove-notes new`; `glove-escolher open|save|folder --title --name --in
    --types`; `glove-senha --ask|--fields`; `glove-chaves --count`; `glove-disks --write`;
    `glove-instalador --dry-run`; `glove-login --theme`; `glove-view --draw`; `glove-arte
    icons|preview`.
  - `glove-setup-tool.sh`: os textos em português também mostram os comandos em inglês
    (`install`, `uninstall`, `deps`, `all`, `iso test`, `login remove`, `grub remove`, `help`).

- [x] 23.13 (v0.15.1, Jangada 2.1.1, glove-ui 0.2.71) Digitar na barra de endereço da Jangada
  ficava lento com a lista de sugestões aberta (relato do usuário em 24/11/2026). A causa estava
  no kit: `Fonts::ellipsize` cortava o texto com "…" tirando uma letra de cada vez e medindo o
  texto inteiro de novo a cada uma, e a lista desenha título e endereço de até 8 visitas a cada
  quadro. Medido: um endereço de 883 caracteres custava 40 ms por chamada e um de 4,8 mil, 1
  segundo; o histórico do usuário tem 2000 visitas, 10% delas com mais de 883 caracteres. Num
  histórico de teste com esse perfil, cada tecla custava mais de 5 segundos de processador na
  Jangada 2.0.4 e custa de 10 a 40 ms na 2.1.1.
  - `ellipsize` numa passada só, com um teste que confere o resultado igual ao de antes em
    várias fontes, tamanhos e larguras; `Fonts::index_at` (a posição do clique no campo de uma
    linha) também numa passada. Vale para todos os apps (são 117 usos do corte no Glove).
  - Na Jangada, as sugestões são refeitas só quando o texto muda, numa passada pelo histórico.
  - Fica para depois: a área de texto de várias linhas ainda mede o começo da linha a cada
    letra no clique (as linhas são curtas por causa da quebra, mas uma linha sem quebra muito
    longa demoraria).

- [x] 23.14 (v0.15.3, Jangada 2.1.2) Colar uma captura de tela e soltar arquivos nos sites
  (relato do usuário em 25/11/2026: a captura no Ctrl+V não entrava no Telegram, e arrastar
  também não). A causa é o WebKitGTK: no `paste` e no `drop` a página só vê `text/uri-list`
  vazio e nenhum arquivo (conferido também no MiniBrowser do próprio WebKitGTK, com a área de
  transferência do Glove e com a de outro app).
  - Ctrl+V (e Editar ▸ Colar, o menu de contexto) com uma imagem ou arquivos copiados: a Jangada
    lê a área de transferência e manda à página o `paste` com os `File` (como os outros
    navegadores). Se a página não tratar (um campo de texto comum), o motor cola como antes; só
    com texto, a tecla vai direto para a página.
  - Arquivos arrastados de fora (mesa, Arquivos): um alvo de soltar do GTK antes do motor manda
    `dragenter`/`dragover`/`dragleave`/`drop` com os arquivos (já no primeiro `dragenter` a
    página vê "Files"). Arrastar dentro da Jangada continua com o motor; um link solto de outro
    app abre na aba. Até 512 MB por vez (os bytes atravessam como texto até a página).
  - Conferido na sessão oculta: colar (imagem de outro app e a cópia da mesa do Glove) e soltar
    da mesa chegam à página como `image/png` com o tamanho certo.

- [x] 23.15 (v0.15.4, Jangada 2.1.3, glove-ui 0.2.73) Desempenho, a partir de relatos do usuário
  no Panasonic CF-SX3 (i5-4200U, Intel HD 4400):
  - Todos os Apps, modo de edição (os ícones balançando) travava: a cada quadro a grade inteira
    era redesenhada no processador, com cada ícone girado por filtragem, e reenviada à placa
    de vídeo. Agora cada ícone é uma textura própria (com margem transparente), enviada uma
    vez, e a placa de vídeo gira e aumenta cada um com um programa de textura (`JIGGLE_SHADER`).
    Vale com a grade parada no modo de edição e ao arrastar; com pasta aberta, página
    deslizando, busca ou renomeando, o caminho antigo continua. Medido na sessão oculta (escala
    1,5; lá a placa é simulada no processador): o trabalho do compositor no modo de edição caiu
    de 563 para 48 ms por segundo.
  - Jangada: as faixas transparentes da camada das barras (as que ficam sobre a página) não
    viram mais textura, então o GTK deixa de misturá-las com a página a cada quadro. Rolando
    uma página longa, a Jangada gastou 30% menos processador (6,6 s → 4,6 s). O histórico só é
    relido do disco quando o arquivo muda (antes, a cada 3 segundos).
  - (v0.15.5) Com o Dock oculto, Todos os Apps o mostra, mas os ícones ficavam por baixo
    dele: a grade usava a área útil de sempre, que não desconta o Dock quando ele se esconde.
    Agora a grade sempre deixa o espaço do Dock (`work_area_with(true)`), igual ao Dock fixo.
  - (v0.15.6, glove-ui 0.2.74) Os apps com ícone em XPM (o Eclipse, o Python 3.13) apareciam
    sem ícone: o kit só lia PNG e SVG. `sysicons::load_xpm` lê o formato (com teste, inclusive
    com os ícones reais do computador do usuário).
  - Fica para medir na máquina do usuário (a sessão oculta não tem placa de vídeo): um
    `jangada --profile` com o tempo de cada quadro e a aceleração de fato ligada.

- [x] 23.16 (v0.15.8, glove-ui 0.2.76) Escolher a saída de som, inclusive o headset (relato do
  usuário em 26/11/2026: o headset não aparecia nem dava para escolher; "ter só o slider não
  está bom").
  - A causa: o painel listava as saídas do `wpctl status`, que só mostra as do perfil em uso
    da placa. As placas dos notebooks com SOF/UCM põem "Speaker" e "Headphones" em perfis
    diferentes, então o fone ligado no conector nunca aparecia.
  - `glove_config::audio` (no kit): lê o `pw-dump` e lista cada porta de cada placa
    (`EnumRoute`), com nome (alto-falantes internos, fones de ouvido, o nome do monitor no
    HDMI, o do aparelho USB ou Bluetooth) e tipo. Escolher uma troca o perfil da placa quando
    precisa (o de maior prioridade que tem a porta), troca a porta do sink quando ele tem mais
    de uma, espera o sink novo e o torna o padrão. Portas sem nada ligado (HDMI sem monitor)
    não aparecem; sinks feitos por programas (filtros) aparecem como "Virtual".
  - Preferências ▸ Som ▸ Saída e Entrada: a lista vira uma tabela com Nome e Tipo, como no 10.4.
  - Barra de menus: o ícone de volume abre um menu com o volume num slider, as saídas (com ✓
    na atual) e "Preferências de Som…", no lugar do slider vertical sozinho.
  - (v0.15.9, glove-ui 0.2.77) No computador do usuário a troca para os fones não marcava nem
    funcionava: depois do `set-profile`, a placa (SOF/UCM) continua dizendo o perfil antigo no
    `Profile`, então o sink novo não era reconhecido e o WirePlumber punha o som no HDMI. Agora
    a porta que toca vem do `Route` e dos sinks que existem. Conferido no computador do usuário:
    alto-falantes → fones e de volta, cada troca em menos de 1 s.

- [x] 23.17 (v0.15.9, Jangada 2.1.5) Pedidos de 26/11/2026:
  - Um Dock por monitor: as janelas minimizadas vão para o Dock do monitor em que estavam (antes
    iam todas para o do principal, e a cópia no outro monitor mostrava um lugar vazio, porque
    as miniaturas só eram desenhadas no principal). Todos os Docks têm os mesmos apps; cada um,
    só as minimizadas dele. O Dock sob o mouse é o "vivo" (amplia, nome, clique); os outros
    são desenhados parados com os itens deles (`dock_stills`). A animação de minimizar e as
    miniaturas são desenhadas no monitor delas. Conferido com o monitor falso (`fakeout`):
    uma calculadora minimizada em cada monitor, cada uma no seu Dock, e restaurar pelo Dock
    do segundo a devolve a ele.
  - Todos os Apps: as minimizadas sumiam do Dock (o lugar ficava vazio): o Dock era desenhado
    por cima da grade, mas as miniaturas ficavam embaixo dela.
  - Editor de Texto: colar um texto grande demorava (2 MB: um quadro de 463 ms, quase tudo no
    layout do texto novo inteiro). Agora uma mudança grande (mais de 40 KB) entra com uma
    estimativa da altura de cada parágrafo (`estimate_para`); os parágrafos perto da tela e do
    cursor são diagramados na hora e o resto em fatias de 12 ms nos quadros seguintes. 2 MB:
    o quadro do colar caiu para 88 ms, e o resto termina em quadros de ~22 ms com a janela
    respondendo. O PDF continua com tudo diagramado (`exact_only`).
  - Jangada: "Mostrar na Pasta" abre o Arquivos com o arquivo baixado já escolhido
    (`glove-files --show`); fora do Glove, o pedido padrão (FileManager1 ShowItems).
  - (v0.15.10, Jangada 2.1.6) Extensões com `"run_at": "document_start"` (pedido de um
    colaborador, darkstarfire, para bloquear o anúncio do YouTube antes do primeiro vídeo):
    os scripts dessas regras entram no começo de cada documento (`UserScript` em `Start`, no
    mundo da extensão, com o teste do endereço em expressão regular e a API montada só nas
    páginas que casam). As outras regras continuam com a página pronta (o padrão do Chrome é
    `document_idle`; o patch original punha todas no começo, o que quebraria as extensões
    que esperam a página). Ligar, desligar, instalar ou remover uma extensão refaz os scripts
    das abas abertas. Conferido numa navegação real (sessão oculta): o script do começo rodou
    antes de qualquer script da página, sem `<body>`, já com `chrome.runtime`; a regra comum
    rodou depois, como antes.

- [x] 23.18 (v0.15.11, glove-ui 0.2.78) Pedidos de 26/11/2026 (tarde):
  - Captura como no Mac: Super+Shift+3 (tela) e Super+Shift+4 (área, em qualquer monitor); a
    tecla Print continua valendo, e as gravações foram para Alt+Shift+Super+3/4 (as
    configurações antigas com os atalhos de fábrica são atualizadas). Depois da captura a
    imagem já está copiada e a miniatura (`shot_thumb.rs`) entra pelo canto de baixo à direita
    do monitor da captura por 6 s (espera com o mouse em cima): o clique abre no Visualizador
    para desenhar; arrastar leva a imagem para uma janela (lista de arquivos e image/png).
    Conferido na sessão oculta: o clique abriu o `glove-view --draw` da captura nova e soltar a
    miniatura numa janela do Arquivos copiou o arquivo para a pasta dela.
  - Monitor extra com o Dock que se esconde: a animação de minimizar não aparecia (o desenho
    dela dependia do Dock estar à vista ali, e o lugar no Dock escondido fica fora da tela).
    Agora vale o monitor mais perto do lugar, e a janela vai para a borda certa. O pulo do
    ícone ao abrir um app só no Dock em uso.
  - Seletor de arquivos (o das janelas Abrir/Escolher dos apps, como o "Abrir Pasta" do VS
    Code): as setas andam pelas colunas como no Finder (↑↓ na coluna, → entra, ← volta).
  - Tema do Mide: o Arquivos (o Finder), o Todos os Apps (o foguete) e a Jangada ficam com o
    desenho do Glove no formato dos ícones do Mide (`mide_tile`; o foguete e a Jangada ganharam
    a variante sem o selo redondo).
  - O som pelo fone (P2) no Acer funcionou: os apps tinham ficado presos na saída de antes da
    correção da 0.15.9.
  - Telas do sistema com o papel de parede do usuário (referências do macOS Ventura/Sonoma):
    - Bloqueio, no Moderno: o papel desfocado e um pouco escurecido (pequeno, ampliado pela placa
      de vídeo), a data e a hora grandes no alto, a foto redonda, o nome e a senha numa pílula
      translúcida flutuando abaixo do meio; sem botão (Enter desbloqueia). No clássico, o painel
      de sempre.
    - Início da sessão, no Moderno: a foto, o nome e uma barra fina sobre o papel (no clássico,
      o painel com os passos).
    - Tela de login: cada sessão guarda uma cópia do seu papel (1280 px) em
      /var/lib/glove/wallpapers (criada pela instalação, 1777; a tela de login só aceita a cópia
      que pertence ao usuário do nome). O login Moderno mostra o papel do usuário escolhido (na
      lista, o do último que entrou) levemente desfocado, com o relógio no alto e os usuários
      mais embaixo; o clássico continua com o painel, sobre o papel do último usuário com um
      leve desfoque (no lugar do azul).
    - Conferido na sessão oculta: bloqueio, início e a prévia do login Moderno. A tela de login
      de verdade (greetd) só dá para ver reiniciando.
  - Dock que se esconde: só sobe depois de 0,5 s com o mouse na borda (como no Mac), para um
    clique perto da borda não trazer o Dock.

- [x] 23.19 (v0.15.12, glove-ui 0.2.79) A área de transferência (relato de 26/11/2026: às vezes
  copiar e colar não colava nada).
  - As causas: (1) não havia ponte entre os apps X11 e os Wayland (o XWM não tratava as
    seleções); (2) quando o app que copiou fecha, a cópia sumia (no Wayland quem guarda é o app).
  - `clipboard.rs`: o Glove lê os tipos leves de cada cópia (texto, HTML, lista de arquivos,
    PNG) para um histórico (25 itens, 128 MB, só na memória; o que um gerenciador de senhas
    marca como segredo fica fora do histórico). O app que copiou continua dono enquanto está
    aberto (o colar mantém todos os formatos dele, inclusive os próprios, como os do
    LibreOffice); quando ele fecha (a desconexão do cliente Wayland, ou a seleção X11 ficando
    sem dono), o Glove assume com o que guardou. A cópia passa entre X11 e Wayland nos dois
    sentidos. Atenção: o smithay avisa da cópia antes de registrá-la (a leitura fica para
    depois, num `insert_idle`).
  - Histórico na barra de menus (ícone de prancheta, `clipboard_menu`): clicar faz do item a
    cópia atual; Apagar (submenu) e Limpar Histórico. Super+Shift+V abre o histórico onde se
    está digitando (o mouse, se estiver na janela em foco) e escolher já cola (Ctrl+V enviado à
    janela; num terminal, Ctrl+Shift+V).
  - Conferido na sessão oculta: a cópia de um app Wayland e a de um X11 continuam colando
    depois de fechar o app; X11 → Wayland e Wayland → X11; o menu da barra; o Super+Shift+V
    colou o item escolhido no Editor de Texto.
  - Preferências ▸ Teclado ▸ Menu de Entrada: a opção de mostrar o histórico na barra; o
    atalho do histórico aparece em Atalhos de Teclado.
  - (Jangada 2.1.7) Relato de um colega: no Slackware a Jangada ficava com a tela preta e não
    carregava site nenhum. Os processos do motor (WebKitWebProcess, NetworkProcess, GPUProcess)
    não tinham o RUNPATH para /usr/lib/jangada/motor/lib e nem abriam (só o binário da Jangada
    tinha). Agora o CI grava o caminho neles e nas bibliotecas do motor (patchelf) e confere com
    ldd; a Jangada também põe a pasta no LD_LIBRARY_PATH ao abrir (vale para um pacote antigo).
  - Pacotes do Slackware com a marca dos pacotes de terceiros, como o slackpkg+ espera:
    glove-VERSÃO-x86_64-1_glove.tgz (a release traz também o nome antigo, -1.tgz, para a
    Atualização de Software até a 0.15.11); a release do Glove publica a Jangada com o nome novo
    (a da Jangada passa a ter na próxima versão). O atualizador aceita os dois nomes.

- [x] 23.20 (v0.15.13, Jangada 2.1.8) Pedidos de 26/11/2026 (noite):
  - A peça das extensões abre uma janelinha (como a do Chrome): cada extensão ligada com o
    ícone e o nome (o clique abre a janelinha dela, ancorada na peça), a engrenagem das opções
    e o alfinete que fixa o botão dela na barra (pinned.txt; na primeira vez, todas as que têm
    botão, para a barra não mudar). Conferido na sessão oculta: soltar o alfinete tira o botão
    da barra, e o nome abre a extensão.
  - O WhatsApp Web deslogava sozinho (o celular continuava mostrando o aparelho conectado): o
    ITP do WebKit (ligado junto com o bloqueio de cookies de terceiros) apagou os dados de
    whatsapp.com (dataRecordsRemoved = 1 no observations.db). O ITP fica desligado; os cookies
    de terceiros continuam barrados.
  - A primeira abertura congelava: sem filtros guardados, a conversão das listas dos escudos
    para as regras do WebKit rodava na linha principal (agora numa linha à parte).
  - O "piscar preto" ao clicar no botão da extensão Blur de Contatos não se repetiu na sessão
    oculta (nem com a 2.1.6): falta ver com a placa de vídeo de verdade.

- [x] 23.21 (v0.15.14, glove-ui 0.2.80) Ajustes de 26/11/2026 (noite):
  - Sem nenhuma janela aberta, o Dock que se esconde subia de uma vez: o primeiro quadro da
    animação ainda o deixa fora da tela (nada muda na tela, nenhum quadro vai para o monitor),
    e sem quadro enviado não vem o vblank que pede o próximo; a animação parava até o próximo
    evento e pulava para o fim. Agora `render_drm` pede outro quadro em 16 ms quando uma
    animação conhecida (Dock, ampliação, barra em tela cheia, minimizar) ainda está correndo e
    nenhum quadro ficou na fila.
  - 4 dedos para cima: Todos os Apps; para baixo: mostrar a mesa (com Todos os Apps aberto,
    fecha); para os lados, como os 3.
  - Tema do Mide: a Busca e o Relógio também no formato arredondado (a lupa e o mostrador do
    Glove); o Dock Moderno com 10 pontos de folga nas pontas (eram 6: o Finder colava na borda).

## Fase 24 — Tudo em inglês (decisão de 24/11/2026)

Decisão do usuário: todo nome do projeto fica em inglês (programas, identificadores das janelas,
serviços, variáveis de ambiente, arquivos de dados e o código por dentro), sem manter os nomes
antigos ("corte limpo"); a interface continua traduzida e segue o idioma do sistema. São cerca de
104 mil linhas de Rust (72 mil no Glove, 25 mil no kit, 6 mil na Jangada), então vai em etapas,
cada uma compilada e conferida na sessão oculta antes da seguinte.

Os nomes novos dos programas (todos com `glove-`): agenda→calendar, ajuda→help, arquivo→archive,
arte→art, bateria→battery, boasvindas→welcome, central→appcenter, chaves→keychain,
contatos→contacts, copias→backup, correio→mail, dicionario→dictionary, escolher→chooser,
fontes→fonts, fotos→photos, gravacao→screenrec, gravador→voicerec, instalador→installer,
mensagens→messages, musica→music, navegador→browser, registros→console, sair→logout, senha→auth,
utilrede→netutil.

- [x] 24.1 (v0.15.0, Jangada 2.1.0) Linha de comando sem os apelidos em português (os que a
  0.14.5 e a Jangada 2.0.4 ainda aceitavam). Os painéis do `glove-prefs` têm só o nome em inglês.
- [x] 24.2 (v0.15.0, glove-ui 0.2.70, Jangada 2.1.0) Programas: os 25 executáveis, os pacotes e
  as pastas dos crates deles (`crates/senha` → `crates/auth`…) e os identificadores das janelas
  (`glove.Sair` → `glove.Logout`…, a Jangada é `glove.Browser`). O que a configuração de quem já
  usa guardou com os nomes de antes (os apps do Dock, os painéis favoritos) passa para os de agora
  ao ser lida (`Config::rename_old_names`).
- [x] 24.3 (v0.15.0) Serviços e variáveis: `glove-battery.service` (a pós-instalação desliga o
  `glove-bateria` que uma versão anterior deixou ligado), `GLOVE_SCALE`, `GLOVE_AUTH_*`,
  `GLOVE_NO_X11`, `GLOVE_TEST*`, `GLOVE_USE_PACKAGES`, `GLOVE_NO_REPOSITORY`, `JANGADA_NO_GPU`…
- [ ] 24.4 Arquivos de dados e chaves de configuração, com migração do que já existe no
  computador de quem usa.
  - [x] Jangada 2.1.0: `settings.conf` (chaves e valores em inglês), `bookmarks.tsv`,
    `history.tsv`, `session.tsv`, `permissions.tsv`, `passwords-never.txt`, `shields-off.txt`,
    as pastas `extensions/` e `shields/`.
  - [x] (v0.15.1, glove-ui 0.2.71, Jangada 2.1.1) Glove: os valores guardados no `config.toml`,
    trocados ao ler a configuração (`Config::rename_old_names`, que agora roda antes das outras
    migrações):
    - Dock: `position` embaixo/esquerda/direita → bottom/left/right; `minimize_effect`
      escala/genio → scale/genie.
    - Monitores: `arrangement` estender/espelhar/um → extend/mirror/single; `side`
      direita/esquerda/abaixo → right/left/below.
    - Papel de parede: ondas/aurora/liso → waves/aurora/plain; `cor:R,G,B` → `color:R,G,B`;
      `wallpaper_mode` igual/por_tela/panorama → same/per-display/panorama; `wallpaper_fit`
      preencher/ajustar/esticar/centralizar/lado_a_lado → fill/fit/stretch/center/tile.
    - Aparências (`theme` e as telas do sistema): claro/listras/metal/grafite/moderno/
      moderno-escuro → light/pinstripe/metal/graphite/modern/modern-dark; "aparencia" →
      "appearance".
    - Destaque: azul/grafite/prata/dourado/laranja/roxo/vermelho/verde →
      blue/graphite/silver/gold/orange/purple/red/green.
    - Protetor de tela: aurora/estrelas/bolhas/ondas/relogio → aurora/stars/bubbles/waves/clock.
    - Sons de alerta: Gota/Sino/Vidro/Bolha/Toque/Sopro → drop/bell/glass/bubble/tap/blow (o
      nome mostrado vem da tradução, `sons::alert_label`; antes o valor guardado era o nome).
    - Cantos ativos: todas/app/mesa/painel/apps/protetor → all/app/desktop/dashboard/apps/
      screensaver. Mídia e discos: abrir/nada/video → open/nothing/video. `arrange` (mesa e
      Arquivos): nome/data/tamanho/tipo → name/date/size/kind. Arquivos: `new_window`
      inicio/mesa/documentos/computador → home/desktop/documents/computer; os lugares da barra
      lateral (`sidebar_hidden`) disco/mesa/inicio/aplicativos/documentos/imagens/musica/buscas/
      rede → disk/desktop/home/applications/documents/pictures/music/smart-folders/network.
    - Terminal: basico/oceano/grama/novela/areia/noite → basic/ocean/grass/novel/red-sands/night.
    - A chave `navegador` → `browser`; a ação de atalho `grade` → `apps`; o item Todos os Apps
      do Dock `glove.Grade` → `glove.AllApps`; a janela do vídeo `glove.VideoTela` →
      `glove.VideoScreen`; o ícone `chaves` → `keychain`.
    - Tema de abertura (Plymouth): as pastas `glove-moderno` e `glove-moderno-escuro` →
      `glove-modern` e `glove-modern-dark`. O `glove-os` atualizado troca o tema padrão de quem
      inicia com um dos antigos e refaz o initramfs (`tela-de-inicio`); a pós-instalação do
      `glove` acerta o `theme` guardado em `/etc/glove/login/config.toml`; o
      `data/install-plymouth.sh` leva a anotação `/var/lib/glove-plymouth-anterior` para
      `glove-plymouth-previous`.
    - Cuidado entre versões: um programa feito com o kit antigo (a Jangada 2.1.0) não conhece
      os valores novos (abre com a aparência clássica) e, ao regravar a configuração, punha de
      volta o atalho `grade`; por isso a Jangada 2.1.1 sai junto e a migração tira o repetido.
  - [x] 24.4b (v0.15.2, glove-ui 0.2.72) Arquivos e pastas de cada app em inglês. O que já está
    no computador muda de nome uma vez, na primeira leitura (`glove_config::move_stored`: só
    quando o antigo existe e o novo não; com os dois, vale o novo e o antigo fica parado), e as
    chaves e valores de dentro são convertidos e regravados. Cada migração tem teste.
    - Sessão: `sessao.log` → `session.log` (`.anterior` → `.previous`), `recentes` →
      `recent-apps` (`limpo` → `cleared`), `ambiente.conf` → `environment.conf` (o
      `glove-session` muda o nome antes de ler).
    - Compositor: `painel.toml` → `dashboard.toml` (widgets clock/calendar/calculator/weather/
      note/dictionary), `grade.json` → `all-apps.json` (`items`, `name`, `utilities`, e os apps
      com os nomes de hoje), `mesa-posicoes` → `desktop-positions` (`:disk:`), `portais/` →
      `portals/`, o marcador do `glove-portals.conf` (`# Generated by Glove`; o antigo continua
      reconhecido), o cache `papel/` → `wallpaper/`.
    - Música: `music.conf` (shuffle, repeat all/one/off, browser, notify, folder; yes/no),
      `music/playlists/`, `music/recent.m3u`. Vídeo: as chaves do `video.conf` (resume,
      hardware_decoding, folder_subtitles, play_next, subtitle_languages, audio_languages),
      `video-recent`, `video-positions`. Mensagens: `messages.toml` (server, port, nick, name,
      channels). Correio: `mail.toml` (continua 0600), `mail/`, `list.toml`, `User-Agent: Glove
      Mail`. Cópias: `backup.toml`, `.in-progress` e `.in-progress.lock` no disco (as sobras com
      o nome antigo continuam tratadas como cópia por terminar; uma trava antiga vale por 6 h,
      como a nova).
    - Agenda: `calendar/calendar.ics`. Contatos: `contacts/`. Lembretes: `notes/`, `.color`
      (yellow/blue/green/pink/purple/gray), o soquete `glove-notes.sock` (`new`, `all`).
      Dicionário: `dictionaries/`. Fontes: `50-glove-disabled.conf` (o antigo nunca fica ao
      lado). Arquivos: as buscas salvas em `searches/*.search` (`query=`, `where=`); a pasta dos
      AppImages continua a `~/Aplicativos` de quem já tem; sem ela, vale uma `~/Applications`
      existente ou o nome no idioma do sistema.
    - Preferências: `update-notified`, `system-notified`. Login: `glove-login-session`. Kit:
      `glove-ejected`, `glove-quiet`, o cache `sounds/`, o atributo dos rótulos
      `user.glove.label` (o antigo continua lido e sai quando o rótulo é trocado).
    - Sistema: `share/glove/wallpapers/` (era `papeis`; o caminho guardado na configuração é
      trocado e o GRUB é refeito na atualização do `glove-os`), `share/glove/installed.txt` (a
      instalação pela ferramenta acha a lista antiga e apaga o que a versão nova não tem mais),
      `/etc/glove/login/previous-manager`, `/etc/greetd/config.toml.before-glove`, o marcador
      `@PREFIX@` dos serviços. Pacote `glove-os`: `identity`, `boot-screen` (`--no-initramfs`),
      `version`, `icons/`. Os scripts de `data/` sem os apelidos `--remover`.
  - [ ] 24.4c Conversa entre os programas e o que vai nos pacotes:
    - As palavras do kit para o compositor (`MOLDURA`, `COPIAR`, `SAIR`, `GRAVAR`, `PROTETOR`,
      `EDITADO`): mudam dos dois lados de uma vez, e a Jangada junto.
    - Os caminhos virtuais do Arquivos (`/:Aplicativos`, `/:Busca`, `/:Rede`), as ações das
      notificações (`abrir`, `ver`), o `glove-help <tópico>` pelo título em português.
    - Pacote `glove-os`: `glove-os-repositorio.{gpg,asc}`, `glove-tema.xpi` (o id do tema no
      Firefox fica guardado no perfil de quem usa: pesar antes de trocar).
    - Atualizações: `novidades.json` (`versao`, `data`, `notas`) é lido pelas versões já
      instaladas: publicar os dois formatos por um tempo.
    - Montagem: a pasta de saída `pacotes/`, `ci/comum.sh`, `ci/pacotes.sh`,
      `ci/repositorios.sh`, os fluxos e os nomes dos trabalhos no GitHub; na Jangada
      `preparar.sh`, `empacotar*.sh`, `exemplos/`, o caminho do motor no Slackware
      (`/usr/lib/jangada/motor`).
- [ ] 24.5 Código por dentro: primeiro a API pública do kit, depois cada crate (módulos,
  funções, campos, comentários). O que nasce novo já nasce em inglês.
- [ ] 24.6 Textos de interface: o texto de origem passa a ser o inglês (um `pt.po` no lugar do
  `en.po`), sem mudar o que a pessoa vê.

Falha da 0.15.0, corrigida na 0.15.1: confirmar Desligar, Reiniciar ou Encerrar Sessão na janela
não fazia nada. O `glove-logout` passou a mandar ao compositor as palavras em inglês (`shutdown`,
`restart`, `logout`, `quit`) e o compositor ainda só entendia as de antes. Agora os dois lados
usam as mesmas, com um teste que as confere (`end_words_match_glove_logout`), e o comando do modo
de depuração é `end logout|restart|shutdown`. Lição: ao trocar as palavras de um programa,
conferir quem as recebe do outro lado. A auditoria das chamadas entre programas, feita em seguida
(todas as chamadas `glove-*`, as variáveis `GLOVE_*`, as palavras do soquete dos menus e os
identificadores das janelas), achou e a 0.15.1 corrige:

- O botão Encerrar Sessão… das Atualizações chamava `glove-logout encerrar` (agora `logout`).
- Quem veio da 0.14 ficou com `glove-fontes.desktop` e `glove-musica.desktop` como app padrão de
  fontes e de áudio: abrir um MP3 ou um TTF pelo Arquivos não fazia nada. O registro dos apps de
  arquivo apaga os dois e troca os nomes no `mimeapps.list`.
- Anterior à troca dos nomes: o Arquivos (Nova Janela, Obter Informações, Esvaziar o Lixo,
  Conectar ao Servidor, Opções de Visualização, Preferências, ejetar pela lateral) e o Terminal
  (Ctrl+Shift+N) relançavam a si mesmos por `current_exe()`, que no programa único é o
  `glove-apps`, e nada abria. Agora chamam pelo nome do atalho.
- Faltava o atalho `glove-screenrec` na compilação de desenvolvimento (`crates/apps/build.rs`);
  um teste confere a lista.

Atenção (decisão do usuário, "corte limpo mesmo"): depois de atualizar para a 0.15.0, a sessão
que já estava aberta ainda roda o compositor antigo, que chama os programas pelos nomes de antes.
Até sair e entrar de novo, o menu Reiniciar / Desligar / Encerrar Sessão não abre e abrir arquivos
pela mesa não funciona: reinicie pelo terminal (`systemctl reboot`) ou saia com Ctrl+Alt+Backspace.

## Fase 25 — Jangada: gerenciador de Downloads e Torrents (pedido de 26/11/2026; feito na Jangada 2.2.0)

Um menu **Downloads** na barra da Jangada com **Downloads…** (⌥⌘L) e **Torrents…**, que abrem a
mesma janela, cada um na sua aba (seletor no alto). Fechar a janela não para nada.

Ponto de partida: a Jangada já tem uma janela de Downloads (`janela_downloads` em `main.rs`:
nome, tamanho, estado; Abrir, Mostrar na Pasta, Cancelar, Limpar a Lista) alimentada por
`motor::DOWNLOADS`, só na memória. Os downloads entram por `novo_download`/`decide_destination`
em `motor.rs`; as navegações passam por `decide_policy`.

- [x] 25.1 (Jangada 2.2.0) Aba Downloads:
  - cada linha com ícone do tipo de arquivo, nome, origem (o site), data e tamanho; baixando,
    barra de progresso com velocidade e tempo restante;
  - Abrir, Mostrar na Pasta, Pausar/Continuar, Cancelar, Remover da Lista (o arquivo fica) e
    Limpar Concluídos;
  - **+ Adicionar URL…**: cola um link e baixa direto (um "wget" gráfico, pelo motor WebKit);
  - a lista guardada no disco (o histórico continua ao reabrir a Jangada).
- [x] 25.2 (Jangada 2.2.0) Aba Torrents (motor librqbit 9.1; o ajudante é a própria Jangada com
  `--torrent-daemon`, sem mudar os pacotes; fala com a janela por `$XDG_RUNTIME_DIR/jangada-torrent.sock`):
  - cada linha com nome, tamanho, progresso, velocidade de descida e subida, pares, tempo
    restante e estado (baixando, compartilhando, pausado, concluído);
  - Pausar/Continuar, Abrir, Mostrar na Pasta, Parar de Compartilhar, Remover ("só da lista" ou
    "apagando os arquivos");
  - **+ Adicionar .torrent…** e **+ Link magnet…**; clicar num `.torrent` ou num `magnet:` no
    site cai aqui (pelo tipo `application/x-bittorrent` ou pela extensão), não num download comum.
- [x] 25.3 Decisões (as sugestões aceitas pelo usuário em 27/11/2026):
  - fechando a Jangada inteira: downloads comuns param e retomam ao reabrir; torrents continuam
    no ajudante em segundo plano (com um jeito visível de encerrar);
  - compartilhar até a proporção 1:1 e parar, com limite de upload nos Ajustes;
  - onde salvar torrents: Downloads ou Downloads/Torrents.
- Ordem: 25.1 primeiro (rápido, melhora o dia a dia), depois 25.2.
- Como ficou: Pausar/Continuar só nos torrents (o WebKitGTK não pausa download; um que falhou
  ou foi cancelado tem Tentar de Novo); os torrents vão para Downloads/Torrents; compartilham
  até 1:1 e param como "Concluído"; o ajudante continua com a Jangada fechada e sai sozinho
  depois de 10 min sem nada ativo; ao abrir, a Jangada o religa se há torrents guardados.
- [ ] 25.4 Pendências: limite de upload/download nos Ajustes; escolher os arquivos de um torrent
  com vários; arrastar um .torrent para a janela.

## Fase 26 — Atalhos de teclado como no Mac, para todos os programas (pedido de 26/11/2026; não começado)

Objetivo: a tecla Super (a ⌘ do Mac) passa a ser a tecla dos atalhos em todo o sistema, e
qualquer programa (os do Glove, GTK, Qt, Electron/Chromium, Firefox, apps X11 pelo Xwayland, o
Terminal) entende os atalhos como num Mac, sem configurar app por app.

- [ ] 26.1 Levantamento: todos os atalhos do compositor, do kit (glove-ui) e dos apps do Glove
  hoje; a tabela de atalhos do macOS (sistema, texto, Finder, apps) como referência.
- [ ] 26.2 Tradução no compositor, antes de a tecla chegar ao app: ⌘+tecla vira o atalho que o
  app conhece (⌘C → Ctrl+C, ⌘V, ⌘X, ⌘Z, ⌘⇧Z, ⌘A, ⌘S, ⌘O, ⌘N, ⌘T, ⌘W, ⌘F, ⌘P, ⌘L, ⌘R…), e o
  Ctrl de verdade continua Ctrl (no Terminal, Ctrl+C interrompe, como no Mac).
  - Navegação de texto do Mac: ⌘←/→ início e fim da linha, ⌘↑/↓ início e fim do documento,
    ⌥←/→ de palavra em palavra, ⌥⌫ apaga a palavra, ⌘⌫ apaga até o início da linha (com ⇧ para
    selecionar).
  - Exceções por tipo de app: no Terminal, ⌘C/⌘V viram Ctrl+Shift+C/V; apps que já entendem a
    Super (os do Glove) recebem a tecla como está.
  - Uma tabela de exceções por app (identificada pelo app_id/classe), editável.
- [ ] 26.3 Atalhos do sistema no padrão do Mac: ⌘Tab (apps), ⌘` (janelas do app), ⌘Q, ⌘H
  (ocultar), ⌘⌥H (ocultar os outros), ⌘M (minimizar), ⌘, (preferências do app), ⌘Espaço
  (Busca), ⌘⌥Esc (Forçar Encerrar), ⌘⇧3/4/5 (capturas), ⌃⌘Q (bloquear), ⌘⇧. (arquivos ocultos
  no Arquivos) — conferindo conflitos com os atalhos atuais (Ctrl+Super+setas das mesas etc.).
- [ ] 26.4 glove-ui e apps do Glove: os atalhos dos menus mostrados com os símbolos do Mac
  (⌘ ⌥ ⇧ ⌃) e todos os apps usando a mesma tabela.
- [ ] 26.5 Preferências ▸ Teclado: ligar/desligar o "modo Mac" (para quem vem do Linux/Windows),
  trocar ⌘ e ⌥ de lugar (teclado de PC: a tecla Alt fica onde o Mac tem a ⌘) e ver/editar as
  exceções.
- [ ] 26.6 Teste: conferir em GTK, Qt, Electron, Firefox, um app X11 e o Terminal, na sessão
  oculta.

## Fase 27 — Tudo desenhado pela placa de vídeo (pedido de 28/11/2026; começado)

Objetivo: o Glove é leve; agora precisa ser rápido. Tudo o que ele desenha passa a ser desenhado
pela placa de vídeo, começando onde o ganho é maior e o uso é mais frequente. O desenho pelo
processador fica como reserva automática para máquinas sem OpenGL ES 3.0 / OpenGL 3.3.

Como é hoje: o compositor já monta a tela pela placa (smithay, GLES): janelas, animações, Exposé,
Lâmpada Mágica. Mas as peças dele (Dock, barra de menu, menus, títulos, painéis) e todos os apps
do kit glove-ui são pintados pelo processador (glove-paint `Canvas` sobre tiny-skia) e só depois
viram imagem: textura no compositor, `wl_shm` nos apps.

### Auditoria (a cada etapa)

- `tools/gpu-audit/audit.sh [PASTA] [RÓTULO]`: os mesmos cenários numa sessão oculta (Xvfb + winit,
  nada na tela de ninguém) com `GLOVE_PROF=1`: parado, passar o mouse no Dock, abrir menus,
  rolar o Arquivos com 600 itens, rolar e digitar no Editor com um documento longo, arrastar uma
  janela, zoom no Visualizador, Exposé. Sai uma tabela por cenário: o compositor (quadros,
  preparar na CPU, desenhar: média, p95, pior) e cada app (pintar na CPU: média, p95, pior;
  pixels pintados por quadro). `profmark`/`profdump` no controle de depuração marcam os cenários.
- `docs/auditoria-gpu.md`: a tabela de cada etapa (antes e depois), com memória (RSS) e CPU
  parado medidos também na máquina real (Intel UHD) quando der.
- Critério de cada etapa: o p95 do cenário que ela ataca cai pelo menos pela metade, sem piorar
  o parado nem a memória de forma notável. Sem isso, a etapa não fica.
- Na sessão oculta a placa é por software (llvmpipe): os tempos de "desenhar" só se comparam
  entre si; os de pintar na CPU são os que esta fase tira do processador.

### Etapas (pela ordem de benefício × importância; reordenada pela auditoria de 28/11)

A linha de base (`docs/auditoria-gpu.md`) mostrou que o caro é a rolagem nos apps (Arquivos,
Editor), não o Dock. A ordem passou a ser esta:

- [x] 27.1 Auditoria e linha de base: `tools/gpu-audit`, a primeira tabela e os cenários mais
  caros.
- [x] 27.2 Camada de rolagem retida em blocos no kit (`Ui::scroll_layer`): o conteúdo que rola
  fica em blocos de 256 px já pintados; rolar copia o pedaço visível e pinta só o bloco que
  entra. A tabela do kit (Arquivos, Preferências, Música, Correio…) usa. No Arquivos, as linhas
  da lista ficam prontas (refeitas só quando a pasta, a ordem ou as opções mudam). Rolar o
  Arquivos: ~10,3 → ~5,4 ms por quadro.
- [x] 27.3 Editor: o cálculo do documento inteiro só quando algo muda (parado: ~13 → ~0,5 ms
  por quadro) e o texto na camada em blocos de 128 px, com o cursor por cima (rolar: ~10,7 →
  ~6,3 ms por quadro).
- [x] 27.4 A placa rola os blocos: cada bloco vira uma subsuperfície (`wl_subsurface` +
  `wp_viewporter`) embaixo da janela, que deixa um buraco transparente; rolar só muda a posição e
  o recorte (rolar o Arquivos ~10,3 → ~2,6 ms; o Editor ~11,4 → ~2,9 ms por quadro). Na escala
  fracionária cada bloco termina onde o próximo começa (sem frestas).
- [x] 27.5 Pintura dos blocos pela placa. Medição de 28/11 (depois das etapas 27.1–27.4): um
  quadro de rolagem custa ~2,5–5 ms, dos quais ~1,4–3,2 ms pintando os blocos que entram e o resto
  na lógica da interface; digitar no Editor ~4–6 ms (repintar o bloco do parágrafo ~1,3–1,8 ms,
  o cálculo do documento ~0,65 ms, a lógica da interface ~2 ms em duas passadas). O ganho desta
  etapa é a pintura dos blocos (Glove OS 0.15.31):
  - [x] 27.5.1 O `Canvas` em modo placa (`start_gpu`/`take_gpu`): retângulos lisos (também os de
    beirada suavizada, com a mesma cobertura do tiny-skia) e letras (os bitmaps que as fontes já
    guardam) viram uma lista de comandos; o resto (caminhos, degradês, ícones) continua pintado
    pela CPU e entra na lista, na mesma ordem, como o pedaço que tocou. A lista tocada de volta dá
    os mesmos pixels (teste nas escalas 1, 1,25 e 2).
  - [x] 27.5.2 EGL + OpenGL ES 2 no kit (Wayland), carregados na hora (sem dependência para
    compilar): cada bloco ganha uma `wl_egl_window` na subsuperfície dele; um atlas de letras e uma
    página de imagens por bloco; um programa só, uma chamada de desenho por bloco.
  - [x] 27.5.3 Os blocos tocados pela placa no lugar de pintar e enviar pela `wl_shm`. Sem EGL,
    com a placa emulada (llvmpipe: custaria mais que a CPU) ou se algo falhar, voltam sozinhos ao
    caminho de antes; `GLOVE_NO_GPU_PAINT=1` força a CPU.
  - [x] 27.5.4 Medido na placa de verdade (`examples/gpu_bench.rs`, Intel ADL): a CPU gasta por bloco
    ~0,42–0,55 ms no Editor (era ~1,2–1,9 ms) e ~0,51–0,66 ms no Arquivos (era ~0,9–1,6 ms).
- [x] 27.6 A janela dos apps pela placa (Glove OS 0.15.32): a janela inteira em modo placa, como
  os blocos. Cada quadro passa pela anotação (o que mudou) e grava só essas áreas; o OpenGL ES
  pinta por cima do buffer, que guarda os quadros anteriores (idade do buffer: o que mudou desde o
  quadro que ele tem também é pintado), e só as áreas que mudaram vão ao compositor
  (`eglSwapBuffersWithDamage`). Dois comandos novos: apagar uma área (o buraco dos blocos de
  rolagem) e máscara (os cantos arredondados). Os degradês verticais e horizontais em retângulos
  viraram faixas de uma cor só (de ~0,76 ms para ~0,03 ms numa barra de 1280×60, também para quem
  pinta pela CPU). Medido na placa de verdade: uma janela inteira de 1280×800 custa à CPU ~1 ms
  (gravar + enviar) em vez de ~4,5–5 ms (pintar + copiar para a `wl_shm`). Na sessão oculta,
  Arquivos, Editor e mais 8 apps saíram com os mesmos pixels nos dois caminhos.
  `GLOVE_NO_GPU_WINDOW=1` volta a janela à CPU (os blocos continuam pela placa).
- [x] 27.7 Peças do compositor pela placa (Glove OS 0.15.33): menus (com o bico e o de som),
  barra de menus (em todos os monitores), Busca Rápida e títulos das janelas são gravados como
  lista de comandos e desenhados direto numa textura pelo GLES do compositor (o mesmo desenhista
  dos apps, agora no `glove-paint`): a CPU não pinta nem envia os pixels deles. A sombra dos menus
  fica guardada na placa (comando novo "imagem guardada", enviada uma vez). Um menu: ~0,9–1,15 ms
  pintando → ~0,17–0,31 ms gravando. Com a placa emulada (llvmpipe) ou sem GLES, volta sozinho à
  CPU; `GLOVE_NO_GPU_CHROME=1` força. O Dock já era montado pela placa (ícones como texturas).
  - [x] Primeiro passo: as sombras dos menus e da Busca Rápida ficam prontas (eram desfocadas de
    novo a cada item sob o mouse): abrir menus ~3,5–5 → ~2,5 ms, pior caso ~9 → ~3,8 ms.
  - Lição: o smithay desenha com instâncias e deixa um divisor num atributo de vértice; quem usa o
    contexto dele precisa zerar os divisores (sem isso, as letras saíam como blocos).
- [x] 27.8 Reserva pela CPU: sem GLES 3.0, kit e compositor voltam sozinhos ao desenho pelo
  processador; uma opção nas Preferências força a reserva.
  - [x] No kit (27.5/27.6): sem EGL, com a placa emulada (llvmpipe) ou se a placa falhar, os blocos
    e a janela voltam sozinhos à CPU; `GLOVE_NO_GPU_PAINT=1` e `GLOVE_NO_GPU_WINDOW=1` forçam.
  - [x] No compositor (27.7): as peças voltam sozinhas à CPU nos mesmos casos;
    `GLOVE_NO_GPU_CHROME=1` força.
  - [x] Preferências ▸ Aparência ▸ "Desenhar sem a placa de vídeo" (`appearance.cpu_drawing`):
    no compositor vale na hora (menus, barra e títulos repintados pela CPU); nos apps, para os
    abertos depois (a placa é aberta uma vez por app). Se a placa falhou, desligar a opção não
    a religa.
- [ ] 27.9 Medir na máquina real (memória por app, bateria, fluidez) e ajustar.
  - [x] Memória por app (placa Intel ADL, fora da tela): abrir a placa custava ~21 MB privados por
    app (o driver ~9, o contexto ~2, compilar o shader ~10: o compilador de GLSL fica carregado).
    O programa compilado agora fica guardado em `~/.cache/glove/gpu-program-*.bin` (chave: placa,
    driver e shaders); dos apps seguintes em diante a placa custa ~12 MB. A libLLVM do Mesa
    (~36 MB limpos) é dividida com o compositor, que já a carrega.
  - [x] Fluidez na sessão de verdade (28/11/2026): sem defeitos e tudo fluido nos apps do Glove,
    segundo o usuário. O navegador (Jangada, WebKitGTK) ainda dá breves congeladas e fica atrás
    do Edge e do Firefox; ele não usa o kit, então a Fase 27 não chega até ele (fica para um item
    próprio, depois de ver o `webkit://gpu` dele).
  - [x] A tela parou 13 s com o VS Code abrindo: a placa recusou um quadro que mostrava o buffer
    do app direto num plano (912 vezes "Page flip commit failed", EINVAL), e o mesmo arranjo era
    tentado a cada quadro. Agora, a cada recusa, a tela mostra menos direto dos buffers (só o
    cursor, depois nada) e o quadro é refeito na hora. `GLOVE_NO_SCANOUT=1` compõe sempre.
  - [x] Animações no ritmo da tela (30/11/2026): Todos os Apps (modo de edição, arrastar,
    ícones deslizando) e o painel de início andavam por um relógio de 33 ms (30 quadros por
    segundo numa tela de 60 Hz), e o aviso de volume/brilho sumia em 10 passos a 20 por
    segundo, repintado pela CPU a cada passo. Agora cada quadro pede o seguinte (no vblank;
    o relógio só segura a animação quando nenhum quadro sai) e o aviso some pela opacidade
    da placa. Na sessão oculta o modo de edição saiu de ~30 fps (preso ao relógio) para o
    limite da placa emulada. `GLOVE_WINIT_SIZE=1920x1080` muda o tamanho da janela de teste.
  - [x] Todas as peças do compositor pela placa (Glove OS 0.15.96, pedido de 11/12/2026): Dock,
    ícones da mesa, seleção, Exposé, alternadores, Forçar Encerrar, Central de Controle, avisos
    (volume, brilho, notificações), bloqueio, telas de saída, mesas, pilhas, Launchpad (destaque,
    bolinhas) e widgets do Painel gravados como lista (`chrome::gpu_canvas`). Ficam na CPU os
    cursores e o que lê os próprios pixels (recortes, miniaturas, papel de parede, protetor).
  - [x] Ícones e relógio pela placa (Glove OS 0.15.97): os ícones guardados (do Glove e dos
    temas) entram na lista só como referência, e a placa guarda a textura (`draw_frozen`). Os
    ponteiros do relógio do Painel são girados pela placa, e o mostrador só é desenhado quando
    a cidade, o tema ou a escala mudam (Painel aberto: ~2–3 ms → ~0,26 ms por segundo).
  - [x] Formas pela placa (Glove OS 0.15.98): retângulos arredondados, círculos e elipses, lisos ou
    com degradê linear ou radial, desenhados pela distância num programa próprio (o Dock ao passar
    o mouse: ~1,04 → ~0,28 ms por quadro). `ui/crates/ui/examples/shape_check.rs` compara GPU e
    CPU peça por peça.
  - [x] O que tinha ficado na CPU (Glove OS 0.15.99): cursores, blocos do Launchpad, miniatura da
    captura, painéis do bloqueio e da abertura Moderna e protetor de tela pela placa (protetor
    aurora: ~22,6 → ~0,7 ms de preparo por quadro). Ficam na CPU, fora do quadro, só o ajuste do
    papel de parede, os desfoques e as curvas livres do protetor "ondas".
  - [x] Desfoques e malhas pela placa (Glove OS 0.15.101): bloqueio, tela de login e fundo do
    Launchpad desfocados pela GPU (redução em etapas + gaussiano), o tecido da pasta como azulejo
    guardado pela placa, as faixas do protetor e do papel "ondas" como malhas com borda suavizada
    e os papéis desenhados por código gravados para a GPU (protetor "ondas": ~9,2 → ~0,8 ms por
    quadro; abrir o bloqueio: pior quadro ~18,5 → ~7 ms). Na CPU fica só abrir a imagem do papel
    e ajustá-la à tela, numa linha de execução própria.
  - [x] Pasta do Launchpad no modo de edição pela placa (Glove OS 0.15.102): clicar na pasta no
    modo de edição abre a pasta e continua editando; os apps dela balançam pela GPU e podem ser
    puxados para fora (antes a grade inteira era redesenhada na CPU a cada quadro; agora o
    preparo fica em ~0,15–0,2 ms).
  - [x] Launchpad todo pela placa (Glove OS 0.15.103): renomear pasta e busca sem resultado não
    desenham mais a grade na CPU (renomear: as camadas da faixa e o campo como peça própria, na
    frente do brilho — preparo ~0,3–0,4 ms; busca vazia: só a mensagem gravada para a GPU); a
    borda de baixo e o brilho da faixa, o bico, a linha clara e o campo de busca gravados para a
    GPU. Teste `launchpad_pieces_are_gpu`: nenhum pixel pintado na CPU em 3 escalas.
  - [ ] Bateria.

## Fase 28 — Editor de Texto que cresce: um "Writer" com vários tipos de documento (pedido de 01/12/2026)

O Editor de Texto passa a ser um processador de texto que cresce, como o Writer do LibreOffice.
Aberto sem arquivo, mostra uma grade para escolher o tipo do documento novo; cada tipo é um modo do
mesmo app.

- [x] 28.1 Tela de início: uma grade com Texto Rico, Markdown, OpenDocument e Word (os dois últimos
  marcados "Em breve") e Abrir Documento…. Uma aba nova e "Novo" (Ctrl+N) também começam por ela.
- [x] 28.2 Modo Markdown (`crates/editor/src/md.rs`): o código editado como texto, em letra
  monoespaçada, e a visualização montada no mesmo documento rico que o Editor desenha (títulos,
  negrito, itálico, riscado, código, listas com níveis, tarefas, citações, blocos de código, tabelas,
  links, imagens do computador, linha divisória). Arquivos .md abrem nele.
  - [x] Três arranjos: só o código, código à esquerda e visualização à direita, e só a visualização
    (na barra do modo, no menu Visualizar e em Ctrl+Alt+1/2/3).
  - [x] Botão direito no código (e o menu Inserir): os elementos do Markdown, em volta da seleção
    ou com um texto de exemplo já escolhido; Ctrl+B e Ctrl+I escrevem o Markdown.
  - [x] Exportar como PDF (pela visualização, com o exportador do Editor) e como HTML (uma página
    só, com estilo próprio, claro e escuro); Imprimir sai da visualização.
  - [x] Escrever direto na visualização, como no Notion (0.15.47): ela é editável (clicar nela dá
    o teclado a ela; no "só a visualização" ela é a área de edição) e o que se escreve volta ao
    código como Markdown na hora (`md::to_markdown`, ida e volta exatas nos testes). Atalhos ao
    digitar: "# " a "###### " viram título, "- " lista, "1. " lista numerada, "[] " tarefa, "> "
    citação, "``` " código; "**x**", "*x*", "~~x~~" e "`x`" viram o estilo ao fechar. O botão direito,
    o menu Inserir, Ctrl+B e Ctrl+I agem na visualização quando ela tem o teclado. O endereço dos
    links e o caminho das imagens ficam guardados no documento (`CharStyle.link`, `Image.src`).
  - [x] Visualização "ao vivo", como no Obsidian e no Typora (0.15.48, no lugar da conversão
    imediata da 0.15.47): a linha do cursor mostra o Markdown cru (para ver e editar as marcas); ao
    sair dela, vira o que o Markdown quer dizer (`md::live_preview`). Enter num item de lista começa
    o próximo com o marcador (o número seguinte, a caixa de tarefa); Enter num item vazio termina a
    lista. A linha crua vai ao código como foi escrita; o PDF sai do código.
  - [x] O zoom da barra de baixo vale também para a visualização.
  - [x] Tabelas com o texto cortado nas células (visualização e Texto Rico): cada faixa da tela
    procurava o primeiro parágrafo visível voltando um só; numa linha de tabela as células começam
    na mesma altura e só a última era desenhada na faixa de baixo. Agora volta à primeira célula da
    linha (`row_start`); e a faixa é redesenhada quando o número de linhas de um parágrafo muda.
  - [x] Formatação do Notion (0.15.49): sublinhado (`<u>`, Ctrl+U), marca-texto (`<mark>`),
    destaques (`> [!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`, `[!CAUTION]`, com fundo de
    cor), equações (`$x$` e `$$ … $$`), a linha divisória como linha de verdade (tela e PDF). Atalhos
    numa linha: `[ ]`/`[]`/`[x]` no começo viram tarefa, `" ` vira citação, `> [!NOTE] texto` vira
    destaque.
  - [ ] Do Notion ainda: blocos recolhíveis (toggle), cores de texto, colunas, menções e datas.
  - [ ] A visualização acompanhar a rolagem do código.
  - [x] Clicar na caixinha de uma tarefa para marcá-la (0.15.50); "[ ] texto" é só a caixinha, "- [ ] texto" é item com caixinha.
  - [ ] Imagens da internet na visualização (hoje mostram o nome entre colchetes).
  - [x] Tabelas (0.15.51): botões + ao passar o mouse (coluna à esquerda e à direita da coluna sob
    o mouse, acima do cabeçalho; linha nova embaixo); botão direito numa célula com inserir linha
    acima/abaixo, coluna à esquerda/direita, apagar linha e coluna.
- [x] 28.3 OpenDocument (.odt): abrir e salvar no Texto Rico (o pacote zip com content.xml e
  styles.xml), com estilos de parágrafo, listas, tabelas e imagens. Feito na mudança OpenSpec
  `office-documents` (0.15.55–0.15.56): `crates/editor/src/odt`. O que o Editor não edita volta
  intacto. Conformidade em `docs/office-formats/odt.md`.
- [x] 28.4 Word (.docx): abrir e salvar (document.xml e o resto do pacote OOXML), na mesma medida.
  Feito na mesma mudança (0.15.57): `crates/editor/src/docx`. Conformidade em
  `docs/office-formats/docx.md`.
- [x] 28.5 Exportar o Texto Rico como HTML e o Markdown como ODT/DOCX, quando os dois acima existirem.
  Feito na mesma mudança, com a conversão entre ODT e DOCX: Salvar Como avisa o que não vai
  para o outro formato. Resultados em `docs/office-formats/cross.md`. Como medir:
  `docs/office-formats/README.md`. Normas e o que se aprendeu: `docs/office-formats/REFERENCES.md`.

## Fase 29 — Os apps GTK e Qt com a cara do Glove (pedido de 02/12/2026; em andamento)

Hoje os apps de fora usam o padrão de cada biblioteca: GTK 3 e GTK 4 no Adwaita, Qt/KDE no Fusion,
e nenhum acompanha o claro/escuro do Glove. A decisão: um estilo próprio para cada visual do
Glove (Claro, Listras, Metal, Grafite, Moderno, Moderno Escuro), trocado na hora em que se
escolhe o tema nas Preferências.

**Primeira fase feita com o OpenSpec**: proposta, requisitos, desenho e tarefas em
`openspec/changes/native-app-theming/` (o `tasks.md` de lá é a lista de verdade; aqui fica o
resumo). Decisões do usuário: Qt pelo Kvantum com temas gerados (não um QStyle próprio em C++), e
a opção "Usar a aparência nos apps GTK e Qt" nas Preferências, ligada por padrão, que guarda a
configuração anterior e a devolve ao ser desligada.

- [x] 29.1 Portal: `org.freedesktop.appearance` (color-scheme, accent-color, contrast) no
  `glove-portal`, com SettingChanged só nas chaves que mudaram.
- [x] 29.2 Tema GTK 3 "Glove-<visual>" gerado pelo `glove-apptheme` (CSS sobre o Adwaita embutido
  e as imagens dos controles do glove-paint), aplicado pelo GSettings e pelo settings.ini.
- [x] 29.3 GTK 4 / libadwaita: bloco do Glove no gtk-4.0/gtk.css (cores) e claro/escuro pelo portal.
- [x] 29.4 Qt: temas do Kvantum gerados para os seis visuais; a sessão exporta
  QT_STYLE_OVERRIDE=kvantum só com a opção ligada e o plugin instalado (qt-style-kvantum vira
  dependência do glove-os).
- [x] 29.5 Apps KDE: seções `[Colors:*]` do kdeglobals com a paleta do visual.
- [ ] 29.6 Teste com GIMP, Inkscape, LibreOffice (VCL gtk3/qt), Kate, Dolphin, um app libadwaita
  (no computador do usuário, depois de publicado).


## Fase 30 — Glove System: o Glove assumindo partes do sistema (pedido de 12/12/2026; só a arquitetura)

O roteiro fica em `openspec/ROADMAP-GLOVE-OS.md` (changes `01` a `06` em `openspec/changes/`), e a referência
da arquitetura em `docs/ARCHITECTURE.md`. Uma etapa por vez, só quando pedida.

- [x] 30.0 Arquitetura e inventário (change `01-define-glove-system-architecture`): quem é o dono de cada função
  hoje, contratos do Glove, decisões D1–D8, políticas, riscos R1–R12 e ajustes propostos à ordem do roteiro.
- [ ] 30.1 Consolidação antes do init (proposta na §11 do documento; não aprovada): privilégio por polkit,
  um caminho só de login, logs no journald, sessão como unidades de usuário do systemd.
- [ ] 30.2–30.6 `glove-init`, `glove-boot`, `glove-device`, `glove-packages`, `glove-coreutils` — não iniciados.
- Em espera (12/12/2026): os pacotes Glove e as fases seguintes ficam para depois de resolvidos os
  problemas de desempenho e os defeitos que ainda existem.

## Fase 31 — Lembretes na mesa (pedido de 12/12/2026; feito na 0.15.104)

Antes de voltar ao Glove System: os defeitos e o desempenho. O primeiro é o app Lembretes
(change `notes-on-desktop`, spec `notes`).

- [x] 31.1 Camada da mesa: a nota fica sempre embaixo das janelas comuns, mesmo clicada (`sink_notes`,
  conferido a cada quadro); fora do Exposé e das mesas virtuais.
- [x] 31.2 Lugar: gravado ao soltar o arrasto (`notes/places`) e reaberto no mesmo ponto; no início da
  sessão voltam só as notas que estavam na mesa (`glove-notes restore`).
- [x] 31.3 Texto rico: cada nota é um `.rtf` (negrito, itálico, sublinhado, tachado, tamanho, cor, lista),
  com o motor do Glove Writer; notas `.txt` antigas são convertidas; importar e exportar.
- [x] 31.4 Cor do papel (seis cores e "outra cor") e cor do texto.
- [x] 31.5 Visual novo: folha lisa de cantos arredondados com sombra, botões só com o mouse em cima,
  recolher mostrando a primeira linha; cabeçalho desenhado pela GPU (teste: 0 pixels na CPU).
- Medido na sessão oculta, nos 4 temas: posição igual depois de reiniciar (0 px); preparo ao digitar
  0,16–0,21 ms.
- [x] 31.6 Links com cara de link (0.15.105): endereço escrito ou texto com link em azul sublinhado, mão ao
  passar o mouse, clique simples abre (no Glove Writer continua Ctrl+clique, com o visual do documento).

## Fase 32 — Defeitos críticos de tela

- [x] 32.1 Monitor apagando e voltando (0.15.106, 13/12/2026). Causa medida na sessão com o defeito, lendo
  o estado da placa: todo quadro parcial levava na lista de áreas alteradas (`FB_DAMAGE_CLIPS`) um
  retângulo de altura zero — a barra de título da miniatura viva de uma janela minimizada no Dock,
  encolhida a menos de 1 pixel (77×0) —, o kernel recusava o quadro (`EINVAL`) e, depois de 24 recusas, o
  Glove religava a tela do zero a cada 5 s. Correção em duas camadas: peça sem largura ou sem altura não
  entra no quadro (`drop_empty`), e depois de 2 recusas os quadros saem inteiros por 10 s
  (`whole_frames`), sem religar a tela por causa de um quadro só mal descrito.

## Fase 33 — Visualizador: PDF para estudar (OpenSpec `viewer-pdf-study`)

Meta: abrir um PDF de estudo e fazer nele o que se faz num livro de papel — marcar, comentar, consultar.

- [x] 33.1 Motor e zoom (0.15.107, 13/12/2026). O PDF é desenhado pela biblioteca poppler-glib dentro do
  app (carregada na hora; sem ela vale o caminho antigo do `pdftoppm`), numa linha de execução própria,
  em ladrilhos de 512 px que a GPU guarda. Rolagem contínua de todas as páginas; o zoom estica na hora
  o que já está na tela e redesenha nítido quando para (80 ms), com o ponto sob o ponteiro fixo, até
  3200 %. Medido na sessão oculta (PDF de 31 páginas): nítido 23–58 ms depois de parar (antes: 331–2254 ms
  por página e teto de 300 dpi); preparo do quadro 0,18–0,32 ms (pior 1,0 ms) rolando e dando zoom.
  No kit, `draw_sprite` anotado pelo id (antes lia todos os pixels de cada ladrilho a cada quadro: 3–7 ms).
- [x] 33.2 Texto (0.15.108, 13/12/2026): selecionar arrastando (duplo clique = palavra, triplo = linha),
  copiar, buscar no livro inteiro com os achados marcados (Enter/Ctrl+G próximo), sumário do PDF na barra
  lateral, links internos e externos.
- [x] 33.3 Marcações (0.15.108): barra na seleção com seis cores e outra cor, sublinhar, riscar, comentar e
  copiar; modo marca-texto (Ctrl+M); clicar numa marcação troca a cor, edita o comentário ou apaga; nota
  solta em qualquer ponto da página; balão nas marcações com comentário e o texto ao passar o mouse; tudo
  gravado sozinho no próprio PDF (padrão PDF, abre em qualquer leitor) 1,2 s depois da mudança, por
  arquivo temporário + troca, com os bytes do original intactos; se o arquivo mudou por fora, vai para uma
  cópia ao lado; Salvar uma Cópia. Sessão oculta: marcar, comentar, nota, sublinhar e reabrir conferidos;
  preparo do quadro 0,36–0,60 ms com marcações e busca na tela; nítido 60 ms depois do zoom parar.
- [x] 33.4 Caderno, marcadores e lugar (0.15.109, 13/12/2026): caderno na barra lateral com todas as
  marcações, comentários e marcadores do livro (filtro por tipo e por cor, clique leva ao lugar),
  exportado em Markdown ou texto; marcador de página (Ctrl+D) com a fita no canto; o livro reabre na
  página, no ponto, no zoom e na cor em que parou; progresso na barra de baixo. Um arquivo por livro em
  `~/.local/share/glove/viewer/books/`.
- [x] 33.5 Consulta e cor da página (0.15.109): cartão ao lado da seleção com os dicionários instalados
  (acha a palavra pela forma simples: "studies" → "study"), tradução pelo MyMemory só depois de o usuário
  permitir (nada sai antes), Wikipédia no navegador; vocabulário do livro; página branca, sépia ou noite.
  Dicionários inglês↔português na ISO e nas recomendações do pacote.
- [x] 33.6 Janela inteira pela GPU (0.15.109): no kit, segmentos de controle como retângulos de cantos
  arredondados (`rect_in_rrect`), campos e áreas de texto desenhados direto com recorte (sem superfície
  de rascunho na CPU) e desenhos livres pequenos (ícones, lupa, setas, sombras) pintados uma vez e
  guardados pela GPU (`Canvas::gpu_small`); teste `the_reader_is_drawn_by_the_gpu`: 0 pixels na CPU em 5
  aparências e 3 escalas. Vale para todos os apps que usam esses controles.
- [x] 33.7 Marcação na hora (0.15.110, 13/12/2026; queixa do usuário: a primeira marca saía lenta e
  pesada). Causa: a cor só aparecia depois de o motor gravar a anotação e redesenhar **todos** os ladrilhos
  da página (dezenas numa tela 4K, numa linha de execução só). Agora a janela desenha a marca no mesmo
  quadro (`FreshMark`) e só os ladrilhos tocados pela marca são refeitos (`changed_since`). Medido na
  sessão oculta em escala 2, PDF de 620 páginas: anotação no motor 0,3–0,6 ms, página com a marca 29 ms
  depois (antes 76–78 ms em escala 1 com a página inteira), gravação 28–30 ms fora do quadro.
  Em aberto: o desenho dos ladrilhos usa uma linha de execução só; várias em paralelo deixariam o zoom
  em 4K mais rápido.
- [x] 33.8 Deixar claro que as marcações se salvam sozinhas (0.15.111, 13/12/2026; o usuário marcou,
  fechou e estranhou não haver pergunta para salvar). A faixa de estado diz "salvando as marcações…" e
  depois "marcações salvas no arquivo"; Arquivo ▸ Salvar (Ctrl+S) grava na hora. Conferido: marcar e
  fechar em seguida deixa a marca no arquivo, com os bytes do original intactos.

## Fase 34 — Aviso das teclas de trava (pedido de 14/12/2026; feito na 0.15.112)

- [x] 34.1 Caps Lock, Num Lock e Scroll Lock avisam na tela ao ligar e desligar: vidro preto translúcido,
  sinal e texto brancos, cantos de 10 px (o raio das janelas do visual moderno); entra em 160 ms, fica
  1,4 s e sai em 320 ms, com a imagem pintada uma vez (0,1–0,4 ms) e a transparência feita pela GPU.
  Vale na mesa, na tela bloqueada e na tela de login; fica abaixo do centro para não cobrir a senha.
  Opção em Preferências ▸ Teclado (ligada de fábrica). O Scroll Lock é guardado pelo compositor (os
  layouts não o alternam). As luzes dos teclados passam a seguir as teclas (`led_update`; antes ninguém
  as acendia) — **sem conferência em hardware**: a sessão oculta não tem teclado de verdade.
- [x] 34.2 O aviso da tela de login tem a sua própria opção (0.15.113): Preferências ▸ Telas do Sistema,
  gravada em `/etc/glove/login/config.toml` com a senha de administrador
  (`glove-prefs --login-lock-notice on|off`); o da mesa fica em Teclado, por usuário. Os dois vêm ligados.
  **Sem conferência**: a gravação com a senha (a sessão oculta nunca digita senha).
- [x] 34.3 A troca de layout do teclado avisa do mesmo jeito (0.15.114): a lista dos layouts do Menu de
  Entrada no mesmo vidro, com o escolhido aceso; vale para o atalho (Super+Alt+Espaço) e para o menu da
  barra; segue a mesma opção de Teclado. Pintura 0,1–0,3 ms, uma vez.
- [x] 34.4 Caps Lock ligado fica à vista (0.15.125): o sinal ⇪ entra na barra de menus enquanto a tecla
  está ligada (também na tela de login, onde se digita a senha) e sai ao desligar; o clique diz "Caps
  Lock Ligado". Segue a mesma opção de Teclado. Conferido nos temas claro e moderno escuro.
- [x] 34.4 Num Lock ligado ao iniciar a sessão (0.15.115): opção em Preferências ▸ Teclado e no passo
  Teclado da tela de boas-vindas (`keyboard.num_lock`, desligada de fábrica); marcar ou desmarcar vale na
  hora; trocar de layout não desliga mais o Num Lock (o layout novo zerava as travas). Só a sessão: a
  tela de login não segue essa opção.

## Fase 35 — Leque do Dock mais suave (pedido de 14/12/2026; feito na 0.15.117)

- [x] 35.1 A curva do leque ficou leve (`FAN_BEND` 1,25 → 0,45: o 12º item vai 65 pt para o lado, antes
  180) e cada item acompanha a curva no seu ponto (inclinação de 0° a uns 11°, antes até 69°); cabem mais
  itens na altura (a folga dos nomes em pé caiu de 230 para 64 pt). Etiqueta do nome branca com texto
  preto; preta com texto branco só no moderno escuro; azul sob o mouse. Preparo do quadro pelo caminho
  da GPU 0,10–0,14 ms nas escalas 1, 1,25 e 2 (`GLOVE_FAN_BENCH`).

## Fase 36 — "Abrir com" respeita o app escolhido (defeito relatado em 14/12/2026; feito na 0.15.118)

- [x] 36.1 O registro dos apps do Glove gravava `Exec="/usr/bin/glove-edit" %f`; o `xdg-mime` e o
  `xdg-open` leem a primeira palavra com as aspas, acham que o app não está instalado e pulam a escolha
  do usuário (caía no Zed, pelo `mimeinfo.cache`). O `Exec` sai sem aspas quando o caminho permite, e o
  Arquivos (duplo clique e Obter Informações) lê o app padrão direto das listas (`default_app`), sem
  perguntar ao `xdg-mime`; app desinstalado na lista não conta.

## Fase 37 — Caixa de seleção quebra a linha (defeito relatado em 14/12/2026; feito na 0.15.119)

- [x] 37.1 O componente do glove-ui (`checkbox` e `radio`) desenhava o texto numa linha só, e um texto
  longo passava da borda da caixa (Preferências ▸ Teclado). Numa coluna, o texto maior que a área quebra
  em linhas (`toggle_label`), e a área de clique cobre todas; numa fileira horizontal segue numa linha.

## Fase 38 — Busca Rápida como lançador (pedido de 14/12/2026; OpenSpec `quick-search-launcher`)

Referência de produto: Tinycast (macOS). Código próprio; quatro etapas, cada uma numa versão.

- [x] 38.1 Etapa 1 (0.15.120): ações por resultado (Enter, Ctrl+Enter, Ctrl+K com lista filtrável) e
  faixa de ações no rodapé do painel; calculadora e conversões de unidades na linha de busca (corpus
  de 156 textos); ações do sistema pelo nome (as quatro destrutivas só pela janela que pergunta);
  arquivos por todas as palavras em qualquer ordem, tela "Buscar Arquivos" com recentes e filtro por
  tipo (Ctrl+P), Olhada Rápida (Ctrl+Y, `glove-files --show ARQ --quicklook`); atalhos web, comandos
  próprios, apelidos e favoritos (Preferências ▸ Busca Rápida em abas). Medido com 30.000 arquivos:
  resultados 3,6 ms de mediana (pior 5,6 ms); quadro do painel 0,40 ms de mediana.
- [x] 38.2 (0.15.124) A primeira pintura com ícones de apps instalados levava 14–31 ms (carga do
  ícone no quadro). Uma pintura com limite de tempo (`glove_paint::budget`) não espera mais o disco:
  o ícone desconhecido é procurado e desenhado numa linha de execução à parte (`glove-icons`) e entra
  numa pintura seguinte. Painel com nomes de apps nunca vistos: abaixo de 1 ms; pior caso da bateria
  (18 linhas de arquivos, primeira vez) 10,9 ms, mediana 0,33 ms.
- [x] 38.3 Etapa 2 (0.15.121): histórico da área de transferência no painel (Shift+Super+V, ou Tab na
  Busca) — busca por palavras, filtro por tipo (Ctrl+P), colar, copiar, colar como texto puro, fixar
  (Ctrl+1…0), apagar e apagar tudo; colar em sequência (atalho opcional; série = cópias feitas com até
  5 min entre uma e outra); guarda entre sessões com prazo (pasta 0700, arquivos 0600), apps excluídos
  e senhas fora. Com 1.000 cópias: busca 0,2 ms; painel 0,5–0,8 ms de mediana nos quatro temas (o
  moderno levava 15 ms: a sombra era misturada na CPU a cada tecla; agora fica na GPU).
- [x] 38.4 Etapa 3 (0.15.122): arrumar a janela em uso — 23 comandos (metades, quartos, terços, dois
  terços, maximizar, quase maximizar, centralizar, altura, largura, maior, menor, monitor
  próximo/anterior, restaurar) na Busca Rápida e em Teclado ▸ Atalhos; de fábrica só Super+← (metade
  esquerda), Super+→ (metade direita) e Super+↓ (restaurar); folga 0–64 pt e alternância ½ → ⅓ → ⅔ em
  Busca Rápida ▸ Janelas. Geometria em função pura com 7 testes (um e dois monitores). A troca é
  direta, como o zoom da janela (não existe animação de tamanho de janela para reaproveitar); pior
  quadro 5,6 ms.
- [x] 38.6 (0.15.124) A janela desliza até o tamanho/lugar novo em 180 ms (zoom pelo botão verde,
  pelo menu e por atalho, e os 23 comandos de arrumar; Wayland e X11): `geoanim.rs` guarda de onde e
  para onde, e o que a janela já desenhou, a barra de título e a sombra são esticados pela GPU na
  moldura do momento (nenhuma pintura nova). "Reduzir efeitos" troca direto. Pior quadro nos cinco
  temas: 3,7 ms. Conferido depois (0.15.125): com "Reduzir efeitos" a troca é direta (5 quadros
  contra 22 em três comandos) e a janela vai e volta entre dois monitores por atalho, no mesmo lugar.
- [x] 38.5 Etapa 4 (0.15.123): "Emoji e Símbolos" (Ctrl+Super+Espaço ou pela Busca) — grade com os
  emoji coloridos da fonte do sistema (glove-paint passou a desenhar glifos coloridos, com bandeiras,
  tons de pele e sequências como uma figura só), busca por nome em português e inglês (1.978
  entradas, tabela gerada por `tools/emoji-table.py`), mais usados primeiro, tons de pele em Ctrl+K,
  Enter cola e Ctrl+Enter copia; sem fonte de emoji, só os símbolos e um aviso. Trechos de texto em
  `~/.config/glove/snippets.toml` com `{data}`, `{hora}` e `{area}`: "Buscar Trechos", "Criar Trecho"
  (do texto copiado) e edição em Preferências ▸ Busca Rápida ▸ Trechos. Busca 0,4 ms de mediana;
  painel 0,2 ms parado e 3,4 ms enquanto carrega figuras novas (limite de 3 ms por quadro), pior 10 ms.
- [x] 38.7 (0.15.124) Emoji coloridos no texto dos apps do Glove: `Fonts::draw/measure/index_at/
  ellipsize` cortam o texto em trechos de fonte e emoji (figura da fonte de emoji, guardada na GPU);
  texto sem emoji segue pelo caminho de antes. O cursor, o Backspace e o Delete tratam o emoji
  inteiro (bandeira, tom de pele, família) como um passo só, nos campos do glove-ui e no Glove
  Writer. Conferido no Writer e nas Preferências, nos cinco temas.

## Fase 39 — Ajuda que cobre tudo (pedido de 14/12/2026; feito na 0.15.126)

- [x] 39.1 Páginas em arquivos (`crates/help/pages/<idioma>/<seção>/*.md`), embutidas ao compilar; seis seções (Começar; Mesa, janelas e Dock; Busca Rápida; Sistema; Aplicativos; Preferências), 102 páginas em português e em inglês.
- [x] 39.2 Uma página por app (`app-<crate>.md`) e por painel das Preferências (`pane-<id>.md`), conferidas pelos testes do glove-help; toda página em pt tem a sua em en.
- [x] 39.3 "Todos os atalhos" lista cada atalho com a tecla que vale agora (lida da configuração), inclusive os mudados.
- [x] 39.4 Lista de tópicos por assunto: `list_grouped` no glove-ui (títulos de grupo que não se escolhem).
- Regra: cada novidade atualiza a sua página (pt e en) na mesma versão.
- [x] 39.5 (0.15.127) Revisão das traduções que as páginas revelaram: "Voltar" (Back), "Reverter" na troca de resolução, "Limpar" (Clear) em Caracteres e no Visualizador, "Monitor" (Display) em Acessibilidade, "espaço" (Space) nas teclas; o aviso do Correio aponta Arquivo ▸ Contas…; o assistente ganha nome e ícone no Dock; textos da Ajuda antiga tirados do catálogo.

## Fase 40 — Drivers, codecs e ferramentas (pedido de 14/12/2026; feito na 0.15.126, OpenSpec `system-extras-setup`)

- [x] 40.1 Etapas "Drivers e codecs" e "Desenvolvimento" no assistente de primeiro uso, antes de "Tudo pronto".
- [x] 40.2 Repositórios de terceiros (contrib/non-free/non-free-firmware; universe/restricted/multiverse), com cópia `.glove-bak`, só nas linhas oficiais, sem repetir.
- [x] 40.3 Drivers e firmwares pelo hardware achado (NVIDIA, AMD, Wi-Fi Intel/Realtek/Atheros/Broadcom, microcódigo), codecs.
- [x] 40.4 Ferramentas de compilação, Git e SSH; Python, Node.js, PHP, Java, Go e Ruby; suíte do Glove e do Rust (rustup na conta da pessoa).
- [x] 40.5 Uma senha só, andamento por parte, "Tentar de Novo"; `glove-welcome --extras` e o botão em Preferências ▸ Atualização de Software.
- [ ] 40.6 Instalação real conferida pelo usuário no computador dele (a sessão de testes não tem senha de administrador).

## Fase 41 — Relatos do Xeon com GTX 1080 (15/12/2026; feito na 0.15.128)

- [x] 41.1 Gravação de tela leve: o compositor redesenha para a gravação só o que mudou (rastreador de dano guardado, idade 1) e não faz nada com a tela parada; a placa converte o quadro para NV12 (shader `nv12.rs`, 1,5 byte por pixel na leitura em vez de 4) e a leitura é pedida num quadro e lida no seguinte (PBO, sem travar o quadro); o ffmpeg recebe NV12 sem converter, roda com nice 10 e o x264 usa `superfast` + `zerolatency`. Medido na sessão oculta: CPU do ffmpeg de 418 para 241 ticks em 10 s (1280×800); só o encoder em 1080p, de 11,5 para 5,3 s de CPU para 5 s de vídeo.
- [x] 41.2 A opção NVIDIA de Drivers, Codecs e Ferramentas traz `libnvidia-encode1` (a gravação pela placa, NVENC). Com o nouveau, a GTX 1080 fica sem reclocking e sem NVENC.
- [x] 41.3 O tema escolhido no instalador vale também para a tela de login (o instalador escreve `/etc/glove/login/config.toml`) e para a abertura, como nas Preferências; as Preferências criam o arquivo do login se ele não existir.
- [x] 41.4 Moderno Claro e Moderno Escuro trazem o efeito Lâmpada Mágica ao minimizar; voltar a um visual clássico traz a Escala (`Config::set_appearance`, no instalador, nas Preferências, no assistente e no compositor).
- [x] 41.5 Firefox como navegador padrão na ISO e no pacote glove-os (firefox-esr, com a Jangada junto); `/etc/xdg/glove-mimeapps.list` põe o Firefox para os links.
- [x] 41.6 Firefox e apps GTK com fechar, minimizar e maximizar: override do GSettings só na sessão Glove (`90_glove.gschema.override`) e o portal do Glove responde `button-layout`.
- [x] 41.7 Ampliação do Dock sem tremer (0.15.129): os vizinhos abrem espaço como antes, mas o Dock estica de forma contínua em volta do mouse (um ganho total que não depende de onde o mouse está): os ícones longe dele ficam parados e o ponto sob o mouse não se mexe. Antes, a soma dos tamanhos mudava entre um ícone e outro e o Dock inteiro balançava. (Na 0.15.128 os ícones cresciam no lugar, por cima dos vizinhos: não agradou.)
- [ ] 41.8 Conferir no Xeon: gravação com o nouveau e depois com o driver da NVIDIA (o compositor no driver proprietário ainda não foi testado).
- [x] 41.9 (0.15.130) Restos da transição no Arquivos maximizado: cada quadro roda o app numa passada que anota e noutra que pinta, e a transição lia o relógio nas duas; terminando entre elas, o pintado não batia com o anotado e pedaços do movimento ficavam na tela. Agora o quadro tem um relógio só (`FrameClock` no glove-ui), usado por todas as `Transition`.
- [x] 41.10 (0.15.131) Barras de rolagem: no Moderno, o fundo arredondado das listas era pintado por cima da barra (nenhuma lista do Moderno mostrava a barra); a página da Ajuda ganha barra e o mesmo quadro da lista de tópicos (`Ui::sunken` / `sunken_edge` no glove-ui).
- [x] 41.11 (0.15.132) NVIDIA no Debian: tela preta com "Error loading resource handles" (EOPNOTSUPP) porque o nvidia-drm subia sem modeset. O assistente passa a instalar `libnvidia-egl-gbm1` e `libnvidia-egl-wayland1`, grava `/etc/modprobe.d/glove-nvidia.conf` (modeset=1 fbdev=1) e roda `update-initramfs -u`; o pacote glove-os traz o mesmo arquivo e refaz o initramfs quando o módulo existe; o compositor explica o problema e os comandos quando o modeset está desligado.
- [x] 41.12 (0.15.133) NVIDIA no Debian, segunda parte: com o modeset ligado o Glove subia desenhando pelo processador (llvmpipe) e a tela de login caía — faltava `libnvidia-allocator1` (o `nvidia-drm_gbm.so`, só "recomendado" pelo Debian, e a ISO instala sem recomendados). O assistente instala ela, `libegl-nvidia0` e `libgles-nvidia2`; as opções do modeset valem também para `nvidia-current-drm` (nome do módulo no Debian); o compositor avisa quando falta o GBM da NVIDIA.
- [x] 41.13 (0.15.134) NVIDIA no Debian, terceira parte: o painel NVIDIA Settings não vinha (o Debian só recomenda, e o sistema instala sem recomendados). O assistente nomeia cada peça recomendada: nvidia-settings, nvidia-smi, nvidia-persistenced, libnvidia-cfg1, nvidia-vulkan-icd, libglx-nvidia0, libgles-nvidia1; quem já tinha o driver vê a opção de novo para completar.
- [x] 41.14 (0.15.135) Launchpad: no modo de edição, os apps de uma pasta aberta não balançavam em telas grandes (o 4K com escala 1,5): o ladrilho só girava se coubesse na faixa contando a margem (10% do ladrilho, 33 pontos em 2560×1440), maior que a folga de 12 pontos embaixo da faixa — a linha de baixo (numa pasta de uma linha, todos) ficava parada. Agora conta só o ladrilho (`fits_band`); conferido na sessão oculta em 2560×1440 com 21 apps.
- [x] 41.15 (0.15.136) NVIDIA: rasgos rápidos na imagem (gravando, com o OBS aberto). O driver da NVIDIA não põe cerca (implicit sync) nos buffers dos apps, e o nvidia-drm 550 não tem syncobj (explicit sync); mostrados direto num plano, um buffer ainda sendo desenhado aparece rasgado. Com o driver nvidia, os buffers dos apps são sempre compostos (só o ponteiro fica no plano dele) — `scanout_for`. Falta a confirmação do usuário no Xeon.
- [x] 41.16 (0.15.137, glove-ui 0.2.158) NVIDIA: maximizar o Arquivos fazia a animação e o app fechava. Com o driver da NVIDIA (egl-wayland), o primeiro buffer depois de `wl_egl_window_resize` ainda vem com o tamanho velho; o `wp_viewport` dos blocos de rolagem já pedia a largura nova (3549 de 999 px) e o compositor encerrava o app por erro de protocolo. Na NVIDIA (fabricante do EGL), o bloco que muda de tamanho ganha superfície nova e a janela ganha uma janela EGL nova; depois de um tamanho novo a janela pinta tudo (a NVIDIA mantinha a idade dos buffers velhos e só a faixa nova saía pintada, o resto transparente). Perdida a conexão com o compositor, o app sai na hora — antes travava no driver da NVIDIA ao soltar as janelas e uma thread dele escrevia o erro sem parar no session.log (3 GB em minutos). Conferido na GTX 1080 (driver 550) com 7 ciclos de maximizar e restaurar sem erro; falta a confirmação do desenho pelo usuário.
- [x] 41.17 (0.15.138) Registro da sessão com limite: o `session.log` chegou a 8 GB em meia hora (um app preso escrevendo a mesma linha) e esvaziar o arquivo não adiantava (o compositor escrevia sem `O_APPEND`). O `glove-session` manda a saída do compositor e dos apps por um FIFO para `glove --log` (`registro.rs`), processo à parte que sobrevive a uma queda do compositor: linhas iguais seguidas viram uma linha e a contagem (a cada segundo, se a repetição continua); os primeiros 16 MB ficam inteiros e depois só as últimas linhas (~2 MB), regravadas a cada segundo depois de uma nota com quantas ficaram de fora. Sem `mkfifo`, o jeito antigo.
- [x] 41.18 (0.15.138) Drivers, Codecs e Ferramentas: a lista de opções (com NVIDIA, firmwares e codecs) passava da janela e ficava por cima dos pontinhos e do botão Continuar. As opções (e as Linguagens, em Desenvolvimento) ficam num `scroll_view` do glove-ui, do título até acima dos pontinhos.
- [x] 41.19 (0.15.139, glove-ui 0.2.159) Revisão da NVIDIA, primeira parte. Suspender: o driver descartava a memória da placa (`PreserveVideoMemoryAllocations=0`, sem os serviços nvidia-suspend/resume/hibernate, que o Debian só recomenda) e as janelas voltavam pretas ou quebradas. O assistente instala `nvidia-suspend-common`, escreve `/etc/modprobe.d/glove-nvidia-suspend.conf` (`NVreg_PreserveVideoMemoryAllocations=1 NVreg_TemporaryFilePath=/var/tmp`, num arquivo à parte: com a opção e sem os serviços, o driver 550 falha ao suspender) e liga os serviços. Vídeos: o mpv decodifica pela placa (NVDEC) só com `libnvcuvid1`, que entra na lista. glove-ui: a origem do viewport dos blocos fica sempre dentro do buffer mostrado (o bloco esticado de um zoom usava o buffer de antes). Ajuda: "Janelas pretas ou quebradas depois de suspender" e "Imagens pretas na Jangada". Jangada 2.3.5 (repositório próprio): com a NVIDIA, as imagens das páginas saíam pretas (o Skia pela placa); a página é pintada pelo processador (`WEBKIT_SKIA_ENABLE_CPU_RENDERING=1`), conferido na GTX 1080 com quatro variantes.
- [x] 41.20 (0.15.140, glove-ui 0.2.160) NVIDIA, rasgos rápidos na tela. Duas causas. O compositor: com o driver da NVIDIA antes do 560.35.3, o smithay deixa o `IN_FENCE_FD` de fora (o commit falha com ele) e a documentação do `DrmCompositor::queue_frame` diz que, com `needs_sync()`, quem chama espera; o Glove não esperava, e a tela recebia o quadro ainda sendo desenhado. Agora espera o `sync` do quadro antes de `queue_frame`, como o `DrmOutput` do próprio smithay (com cerca, Intel e AMD, não espera nada). Os apps do glove-ui: o driver 550 manda o buffer ao compositor sem cerca; com o EGL da NVIDIA, o quadro termina (`glFinish`) antes da troca. Tela de login: as Preferências só gravavam o tema com a pasta `/etc/glove/login` já existindo (este sistema não tinha), e o login ficava no Clássico; a pasta é criada, e um login do Glove (greetd com `--greeter`) conta como algo a mudar. Drivers, Codecs e Ferramentas: as opções e a instalação ficam na caixa em relevo das Preferências (`Ui::group_box`, novo no glove-ui: a caixa do `tab_box` sem as abas). Testes: 752 do Glove e 136 do glove-ui, sem falhas.
- [x] 41.21 (0.15.141) Jangada 2.3.5 no repositório e na ISO (`jangada_version`): com o driver da NVIDIA as imagens das páginas saíam como quadrados pretos (a pintura das imagens pela GPU do WPE WebKit 2.54 com o Skia); a 2.3.5 pinta pela CPU nesse caso (`WEBKIT_SKIA_ENABLE_CPU_RENDERING=1`), como já vinha na Ajuda. A atualização do sistema a oferece aos que têm a 2.3.4.
- [x] 41.22 (0.15.142, glove-ui 0.2.161) O glifo da barra lateral (botão Miniaturas do Visualizador) tinha 1,5 vez a altura pedida e passava do botão: agora é uma janela deitada com a coluna de miniaturas; teste `the_sidebar_glyph_fits_its_square`; conferido nos cinco temas.
- [x] 41.23 (0.15.143, glove-ui 0.2.162) Janelas a 4K fluidas com a GPU: no Arquivos maximizado (3840×2094 px), trocar entre Ícones e Lista engasgava (quadros de 40 a 130 ms). Não era o driver da NVIDIA, era a CPU do app, medida quadro a quadro: (1) cada região de um canvas em modo GPU copiava a superfície da CPU inteira, que ali está sempre limpa (32 MB duas vezes por região a 4K, uns 22 ms por quadro); agora não copia; (2) `Ui::clipped` (a visão em Ícones) pintava a área toda na CPU e a mandava como imagem a cada quadro (7 milhões de pixels); agora a lista do rascunho entra na da janela, deslocada e recortada (`Canvas::embed_gpu`, `gpu::moved`); (3) pedaços pintados na CPU longe um do outro (as linhas da borda dos painéis, a barra de estado, o metal da barra) viravam uma só imagem do tamanho da janela; agora cada um vai sozinho. Com o driver da NVIDIA, os blocos de rolagem guardam folga no buffer (`gpu::tile_buffer`): mudar de tamanho numa animação não cria uma janela EGL nova a cada quadro. Medido no Arquivos maximizado: 55 a 63 quadros por segundo na troca de visão. Drivers, Codecs e Ferramentas: a barra de rolagem fica na borda da janela e a caixa em relevo cresce com as opções (a página inteira rola), como no Teclado das Preferências. Testes: 754 do Glove e 139 do glove-ui, sem falhas.
- [x] 41.24 (0.15.144, glove-ui 0.2.163) Nada pintado na CPU numa janela da GPU (regra: tudo o que o Glove desenha vai para a GPU pelo glove-ui; a interface não pode travar com a CPU a 100%). Bateria nova `tools/cpu-audit/audit.sh`: cada app roda com `GLOVE_CPU_AUDIT` (glove-ui) e desenha fora da tela, do tamanho de uma janela maximizada numa tela 4K a 1,5, um roteiro fixo de quadros (parado, o ponteiro por uma grade de pontos, a roda, parado de novo), como a GPU pinta; o relatório dá o tempo de cada quadro, os pixels ainda pintados na CPU e o ponto do código que os pintou. Antes: Fotos 286 mil pixels por quadro (as miniaturas), Relógio 178 mil (o mostrador), Sobre 120 mil, Monitor 42 mil (o degradê da caixa em relevo), Buscar 35 mil (o anel de foco do campo de busca), Boas-vindas 29 mil (o logo), Arquivos 8 mil (os ícones da barra lateral); pior quadro de 100 a 155 ms. Agora: zero pixels da CPU por quadro nos 30 apps auditados, pior quadro de 0,3 a 39 ms (o primeiro, carregando as figuras). Como: imagens dadas em pixels (`draw_pixmap_t`, `draw_canvas`) viram texturas que a GPU guarda pelo conteúdo (mandadas uma vez; movidas, escaladas e esmaecidas lá: `GCmd::Sprite` com alfa); um retângulo arredondado ou oval recortado por outro (`fill_clipped`) é desenhado pela GPU com as duas coberturas multiplicadas (`ShapeCmd::within`), conferido contra a CPU (`examples/shape_check`, peça `clipped`). O Arquivos guarda os desenhos dos ícones e nomes entre as trocas de Ícones e Lista (até 96 MB; teste `the_pictures_stay_for_the_next_switch`). Fica: o custo de montar o texto de janelas grandes cheias de linhas (Registros, uns 11 ms por quadro a 4K).
- [x] 41.25 (0.15.145, glove-ui 0.2.164) Menos CPU por quadro, no compositor, no painel e nos apps (regra: tudo o que a GPU faz melhor vai para ela). Auditoria do compositor e do painel na placa de verdade: `tools/gpu-audit/audit.sh` com `GLOVE_AUDIT_NESTED=1` roda um Glove aninhado na sessão atual (winit, `GLOVE_WINIT_SIZE`), e cada cenário diz o que foi pintado na CPU e onde (`PROFCPU`). Achou e passou para a GPU: as sombras das janelas (calculadas pixel a pixel na CPU a cada tamanho, em todo quadro de um redimensionamento; agora a GPU faz a mesma queda, `Canvas::shadow_gpu`), o metal escovado e o brilho das barras de título, as listras dos menus. Nos apps: um recorte num canvas da GPU criava e zerava uma superfície do tamanho dele (dezenas de MB por recorte a 4K: o Editor de Texto caiu de uns 5 ms para menos de 0,1 ms por quadro); as linhas de texto montadas ficam guardadas; os rascunhos e blocos já limpos não são limpos de novo. NVIDIA: os blocos de um quadro são desenhados, a GPU é esperada uma vez e todos são mandados (uma espera por bloco custava dezenas de ms), e os blocos que saem de vista ficam de reserva com a superfície e a janela EGL para os próximos (pular para o fim de um documento: 32 ms para 4 ms; digitar no Editor: quadro médio de 16,5 para 4,9 ms, pior de 34,6 para 6,7 ms). A auditoria dos apps (`tools/cpu-audit`) faz agora as duas passadas da janela (anotar e pintar) e tem uma parte de digitação. Fica: o cálculo do texto do próprio Editor ao digitar (uns 3 ms num documento de 36 mil palavras) e figuras pequenas pintadas uma vez na CPU e guardadas (setas, ponteiros do relógio).
- [x] 41.26 (0.15.146, glove-ui 0.2.165) Fechar uma janela como no Mac, e o Editor de Texto leve em documentos enormes. Ao fechar (pelo botão, pelo menu, pelo app ou ao esconder), a janela encolhe um pouco para o centro e some num esmaecer de 200 ms (`closeanim.rs`): a placa anima as últimas texturas que já tinha da janela (o compositor guarda a cada quadro só as referências, sem cópia, porque alguns apps destroem a superfície antes da janela), com a barra, a sombra e os cantos arredondados; "Reduzir efeitos" a desliga. `GLOVE_ANIM_SLOW=N` deixa todas as animações N vezes mais lentas (para ver quadro a quadro) e o comando de teste `close` fecha a janela ativa. Editor com 36 mil, 360 mil e 3,6 milhões de palavras (o custo crescia com o tamanho do documento, não era CPU contra GPU): a barra de status contava todas as palavras e itens guardados a cada tecla (agora só os parágrafos que mudaram), o fim da diagramação de um documento grande refazia toda a preparação e duas colocações a cada quadro (agora só o próximo pedaço, uma vez por quadro, e recoloca quando mexe perto da tela ou a cada 250 ms), a volta do texto em imagens flutuantes percorria tudo mesmo sem elas, a colocação reaproveita os vetores das linhas e o mapa dos parágrafos usa um hash rápido. Digitar: 36 mil palavras de 2,8 para 1,3 ms por quadro, 360 mil de 17,9 para 3,5 ms, 3,6 milhões de 157 para 76 ms. Fica: em documentos de milhões de palavras, recolocar todas as linhas a cada tecla (incremental, só do parágrafo mudado para baixo, é o próximo passo).
- [x] 41.27 (0.15.147, glove-ui 0.2.166) Terminal translúcido com o fundo desfocado, tudo na placa de vídeo. O compositor fala o protocolo padrão `ext-background-effect-v1` (`fundo.rs`): o app diz que região quer desfocada e o Glove desenha embaixo dela o que está atrás desfocado (vale para qualquer app que fale o protocolo). O que está atrás vai para uma textura de metade do tamanho com o seu próprio controle de danos e só é desfocado de novo quando algo atrás muda ou a janela mexe; as texturas das passadas do desfoque ficam guardadas entre os quadros (`gpuchrome::blur_kept`). Os cantos seguem os da janela e cada monitor guarda o seu. Custo: parado ou digitando, nada (o fundo guardado é reaproveitado); arrastando o Terminal, uns 1,3 ms a mais para montar cada quadro (antes de reaproveitar as texturas e reduzir o fundo, 2,85 ms). No kit: `Ui::blur_behind` e `Ui::can_blur_behind`; um app que pinta o próprio fundo (`paints_background`) tem cada região limpa antes de ser pintada de novo (um fundo translúcido não engrossa quadro a quadro). No Terminal: Preferências > Terminal > Opacidade (50 a 100%, 90% por padrão) e "Desfocar o que fica atrás" (ligado); o fundo e a barra de rolagem ficam translúcidos, o texto e as cores dos programas continuam sólidos. O Terminal já era desenhado inteiro pela GPU: com saída pesada (`seq 1 300000`), de 0,1 a 0,4 ms por quadro no app.
- [x] 41.28 (0.15.148, glove-ui 0.2.167) A placa de vídeo preenche formas livres. Um caminho qualquer (estrelas, setas, ponteiros, curvas, o sublinhado ondulado, contornos de traços) vira uma lista de segmentos (curvas divididas até uns 0,2 px) numa textura pequena, e o programa de formas calcula em cada pixel a área coberta pelas bordas, com a regra de preenchimento certa (não-zero ou par-ímpar), degradês e recorte por outra forma; antes, cada uma era pintada na CPU e mandada como imagem. Até 1024 segmentos por forma; acima disso, ou se o programa não compilar, continua o caminho antigo. Os traços sem pontas redondas, os de caneta e os de pontas redondas viram contornos preenchidos pela placa, e uma forma livre recortada por um retângulo arredondado ou uma elipse também. Comparação placa × CPU (`shape_check`): as diferenças só nas bordas suavizadas. O Registros de 14,8 para 2,8 ms por quadro: um recorte que só anotava (o primeiro passe de cada quadro) deixava a superfície marcada como suja e cada passe pela GPU a limpava inteira de novo, e os cortes com "…" de cada linha ficam guardados (`Fonts::ellipsize`). A Ajuda de 5,7 para menos de 1 ms: as linhas de uma página são quebradas só quando muda a página ou a largura. A Ajuda ganha as páginas da transparência e do desfoque do Terminal (Preferências > Terminal e o app Terminal) e da animação ao fechar janelas, em português e inglês.
- [x] 41.29 (0.15.149) Digitar no Editor de Texto não refaz mais a disposição do documento inteiro. Quando só o parágrafo do cursor mudou (sem mudar de estilo, sem notas, fora de tabelas e sem imagens flutuantes) e as linhas dele continuam com as mesmas alturas, só ele é diagramado de novo e nada mais sai do lugar: a conferência é uma passada pelos números de versão dos parágrafos. Medido com o texto repetido até 3,6 milhões de palavras (80 mil parágrafos): digitando sem parar, de 76 para 6,2 ms por quadro em média (o pico, quando o parágrafo ganha ou perde uma linha, continua uma disposição inteira); com 360 mil palavras, de 3,5 para 1,5 ms; com 36 mil, de 1,3 para 1,1 ms.
- [x] 41.30 (0.15.150) O fundo desfocado de uma janela translúcida (o Terminal) acompanha a janela no Exposé e ao fechar. No Exposé a miniatura leva o último fundo desfocado, encolhido com ela (como vidro fosco, sem o fundo nítido aparecendo por ela); ao fechar, o fundo guardado encolhe e some junto com a janela. Nada é desfocado de novo nesses momentos: o fundo já pronto é reaproveitado (`fundo::kept`).
- [x] 41.31 (0.15.151) Também ao deslizar para outro tamanho ou lugar (maximizar, encaixar): o fundo desfocado guardado é esticado sobre a região que a janela pede agora, e no fim do deslize desfocado de novo com o que ficou atrás.
- [x] 41.32 (0.15.152) O Editor de Texto retoma a disposição do ponto que mudou. Num documento simples (uma seção de uma coluna, sem tabelas, notas nem imagens flutuantes) cada parágrafo guarda onde o fluxo estava ao começar (folha, altura, coluna mais longa): quando digitar acrescenta ou tira uma linha, a disposição recomeça desse parágrafo (ou do primeiro dos que vão juntos com ele), faz a tela na hora e para assim que a página volta a ficar como estava; se não voltar, segue uns 3 ms por quadro nos quadros seguintes (o que está mais abaixo fica onde estava até lá). A diagramação de fundo de um documento grande (aberto ou colado) também só recoloca do primeiro parágrafo que diagramou, a cada fatia (antes, a disposição inteira a cada 250 ms), as fatias passam de 12 para 8 ms e as duas passadas de um quadro não fazem mais uma fatia cada; a procura do primeiro parágrafo ainda estimado e dos que estão na tela não percorre mais o documento todo. Testes: digitar, apagar e mudar de lugar ao acaso (páginas e janela, com e sem tempo sobrando em cada quadro, telas grandes e pequenas) e colar um livro digitando no meio enquanto ele é diagramado terminam bit a bit iguais a uma disposição feita do zero. Medido com 3,6 milhões de palavras (80 mil parágrafos): digitando sem parar, pior quadro de 99 para 20 ms (média 4,4 ms); disposição inteira, 34 ms, que agora só acontece quando o documento muda de verdade (largura, estilos, parágrafos novos).
- [x] 41.33 (0.15.153, glove-ui 0.2.168) Preferências ▸ Busca Rápida tremia ao trocar de aba: a caixa de abas tinha a altura do conteúdo da aba mostrada, e a janela encolhia e crescia de volta (586→590 px numa aba ainda não medida). Agora a caixa guarda a altura da aba mais alta já vista (vale para todas as caixas de abas); cada aba guarda só quanto passou da altura pedida, então a sobra de uma janela aumentada não fica. Teste `a_tab_box_keeps_one_height`; conferido na sessão oculta: 655 px nas seis abas.

## Fase 42 — Glove OS BSD (pedido de 17/12/2026; congelada em 18/12/2026 na 0.15.165)

> **Decisão de 18/12/2026: o Debian é a base do Glove OS; o BSD fica congelado.** Depois de levar a ISO BSD até
> perto da experiência do Debian (0.15.158–0.15.165), ficou claro o custo: no FreeBSD cada peça que o desktop
> recebe pronta no Linux (logind, PipeWire, BlueZ com LE, udisks, portais, CUPS, VA-API) falta ou chega atrasada e
> vira código próprio, e cada recurso novo do Glove teria de ser feito e testado duas vezes. Os ganhos do BSD
> (controle total do sistema, base coerente, ZFS, licença, a origem do Mac) são para quem constrói, não para quem
> usa; e jogos (Steam, Proton, anticheat) e apps comerciais nunca terão no FreeBSD o que têm no Linux. Comparado
> também com Arch, Fedora e Gentoo: trocar de distro não paga o retrabalho hoje; se hardware novo ou jogos
> pedirem, usar kernel e Mesa mais novos no próprio Debian (backports); se um dia trocar, o candidato é o Arch no
> modelo do SteamOS (espelho próprio, só libera o que foi testado).
>
> Como fica congelado:
> - A ISO BSD continua saindo em cada release pelo CI (`iso-bsd.yml`), do mesmo código, no estado da 0.15.165,
>   sem recursos novos nem a meta de igualar o Debian. Se o CI do BSD quebrar por uma mudança no Linux, o
>   conserto é pequeno (`cfg(target_os)`) ou o workflow é desligado — nunca segura uma versão do Debian.
> - O código BSD fica no master (`cfg(target_os = "freebsd")`, `bsd/`, `crates/disks/src/geom.rs`,
>   `crates/installer/src/bsd.rs`) e o laboratório em `~/.cache/glove-bsd-lab`, para retomar quando fizer sentido
>   (mais gente no projeto, ou o caminho de um sistema próprio no modelo do Darwin).
> - O que faltava para igualar o Debian, para quando retomar: impressão (CUPS, filtros, avahi); chaveiro
>   (gnome-keyring aberto com a sessão); som na gravação de tela (OSS e retorno pelo virtual_oss); tampa do
>   notebook (ACPI: repouso e bloqueio); Bluetooth na Central de Controle e na barra de menus (`controle.rs` ainda
>   usa o `bluetoothctl`; usar o `glove-bluetooth`); Console lendo `/var/log/messages` e o `dmesg` no lugar do
>   `journalctl`; compartilhar a tela no Firefox (portal e PipeWire); drivers VA-API (vídeo pela placa); conferir
>   o `dbus-update-activation-environment` sem `--systemd` em `crates/compositor/src/state.rs`; o Bluetooth LE
>   (Fase 43); e os testes no hardware do usuário (NVIDIA, Wi-Fi, instalador, pendrives, SMART, Bluetooth real).
> - A Ajuda "Glove OS BSD" diz que a gravação de tela no BSD comprime depois por falta do NVENC; no Debian a
>   gravação também usa o processador (libx264 vem primeiro em `crates/recorder`) — corrigir o texto se retomar.

Em vez de reescrever init, boot, dispositivos, pacotes e ferramentas (Fase 30, Glove System), usar o que o
FreeBSD entrega como um sistema só — loader.efi (sem GRUB, menu em Lua com a cara do Glove), rc.d, devd, pkg
(e o sistema base em pacotes), ZFS com pontos de retorno a cada atualização, userland BSD — e pôr o Glove por
cima, como o Mac sobre o Darwin. Na interface, no boot e na ISO o nome é Glove OS; o FreeBSD não aparece, só os
avisos de licença numa tela de Licenças (`uname` e o ABI do pkg continuam FreeBSD).

O código fica um só, no master: o que é de cada sistema vai atrás de `cfg(target_os)`, sem mudar nada no Linux.
Laboratório: uma VM FreeBSD 15.2 (ZFS) em qemu/KVM, sem sudo, em `~/.cache/glove-bsd-lab`.

- [x] 42.1 VM FreeBSD 15.2 com Rust 1.98, Wayland, libinput, Mesa, seatd e Xvfb; o código vai por rsync e
  compila lá (`build.sh`).
- [x] 42.2 O compositor compila no FreeBSD: atributos estendidos (`extattr_*` no lugar de `getxattr`),
  `mallopt`/`malloc_trim`/`mallinfo2` só com a glibc, `ioprio_set` só no Linux.
- [x] 42.3 A sessão abre no FreeBSD (Xvfb + winit, desenhada pelo processador): barra de menus, Dock e mesa.
- [x] 42.4 O Glove inteiro compila no FreeBSD (0.15.154, glove-ui 0.2.169): `openpty` com ponteiros mutáveis
  (Terminal, Contas), `syncfs` só no Linux (Discos), o Arquivos sem inotify fora do Linux (a vigilância por
  kqueue fica para a 42.5) e os comentários pelos mesmos atributos dos rótulos. Abrem na sessão: Terminal (o
  shell do sistema) e Sobre Este Computador ("Glove OS 0.15.154"; processador, gráficos e memória ainda vêm do
  /proc e ficam vazios). Os testes do glove-config passam lá (os rótulos no ZFS pelo extattr).
- [ ] 42.5 Camada de plataforma para os serviços do Linux: sessão e energia (logind → seatd/ACPI), rede
  (NetworkManager → ifconfig/wpa_supplicant), discos (udisks → devd + mount), áudio, Bluetooth, /sys e /proc,
  pacotes e atualização (apt → pkg), Serviços (systemd → rc.d), Central de Apps sem Flatpak (ports/pkg).
- [ ] 42.6 Sessão de verdade na VM: DRM/KMS (drm-kmod), seatd, tela de login, XWayland. Na VM não dá: o drm-kmod
  só tem i915, amdgpu e radeon, nenhuma placa virtual do qemu tem KMS e a Radeon 7000 emulada derruba o kernel
  (radeonkms, divisão por zero). A sessão de verdade vai ser conferida no hardware, pela imagem ao vivo (42.9).
- [x] 42.6a Gravação de tela sem codificador na placa (o caso do FreeBSD, sem NVENC): grava rápido (x264
  ultrafast, crf 18; −38% de CPU) e comprime depois de parar (medium, crf 23, prioridade mínima; arquivo 44%
  menor), com os avisos "Comprimindo…" e "salva"; se a compressão falhar, fica o arquivo rápido (0.15.155).
- [x] 42.6b Dicas da NVIDIA no FreeBSD: modeset por hw.nvidiadrm.modeset=1 e kld_list, GBM em /usr/local/lib/gbm,
  pacotes nvidia-driver-580 (o 620 deixou a Pascal de fora) (0.15.155).
- [ ] 42.7 Hardware: Intel e AMD (drm-kmod) e NVIDIA (nvidia-drm), Wi-Fi, suspender.
- [ ] 42.8 Instalador gráfico próprio (ZFS + loader.efi), boot com a cara do Glove, repositório pkg do Glove.
- [x] 42.8b Primeira experiência de verdade (0.15.160), pedida em 17/12/2026 ("o mínimo é a mesma experiência
  do Debian"): o glove-installer instala no FreeBSD (crates/installer/src/bsd.rs) em ZFS (pool glove,
  zstd, glove/ROOT/default como ambiente de boot, home, tmp e var separados), disco inteiro (GPT: EFI,
  freebsd-boot para BIOS, swap de 4 GB, ZFS) ou ao lado de outro sistema (espaço livre ou partição), com o
  loader.efi do próprio sistema no ESP e a entrada "Glove OS" no firmware; a cópia sai do sistema ao vivo
  por nullfs + tar, com o andamento contado pelos arquivos; conta de administrador (wheel + sudoers) com zsh;
  `glove-installer --unattended ARQUIVO [--dry-run]` faz o mesmo sem janela (testes e muitas máquinas). Discos
  lidos do kern.geom.conftxt. Tela de login: glove-greetd (crates/greetd), o loginwindow do Glove, que fala o
  protocolo do greetd (não há pacote greetd no FreeBSD), com PAM do sistema, sessão com setlogin/initgroups
  e XDG_RUNTIME_DIR, entrada automática uma vez por partida no sistema ao vivo (rc.d/glove_login no lugar do
  glove_session). Rede: glove_config::rede ganha o lado FreeBSD (ifconfig + wpa_cli, mesma API do nmcli),
  rc.d/glove_wifi cria o wlan0 da placa e a imagem traz o wifi-firmware-kmod. Hardware: glove_config::sys
  (sysctl, kenv/smbios, kinfo_proc, getifaddrs, pciconf, geom, usbconfig, sndstat) para Sobre Este
  Computador, Informações do Sistema, Monitor de Atividade (processos), Painel e menus. Desligar e
  reiniciar por shutdown, repouso por acpiconf (glove_config::power_command). Ícones Mide na imagem.
- [x] 42.8c Pacotes e atualizações (0.15.161): o Glove entra na imagem como pacotes do sistema (glove e
  glove-mide-icons, de bsd/make-packages.sh, com as dependências marcadas em bsd/packages.txt e os serviços
  rc.d e o PAM dentro do pacote); a VM do CI assina o repositório pkg com o segredo PKG_SIGNING_KEY (chave pública
  em bsd/keys/glove-pkg.pub) e o fluxo da ISO BSD publica o site de novo com a pasta bsd/ (ci/repositorio-bsd.sh, a
  partir da lista arquivos-site.txt que ci/repositorios.sh deixa; este mantém a bsd/ no ar). O Glove.conf só entra no
  pacote quando o repositório é publicado: um repositório ligado e fora do ar faz o pkg parar em tudo. Atualização
  de Software: busca sem senha (pkg com INSTALL_AS_USER numa pasta do usuário e freebsd-update -d), lista única
  (Glove, pacotes e "FreeBSD 15.2-RELEASE-pN"), Aplicar = pkg upgrade + freebsd-update install. Drivers, Codecs e
  Ferramentas pelo pkg (o compilador e os cabeçalhos do sistema base voltam do base.txz conferido pelo MANIFEST,
  depois o freebsd-update), Central de Apps pelo pkg (busca, instalar, remover, abrir, atualizações).
  Pendente: o usuário criar o segredo PKG_SIGNING_KEY (sem ele o CI não publica o repositório).
- [x] 42.8d Preferências no BSD (0.15.162): Som pelo OSS (`mixer`: placas por `pcmN`, a padrão pelo
  hw.snd.default_unit que qualquer conta muda, volume e mudo sem senha, também nas teclas e na barra), Data e Hora
  (tzsetup, date, ntpd por sysrc/service, como administrador), Contas (passwd; nome pelo `pw usermod`; imagem em
  /var/db/glove/faces, que a tela de login e o bloqueio leem), Serviços e Compartilhamento pelos scripts do rc.d
  (`service X enable|disable`, hostname pelo sysrc), Firewall pelo ipfw "workstation" (abre o SSH e o Samba ligados),
  Disco de Inicialização pelo efibootmgr do FreeBSD (o glove_login grava a lista em /var/run/glove-efiboot, que só o
  root lê do /dev/efi), bateria pelas sysctl do ACPI, brilho pelo backlight(8) (o glove_gpu dá /dev/backlight ao
  grupo video), Fala com speech-dispatcher e espeak-ng na imagem. Conferido na VM do laboratório (Xvfb): Som (volume
  e mudo chegam ao mixer), Data e Hora, Contas, Compartilhamento, Serviços, Segurança; tzsetup, date, ntpd e o
  firewall rodados como root. Bluetooth (0.15.163): bsd/libexec/glove-bluetooth (status, on/off,
  scan, pair, connect, disconnect, forget) como root pelo sudo sem senha para o grupo wheel (só ele: sudoers.d no
  pacote), com o hccontrol (inquiry, create_connection), hcsecd (PIN 0000, blocos marcados "# glove class" no
  hcsecd.conf), bthidd -u (evdev/uinput para o libinput) e virtual_oss -d dsp para fones (A2DP); conferido na VM sem
  adaptador (sudo, recusa de endereço, arquivos) — falta conferir com aparelho de verdade (o adaptador do PC do
  usuário). Falta também conferir no hardware o brilho, a bateria e o Disco de Inicialização por UEFI.
- [x] 42.8e Pendrives e Utilitário de Disco no BSD (0.15.164): bsd/libexec/glove-media (root pelo sudo sem senha para
  o grupo operator, com lockf: uma operação de cada vez) monta em /media/USUÁRIO/NOME para quem está na sessão
  (msdosfs com uid/gid, exFAT pelo mount.exfat e NTFS pelo ntfs-3g no FUSE, ext2fs, UFS, cd9660, udf), chamado pelo
  devd (glove-media.conf: DEVFS CREATE/DESTROY de da/mmcsd/sdda/cd), pela sessão ao abrir (scan) e pelo Glove
  (mount, unmount, eject com camcontrol/cdcontrol, probe com o barramento pelo camcontrol devlist -v e o fstyp de cada
  aparelho); discos internos e imagens (md) só como administrador ("sudo env GLOVE_MEDIA_ANY=1", que pede a senha).
  A mesa e o Arquivos leem as montagens pelo getmntinfo. O Utilitário de Disco lê o GEOM (kern.geom.confxml,
  crates/disks/src/geom.rs) e faz as operações com gpart, newfs_msdos, mkexfatfs, mkntfs, mke2fs (-E root_owner),
  newfs (UFS, o padrão no BSD), mlabel/exfatlabel/ntfslabel/e2label/tunefs, fsck_msdosfs/exfatfsck/ntfsfix/e2fsck/
  fsck_ffs, growfs/resize2fs/ntfsresize e mdconfig (o disco inicializável do Windows), como administrador pela
  janela de senha do Glove (a senha fica 5 minutos na memória do app). Conferido na VM com um pendrive USB virtual
  (EHCI; o xHCI do qemu erra nas gravações grandes): montagem ao conectar, ícone na mesa, Arquivos, Ejetar,
  formatar (exFAT, GPT, MBR), criar partição UFS e NTFS, verificar, aumentar o UFS, renomear, apagar, gravar ISO
  híbrida (conferida byte a byte) e o pendrive do Windows (GPT/FAT32 com os arquivos). Saúde do Disco (0.15.165):
  smartmontools na imagem, glove-media smart/smart-test (smartctl -j -a e -t short, sem senha como no udisks; nda/nvd
  pelo controlador nvmeN do camcontrol devlist -v), lida no geom.rs (estado, temperatura, horas, setores ruins 5+197,
  atributos falhando, teste e o desgaste NVMe) e guardada por 30 minutos (20 s com teste em andamento); conferido na
  VM com um disco SATA (AHCI) e um NVMe emulados. Falta conferir com pendrives, cartões e discos de verdade.
- [x] 42.8a Boot com a cara do Glove (0.15.157): sem menu, sem marca e sem texto do carregador (loader.env no ESP
  com texto preto no preto e modo gráfico desde a primeira linha; sem comentários: um "#" faz o carregador pular o
  arquivo), a luva no meio da tela do kernel até a sessão e ao desligar (splash PNG de 32 bits: o vt só desenha
  RGBA), /etc/issue, getty, motd e os-release como Glove OS. Conferido por UEFI (OVMF sem porta
  serial: com ela o carregador fica em modo de vários consoles e ignora as cores). Pelo DVD, meio segundo das primeiras linhas do carregador ainda aparece: ele não lê o loader.env do ESP de El Torito (cd1, blocos de 2048); no pendrive o ESP é partição de verdade. Por BIOS inicia, mas em modo texto (o vbe_max_resolution não mudou o modo): fica para depois.
- [x] 42.9 CI: uma ISO Glove OS BSD gerada a cada versão (0.15.157): bsd/build-image.sh (conjuntos base e kernel
  do 15.2 conferidos pelo MANIFEST, pacotes de bsd/packages.txt com NVIDIA 580, Glove em /usr/local, sem o que só
  serve para compilar: 7,5 → 3,5 GB), sistema ao vivo (raiz só leitura no disco; /etc, /var, /root e /home em
  memória por rc.initdiskless), driver de vídeo escolhido na partida (glove_gpu), sessão sozinha como "glove"
  (glove_session, seatd, zsh), ISO híbrida UEFI + BIOS + pendrive; bsd/vm/run.sh monta tudo numa máquina virtual
  com a imagem oficial no executor do GitHub (iso-bsd.yml), publicando na mesma release. Falta conferir a sessão no
  hardware (GTX 1080 do usuário).
- Em aberto: o Glove OS BSD substitui o Linux como base ou os dois convivem; o nome final.

## Fase 43 — Bluetooth LE próprio no Glove OS BSD (pedido de 18/12/2026; arquivada com o BSD congelado)

> Arquivada em 18/12/2026 junto com a Fase 42: fica escrita para quando o BSD for retomado.

O Bluetooth do FreeBSD só faz o clássico (BR/EDR): fones, caixas de som e mouses e teclados antigos funcionam
(42.8d), mas mouses e teclados só LE — como os Logitech Pebble do usuário — não pareiam. Nenhum BSD livre tem
o perfil HID sobre GATT (HOGP); no Linux quem faz é o BlueZ, que depende do kernel Linux. A falta é de software,
não do adaptador nem do kernel: o kernel do FreeBSD já fala com o adaptador USB (ubt) e deixa um programa mandar
comandos HCI (o `hccontrol` tem comandos `le_*` para procurar e conectar). Então o LE vira um serviço do Glove em
Rust, sem kernel próprio (que tiraria as correções do `freebsd-update`) — o começo de uma pilha Bluetooth do
Glove, no caminho do Darwin, que mais adiante pode assumir também o clássico.

Aparelhos de teste: o mouse e o teclado Pebble do usuário (conferir os modelos: M350/M350s e K380s). No dia a dia
eles ficam no receptor Logi Bolt (USB comum, já funciona no BSD); os testes usam outro canal do Easy-Switch,
pareado direto pelo Bluetooth LE do Glove. A VM do laboratório não alcança o adaptador do computador do usuário:
a lógica é testada por testes automáticos (vetores da especificação e trocas gravadas) e cada etapa termina com
um teste do usuário no hardware.

- [ ] 43.1 Levantamento no FreeBSD 15.2: o que o ng_hci e o ng_l2cap já fazem no LE (procura, conexão, eventos
  LE Meta, canais fixos ATT 0x0004 e SMP 0x0006 por socket L2CAP) e se o adaptador pode ser dividido com a pilha
  clássica. Decisão registrada aqui: usar os sockets do kernel, ou o serviço assumir o HCI do adaptador por um
  socket netgraph no nó ubt (pilha inteira em espaço de usuário, como o BTstack e o NimBLE). Teste do usuário:
  `hccontrol le_*` acha o Pebble em modo de pareamento (canal livre, botão do canal apertado por 3 s até piscar).
- [ ] 43.2 Serviço `glove-bluetoothd` (Rust, rc.d `glove_bluetoothd`, root): transporte HCI, procura LE com
  nome, aparência (teclado 0x03C1, mouse 0x03C2) e força do sinal; o painel Bluetooth das Preferências mostra os
  aparelhos LE junto com os clássicos. Teste do usuário: o mouse e o teclado aparecem na lista com nome e ícone.
- [ ] 43.3 Conexão LE e cliente ATT/GATT: MTU, descoberta de serviços e características (HID 0x1812, Bateria
  0x180F, Informações do Aparelho 0x180A), leitura, escrita e notificações.
- [ ] 43.4 Pareamento (SMP): LE Secure Connections (ECDH P-256, AES-CMAC, funções f4/f5/f6/g2) e o legado como
  reserva; "Just Works" para o mouse e a senha de 6 dígitos para o teclado (mostrada numa folha do Glove para
  digitar no próprio teclado); as chaves (LTK, IRK) guardadas em /var/db/glove/bluetooth (root, 0600), a
  reconexão criptografada e os endereços privados resolvidos pelo IRK. Testes automáticos com os vetores da
  especificação (Core, vol. 3, parte H, apêndice D) e da RFC 4493. Teste do usuário: parear o mouse e o teclado.
- [ ] 43.5 Perfil HID sobre GATT (HOGP): o mapa de relatórios (Report Map), as notificações dos relatórios de
  entrada e os de saída (luzes do teclado), traduzidos para evdev pelo /dev/uinput (o caminho do `bthidd -u`, que
  o libinput da sessão já lê); o modo boot como reserva; a bateria no painel e na barra de menus. Teste do
  usuário: mover, clicar, rolar (com a roda e o botão do meio), digitar com acentos e teclas de mídia, Caps Lock.
- [ ] 43.6 No dia a dia: reconexão sozinha quando o aparelho acorda ou o computador volta do repouso (lista de
  aceitos e conexão por anúncio), esquecer pelo painel, o clássico (hcsecd, bthidd, virtual_oss) e o LE no mesmo
  adaptador, e o Bolt continuando a funcionar no outro canal. Teste do usuário: reiniciar, repouso, desligar e
  ligar o mouse, trocar de canal e voltar.
- [ ] 43.7 Ajuda (pt e en: "Glove OS BSD" e Bluetooth), traduções e versão.
- [ ] 43.8 Depois: o `glove-bluetoothd` assume também o clássico (pareamento com SSP, áudio A2DP/AVRCP e HID
  clássico), e o Glove deixa de depender das peças do FreeBSD para o Bluetooth.

## Fase 44 — Gravação de tela madura (pedido de 18/12/2026)

Auditoria de 18/12/2026: a gravação nunca usava a placa (o libx264 vinha primeiro na lista e o ffmpeg do Debian
sempre o tem), o quadro faz a volta placa → memória → pipe → ffmpeg → placa, o painel não tem opções nem lembra
as escolhas, "Uma janela" grava a região da tela, uma queda do codificador da placa deixa dois arquivos, não há
câmera e — o mais grave para trabalho e jogos — outros apps (Firefox no Meet/Teams, Discord, OBS) não conseguem
capturar a tela do Glove: o compositor não oferece o protocolo de captura e o portal não atende o ScreenCast.

"Maduro" é: (1) usa a placa sozinho em NVIDIA, AMD e Intel e cai para o processador sem perder a gravação;
(2) o quadro vai direto da placa ao codificador, com o desktop abaixo de 16,7 ms por quadro gravando; (3) o painel
tem as opções (codec, qualidade, fps, cursor, áudio) e lembra; a janela é gravada de verdade; (4) câmera sozinha e
câmera dentro da gravação de tela; (5) compartilhar a tela no Firefox e no OBS funciona; (6) testado na GTX 1080
(NVENC), em Intel e em AMD: 1 h sem perder a sincronia do som, 1080p60 e 4K, CPU e GPU medidos; (7) Ajuda pt+en.

- [x] 44.1 (0.15.166) Escolha do codificador e opções (OpenSpec `screen-recording-encoders`): conhecer as placas (fabricante
  e driver), sondar o que cada uma codifica (H.264, HEVC, AV1) com o resultado guardado, placa primeiro e
  processador como reserva, qualidade única (Alta/Média/Pequena) traduzida para cada codificador, NV12 direto ao
  NVENC; painel com codificador, formato, qualidade, 30/60 fps e cursor, lembrando tudo; queda da placa no meio
  vira um arquivo só no fim; aviso de pouco espaço em disco; Ajuda corrigida. Medido no Intel (VA-API): CPU do
  ffmpeg 25–29% da do x264 em 1080p30/60; achado e corrigido que toda gravação saía a 25 fps. NVENC: teste do usuário.
- [ ] 44.2 Quadro direto da placa ao codificador: o motor usa a libavcodec no processo e recebe a textura por
  dmabuf (VA-API) ou pela interoperação do NVENC; o pipe ao `ffmpeg` fica de reserva. Janela gravada de verdade
  (a superfície dela, mesmo coberta ou movida) e escolha de monitor / todos os monitores.
- [ ] 44.3 Captura para outros apps: protocolo de captura no compositor (`ext-image-copy-capture`) e o ScreenCast
  no `glove-portal` pelo PipeWire, com a janela "o que compartilhar" (tela, janela); Firefox (Meet), OBS e Discord.
- [ ] 44.4 Câmera: V4L2 (listar câmeras, resoluções, fps; MJPEG/YUYV decodificados na placa), "Nova gravação de
  vídeo" com prévia ao vivo, e a bolha da câmera na gravação de tela, composta pela placa.
  - [x] (0.15.167, a pedido; OpenSpec `screen-recording-camera`) A bolha: câmeras por `VIDIOC_QUERYCAP`; seção
    Câmera no painel (Largura, Altura, Cantos de vivos a redonda, Espelhar, qual câmera); bolha ao vivo enquanto o
    painel está aberto e durante a gravação, arrastada com o mouse para qualquer monitor e guardada; desenhada pela
    placa (textura + programa dos cantos com recorte e espelho). Falta: decodificar o MJPEG na placa (hoje o ffmpeg
    decodifica, nice 10, fora do quadro), escolher resolução/fps, "Nova gravação de vídeo".
- [ ] 44.5 O resto: pausar e continuar, contagem regressiva, limite de tempo, destacar cliques, escolher microfone e
  saída com medidor, trilhas separadas, miniatura no aviso e cortar o início e o fim sem recodificar.

## Fase 45 — Discos completo, como o GParted (pedido de 21/12/2026; OpenSpec `disks-complete`)

O BSD segue congelado; o pedido é terminar as ferramentas da ISO Debian, a começar pelo Discos.

- [x] 45.1 (0.15.169) Diálogos em janela própria: Nova Partição, Formatar Volume, Formatar Disco, Editar,
  Redimensionar, Colar e Saúde abrem numa janela presa à do Discos (`Ui::open_dialog_window`, glove-ui 0.2.173);
  o compositor mantém as janelas com dona por cima dela quando ela é clicada (alertas e Abrir/Salvar também).
- [x] 45.2 (0.15.169) 14 formatos com os limites do GParted (Ext4/3/2, FAT32, FAT16, exFAT, NTFS, Btrfs, XFS, F2FS,
  NILFS2, UDF, troca, sem formato), o pacote que falta, nomes no tamanho de cada formato; espaço livre antes;
  Primária/Estendida/Lógica no MBR; tipos, marcas e UUID novo no Editar; Copiar/Colar partição; apagar com zeros
  no volume; posição e marcas nas informações. ISO com xfsprogs, f2fs-tools, nilfs-tools, udftools e
  libblockdev-tools. Teste de integração num disco de imagem (`teste_integracao.rs`). O FAT32 < 512 MiB e o FAT16
  ≥ 512 MiB pedem senha (o udisks exige para `mkfs-args`).
- [ ] 45.3 Mover o começo da partição, LUKS (criar e abrir), LVM, as outras ferramentas da ISO.
