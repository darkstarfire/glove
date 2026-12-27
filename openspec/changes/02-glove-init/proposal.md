# Proposta: o Glove Init

> **Congelada em 27/12/2026.** O Glove Init funciona e ficou no canal Testes (ramo `testing`,
> v0.16.0-teste.4), mas não recebe funções novas, e o Glove continua ligando pelo systemd.
>
> Por quê, com o que foi medido:
> - Na GTX 1080 do mantenedor, a tela de login aparece nos mesmos ~9 s desde o kernel pelos
>   dois inits. O que segura o boot é o kernel e o driver da NVIDIA.
> - Na VM, o Glove Init ganhou 2 s e 45 MB.
> - Completar o Glove Init em cima do Debian é imitar o systemd: o login1, os timers, o
>   journald, o relógio, o apt reiniciando serviços, os "static nodes" (o `loop`). E isso
>   para sempre, a cada versão do Debian, sem ganho que se sinta.
>
> O que foi aproveitado: o canal Testes; o script da tela de login (a NVIDIA e a troca de
> terminal valendo também com o greetd.toml próprio); o Plymouth saindo sem deixar a imagem;
> o boot pelo systemd sem esperar a rede e com a NVIDIA carregando em paralelo (0.15.257).
>
> Se a independência do systemd virar objetivo do produto, o caminho é outra base (o Devuan,
> com apt e .deb; ou o Gentoo, se o Glove virar uma distribuição própria), numa proposta
> nova, e não este init imitando o systemd no Debian.

## Por quê

Hoje quem liga o Glove OS é o systemd, do Debian:
- ele é o PID 1;
- ele cuida dos serviços (o logind, o journald, o udev, o timesyncd);
- ele cuida da sessão do usuário (o PipeWire e os portais como unidades `--user`).

O mantenedor quer o Glove mais independente e mais leve, com peças próprias e simples de
entender. O init é a primeira delas. Ele também é a peça mais perigosa: **se o init não
funcionar, o computador não liga**. Por isso esta proposta começa pela volta automática, e só
depois pelo init.

Decisão do mantenedor (27/12/2026): começar o init agora. Isso tira esta change da espera de
12/12, e só esta. As outras fases continuam como estão no roteiro.

## O Que Muda

### 1. A volta automática vem antes do init ("tenta, volta, remove")
- **Tenta:** o init novo entra no menu de boot como uma entrada nova. A entrada do systemd continua
  lá, sem mudança.
- **Volta:** cada boot pela entrada nova gasta uma tentativa (são 3). A volta acontece em qualquer
  um destes casos:
  - o init não chega à área de trabalho;
  - o kernel entra em pânico e reinicia sozinho em 10 s (`panic=10`);
  - o computador trava e o watchdog reinicia, ou você desliga no botão.

  Nesses casos a tentativa não é devolvida. Sem tentativas, o boot seguinte volta sozinho para o
  systemd. Nenhuma peça do init novo precisa funcionar para essa volta acontecer: quem decide é o
  carregador de boot, antes do init rodar.
- **Remove:** quando a sessão chega à área de trabalho, o Glove devolve as tentativas e marca o
  init como bom. Não é preciso esperar meses.
  - Depois de 3 boots bons seguidos, a entrada nova vira a padrão.
  - A do systemd sai do menu e fica só em "Reparar o Glove".
  - Os arquivos do systemd ficam no disco como reserva até uma change futura (veja "Fora de escopo").
- Até o Glove Boot existir (`03-glove-boot`), quem conta as tentativas é o GRUB: o bloco de
  ambiente dele (`grubenv`) e o `save_env`. O instalador do Glove OS formata a raiz em ext4, onde o
  GRUB consegue gravar esse bloco. Em outro sistema de arquivos (btrfs, LVM, RAID), o Glove
  **recusa** ativar o init novo e explica o motivo: sem as tentativas não há volta segura.

### 2. O init em duas peças
- **`glove-init`, o PID 1 mínimo:**
  - monta o básico (`/proc`, `/sys`, `/dev`, `/run`);
  - recolhe os processos órfãos;
  - recebe os sinais de desligar e reiniciar;
  - inicia o supervisor e o reinicia se ele cair.

  Não lê configuração nem fala com a rede. Quanto menos ele faz, menos ele quebra: a meta é
  caber em poucas centenas de linhas.
- **`glove-svc`, o supervisor de serviços:**
  - lê os serviços e resolve as dependências entre eles;
  - inicia, vigia, reinicia com limite e para na ordem certa;
  - guarda os logs.

  Se ele cair, o PID 1 o inicia de novo, e os serviços continuam rodando.

### 3. Os serviços
- **O formato:** um arquivo `.toml` simples por serviço, em `/usr/lib/glove/services` (do sistema)
  e `/etc/glove/services` (do administrador). O comando é uma lista de palavras, sem shell no
  meio.
- **Os pacotes do Debian:** eles trazem só as unidades do systemd. O `glove-svc` lê **o subconjunto
  comum** delas: `ExecStart`, `User`, `Type=simple|exec|forking|notify|dbus|oneshot`, `Restart`,
  `Environment`, `Requires`/`Wants`/`After` e o protocolo `sd_notify` (o `NOTIFY_SOCKET`).
  - Uma unidade com algo fora desse subconjunto não é adivinhada: o serviço aparece como "não
    suportado" e o log diz qual opção faltou.
  - A lista do que foi testado fica no `design.md`.
- **O boot:** montar o `/etc/fstab`, checar e remontar a raiz, os `tmpfiles.d` (o subconjunto que o
  Debian usa), o `sysctl`, o nome da máquina, os módulos, a semente do gerador aleatório e o swap.
