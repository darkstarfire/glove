# Design

## Context

- O visual vem do campo `theme` da configuração (ids `light`, `pinstripe`, `metal`,
  `graphite`, `modern`, `modern-dark`). As cores e os desenhos dos controles ficam em
  `ui/crates/paint` (`Variant`, `Theme`, `draw.rs`); a cor de seleção vem de
  `appearance.highlight` (`HIGHLIGHTS`).
- O compositor já recarrega a configuração quando as Preferências salvam (inotify →
  `reload_config`) e já escreve arquivos de outros programas ao abrir a sessão, sem passar por
  cima do que o usuário editou: `gtk_window_buttons()` (settings.ini e gsettings) e
  `write_portals_conf()` (com marca de "gerado pelo Glove").
- O `glove-portal` atende hoje só o FileChooser; o resto vai para o portal GTK
  (`default=gtk` no `glove-portals.conf`). O xdg-desktop-portal do Debian 13 é o 1.20, que
  junta as configurações de vários portais de Settings.
- Versões do Debian 13: GTK 3.24.49, libadwaita 1.7, Qt 6.8, Kvantum 1.1.4,
  gsettings-desktop-schemas 48 (a `accent-color` do GSettings só aceita nomes: blue, teal,
  green, yellow, orange, red, pink, purple, slate).
- A máquina do usuário tem hoje `gtk-theme='Mint-Y-Dark-Blue'` no GSettings e
  `gtk-theme-name=Breeze` no settings.ini, sobras de outros ambientes.

## Goals / Non-Goals

**Goals:**
- Um único lugar no código que transforma um `Theme` em todos os arquivos de tema (GTK 3,
  GTK 4, Kvantum, kdeglobals), testável sem sessão gráfica.
- Gerar os temas rápido o bastante para rodar na troca de visual sem travar o compositor.

**Non-Goals:**
- Cópia perfeita de cada controle no GTK 4 (o libadwaita não deixa).
- Troca da forma dos controles em apps Qt já abertos.

## Decisions

1. **Geração no compositor, em tempo de execução, num crate novo `glove-apptheme`.**
   O crate recebe o `Theme` (e a cor de seleção) e devolve os arquivos em memória; o
   compositor grava em disco numa thread, ao abrir a sessão e quando `theme`, `highlight` ou a
   opção mudam. Alternativa: temas prontos no pacote, em `/usr/share/themes`. Descartada porque
   a cor de seleção é escolha do usuário e entra no CSS, e porque gerar no próprio usuário
   acompanha a versão instalada sem passo de empacotamento. Os arquivos levam a versão do Glove
   num marcador, para gerar de novo após atualizar.

2. **GTK 3: CSS sobre o Adwaita embutido, com imagens desenhadas pelo glove-paint.**
   O `gtk.css` de cada `Glove-<id>` importa o Adwaita que vem dentro do GTK
   (`resource:///org/gtk/libgtk/theme/Adwaita/gtk-contained.css`, ou o `-dark` no Moderno
   Escuro) e sobrescreve as cores (`@define-color`) e os controles que o Glove desenha (botões,
   botão padrão, abas, barras de rolagem, cabeçalhos de lista, listras do Listras, metal do
   Metal) com PNGs gerados pelo glove-paint e usados por `border-image`. Assim nenhum widget
   fica sem estilo. Alternativa: um tema escrito do zero. Descartada pelo tamanho (o GTK 3 tem
   centenas de seletores).

3. **Aplicar o tema GTK pelo GSettings e pelo settings.ini.** O GTK 3 no Wayland lê o
   `gtk-theme` do `org.gnome.desktop.interface` e troca na hora quando ele muda; o
   `settings.ini` cobre os apps pelo XWayland, que leem ao abrir. O Glove grava os dois.

4. **GTK 4: um bloco marcado no `~/.config/gtk-4.0/gtk.css`, só com o destaque.** A cor de
   destaque entra entre `/* Glove: begin */` e `/* Glove: end */` (variáveis do libadwaita); o
   resto do arquivo é do usuário e fica intacto. O claro/escuro vem pelo portal (troca na hora).
   *Revisto na implementação:* a primeira versão do bloco fixava também fundo e texto; na sessão
   oculta, a Calculadora aberta durante a troca Moderno Escuro → Claro ficou com o visor claro e
   o teclado escuro, porque o GTK 4.18 lê o arquivo uma vez e não tem `@media
   (prefers-color-scheme)`. Fundo, texto e seleção ficam com o libadwaita.

5. **Portal: `org.freedesktop.impl.portal.Settings` no `glove-portal`.** Ele responde
   `color-scheme`, `accent-color` e `contrast` de `org.freedesktop.appearance` a partir da
   configuração, vigia o arquivo e emite `SettingChanged` só para as chaves que mudaram. O
   `glove.portal` passa a declarar a interface, e o `glove-portals.conf` ganha
   `org.freedesktop.impl.portal.Settings=glove;gtk;`. O Glove responde pelo
   `org.freedesktop.appearance`, e o portal GTK continua servindo as outras chaves (fontes,
   cursor). Os arquivos `glove-portals.conf` antigos que o Glove escreveu são reescritos, e
   `may_rewrite_portals_conf` passa a olhar se falta a linha de Settings. Alternativa: só gravar
   o GSettings e deixar o portal GTK repassar. Descartada porque o portal GTK não repassa
   `accent-color` com o valor exato, e o Glove fica dependente do GNOME.

