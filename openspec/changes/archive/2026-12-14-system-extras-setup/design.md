# Design

Fontes em `resources.md`.

## Peças

- **`crates/welcome/src/extras/` (módulos do assistente, testados sem interface)**
  - `system.rs`: lê `/etc/os-release` (família: Debian, Ubuntu e derivados por `ID`/`ID_LIKE`; outros = sem suporte), se há `apt-get`, se é sessão ao vivo (`/run/live/medium` ou `boot=live` em `/proc/cmdline`), o Secure Boot (`/sys/firmware/efi/efivars/SecureBoot-*`, quinto byte = 1) e os pacotes instalados (`dpkg-query -W -f '${Package} ${db:Status-Status}\n'`). Tudo por caminhos com uma raiz trocável (`Root`), para os testes lerem amostras.
  - `hardware.rs`: as placas em `/sys/bus/pci/devices/*/{vendor,class}` — vídeo (classe 0x03): NVIDIA 0x10de, AMD 0x1002; rede sem fio (0x0280): Intel 0x8086, Realtek 0x10ec, Atheros/Qualcomm 0x168c e 0x17cb, Broadcom 0x14e4 — e o fabricante do processador em `/proc/cpuinfo` (`GenuineIntel`, `AuthenticAMD`).
  - `catalog.rs`: as opções (id, nome, frase, pacotes por família, de que depende, se precisa dos repositórios de terceiros, se aparece neste computador).
  - `sources.rs`: a mudança dos repositórios como função pura de texto (deb822 e clássico), idempotente.
  - `plan.rs`: das escolhas para um roteiro de shell único, rodado como administrador: cópia e mudança dos arquivos de repositório, `apt-get update`, um `apt-get install` com `APT::Status-Fd=1` e `DEBIAN_FRONTEND=noninteractive`; marcadores `GLOVE-PART <id> start|ok|fail` para a tela saber em que parte está. E a parte da pessoa (sem senha): `rustup default stable` e `rustup component add rustfmt clippy rust-analyzer`.
- **`glove_ui::admin`** (vem de `crates/prefs/src/admin.rs`, sem mudar o comportamento): o pedido de senha (janela do sistema ou folha) e `run_stream`. As Preferências passam a usar o do kit.
- **`glove-welcome`**: etapas novas, a de instalação e o modo `--extras`. As caixas usam o `checkbox` do kit (que já quebra a linha).
- **Preferências**: o botão em Atualização de Software roda `glove-welcome --extras`.

## Por que um roteiro só

Uma senha, uma transação do apt (dependências resolvidas juntas) e um lugar só para conferir com `bash -n`. A tela lê a saída linha a linha: os marcadores das partes e o `pmstatus` do apt para a barra.

## Ubuntu e derivados

Repositórios pela mesma mudança de texto do Debian, com `universe restricted multiverse` (no Mint já vêm ligados: a opção aparece como instalada); o driver da NVIDIA pelo `ubuntu-drivers install` depois de instalar o `ubuntu-drivers-common`; firmware e microcódigo já vêm no `linux-firmware`, então essas opções não aparecem. No Ubuntu, codecs e linguagens dependem dos repositórios (universe).

## Dependências entre caixas

Marcar uma opção que vem dos repositórios de terceiros marca os repositórios junto; marcar os repositórios marca o que o hardware pede; desmarcar os repositórios desmarca o que depende deles. A suíte do Glove e do Rust marca as ferramentas de compilação.

## Quem julga

- Os testes de unidade com amostras de arquivos reais de cada sistema (não geradas pelo código novo).
- `bash -n`/`shellcheck` sobre o roteiro.
- A sessão oculta com `GLOVE_TEST=1`, que troca o `sudo` por um simulador que lê o roteiro e devolve os marcadores com pausas.
- A instalação de verdade: o usuário, no computador dele.

## Riscos

- Driver da NVIDIA com Secure Boot: aviso na própria opção.
- Pacotes que pedem perguntas (licenças): `DEBIAN_FRONTEND=noninteractive`; nenhum pacote do catálogo pede aceite de licença (o `ttf-mscorefonts-installer` fica fora).
- Espaço em disco: a frase da suíte diz o tamanho aproximado.
