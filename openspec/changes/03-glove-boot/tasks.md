## Tarefas

- [x] 1. `glove-art grub <pasta>`: theme.txt, o fundo, a luva, os ícones por classe e as nove
  partes do realce; teste que confere os arquivos e os tamanhos.
- [x] 2. O tema gerado em `data/grub/theme`, levado pelo pacote glove-os a
  `/usr/share/glove-os/grub-theme`.
- [x] 3. `grub-theme`: a instalação em `/boot/grub/themes/glove-os` com as fontes, sem refazer o
  menu quando nada mudou, e `remove`; o postinst e o postrm o usam.
- [x] 4. `glove-os.cfg`: o `GRUB_THEME` e o modo de 1920x1080, só quando o tema existe e nada
  foi escolhido.
- [x] 5. Testado na VM (27/12/2026): o menu com o tema (a captura no relato da teste.7), o
  `grub-script-check` do `grub.cfg` e a reinstalação sem mudança, que não refaz o menu.
- [ ] 6. O usuário confere no PC dele, pelo canal Testes, antes do Estável.
