# Design: os canais de atualização

## O site do repositório com dois suites

Hoje o `ci/repositorios.sh` monta o site **inteiro** a cada versão, só com os pacotes dela. Com dois
canais, cada publicação monta o seu suite e **copia o outro do site no ar**. O `manter` já faz isso
para as distribuições que não geraram pacote, pela lista `arquivos.txt`.

```
site/
  pool/main/…               os pacotes do Estável (como hoje)
  pool/testing/…            os pacotes do Testes
  dists/glove/…             o suite do Estável (como hoje)
  dists/glove-testing/…     o suite do Testes
  novidades.json            a versão e as notas do Estável (como hoje)
  testing/novidades.json    as do Testes
  testing/arquivos.txt      a lista para o manter
```

- **Uma tag do `master`:** monta `pool/main` e `dists/glove` como hoje e mantém `pool/testing`,
  `dists/glove-testing` e `testing/` do site no ar.
- **Uma tag `-teste.N`:** monta `pool/testing` e `dists/glove-testing` e mantém o resto inteiro do
  site no ar: o apt do Estável, o dnf, o pacman e as páginas.

  O suite `glove-testing` tem `Suite: glove-testing` e `Codename: glove-testing`, com a mesma chave
  e a mesma `Origin: Glove OS`.
- **A conferência antes de publicar:** os dois `InRelease` existem e passam no `gpgv` com a chave.
  O suite que não foi mexido tem o mesmo `Packages` (o mesmo SHA-256) que o site no ar. Se algo
  falhar, não publica.

## O CI

- **`iso.yml`:** a tag com `-teste.` decide o canal (`CANAL=testing`).
  - A versão do pacote troca o `-` pelo `~`. O `glove-setup-tool.sh` faz isso ao ler o Cargo.toml.
  - Não monta a ISO.
  - A release sai com `prerelease: true` e `make_latest: false`.
- **`pacotes-distros.yml`:** não roda nas tags de teste, porque fica fora de escopo.
- **A conferência da versão com a tag:** continua, com o Cargo.toml `0.16.0-teste.3` e a tag
  `v0.16.0-teste.3`.

## No sistema

- **O pacote `glove-os` continua instalando** `/etc/apt/sources.list.d/glove-os.sources` (o suite
  `glove`).
- **O canal Testes acrescenta** `/etc/apt/sources.list.d/glove-os-testing.sources`, com a mesma
  `URIs`, `Suites: glove-testing`, a mesma `Signed-By`, e mais nada. Sem `apt_preferences`: o apt
  instala a versão maior, e o til faz o resto.
- **O canal atual:** esse arquivo existe? Não há outro estado guardado, então não há como os dois
  discordarem.
- **"Esperar a próxima estável":** apaga o arquivo e grava `/etc/glove/canal-espera` com a versão
  de teste instalada. A Atualização de Software mostra "Estável (esperando a 0.16.0)" até a versão
  instalada não ter mais o `~`, e então apaga a marca.
- **"Voltar agora":**
  1. desliga o que é só do Testes. Cada peça registra o seu comando de desligar em
     `/usr/lib/glove/canal-testes.d/`, e o Glove Init é a primeira;
  2. apaga o arquivo do Testes;
  3. roda `apt-get update` e `apt-get install --allow-downgrades glove=<a estável> glove-os=<a estável>`.

  As versões vêm do `Packages` do suite `glove`.
- **A comparação de versões:** a `mais_nova` de hoje separa os números e ignora o resto, e acharia
  `0.16.0~teste.3` maior que `0.16.0`. Ela passa a seguir a regra do Debian (o til vem antes de
  tudo, até do fim). O teste compara 30 pares com o `dpkg --compare-versions`.
- **O aviso de versão nova:** o `--check-updates` lê o `novidades.json` do canal. No Testes, também
  lê o do Estável, e avisa o maior dos dois.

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
