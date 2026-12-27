## Context

`crates/info/src/main.rs` monta cada seção como uma lista de (rótulo, valor), lida de /proc, /sys e de alguns
comandos. Não rola: o que passa do fim da janela some. O catálogo dos extras fica em
`crates/welcome/src/extras/catalog.rs` (`Id`, `Screen`, os pacotes de cada item, `shown`, `needs_repos`), com o
plano de instalação em `plan.rs` e a detecção em `system.rs`.

O que a máquina do usuário oferece (22/12/2026): `nvidia-smi`, `vulkaninfo`, `lscpu`, `nmcli`, `wpctl`, o hwmon
(`nvme`, `coretemp`, `iwlwifi`), o EDID em `/sys/class/drm/card*-*/edid`, `/sys/firmware/efi`, o adaptador
Bluetooth `hci0`. Não há `glxinfo`, `sensors`, `bluetoothctl`, `pactl` nem `upower`.

## Decisions

### As seções e de onde vem cada dado (Linux)

- **Hardware**: o modelo e a placa-mãe (DMI), o processador, a arquitetura, os núcleos, a velocidade máxima e a
  de agora, os caches e a virtualização (`lscpu` com `LC_ALL=C`), o firmware com a data, o modo de inicialização
  (UEFI ou BIOS legado) e o Secure Boot (a variável `SecureBoot-8be4df61-…` em efivars).
- **Memória**: total, em uso, disponível, em cache e swap.
- **Gráficos**, uma placa por bloco (`/sys/class/drm/cardN`): o nome (o do `nvidia-smi`, ou o do `lspci -s`), o
  driver (o módulo) e a versão (`/sys/module/nvidia/version`, ou o Mesa pelo `vulkaninfo`), o pacote do driver
  (`dpkg-query`), a memória de vídeo, o Vulkan, a conexão PCIe (`current_link_speed` e `current_link_width`), a
  temperatura, o consumo e a ventoinha (`nvidia-smi` ou o hwmon da placa), a VBIOS, e a sincronia explícita
  (`explicit_sync`, escrita pelo compositor em glove-outputs).
- **Monitores** (nova), um por conector ligado: o nome e o fabricante pelo EDID (descritor 0xFC e o código PNP),
  o ano, o tamanho em polegadas, a resolução e a frequência em uso, a nativa, a escala, a taxa variável e se é o
  principal (glove-outputs).
- **Armazenamento**, um disco por bloco (`lsblk -J -b`): o modelo, a capacidade, o tipo (SSD NVMe, SSD, HD,
  pendrive), a conexão e as partições com o sistema de arquivos, o nome, onde estão montadas e o uso.
- **Rede**, uma interface por bloco: Wi-Fi ou cabo, o estado, a velocidade, o IPv4 e o IPv6, o MAC, o driver; no
  Wi-Fi, a rede, o sinal e a frequência; o gateway e o DNS (`nmcli -t dev show`).
- **Bluetooth** (nova): o adaptador, se está ligado (rfkill) e os aparelhos pareados (org.bluez pelo `busctl`).
- **USB**: os aparelhos, sem os hubs raiz.
- **Áudio**: as placas, a saída e a entrada padrão (`wpctl inspect`), o volume em porcentagem e o servidor de som.
- **Entrada** (nova): os teclados, os mouses e touchpads e os controles (`/proc/bus/input/devices`).
- **Sensores** (nova): as temperaturas e as ventoinhas do hwmon, com o nome de cada uma.
- **Energia** (nova): as baterias (carga, estado, saúde pela capacidade original, ciclos) e a tomada.
- **Software**: o sistema, a base, o kernel, a sessão, o Xwayland, o Mesa, os pacotes instalados, o nome do
  computador, o usuário e há quanto tempo está ligado.

O BSD fica com as oito seções de hoje (`glove_config::sys`).

### A área de detalhes rola

`Ui::scroll_area` com as linhas fora da vista puladas. A altura total vem da lista da seção.

### Os dados são lidos uma vez por seção

Como hoje (o cache por seção, Atualizar com Ctrl+R). Os comandos lentos (`vulkaninfo`, `nvidia-smi`, `nmcli`)
só rodam quando a seção é aberta.

### As ações saem do catálogo do Bem-vindo (fase 2)

O catálogo, a detecção e o plano vão para `crates/extras` (biblioteca). O Bem-vindo e o Informações do Sistema usam
o mesmo crate, com a mesma janela de instalação. Cada item diz a que seção do Informações do Sistema pertence.

### O driver NVIDIA mais recente pelo repositório da NVIDIA (fase 3)

Conferido em 22/12/2026 em developer.download.nvidia.com/compute/cuda/repos: o `debian13` tem só as séries 590 a
620, sem as placas Pascal (a NVIDIA tirou Maxwell, Pascal e Volta na 590). O `debian12` tem a série 580 inteira
(até a 580.196.11) e os pacotes `nvidia-driver-pinning-580`. Por isso:

- Pascal e mais antigas que a 580 ainda suporta: o repositório `debian12` e a série 580, fixada. O módulo é o
  fechado (`nvidia-kernel-dkms`), porque o aberto não roda na Pascal.
- Turing e mais novas: o repositório `debian13` e a série mais nova.
- A fixação vale só para os pacotes da NVIDIA (um arquivo em `/etc/apt/preferences.d`). O resto do sistema
  continua no estável.
- O `.run` do site não é usado: ele briga com o apt, quebra numa atualização do kernel e é difícil de desfazer.

Conferido em 22/12/2026: o `debian12` é assinado com a chave de 2022, ligada por SHA1, que o apt do Debian 13
(sqv) recusa desde 01/02/2026. A regra é do sistema todo; com o usuário ficou decidido estendê-la (só a data do
`sha1.second_preimage_resistance`, para 2030) enquanto o driver da NVIDIA estiver ligado, e tirar ao voltar. O
`debian13` tem a chave nova (2025). Simulado sem root (apt com Dir próprio): 580.196.11 com i386, 13 pacotes do 550
saem, nenhum pacote fora do driver vem do repositório da NVIDIA.

A proteção contra tela preta: antes da troca, o Glove guarda a lista dos pacotes NVIDIA de agora. Um serviço de
uma vez confere, no próximo boot, se a sessão gráfica abriu. Se não abriu, ele volta ao driver anterior.

## Risks

- Os pacotes do `debian12` num Debian 13: o módulo é compilado no kernel do sistema (DKMS), mas a combinação não é
  oficial. A fase 3 precisa ser testada na máquina do usuário antes de ir para a ISO.
- `nvidia-smi` e `vulkaninfo` podem demorar (até 1 s): só rodam ao abrir Gráficos.
