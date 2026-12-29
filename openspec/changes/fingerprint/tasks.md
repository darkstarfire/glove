## 1. A medição e as provas (antes de qualquer tela)

- [x] 1.1 O fprintd de verdade com o leitor virtual, num D-Bus próprio (`tools/fingerprint-check`).
- [x] 1.2 Um cliente do PAM contra o módulo de verdade: a pilha com `pam_glove`, com e sem digital, fprintd parado, SSH
  (`tools/fingerprint-check/box.sh` e `pam.py`, numa caixa do `bwrap`; o `sudo -S` fica no grupo 6).
- [x] 1.3 Prova (no código) do greetd do Debian 13: a opção `service`; cancelar durante a espera do dedo; quanto demora.
- [x] 1.4 A lista de todos os pedidos gráficos de senha do Glove, com o destino de cada um (digital ou exceção).
- [x] 1.5 Atualizar o design com o que 1.2 e 1.3 mostrarem.

## 2. O leitor do L14 (com o usuário; não trava os outros grupos)

- [x] 2.1 Decisão do usuário (29/12/2026): instalar o driver da comunidade; o Windows não é mais usado neste computador.
  Instalador à parte em `tools/goodix-55b4` (`check`, `install`, `pair`, `undo`), provado com um leitor de mentira. Regravar o
  firmware não está incluído: se o leitor pedir, é outra decisão.
- [x] 2.2 Com o driver: o cadastro e o login no ThinkPad do usuário (29/12/2026). O login abria a sessão e a janela não fechava: o
  kit perdia o pedido de fechar feito na passada que só pinta. Corrigido no kit 0.2.218.

## 3. Segurança: a senha, o cadastro e o teste (uma versão)

- [x] 3.1 O cliente do fprintd (`crates/fingerprint`); testes com o leitor virtual, nos dois tipos.
- [x] 3.2 O desenho da digital, pela GPU; o preparo de um quadro leva 0,14 ms.
- [x] 3.3 A senha em Segurança (criar e mudar); o botão de Contas leva para lá.
- [x] 3.4 A seção Impressão Digital: as mãos, os dedos, remover; sem leitor, sem driver, sem o serviço.
- [x] 3.5 O cadastro: senha, dedo, leituras, avisos, "Adicionar outro dedo".
- [x] 3.6 A janela de teste.
- [x] 3.7 Sessão oculta; Ajuda pt e en; traduções; as metas desta etapa.

## 4. Bloqueio e login (uma versão)

- [x] 4.1 `pam_glove.so`, com testes; os arquivos do PAM nos pacotes, na instalação direta e na ISO; tirar tudo ao desinstalar.
- [x] 4.2 O bloqueio: a digital, "Usar a senha", começar a digitar, a volta do repouso.
- [x] 4.3 O login: a pergunta do módulo, o desenho, "Usar a senha", as rodadas; nos visuais clássico e moderno.
- [x] 4.4 O aviso do chaveiro depois do login por digital.
- [x] 4.5 A senha entra com o fprintd parado, sem leitor e sem driver; sessão oculta; Ajuda; as metas desta etapa.

## 5. As janelas de senha (uma versão)

- [x] 5.1 glove-auth: a janelinha da digital nos pedidos do polkit; leitor ocupado; três erros.
- [x] 5.2 `admin`: a credencial, e a sessão autorizada pelo dedo com o `sudo -A` (no lugar do `pkexec`: ver o design).
- [x] 5.3 Cada uso da lista de 1.4 revisto e testado (ambiente, pasta, vários comandos com um pedido só).
  Com o leitor de verdade (o usuário, 29/12/2026): a Atualização de Software e a Central de Apps (instalar e remover).
  Na sessão oculta (sudo de verdade, apt-get de mentira): o Arquivos instala e exclui, e as boas-vindas rodam dois comandos com
  um toque só; o ambiente e a pasta chegam como antes.
- [x] 5.4 `/security-review` do serviço do sudo, da sessão e do módulo do PAM.
- [x] 5.5 Sessão oculta; Ajuda; as metas desta etapa.
  "Usar a senha": 84 a 93 ms em cinco vezes (meta 0,3 s). Parada, esperando o dedo: nada é pintado, e a janela gasta 2,9% de um
  núcleo procurando novidades (compilação sem otimização). O desenho pulsa só nos primeiros 24 s.

## 6. O terminal (uma versão)

- [x] 6.1 O `sudo` com a digital no terminal da sessão local; `sudo -S` e SSH como antes.
  Com o leitor de verdade (o usuário, 29/12/2026, teste.36): com o dedo e com a senha.
- [x] 6.2 A janelinha ao lado do terminal, se ficar confiável; senão, só o texto, e a spec diz isso. (Ficou só o texto: ver o design.)

## 7. O driver do Goodix no Glove OS (uma versão; pedido do usuário em 29/12/2026)

- [x] 7.1 O fork (`fabioaacarneiro/libfprint-goodix55b4-milan`, ramo `glove`) compila o pacote do Debian 13 numa release (`glove-VERSÃO-N`).
- [x] 7.2 O pacote no repositório apt do Glove (estável e Testes), na versão fixada em `glove-setup-tool.sh`, e nas atualizações.
- [ ] 7.3 A ISO leva o pacote; o instalador o põe só onde há um leitor que ele atende, também sem internet. (Feito e provado
  com o apt simulado; falta ver numa ISO de verdade, que só sai com o estável.)
- [x] 7.4 Preferências > Segurança: instalar o driver quando falta, e "Preparar o leitor" (a chave) com aviso e confirmação.
- [x] 7.5 Testes sem o leitor de verdade; Ajuda pt e en; traduções; `tools/goodix-55b4` sai quando as telas fizerem o mesmo.

## 8. Fim

- [x] 8.1 O roteiro de 20 + 20 toques no L14, com o usuário.
  Dedo cadastrado, 29/12/2026: 30 de 30 (relato do usuário; numa rodada anterior ele não conseguiu 20 seguidas, sem a conta
  das falhas). Dedos não cadastrados: nenhum aceito em 27, e o cadastrado entrou logo depois.
- [ ] 8.2 O relatório das metas; arquivar. (Falta a 7.3.)

  | Meta | Medido (29/12/2026) |
  |---|---|
  | "Usar a senha" nas janelas: 0,3 s | 0,084 a 0,093 s (5 vezes, sessão oculta) |
  | No bloqueio: 0,3 s | 0,047 a 0,059 s (3 vezes) |
  | No login: 1 s | 0,052 a 0,254 s (3 vezes) |
  | O desenho pela GPU; nada pintado com a tela parada | 0,14 ms por quadro; parado, só a procura de novidades (2,9% de um núcleo, sem otimização) |
  | Dedo cadastrado: 18 de 20 | 30 de 30 no L14 (relato do usuário) |
  | Dedo não cadastrado: nenhum em 20 | nenhum em 27 no L14 (relato do usuário) |
