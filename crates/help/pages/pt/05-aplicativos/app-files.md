# Arquivos

O Arquivos mostra as suas pastas, discos e apps. É nele que você abre, copia, move, renomeia e apaga arquivos, conecta a servidores e esvazia a Lixeira.

## Abrir

- Clique no ícone do Arquivos, o primeiro do Dock.
- Dentro do Arquivos, Arquivo ▸ Nova janela (Ctrl+N) abre outra janela. A pasta em que ela começa é escolhida em Arquivos ▸ Preferências… ▸ Geral.
- Clique duplo no Disco ou num pendrive da mesa também abre uma janela.

## A janela

- No alto ficam os botões Voltar e Avançar, os três modos de ver, a engrenagem (um menu com as ações mais usadas) e o campo Buscar.
- À esquerda fica a barra lateral, com o Disco, os pendrives e servidores conectados, as suas pastas (Mesa, Início, Aplicativos, Documentos, Downloads, Imagens, Música, Vídeos), as buscas salvas e a Rede. Um pendrive tem o botão ⏏ ao lado para ejetar. Um disco que ninguém montou (um segundo disco interno, uma partição do Windows) aparece em cinza: um clique monta e abre ele; num disco interno, o Glove pede a senha de administrador. A janela de escolher um arquivo ou uma pasta mostra os mesmos discos.
- Embaixo, a barra de estado diz quantos itens há, quantos estão selecionados e o espaço disponível no disco.
- Visualizar ▸ Ocultar Barra de Ferramentas (Ctrl+Alt+T) esconde a barra do alto; o mesmo comando a traz de volta.

## Modos de ver

- como Ícones (Ctrl+1): cada item é um ícone. Arraste um ícone para um lugar vazio e ele fica lá. Visualizar ▸ Limpar arruma os ícones na grade; Ctrl++ e Ctrl+- aumentam e diminuem os ícones.
- como Lista (Ctrl+2): uma linha por item, com Nome, Data de modificação, Tamanho e Tipo. Clique no título de uma coluna para ordenar por ela.
- como Colunas (Ctrl+3): cada pasta aberta vira uma coluna ao lado da anterior; a última coluna mostra a prévia do arquivo escolhido, com Tipo, Tamanho e Modificado.
- Visualizar ▸ Mostrar Opções de Visualização (Ctrl+J) muda a vista de ícones de todas as janelas: tamanho dos ícones, Tamanho do texto, Posição do nome (Embaixo ou À direita), Organizar por (Nome, Data de Modificação, Tamanho ou Tipo) e Fundo.
- Visualizar ▸ Mostrar arquivos ocultos (Ctrl+H) mostra os itens cujo nome começa com ponto.

## Andar pelas pastas

- Clique duplo abre uma pasta ou um arquivo. Ctrl+↓ também abre o item escolhido; Ctrl+↑ sobe para a pasta acima.
- Ctrl+[ volta e Ctrl+] avança.
- O menu Ir leva direto a Computador, Início, Mesa, Aplicativos, Utilitários, Documentos, Downloads, Imagens, Lixeira e Rede, e guarda as Pastas Recentes.
- Ir ▸ Ir para a Pasta… (Ctrl+Shift+G) pede o caminho de uma pasta; Tab completa o nome.
- As setas mudam o item escolhido.

## Abas

- Arquivo ▸ Nova aba (Ctrl+T) abre uma aba na mesma pasta. Cada aba guarda a sua pasta, o seu modo de ver e a sua busca.
- Clique com o botão direito numa pasta e escolha Abrir em Nova Aba.
- Ctrl+Page Down e Ctrl+Page Up trocam de aba. Ctrl+W fecha a aba; na última aba, fecha a janela.

## Copiar, mover e renomear

- Arraste um item para uma pasta, para outra janela do Arquivos ou para a barra lateral. No mesmo disco o item é movido; para outro disco ele é copiado.
- Ctrl+C copia, Ctrl+X recorta e Ctrl+V cola na pasta em que você está.
- Quando já existe um item com o mesmo nome, o Arquivos pergunta: Parar, Manter os dois ou Substituir.
- Para renomear, escolha o item e aperte Enter ou F2. Se você mudar a extensão, o Arquivos pergunta qual das duas fica.
- Arquivo ▸ Duplicar (Ctrl+D) faz uma cópia ao lado; Arquivo ▸ Criar Atalho (Ctrl+L) cria um atalho para o item.
- Arquivo ▸ Nova pasta (Ctrl+Shift+N) pede o nome, já preenchido com “Pasta sem título”.
- Arquivo ▸ Rótulo (ou o menu do botão direito) dá uma cor ao item. Os nomes dos sete rótulos são seus: Arquivos ▸ Preferências… ▸ Rótulos.

## Olhada Rápida

- Escolha um item e aperte Espaço: uma janela mostra a prévia dele (imagem, texto, a primeira página de um PDF, ou o ícone grande com os dados).
- Com a prévia aberta, as setas passam para o próximo item.
- Espaço ou Esc fecham. O botão Abrir da janela abre o arquivo no app dele.

## Buscar

- Digite parte do nome no campo Buscar e aperte Enter. Os resultados aparecem como uma pasta, “Busca: ” seguido do que você digitou, procurados a partir da pasta em que você estava.
- O botão Salvar guarda a busca: ela passa a aparecer na barra lateral. Apagar Busca a remove.
- As buscas salvas ficam em ~/.config/glove/searches.

## Lixeira

