# Tarefas

## 1. Medir antes de escrever
- [ ] 1.1 A VM de laboratório: um roteiro em `tools/init-lab/` que gera uma imagem do Glove OS em
      QEMU (UEFI pelo OVMF, o watchdog `i6300esb`, o console serial), liga, lê o console e desliga.
- [ ] 1.2 A medida do systemd nessa VM: tempo do kernel à tela de login (20 boots), memória do PID 1
      e do logind, tempo de desligamento e `e2fsck -fn` depois de cada desligamento.
- [ ] 1.3 A lista exata do que o sistema pede ao logind e ao systemd: `dbus-monitor --system`
      durante boot, login, senha do polkit, pendrive, suspender e desligar; as unidades em uso e as
      opções de cada uma (o que entra no subconjunto).
- [ ] 1.4 O roteiro da volta: os cinco inits quebrados, 20 boots cada, julgados pelo `grubenv` e pelo
      console serial, de fora da VM.

## 2. A volta automática (antes do init)
- [ ] 2.1 O `09_glove_init` do GRUB com as tentativas no `grubenv`, e a recusa onde ele não grava.
- [ ] 2.2 O `glove-svc confirm` (o `grub-editenv`), chamado pela sessão ao chegar à área de trabalho.
- [ ] 2.3 O aviso na sessão seguinte quando houve volta, com o log da tentativa.
- [ ] 2.4 O roteiro da 1.4 passando com um init de mentira (um programa que só sai), antes do init de
      verdade.

## 3. O PID 1
- [ ] 3.1 O `glove-init`: montagens, `signalfd`, órfãos, o supervisor e o desligamento.
- [ ] 3.2 O modo de emergência no terminal 1.
- [ ] 3.3 Os testes: 10 000 órfãos, o supervisor que cai, o desligamento com processos que não saem.

## 4. O supervisor
- [ ] 4.1 O formato próprio e as dependências (ordem, paralelo, ciclos).
- [ ] 4.2 O subconjunto das unidades do systemd e o `sd_notify`.
- [ ] 4.3 O estágio `early` (fsck, fstab, swap, tmpfiles, sysctl, módulos, nome, semente, relógio,
      udev).
- [ ] 4.4 Os logs (o anel, os arquivos com rotação, o `/dev/log`) e o socket de controle.
- [ ] 4.5 O SNTP mínimo.
- [ ] 4.6 O `glove-svc --user`: o PipeWire, o WirePlumber, os portais e a ativação por D-Bus.

## 5. O glove-seat
- [ ] 5.1 O protocolo do seatd: abrir e fechar dispositivos, a troca de terminal, a revogação.
- [ ] 5.2 O `org.freedesktop.login1` mínimo (a lista da 1.3) e o `pam_glove_seat`.
- [ ] 5.3 O compositor, a tela de bloqueio, a bateria e o fim de sessão funcionando pelo glove-seat
      sem mudar o código deles (o libseat e o D-Bus); o `glove_config::sys::power`.

## 6. Integração
- [ ] 6.1 O pacote: o `glove-init`, o `glove-svc`, o glove-seat e os serviços do Glove no formato
      próprio, sem mudar nada no boot até a ativação.
- [ ] 6.2 Preferências ▸ Inicialização: ativar o Glove Init (com a confirmação em janela própria e a
      senha), o estado das tentativas e voltar ao anterior. Preferências ▸ Serviços com os dois.
- [ ] 6.3 A atualização de 50 pacotes do Debian na VM com o init novo (`deb-systemd-invoke`).
- [ ] 6.4 As metas da spec, medidas na VM e anotadas aqui.
- [ ] 6.5 O canal Testes: a versão com o init sai só nele; o mantenedor testa no ThinkPad a lista da
      proposta e confirma.
- [ ] 6.6 Ajuda (pt e en) e traduções.

## Critério de conclusão

Todas as metas da spec medidas e anotadas aqui, e a confirmação do mantenedor no canal Testes. Só
então a versão vai para o Estável e a change é arquivada.
