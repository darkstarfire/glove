# Tarefas: perfis do terminal

- [ ] `glove_config`: o formato do perfil personalizado (TOML, cores em hex), ler e gravar em
      `~/.config/glove/terminal-themes/`, `term_themes()` com os prontos e os personalizados, e
      `term_theme("custom:<id>")`.
- [ ] Preferências ▸ Terminal: o tema em uso marcado e com a prévia; os personalizados na lista, abaixo de um
      separador.
- [ ] Editor das cores (numa janela própria): fundo, texto, cursor, seleção e as 16 cores ANSI, com a prévia
      ao vivo; Enter grava, Esc cancela.
- [ ] Editar um pronto cria "<nome> (personalizado)" e o escolhe; o pronto nunca muda.
- [ ] Renomear, duplicar, apagar e restaurar um personalizado.
- [ ] Exportar (`.glove-term`) e importar (`.glove-term`, `.itermcolors`, Windows Terminal), pelo seletor de
      arquivos do Glove.
- [ ] O Terminal e o terminal do Glove Code trocam as cores na hora, quando o perfil em uso é editado.
- [ ] Testes: ida e volta do formato, importar os dois formatos de fora, um pronto que não muda.
- [ ] Documentação na Ajuda do Glove.
