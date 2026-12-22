# Informações do Sistema

O app Informações do Sistema mostra o que o computador tem por dentro: processador, memória, placa de vídeo, discos, rede, aparelhos USB, som e o sistema instalado. Serve para conferir o hardware ou passar os dados a quem vai dar suporte.

## Abrir

- Abra Informações do Sistema pela pasta Utilitários do Arquivos, pela Busca Rápida (Super+espaço) ou pelo botão Mais Informações… do Sobre Este Computador.

## Usar

Clique numa seção à esquerda para ver os detalhes à direita.

- Hardware: modelo do computador, placa-mãe, processador, arquitetura, núcleos, processadores lógicos, velocidade máxima e a de agora, cache, virtualização, firmware com a data, se o computador inicia por UEFI ou BIOS legado, o Secure Boot e o número de série.
- Memória: total, em uso, disponível, em cache e a memória de troca (swap).
- Gráficos: cada placa de vídeo, com o driver e a versão, o pacote do driver, a memória de vídeo, o Vulkan, a conexão PCIe, a temperatura, o consumo, a ventoinha e se há sincronia explícita.
- Monitores: cada monitor, com o nome e o fabricante (lidos do próprio monitor), o ano, o tamanho em polegadas, a resolução em uso e a nativa, a escala, a taxa variável e qual é o principal.
- Armazenamento: cada disco, com o modelo, a capacidade, o tipo (SSD, SSD NVMe, HD, pendrive), a conexão e as partições, com o sistema de arquivos, o nome, onde estão e quanto estão usadas.
- Rede: cada interface (cabo ou Wi-Fi), com o estado, a velocidade, a rede Wi-Fi e o sinal, os endereços IP e MAC, o gateway, o DNS e o driver.
- Bluetooth: o adaptador, se está ligado e os aparelhos pareados.
- USB: os aparelhos conectados.
- Áudio: as placas de som, a saída e a entrada em uso, o volume e o servidor de som.
- Entrada: os teclados, os mouses, os touchpads e os controles de jogo.
- Sensores: as temperaturas e as ventoinhas do processador, dos discos e das outras peças.
- Energia: a bateria (carga, estado, saúde e ciclos) e se o computador está na tomada.
- Software: a versão do Glove OS, o Debian por baixo, o kernel, a sessão, o Xwayland, o Mesa, quantos pacotes estão instalados, o nome do computador, o usuário e há quanto tempo o computador está ligado.

Quando os detalhes não cabem na janela, role a área da direita.

## Drivers, codecs e firmwares

Embaixo de Gráficos, Áudio, Rede, Hardware e Software aparece o que pode ser instalado para aquela peça: o driver de vídeo da NVIDIA ou o firmware da AMD, os codecs de áudio e vídeo, o firmware do Wi-Fi, o microcódigo do processador, os firmwares não livres e os repositórios de terceiros. Só aparece o que o seu computador pede. Cada item mostra “Instalado” ou o botão Instalar…, que abre a instalação numa janela própria e pede a senha de administrador; ao fechar a janela, a seção é lida de novo.

## O driver mais novo da NVIDIA

Com uma placa NVIDIA, Gráficos mostra a origem do driver (Debian ou o repositório da NVIDIA) e oferece o Driver mais novo da NVIDIA, do repositório da própria NVIDIA:

- Placas Maxwell, Pascal e Volta (GeForce GTX 900 e 1000, por exemplo): a série 580, a última que a NVIDIA fez para elas. Ela traz a sincronia explícita, que o driver 550 do Debian não tem. O repositório dessa série é assinado com uma chave antiga (SHA1), que o Debian 13 recusa; enquanto esse driver estiver ligado, o Glove estende essa regra em /etc/crypto-policies/back-ends/apt-sequoia.config.
- Placas Turing e mais novas (GeForce RTX e GTX 16): a série mais nova, com o módulo aberto.
- Só os pacotes do driver vêm da NVIDIA; o resto do sistema continua no Debian. As versões novas da mesma série chegam pela Atualização de Software.
- Antes da troca, o Glove guarda os pacotes do driver de agora. Se o módulo novo não for montado para o kernel, a instalação volta sozinha ao driver do Debian. Depois de reiniciar, se o driver novo não carregar, o Glove volta ao do Debian e reinicia de novo; Gráficos mostra um aviso.
- Reinicie o computador depois de instalar. Para desfazer, Voltar ao Debian… reinstala o driver guardado, sem precisar de internet, e tira o repositório e a regra do SHA1.

## O canal do Debian

Software mostra o canal do Debian: estável, ou estável + backports. Os backports são versões mais novas de alguns pacotes, feitas pelo próprio Debian para a estável.

- Backports do Debian ▸ Ligar…: põe os backports nas fontes. Isso não muda nada sozinho: o apt só usa deles o que for pedido.
- Com eles ligados, Software mostra o kernel Linux, o Mesa, os firmwares e o PipeWire que têm versão mais nova nos backports, com a versão de agora. Usar… instala a dos backports só daquele grupo; Voltar à Estável… volta à da estável. Reinicie o computador depois.
- Com o driver da NVIDIA, um kernel novo só fica se o driver compilar para ele; se não compilar, o kernel da estável continua.
- O kernel novo é testado: o GRUB entra nele uma vez só e continua com o de antes como padrão. Se a tela de entrada do Glove abrir no kernel novo, ele vira o padrão (Software mostra “em teste” até lá). Se ela não abrir em 3 minutos, o computador reinicia; se travar, um reset já cai no kernel de antes. De volta nele, o Glove tira o kernel novo e Software mostra um aviso. Escolher o kernel de antes no GRUB durante o teste conta como falha.
- Voltar à estável no kernel tira os kernels dos backports, até o que está em uso: reinicie logo depois.
- Desligar…: tudo o que veio dos backports volta à estável, e eles saem das fontes.

Os dados são lidos quando a seção é aberta. Arquivo ▸ Atualizar (Ctrl+R) lê tudo de novo, por exemplo depois de conectar um pendrive.

## Atalhos

- Ctrl+R: Atualizar.
- Ctrl+W: Fechar.

## Limites

- Fora os drivers, codecs e firmwares, o app só mostra; para os ajustes, use as Preferências.
- Um campo que o sistema não informa aparece com um traço (—). O número de série, em muitos computadores, só é lido pelo administrador.
