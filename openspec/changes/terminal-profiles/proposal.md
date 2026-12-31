# Perfis do terminal personalizados

Pedido do usuário em 2026-12-31. A fazer depois.

## Por quê

As cores do terminal (Preferências ▸ Terminal) são só os 9 temas prontos de `glove_config::term_themes()`
(Básico, Pro, Homebrew, Oceano, Grama, Novela, Areia Vermelha, Manual, Noite). Não dá para mudar uma cor
de nenhum deles, nem guardar mais de um jeito do terminal, nem levar as cores para outra máquina.

## O que muda

- **O tema escolhido sempre à vista.** A lista mostra qual está em uso, com a sua prévia.
- **Personalizar.** Um botão "Personalizar…" abre o editor das cores do tema escolhido: o fundo, o texto, o
  cursor, a seleção e as 16 cores ANSI, cada uma com o seletor de cor do glove-ui e a prévia ao vivo de um
  terminal de exemplo (um `ls` colorido, um diff, um prompt).
- **Os temas prontos nunca são sobrescritos.** Mudar uma cor de um tema pronto cria uma cópia,
  "<nome> (personalizado)", que passa a ser a escolhida. O original continua na lista do jeito que veio.
  Um personalizado editado de novo muda no próprio lugar.
- **Mais de um perfil.** Os personalizados ficam na lista junto com os prontos e podem ser renomeados,
  duplicados e apagados (um pronto não se apaga). Restaurar um personalizado volta às cores do tema de
  onde ele saiu.
- **Exportar e importar.** Um perfil vira um arquivo (`.glove-term`, TOML com o nome e as cores em hex) e
  um arquivo desses entra na lista. Importar também lê os formatos mais comuns, se não for caro: um
  `.itermcolors` e o esquema do Windows Terminal (JSON).

## Onde fica

- Os personalizados em `~/.config/glove/terminal-themes/<id>.toml`. O `terminal_theme` do `config.toml`
  aponta para um id pronto ou para um personalizado (`custom:<id>`).
- `glove_config::term_theme(id)` lê os personalizados também, para o Terminal e o terminal do Glove Code
  usarem as mesmas cores sem mudança neles.

## Fora

- Fonte, tamanho, opacidade e cursor já têm controles próprios e continuam onde estão. Se fizer sentido,
  depois eles entram no perfil.