- Arquivo ▸ Mover para a Lixeira (Ctrl+Backspace) manda os itens escolhidos para a Lixeira.
- Ir ▸ Lixeira mostra o que está nela. Lá, Arquivo ▸ Devolver leva o item de volta ao lugar de onde veio.
- Arquivo ▸ Esvaziar Lixeira… (Ctrl+Shift+Backspace) ou o botão Esvaziar apaga tudo para sempre, depois de perguntar. O aviso pode ser desligado em Arquivos ▸ Preferências… ▸ Avançado.
- Uma pasta que está em outro disco pode não ir para a Lixeira; o Arquivos avisa quando isso acontece.

## Compactar e expandir

- Escolha um ou mais itens e use Arquivo ▸ Compactar. O Utilitário de Arquivo cria um .zip na mesma pasta.
- Clique duplo num arquivo compactado (.zip, .tar, .tar.gz, .gz, .xz, .bz2, .zst e parecidos) expande o conteúdo ao lado dele.

## Obter Informações e Abrir com

- Arquivo ▸ Obter Informações (Ctrl+I) abre uma janela para o item, com as seções Geral (tipo, tamanho, onde está, datas), Nome e extensão, Abrir com, Permissões e Comentários.
- Em Abrir com você escolhe o app que abre aquele arquivo; “Usar para todos deste tipo” vale para todos os arquivos do mesmo tipo.
- Só o dono do item pode mudar as permissões. Alguns discos não guardam comentários.
- Para abrir um arquivo uma vez em outro app, clique nele com o botão direito e use Abrir com.

## Programas e atalhos que vieram de fora
- Um programa (um arquivo executável do Linux, como um jogo baixado) ou um atalho de app (.desktop) que não é de um app instalado pergunta antes de abrir. Abra só se você confia de onde ele veio: ele pode fazer tudo o que a sua conta faz.
- Marque “Sempre confiar neste aplicativo” para que ele abra direto das próximas vezes. Se o arquivo mudar (outra versão com o mesmo nome), ele volta a perguntar.
- Em Obter Informações ▸ Geral, “Confiar neste aplicativo” mostra se ele abre sem perguntar; desmarque para voltar a perguntar. Os programas do sistema e os atalhos dos apps instalados abrem sempre sem perguntar.

## Aplicativos

- Ir ▸ Aplicativos (Ctrl+Shift+A) mostra os apps instalados; os de sistema ficam em Utilitários (Ctrl+Shift+U). Clique duplo abre o app.
- Clique duplo num arquivo AppImage abre uma janela com duas escolhas: Abrir sem Instalar, ou Instalar (também arrastando o ícone para a pasta Aplicativos). O app instalado é copiado para ~/Aplicativos e passa a aparecer em Todos os Apps e na Busca Rápida.

## Servidores e discos

- Ir ▸ Conectar ao Servidor… (Ctrl+K) pede o Endereço do servidor (smb, sftp, ftp, webdav). Se o servidor pedir, uma janela pergunta nome, senha e domínio, ou deixa entrar como Convidado. Os endereços podem ser guardados em Servidores favoritos.
- Ir ▸ Rede (Ctrl+Shift+K) mostra a pasta Rede.
- Arquivo ▸ Ejetar (Ctrl+E) ejeta o pendrive ou o servidor do item escolhido. Ejete antes de desconectar o disco.

## Preferências

Arquivos ▸ Preferências… (Ctrl+vírgula) abre a janela Preferências do Arquivos. O que você muda vale na hora, nas janelas abertas e na mesa.

- Geral: o que aparece na mesa (Disco do sistema, Pendrives e discos externos, Servidores conectados) e a pasta em que as novas janelas abrem (Início, Mesa, Documentos ou Computador).
- Rótulos: os nomes dos rótulos.
- Barra Lateral: quais itens aparecem na barra lateral.
- Avançado: Mostrar todas as extensões dos arquivos e Avisar antes de esvaziar o Lixo.
- Os ajustes ficam em ~/.config/glove/config.toml. O lugar em que você deixou cada ícone fica em ~/.local/state/glove/icon-places.

## Atalhos

- Ctrl+N: Nova janela. Ctrl+T: Nova aba. Ctrl+Shift+N: Nova pasta.
- Ctrl+O ou Ctrl+↓: Abrir. Espaço: Olhada Rápida (no menu, Ctrl+Y).
- Enter ou F2: Renomear. Ctrl+D: Duplicar. Ctrl+L: Criar Atalho. Ctrl+I: Obter Informações.
- Ctrl+X, Ctrl+C, Ctrl+V: Recortar, Copiar, Colar.
- Ctrl+Backspace: Mover para a Lixeira. Ctrl+Shift+Backspace: Esvaziar Lixeira…
- Ctrl+E: Ejetar. Ctrl+K: Conectar ao Servidor…
- Ctrl+1, Ctrl+2, Ctrl+3: como Ícones, como Lista, como Colunas.
- Ctrl++ e Ctrl+-: Aumentar Ícones e Diminuir Ícones.
- Ctrl+H: Mostrar arquivos ocultos. Ctrl+J: Mostrar Opções de Visualização. Ctrl+Alt+T: mostrar ou ocultar a barra de ferramentas.
- Ctrl+[ e Ctrl+]: Voltar e Avançar. Ctrl+↑: Pasta acima.
- Ctrl+Shift+C: Computador. Ctrl+Shift+H: Início. Ctrl+Shift+D: Mesa. Ctrl+Shift+A: Aplicativos. Ctrl+Shift+U: Utilitários. Ctrl+Shift+O: Documentos. Ctrl+Shift+L: Downloads. Ctrl+Shift+K: Rede.
- Ctrl+Shift+G: Ir para a Pasta…
- Ctrl+Page Down e Ctrl+Page Up: Próxima aba e Aba anterior. Ctrl+W: Fechar aba ou Fechar janela.
- Ctrl+vírgula: Preferências…
