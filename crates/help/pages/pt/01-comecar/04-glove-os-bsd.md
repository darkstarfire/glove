# Glove OS BSD (prévia)
Além do Glove OS de sempre, cada versão traz uma prévia do Glove OS com base BSD: a imagem ao vivo glove-os-bsd-X.Y.Z-amd64.iso, na mesma página de downloads. Ela abre o Glove direto do pendrive ou do DVD, sem instalar nada e sem mexer nos discos do computador.
## Gravar e iniciar
- Grave a imagem num pendrive do mesmo jeito que a do Glove OS: com o Discos (Disco Inicializável…) ou com o comando dd.
- Se a imagem vier em partes (.part00, .part01…), junte antes com: cat glove-os-bsd-X.Y.Z-amd64.iso.part* > glove-os-bsd-X.Y.Z-amd64.iso
- Inicia por UEFI e por BIOS. Da hora em que liga até o Glove aparecer, a tela mostra só a luva sobre o preto, e a luva volta ao desligar.
## Placas de vídeo
- O driver é escolhido sozinho a cada partida: NVIDIA (da GTX 900 em diante, com o driver 580 da própria NVIDIA e aceleração completa), Intel e AMD.
- Sem placa reconhecida (por exemplo, numa máquina virtual), a luva fica na tela e o Glove não abre. Os consoles de texto continuam disponíveis em Ctrl+Alt+F2.
## O sistema ao vivo
- A conta ao vivo é glove, com a senha live, e entra sozinha. O shell é o zsh.
- Tudo o que muda (arquivos, ajustes) fica na memória e some ao desligar.
- Para a imagem ser pequena, o sistema vai comprimido e as ferramentas de desenvolvimento (compilador, cabeçalhos, Python, manuais) ficam de fora, para instalar depois só o que precisar (com sudo pkg install nome-do-pacote, quando o sistema estiver instalado no disco: no sistema ao vivo, o sistema é só de leitura)
- A gravação de tela usa o processador (a base BSD não tem a compressão da placa da NVIDIA): grava rápido e comprime depois de parar.
## Bom saber
- É uma prévia: ainda não há instalador para o disco, e redes sem fio, som e alguns painéis das Preferências ainda não funcionam como no Glove OS de sempre.
- Os avisos de direitos autorais e as licenças do sistema base ficam em /COPYRIGHT e em /usr/local/share/doc/glove/BSD-NOTICES.
