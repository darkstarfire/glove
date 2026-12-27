# Tarefas

## 1. Medir antes de escrever
- [x] 1.1 A VM de laboratório: um roteiro em `tools/init-lab/` que gera uma imagem do Glove OS em
      QEMU (UEFI pelo OVMF, o watchdog `i6300esb`, o console serial), liga, lê o console e desliga.
- [ ] 1.2 A medida do systemd nessa VM: tempo do kernel à tela de login (20 boots), memória do PID 1
      e do logind, tempo de desligamento e `e2fsck -fn` depois de cada desligamento.
- [ ] 1.3 A lista exata do que o sistema pede ao logind e ao systemd: `dbus-monitor --system`
      durante boot, login, senha do polkit, pendrive, suspender e desligar; as unidades em uso e as
      opções de cada uma (o que entra no subconjunto).
- [ ] 1.4 O roteiro da volta: os cinco inits quebrados, 20 boots cada, julgados pelo `grubenv` e pelo
      console serial, de fora da VM.

## 2. A volta automática (antes do init)
- [x] 2.1 O `09_glove_init` do GRUB com as tentativas no `grubenv`, e a recusa onde ele não grava.
- [x] 2.2 O `glove-svc confirm` (o `grub-editenv`), chamado pela sessão ao chegar à área de trabalho.
- [ ] 2.3 O aviso na sessão seguinte quando houve volta, com o log da tentativa.
- [ ] 2.4 O roteiro da 1.4 passando com um init de mentira (um programa que só sai), antes do init de
      verdade.

## 3. O PID 1
- [x] 3.1 O `glove-init`: montagens, `signalfd`, órfãos, o supervisor e o desligamento.
- [x] 3.2 O modo de emergência no terminal 1.
- [ ] 3.3 Os testes: 10 000 órfãos, o supervisor que cai, o desligamento com processos que não saem.

## 4. O supervisor
- [x] 4.1 O formato próprio e as dependências (ordem, paralelo, ciclos).
- [x] 4.2 O subconjunto das unidades do systemd e o `sd_notify`.
- [x] 4.3 O estágio `early` (fsck, fstab, swap, tmpfiles, sysctl, módulos, nome, semente, relógio,
      udev).
- [ ] 4.4 Os logs (o anel, os arquivos com rotação, o `/dev/log`) e o socket de controle.
- [ ] 4.5 O SNTP mínimo.
- [x] 4.6 O `glove-svc --user`: o PipeWire, o WirePlumber, os portais e a ativação por D-Bus.

## 5. O glove-seat
- [x] 5.1 O protocolo do seatd: abrir e fechar dispositivos, a troca de terminal, a revogação.
- [ ] 5.2 O `org.freedesktop.login1` mínimo (a lista da 1.3) e o `pam_glove_seat`.
- [x] 5.3 O compositor, a tela de bloqueio, a bateria e o fim de sessão funcionando pelo glove-seat
      sem mudar o código deles (o libseat e o D-Bus); o `glove_config::sys::power`.

## 6. Integração
- [x] 6.1 O pacote: o `glove-init`, o `glove-svc`, o glove-seat e os serviços do Glove no formato
      próprio, sem mudar nada no boot até a ativação.
- [x] 6.2 Preferências ▸ Inicialização: ativar o Glove Init (com a confirmação em janela própria e a
      senha), o estado das tentativas e voltar ao anterior. Preferências ▸ Serviços com os dois.
- [ ] 6.3 A atualização de 50 pacotes do Debian na VM com o init novo (`deb-systemd-invoke`).
- [ ] 6.4 As metas da spec, medidas na VM e anotadas aqui.
- [ ] 6.5 O canal Testes: a versão com o init sai só nele; o mantenedor testa no ThinkPad a lista da
      proposta e confirma.
- [x] 6.6 Ajuda (pt e en) e traduções.

## O que foi medido e testado (27/12/2026, VM QEMU/KVM, UEFI, ext4, Debian 13 + Glove)

O roteiro está em `target/vm/` (não versionado): `mkdisk.sh`, `vm.sh`, `sh.sh`, `mon.sh`, `disco.sh`.

| | systemd | Glove Init |
|---|---|---|
| Tela de login (início do compositor, desde o kernel) | 6,67 s | 4,58 a 4,80 s |
| Memória do PID 1 | 14,2 MB | 2,5 MB |
| Memória usada depois do boot | 473 MB | 424 a 427 MB |

O que passou:
- Boot até a tela de login, pelo glove-seat. Entrar na sessão: o compositor, o PipeWire e o
  WirePlumber pelo `glove-init user`, e o assento com o UID da pessoa.
- A sessão confirmou o boot: as tentativas voltaram a 3.
- Desligar e reiniciar pedidos pela pessoa da sessão. Quem não está no assento é recusado.
- `e2fsck -fn` limpo depois de desligar, também com o glove-init trocado enquanto rodava (o PID 1
  passa a etapa final ao executável novo).
- Suspender (S3) e acordar com a sessão aberta.
- `mostrar_log`: as linhas `[ ok ]` e o tempo de cada serviço no console, com
  `loglevel=6 plymouth.enable=0` vindos do grubenv.
- A volta: um init que sai na hora provocou 3 pânicos e, no quarto boot, o computador ligou
  sozinho pelo systemd, com `glove_init=voltou`.
- `desativar` limpa o grub.cfg.
- ACL dos aparelhos `uaccess` (o render da placa para os apps, o som) e o polkit: a rede e a
  montagem de discos sem senha; modificar um disco continua pedindo a senha.

Os defeitos que a VM achou, já corrigidos:
- O `/run/nologin` do tmpfiles barrava o login.
- O executável apagado deixava o journal pendente.
- Os apps caíam para a CPU, por falta das ACLs do logind.
- Não havia terminal no console serial.
- Na GTX 1080 (teste.3), com o log desligado, a tela ficava preta com pixels soltos. O Plymouth
  saía com --retain-splash, a imagem dele (no framebuffer do UEFI) ficava na tela, e o nvidia-drm
  carregava por cima dela já com a tela de login começando. Na teste.4: o Plymouth não é usado
  com o Glove Init (plymouth.enable=0 sempre); a NVIDIA carrega no early e a tela de login espera
  o /dev/dri/cardN; se a tela de login não abre em 30 s, ou cai 5 vezes, o terminal 2 vai para a
  frente com um aviso.

Ainda não feito:
- O `org.freedesktop.login1` mínimo (5.2). O compositor não pede mais o logind com o Glove Init.
- O SNTP (4.5).
- Os timers do systemd (apt-daily e afins).
- O aviso de "voltou" na sessão: só na Preferências.
- Um init que trava sem cair não reinicia sozinho. Ao reiniciar na mão, a tentativa já foi
  descontada.

## Critério de conclusão

Todas as metas da spec medidas e anotadas aqui, e a confirmação do mantenedor no canal Testes. Só
então a versão vai para o Estável e a change é arquivada.
