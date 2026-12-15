# Recursos

Endereços conferidos em 14/12/2026.

## Debian

- Repositórios e componentes (`main`, `contrib`, `non-free`, `non-free-firmware`; formatos `sources.list` e deb822): https://wiki.debian.org/SourcesList
- Firmware (o componente `non-free-firmware` desde o Debian 12; pacotes `firmware-*`): https://wiki.debian.org/Firmware
- Driver da NVIDIA (`nvidia-driver`, cabeçalhos do kernel, Secure Boot): https://wiki.debian.org/NvidiaGraphicsDrivers
- Codecs (GStreamer, `libavcodec-extra`): https://wiki.debian.org/Multimedia
- Pacotes do Debian 13 (trixie) usados, todos conferidos em https://packages.debian.org/trixie/<nome>: `firmware-linux-nonfree`, `firmware-misc-nonfree`, `firmware-iwlwifi`, `firmware-realtek`, `firmware-atheros`, `firmware-amd-graphics`, `intel-microcode`, `amd64-microcode`, `nvidia-driver`, `broadcom-sta-dkms`, `gstreamer1.0-plugins-bad`, `gstreamer1.0-plugins-ugly`, `gstreamer1.0-libav`, `libavcodec-extra`, `ffmpeg`, `build-essential`, `cmake`, `ninja-build`, `meson`, `gdb`, `openssh-client`, `git-lfs`, `python3-venv`, `pipx`, `nodejs`, `npm`, `php-cli`, `composer`, `default-jdk`, `maven`, `golang-go`, `ruby-full`, `rustup`, `libseat-dev`, `libwebkit2gtk-4.1-dev`, `libpoppler-glib-dev`.

## Rust

- Instalar o rustup pelo pacote do sistema e escolher a versão estável: https://rust-lang.github.io/rustup/installation/other.html

## No código

- Dependências de compilação do Glove: `glove-setup-tool.sh` (função das dependências, linha do Debian).
- Comando com senha (`sudo -S`, a senha só na entrada do sudo) e a janela de senha: `crates/prefs/src/admin.rs`, `ui/crates/config/src/senha.rs`, `crates/auth`.
- Andamento do apt (`APT::Status-Fd`): `crates/prefs/src/outros.rs` (Atualização de Software).
- Assistente de primeiro uso: `crates/welcome/src/main.rs`.

## Ferramentas de verificação

- `bash -n` e, se instalado, `shellcheck` para o roteiro gerado.
- A sessão oculta (Xvfb + winit) com `GLOVE_TEST=1`.
