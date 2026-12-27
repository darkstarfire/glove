## 1. Mais informações (uma versão)

- [x] 1.1 "Mais Informações…" (Sobre Este Computador) abre o Informações do Sistema.
- [x] 1.2 A área de detalhes rola.
- [x] 1.3 Hardware: placa-mãe, arquitetura, velocidade de agora, caches, virtualização, data do firmware, UEFI e
  Secure Boot.
- [x] 1.4 Memória: em uso.
- [x] 1.5 Gráficos: uma placa por bloco, com o driver, a versão, o pacote, a memória de vídeo, o Vulkan, o PCIe,
  a temperatura, o consumo, a ventoinha, a VBIOS e a sincronia explícita (`OutputsInfo::explicit_sync`).
- [x] 1.6 Monitores (nova): o EDID (nome, fabricante, ano, polegadas) e glove-outputs.
- [x] 1.7 Armazenamento: um disco por bloco, com o tipo, a conexão e as partições.
- [x] 1.8 Rede: o tipo, a velocidade, o IPv6, o driver, o Wi-Fi, o gateway e o DNS.
- [x] 1.9 Bluetooth (nova), Entrada (nova), Sensores (nova), Energia (nova).
- [x] 1.10 USB sem os hubs raiz; Áudio com a saída e a entrada padrão, o volume em % e o servidor de som.
- [x] 1.11 Software: a sessão, o Xwayland, o Mesa e os pacotes instalados.
- [x] 1.12 Testes das leituras (EDID, PCIe, lsblk, input devices, hwmon) com dados de exemplo; Ajuda; inglês.

## 2. Ações por seção (uma versão)

- [x] 2.1 O catálogo, a detecção e o plano ficam no `glove-welcome` (biblioteca, `pub mod extras`); o
  Informações do Sistema usa dali e instala por `glove-welcome --install CHAVE`, numa janela própria.
- [x] 2.2 Cada item com a seção dele: Gráficos (NVIDIA, AMD, codecs de vídeo), Áudio (codecs), Rede (Wi-Fi),
  Hardware (microcódigo, firmwares), Software (repositórios de terceiros).
- [x] 2.3 O bloco de ações embaixo da seção: "Instalado" ou "Instalar…"; a instalação numa janela própria.
- [x] 2.4 Preferências ▸ Atualização de Software: "Drivers e Codecs…" abre o Informações do Sistema em
  Gráficos (`glove-info --section graphics`); "Ferramentas para Programar…" abre `glove-welcome --developer`.
- [x] 2.5 Ajuda; inglês.

## 3. O driver NVIDIA mais recente (uma versão)

- [x] 3.1 A série de cada placa (pelo PCI ID: Pascal e mais antigas na 580; Turing em diante na mais nova).
- [x] 3.2 Instalar (o `debian12` precisa da regra do SHA1 estendida em
  /etc/crypto-policies/back-ends/apt-sequoia.config: o apt do Debian 13 recusa a chave dele; decidido com o usuário): o repositório e a chave da NVIDIA, a fixação só dos pacotes dela, o driver com o DKMS e a
  parte de 32 bits; pedir para reiniciar.
- [x] 3.3 Gráficos mostra a origem do driver (Debian ou NVIDIA) e a versão disponível.
- [x] 3.4 "Voltar ao driver do Debian": tira o repositório e a fixação e reinstala o driver do Debian.
- [x] 3.5 A proteção contra tela preta: a lista guardada e o serviço que volta ao driver anterior.
- [x] 3.6 Testado na GTX 1080 do usuário: a sincronia explícita liga e as fases 4 e 5 de "games" funcionam.
  - 2026-12-22: o 580.196.11 instalado pelo Informações do Sistema carrega na partida (v0.15.194: o link do glx-alternative-nvidia saiu) e a sessão do Glove sobe com `explicit_sync = true`. A tela de entrada ficava no modo texto (o nvidia-drm do 580 tomava o console no meio da troca do greetd para o vt 7): corrigido na v0.15.195. Falta conferir as fases 4 e 5 de "games" com o 580.
  27/12/2026, na GTX 1080 com o 580.196.11: a sessão sobe com `explicit_sync = true` e o log diz "sincronia explícita: ligada"; o mpv em tela cheia usa o `wp_linux_drm_syncobj` (105 pontos de aquisição em 2 s); o vkcube com MangoHud fica em 16,67 ms por quadro. Fase 4 de "games" ok. A fase 5 (scanout direto) é conferida em games 5.4.

## 4. O canal do Debian (uma versão)

- [x] 4.1 Software: estável ou estável + backports, e "Usar"/"Voltar à estável" por grupo (kernel, Mesa,
  firmwares, PipeWire); o kernel novo com o driver da NVIDIA só fica se o módulo compilar; Desligar volta tudo.
- [x] 4.2 O kernel novo dos backports é testado pelo GRUB: entra uma vez (grub-reboot) e só vira o padrão
  quando a tela de entrada do Glove fica de pé nele (glove-kernel-check); se não, volta ao de antes.
