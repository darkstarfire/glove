# Tasks

## 1. Base: opção, crate e cópia de segurança

- [x] 1.1 Adicionar `appearance.app_theming: bool` (padrão `true`, também para configuração antiga sem o campo) em `ui/crates/config`; verificar com teste que uma configuração sem o campo lê `true`.
- [x] 1.2 Criar o crate `glove-apptheme` que recebe um `Theme` + cor de seleção e devolve a lista de arquivos (caminho relativo, conteúdo); verificar com `cargo test -p glove-apptheme` (crate vazio compilando, com teste de ids dos seis visuais).
- [x] 1.3 Cópia de segurança em `~/.local/state/glove/app-theme-backup.toml` (GSettings gtk-theme/color-scheme, settings.ini, Kvantum, seções de cor do kdeglobals): gravar só se não existir, restaurar e apagar ao desligar; verificar com testes de ida e volta num HOME temporário.
- [x] 1.4 Caixa "Usar a aparência nos apps GTK e Qt" em Preferências ▸ Aparência, com a tradução em `locales/en.po`; verificar com `cargo test -p glove-i18n` e na sessão oculta (a caixa aparece ligada e salva no config.toml).

## 2. Claro/escuro e destaque pelo portal

- [x] 2.1 Interface `org.freedesktop.impl.portal.Settings` no `glove-portal` (`ReadAll`, `Read`, `ReadOne` para `color-scheme`, `accent-color`, `contrast`), com valores tirados do visual; verificar com testes de unidade do mapeamento (Moderno Escuro → 1, Listras → 2, Grafite → cinza).
- [x] 2.2 Vigiar a configuração no portal e emitir `SettingChanged` só para as chaves que mudaram; verificar com teste de unidade da diferença entre dois visuais e, na sessão oculta, com `gdbus monitor` vendo o sinal ao trocar o visual.
- [x] 2.3 Declarar Settings no `glove.portal` e `org.freedesktop.impl.portal.Settings=glove;gtk;` no `glove-portals.conf`, reescrevendo o arquivo antigo gerado pelo Glove (`may_rewrite_portals_conf` atualizado); verificar com os testes existentes de `portals_conf_text` estendidos.
- [x] 2.4 Gravar `color-scheme` e `accent-color` (nome mais próximo) no GSettings ao aplicar o visual; verificar com teste do mapeamento de cor por nome (azul → `blue`, Grafite → `slate`).
- [x] 2.5 Na sessão oculta, abrir a Calculadora do GNOME (GTK 4) e trocar Claro → Moderno Escuro; verificar pela captura que ela fica escura em até 2 s sem reabrir.

## 3. Tema GTK 3 e cores do GTK 4

- [x] 3.1 Exportar do `ui/crates/paint` os desenhos dos controles como PNG (botão, botão padrão, abas, barra de rolagem, cabeçalho de lista, listras, metal) por visual; verificar com teste que gera as imagens dos seis visuais e confere tamanho e transparência.
- [x] 3.2 Gerar o `gtk-3.0/gtk.css` de cada `Glove-<id>` (import do Adwaita embutido, `@define-color` do visual e da seleção, `border-image` com os PNGs) e o `index.theme`; verificar com testes de conteúdo (cores, import dark só no Moderno Escuro, marcador de versão).
- [x] 3.3 No compositor, gravar os temas numa thread ao abrir a sessão e quando `theme`, `highlight` ou a opção mudam, só se o marcador de versão ou a seleção mudaram; verificar na sessão oculta que os seis diretórios aparecem em `~/.local/share/themes` do HOME de teste e que a troca não trava quadros (log `GLOVE_PROF`).
- [x] 3.4 Aplicar o tema (GSettings `gtk-theme` + `gtk-theme-name` e `gtk-application-prefer-dark-theme` no settings.ini) com a opção ligada, e nada com ela desligada; verificar com teste num HOME temporário partindo de `Mint-Y-Dark-Blue`/`Breeze`.
- [x] 3.5 Bloco `/* Glove: begin */ … /* Glove: end */` no `~/.config/gtk-4.0/gtk.css`, preservando o resto do arquivo; verificar com teste que regras do usuário antes e depois do bloco continuam idênticas.
- [x] 3.6 Na sessão oculta, com um app GTK 3 de teste (python gi) e o GIMP: trocar Claro → Moderno Escuro → Grafite; verificar pelas capturas que o app aberto troca em até 2 s e que um app com `GDK_BACKEND=x11` abre no tema certo.
  - Feito com o app de teste: o app aberto troca em menos de 2 s (pelo dconf e pelo portal GTK, num D-Bus privado) e o de `GDK_BACKEND=x11` abre no tema certo. Com o GIMP 3.0.4 (14/12/2026, sessão oculta, Claro → Moderno Escuro → Grafite): a barra de título do Glove troca na hora, mas o conteúdo do GIMP **não** acompanha — o GIMP 3 desenha com o tema dele (Preferências ▸ Tema do próprio GIMP) e ignora o `gtk-theme` do sistema. Não é falha do mecanismo; acompanhar exigiria gravar o esquema de cores no `gimprc` do usuário, o que fica para decisão do usuário.
  27/12/2026: fechada assim. O GIMP 3 fica como exceção documentada: ele desenha com o tema próprio dele (Preferências ▸ Tema do GIMP) e não segue o `gtk-theme` do sistema. Gravar no `gimprc` do usuário seria mexer na configuração de um app, fora do escopo.

