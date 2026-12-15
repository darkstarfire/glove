# Discos
O Discos mostra os discos do computador (internos, pendrives, cartões de memória e imagens de disco) e cuida deles: montar e ejetar, formatar, criar e mudar partições, conferir a saúde, guardar o disco numa imagem e fazer um pendrive que liga o computador. Abra pelo ícone Discos do Dock ou pela Busca Rápida (Super+espaço).
## A janela
- À esquerda ficam os discos. Clique num deles.
- À direita aparecem os dados do disco (tamanho, série, Tabela GPT ou Tabela MBR) e o mapa dos volumes: cada partição com a largura proporcional ao tamanho, e o espaço Livre.
- Clique num pedaço do mapa para ver os detalhes: Conteúdo, Dispositivo, Tamanho, quanto ele ocupa Do disco e onde está Montado em.
- Nos volumes montados aparece quanto está usado e quanto está livre. Nos desmontados, Medir o Uso mede sem deixar o volume montado.
## Montar, abrir e ejetar
- Montar deixa o volume pronto para uso; Desmontar o solta; Abrir (Ctrl+O) mostra os arquivos dele no Arquivos.
- Ejetar (Ctrl+E) solta o disco inteiro. Tire o pendrive só depois do aviso de que ele pode ser removido com segurança.
- Verificar (no menu, Volume ▸ Verificar e Consertar) confere o volume e conserta os erros que encontrar.
## Saúde do disco
- Embaixo do nome do disco aparece Saúde: Boa, Boa, com avisos ou Falhando — copie os seus arquivos já.
- Detalhes… (ou Disco ▸ Saúde do Disco…) mostra Temperatura, Tempo ligado, Setores ruins, Desgaste e o Último teste.
- Teste Rápido começa um teste do próprio disco, de uns 2 minutos; o disco continua usável e o resultado aparece nessa mesma folha.
## Formatar e partições
Os botões de baixo mudam conforme o pedaço escolhido no mapa. Todos estão também nos menus Disco e Volume.
- Formatar Disco… apaga o disco inteiro e cria uma tabela nova: GPT (computadores com UEFI, o recomendado), MBR (computadores antigos e aparelhos como TV e som) ou Nenhuma. A caixa Apagar com zeros é lenta e não tem volta.
- Criar Partição… aparece com um espaço Livre escolhido: informe o Tamanho (GB), o Formato e o Nome.
- Os formatos: Ext4 (Linux, o recomendado para o Glove OS), FAT32 (todos os sistemas, arquivos até 4 GB), exFAT (pendrives e cartões, para Windows, Mac e Linux), NTFS (Windows) e Btrfs (Linux).
- Formatar… apaga o volume escolhido e o refaz no formato e com o nome que você der.
- Redimensionar… aumenta o volume (se houver espaço livre logo depois dele) ou diminui. Os arquivos ficam; para diminuir, o volume é desmontado e conferido antes. Faça uma cópia do que for importante.
- Editar… muda o Tipo da partição e o Nome. O tipo só avisa os sistemas o que a partição guarda; os arquivos não mudam.
- Apagar (Volume ▸ Apagar Partição) apaga a partição, depois de confirmar; o espaço fica livre para uma partição nova.
## Imagem do disco
- Disco ▸ Criar Imagem do Disco… copia o disco inteiro para um arquivo, bloco a bloco, para guardar.
- Disco ▸ Restaurar Imagem no Disco… grava uma imagem de volta no disco. Tudo o que está no disco é trocado pelo conteúdo da imagem; o Discos pede confirmação (Apagar e Restaurar).
- Uma imagem maior que o disco não é gravada.
## Criar um disco inicializável
Um disco inicializável é um pendrive que liga o computador, para instalar ou experimentar um sistema.
- Escolha o pendrive à esquerda e clique em Disco Inicializável… (ou Disco ▸ Criar Disco Inicializável…).
- Escolha a imagem do sistema (um arquivo .iso ou .img).
- Leia o aviso: ele diz qual disco será apagado. Apagar e Gravar começa; o rodapé mostra o andamento e tem Cancelar.
- Imagens de Linux (Glove OS, Debian, Ubuntu, Fedora) são gravadas inteiras e conferidas no fim. No fim aparece “Pronto: … já inicia o computador.”
- O instalador do Windows vira um pendrive FAT32 com os arquivos da imagem, que inicia em computadores com UEFI, inclusive com o Secure Boot ligado.
- Se a imagem do Windows tiver um arquivo install.wim com mais de 4 GB, ele é dividido em partes; para isso o pacote wimtools precisa estar instalado.
- Se a conferência achar diferenças, o pendrive pode estar com defeito: tente com outro.
## Atalhos
- Ctrl+O: Abrir.
- Ctrl+E: Ejetar.
- Ctrl+W: Fechar.
- Esc: fecha a folha aberta sem fazer nada.
## Senha e proteção
- O que muda um disco pode pedir a sua senha de administrador, numa janela do sistema.
- O disco em que o sistema está rodando não pode ser formatado, apagado nem usado como disco inicializável, e os volumes dele não podem ser formatados, apagados nem redimensionados.
- Se aparecer “O disco está em uso”, feche os arquivos e programas que usam o disco e tente de novo.
## Limites
- O Discos não tem ajustes próprios.
- Formatar, apagar uma partição, restaurar uma imagem e criar um disco inicializável apagam dados sem volta: confira o nome e o tamanho do disco antes de confirmar.
- O pendrive do instalador do Windows não inicia em computadores antigos, só com BIOS.
- O Discos só redimensiona os formatos que sabe redimensionar; nos outros, ele avisa.
