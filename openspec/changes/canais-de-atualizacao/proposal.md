# Proposta: os canais de atualização (Estável e Testes)

## Por quê

Hoje toda versão do Glove OS vai direto para todo mundo: uma tag no `master` publica o pacote no
único suite do apt, o `glove`. Isso serve para as correções do dia a dia. Não serve para o que pode
deixar o computador sem ligar ou sem sessão:
- o init (`02-glove-init`);
- o boot (`03-glove-boot`);
- o glove-seat;
- a digital.

A volta automática do init protege contra o computador que **não liga**. Ela não protege contra o
que liga e funciona mal: o Wi-Fi que cai, o som que some, a suspensão que não volta. Esses defeitos
só aparecem usando, e quem vai usar primeiro é o mantenedor, no ThinkPad L14, pelo canal Testes.

## O Que Muda

### Para quem usa
- A janela **Atualização de Software** ganha, logo abaixo de "Glove OS 0.15.254":
  ```
  Canal:  [ Estável ▾ ]
  ```
  - **Estável:** como hoje.
  - **Testes:** as versões novas antes de todo mundo.
- **Trocar para Testes** abre uma confirmação **em janela própria**: "As versões de teste trazem
  novidades antes, mas podem ter defeitos. Você pode voltar ao Estável quando quiser." Depois vem a
  senha de administrador (depois, a digital), e a fonte do apt muda.
- **A versão aparece com o canal:** "Glove OS 0.16.0~teste.3 (Testes)".
- **Voltar ao Estável**, também em janela própria, com duas escolhas:
  - **"Esperar a próxima versão estável"** (a recomendada): nada muda agora, e quando sair a
    versão estável que passa a de teste, o computador a recebe e fica no Estável.
  - **"Voltar agora"**: instala a última versão estável, mesmo sendo mais antiga.
    - Antes, o Glove desliga o que só existe no Testes, como o Glove Init, que volta ao systemd.
    - Depois, pede para encerrar a sessão.

### Para quem faz o Glove
- **O ramo `testing`** no repositório `glove`, ao lado do `master`.
  - Uma tag `v0.16.0-teste.N` nele publica no canal **Testes**.
  - Uma tag `v0.15.X` no `master` publica no **Estável**, como hoje.
- **Os números:** o Testes mira a próxima versão *menor*, como a `0.16.0`. A tag
  `v0.16.0-teste.3` gera o pacote `0.16.0~teste.3`, e o til do Debian faz essa versão ser **menor**
  que a `0.16.0` e **maior** que qualquer `0.15.X`. O efeito:
  - **Uma versão nova do Estável (a `0.15.255`) não passa por cima de quem está no Testes.**
  - **Quando o Testes é aprovado**, ele vira a `0.16.0` no `master`, quem está no Testes a recebe
    normalmente, e os dois canais se reencontram.
- **O Testes recebe as correções do Estável:** a cada versão estável, o `master` entra no `testing`,
  e sai uma versão de teste nova. Isso faz parte do procedimento de lançamento.
- **O apt:** um segundo suite, `glove-testing`, no mesmo site e com a mesma chave. Quem está no
  Testes tem os dois suites e recebe o maior. O que só existe no Estável, como o `glove-code` e a
  Jangada, vem de lá.
- **A release no GitHub:** a de teste sai marcada como **pré-lançamento**. A "mais recente" do
  GitHub e a ISO continuam sendo as do Estável.

## Pronto quando

O que se mede:
- **As versões:** um teste com 30 pares de versões, julgado pelo `dpkg --compare-versions`. A
  comparação do Glove (a `mais_nova` da Atualização de Software) dá o mesmo resultado que o
  `dpkg` em todos.
- **O apt, num contêiner Debian trixie com o site de verdade:**
  - no Estável, o `apt-get install glove` **nunca** traz uma versão `~teste`;
  - no Testes, traz a maior de teste;
  - de volta ao Estável com "voltar agora", fica com a última estável.
- **Um canal não apaga o outro:**
  - depois de uma versão estável, o `dists/glove-testing/InRelease` continua no ar, assinado, com
    o mesmo pacote de antes;
  - depois de uma versão de teste, o `dists/glove/InRelease` continua igual.

  Um passo do CI confere os dois e falha a publicação se algum sumir.
- **O GitHub:** depois de uma tag de teste, a release dela é pré-lançamento, e a "mais recente"
  (`/releases/latest`) continua a estável. Isso é conferido pela API no CI.
- **A troca:** de Estável para Testes, e de volta, em menos de 30 s com internet, sem editar
  arquivo nenhum à mão. Isso é medido na sessão oculta e no ThinkPad.

## Capacidades

### Novas Capacidades
- `update-channels`: os canais Estável e Testes, o seletor e a volta.

### Capacidades Modificadas
- A Atualização de Software (`crates/prefs/src/atualizar.rs`): o canal, a versão com o canal, a
  comparação de versões com o til.

## Depende de

Nada. Esta change vem **antes** de `02-glove-init`, que depende dela.

## Fora de escopo

- **O Testes no Fedora, no Arch, no Slackware e no BSD.** Só o apt (Debian, Ubuntu e o Glove OS).
  Os outros continuam com um canal só.
- **A ISO de teste.** Quem quer o Testes instala a ISO estável e troca o canal.
- **Mais de dois canais** (um "noturno" ou um por change). Se precisar, é outra change.
- **Testes automáticos de aceitação de cada versão de teste.** Quem aprova é o mantenedor.
