## 1. Confiança (uma versão)

- [x] 1.1 `crates/files/src/trust.rs`: o que é programa (ELF que não é AppImage, `.desktop`), quem é confiado,
  a lista `~/.config/glove/trusted.json` (caminho real, tamanho, data).
- [x] 1.2 A pergunta com "Sempre confiar neste aplicativo"; `open_file` e `mesa::open_paths` passam por ela
  (o binário não vai mais ao `xdg-open`).
- [x] 1.3 Obter Informações: o quadro "Confiar neste aplicativo".
- [x] 1.4 Testes (confiado, arquivo mudado, atalho de app instalado); sessão oculta; Ajuda; inglês.

## 2. O instalador (uma versão)

- [x] 2.1 A janela sem o nome embaixo do ícone e sem Instalar/Fechar; soltar instala; a barra de progresso.
- [x] 2.2 AppImage: só "Abrir sem Instalar"; as categorias de dentro sem as de utilitário.
- [x] 2.3 `.deb`: dpkg-deb -f, a senha, `apt-get install` com o progresso; `.rpm` pelo `alien`.
- [x] 2.4 O dois cliques num `.deb`/`.rpm` abre o instalador; o tipo registrado para "Abrir com".
- [x] 2.5 Testes; sessão oculta; Ajuda; inglês.

## 3. Desinstalar (uma versão)

- [ ] 3.1 `glove-files --uninstall`: de onde é o app (AppImage do Glove, Flatpak, pacote), a pergunta, a senha,
  a simulação do apt (não tira o glove nem essenciais), o progresso.
- [ ] 3.2 Todos os Apps: o menu do botão direito com "Excluir" (não nos apps do Glove).
- [ ] 3.3 Todos os Apps no modo de edição: a Lixeira no alto ao arrastar; soltar desinstala.
- [ ] 3.4 Testes; sessão oculta; Ajuda; inglês.

## 4. O resto da auditoria (uma versão ou mais)

- [ ] 4.1 A CPU do compositor com a tela parada (sem terminal nem navegador animando).
- [ ] 4.2 Um erro (panic) numa parte do compositor não derruba a sessão inteira.
- [ ] 4.3 Revisão dos apps grandes: Editor, Mail, Navegador.
