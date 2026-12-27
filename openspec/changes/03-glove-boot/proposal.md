# Proposta: o menu do GRUB com a cara do Glove

> Revista em 27/12/2026. A versão anterior propunha uma camada de boot própria (gerenciador de
> boot, UKI, Secure Boot). Pelo mesmo motivo do Glove Init (ver 02-glove-init), ela ficou na
> versão barata: o GRUB do Debian continua carregando o sistema, e o Glove só muda o que se vê.

## Por quê

O menu do GRUB era o papel de parede do Glove OS com texto branco por cima. O papel de parede
já tem a luva grande e o nome desenhados, então o menu ficava em cima deles. O usuário pediu um
menu gráfico "como o do OpenCore".

## O que muda

- Um tema do GRUB feito pelo `glove-art grub`:
  - o fundo de ondas do Glove, sem a luva nem o nome;
  - a luva no alto;
  - a lista centralizada, com um ícone por tipo de sistema (a luva para o Glove OS; o disco
    para outro sistema, sem imitar o logo de ninguém; a engrenagem para o UEFI; o chip para o
    memtest);
  - o realce de vidro translúcido;
  - a contagem regressiva em segundos.
- O pacote glove-os instala o tema em `/boot/grub/themes/glove-os` (onde o GRUB sempre lê),
  com as fontes feitas pelo `grub-mkfont` (DejaVu Sans, a mesma da interface), e só refaz o
  menu quando algo mudou.
- O `glove-os.cfg` aponta o `GRUB_THEME` para ele só se o tema existir e se ninguém escolheu
  outro tema, e usa 1920x1080 quando não há um modo escolhido (numa tela 4K, letras e ícones
  ficariam minúsculos).

## Critérios

- Na VM (UEFI), o menu aparece com o fundo, a luva, os ícones, o realce e a contagem.
- O `grub.cfg` gerado passa no `grub-script-check`.
- Sem `grub-mkfont` ou sem a fonte, nada é instalado e o menu fica como antes.
- Remover o pacote tira o tema e refaz o menu.

## Fora de escopo

- Um gerenciador de boot próprio, UKI e Secure Boot.
- Ícones lado a lado: o GRUB só desenha o menu na vertical.
- Ícones para entradas sem classe no Debian (o submenu "Opções avançadas" e a configuração
  do UEFI do 30_uefi-firmware).
