# Design: o Glove Init

## O que o systemd faz hoje no Glove OS (levantado em 27/12/2026, na máquina do mantenedor)

### Serviços do sistema rodando
| Serviço | Com o init novo |
|---|---|
| `dbus` | o `dbus-daemon --system`, iniciado pelo `glove-svc` |
| `systemd-udevd` | o mesmo binário, iniciado pelo `glove-svc` (ele roda sem o systemd como PID 1), mais o `udevadm trigger` e o `settle` no boot |
| `systemd-logind` | **o glove-seat** (seção 5) |
| `systemd-journald` | os logs do `glove-svc` (seção 4) |
| `systemd-timesyncd` | um cliente SNTP mínimo dentro do `glove-svc`, ligado só com rede |
| `NetworkManager`, `wpa_supplicant` | as unidades do Debian, pelo subconjunto (seção 3) |
| `polkit`, `udisks2` | as unidades do Debian; o polkit pergunta a sessão ao glove-seat |
| `cron` | a unidade do Debian |
| `glove-login` (greetd) | o serviço do Glove, no formato próprio |
| `glove-battery` | o serviço do Glove, no formato próprio |
| `nvidia-persistenced` | a unidade do Debian, quando o driver está instalado |
| `getty@tty1` | o `agetty` nos terminais 2 a 6, sob demanda |

### Serviços da sessão (`systemd --user`)
`pipewire`, `pipewire-pulse`, `wireplumber`, `filter-chain`, `xdg-desktop-portal`,
`xdg-document-portal`, `xdg-permission-store`, `dconf`, `gamemoded` e o `dbus` da sessão.

### O que o código do Glove pede ao systemd
| Onde | O que pede | Com o init novo |
|---|---|---|
| o compositor | o assento, pelo libseat, que usa o logind | o glove-seat, pelo protocolo do seatd |
| `compositor/src/lock.rs` | o `Inhibit` e o `PrepareForSleep` do login1; `systemctl suspend`/`hibernate` | o glove-seat no D-Bus; `glove-svc` com as mesmas ações |
| `compositor/src/ending.rs`, `login/src/main.rs` | `systemctl poweroff`/`reboot` | uma função só, `glove_config::sys::power(acao)`: com o init novo, o pedido vai ao `glove-svc`; com o systemd, ao `systemctl` |
| `power/src/bin/glove-battery.rs` | o login1 (suspender com a bateria no fim) | o glove-seat no D-Bus |
| `prefs/src/servicos.rs` | `systemctl show`, `systemctl --user` | o `glove-svc status`/`--user`, ao lado do systemd |
| `glove-setup-tool.sh` e o pacote | `systemctl enable`, `daemon-reload` | uma unidade e um serviço próprio para cada um; o pacote instala os dois |

Regra: o código **pergunta qual init está rodando** (o `glove-init` deixa o arquivo
`/run/glove/init`), e não supõe. As duas formas funcionam até o systemd sair de vez.

## 1. A volta automática pelo GRUB

O `/etc/grub.d/09_glove_init` cria a entrada nova antes das do Debian. O que ele gera:

```
# O que vem do grubenv: glove_init (try|on), glove_init_tries (0-3).
load_env glove_init glove_init_tries
if [ "$glove_init" = try ]; then set glove_init_on=1; fi
if [ "$glove_init" = on ]; then set glove_init_on=1; fi
if [ "$glove_init_on" = 1 ]; then
  if [ "$glove_init_tries" = 3 ]; then set glove_init_tries=2
  elif [ "$glove_init_tries" = 2 ]; then set glove_init_tries=1
  elif [ "$glove_init_tries" = 1 ]; then set glove_init_tries=0
  else set glove_init=off; fi
  save_env glove_init glove_init_tries
  if [ "$glove_init" != off ]; then set default="glove-init"; fi
fi
menuentry "Glove OS" --id glove-init { … linux … init=/usr/lib/glove/glove-init panic=10 … }
```

- **O desconto é antes do boot.** O GRUB desconta a tentativa e grava, e só então liga o kernel.
  Um init que trava já gastou a dele.
- **Só quem confirma é a sessão.** Ela chega à área de trabalho e manda `glove-svc confirm`, que
  grava `glove_init_tries=3` com o `grub-editenv`.
  - Depois de 3 confirmações seguidas, `glove_init=on`.
  - Com `on`, a entrada do systemd sai do menu na próxima atualização do GRUB.
- **Sem tentativas:** `glove_init=off`, e a entrada padrão volta a ser a do Debian. Na próxima
  sessão (pelo systemd), o Glove avisa "o Glove Init não iniciou; o computador voltou ao jeito
  anterior" e oferece o log da tentativa. O log fica em `/var/log/glove/init-<data>.log` e é
  gravado assim que a raiz fica gravável.
- **Onde o GRUB não grava** (o `grubenv` em btrfs, LVM, RAID ou com criptografia): o `save_env`
  falha. O Glove vê isso antes de ativar, pela localização do `/boot/grub/grubenv`, e se recusa a
  ativar.
