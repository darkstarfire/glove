# Design: os canais de atualização

## O site do repositório com dois suites

Hoje o `ci/repositorios.sh` monta o site **inteiro** a cada versão, só com os pacotes dela. Com dois
canais, o repositório de teste mora **inteiro numa subpasta**, `testing/`, com o seu `dists` e o seu
`pool`. A fonte do apt do Testes aponta para ela (`URIs: …/glove/testing`, `Suites: glove-testing`).

```
site/
  pool/main/…                       os pacotes do Estável (como hoje)
  dists/glove/…                     o suite do Estável (como hoje)
  novidades.json                    a versão e as notas do Estável (como hoje)
  testing/pool/main/…               o glove e o glove-os de teste
  testing/dists/glove-testing/…     o suite do Testes
  testing/novidades.json            a versão e as notas do Testes
  testing/arquivos.txt              a lista para o manter
```

- **Uma tag do `master`:** o `ci/repositorios.sh` monta o resto como hoje e mantém o `testing/` do
  site no ar com o `manter testing`, o mesmo mecanismo que já mantém o dnf, o pacman e o pkg.
- **Uma tag `-teste.N`:** o `ci/repositorio-testes.sh` baixa o site inteiro no ar, pela
  `arquivos-site.txt`, menos o `testing/`, e monta só o `testing/`. Só o `glove` e o `glove-os` entram
  nele: o resto (o `glove-code`, a Jangada, os ícones) vem do Estável, que quem está no Testes também
  tem.
- **A conferência antes de publicar** (`ci/conferir-canais.sh`):
  - os `InRelease` dos dois suites passam no `gpg --verify` com a chave do Glove;
  - o `InRelease` e o `Packages` do canal não mexido são, byte a byte (SHA-256), os do site no ar.

  Se algo falhar, não publica.
- **Testado aqui (27/12/2026):** um site de teste montado pelo `ci/repositorio-testes.sh` com uma
  chave de teste, e o `apt` apontado para ele sem tocar no sistema. Os resultados:
  - no Estável, o candidato é a `0.15.254`;
  - com a fonte do Testes, a `0.16.0~teste.1`;
  - sem ela de novo, o "voltar agora" escolhe a `0.15.254`.

## O CI

- **O fluxo próprio `testes.yml`** para as tags `v*-teste.*`, que o `iso.yml` e o `iso-bsd.yml`
  ignoram (`"!v*-teste.*"`). O que ele faz:
  - compila no Debian trixie;
  - publica o `testing/`;
  - cria a release como pré-lançamento (`--prerelease --latest=false`);
  - confere pela API que o `/releases/latest` continua estável.

  Não monta ISO e não gera os pacotes das outras distribuições.
- **A versão do pacote:** o `glove-setup-tool.sh` troca `-teste.` por `~teste.` ao ler o Cargo.toml.
- **A conferência da versão com a tag** continua: o Cargo.toml diz `0.16.0-teste.3` e a tag é
  `v0.16.0-teste.3`.

## No sistema

- **O pacote `glove-os` continua instalando** `/etc/apt/sources.list.d/glove-os.sources` (o suite
  `glove`).
- **O canal Testes acrescenta** `/etc/apt/sources.list.d/glove-os-testing.sources` e mais nada. Sem
  `apt_preferences`: o apt instala a versão maior, e o til faz o resto.
- **O canal atual vem só de dois fatos**, então não há estado guardado que possa discordar:
  - o arquivo do Testes existe: **Testes**;
  - não existe, e a versão instalada tem `~`: **Estável, esperando** a versão do número antes do
    `~`;
  - senão, **Estável**.
- **"Esperar a próxima estável"** só apaga o arquivo do Testes.
- **"Voltar agora":**
  1. desliga o que é só do Testes. Cada peça põe um executável em `/usr/lib/glove/canal-testes.d/`,
     rodado com `desligar`, e o Glove Init é a primeira;
  2. apaga o arquivo do Testes;
  3. roda `apt-get update`;
  4. instala o `glove` e o `glove-os` da maior versão sem `~` do `apt-cache madison`, com
     `--allow-downgrades`.
- **A comparação de versões** (`compara_debian`) segue a regra do Debian. A antiga errava 8 dos 30
  pares do teste. O teste compara os 30 com o `dpkg --compare-versions`.
- **O aviso de versão nova:** no Testes, o `--check-updates` lê o `testing/novidades.json` e o do
  Estável, e avisa o maior dos dois.

## O procedimento de lançamento

1. **A versão estável:** a de hoje. Depois dela, se o `testing` existe:
   `git checkout testing && git merge master`, `teste.N+1`, tag e push.
2. **A versão de teste:** só no `testing`. O `version` do Cargo.toml fica `0.16.0-teste.N`.
3. **A aprovação:** o mantenedor confirma, o `testing` entra no `master` com `version = "0.16.0"`,
   e sai a tag `v0.16.0`. O `testing` segue para a próxima, `0.17.0-teste.1`, se houver.

## Quem julga

- **O `dpkg --compare-versions`**, para a ordem das versões.
- **O `apt` num contêiner `debian:trixie`**, apontado para o site publicado, para o que cada canal
  instala.
- **O `gpgv` e o SHA-256 do site no ar**, para um canal não estragar o outro.
- **A API do GitHub**, para o pré-lançamento e o `/releases/latest`.
