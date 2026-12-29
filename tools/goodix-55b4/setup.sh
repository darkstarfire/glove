#!/bin/bash
# setup.sh check|install|pair|undo: the community driver for the Goodix 27c6:55b4 reader
# (ThinkPad L14 Gen 1) on Debian 13. Not part of the Glove package: it replaces a library of
# Debian (libfprint-2-2) with a project by a single author, so it is run by hand, by who wants it.
#   https://github.com/TheWeirdDev/libfprint-goodix55b4-milan
# check    only reads the reader. install  driver and fprintd, nothing is written to the reader.
# pair     writes the key the driver expects (see pair.py; no firmware is ever written).
# undo     Debian's library again. The key in the reader stays.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=TheWeirdDev/libfprint-goodix55b4-milan
version=1.94.100.m11
deb=libfprint-goodix55b4_$version-1_debian13_amd64.deb
deb_sum=f115528b4eb0b85d0ab56108f92bf67351b71305271ce2704232ec73e658d314
commit=462aeee54b88c2b43473b1074779de4f10ca4f16
probe_sum=60fc6a546134f1613b880c0fcb804f4d23651512beea8bc3c910387790f00755
keep=/var/lib/glove-goodix55b4

die() { echo "ERRO: $*" >&2; exit 1; }
ask() { local a; read -rp "$1 [s/N] " a; [[ $a == [sSyY] ]] || { echo "Nada foi feito."; exit 0; }; }
fetch() { # URL FILE SHA256
    curl -fsSL --proto '=https' --max-time 120 -o "$2" "$1" || die "não consegui baixar $1"
    echo "$3  $2" | sha256sum --quiet -c - || die "o arquivo baixado não é o que foi conferido: $1"
}
probe() {
    dpkg-query -W -f '${Status}' python3-usb 2>/dev/null | grep -q ' installed' ||
        apt-get install -y --no-install-recommends python3-usb
    fetch "https://raw.githubusercontent.com/$repo/$commit/tools/probe_55x4.py" "$tmp/probe_55x4.py" "$probe_sum"
    systemctl stop fprintd 2>/dev/null || true
}

case ${1:-} in check | install | pair | undo) ;; *) sed -n '2,8s/^# \?//p' "$0"; exit 2 ;; esac
[ "$(id -u)" = 0 ] || die "rode com sudo: sudo $0 $1"
. /etc/os-release
[ "${VERSION_ID:-}" = 13 ] && [ "$(dpkg --print-architecture)" = amd64 ] || die "só para o Debian 13 de 64 bits"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT; chmod 755 "$tmp"

case $1 in
check)
    probe
    python3 -I "$here/pair.py" "$tmp/probe_55x4.py" --check ;;
install)
    grep -qs 55b4 /sys/bus/usb/devices/*/idProduct || die "o leitor Goodix 27c6:55b4 não está neste computador"
    ask "Trocar a libfprint do Debian pela do driver da comunidade ($version)?"
    fetch "https://github.com/$repo/releases/download/v$version/$deb" "$tmp/$deb" "$deb_sum"
    apt-get install -y --no-install-recommends "$tmp/$deb" fprintd
    systemctl try-restart fprintd || true
    echo "Pronto. Agora: sudo $0 pair" ;;
pair)
    probe
    python3 -I "$here/pair.py" "$tmp/probe_55x4.py" --keep "$keep" ;;
undo)
    ask "Voltar à libfprint do Debian e apagar os dedos cadastrados com este driver?"
    systemctl stop fprintd 2>/dev/null || true
    apt-get install -y libfprint-2-2 fprintd
    # The driver's own state and the prints only it can read.
    rm -rf /var/lib/fprint/goodix55b4 /var/lib/fprint/*/goodix55b4
    echo "Pronto: a biblioteca é a do Debian de novo. A chave gravada no leitor continua lá." ;;
esac
