# Tarefas

## 1. Medir antes
- [x] 1.1 O teste de versões: 30 pares (com `~teste.N`, `-teste.N`, números de tamanhos diferentes),
      julgados pelo `dpkg --compare-versions`; hoje a `mais_nova` erra os com til (anotar quantos).
- [ ] 1.2 O roteiro `tools/canais/conferir.sh`: num contêiner `debian:trixie`, com um site (local ou o
      publicado), instala no Estável, troca para o Testes, volta, e diz a versão de cada passo.

## 2. O site e o CI
- [x] 2.1 O `ci/repositorios.sh` com o canal: monta o seu suite e mantém o outro; `testing/arquivos.txt`.
- [x] 2.2 A conferência antes de publicar (os dois `InRelease` pelo `gpgv`, o SHA-256 do suite mantido).
- [x] 2.3 O `iso.yml`: o canal pela tag, sem ISO e sem as distros no teste, a release como pré-lançamento.
- [x] 2.4 O `glove-setup-tool.sh`: a versão do Cargo.toml com `-` vira `~` no pacote.

## 3. No sistema
- [x] 3.1 A `mais_nova` pela regra do Debian (o teste 1.1 passando inteiro).
- [x] 3.2 O canal na Atualização de Software: a linha "Canal", a versão com o canal, as janelas de troca
      e de volta (próprias), "esperar" e "voltar agora" com o `canal-testes.d`.
- [x] 3.3 O `--check-updates` com os dois `novidades.json` no Testes.
- [x] 3.4 Ajuda (pt e en) e traduções.

## 4. Pôr no ar
- [ ] 4.1 O ramo `testing` e a primeira versão de teste (`0.16.0-teste.1`), igual à estável do dia.
- [ ] 4.2 O roteiro 1.2 contra o site publicado, nos três passos; a API do GitHub com a release de teste
      como pré-lançamento e o `/releases/latest` estável.
- [ ] 4.3 Uma versão estável depois disso, conferindo que o Testes ficou como estava.
- [ ] 4.4 O mantenedor troca o ThinkPad para o Testes e confirma.

## Evidências (27/12/2026)

- 1.1: 30 pares no `versoes_pela_regra_do_debian` (`crates/prefs/src/atualizar.rs`), todos iguais ao
  `dpkg --compare-versions`. A `mais_nova` antiga errava 8 deles.
- 1.2: ainda falta o roteiro no contêiner. No lugar dele, o teste local com o `apt` sem tocar no
  sistema (veja o design, "Testado aqui").
- 2.1, 2.2: `ci/repositorio-testes.sh`, `ci/conferir-canais.sh` e o `manter testing` no
  `ci/repositorios.sh`, rodados aqui com uma chave de teste e o site no ar.
- 3.2: as duas janelas vistas na sessão oculta (Testes e a volta, com as duas escolhas).

## Critério de conclusão

As metas da proposta medidas e anotadas aqui, e o ThinkPad no Testes. Então a change é arquivada, e o
`02-glove-init` pode começar a sair pelo Testes.