- **Quando houver o Glove Boot** (`03-glove-boot`), as tentativas passam para ele, e o `BootNext` do
  UEFI protege o próprio carregador. O arquivo de tentativas muda de lugar; o comportamento, não.

## 2. O PID 1 (`glove-init`)

O que ele faz, em ordem:
1. Monta `/proc`, `/sys`, `/dev` (devtmpfs), `/run` e `/dev/pts`. Ignora as que o initramfs já
   montou.
2. Bloqueia todos os sinais e passa a recebê-los por `signalfd`. Fica como `PR_SET_CHILD_SUBREAPER`.
3. Inicia o `/usr/lib/glove/glove-svc` e escreve `/run/glove/init`.
4. Entra no laço:
   - `SIGCHLD`: `waitpid(-1, WNOHANG)` até não sobrar nenhum;
   - o supervisor saiu: reinicia, até 5 vezes por minuto, e depois cai no modo de emergência;
   - `SIGTERM`, `SIGINT` (o Ctrl+Alt+Del) ou `SIGUSR1`/`SIGUSR2` vindos do supervisor: desligar
     ou reiniciar.
5. **Desligar:** pede ao supervisor a parada ordenada (até 10 s). Depois: TERM a todos, 3 s de
   espera, KILL, `sync`, desmontar tudo (o que estiver ocupado é remontado só para leitura) e
   `reboot(2)`.
6. **O modo de emergência** acontece quando o supervisor não sobe, ou não monta a raiz como
   gravável:
   - mostra no terminal 1 o motivo e as três saídas: "reiniciar", "reiniciar pelo jeito anterior"
     (grava `glove_init=off`) e "um shell de root";
   - sem ninguém no teclado em 60 s, reinicia pelo jeito anterior.

O que ele **não** faz: não lê arquivo de configuração, não usa a rede, não aloca no laço, não tem
dependência fora da `libc` (o crate `libc` e o `std`). É um binário estático. Panic: `abort`, que
leva o kernel a reiniciar (`panic=10`) e ao desconto da tentativa.

## 3. O supervisor (`glove-svc`)

### O formato próprio
Exemplo, `/usr/lib/glove/services/glove-battery.toml`:

```toml
description = "A bateria do Glove"
exec = ["/usr/bin/glove-battery"]
user = "root"
needs = ["dbus"]
after = ["dbus"]
restart = "on-failure"   # always | on-failure | never
ready = "started"         # started | notify | dbus:org.glove.Battery | exit
stage = "system"          # early | system | session
```

### As unidades do Debian, pelo subconjunto
O que entra:
- **`[Unit]`:** `Description`, `Requires`, `Wants`, `After`, `Before`, `Conflicts` e
  `ConditionPathExists`.
- **`[Service]`:**
  - `Type`;
  - `ExecStartPre`, `ExecStart`, `ExecStartPost`, `ExecStop` e `ExecReload`;
  - `User`, `Group`;
  - `Environment`, `EnvironmentFile`;
  - `WorkingDirectory`;
  - `Restart`, `RestartSec`;
  - `TimeoutStartSec`, `TimeoutStopSec`;
  - `BusName`;
  - `PIDFile`;
  - `RuntimeDirectory`, `StateDirectory`;
  - `KillMode=process|control-group` (por grupo de processos, sem cgroup).
- **`[Install]`:** `WantedBy` e `Alias`.

As regras:
- Os prefixos `-`, `@`, `+` e `!` do `Exec` seguem o `systemd.service(5)`.
- Os especificadores `%i`, `%n` e `%t` são aceitos.
- Uma opção fora dessa lista que mude o comportamento (os `Protect*`, `Private*`, `Socket`,
  `Timer`) não é ignorada: o serviço fica "não suportado", e o log diz qual opção faltou.
- As exceções que o Glove trata ficam numa lista revisada, como o NetworkManager ou o polkit sem o
  sandbox do systemd.
- `enable` e `disable` leem os links de `/etc/systemd/system/*.wants`. O que o administrador ativou
  com o `systemctl` continua ativo com o init novo.

O `sd_notify`: o `glove-svc` cria o socket do `NOTIFY_SOCKET` e entende `READY=1`, `STATUS=`,
`MAINPID=`, `STOPPING=1` e `WATCHDOG=1`.

### Os estágios
- **`early`:** `fsck` da raiz se o `fstab` pedir, remontar como gravável, `/etc/fstab`, swap,
  `tmpfiles.d` (os tipos `d`, `D`, `f`, `L`, `z`, `Z`, `x` e `r`), `sysctl.d`, `modules-load.d`, o
  nome da máquina, a semente aleatória, o relógio do hardware e o `udevd` com `trigger` e `settle`.
- **`system`:** o resto, em paralelo, seguindo as dependências. Um ciclo de dependências é recusado
  inteiro, com o ciclo no log.
- **`session`:** o `glove-svc --user`, um por usuário que entra. O greetd inicia a sessão, e a
  sessão do Glove inicia esse supervisor.

