# Design

Fontes em `resources.md`.

## Quem faz o quê

O fprintd lê, guarda e compara; o Glove desenha e conduz. O Glove nunca recebe a imagem da digital: o fprintd só avisa o
andamento. Por isso o desenho é uma figura genérica que se colore, e não a digital da pessoa.

**Regra de segurança:** quem libera algo é sempre o processo que tem o poder de liberar (greetd, polkit e sudo, pelo PAM; o
compositor, na tela de bloqueio). Cada um pergunta ele mesmo ao fprintd. O resultado que uma janela recebe do fprintd só serve
para desenhar e para o Teste. Uma janela que "diz" que a digital passou não libera nada.

## O cliente do fprintd

A crate `crates/fingerprint` (no repositório do Glove, sem versão nova do kit), pelo zbus: há leitor?, dedos da conta,
cadastrar, remover, conferir, e o desenho. Eventos por canal. O total de leituras vem de `num-enroll-stages`, com -1 antes do
`Claim`; a última leitura chega como o fim, não como mais uma. Cada cadastro ou conferência tem a sua conexão ao D-Bus:
fechá-la cancela e libera o leitor (é como o fprintd percebe que quem pediu foi embora).

- **A senha para cadastrar e remover** é pedida pelo próprio fprintd (polkit, `auth_self_keep`), na janela do glove-auth. O
  Glove não confere senha por conta própria.
- **Leitor sem driver**: o fprintd não o lista. O nome USB ("Goodix FingerPrint Device") diz que ele existe.
- **Leitores que comparam um dedo por vez**: o fprintd escolhe o dedo e avisa (`VerifyFingerSelected`). A janela diz qual usar,
  e a cada erro passa ao dedo seguinte.

O fprintd atende um programa por vez: um pedido novo com o leitor ocupado abre direto na senha.

- **O leitor que esquenta**: a libfprint desliga o leitor depois de 3 minutos seguidos ligado, ele leva minutos para esfriar, e
  o fprintd avisa com o mesmo `verify-disconnected` de quem saiu do cabo. Para não chegar lá, depois de 2 minutos sem dedo o
  cliente liga o leitor 2,5 s e o desliga 4 s, sem parar: fica abaixo do limite, e um dedo encostado é lido em poucos segundos.
  Se esquentar assim mesmo (já vinha quente), o cliente confere se o leitor ainda existe, a tela diz que ele está em pausa, a
  senha continua valendo, e ele volta sozinho. Achado na prova de 5 minutos de espera no login.

## A escolha entre digital e senha

**O que as provas mostraram (greetd 0.10.3 e fprintd 1.94.5, os do Debian 13).** A opção `[general] service` existe no greetd.
Cancelar enquanto o PAM espera o dedo **não** funciona: o greetd segura a trava da sessão até o módulo responder. Por isso o
`pam_fprintd`, que fica parado até 10 s, não serve no login. No lugar dele, o `pam_glove.so` chama um ajudante do Glove que
conversa com o fprintd, e enquanto espera repete uma pergunta curta (`glove-auth-method:`) a cada 0,2 s. A resposta `password`
passa para a senha na hora, sem cancelar nada; um programa que não conhece a pergunta cai na senha. No login ele
também pergunta antes de procurar o leitor (`ask-first`): quem já digitou a senha não espera nada. Depois de três dedos errados,
a senha. Tudo o que dá errado no módulo é "ignorar", e a pilha segue como a do greetd. O texto abaixo sobre o `pam_fprintd` fica
valendo só para o terminal (grupo 6).

O `pam_fprintd` no `common-auth` (o perfil do Debian) não serve: vale para tudo, inclusive SSH e `sudo -S`, e o campo de
senha só responde depois do tempo do leitor. Em vez disso:

- **`pam_glove.so`**, um módulo pequeno em Rust, que vai antes do `pam_fprintd`. Se a conta tem digital, o leitor existe e a
  sessão é local, pergunta `glove-auth-method:` (pergunta visível). A resposta `fingerprint` segue para o `pam_fprintd`;
  qualquer outra, ou nenhuma, segue para a senha. Sem digital, não pergunta nada, e tudo fica como hoje. Um programa que
  não conhece a pergunta cai na senha.
- A lista de dedos é lida pelo módulo, como root: a tela de login roda como `_greetd` e não pode perguntar os dedos de outra
  conta. A pergunta chegar é o sinal de que ela mostra o desenho.
- O `pam_fprintd` roda com `max-tries=3 timeout=10`; ao acabar o tempo, a tela começa outra rodada sozinha.

```
auth [success=ignore default=1]  pam_glove.so
auth [success=done default=ignore] pam_fprintd.so max-tries=3 timeout=10
@include common-auth
```

Os saltos exatos são conferidos pelos testes do grupo 1 (com `done`, os módulos seguintes não rodam).

