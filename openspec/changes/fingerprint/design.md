# Design

Fontes em `resources.md`.

## Quem faz o quê

O fprintd lê, guarda e compara; o Glove desenha e conduz. O Glove nunca recebe a imagem da digital: o fprintd só avisa o
andamento. Por isso o desenho é uma figura genérica que se colore, e não a digital da pessoa.

**Regra de segurança:** o que libera algo é sempre o PAM (`pam_fprintd`), rodando no processo que tem o poder de liberar
(greetd, polkit, sudo). O resultado que uma janela recebe do fprintd só serve para desenhar e para o Teste. Uma janela que
"diz" que a digital passou não libera nada.

## O cliente do fprintd

Um módulo no kit (`ui/crates/config`), pelo zbus: há leitor?, dedos da conta, cadastrar, remover, conferir. Eventos por
canal: `Stage(n, total)`, `Retry(motivo)`, `Done`, `Duplicate`, `Full`, `Failed`, `Gone`. O total vem de
`num-enroll-stages`, com -1 antes do `Claim`. Sempre `Release` ao fechar a janela, também num erro.

O fprintd atende um programa por vez: um pedido novo com o leitor ocupado abre direto na senha.

## A escolha entre digital e senha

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
| Bloqueio | `glove-fingerprint` e `glove` | o compositor já chama o PAM: usa um ou outro, sem precisar da pergunta |
| polkit | `/etc/pam.d/polkit-1` | sobrepõe o de `/usr/lib/pam.d`; o glove-auth responde à pergunta |
| Terminal | `/etc/pam.d/sudo` | grupo 6 das tarefas, por último |

**Cancelar no login.** A conversa do PAM é parada enquanto espera o dedo, então "Usar a senha" cancela a sessão e abre
outra respondendo `password`. Se o greetd não aceitar o cancelamento no meio da espera (medir no grupo 1), a senha pode ser
digitada na hora e é enviada quando a rodada acaba; aí a rodada fica mais curta para cumprir a meta de 1 s.

## Os apps do Glove que usam o sudo

`admin::Prompt` devolve a **senha**, que vai para o `sudo -S`. Com a digital não há senha para devolver. Com uma digital
cadastrada, `admin` passa a rodar o comando pelo `pkexec`, e a janela é a do glove-auth, uma só, na hora do comando:

- `Answer::Password(String)` vira uma credencial: `Password` ou `Polkit`; `run` e `run_stream` escolhem o comando.
- O `pkexec` limpa o ambiente e muda a pasta: cada uso é revisto (variáveis do apt, caminhos relativos).
- Trabalhos de vários comandos pedem uma vez: uma ação própria do polkit com `auth_admin_keep`, só para o ajudante do Glove.
  Ela não pode virar um "rode qualquer coisa sem perguntar": o ajudante aceita uma lista fechada de operações.
- `appcenter`, `disks/geom.rs`, `installer/motor.rs` e `keychain` chamam o sudo por conta própria: vão para o `admin` ou
  entram na lista de exceções com o motivo.

## O chaveiro

Entrar com a digital não dá ao sistema a senha que decifra o chaveiro. Depois de um login por digital, o primeiro app que
precisar dele pede a senha uma vez (o Windows contorna isso com o chip TPM; fica para outra mudança). A tela de cadastro
avisa numa linha.

## O desenho

Uma peça do kit, usada em todas as telas: 9 a 12 linhas de digital como formas da GPU, cinza, e um preenchimento na cor de
destaque que cresce do centro para fora. Estados: esperando (pulso leve), lendo, `n` de `total`, certo (verde e um sinal),
errado (balança, como a senha errada). O pulso é a placa mexendo na opacidade; com "Reduzir efeitos", não há pulso.

## Quem julga

- **`fprintd` simulado**: um serviço num D-Bus próprio, com roteiro (certo, errado, sujo, rápido, dedo repetido, desligado,
  ocupado). Baseado nas simulações do próprio fprintd, para não testar o Glove contra a ideia que o Glove faz dele.
- **PAM**: `pamtester` num contêiner com os arquivos que o pacote instala, com e sem digital.
- **Telas**: sessão oculta. O greetd falso já existe nos testes do login.
- **Leitor de verdade**: o roteiro de 20 + 20 toques, feito pelo usuário no L14.

## Riscos

- **Ficar trancado de fora** por um erro no PAM: o módulo falha sempre para a senha; o pacote só troca um arquivo depois de
  conferi-lo; a Ajuda diz como desfazer pelo modo de recuperação.
- **O driver do L14**: projeto novo e de um autor só, e troca uma biblioteca do Debian. Não entra no pacote do Glove; se for
  oferecido, é numa opção à parte que diz de onde vem. A decisão fica com o usuário.
- **Dedo no lugar da senha**: a digital é mais fácil de forçar do que a senha. Remover todos os dedos devolve tudo como era.
