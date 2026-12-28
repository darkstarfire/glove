#!/bin/sh
# O canal Testes (canais-de-atualizacao): monta o repositório apt de teste em testing/ do
# site (o suite glove-testing, com o seu dists e o seu pool) e traz o resto do site inteiro
# como está no ar (o Estável, o dnf, o pacman, o pkg e as páginas), pela lista
# arquivos-site.txt. Entram no Testes o glove, o glove-os, o glove-code e o glove-forms
# desta versão (sem eles, uma correção do Glove Code ou do Glove Forms só chegava a quem
# está no Testes depois de ir ao Estável). O resto (a Jangada, os ícones) vem do Estável,
# que quem está no Testes também tem.
#
#   ci/repositorio-testes.sh VERSÃO PASTA_DOS_DEB SITE
set -e
v=$1; debs=$2; r=$3
[ -n "$r" ] || { echo "uso: ci/repositorio-testes.sh VERSÃO PASTA_DOS_DEB SITE"; exit 1; }
cd "$(dirname "$0")/.."
url=${GLOVE_REPO:-https://fabioaacarneiro.github.io/glove}
mkdir -p "$r"

# O site no ar, sem o testing/ (que é montado de novo).
curl -fsS --max-time 30 "$url/arquivos-site.txt" -o "$r/arquivos-site.txt"
grep -v '^testing/' "$r/arquivos-site.txt" | while read -r f; do
    mkdir -p "$r/$(dirname "$f")"
    curl -fsS --retry 3 --max-time 300 "$url/$f" -o "$r/$f"
done

# O apt de teste.
t="$r/testing"
rm -rf "$t"
mkdir -p "$t/pool/main" "$t/dists/glove-testing/main/binary-amd64"
cp "$debs"/glove_*.deb "$debs"/glove-os_*.deb "$t/pool/main/"
for d in "$debs"/glove-code_*.deb "$debs"/glove-forms_*.deb; do
    [ -f "$d" ] && cp "$d" "$t/pool/main/"
done
(cd "$t" && apt-ftparchive packages pool > dists/glove-testing/main/binary-amd64/Packages)
gzip -9kn "$t/dists/glove-testing/main/binary-amd64/Packages"
(cd "$t/dists/glove-testing" && apt-ftparchive \
    -o APT::FTPArchive::Release::Origin="Glove OS" \
    -o APT::FTPArchive::Release::Label="Glove OS (Testes)" \
    -o APT::FTPArchive::Release::Suite=glove-testing \
    -o APT::FTPArchive::Release::Codename=glove-testing \
    -o APT::FTPArchive::Release::Architectures="amd64 all" \
    -o APT::FTPArchive::Release::Components=main \
    -o APT::FTPArchive::Release::Description="Glove OS: as versões de teste do Glove (o canal Testes)" \
    release . > Release)
gpg --batch --yes --clearsign -o "$t/dists/glove-testing/InRelease" "$t/dists/glove-testing/Release"
gpg --batch --yes -abs -o "$t/dists/glove-testing/Release.gpg" "$t/dists/glove-testing/Release"
notas=$(git log -1 --format=%B | grep -v '^Co-Authored-By:' || true)
jq -n --arg v "$v" --arg d "$(date -u +%Y-%m-%d)" --arg n "$notas" '{versao:$v, data:$d, notas:$n}' > "$t/novidades.json"
(cd "$t" && find . -type f ! -name arquivos.txt | sed 's|^\./||' | sort > arquivos.txt)

sh ci/conferir-canais.sh "$r" testing
(cd "$r" && find . -type f ! -name arquivos-site.txt | sed 's|^\./||' | sort > arquivos-site.txt)
find "$r/testing" -type f | sort
