## 1. Medição
- [ ] 1.1 Os critérios de pronto como verificações:
      - os testes do gcode no CI novo;
      - na sessão oculta, o mesmo projeto Java e o agente com as configurações de antes;
      - nenhuma dependência do `glove` no `crates/code` (`cargo tree`);
      - a lista de verificação no GNOME.

## 2. Levantamento
- [ ] 2.1 Tudo o que o gcode usa do Glove, com a alternativa fora dele:
      - o menu da barra;
      - os diálogos;
      - o Finder e o chaveiro;
      - o multicall;
      - a Ajuda;
      - os caminhos e o nome dos sockets.

## 3. Separar
- [ ] 3.1 O `glove-term` vai para o glove-ui (versão do kit), e o Glove e o gcode passam a usá-lo de lá.
- [ ] 3.2 O repositório novo: o histórico de `crates/code` (git filter-repo), o glove-ui como submódulo, o
      Cargo.toml próprio e as páginas da Ajuda do gcode.

## 4. CI e pacotes
- [ ] 4.1 O CI do repositório novo: compilar, os testes, o `.deb` no apt do Glove, e o AppImage ou o Flatpak.

## 5. O Glove recebe o gcode de fora
- [ ] 5.1 O `glove` sem o `crates/code`, e o gcode pelo pacote ou pelo submódulo, com o mesmo comando, ícone e
      Ajuda. Verificar na sessão oculta e publicar a versão do Glove OS.

## 6. Rodar fora do Glove
- [ ] 6.1 A barra de menus dentro da janela (no glove-ui, quando não há o canal dos menus do Glove), os
      diálogos e a moldura. Testar num GNOME com Wayland e publicar a versão do gcode.