- **O desligamento:** parar os serviços na ordem inversa e mandar TERM a todos. Os que não saírem
  no prazo recebem KILL. Depois vêm `sync`, desmontar e `reboot(2)`. Nenhum disco fica sujo.
- **A sessão do usuário:** o PipeWire, o WirePlumber e os portais rodam hoje como unidades `--user`
  do systemd. Com o init novo, eles passam a ser serviços da sessão, iniciados pelo
  `glove-svc --user` quando o usuário entra.
- **Na tela:** Preferências ▸ Serviços mostra os serviços do init novo (estado, log, iniciar e
  parar), como já mostra os do systemd.

### 4. O glove-seat (no lugar do logind)
- **O assento:** dá a placa de vídeo e a entrada à sessão ativa e tira na troca. É o que o compositor
  pede hoje ao logind pelo libseat.
- **O protocolo:** ele fala o **protocolo do seatd**. O compositor (smithay), o Xwayland e as
  ferramentas que usam o libseat funcionam sem mudança.
- **O D-Bus:** ele oferece no D-Bus **a parte do `org.freedesktop.login1`** que o sistema usa:
  - a sessão ativa, que o polkit pergunta;
  - `Inhibit` e `PrepareForSleep`, que a tela de bloqueio usa;
  - `PowerOff`, `Reboot`, `Suspend` e `Hibernate`, que a bateria e o fim de sessão usam.

### 5. Onde se testa
- **Primeiro numa VM QEMU**, no CI e na máquina de desenvolvimento, com uma imagem do Glove OS.
- **Depois no ThinkPad do mantenedor**, pelo canal **Testes** das atualizações. Essa é a change
  `canais-de-atualizacao`, um pré-requisito: o init só chega ao canal Estável depois de aprovado
  no Testes.
- **Nunca na máquina principal** antes disso. A máquina de desenvolvimento não troca de init.

## Pronto quando

O que se mede:
- **A volta:** em 100 boots seguidos na VM, com um init de propósito quebrado de cinco jeitos, o
  boot seguinte é sempre pelo systemd, sem ação de ninguém. Os cinco jeitos:
  1. sai na hora;
  2. entra em pânico;
  3. trava, e o watchdog da VM reinicia;
  4. não monta a raiz;
  5. a sessão não abre.
- **A confiabilidade:** 200 boots seguidos na VM chegam à tela de login, sem falha.
- **O desligamento:** 200 desligamentos seguidos na VM, todos limpos (o `fsck` da raiz sem nada a
  corrigir), cada um em menos de 3 s.
- **O tempo:** do kernel à tela de login, o init novo fica **igual ou abaixo** do systemd na mesma
  VM e no ThinkPad (média de 20 boots de cada).
- **O tamanho:** o `glove-init` (PID 1) usa menos de 2 MB de memória. O `glove-svc`, com os
  serviços do Glove OS rodando, usa menos de 8 MB.
- **Os processos órfãos:** num teste com 10 000 processos órfãos, ao fim sobram 0 zumbis.
- **Os serviços:** os que rodam hoje no Glove OS iniciam e funcionam pelo init novo. Cada um tem
  um teste do que faz, como "o Wi-Fi conecta" ou "o pendrive monta":
  - dbus, NetworkManager e wpa_supplicant;
  - polkit e udisks2;
  - udev e cron;
  - a tela de login;
  - o serviço da bateria;
  - o persistenced da NVIDIA, quando houver.
- **A sessão:** no ThinkPad pelo canal Testes, a sessão completa funciona com o init novo:
  - som (o PipeWire);
  - Wi-Fi;
  - pendrive (o udisks);
  - pedir senha (o polkit);
  - suspender e voltar;
  - bloquear a tela;
  - trocar de usuário;
  - desligar.

  O mantenedor confirma, e só então o init vai para o Estável.

## Capacidades

### Novas Capacidades

- `glove-init`: o PID 1, o supervisor, os serviços, o desligamento, a volta automática e o glove-seat.

### Capacidades Modificadas

- Nenhuma de imediato. A Preferências ▸ Serviços ganha os serviços do init novo, sem mudar os do
  systemd.

## Depende de

- `canais-de-atualizacao`: o canal Testes (o ramo `testing` e o suite `glove-testing` no apt), proposta em `openspec/changes/canais-de-atualizacao`.
- A consolidação da §8 do roteiro, na parte dos privilégios: o polkit no lugar do `sudo -S`. O
  glove-seat responde ao polkit, e o `sudo -S` deixaria a sessão sem a volta.

## Fora de escopo

- **Desinstalar o systemd do Debian.** Muitos pacotes do Debian dependem do `libsystemd0` e do
  `systemd`. Os arquivos continuam no disco como reserva de recuperação, e a entrada dele só sai do
  menu. Tirar o pacote é uma change futura, depois do init novo provado no Estável.
- **Trocar o udev, o D-Bus ou o PAM.** O `systemd-udevd` e o `dbus-daemon` continuam, iniciados
  pelo init novo.
- **Trocar o journald por completo.** O `glove-svc` guarda os logs dos serviços. O `journalctl` não
  enxerga esses logs, e a Preferências ▸ Serviços mostra os dois.
- **O Glove Boot** (`03-glove-boot`). Aqui o carregador é o GRUB de hoje, só com as tentativas.
- **Compatibilidade completa com o systemd:** sockets, timers, cgroups por serviço, `systemctl`
  inteiro. Só entra o subconjunto que os serviços do Glove OS usam, medido.
- **O Glove OS BSD**, que já tem o próprio init.