| Onde | Serviço do PAM | Como |
|---|---|---|
| Login | `glove-login` | `service` na configuração do greetd, sem mexer no `/etc/pam.d/greetd` do pacote. A opção não está no manual do Debian: conferir na versão 13; sem ela, decidir no grupo 1 |
| Bloqueio | `glove` (só a senha) | o compositor é quem destrava: confere o dedo direto com o fprintd, e a senha pelo PAM, ao mesmo tempo |
| polkit | `/etc/pam.d/polkit-1` (só no Debian) | sobrepõe o de `/usr/lib/pam.d`; o glove-auth responde à pergunta. `asked-by=` faz o módulo perguntar só ao programa do Glove: outro agente (o de texto, o de outro ambiente) mostraria a pergunta à pessoa. É cortesia, não proteção |
| Terminal | `/etc/pam.d/glove-terminal` e `glove-terminal-i` (o `sudo -i`) | o `/etc/pam.d/sudo` fica como é, e é incluído por eles |

**Cancelar no login.** A conversa do PAM é parada enquanto espera o dedo, então "Usar a senha" cancela a sessão e abre
outra respondendo `password`. Se o greetd não aceitar o cancelamento no meio da espera (medir no grupo 1), a senha pode ser
digitada na hora e é enviada quando a rodada acaba; aí a rodada fica mais curta para cumprir a meta de 1 s.

**O dedo primeiro (relato do usuário, 29/12/2026).** Um leitor de verdade leva cerca de meio segundo para ligar, e a janela
mostrava a senha até lá. O ajudante agora diz `preparing` assim que vê um dedo cadastrado no disco, antes de ligar o leitor, e
`touch`/`lift` quando o fprintd avisa que há um dedo (`finger-present`). O reconhecimento é avisado antes do `VerifyStop`, que
num leitor de verdade pode esperar o dedo ser levantado. A janela mostra o verde por 0,45 s, e o
comando do app já começa nesse tempo.

## Os apps do Glove que usam o sudo

A primeira ideia era o `pkexec` com uma ação própria do polkit e uma lista fechada de operações. Ficou de fora: no Debian 13 o
`pkexec` é um pacote à parte, a lista teria de cobrir scripts inteiros (a instalação de extras), e seria mais uma porta para
o root. O sudo já tem o que falta: `pam_askpass_service` dá ao `sudo -A` um serviço do PAM só dele.

- `/etc/sudoers.d/glove` só diz `Defaults pam_askpass_service=glove-sudo`. Quem pode usar o sudo, e para quê, não muda.
- `/etc/pam.d/glove-sudo` tem o `pam_glove.so` (com `asked-by=`) e depois o serviço `sudo` de sempre.
- A janela (`glove-auth --sudo`, com `GLOVE_AUTH_SESSION`) roda `sudo -A -v`; o `glove-askpass` leva cada pergunta do sudo
  à janela por um soquete na pasta da pessoa. Com o dedo, quem ficou autorizado é o próprio glove-auth: ele recebe os comandos do
  app pela entrada, roda cada um com `sudo -n` e, quando o app o solta, esquece a autorização (`sudo -k`). O sudo guarda a
  autorização pelo processo que chamou, então ela não serve a mais ninguém, e o pedido seguinte pergunta de novo.
- Quem digita a senha segue pelo caminho de antes (`sudo -S`), sem diferença.
- No kit: `admin::Answer::Password` leva uma `Credential`, que é a senha ou essa sessão; `run` e `run_stream` escolhem.
- Trabalhos de vários comandos (Central de Apps) usam a mesma sessão, com um pedido só. O ambiente e a pasta são os do sudo, como antes.
- O `disks/geom.rs` e o `config/rede.rs` só usam o sudo no FreeBSD, que não tem fprintd: ficam na senha. No Linux, o Utilitário de
  Disco e a rede passam pelo polkit.

**Quem pode pedir (`local-session`), achado na revisão de segurança.** No polkit e no sudo qualquer conta, até por SSH, pode
abrir um pedido em nome de um administrador e esperar que ele encoste o dedo por outro motivo; nenhum dos dois preenche o
`PAM_RHOST`. Nesses dois serviços o módulo, como root, só aceita o dedo se o dono do programa que pede é a própria conta, se
ela é a ativa na tela (`/run/systemd/seats`) e se a sessão não é remota. O que não dá para saber vira senha. Por isso, com o Glove
Init (sem logind), essas janelas ficam na senha. Um segundo fator posto pelo administrador no `/etc/pam.d/sudo` vale para a senha, não para
o dedo.

### O sudo no Terminal (grupo 6)

- `Defaults pam_service=glove-terminal` e `pam_login_service=glove-terminal-i`, no mesmo `/etc/sudoers.d/glove`. O arquivo do
  pacote do sudo não muda.
- Só texto, sem janelinha: o sudo roda como root e não sabe com segurança em que tela e ao lado de que janela abrir (abas, tmux),
  e uma janela que qualquer programa pode imitar não acrescenta proteção.
