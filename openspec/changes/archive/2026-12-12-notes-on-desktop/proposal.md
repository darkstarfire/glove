# Proposta: Lembretes na mesa, com texto rico e cara nova

## Why

Hoje o app Lembretes (`crates/notes`) é uma janela comum:
- **Não fica na mesa.** Vai para a frente das outras janelas quando recebe o clique.
- **Não guarda o lugar.** O compositor põe cada nota no centro da tela, em cascata, a cada abertura.
- **Não volta sozinho.** Some ao reiniciar a sessão até alguém abrir o app.
- **O texto é simples** (`<n>.txt`): não tem negrito, tamanhos nem cores.
- **O visual é o do 10.4**, com uma faixa colorida e um contorno reto.

O pedido do usuário: o lembrete fica na camada da mesa, onde foi deixado, com as janelas sempre por cima. Ele deve ser editável como RTF, ter cor, voltar depois de reiniciar a sessão, ser desenhado pela GPU e ter um visual menos antiquado.

## What Changes

- **Camada da mesa.** As janelas de lembrete ficam acima do papel de parede e dos ícones da mesa, e abaixo de todas as outras janelas, mesmo quando recebem o clique ou o teclado. Elas ficam iguais em todas as mesas virtuais e não entram no Exposé nem na troca de janelas.
- **Lugar guardado pelo Glove.** O compositor reconhece cada lembrete e grava onde ele ficou ao soltar o arrasto (monitor e posição). Ao reabrir, a nota volta ao mesmo lugar. Se aquele monitor não existir, ela vai para o monitor principal, dentro da tela. O tamanho e o estado recolhido são guardados pelo app.
- **Volta com a sessão.** Os lembretes que estavam na mesa reabrem sozinhos ao entrar na sessão. Fechar no × tira da mesa, mas guarda a nota. Abrir o app pelo Dock traz de volta todos os lembretes guardados.
- **Texto rico (RTF).** Usa o mesmo documento e a mesma área de edição do Glove Writer, no modo ajustado à janela, com o fundo na cor da nota:
  - negrito, itálico, sublinhado, tachado, tamanho, cor do texto e listas;
  - menu Formatar e atalhos Ctrl+B/I/U;
  - cada nota é gravada em `<n>.rtf`;
  - importar e exportar aceitam `.rtf` e `.txt`;
  - as notas antigas em `.txt` viram `.rtf` uma única vez, sem perder texto.
- **Cores.** Seis cores prontas mais "Outra Cor…", escolhidas pelo menu Cor e por bolinhas no cabeçalho da nota.
- **Cara nova.** Folha com cantos arredondados, um leve degradê do papel e uma sombra suave. O cabeçalho é fino e mostra os botões (fechar, cores, recolher) só com o mouse por cima. A nota fica certa nos temas clássico e moderno, claro e escuro.
- **Tudo pela GPU.** A moldura e o cabeçalho são gravados para a GPU, e o texto usa as camadas de ladrilhos do kit, como no Writer.

Fontes: `resources.md`.

## Capabilities

### New Capabilities
- `notes`: Lembretes na mesa — camada, lugar, volta com a sessão, texto rico, cores, visual e desenho pela GPU.

### Modified Capabilities
- Nenhuma.

## Pronto quando

- **Camada da mesa.** Um teste do compositor mostra a ordem das janelas: depois de ativar um lembrete coberto por uma janela, a janela continua por cima. Isso se confere também na sessão oculta, por captura.
- **Lugar guardado.** Na sessão oculta: criar uma nota, arrastar e reiniciar o Glove. A nota volta na mesma posição, com 0 px de diferença.
- **Volta com a sessão.** A mesma reinicialização reabre só as notas que estavam na mesa.
- **Texto rico.** Um teste mostra que gravar e ler o RTF de uma nota preserva todos os estilos: negrito, itálico, sublinhado, tachado, tamanho, cor e lista. Outro teste mostra que a migração de `.txt` mantém o texto byte a byte.
- **Tudo pela GPU.** Um teste conta 0 pixels pintados na CPU na moldura e no cabeçalho da nota.
- **Desempenho.** Na sessão oculta, o preparo do quadro na CPU, digitando numa nota, fica abaixo de 2 ms em média.
- **Visual.** Capturas conferidas nos 4 temas (clássico e moderno, claro e escuro).
- **Testes.** Os testes do glove, do glove-notes e do glove-edit passam, e o teste do glove-i18n passa com as traduções novas.

## Fora do escopo

- Sincronizar lembretes entre computadores.
- Imagens dentro do lembrete.
- Lembretes sempre por cima de tudo (o "Flutuar" do Stickies).
- Os pacotes Glove e as fases do Glove System. Estão em espera até resolver os problemas de desempenho e os defeitos atuais.
