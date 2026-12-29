# Glove Forms

O Glove Forms desenha as telas dos apps do Glove. Cada tela é um arquivo .gform: um XML com as partes da tela (tela, grade, campo, botao…), que o app carrega e usa pelo id de cada parte. O Glove Forms muda o arquivo no lugar, sem reescrevê-lo: os comentários, a ordem e a indentação ficam como estavam.

## Abrir

- Clique em Glove Forms em Todos os Apps, ou procure por “Glove Forms” na Busca. Um arquivo .gform aberto no Arquivos abre nele.
- Pelo terminal: gforms abre uma tela nova; gforms tela.gform abre o arquivo.
- No Glove Code, com um .gform aberto, o botão Abrir no Glove Forms (em cima da tela, ao lado do XML) salva o arquivo e o abre aqui.

## A janela

- À esquerda, a paleta com as partes, em grupos: Contêineres (Coluna, Linha, Grade, Painel, Rolagem, Abas), Texto, Entrada e Outros.
- No meio, a tela como o app vai ter, dentro de uma janela com o título dela.
- À direita, o inspetor: os atributos da parte selecionada (ou da tela, sem seleção), com a linha do arquivo em que ela está.

## Montar a tela

- Clique numa parte da paleta para pô-la dentro do contêiner selecionado, ou logo depois da parte selecionada. Sem seleção, ela vai para o fim da tela.
- Arraste uma parte da paleta para a tela: a linha azul mostra onde ela vai entrar. Numa Linha ou Grade, o lugar é pela esquerda e pela direita; numa Coluna, por cima e por baixo.
- Clique numa parte da tela para selecioná-la; arraste-a para movê-la para outro lugar ou outro contêiner.
- Puxe a alça azul à direita da seleção para mudar a largura.
- Um contêiner vazio aparece tracejado, com o nome dele, para dar onde soltar.

## O inspetor

- Cada campo é um atributo. Mudar um campo muda só aquele atributo no arquivo; deixá-lo vazio tira o atributo.
- id é o nome com que o app acha a parte; dica é o texto que aparece com o ponteiro parado em cima; visivel e ativo aceitam sim e não.
- Apagar (ou a tecla Delete) tira a parte selecionada, com o que estiver dentro dela.

## Testar

- Desenhar e Testar, no alto à direita: em Testar, a tela funciona como no app (os campos aceitam texto, as caixas marcam), e nada muda no arquivo.

## Arquivo e desfazer

- Ctrl+S salva; Ctrl+Shift+S salva com outro nome; Ctrl+O abre outra tela; Ctrl+N começa uma tela nova. O título da janela mostra ● quando há o que salvar.
- Ctrl+Z desfaz e Ctrl+Shift+Z refaz as mudanças da tela (com o cursor fora dos campos do inspetor; um clique na tela tira o cursor de lá).
- Abrir no Glove Code abre o mesmo arquivo no editor. O que for salvo lá aparece aqui na hora; se aqui houver mudanças não salvas, um aviso oferece Recarregar.
- Um XML com erro mostra a linha e a coluna do erro e o botão Abrir no Glove Code.

## Um app com tela

- No Glove Code, Arquivo ▸ Novo Projeto ▸ Rust ▸ Glove Forms cria um projeto com a tela em screens/main.gform e o código que a carrega. Para outra tela no mesmo projeto, use Arquivo ▸ Nova Tela….

## Limites

- A posição de cada parte vem do contêiner dela (coluna, linha, grade): não há posição livre, guias nem seleção de várias partes de uma vez.
- Os estilos (.gcss) e os backends em outras linguagens ainda não existem.
