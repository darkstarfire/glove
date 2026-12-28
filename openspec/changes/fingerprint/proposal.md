## Why

O ThinkPad do usuário (L14 Gen 1) tem leitor de impressão digital, e o Glove não sabe usá-lo: toda entrada, desbloqueio
e pedido de administrador é com a senha digitada. O usuário quer cadastrar os dedos num fluxo como o do Windows 11 e, a
partir daí, que tudo que é gráfico e pede senha peça a digital, com um botão para digitar a senha.

Hoje a senha também está fora do lugar: troca-se em Preferências ▸ Contas, e Preferências ▸ Segurança só cuida do
bloqueio e do firewall.

## What Changes

1. **Preferências ▸ Segurança: senha e digitais**
   - A senha da conta: criar (conta sem senha) e mudar. O botão de Contas passa a levar para cá.
   - "Impressão Digital": as duas mãos desenhadas, os dedos cadastrados, Adicionar Dedo…, Remover e
     **Testar Impressão Digital…**. Vários dedos (até os dez).
2. **O cadastro**: pede a senha antes; a pessoa escolhe o dedo e encosta e levanta várias vezes; o desenho de uma digital
   vai se colorindo a cada leitura boa; as leituras ruins dizem o que fazer e não avançam. No fim, "Adicionar outro dedo".
3. **O teste**: uma janela pede o dedo e diz se foi reconhecido e qual é. Não libera nada.
4. **Tela de login**: ao escolher um usuário com digital, o desenho da digital fica no lugar do campo de senha, com
   "Usar a senha".
5. **Tela de bloqueio**: a mesma coisa.
6. **Janelas de senha do sistema** (polkit e os apps do Glove): viram uma janelinha pedindo a digital, com
   "Usar a senha". Sem digital cadastrada, nada muda.
7. **Terminal** (última etapa): o `sudo` de um terminal da sessão gráfica aceita a digital. É possível: o PAM do sudo
   pode esperar o dedo, e o Glove mostra a mesma janelinha. Se a janela não ficar confiável, fica só o texto no terminal.

## O leitor deste ThinkPad

O leitor é o Goodix `27c6:55b4`. O libfprint oficial (o do Debian 13) **não o conhece**: só com o `fprintd` instalado, o
sistema diz que não há leitor. Existe um driver da comunidade, o `libfprint-goodix55b4` (LGPL), com pacote pronto para o
Debian 13, que troca a biblioteca do Debian.

Ele exige que o sensor tenha uma chave zerada. Um sensor já usado no Windows costuma ter outra: gravar a zerada faz o
Windows Hello deixar de funcionar com ele e, conforme o firmware, exige **regravar o firmware do sensor, o que pode
estragá-lo**. O Glove nunca faz isso sozinho nem oferece um botão para isso: é uma decisão do usuário, tomada à parte.

As telas não dependem desse leitor: são feitas e testadas com um fprintd simulado, e servem a qualquer leitor que o
libfprint conheça.

## Pronto quando

- Todos os cenários das specs passam com o fprintd simulado, em testes automáticos e na sessão oculta.
- Com uma digital cadastrada, nenhum dos pedidos gráficos de senha listados no design abre primeiro com o campo de senha
  (fora as exceções da spec).
- "Usar a senha" deixa digitar em até 0,3 s nas janelas e no bloqueio, e em até 1 s no login.
- Nenhum caminho deixa a pessoa de fora: com o leitor desligado, o fprintd parado ou o driver removido, a senha entra em
  todas as telas (testado uma a uma).
- A animação da digital é da GPU: preparo na CPU medido antes e depois, sem subir em quadro parado.
- No L14, com o driver instalado: em 20 toques do dedo cadastrado, pelo menos 18 aceitos na primeira; em 20 de um dedo não
  cadastrado, nenhum aceito.

## Fora do escopo

- Regravar o firmware ou a chave do sensor.
- Escrever um driver ou um comparador de digitais: quem lê, guarda e compara é o fprintd.
- Rosto, FIDO2 e chaves USB.
- Abrir o disco cifrado ou o chaveiro com a digital (a digital não contém a senha que os decifra).
- Outras telas de login (GDM, SDDM) e o Glove no FreeBSD.

## Impact

- `crates/prefs` (Segurança; a senha sai de Contas), `crates/auth`, `crates/login`, `crates/compositor/src/lock.rs`.
- glove-ui: `admin.rs`, `senha.rs` e o desenho da digital (versão nova do kit).
- Novos: um cliente do fprintd e um módulo do PAM.
- Pacotes: `fprintd` e `libpam-fprintd` recomendados; arquivos em `/etc/pam.d` (`glove-setup-tool.sh`,
  `data/install-login.sh`, ISO).
- Ajuda em português e inglês; traduções.
