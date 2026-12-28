## Why

Em 27/12/2026, o usuário testou o Glove Forms 0.1 num projeto de verdade e achou pobre:
- não há organização, âncoras nem recuos;
- não há as configurações do Android para ancorar um componente;
- os botões não se arrastam para onde se quer.

O que ele pediu:

> "Eu quero que o Glove Forms seja uma ferramenta em que eu possa criar o app como eu quero que ele
> fique: as regras de visual, se está fixo na borda de baixo, ou sob um botão… que me ajude a criar
> apps de forma tão simples e produtiva como o Android Studio faz. Não tem sentido não ser poderoso
> o suficiente para eu criar o app e saber exatamente como vai ser o comportamento das janelas,
> onde os botões ficam, o que acontece quando eu aumentar ou diminuir a janela."

Os outros pontos da conversa:
- **A referência é o editor de layout do Android Studio.** Ele tem três modos: só Código, só
  Desenho e Dividido. O Glove Forms segue esse modelo, dentro do Glove Code também.
- **O modo Dividido do gcode agradou** (o XML ao lado da tela ao vivo). Ele fica, e ganha o modo
  Desenho, o desenhador inteiro dentro da aba.
- **O formato pensa no futuro:** Android e multiplataforma (ver `glove-ui-android`). Uma tela feita
  hoje deve servir lá sem ser refeita.
- **Ícone próprio,** parecido com o do Glove Code, mas mostrando o que o Forms faz.
- "Esse projeto vai ser uma das coisas mais impressionantes no Glove."

**O problema de fundo.** A 0.1 só tem a disposição em fluxo (coluna, linha, grade): a posição vem
da ordem no contêiner. Para fazer o que o usuário quer, a disposição tem de ser declarada por
regras, como no `ConstraintLayout` do Android:
- "este botão fica a 16 da borda de baixo e da direita";
- "este campo vai do rótulo até a borda direita";
- "este texto fica centralizado entre os dois".

Essas regras são a resposta para "o que acontece quando a janela cresce". O desenhador só mostra
e edita as regras, e o app roda com o mesmo motor, então o desenho e o app nunca divergem.

## Decisões tomadas

1. **Um motor de disposição por regras na glove-ui** (um crate novo, `glove-layout`, em Rust puro,
   sem Wayland, para servir também no Android). O desenhador e o app usam o mesmo motor: o que se
   vê no Forms é o que o app faz, em qualquer tamanho de janela.
2. **O contêiner `<restricoes>`** (o `ConstraintLayout`). Cada filho declara as suas âncoras:
   - os lados: `topo`, `baixo`, `esquerda`, `direita`, e `inicio`/`fim` para os idiomas da direita
     para a esquerda;
   - a linha de base do texto: `base`;
   - o alvo é o pai (`pai.baixo`), outro componente (`salvar.topo`), uma guia ou uma barreira.

   Também há:
   - centralizar entre duas âncoras com um viés (`vies-h="0.3"`);
   - **cadeias** horizontais e verticais (espalhada, espalhada por dentro, agrupada, com pesos);
   - **guias** (`<guia>` a 120 ou a 30% do pai);
   - **barreiras** (`<barreira>` do lado mais à direita de vários componentes);
   - **grupos** (mostrar e esconder vários de uma vez);
   - a **proporção** (`proporcao="16:9"`).
3. **Os tamanhos do Android, com nomes em português:**
   - o número fixo;
   - `conteudo` (o `wrap_content`);
   - `preencher` (o `match_parent`);
   - `restricao` (o `0dp`/`match_constraint`, que vai de uma âncora à outra);
   - os limites `min-largura`, `max-largura`, `min-altura` e `max-altura`.

   A unidade é o ponto lógico do Glove (o `dp`): a escala da tela multiplica, como hoje.
4. **Margens e recuos em todos os componentes:**
   - `margem` e `margem-topo`, `-baixo`, `-esquerda`, `-direita`, `-inicio`, `-fim`;
   - `recuo` e os mesmos lados (o `padding`).

   As margens que somem com a âncora ligada a um componente escondido usam
   `margem-se-sumir-*` (o `goneMargin` do Android).
5. **Os contêineres em fluxo continuam e ficam completos** (o `LinearLayout` e o `FrameLayout`):
   - `<coluna>` e `<linha>` ganham `peso` nos filhos, `gravidade` (para onde o conteúdo vai) e
     `alinhar` (o `layout_gravity`) em cada filho;
   - entra o `<camadas>` (um filho por cima do outro, cada um com a sua gravidade).

   Dá para misturar: um `<restricoes>` dentro de uma `<rolagem>`, uma `<linha>` dentro de um
   `<restricoes>`.
6. **`visivel` com três estados:**
   - `sim`;
   - `invisivel`: ocupa o lugar;
   - `some`: não ocupa, e as âncoras ligadas a ele se ajustam.
