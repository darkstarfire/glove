# Proposal

## Why

Os apps de fora do Glove ignoram o visual escolhido nas Preferências. Os apps GTK 3 e GTK 4
usam o Adwaita, os apps Qt e KDE usam o Fusion, e nenhum deles acompanha o claro e o escuro.
Quem abre o GIMP, o LibreOffice, o Kate ou o Firefox vê um sistema dividido em dois: o Glove
de um jeito e os apps de outro. O usuário pediu, em 02/12/2026, um estilo próprio para cada
visual do Glove, que se ajuste sozinho quando o tema muda (Fase 29 do docs/PLANO.md).

## What Changes

- **Claro e escuro e cor de destaque:** o Glove passa a informar aos apps, pelo portal do
  sistema, se o visual atual é claro ou escuro e qual é a cor de destaque. Os apps que leem
  essa informação (GTK 4/libadwaita, Qt 6, Firefox, Chromium, Electron) trocam na hora.
- **Tema GTK 3 por visual:** o Glove gera um tema GTK 3 para cada um dos seis visuais
  (Claro, Listras, Metal, Grafite, Moderno Claro, Moderno Escuro), com as cores e os desenhos
  dos controles do próprio Glove. Ao trocar o visual nas Preferências, os apps GTK 3 abertos
  trocam junto.
- **Cores do GTK 4:** os apps GTK 4/libadwaita, que não aceitam tema, recebem as cores e a cor
  de destaque do visual pelo arquivo de estilo do usuário, além do claro e escuro pelo portal.
- **Tema Qt por visual, com o Kvantum:** o Glove gera um tema do Kvantum (o motor de temas do
  Qt, pacote `qt-style-kvantum` do Debian) para cada visual. Os apps Qt 5 e Qt 6 usam esse
  tema; a paleta dos apps KDE vem do `kdeglobals`, escrito com as cores do visual.
- **Opção nas Preferências:** Preferências ▸ Aparência ganha "Usar a aparência nos apps GTK
  e Qt", ligada por padrão. Ligada, o Glove manda no tema dos apps GTK e Qt, mesmo que haja
  temas deixados por outros ambientes (como hoje: `Mint-Y-Dark-Blue` e `Breeze`), e guarda o
  que havia antes. Desligada, devolve a configuração anterior e não mexe mais nela.
- **Pacote:** o `glove-os` passa a depender do `qt-style-kvantum`, e a ISO o inclui.

Fora do escopo:

- Um estilo Qt próprio escrito em C++ (plugin QStyle). A escolha foi o Kvantum.
- Os apps GTK 2 e os apps Java/Swing.
- Os ícones (já tratados pelo tema de ícones das Preferências).

## Capabilities

### New Capabilities

- `app-appearance/color-scheme`: o claro/escuro e a cor de destaque que o Glove publica para
  os apps pelo portal `org.freedesktop.appearance`, e como isso muda quando o visual muda.
- `app-appearance/gtk-theme`: os temas GTK 3 gerados por visual, as cores aplicadas ao GTK 4,
  e a troca deles nos apps abertos.
- `app-appearance/qt-theme`: os temas Kvantum gerados por visual, a paleta do `kdeglobals`, e
  como os apps Qt e KDE passam a usá-los.

### Modified Capabilities

Nenhuma: o projeto ainda não tem especificações.

## Impact

- **Preferências** (`crates/prefs`): a opção nova em Aparência, com o texto em
  `locales/en.po`; a configuração (`ui/crates/config`) ganha o campo da opção.
- **Compositor** (`crates/compositor`): ao abrir a sessão e ao recarregar a configuração
  (`reload_config`), gera os temas e aplica o visual. A sessão passa a exportar a variável
  que liga o Kvantum nos apps Qt.
- **Portal** (`crates/portal`): passa a atender a interface
  `org.freedesktop.impl.portal.Settings`, e o `glove.portal` e o `glove-portals.conf` passam
  a declarar isso.
- **Kit** (`ui/crates/paint`): as cores e os desenhos dos controles de cada `Variant` passam
  a ser exportados para gerar os temas (CSS do GTK, SVG do Kvantum, paleta do KDE).
- **Arquivos do usuário** escritos pelo Glove: `~/.local/share/themes/Glove-*`,
  `~/.config/gtk-3.0/settings.ini`, `~/.config/gtk-4.0/gtk.css`, `~/.config/Kvantum/`,
  `~/.config/kdeglobals`, e as chaves do GSettings `org.gnome.desktop.interface`
  (`gtk-theme`, `color-scheme`, `accent-color`).
- **Empacotamento:** `glove-setup-tool.sh` (dependências do `glove-os`) e
  `data/iso/package-lists/glove.list.chroot`.
- **docs/PLANO.md:** a Fase 29 passa a apontar para esta mudança.
