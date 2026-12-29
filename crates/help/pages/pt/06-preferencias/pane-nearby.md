# Aparelhos por Perto

Encontra os outros computadores com Glove na mesma rede, pareia este com eles, usa um teclado e um mouse em todos e leva arquivos de um para o outro. Só funciona entre computadores com Glove. Abra em Preferências ▸ Aparelhos por Perto.

## Parear dois computadores

- Abra Preferências ▸ Aparelhos por Perto nos dois.
- Em um deles, clique no nome do outro e em “Parear…”.
- O mesmo código de 6 números aparece nas duas telas. Compare os dois.
- Se forem iguais, clique em “É o Mesmo Código” nos dois. Se forem diferentes, clique em “Cancelar”: outro aparelho pode estar no meio do caminho.

Só é preciso fazer isso uma vez. Depois, os dois se reconhecem sozinhos, mesmo que o endereço na rede mude, e a conversa entre eles é cifrada.

## A lista

- “Pareado, com o teclado e o mouse ligados” (luz verde): tem um lugar ao lado deste, e a seta pode passar para ele.
- “Pareado, por perto” (luz verde): está ligado e na mesma rede.
- “Pareado, longe ou desligado” (luz cinza): já foi pareado, mas não está na rede agora.
- “Encontrado na rede” (luz azul): ainda não foi pareado.
- “Tem o nome de um computador pareado, mas não é ele” (luz laranja): acontece quando o Glove foi reinstalado no outro computador. Se foi isso, esqueça o antigo e pareie de novo. Se não foi, não pareie.

“Esquecer…” desfaz o pareamento nos dois computadores. Se o outro estiver desligado, este já deixa de aceitá-lo.

## Um teclado e um mouse para todos

- Pareie os computadores e, no desenho desta tela, escolha qual deles está à esquerda, à direita, acima ou abaixo deste. Basta fazer isso em um: o outro aprende o lado oposto e mostra um aviso.
- Empurre a seta contra aquele lado da tela: ela passa para o outro computador, na mesma altura, e o teclado vai junto. Encostar de leve não basta, e os cantos não contam.
- Para voltar, empurre a seta contra o lado por onde ela entrou.
- Super+Esc traz tudo de volta na hora. No teclado do outro computador, Super+Esc manda embora a seta que veio daqui.

As teclas valem com o layout do teclado escolhido no outro computador. Se a rede cair ou o outro for desligado, o teclado e o mouse voltam para este em cerca de um segundo, e nenhuma tecla fica presa.

Os dois computadores precisam estar ligados, com a sessão aberta e com a mesma versão do Glove. Quando o outro está com a tela bloqueada, a seta não entra, e uma senha pedida lá é digitada no teclado de lá. Para permitir os dois casos, marque naquele computador “Aceitar o teclado dos outros também no bloqueio e nas senhas”.

## Copiar aqui e colar lá

- Copie um texto, uma imagem, arquivos ou pastas neste computador (Ctrl+C).
- Passe a seta para o outro computador e cole lá (Ctrl+V), no Arquivos, na mesa ou em outro app.
- O contrário também vale: o que você copiar lá volta junto com a seta.

Os arquivos só são trazidos quando você cola. Se demorar, uma janela mostra quanto falta e tem o botão “Cancelar”. Os originais continuam onde estão, mesmo que você tenha usado “Recortar”. O computador de onde eles vêm precisa continuar ligado até o fim.

O que um gerenciador de senhas copia não vai para o outro computador. Para não levar nada, desmarque “Levar junto o que foi copiado”.

## Enviar arquivos

- No Arquivos, clique com o botão direito nos arquivos ou nas pastas, escolha “Enviar para” e o computador. Ele precisa estar pareado e por perto, mas não precisa ter um lugar ao lado deste.
- No outro computador, uma janela mostra o que vai chegar. Os arquivos só vão depois de clicar em “Aceitar”, e chegam na pasta Downloads.
- As duas telas mostram o progresso, e “Cancelar” em qualquer uma delas interrompe o envio.

## Quem pode me encontrar

- “Ninguém”: este computador não aparece em nenhum outro.
- “Só os pareados”: é como vem. Com esta tela aberta, todos na rede o encontram, para poder parear; com ela fechada, só os pareados o reconhecem.
- “Todos na rede”: qualquer computador com Glove na rede vê o nome deste e pode pedir para parear, mesmo com esta tela fechada. O pedido abre uma janela com o código.

Nas redes de hotéis, cafés e aeroportos, prefira “Só os pareados” ou “Ninguém”.

## Se o outro computador não aparece

- Confira se os dois estão na mesma rede. Algumas redes de visitantes não deixam um aparelho falar com o outro.
- Deixe esta tela aberta nos dois.
- Se o firewall estiver ligado, esta tela mostra o botão “Liberar no Firewall…”, que pede a senha de administrador. Faça isso nos dois. O firewall fica em Preferências ▸ Segurança.
- “O programa que acha os computadores por perto (glove-nearby) não está instalado”: instale pelo Terminal, com sudo apt install glove-nearby.
