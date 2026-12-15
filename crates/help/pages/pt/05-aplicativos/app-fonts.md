# Livro de Fontes

O Livro de Fontes mostra as fontes instaladas, instala fontes novas na sua pasta pessoal e desativa as famílias que você não quer ver nos apps, sem apagar nada.

## Abrir

- Abra o Livro de Fontes pela pasta Aplicativos do Arquivos ou pela Busca Rápida (Super+espaço).
- Clique duplo num arquivo de fonte (.ttf ou .otf) no Arquivos abre o Livro de Fontes perguntando se você quer instalar a fonte.

## Ver as fontes

- À esquerda ficam as coleções: Todas as Fontes, Pessoais (as que você instalou), Computador (as do sistema) e Desativadas.
- No meio ficam as famílias da coleção; à direita, a amostra da família escolhida em cada estilo.
- No alto, escolha o que a amostra mostra: Amostra (uma frase), Repertório (letras, números e sinais) ou Personalizado (o texto que você digitar).
- O controle Tamanho muda o tamanho da amostra, de 9 a 72 pt.
- O campo Buscar fonte filtra as famílias pelo nome.

## Instalar

- Arquivo ▸ Adicionar Fontes… (Ctrl+O), ou o botão Adicionar…, e escolha um arquivo .ttf, .otf ou .ttc.
- A fonte é copiada para ~/.local/share/fonts e aparece na coleção Pessoais. Os apps passam a vê-la quando forem reabertos.

## Desativar e ativar

- Escolha a família e clique em Desativar (ou Editar ▸ Desativar/Ativar Família, Ctrl+Shift+D). Ela deixa de aparecer nos apps, mas o arquivo continua no lugar.
- Para voltar atrás, abra a coleção Desativadas, escolha a família e clique em Ativar.
- Os apps abertos só mudam quando forem reabertos.
- Arquivo ▸ Recarregar lê de novo a lista de fontes.

## Atalhos

- Ctrl+O: Adicionar Fontes…
- Ctrl+Shift+D: Desativar/Ativar Família.
- Ctrl+W: Fechar.

## Onde fica

- As fontes instaladas por você: ~/.local/share/fonts.
- A lista das famílias desativadas: ~/.config/fontconfig/conf.d/50-glove-disabled.conf. Apagar esse arquivo ativa todas de novo.

## Limites

- O Livro de Fontes não apaga fontes nem instala fontes para todos os usuários do computador.
