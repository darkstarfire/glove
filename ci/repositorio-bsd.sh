#!/bin/sh
# O site dos repositórios (GitHub Pages) de novo, com o repositório pkg do Glove OS BSD:
# o que está no ar (pela lista arquivos-site.txt que ci/repositorios.sh deixa) e, no lugar
# da pasta bsd/, o repositório desta versão (feito e assinado por bsd/vm/run.sh).
#
#   ci/repositorio-bsd.sh PASTA_DO_REPOSITÓRIO SITE
#
# Sai com 2 (sem publicar nada) se o site no ar ainda não tem a lista: publicar só o
# repositório pkg apagaria os outros.
set -e
repo=$1; r=$2
[ -n "$r" ] || { echo "uso: ci/repositorio-bsd.sh PASTA_DO_REPOSITÓRIO SITE"; exit 1; }
[ -f "$repo/meta.conf" ] && [ -f "$repo/packagesite.pkg" ] || { echo "sem o repositório pkg em $repo"; exit 1; }
url=${GLOVE_REPO:-https://fabioaacarneiro.github.io/glove}
abi=FreeBSD:15:amd64

lista=$(mktemp)
if ! curl -fsS --max-time 30 "$url/arquivos-site.txt?t=$(date +%s)" -o "$lista"; then
    echo "::warning::O site no ar ainda não tem a lista arquivos-site.txt: o repositório pkg fica para a próxima versão."
    exit 2
fi
rm -rf "$r"
mkdir -p "$r"
while read -r f; do
    case $f in bsd/*) continue ;; esac
    mkdir -p "$r/$(dirname "$f")"
    curl -fsS --max-time 300 --retry 3 "$url/$f" -o "$r/$f"
done < "$lista"
mkdir -p "$r/bsd/$abi"
cp -R "$repo"/. "$r/bsd/$abi/"
# As listas: a do repositório pkg (o `manter bsd` da versão seguinte) e a do site.
(cd "$r/bsd" && find . -type f ! -name arquivos.txt | sed 's|^\./||' | sort > arquivos.txt)
(cd "$r" && find . -type f ! -name arquivos-site.txt | sed 's|^\./||' | sort > arquivos-site.txt)
find "$r/bsd" -type f | sort
