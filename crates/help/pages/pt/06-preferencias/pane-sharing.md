# Compartilhamento

Dá um nome ao computador e liga ou desliga os serviços que deixam outros computadores da rede usarem este. Abra em Preferências ▸ Compartilhamento.

## Nome do computador

- “Nome do computador” é o nome que identifica este computador. Escreva o nome novo e clique em “Mudar”. O botão só fica disponível quando o nome escrito é diferente do atual.
- Abaixo do campo, “Na rede: ….local” mostra o endereço pelo qual os outros computadores da rede acham este.

## Serviços

A lista mostra só os serviços que estão instalados no sistema. Clique na linha de um serviço para ligar ou desligar; a caixa marcada indica que ele está ligado.

- “Sessão Remota”: outros computadores entram neste pelo SSH. Ligado, a linha mostra como entrar, no formato ssh usuário@endereço.
- “Compartilhamento de Arquivos”: pastas compartilhadas com Windows e outros (Samba).
- “Compartilhamento de Impressoras”: outros computadores usam as impressoras deste.

Se nenhum estiver instalado, o painel diz “Nenhum serviço de compartilhamento instalado.” e sugere instalar o OpenSSH (sessão remota) ou o Samba (arquivos) pelo sistema.

## Permissão de administrador

Mudar o nome do computador e ligar ou desligar um serviço são mudanças no sistema: ele pode pedir a senha de administrador. Se a permissão não for dada, o painel avisa: “Não deu certo: o sistema pediu permissão de administrador e ela não foi dada.”

Enquanto a mudança é feita aparece “Aplicando…”; no fim, o painel diz o que mudou.
