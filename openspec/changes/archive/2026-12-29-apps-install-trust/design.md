## Context

- O Arquivos abre tudo por `open_file` (`crates/files/src/main.rs`) e, pela mesa, por `mesa::open_paths`. Sem
  app padrão para o tipo, cai no `xdg-open`; para `application/x-executable` ele escolhe o navegador.
- Desde a 0.15.201, `mesa::trusted_launcher` confia num `.desktop` de uma pasta de apps instalados ou marcado
  executável pelo dono; os outros perguntam (`ask_launcher`).
- A janela do AppImage é `crates/files/src/appimage.rs` (`glove-files --appimage`).
- A senha e o progresso do apt: `glove_ui::admin::{Prompt, run_stream, apt_progress}` (o mesmo do Bem-vindo e
  do Informações do Sistema).
- O Todos os Apps é `crates/compositor/src/grade.rs`; cada app vem de um `.desktop` (`search/mod.rs`,
  `parse_desktop`), e `utility` (as categorias System, Utility, Settings ou Monitor) o põe na pasta Utilitários.

## Decisions

### Quem é confiado

- **Atalho `.desktop`**: o de uma pasta de apps instalados, ou o marcado executável pelo dono (o "Permitir
  executar" do GNOME; o Steam já cria os dele assim). Confiar = ligar o bit de execução; desconfiar = desligar.
- **Binário** (começa por `\x7fELF` e não é AppImage): o executável dentro de `/usr`, `/opt` ou `/snap`,
  ou um que está na lista dos confiados. A lista é `~/.config/glove/trusted.json`, cada item com o caminho
  real, o tamanho e a data de modificação: se o arquivo muda (outra versão baixada com o mesmo nome), deixa de
  ser confiado e pergunta de novo. Binário sem o bit de execução ganha o bit ao rodar.
- A pergunta (janela própria): o nome, o caminho ou o comando, "Abra só se você confia de onde ele veio", o quadro
  "Sempre confiar neste aplicativo" e Cancelar / Abrir. Abrir sem o quadro roda uma vez; com o quadro, marca.
- Obter Informações, para um binário ou atalho: o quadro "Confiar neste aplicativo" (marcar / desmarcar). Para
  um atalho de app instalado, o quadro aparece marcado e apagado (não depende do usuário).

### O instalador

- Uma janela só (`glove-files --install ARQUIVO`), pelo tipo do arquivo: AppImage, `.deb`, `.rpm`. O topo
  diz "Instalar “Nome”"; embaixo o ícone, a seta e a pasta Aplicativos. Sem o nome embaixo do ícone.
- **Soltar** o ícone na pasta instala. Durante a instalação, a seta dá lugar à barra de progresso (o
  `ui.progress`, a mesma da Atualização de Software) com o que está sendo feito; no fim, "Instalado" e o app já
  aparece no Todos os Apps. Erro: a mensagem e o ícone volta para o lugar.
- **AppImage**: copia para Aplicativos (o progresso é a cópia), sem senha. O único botão é "Abrir sem Instalar"
  (some depois de instalar; aí o botão é "Abrir"). O atalho escrito leva as categorias do `.desktop` de dentro
  do AppImage, sem System, Utility, Settings e Monitor: o app fica fora das pastas.
- **.deb**: o nome, a versão e a descrição pelo `dpkg-deb -f`; a senha uma vez; `apt-get install ./arquivo.deb`
  (com as dependências do repositório), com `APT::Status-Fd` para a barra. O arquivo é copiado antes para uma
  pasta da sessão legível pelo `_apt`.
- **.rpm**: o mesmo, convertido antes pelo `alien --to-deb` (instalado antes, se faltar, no mesmo script).
  A janela avisa que um pacote de outra distribuição pode não funcionar.
- Sem botões além de "Abrir sem Instalar" (só AppImage). Esc ou o botão vermelho fecham, mas não no meio da
  instalação.

### Desinstalar

- `glove-files --uninstall ARQUIVO.desktop`: a pergunta ("Excluir “Nome”?", com o que vai sair), depois a senha
  quando precisa, e o progresso, na mesma janela do instalador.
- De onde é o app: um AppImage instalado pelo Glove (`X-Glove-AppImage=`) apaga o arquivo, o ícone e o
  atalho (sem senha); Flatpak (`/var/lib/flatpak/exports` com senha, `~/.local/share/flatpak` sem) pelo
  `flatpak uninstall`; o resto pelo `dpkg -S` do `.desktop` e `apt-get remove` do pacote (com senha). Um
  pacote que tiraria o `glove` ou um pacote essencial não sai (o apt é rodado antes em simulação, `-s`).
- Os apps do próprio Glove (`glove_id`) não mostram "Excluir".
- No Todos os Apps: o botão direito num app abre um menu com "Excluir"; no modo de edição, ao arrastar um app,
  aparece a Lixeira no alto (perto da barra de menus); soltar nela chama o mesmo `--uninstall`. Quando o app sai,
  o Todos os Apps relê a lista.

## Risks

- `.deb` e `.rpm` rodam scripts como administrador: só depois da senha, e a janela diz de onde veio o arquivo.
- `alien` pode gerar um pacote que não instala: aparece o erro do apt, nada fica pela metade (o apt desfaz).
