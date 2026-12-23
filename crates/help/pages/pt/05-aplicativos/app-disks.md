# Discos
O Discos mostra os discos do computador (internos, pendrives, cartões de memória e imagens de disco) e cuida deles: montar e ejetar, formatar, criar e mudar partições, conferir a saúde, guardar o disco numa imagem e fazer um pendrive que liga o computador. Abra pelo ícone Discos do Dock ou pela Busca Rápida (Super+espaço).
## A janela
- À esquerda ficam os discos. Clique num deles.
- À direita aparecem os dados do disco (tamanho, série, Tabela GPT ou Tabela MBR) e o mapa dos volumes: cada partição com a largura proporcional ao tamanho, e o espaço Livre.
- Clique num pedaço do mapa para ver os detalhes: Conteúdo (com FAT16 ou FAT32), Dispositivo, Tamanho, quanto ele ocupa Do disco, o tipo da Partição, o Nome da partição, as Marcas, a Posição (em MiB e em setores de 512 bytes), o UUID e onde está Montado em.
- Nos volumes montados aparece quanto está usado e quanto está livre. Nos desmontados, Medir o Uso mede sem deixar o volume montado.
## Montar, abrir e ejetar
- Montar deixa o volume pronto para uso; Desmontar o solta; Abrir (Ctrl+O) mostra os arquivos dele no Arquivos.
- Montar ao Ligar faz o volume montar sozinho sempre que o computador liga, no mesmo lugar de agora (um disco com a biblioteca do Steam continua no mesmo caminho). Pede a senha de administrador uma vez. Se o disco não estiver ligado, o computador liga do mesmo jeito. Não Montar ao Ligar desfaz isso. O volume do sistema sempre monta e não tem esse botão.
- Ejetar (Ctrl+E) solta o disco inteiro. Tire o pendrive só depois do aviso de que ele pode ser removido com segurança.
- Verificar (no menu, Volume ▸ Verificar e Consertar) confere o volume e conserta os erros que encontrar.
## Saúde do disco
- Embaixo do nome do disco aparece Saúde: Boa, Boa, com avisos ou Falhando — copie os seus arquivos já.
- Detalhes… (ou Disco ▸ Saúde do Disco…) mostra Temperatura, Tempo ligado, Setores ruins, Desgaste e o Último teste.
- Teste Rápido começa um teste do próprio disco, de uns 2 minutos; o disco continua usável e o resultado aparece nessa mesma janela.
## Formatar e partições
Os botões do disco inteiro — Formatar Disco…, Disco Inicializável… e Ejetar — ficam logo embaixo do nome do disco. Embaixo do mapa aparecem só os botões do pedaço escolhido: numa fileira, os de uso (Montar ou Desmontar, Abrir, Montar ao Ligar, Verificar); na outra, os que mudam a partição (Formatar…, Redimensionar…, Editar…, Apagar). No espaço livre, Criar Partição… e, depois de copiar uma, Colar Partição…. Um disco sem partições se prepara com Formatar Disco…. Todos estão também nos menus Disco e Volume. Cada um abre uma janela própria, no centro, por cima do Discos; enquanto ela está aberta, o Discos espera. Cancelar, Esc ou o botão vermelho da janela fecham sem mudar nada.
- Formatar Disco… apaga o disco inteiro e o refaz pronto para usar: escolha as Partições — GPT (computadores com UEFI, o recomendado), MBR (computadores antigos e aparelhos como TV e som) ou Nenhuma (o disco inteiro num volume só, sem partições) —, o Formato e o Nome. Com GPT ou MBR, o Discos cria uma partição do disco todo já no formato escolhido; com Sem formato, só a tabela. Para pendrives e cartões ele já sugere FAT32 (até 32 GB) ou exFAT; para discos internos, Ext4. A caixa Apagar com zeros é lenta e não tem volta.
- Criar Partição… aparece com um espaço Livre escolhido: informe o Tamanho (GB), quanto deixar Livre antes (MiB) dela, o Formato e o Nome.
- Num disco MBR, o Tipo escolhe Primária (até 4), Estendida (uma só, que guarda partições lógicas e não é formatada) ou Lógica (no espaço livre de dentro da estendida).
- Os formatos da lista Formato, um por linha a seguir.
- Ext4 (Linux, o recomendado para o Glove OS), Ext3 e Ext2 (Linux antigos; o Ext2 não tem diário).
- FAT32 (todos os sistemas, arquivos até 4 GB; de 33 MiB a 2 TiB) e FAT16 (aparelhos antigos; de 16 MiB a 4095 MiB).
- exFAT (pendrives e cartões, para Windows, Mac e Linux) e NTFS (Windows).
- Btrfs (Linux, com instantâneos; a partir de 256 MiB), XFS (arquivos grandes; a partir de 300 MiB), F2FS (memória flash), NILFS2 (guarda versões contínuas; a partir de 128 MiB) e UDF (DVD, Blu-ray e discos para todos os sistemas).
- Troca (swap), a memória extra do Linux, e Sem formato (a partição vazia).
- Um formato cujo programa não está instalado aparece com (falta instalar), e a janela diz o pacote para instalar. Um tamanho fora do limite do formato também é avisado em vermelho, e o botão de confirmar fica desligado.
- O Nome do volume é cortado no tamanho que o formato aceita: 11 letras maiúsculas no FAT e no exFAT, 12 no XFS, 15 na troca, 16 nos Ext, 128 no NTFS.
- Formatar… apaga o volume escolhido e o refaz no formato e com o nome que você der. Apagar com zeros escreve zeros no volume inteiro antes (lento). O tipo da partição passa a combinar com o formato novo, a não ser que seja um tipo especial (Sistema EFI, recuperação, LVM…), que fica como estava.
- FAT32 abaixo de 512 MiB e FAT16 a partir de 512 MiB pedem a senha de administrador, até num pendrive: para escolher o FAT contra o padrão, o Discos passa uma opção ao programa de formatar, e o sistema pede a senha para isso.
- Redimensionar… aumenta o volume (se houver espaço livre logo depois dele) ou diminui. Os arquivos ficam; para diminuir, o volume é desmontado e conferido antes. Faça uma cópia do que for importante.
- Editar… muda o Tipo da partição (Linux, Linux raiz e pessoal, troca, LVM, RAID, Sistema EFI, Inicialização da BIOS, Windows, FAT32, FAT16, Reservada e Recuperação do Windows, Mac, FreeBSD…), o Nome e as Marcas:
- GPT: Necessária ao sistema, Inicializável pela BIOS antiga (legacy_boot), e, para o Windows, Só leitura, Oculta e Não montar sozinha.
- MBR: Ativa, a partição que a BIOS inicia.
- Gerar um UUID novo dá um número de identificação novo ao volume (não no F2FS). Lembre de mudar o /etc/fstab se ele usar o UUID antigo.
- O tipo e as marcas só avisam os sistemas o que a partição guarda; os arquivos não mudam.
- Copiar Partição (Ctrl+C, no menu Volume) guarda o volume escolhido. Escolha depois um espaço Livre do mesmo tamanho ou maior, neste disco ou noutro, e use Colar Partição… (Ctrl+V, ou o botão ao lado de Criar Partição…). A cópia é feita bloco a bloco, com o andamento e o Cancelar no rodapé, e conferida no fim; se ela for maior, o volume ocupa o espaço todo (nos formatos que crescem). Ela ganha um UUID novo, para não ser confundida com a original. O volume de origem é desmontado antes, e um volume do sistema em uso não pode ser copiado.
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
- Ctrl+C: Copiar Partição; Ctrl+V: Colar Partição….
- Esc: fecha a janela aberta (Formatar, Criar Partição…) sem fazer nada.
## Senha e proteção
- O que muda um disco pode pedir a sua senha de administrador, numa janela do sistema.
- O disco em que o sistema está rodando não pode ser formatado, apagado nem usado como disco inicializável, e os volumes dele não podem ser formatados, apagados nem redimensionados.
- Se aparecer “O disco está em uso”, feche os arquivos e programas que usam o disco e tente de novo.
## Limites
- O Discos não tem ajustes próprios.
- Formatar, apagar uma partição, restaurar uma imagem e criar um disco inicializável apagam dados sem volta: confira o nome e o tamanho do disco antes de confirmar.
- O pendrive do instalador do Windows não inicia em computadores antigos, só com BIOS.
- O Discos só redimensiona os formatos que sabe redimensionar; nos outros, ele avisa.
- O Discos não move o começo de uma partição, não cria volumes criptografados (LUKS), LVM nem RAID, e só cria tabelas GPT e MBR.
- Copiar e colar sempre pedem a senha de administrador: o disco é lido e gravado bloco a bloco.
