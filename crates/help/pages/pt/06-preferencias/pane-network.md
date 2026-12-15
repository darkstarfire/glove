# Rede

Este painel mostra o estado das conexões de rede, conecta a redes Wi-Fi e ajusta o endereço IP. Para abri-lo, vá em Preferências ▸ Rede ou, no menu Wi-Fi da barra, em “Abrir Preferências de Rede…”. O painel usa o NetworkManager do sistema; se ele não responder, o painel avisa e não mostra nada além disso.

## Mostrar

O menu “Mostrar:” escolhe entre “Status da Rede” e cada interface de rede do computador (Wi-Fi, Ethernet…).

## Status da Rede

A lista mostra cada interface com uma luz e uma frase.

- Luz verde: conectada e com endereço IP. A frase diz o endereço e, no Wi-Fi, o nome da rede.
- Luz amarela: conectando, ou conectada ainda sem endereço IP.
- Luz vermelha: cabo desconectado, interface desligada ou sem nenhuma rede.
- Clique duas vezes numa interface para configurá-la.

## Wi-Fi

A aba Wi-Fi aparece nas interfaces sem fio.

- Wi-Fi ligado: liga ou desliga o Wi-Fi.
- A lista mostra as redes ao alcance, com um cadeado nas que pedem senha e as barras de sinal. A rede em uso aparece com ✓.
- Buscar Redes: procura as redes de novo.
- Desconectar: sai da rede em uso.
- Conectar…: entra na rede escolhida na lista. Clicar duas vezes na rede faz o mesmo.

As redes abertas e as que já foram usadas conectam direto. As outras pedem a senha da rede Wi-Fi, numa janela com o botão “Conectar”. É a senha da rede, não a de administrador.

## TCP/IP

- Configurar IPv4: “Usando DHCP”, em que o roteador dá o endereço sozinho, ou “Manualmente”.
- Endereço IP, Máscara de sub-rede, Roteador e Servidores DNS: com DHCP, só mostram os valores em uso; em “Manualmente”, viram campos para digitar. Vários servidores DNS vão separados por vírgula.
- Endereço MAC: o endereço físico da interface, só para consulta.
- Aplicar: grava o que foi mudado nesta aba. Aqui a mudança não vale na hora: é preciso clicar em “Aplicar”.
- Reverter: desfaz o que foi digitado e volta aos valores em uso.

Os dois botões só ficam disponíveis depois de uma mudança e com a interface conectada a uma rede. Um endereço ou uma máscara que não valem são recusados com um exemplo do formato certo (192.168.0.20 e 255.255.255.0).

## Embaixo do painel

- O andamento e o resultado da última ação aparecem aqui, como “Conectando a…” ou “Não deu certo:” com o motivo.
- Mostrar o Wi-Fi na barra de menu: vem ligado.