7. **A janela é parte da tela,** com o comportamento declarado:
   - o tamanho inicial;
   - `min-largura`/`min-altura`;
   - se é redimensionável;
   - o que rola quando não cabe.
8. **Variantes por tamanho,** como as pastas `layout-w600dp` do Android:
   - uma tela pode ter `<variante min-largura="900">` que troca atributos ou a disposição inteira
     a partir daquela largura;
   - os nomes das classes de tamanho são os do Android (compacta < 600, média < 840, expandida);
   - é a base do multiplataforma: o celular, o tablet e o PC com o mesmo arquivo.
9. **O desenhador é o do Android Studio, adaptado ao Glove:**
   - **três modos**, Código, Dividido e Desenho, iguais no `gforms` e na aba do gcode;
   - o desenhador é uma biblioteca (`glove-forms-designer`) que o `gforms` e o gcode embutem;
   - **Desenho e Planta** (o *Blueprint*): a tela como fica, e a tela só com os contornos e as
     regras desenhadas, lado a lado ou uma de cada vez;
   - **ligar âncoras com o mouse:** cada componente selecionado mostra um círculo em cada lado.
     Arrastar o círculo até a borda do pai, até outro componente ou até uma guia cria a regra. A
     regra aparece como uma linha com a distância; clicar no círculo desfaz a regra;
   - **arrastar livre** dentro de um `<restricoes>`, com encaixe nas guias, nas bordas e nos
     outros componentes, e a margem mostrada em número enquanto arrasta. Oito alças de tamanho;
   - **a ligação automática** (ligar ao vizinho mais perto ao soltar, como o *Autoconnect*),
     ligada ou desligada, e **Inferir regras** para uma tela já arrumada;
   - **ferramentas de alinhar e distribuir** para a seleção múltipla: alinhar as bordas ou os
     centros, centralizar no pai, distribuir, fazer uma cadeia, empacotar, expandir;
   - **redimensionar a janela de prévia** puxando a borda, e a lista de tamanhos prontos (celular,
     tablet, notebook, monitor, o tamanho das telas do usuário). A tela se refaz ao vivo, para ver o
     que acontece ao crescer e diminuir. Também se troca o tema (claro, escuro, Aqua, Moderno) e o
     idioma;
   - **a árvore de componentes,** com arrastar para reordenar ou mudar de contêiner, o olho para
     esconder no desenho e o aviso dos problemas em cada item;
   - **o painel de atributos como o do Android Studio:**
     - em cima, o **quadro das regras**, o quadrado com as quatro âncoras, as margens editáveis, os
       vieses em deslizantes e o modo de largura e altura (fixo, conteúdo, restrição) por clique;
     - depois, os **atributos comuns** do componente;
     - por fim, **todos os atributos**, com busca.

     Cada atributo aceita um valor ou uma variável do tema (`tema.acento`), e os eventos levam ao
     código;
   - **a paleta com busca,** os componentes por grupo e os componentes próprios do projeto;
   - **os avisos** (como o *lint* do Android), com o conserto num clique quando houver:
     - um componente sem regra vertical "vai para o topo no app";
     - regras em ciclo;
     - um id repetido;
     - um texto cortado na largura mínima;
   - **o teclado:**
     - as setas movem 1, e Shift+setas 8;
     - Ctrl+C, Ctrl+V, Ctrl+D (duplicar), Delete, Ctrl+Z, Ctrl+Shift+Z;
     - Ctrl+A seleciona tudo no contêiner;
     - Tab passa pelos componentes;
   - **zoom e arrastar a vista** (Ctrl+roda, espaço+arrastar), com as réguas.
10. **O texto continua da pessoa:** cada ação do desenho vira uma edição mínima no XML, no lugar
    (como na 0.1). Uma regra ligada com o mouse vira um atributo, e uma margem arrastada muda um
    número. Os comentários e a ordem ficam.
11. **No gcode, os três modos na aba do `.gform`:**
    - Código: o XML, com o autocompletar das tags, dos atributos e dos ids nas âncoras;
    - Dividido: o XML e a prévia, com o clique levando à linha. É o modo de hoje, que agradou;
    - Desenho: o desenhador inteiro, embutido.

    A escolha fica por arquivo, como no Android Studio, e o desfazer é um só para os três modos.
12. **O ícone do Glove Forms:** o ladrilho de gel do Glove Code, em violeta, com uma janelinha
    sendo desenhada (os campos e um botão selecionado com as alças do desenhador). Ele já foi
    desenhado (`Icon::Forms`, glove-paint) e entra na próxima versão.

## What Changes

As etapas são publicáveis nesta ordem, e cada uma já melhora o que existe:

