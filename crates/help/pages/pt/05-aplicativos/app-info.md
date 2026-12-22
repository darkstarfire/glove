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

Os dados são lidos quando a seção é aberta. Arquivo ▸ Atualizar (Ctrl+R) lê tudo de novo, por exemplo depois de conectar um pendrive.

## Atalhos

- Ctrl+R: Atualizar.
- Ctrl+W: Fechar.

## Limites

- Fora os drivers, codecs e firmwares, o app só mostra; para os ajustes, use as Preferências.
- Um campo que o sistema não informa aparece com um traço (—). O número de série, em muitos computadores, só é lido pelo administrador.
