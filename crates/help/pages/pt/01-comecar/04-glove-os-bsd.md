# Glove OS BSD
Além do Glove OS de sempre, cada versão traz o Glove OS com base BSD: a imagem glove-os-bsd-X.Y.Z-amd64.iso, na mesma página de downloads. Ela abre o Glove direto do pendrive ou do DVD, sem mexer nos discos, e instala o sistema no computador quando você quiser.
## Gravar e iniciar
- Grave a imagem num pendrive do mesmo jeito que a do Glove OS: com o Discos (Disco Inicializável…) ou com o comando dd.
- Se a imagem vier em partes (.part00, .part01…), junte antes com: cat glove-os-bsd-X.Y.Z-amd64.iso.part* > glove-os-bsd-X.Y.Z-amd64.iso
- Inicia por UEFI e por BIOS. Da hora em que liga até o Glove aparecer, a tela mostra só a luva sobre o preto, e a luva volta ao desligar.
## Instalar no computador
- O instalador abre sozinho ao entrar no sistema ao vivo e fica na Busca Rápida (Instalar o Glove OS). Os passos são os mesmos do Glove OS de sempre: idioma e teclado, fuso horário, disco, a sua conta e a aparência.
- O disco pode ser usado inteiro ou dividido com outro sistema (no espaço livre ou numa partição escolhida). Ao lado de outro sistema, o computador precisa iniciar por UEFI e ter uma partição EFI.
- O sistema é instalado em ZFS, o formato de disco do próprio BSD: tudo comprimido e conferido contra erros, com o sistema separado das pastas pessoais. A partida usa o carregador do próprio sistema, sem GRUB.
- Depois de instalar, a tela de login do Glove abre a cada partida. A sua conta é de administrador: o que pede permissão usa a sua senha.
## Placas de vídeo
- O driver é escolhido sozinho a cada partida: NVIDIA (da GTX 900 em diante, com o driver 580 da própria NVIDIA e aceleração completa), Intel e AMD.
- Sem placa reconhecida (por exemplo, numa máquina virtual), a luva fica na tela e o Glove não abre. Os consoles de texto continuam disponíveis em Ctrl+Alt+F2.
## Rede
- A rede a cabo conecta sozinha.
- O Wi-Fi aparece no menu da barra e em Preferências > Rede, com as redes por perto, a senha e as redes guardadas. A imagem traz o firmware das placas Wi-Fi que o sistema reconhece (Intel, Realtek, MediaTek e Qualcomm).
## Atualizações e programas
- Preferências > Atualização de Software busca tudo numa lista só, sem pedir senha: o Glove (pelo repositório do próprio Glove), os pacotes (pelo pkg, o gerenciador de pacotes do BSD) e as correções do sistema base (pelo freebsd-update). Aplicar Atualizações instala tudo com a sua senha.
- Drivers, Codecs e Ferramentas (no mesmo painel) instala pelo pkg o compilador e os cabeçalhos do sistema base, Git, Python, Node.js, PHP, Java, Go, Ruby, Rust, os codecs do GStreamer e o microcódigo do processador. O compilador volta do conjunto oficial do sistema base, conferido pela assinatura dele, e recebe as correções logo em seguida.
- A Central de Apps procura e instala os programas do pkg (mais de 30 mil pacotes do FreeBSD).
## Preferências
- Som: as placas de som do sistema (OSS, o som do próprio FreeBSD) aparecem em Saída e Entrada; escolher uma faz dela a placa que toca e grava. O volume, o mudo e as teclas de volume funcionam sem senha.
- Data e Hora: hora automática (pelo ntpd do sistema), data e hora à mão e o fuso horário (pelo tzsetup). Cada mudança pede a senha de administrador.
- Contas: a senha muda pelo passwd, como sempre. O nome e a imagem pedem a senha de administrador: a imagem vai também para a tela de login (em /var/db/glove/faces).
- Itens de Início > Serviços: os serviços do rc.d instalados (impressão, Bluetooth do sistema, SSH, Samba, servidores web, bancos de dados) ligam e desligam agora e nas próximas partidas.
- Compartilhamento: o nome do computador (o hostname do rc.conf) e a Sessão Remota (SSH), arquivos (Samba) e impressoras, ligados pelo rc.d.
- Segurança > Firewall: liga o ipfw do sistema com as regras de estação de trabalho (bloqueia o que chega de fora, deixa passar o que este computador abre). O SSH e o Samba ligados no Compartilhamento continuam acessíveis.
- Disco de Inicialização: as opções de partida do firmware (UEFI), lidas a cada partida; Reiniciar Nele e Usar Sempre pedem a senha.
- Economizador de Energia: a bateria vem do ACPI do sistema; o brilho da tela muda pelas teclas e pelo menu (backlight do FreeBSD).
- Fala: as vozes do speech-dispatcher com o eSpeak NG.
- Bluetooth: liga e desliga o adaptador USB, procura aparelhos por perto, pareia, conecta, desconecta e esquece, sem pedir senha nas contas de administrador. Mouses e teclados passam a funcionar na sessão (pelo bthidd); fones e caixas de som passam a tocar o som do sistema (pelo virtual_oss). O pareamento é o clássico, por PIN (0000, que a maioria dos aparelhos aceita): deixe o aparelho em modo de pareamento antes de Parear. Aparelhos só Bluetooth LE (alguns mouses e teclados novos) ainda não funcionam no FreeBSD.
## Pendrives e discos
- Pendrives, cartões de memória e discos USB montam sozinhos ao conectar (e os que já estavam conectados, ao entrar na sessão), em /media/sua-conta/nome-do-volume, e aparecem na mesa e no Arquivos. Funcionam FAT, exFAT, NTFS, Ext4, UFS e CDs e DVDs. Ejetar (na mesa, no Arquivos ou no Utilitário de Disco) desmonta tudo e solta o aparelho. Nada disso pede senha.
- Utilitário de Disco: mostra os discos, as partições e os volumes lidos do próprio FreeBSD (GEOM), monta, desmonta, ejeta, formata (UFS, FAT32, exFAT, NTFS ou Ext4, e o disco inteiro em GPT ou MBR), cria, apaga e muda partições, verifica e conserta volumes, aumenta volumes UFS e aumenta ou diminui Ext4 e NTFS, e cria pendrives inicializáveis. O que muda um disco pede a senha de administrador uma vez. Os discos internos montam pelo Utilitário de Disco, também com a senha. A Saúde do Disco (SMART, pelo smartctl) mostra o estado, a temperatura, o tempo ligado, os setores ruins e, nos SSDs NVMe, o desgaste e os avisos do próprio disco, e começa o teste rápido do disco, sem senha; discos virtuais e a maioria dos pendrives não têm SMART.
## O sistema ao vivo
- A conta ao vivo é glove, com a senha live, e entra sozinha. O shell é o zsh.
- Tudo o que muda (arquivos, ajustes) fica na memória e some ao desligar.
- Para a imagem ser pequena, o sistema vai comprimido e as ferramentas de desenvolvimento (compilador, cabeçalhos, Python, manuais) ficam de fora, para instalar depois só o que precisar, em Drivers, Codecs e Ferramentas ou com sudo pkg install nome-do-pacote, no sistema instalado (no sistema ao vivo, o sistema é só de leitura).
- Sobre Este Computador, Informações do Sistema e o Monitor de Atividade mostram o processador, a memória, as placas, os discos e os processos, lidos do próprio sistema.
- A gravação de tela usa o processador (a base BSD não tem a compressão da placa da NVIDIA): grava rápido e comprime depois de parar.
## Bom saber
- Os avisos de direitos autorais e as licenças do sistema base ficam em /COPYRIGHT e em /usr/local/share/doc/glove/BSD-NOTICES.