6. **Qt: temas Kvantum com SVG que embute os PNGs do glove-paint.** Cada
   `~/.config/Kvantum/Glove-<id>/` tem um `.kvconfig` (cores, margens, paleta) e um `.svg`
   com os elementos que o Kvantum procura pelo id (`button-normal-top`, `-left`, …), cada um
   uma `<image>` com o PNG em base64. O `~/.config/Kvantum/kvantum.kvconfig` aponta para o
   tema do visual. A sessão exporta `QT_STYLE_OVERRIDE=kvantum` só se o plugin do Kvantum
   existir no sistema e a opção estiver ligada. Alternativa: o plugin QStyle em C++ (descartado
   pelo usuário).

7. **kdeglobals: só as seções `[Colors:*]` e `[General] ColorScheme`.** O arquivo é lido e
   reescrito preservando as outras seções e chaves.

8. **Opção e cópia de segurança.** O campo novo `appearance.app_theming: bool` (padrão
   `true`, também ao ler uma configuração antiga sem ele). Na primeira aplicação, o Glove grava
   em `~/.local/state/glove/app-theme-backup.toml` o que havia antes (gtk-theme e color-scheme
   do GSettings, `gtk-theme-name` e `gtk-application-prefer-dark-theme` do settings.ini, tema
   do Kvantum e seções de cor do kdeglobals). Ao desligar a opção, ele devolve tudo e apaga a
   cópia. A cópia não é refeita enquanto existir, para que ligar e desligar várias vezes não
   perca o estado original.

9. **Cor de destaque por nome no GSettings:** a cor mais próxima (distância no espaço RGB)
   entre os nomes aceitos; azul do Glove → `blue`, cinza do Grafite → `slate`.

## Risks / Trade-offs

- [O SVG com PNGs embutidos pode não escalar bem nos frames do Kvantum] → um teste de
  viabilidade logo na primeira tarefa do Qt, com o Kvantum extraído do `.deb` numa pasta local
  (sem sudo) e `QT_PLUGIN_PATH`, antes de gerar os seis temas.
- [Seletores do Adwaita mudam entre versões do GTK 3] → o GTK 3 está congelado (3.24); o tema
  sobrescreve só classes estáveis.
- [Apps Qt abertos não trocam a forma dos controles] → documentado na especificação; o
  claro/escuro troca pelo portal nos apps Qt 6.5+.
- [Escrever no `kdeglobals` pode brigar com o KDE, se o usuário também abrir o Plasma] → a
  cópia de segurança e a opção nas Preferências permitem voltar; as seções que não são de cor
  ficam intactas.
- [Gerar PNGs dos seis visuais a cada sessão custa CPU] → gerar só quando o marcador de versão
  ou a cor de seleção mudam; os seis temas juntos devem levar menos de 1 s numa thread.

## Migration Plan

- Atualização: na primeira sessão da versão nova, a opção vem ligada, a cópia de segurança é
  feita e os temas são aplicados.
- Volta atrás: desligar a opção devolve a configuração anterior. Ao desinstalar, os temas
  `Glove-*` ficam no diretório do usuário sem efeito; a cópia de segurança continua lá para
  quem quiser restaurar à mão.

## Open Questions

- Quais elementos do Kvantum valem a pena desenhar com PNG e quais bastam como cor lisa
  (decidido no teste de viabilidade, sem mudar a especificação).

## Findings from implementation

- **Kvantum (teste 4.1, qt6ct na sessão oculta):** botões, abas, combos e botões de
  ferramenta saem com o gel do Glove em qualquer tamanho (imagem em nove partes). Ficam como cor
  lisa: fundo da janela (sem listras nem metal), menus, campos de texto, molduras e grupos,
  itens de lista, cabeçalhos de lista, barra de progresso, caixas de marcar e rádios. Sem a
  seção `[GroupBox]` o Kvantum desenha uma moldura preta grossa: ela é gerada.
- **Portais:** com `XDG_DESKTOP_PORTAL_DIR` definido (como a sessão do Glove faz), o
  xdg-desktop-portal só lê o `portals.conf` dessa pasta. Sem uma cópia ali, o `glove.portal`
  ficava sozinho no Settings (pela chave `UseIn`) e os apps GTK 3 perdiam o `gtk-theme` que o
  portal GTK entrega. A sessão agora copia o `glove-portals.conf` para a pasta de portais.
- **Seleção:** a cor de seleção do Glove é clara também no Moderno Escuro, então o texto
  selecionado é preto em todos os visuais (GTK 3, Kvantum e kdeglobals), escolhido pela
  claridade da cor.
- **Testes sem tocar o dconf real:** o GSettings em arquivo (keyfile) não avisa o portal GTK
  das mudanças; para ver a troca ao vivo no GTK 3, o teste usa um D-Bus privado com um dconf
  próprio no HOME de teste.
