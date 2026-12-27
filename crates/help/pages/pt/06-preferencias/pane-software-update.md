# Atualização de Software

Mostra o que há para atualizar no computador, o Glove e os pacotes do sistema, numa lista só, e instala tudo com um botão. Abra em Preferências ▸ Atualização de Software.

No alto do painel aparece a versão do Glove instalada, como “Glove OS” seguido do número.

## O canal: Estável ou Testes

Logo abaixo da versão fica o Canal. No Glove OS, no Debian e no Ubuntu, ele escolhe quais versões do Glove o computador recebe.

- Estável: as versões para todo mundo. É o normal.
- Testes: as versões novas antes de todo mundo, como “Glove OS 0.16.0~teste.3”. Elas podem ter defeitos. O título do painel mostra “(Testes)”.

Trocar o canal abre uma janela para confirmar e pede a senha de administrador. Uma versão estável nova não passa por cima de uma de teste: no Testes, as correções do Estável chegam na versão de teste seguinte.

Para voltar ao Estável, a janela oferece duas escolhas:

- “Esperar a próxima versão estável” (a recomendada): nada muda agora. Enquanto isso, o painel mostra “Esperando a versão estável…”. Quando ela sai, chega como uma atualização normal.
- “Voltar agora à última versão estável”: instala a última versão estável, mesmo sendo mais antiga. Antes, desliga o que só existe no Testes (o Glove Init volta ao init anterior). Depois, encerre a sessão e entre de novo.

## Os avisos

Dois minutos depois de entrar na sessão, e depois a cada hora, o Glove confere sozinho se há uma versão nova dele ou atualizações do sistema. Quando há, aparece um aviso (o balão e a central de Avisos na barra de menus), uma vez por versão do Glove e uma vez por pacote do sistema. “Ver” abre este painel.

## A lista

Ao abrir o painel, a busca roda sozinha e sem senha: enquanto ela dura, aparece “Procurando atualizações…”. Depois, o painel mostra “Tudo em dia.” ou quantas atualizações há disponíveis, com a lista delas.

- Cada linha tem uma etiqueta: “Glove” para o que é do Glove e “Sistema” para os pacotes do sistema.
- Uma versão nova do Glove aparece na primeira linha, como “Glove OS”, o número da versão e um resumo.
- Clique na linha do Glove para ler, abaixo da lista, as “Novidades da versão”.
- As linhas do sistema mostram o nome do pacote e a versão nova.

## O botão

O painel tem um botão só, que muda conforme a lista.

- “Buscar Atualizações” aparece quando a lista está vazia. Procura de novo, sem senha.
- “Aplicar Atualizações” aparece quando há algo na lista. Instala tudo o que está nela, do Glove e do sistema, de uma vez. Pede a senha de administrador.

Só uma conta de administrador pode atualizar o sistema.

## Durante a instalação

- Uma barra mostra o andamento, com a porcentagem e o que está sendo baixado ou instalado. Em sistemas que não usam o apt, aparece um indicador giratório com “Baixando e instalando…”.
- No fim, o painel diz “Sistema atualizado.” ou, quando o Glove mudou, “Atualizado. Encerre a sessão e entre de novo para usar o Glove novo.”
- “Encerrar Sessão…” aparece depois de uma atualização do Glove, para sair e entrar já na versão nova.
- Se outro programa estiver instalando ao mesmo tempo (a atualização automática do sistema, por exemplo), o painel pede para tentar de novo em alguns minutos.

Depois de cada instalação a lista é lida de novo; se sobrar algo, o botão volta a ser “Aplicar Atualizações”.

## Repositório do Glove

Num sistema que ainda não recebe as atualizações do Glove pelo gerenciador de pacotes, aparece o botão “Adicionar o Repositório do Glove” quando há uma versão nova. Ele configura o sistema para receber o Glove junto com as outras atualizações e pede a senha de administrador.

Se o Glove foi instalado pelo código neste computador, o painel explica como atualizar pela pasta do código em vez de oferecer a instalação.

## Drivers, codecs e ferramentas

No fim do painel, “Drivers e Codecs…” abre o Informações do Sistema em Gráficos: cada seção dele mostra os drivers, codecs e firmwares da peça, com “Instalado” ou o botão Instalar…. “Ferramentas para Programar…” abre a tela de desenvolvimento do assistente do primeiro uso. Veja o tópico Drivers, codecs e ferramentas.

## O Glove Init (só no canal Testes)

No canal Testes aparece **Glove Init (teste)**: o init do próprio Glove, no lugar do systemd.
**Ativar** pede a senha e vale a partir do próximo boot.

- Se o Glove Init não chegar à área de trabalho, o computador reinicia sozinho e, em até
  3 boots, volta ao systemd. Ninguém precisa escolher nada no menu.
- A entrada de recuperação do menu do GRUB usa sempre o systemd.
- **Desativar**, ou voltar ao canal Estável, faz o boot voltar a ser pelo systemd.
- No terminal: `glove-svc estado`, `glove-svc status` e `glove-svc log NOME`. Os logs dos
  serviços ficam em `/var/log/glove/services`.