1. **O motor (`glove-layout`) e o `<restricoes>` no carregador:**
   - as âncoras, as margens, os recuos, os tamanhos, os vieses, as guias, as barreiras, as
     cadeias, os grupos, a proporção e o `visivel=some`;
   - o peso, a gravidade e o `<camadas>` nos contêineres em fluxo;
   - a janela com o mínimo e o redimensionável.

   Já dá para escrever no XML qualquer tela que se faz no Android.
2. **O desenhador novo, parte 1:**
   - os três modos;
   - arrastar livre com o encaixe;
   - ligar âncoras com o mouse;
   - as alças de tamanho;
   - o quadro das regras e o painel de atributos completo;
   - a árvore de componentes;
   - a Planta;
   - redimensionar a prévia com os tamanhos prontos.
3. **O desenhador, parte 2:**
   - a seleção múltipla, alinhar e distribuir, as cadeias pelo menu;
   - a ligação automática e Inferir regras;
   - os avisos com conserto;
   - o teclado inteiro, copiar e colar, o zoom e as réguas;
   - o tema e o idioma da prévia.
4. **O gcode com os três modos** (o desenhador embutido) e o autocompletar das âncoras e dos ids.
5. **As variantes por tamanho,** com o seletor de tamanho no desenhador mostrando qual variante
   vale.

Depois disso, seguem as etapas que já estavam na proposta `glove-forms`: o `.gcss`, o
`gforms run` com os backends e os componentes próprios.

## Fora do escopo (por agora)

- **Animações entre estados** (o `MotionLayout`). Fica para depois do `.gcss`.
- **Importar layouts XML do Android** (`.xml` de `res/layout`). Os nomes ficam parecidos de
  propósito, para isso ser fácil depois.
- **Desenhar telas por código** no estilo do Compose.
- **Publicar no Android,** que é a proposta `glove-ui-android`. Esta só garante que o formato e o
  motor não dependem do Linux.

## Pronto quando

- **As telas de referência** (em `examples/`), cada uma feita só com o mouse no desenhador, sem
  tocar no XML, em menos de 5 minutos por quem conhece o Android Studio:
  - **login:** o logo centralizado no alto, os campos com a largura `restricao` entre as margens, e
    o botão Entrar preso na borda de baixo a 24;
  - **cadastro:** os rótulos alinhados pela barreira, os campos indo até a borda direita, e os
    botões Cancelar e Salvar presos embaixo à direita;
  - **mestre e detalhe:** a lista à esquerda com largura fixa e o detalhe preenchendo. Abaixo de
    600 de largura, a variante mostra só a lista.
- **O comportamento ao redimensionar é o declarado:** um teste automático põe cada tela de
  referência em 360, 600, 840, 1280 e 1920 de largura e confere a posição e o tamanho de cada
  componente contra o esperado (a regra calculada à mão). Sem um ponto de diferença.
- **O desenho e o app são iguais:** os retângulos de cada componente no desenhador e no app rodando
  são os mesmos em qualquer tamanho (o mesmo motor, conferido por teste).
- **Desempenho:**
  - o motor resolve 200 componentes com regras em menos de 0,5 ms;
  - arrastar no desenhador fica a 60 quadros por segundo com 200 componentes;
  - nada desenhado na CPU (`tools/cpu-audit`).
- **Cobertura do Android:** uma lista (em design.md) com cada recurso do `ConstraintLayout`, do
  `LinearLayout` e do `FrameLayout`, cada um com o atributo equivalente no `.gform` e uma tela de
  teste. Nenhum fica sem equivalente, a não ser os de fora do escopo.
- **O texto da pessoa:**
  - abrir e salvar sem mudar deixa o arquivo idêntico;
  - ligar uma âncora muda uma linha só;
  - arrastar um componente muda só os números das margens dele.
- **Os três modos** funcionam no `gforms` e no gcode, e o desfazer passa por eles sem perder nada.
- **Tema e idioma:** as telas de referência certas nos temas claro, escuro, Aqua e Moderno, e num
  idioma da direita para a esquerda (`inicio`/`fim` trocando de lado).

## Impact

- glove-ui:
  - o crate novo `glove-layout` (o motor, sem dependência de plataforma);
  - o carregador do `.gform` com o `<restricoes>`, o `<camadas>`, os pesos, as variantes e a
    janela;
  - o `Icon::Forms`.
- glove-forms: o desenhador como biblioteca (`glove-forms-designer`) e o `gforms` usando ela.
- glove-code: o modo Desenho embutido na aba do `.gform` e o autocompletar das âncoras.
- Ajuda: "Glove Forms" reescrita, e "Telas em XML" com o `<restricoes>`.
- A proposta `glove-forms` passa as etapas dela de desenhador para esta. A `glove-ui-android`
  ganha o motor pronto para usar.
