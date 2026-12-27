#!/bin/sh
# Antes de publicar o site (canais-de-atualizacao): os dois suites do apt têm InRelease
# válido pela chave do Glove, e o do canal que esta versão não mexeu é, byte a byte, o que
# está no ar. Sem o Testes no ar ainda, só o Estável é conferido.
#
#   ci/conferir-canais.sh SITE CANAL_MEXIDO      (CANAL_MEXIDO: stable ou testing)
set -e
r=$1; mexido=$2
url=${GLOVE_REPO:-https://fabioaacarneiro.github.io/glove}
cd "$(dirname "$0")/.."
# A chave pública do Glove num chaveiro só desta conferência. GLOVE_REPO_KEY: outra (o teste
# local destes scripts, com uma chave de teste somada à do Glove).
k=$(mktemp -d)/chaves.kbx
gpg --batch --no-default-keyring --keyring "$k" --import "${GLOVE_REPO_KEY:-data/glove-os/glove-os-repositorio.asc}" 2>/dev/null
valido() {
    [ -f "$r/$1" ] || { echo "::error::falta $1 no site"; exit 1; }
    gpg --batch --no-default-keyring --keyring "$k" --trust-model always --verify "$r/$1" >/dev/null 2>&1 || { echo "::error::$1 sem assinatura válida"; exit 1; }
    echo "ok: $1 assinado"
}
igual_ao_no_ar() {
    no_ar=$(mktemp)
    if curl -fsS --max-time 30 "$url/$1" -o "$no_ar"; then
        [ "$(sha256sum < "$no_ar")" = "$(sha256sum < "$r/$1")" ] || { echo "::error::$1 mudou, e esta versão não é deste canal"; exit 1; }
        echo "ok: $1 igual ao que está no ar"
    else
        echo "aviso: $1 ainda não está no ar"
        return 1
    fi
}
valido dists/glove/InRelease
if [ "$mexido" = testing ]; then
    valido testing/dists/glove-testing/InRelease
    igual_ao_no_ar dists/glove/InRelease
    igual_ao_no_ar dists/glove/main/binary-amd64/Packages
else
    if igual_ao_no_ar testing/dists/glove-testing/InRelease; then
        valido testing/dists/glove-testing/InRelease
        igual_ao_no_ar testing/dists/glove-testing/main/binary-amd64/Packages
    fi
fi
