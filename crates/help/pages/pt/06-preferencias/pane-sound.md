# Som

Este painel escolhe o alerta sonoro, os dispositivos de saída e de entrada de som e os volumes. Tem três abas e, embaixo de todas, o volume de saída.

## Efeitos Sonoros

- Escolher um alerta sonoro: Gota, Sino, Vidro, Bolha, Toque ou Sopro. Clicar num alerta o escolhe e o toca; clicar de novo no já escolhido toca outra vez. O padrão é Vidro.
- Volume do alerta: de “Baixo” a “Alto”. O padrão é 70%.
- Tocar retorno ao mudar o volume: um som curto ao mudar o volume. Vem ligado.

## Saída

- Escolher um dispositivo para a saída de som: a lista mostra o nome e o tipo de cada saída (Interno, HDMI, USB, Bluetooth ou Virtual). Clique numa linha para passar o som para ela.

## Entrada

- Escolher um dispositivo para a entrada de som: a lista mostra o nome e o tipo de cada entrada. Clique numa linha para usá-la.
- Volume de entrada: de “Baixo” a “Alto”, para a entrada em uso.

## Embaixo de todas as abas

- Volume de saída: o volume geral do computador. Aumentar o volume com o som mudo tira o mudo.
- Mudo: cala a saída de som sem mexer no volume.
- Mostrar volume na barra de menu: põe o controle de volume na barra. Vem ligado.

## Quando a lista não aparece

As abas Saída e Entrada dependem do PipeWire, o serviço de som do sistema. Se ele não responder, o painel mostra “O PipeWire não respondeu (o comando pw-dump não está disponível).” e os volumes ficam sem uso. Sem nenhum dispositivo, a lista mostra “Nenhum dispositivo encontrado.”.