### Os logs
- A saída de cada serviço vai para um anel na memória (64 KB por serviço) e para
  `/var/log/glove/services/<nome>.log`, com rotação em 1 MB × 3 arquivos.
- `glove-svc log <nome>` mostra o log, e a Preferências ▸ Serviços também.
- O `syslog(3)` dos programas antigos (o `/dev/log`) é recebido e vai para `system.log`.

### O controle
- Um socket em `/run/glove/svc.sock`, só para root e para o grupo `glove-admin`.
- Os comandos: `status`, `start`, `stop`, `restart`, `enable`, `disable`, `log`, `poweroff`,
  `reboot`, `suspend`, `hibernate` e `confirm`.
- O `systemctl` não é imitado. O Glove fala com o `glove-svc` pela biblioteca, e o terminal tem o
  comando `glove-svc`.

## 4. A sessão sem o `systemd --user`

O `glove-svc --user` lê `/usr/lib/systemd/user/*.service` pelo mesmo subconjunto. Isso cobre o
PipeWire, o WirePlumber e os portais, como o Debian os instala. Também lê
`~/.config/glove/services`.

O `dbus-daemon --session` também é iniciado por ele. A ativação por D-Bus (`SystemdService=`)
passa a ser atendida pelo próprio `glove-svc`, que escuta o `org.freedesktop.systemd1.Activator`
**só nesse ponto**.

## 5. O glove-seat

- **Um serviço `early`**, depois do `udevd`.
- **O socket do protocolo do seatd** em `/run/seatd.sock`. O libseat o acha sem configuração.
  - Ele abre e fecha a placa de vídeo e a entrada pela sessão.
  - Na troca de terminal (o `VT_SETMODE` com `VT_PROCESS`), ele tira o mestre da DRM e revoga a
    entrada (`EVIOCREVOKE`) antes de liberar.
- **No D-Bus do sistema**, o `org.freedesktop.login1` só com:
  - `Manager`:
    - `ListSessions`, `GetSession` e `GetSessionByPID`;
    - `Inhibit`;
    - `PowerOff`, `Reboot`, `Suspend` e `Hibernate`, com os `Can*`;
    - o sinal `PrepareForSleep`.
  - `Session`: `Active`, `Seat`, `User`, `Type`, `Class`, `State`, `Remote` e `Lock`/`Unlock`.
  - `Seat`: `ActiveSession` e `SwitchTo`.

  O polkit, o udisks e o NetworkManager perguntam só isso. A lista exata vem do teste com
  `dbus-monitor` na tarefa 1.3.
- **Quem é a sessão:** o greetd abre a sessão pelo PAM. O `pam_glove_seat` registra a sessão no
  glove-seat com o usuário, o terminal virtual e o PID. Ele fica no lugar do `pam_systemd` na pilha
  `/etc/pam.d/glove`, e só quando o init novo está rodando.

## 6. Quem julga

- **A volta:** um roteiro de teste em QEMU com o watchdog `i6300esb` (`-watchdog-action reset`).
  - Ele grava numa imagem cada um dos cinco inits quebrados.
  - Ele liga 20 vezes cada um e lê o `grubenv` e a entrada usada pelo console serial.
  - O juiz é a entrada que o GRUB escolheu, lida de fora da VM. O init novo não é ouvido.
- **O desligamento limpo:** depois de cada desligamento, um `e2fsck -fn` na imagem, de fora da VM.
- **O tempo:** pelo console serial, do `Linux version` até a linha da tela de login, com o relógio
  do QEMU. O mesmo roteiro mede o systemd. O `systemd-analyze` serve de comparação.
- **Os serviços:** um teste por serviço, de fora da VM, pelo SSH:
  - a VM ganha IP pelo NetworkManager;
  - o `udisksctl mount` de um disco extra pede autorização ao polkit;
  - o `pw-cli info 0` responde.
- **A sessão real:** o mantenedor, no ThinkPad, pela lista da proposta.

## Riscos

- **O NetworkManager e o polkit com o sandbox do systemd.** As unidades deles usam `Protect*` e
  `CapabilityBoundingSet`. Sem isso eles funcionam, com menos isolamento. Isso fica anotado, e o
  isolamento por `namespaces` vem numa change futura.
- **Um pacote do Debian que chama `systemctl` no `postinst`.** O `deb-systemd-invoke` e o
  `deb-systemd-helper` param sem erro quando o PID 1 não é o systemd. O que eles deixam de fazer, o
  `glove-svc` lê dos links de `.wants` no próximo boot. Isso é testado com a atualização de 50
  pacotes na VM.
- **O `udevd` sem o systemd.** Upstream ele é suportado só com o systemd. O Devuan e o Alpine usam o
  `eudev`, o fork do udev feito para rodar sem o systemd. Se uma versão nova do `systemd-udevd`
  parar de rodar sozinha, o caminho é o `eudev`. Isso é medido na VM a cada atualização do Debian.
