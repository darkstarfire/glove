# Delta for glove-init

## ADDED Requirements

### Requirement: Volta automática ao init anterior

O Glove OS MUST voltar sozinho ao init anterior quando o Glove Init não levar a sessão até a área de
trabalho. A volta MUST ser decidida pelo carregador de boot, antes de o init rodar, sem depender de
nenhuma peça do Glove Init. O Glove MUST recusar a ativação do Glove Init onde o carregador não
consegue gravar as tentativas.

#### Scenario: O init novo trava

- **WHEN** o Glove Init trava no boot e o computador é reiniciado (pelo watchdog ou no botão)
- **THEN** cada boot pela entrada nova gasta uma tentativa, e, sem tentativas, o boot seguinte é
  pelo init anterior, sem nenhuma escolha do usuário

#### Scenario: O kernel entra em pânico

- **WHEN** o Glove Init termina ou entra em pânico
- **THEN** o kernel reinicia em 10 s e a tentativa já foi descontada

#### Scenario: A sessão chega à área de trabalho

- **WHEN** a sessão do Glove chega à área de trabalho pelo Glove Init
- **THEN** as tentativas voltam a 3, e depois de 3 boots bons seguidos a entrada nova é a padrão e a
  anterior sai do menu (fica em "Reparar o Glove")

#### Scenario: O usuário fica sabendo da volta

- **WHEN** o computador volta ao init anterior
- **THEN** a sessão seguinte avisa que o Glove Init não iniciou e oferece o log da tentativa

#### Scenario: Disco onde o GRUB não grava

- **WHEN** o `grubenv` está num btrfs, LVM, RAID ou disco criptografado
- **THEN** ativar o Glove Init é recusado com o motivo, e nada muda no boot

### Requirement: PID 1 mínimo

O `glove-init` MUST montar os sistemas de arquivos básicos, recolher todo processo órfão, iniciar e
reiniciar o supervisor e desligar de forma ordenada. Ele MUST NOT ler configuração, usar a rede ou
depender de biblioteca além da libc.

#### Scenario: Processos órfãos

- **WHEN** 10 000 processos órfãos terminam
- **THEN** sobram 0 zumbis

#### Scenario: O supervisor cai

- **WHEN** o `glove-svc` termina
- **THEN** o PID 1 o inicia de novo, os serviços continuam rodando, e depois de 5 quedas num minuto
  entra o modo de emergência

#### Scenario: Modo de emergência sem ninguém

- **WHEN** o modo de emergência fica 60 s sem tecla
- **THEN** o computador reinicia pelo init anterior

### Requirement: Supervisão de serviços

O `glove-svc` MUST iniciar os serviços na ordem das dependências, vigiá-los, reiniciá-los com
limite, guardar os logs e pará-los em ordem inversa. Ele MUST ler o formato próprio e o subconjunto
documentado das unidades do systemd, com o protocolo `sd_notify`, e MUST marcar como "não suportada"
a unidade com uma opção fora dele, dizendo qual.

#### Scenario: Unidade com opção desconhecida

- **WHEN** uma unidade usa `Sockets=` ou outra opção fora do subconjunto
- **THEN** o serviço não é iniciado, aparece como "não suportado" e o log diz a opção

#### Scenario: Ciclo de dependências

- **WHEN** os serviços A e B dependem um do outro
- **THEN** os dois são recusados, e o log mostra o ciclo, sem travar o boot

#### Scenario: Serviço que cai

- **WHEN** um serviço com `restart = "on-failure"` termina com erro
- **THEN** ele é reiniciado com espera crescente, até o limite, e o motivo fica no log

### Requirement: Desligamento limpo

O desligamento e o reinício MUST parar os serviços, terminar os processos, gravar os discos e
desmontá-los em menos de 3 s em uso normal, sem deixar o sistema de arquivos a corrigir.

#### Scenario: 200 desligamentos

- **WHEN** a VM desliga 200 vezes seguidas
- **THEN** o `e2fsck -fn` da raiz não acha nada a corrigir em nenhuma delas

### Requirement: Assento e sessões (glove-seat)

O glove-seat MUST dar a placa de vídeo e a entrada só à sessão ativa e revogá-las na troca. Ele MUST
falar o protocolo do seatd e oferecer no D-Bus a parte do `org.freedesktop.login1` que o polkit, a
tela de bloqueio, a bateria e o fim de sessão usam.

#### Scenario: Troca de usuário

- **WHEN** a sessão do usuário A sai da frente e entra a do usuário B
- **THEN** o compositor de A perde o mestre da placa de vídeo e a entrada antes de B recebê-los

#### Scenario: Pedido de senha

- **WHEN** um app pede uma ação de administrador pelo polkit
- **THEN** o polkit reconhece a sessão ativa pelo glove-seat e mostra o pedido de senha do Glove

#### Scenario: Suspender

- **WHEN** o computador vai suspender
- **THEN** o sinal `PrepareForSleep` chega e a tela bloqueia antes da suspensão, como com o logind

### Requirement: Metas de pronto

O Glove Init MUST cumprir, medidos de fora da VM:
- 100 boots com inits quebrados de cinco jeitos, todos voltando ao anterior;
- 200 boots bons seguidos;
- 200 desligamentos limpos, cada um em menos de 3 s;
- do kernel à tela de login, igual ou abaixo do systemd (média de 20 boots);
- o PID 1 com menos de 2 MB de memória e o supervisor com menos de 8 MB;
- cada serviço da lista da proposta funcionando no seu teste.

Ele MUST chegar ao canal Estável só depois da confirmação do mantenedor no canal Testes.

#### Scenario: Antes do Estável

- **WHEN** alguma meta não é cumprida, ou o mantenedor não confirmou no ThinkPad
- **THEN** o Glove Init fica só no canal Testes
