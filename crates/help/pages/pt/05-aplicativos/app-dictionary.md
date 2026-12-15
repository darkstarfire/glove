# Dicionário

O Dicionário procura palavras nos dicionários instalados no computador. Ele lê dicionários livres nos formatos StarDict e DICT e funciona sem internet.

## Abrir

- Abra o Dicionário pela pasta Aplicativos do Arquivos ou pela Busca Rápida (Super+espaço).

## Usar

- Digite a palavra no campo Procurar palavra. As entradas que começam com o que você digitou aparecem à esquerda (a palavra exata primeiro) e a definição da escolhida, à direita. Acentos e maiúsculas não precisam ser exatos.
- Clique em outra entrada da lista para ver a definição dela.
- Com mais de um dicionário instalado, os botões do alto escolhem em qual procurar; Todos procura em todos.
- As setas da barra (ou Ctrl+[ e Ctrl+]) voltam e avançam pelas entradas que você já viu.
- Os botões − e + (ou Ctrl+- e Ctrl++) diminuem e aumentam a letra da definição.
- Ctrl+F leva o cursor ao campo de busca.

## Instalar dicionários

- Pelo sistema: instale um pacote de dicionário, por exemplo com o comando sudo apt install dict-freedict-por-eng no Terminal, e depois use Arquivo ▸ Recarregar Dicionários.
- Por um arquivo: Arquivo ▸ Adicionar Dicionário… e escolha o arquivo .ifo (StarDict) ou .index (DICT). O dicionário é copiado para ~/.local/share/glove/dictionaries.
- O Dicionário também lê os que estiverem em ~/.stardict/dic, /usr/share/stardict/dic e /usr/share/dictd.

## Atalhos

- Ctrl+[ ou Alt+←: Voltar.
- Ctrl+] ou Alt+→: Avançar.
- Ctrl++: Aumentar Fonte. Ctrl+-: Diminuir Fonte.
- Ctrl+F: ir para o campo de busca.
- Ctrl+W: Fechar.

## Limites

- Sem nenhum dicionário instalado, a janela mostra “Nenhum dicionário instalado.” e como instalar um.
- A lista mostra até 300 entradas por busca; digite mais letras para afinar.
