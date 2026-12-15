# Cópias de Segurança
O Cópias de Segurança copia a sua pasta pessoal para um disco externo, sozinho, a cada hora, e guarda uma linha do tempo: dá para voltar a uma cópia antiga e recuperar um arquivo apagado ou estragado. Abra pela Busca Rápida (Super+espaço) ou por Todos os Apps.
## Começar
- Conecte um disco externo.
- Clique em Escolher Disco… (ou Arquivo ▸ Escolher Disco…) e escolha o disco externo, ou uma pasta dele.
- Clique em Fazer Cópia Agora (Ctrl+B) para fazer a primeira cópia. A primeira demora mais, porque copia tudo.
- O alto da janela mostra a data da última cópia, o disco escolhido e o espaço livre nele. Com o disco fora, aparece “(desconectado)”.
## Cópias automáticas
- Com Cópias automáticas a cada hora marcado, o Glove faz uma cópia por hora, sozinho, enquanto o disco estiver conectado.
- Ao terminar, um aviso “Cópia de segurança feita” aparece na central de avisos; se der errado, o aviso diz que a cópia não foi feita.
- Sem o disco conectado, nada é copiado: a próxima cópia acontece quando ele voltar.
- Durante uma cópia, Cancelar interrompe.
## Voltar no tempo e restaurar
- À esquerda, em Cópias, escolha a data e a hora da cópia.
- À direita aparece a Pasta pessoal como estava naquela hora, com Nome, Tamanho e Modificado. Clique duplo entra numa pasta; ‹ Acima volta.
- Escolha um arquivo ou uma pasta e clique em Restaurar: ele volta para o lugar de origem.
- Se já existir no lugar um item com o mesmo nome, o restaurado volta com “(restaurado)” no nome. Nada é apagado.
- Mostrar no Arquivos abre a cópia no Arquivos, para olhar ou copiar à mão.
## O que é copiado
- A pasta pessoal inteira, menos o que não vale a pena guardar: caches, a Lixeira e pastas de programas, como .cache e node_modules.
- Só o que mudou desde a cópia anterior ocupa espaço novo no disco; cada cópia, mesmo assim, aparece completa.
- Uma cópia só aparece na lista depois de pronta.
## Quanto tempo as cópias ficam
- Todas as cópias das últimas 24 horas.
- Uma por dia no último mês.
- Uma por semana antes disso.
- Com o disco quase cheio, as cópias mais velhas saem para dar lugar às novas.
## Atalhos
- Ctrl+B: Fazer Cópia Agora.
## Ajustes
- O disco das cópias e a caixa Cópias automáticas a cada hora ficam na própria janela.
- Os ajustes ficam guardados em ~/.config/glove/backup.toml, junto com a lista do que fica de fora das cópias.
## Limites
- No disco, as cópias ficam em Glove Backups, numa pasta com o nome do computador e uma pasta por data.
- O disco precisa de um formato de Linux (como Ext4 ou Btrfs) para as cópias ocuparem pouco espaço. Em pendrives e discos em FAT32 ou exFAT, cada cópia ocupa o espaço inteiro.
- O Cópias de Segurança guarda a sua pasta pessoal, não o sistema nem os programas instalados.