## 4. Tema Qt com o Kvantum

- [x] 4.1 Teste de viabilidade: extrair o `qt-style-kvantum` do `.deb` numa pasta local (`apt-get download` + `dpkg -x`, sem sudo), gerar um tema mínimo com um botão em SVG com PNG embutido e abrir o `qt6ct` com `QT_PLUGIN_PATH` e `QT_STYLE_OVERRIDE=kvantum` na sessão oculta; verificar pela captura que o botão sai com o desenho do Glove em vários tamanhos. Registrar no design quais elementos ficam como cor lisa.
- [x] 4.2 Gerar `Glove-<id>.kvconfig` e `Glove-<id>.svg` dos seis visuais e o `kvantum.kvconfig` apontando para o visual escolhido; verificar com testes de conteúdo (ids dos elementos que o Kvantum exige, paleta do visual).
- [x] 4.3 Exportar `QT_STYLE_OVERRIDE=kvantum` nos apps abertos pela sessão só com a opção ligada e o plugin do Kvantum presente, sem passar por cima de um valor que já venha do ambiente do usuário; verificar com teste da regra (plugin ausente → não exporta; variável do usuário → mantém).
- [x] 4.4 Seções `[Colors:*]` e `[General] ColorScheme` no `kdeglobals`, preservando as outras seções; verificar com teste de ida e volta num arquivo com fontes e atalhos do KDE.
- [x] 4.5 Na sessão oculta, com o `qt6ct` e o Kvantum local: trocar Claro → Moderno Escuro; verificar pelas capturas que um app aberto depois vem no tema novo e que, sem o plugin, o app abre sem erro no estilo padrão.

## 5. Empacotamento e documentação

- [x] 5.1 Adicionar `qt-style-kvantum` às dependências do `glove-os` em `glove-setup-tool.sh` e a `data/iso/package-lists/glove.list.chroot`; verificar com `./glove-setup-tool.sh glove-os` gerando o `.deb` com a dependência (`dpkg-deb -f … Depends`).
- [x] 5.2 Atualizar a Fase 29 do `docs/PLANO.md` apontando para `openspec/changes/native-app-theming` e marcando os itens; verificar lendo a seção.

## 6. Integração

- [x] 6.1 Teste completo na sessão oculta com HOME de teste partindo de temas de outro ambiente: abrir a sessão, conferir GTK 3, GTK 4 e Qt no visual escolhido; desligar a opção e conferir que a configuração anterior voltou; religar e trocar de visual. Verificar pelas capturas e pelo conteúdo dos arquivos.

## Workflow follow-up

- Publicar como versão do Glove OS (commit + tag) quando os grupos estiverem prontos.
- Arquivar a mudança com `openspec archive native-app-theming` depois de validada no computador do usuário.
