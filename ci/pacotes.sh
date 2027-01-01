#!/bin/sh
# Compila o Glove e gera os pacotes glove e glove-os num contêiner Debian trixie (a
# base da ISO), para o repositório apt e a ISO (.github/workflows/iso.yml).
set -e
cd "$(dirname "$0")/.."
export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y --no-install-recommends \
    build-essential pkg-config cmake libudev-dev libinput-dev libseat-dev libgbm-dev libdrm-dev \
    libxkbcommon-dev libegl-dev libgles-dev libpipewire-0.3-dev libclang-dev fontconfig fonts-dejavu-core \
    ca-certificates curl git dpkg-dev zip gtk-update-icon-cache
# Rust pelo rustup (o do Debian é mais velho que o mínimo das dependências).
if ! command -v cargo >/dev/null 2>&1; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
fi
. "$HOME/.cargo/env"
git config --global --add safe.directory '*'
./glove-setup-tool.sh deb
./glove-setup-tool.sh glove-os
# The icon theme changes only when its version goes up: the package already published for
# this version is taken as it is. Built again, it would come out with other dates inside,
# and apt would offer the "same" glove-mide-icons 1.0 as an update after every release.
mv=$(sed -n 's/^mide_icons_version=//p' glove-setup-tool.sh | head -1)
mkdir -p pacotes
if ! curl -fsSL --max-time 120 "${GLOVE_REPO:-https://fabioaacarneiro.github.io/glove}/pool/main/glove-mide-icons_${mv}_all.deb" -o "pacotes/glove-mide-icons_${mv}_all.deb"; then
    rm -f "pacotes/glove-mide-icons_${mv}_all.deb"
    ./glove-setup-tool.sh mide-icons
fi
# O Glove Code (o editor, repositório próprio): o pacote da release dele, que entra no
# repositório apt ao lado do Glove (o pacote glove depende dele).
gv=$(sed -n 's/^glove_code_version=//p' glove-setup-tool.sh | head -1)
curl -fsSL --retry 3 --max-time 300 "https://github.com/fabioaacarneiro/glove-code/releases/download/v$gv/glove-code_${gv}_amd64.deb" -o "pacotes/glove-code_${gv}_amd64.deb"
dpkg-deb -I "pacotes/glove-code_${gv}_amd64.deb" >/dev/null
# O Glove Forms (o desenhador das telas, repositório próprio): o mesmo.
fv=$(sed -n 's/^glove_forms_version=//p' glove-setup-tool.sh | head -1)
curl -fsSL --retry 3 --max-time 300 "https://github.com/fabioaacarneiro/glove-forms/releases/download/v$fv/glove-forms_${fv}_amd64.deb" -o "pacotes/glove-forms_${fv}_amd64.deb"
dpkg-deb -I "pacotes/glove-forms_${fv}_amd64.deb" >/dev/null
# O Glove Nearby (os aparelhos por perto, repositório próprio): o mesmo.
nv=$(sed -n 's/^glove_nearby_version=//p' glove-setup-tool.sh | head -1)
curl -fsSL --retry 3 --max-time 300 "https://github.com/fabioaacarneiro/glove-nearby/releases/download/v$nv/glove-nearby_${nv}_amd64.deb" -o "pacotes/glove-nearby_${nv}_amd64.deb"
dpkg-deb -I "pacotes/glove-nearby_${nv}_amd64.deb" >/dev/null
# A Calculadora (repositório próprio): o mesmo.
kv=$(sed -n 's/^glove_calc_version=//p' glove-setup-tool.sh | head -1)
curl -fsSL --retry 3 --max-time 300 "https://github.com/fabioaacarneiro/glove-calc/releases/download/v$kv/glove-calc_${kv}_amd64.deb" -o "pacotes/glove-calc_${kv}_amd64.deb"
dpkg-deb -I "pacotes/glove-calc_${kv}_amd64.deb" >/dev/null
# O Utilitário de Rede (repositório próprio): o mesmo.
uv=$(sed -n 's/^glove_netutil_version=//p' glove-setup-tool.sh | head -1)
curl -fsSL --retry 3 --max-time 300 "https://github.com/fabioaacarneiro/glove-netutil/releases/download/v$uv/glove-netutil_${uv}_amd64.deb" -o "pacotes/glove-netutil_${uv}_amd64.deb"
dpkg-deb -I "pacotes/glove-netutil_${uv}_amd64.deb" >/dev/null
# O driver dos leitores de digital Goodix (um fork, repositório próprio): fica no repositório
# apt, e só o instala quem tem um desses leitores.
./glove-setup-tool.sh goodix-driver
# O navegador (a Jangada, repositório próprio): o pacote pronto da release dela. Sem ele
# (a release ainda não saiu), compila do código daquela versão.
jv=$(sed -n 's/^jangada_version=//p' glove-setup-tool.sh | head -1)
if ! curl -fsSI --max-time 60 "https://github.com/fabioaacarneiro/jangada/releases/download/v$jv/jangada_${jv}_amd64.deb" >/dev/null 2>&1; then
    apt-get install -y --no-install-recommends cmake ninja-build binutils xz-utils libwayland-dev \
        libnss3 libnspr4 libatk1.0-0t64 libatk-bridge2.0-0t64 libcups2t64 libxcomposite1 libxdamage1 \
        libxrandr2 libxext6 libxfixes3 libx11-6 libxcb1 libgbm1 libdrm2 libpango-1.0-0 libcairo2 \
        libasound2t64 libdbus-1-3 libexpat1 libudev1 libglib2.0-0t64
fi
./glove-setup-tool.sh jangada
ls -l pacotes/