- O módulo escreve no `/dev/tty` e espera o dedo e o teclado ao mesmo tempo. A linha digitada vira o `PAM_AUTHTOK`, e quem a
  confere é o `common-auth`. O que foi digitado pela metade é jogado fora quando o dedo entra, para não ir ao shell.
- Não espera o dedo com `-S`, `-n`, `-A` (lidos da linha de comando; opção desconhecida conta como não), sem terminal, em segundo
  plano, sem dedo cadastrado, ou se `local-session` não for certo (SSH).

### Todos os pedidos de senha (1.4)

| Quem pede | Como | Destino |
|---|---|---|
| Programas do sistema (Discos, impressoras, rede…) | polkit, janela do glove-auth | digital |
| Preferências (firewall, serviços, idioma, teclado, tela de login, canal, inicialização, fprintd) | `admin::run`/`run_stream` | digital |
| Arquivos (instalar e excluir programas) | `admin::run_stream` | digital |
| Central de Apps | `sudo` próprio (`fontes.rs`) | digital |
| Utilitário de Disco | polkit no Linux (digital); `sudo` próprio no FreeBSD (`geom.rs`) | senha no FreeBSD |
| Endereços da rede | NetworkManager no Linux; `sudo` próprio no FreeBSD (`config/rede.rs`) | senha no FreeBSD |
| Instalador do Glove OS | `sudo` próprio (`motor.rs`) | senha: roda no sistema ao vivo, sem digital |
| Cadastrar e remover um dedo | polkit, `net.reactivated.fprint.device.enroll` | senha, sempre |
| Mudar a senha | `passwd` | senha, sempre |
| Chaveiro | a própria senha decifra | senha, sempre |
| Wi-Fi, e-mail e outras | não são a senha da conta | não muda |

## O chaveiro

Entrar com a digital não dá ao sistema a senha que decifra o chaveiro. Depois de um login por digital, o primeiro app que
precisar dele pede a senha uma vez (o Windows contorna isso com o chip TPM; fica para outra mudança). A tela de cadastro
avisa numa linha.

## O desenho

Uma peça do kit, usada em todas as telas: 9 a 12 linhas de digital como formas da GPU, cinza, e um preenchimento na cor de
destaque que cresce do centro para fora. Estados: esperando (pulso leve), lendo, `n` de `total`, certo (verde e um sinal),
errado (balança, como a senha errada). O pulso é a placa mexendo na opacidade; com "Reduzir efeitos", não há pulso.

## Quem julga

- **O `fprintd` de verdade com o leitor virtual da libfprint**, num D-Bus próprio (`tools/fingerprint-check`): dedo certo,
  errado, leitura ruim, desistir no meio, desconectar, nos dois tipos de leitor. Melhor que um simulado: não testa o Glove contra
  a ideia que o Glove faz dele.
- **PAM**: `pamtester` numa caixa do `bwrap` com os arquivos que o pacote instala, com e sem digital.
- **Telas**: sessão oculta. O greetd falso já existe nos testes do login.
- **Leitor de verdade**: o roteiro de 20 + 20 toques, feito pelo usuário no L14.

## Riscos

- **Ficar trancado de fora** por um erro no PAM: o módulo falha sempre para a senha; o pacote só troca um arquivo depois de
  conferi-lo; a Ajuda diz como desfazer pelo modo de recuperação.
- **O driver do Goodix**: projeto novo e de um autor só, e troca uma biblioteca do Debian. Por pedido do usuário (29/12/2026)
  vem do fork `fabioaacarneiro/libfprint-goodix55b4-milan`, numa versão fixa conferida por SHA256 (`glove-setup-tool.sh`), no
  repositório apt e, como arquivo, na ISO; só se instala onde há um desses leitores. A chave é gravada por
  `/usr/lib/libfprint-goodix55b4/key.py`, nunca o firmware, e só no 10041, onde os autores a provaram, e no 10042, com dois
  relatos de sucesso sem regravar e o leitor do usuário. As telas são vistas com `screen.sh goodix`, que finge o leitor.
- **O driver no Glove OS** (pedido do usuário): um fork próprio, compilado do código pelo CI dele e publicado no repositório
  apt do Glove, como a Jangada. Só é instalado onde o leitor existe: nos outros computadores fica a libfprint do Debian. O
  driver entra sozinho; a chave, não: gravá-la apaga o par com o Windows sem volta, e quem tem os dois sistemas perderia a
  digital de lá. É um botão nas Preferências, com aviso, e só nos firmwares conhecidos (10041 e 10042). O firmware nunca é
  regravado pelo Glove. No leitor do usuário (10042) a chave foi aceita em 29/12/2026.
- **Dedo no lugar da senha**: a digital é mais fácil de forçar do que a senha. Remover todos os dedos devolve tudo como era.
