# Proposal

## Why

Depois de instalar o Glove OS, quem precisa de driver de vídeo da NVIDIA, de firmware de Wi-Fi, de codecs de áudio e vídeo ou de ferramentas para programar tem de descobrir sozinho quais repositórios ligar e quais pacotes instalar, pelo terminal. O assistente de primeiro uso já guia o teclado, o fuso e a aparência; ele pode guiar também essa parte, com caixas para marcar, e a mesma tela deve poder ser aberta de novo pelas Preferências a qualquer momento.

## What Changes

- O assistente de primeiro uso (`glove-welcome`) ganha duas etapas antes de "Tudo pronto":
  - **Drivers e codecs**: ligar os repositórios que permitem drivers e firmwares de terceiros (no Debian, os componentes `contrib`, `non-free` e `non-free-firmware`; no Ubuntu, `restricted` e `multiverse`); instalar os firmwares e drivers que o computador pede, achados pelo hardware (vídeo NVIDIA e AMD, Wi-Fi Intel, Realtek, Atheros e Broadcom, microcódigo do processador); instalar os codecs de áudio e vídeo.
  - **Desenvolvimento**: ferramentas de compilação (`build-essential`, `make`, `cmake`, `ninja-build`, `meson`, `pkg-config`, `gdb`), Git e SSH; caixas por linguagem (Python, Node.js, PHP, Java, Go, Ruby), cada uma com o que a linguagem precisa para trabalhar; e a caixa "Quer instalar a suíte de desenvolvimento do Glove e do Rust?", que instala o `rustup` com o Rust estável (com `rustfmt`, `clippy` e `rust-analyzer`) e as bibliotecas que o Glove usa para compilar.
- Uma etapa **Instalando** roda tudo o que foi marcado com uma única senha de administrador, mostra o andamento e o resultado de cada parte, e deixa tentar de novo o que falhou.
- `glove-welcome --extras` abre só essas etapas. **Preferências ▸ Atualização de Software** ganha o botão **Drivers, Codecs e Ferramentas…**, que abre essa tela depois da instalação, quantas vezes a pessoa quiser.
- O que já está instalado aparece marcado e desabilitado ("Instalado"); o que o computador não tem (sem placa NVIDIA, por exemplo) não aparece.
- A tela de senha e o comando com `sudo` saem das Preferências para o glove-ui (`glove_ui::admin`), para o assistente usar o mesmo componente.
- A Ajuda do Glove ganha a página da tela, e a página das Preferências cita o botão.

## Capabilities

### New Capabilities
- `system-extras`: escolher e instalar, no primeiro uso ou depois pelas Preferências, repositórios de terceiros, drivers, firmwares, codecs, ferramentas de desenvolvimento, linguagens e a suíte de desenvolvimento do Glove e do Rust.

### Modified Capabilities
(nenhuma)

## Fora do escopo

- Sistemas que não usam o APT (Fedora, Arch, openSUSE…): a tela diz que essas etapas são para sistemas Debian e Ubuntu e não oferece nada.
- A sessão ao vivo do pendrive: lá as etapas ficam escondidas, com o aviso de que valem depois de instalar.
- Linguagens fora dos repositórios do sistema (.NET, versões mais novas do Node.js por repositórios de terceiros): só os pacotes do Debian/Ubuntu.
- Baixar o código do Glove: a suíte instala o necessário para compilar, não clona o repositório.
- Assinar módulos para o Secure Boot: com o Secure Boot ligado, a tela avisa que o driver da NVIDIA pode não carregar e aponta a página do Debian.
- Remover o que foi instalado pela tela (isso fica com a Central de Apps).

## Pronto quando

- Testes de unidade cobrem: a leitura do sistema (`/etc/os-release`), do hardware (`/sys/bus/pci`, `/proc/cpuinfo`) e do Secure Boot, com amostras de Debian, Ubuntu, Mint e Fedora e de placas NVIDIA, AMD, Intel, Realtek e Broadcom; a lista de pacotes de cada escolha; a mudança nos arquivos de repositórios (formato deb822 e `sources.list` clássico), que é idempotente, guarda cópia e não mexe em outras linhas.
- O roteiro gerado passa no `bash -n` (e no `shellcheck`, se estiver instalado) em todas as combinações dos testes.
- Na sessão oculta, com `GLOVE_TEST=1` (nada é instalado de verdade): as duas etapas e a de instalação nos temas claro e moderno escuro, o `--extras` e o botão nas Preferências; o andamento simulado chega ao fim e mostra o resultado de cada parte.
- Todos os textos novos com tradução em inglês; a Ajuda com a página nova; os testes de todos os pacotes passando.
- A instalação real (com senha) é conferida pelo usuário no computador dele: a sessão de testes não tem senha de administrador.

## Impact

- `crates/welcome` (etapas novas, o modo `--extras` e o módulo `extras`: leitura do sistema, catálogo, plano e roteiro), `crates/prefs` (botão; `admin.rs` vai para o glove-ui), `ui/crates/ui` (`admin`), `crates/help/pages`, `locales/en.po`, `docs/PLANO.md`.
- Nenhuma dependência nova de compilação; em tempo de execução usa `sudo`, `apt-get` e, para a suíte, o pacote `rustup` do sistema.
