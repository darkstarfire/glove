## Contexto

A proposta registra as decisões. Aqui fica como cada peça funciona, a tabela de equivalência com o
Android e como as metas são medidas.

## O formato: exemplo

```xml
<tela titulo="Entrar" largura="420" altura="560" min-largura="320" min-altura="480" redimensionavel="sim">
  <restricoes recuo="24">
    <imagem id="logo" fonte="logo.png" largura="96" altura="96"
            topo="pai.topo" esquerda="pai.esquerda" direita="pai.direita" margem-topo="32"/>
    <campo id="usuario" dica-vazia="Usuário" largura="restricao"
           topo="logo.baixo" esquerda="pai.esquerda" direita="pai.direita" margem-topo="32"/>
    <senha id="senha" dica-vazia="Senha" largura="restricao"
           topo="usuario.baixo" esquerda="usuario.esquerda" direita="usuario.direita" margem-topo="12"/>
    <botao id="entrar" texto="Entrar" padrao="sim" largura="restricao"
           baixo="pai.baixo" esquerda="pai.esquerda" direita="pai.direita"/>
  </restricoes>
</tela>
```

Os nomes das âncoras ficam no atributo do lado (`topo="logo.baixo"` quer dizer "o meu topo no baixo
do logo"). Ninguém precisa decorar uma lista como a do Android (`layout_constraintTop_toBottomOf`),
e a forma continua reconhecível para quem vem de lá.

## Equivalência com o Android

| Android | `.gform` |
|---|---|
| `ConstraintLayout` | `<restricoes>` |
| `layout_constraintTop_toTopOf="parent"` | `topo="pai.topo"` |
| `layout_constraintTop_toBottomOf="@id/x"` | `topo="x.baixo"` |
| `…Start_toEndOf`, `…End_toStartOf` | `inicio="x.fim"`, `fim="x.inicio"` |
| `layout_constraintBaseline_toBaselineOf` | `base="x.base"` |
| `layout_constraintHorizontal_bias` | `vies-h="0.3"` (e `vies-v`) |
| `layout_constraintHorizontal_chainStyle` (spread, spread_inside, packed) | `cadeia-h="espalhada|dentro|agrupada"` no primeiro da cadeia |
| `layout_constraintHorizontal_weight` | `peso-h` (e `peso-v`) |
| `layout_constraintDimensionRatio="16:9"` | `proporcao="16:9"` |
| `layout_constraintWidth_min/max`, `…_percent` | `min-largura`, `max-largura`, `largura="40%"` |
| `layout_goneMarginStart` … | `margem-se-sumir-inicio` … |
| `layout_constraintCircle` | `circulo="x" raio="80" angulo="45"` |
| `Guideline` (begin, end, percent) | `<guia id="g" orientacao="vertical" pos="120|-120|30%"/>` |
| `Barrier` (barrierDirection, constraint_referenced_ids) | `<barreira id="b" lado="fim" ids="a,b,c"/>` |
| `Group` (visibilidade em conjunto) | `<grupo ids="a,b" visivel="some"/>` |
| `Flow` (virtual layout) | `<fluxo ids="…" quebra="sim" espaco="8"/>` |
| `wrap_content` / `match_parent` / `0dp` | `conteudo` / `preencher` / `restricao` |
| `layout_margin*`, `padding*` | `margem*`, `recuo*` |
| `visibility` visible/invisible/gone | `visivel="sim|invisivel|some"` |
| `LinearLayout` + `orientation`, `layout_weight`, `gravity`, `layout_gravity` | `<coluna>`/`<linha>` + `peso`, `gravidade`, `alinhar` |
| `FrameLayout` | `<camadas>` (+ `alinhar` em cada filho) |
| `ScrollView` / `HorizontalScrollView` | `<rolagem>` / `<rolagem direcao="horizontal">` |
| `res/layout-w600dp/` | `<variante min-largura="600">` |

Esta tabela é a lista do "Pronto quando". Cada linha ganha uma tela de teste em `glove-layout`.

## O motor (`glove-layout`)

- **Rust puro**, sem Wayland, sem a glove-ui. Entra uma árvore de nós com as regras e o tamanho que
  cada folha quer (a medida do texto vem por uma função passada pelo chamador). Saem os retângulos.
  O mesmo crate serve à glove-ui no Linux e no Android.
- **Cada eixo se resolve à parte,** como no `ConstraintLayout`, que é linear em cada eixo:
  - as regras de um eixo formam um grafo;
  - a ordem topológica dá a posição de cada borda;
  - as cadeias e os vieses se resolvem como um grupo;
  - a proporção liga os dois eixos e entra numa segunda passada.

  Um ciclo é um erro do arquivo (o aviso do desenhador), nunca um laço.
- **Por que não o Cassowary** (o resolvedor de restrições genérico): ele é mais lento e menos
  previsível para editar. As regras do Android cabem numa ordem topológica com casos conhecidos.
  Se aparecer um caso que não cabe, ele entra depois e fica medido.
- **A medida** pede a cada componente o tamanho do conteúdo (`conteudo`) com uma largura máxima,
  como o `onMeasure` do Android. Essa medida fica guardada enquanto o texto e a largura não mudam,
  para arrastar no desenhador não medir tudo de novo.
- **Determinístico:** a mesma entrada dá a mesma saída, em qualquer plataforma. Os pontos são
  arredondados ao pixel da tela só no fim.

## O carregador na glove-ui

- O `<restricoes>` vira um nó do motor. No quadro, a glove-ui desenha cada filho no retângulo
  resolvido (com `Ui::area`), como hoje com os contêineres em fluxo.
- **O motor só roda de novo quando algo muda:** o tamanho da janela, um texto que mede outra
  largura, ou um `visivel` trocado.
- A janela lê da `<tela>`:
  - o tamanho inicial;
  - os mínimos (o `min_size` do `WindowOptions`);
  - `redimensionavel` (o `fixed`).

## O desenhador (`glove-forms-designer`)

- É uma biblioteca com um `Designer` que recebe um `Ui` e uma área, e um modo (Código, Dividido,
  Desenho). O `gforms` é uma janela com ele. O gcode põe o mesmo `Designer` na aba do `.gform`, no
  modo Desenho.
- **O Código e o Dividido do `gforms`** usam o editor de código da glove-ui (o mesmo do gcode,
  `CodeView`), com as cores do XML.
- **A camada de edição** fica por cima da tela desenhada pelo carregador:
  - a seleção;
  - os círculos das âncoras;
  - as alças;
  - as linhas das regras com a distância;
  - as guias;
  - as réguas.

  Ela lê os retângulos do motor, os mesmos que o app usa.
- **Ligar uma âncora:**
  1. Ao arrastar o círculo, os alvos válidos se acendem: as bordas do pai, os lados dos outros
     componentes, as guias e as barreiras.
  2. Ao soltar, vira o atributo (`topo="logo.baixo"`) com a margem igual à distância atual. Assim,
     nada pula.
- **Arrastar um componente** num `<restricoes>`:
  - com regras, muda as margens (ou o viés, se estiver centralizado entre duas);
  - sem regras, mostra a posição sem mexer no arquivo e avisa que ela não fica no app. Com a
    ligação automática ligada, liga ao vizinho mais perto em cada eixo;
  - **o encaixe** fica a 8 pontos: as bordas, os centros, as guias e os outros componentes, com a
    linha do encaixe desenhada.
- **Inferir regras:** para cada componente sem regra num eixo, liga ao vizinho mais perto naquele
  eixo (o pai, se não houver), com a margem atual. Fica um único passo de desfazer.
- **O quadro das regras** (no alto do painel de atributos), o mesmo desenho do Android Studio:
  - um quadrado com a miniatura do componente;
  - um círculo em cada lado, cheio se há a regra;
  - a margem em número editável ao lado de cada regra;
  - os deslizantes do viés;
  - dentro, o símbolo do modo de largura e de altura, que troca por clique entre fixo,
    `conteudo` e `restricao`.
- **A prévia em vários tamanhos:**
  - a janela da prévia tem as alças de tamanho;
  - a lista de tamanhos prontos: compacta 360×800, média 700×900, expandida 1280×800, 1920×1080
    e as telas do usuário, lidas do Glove;
  - mostra qual variante vale, e o desfazer não guarda o tamanho da prévia.
- **Os avisos** vêm de uma passada do motor e do parser, depois de cada mudança. Cada aviso tem o
  lugar (o componente) e, quando existe, o conserto (Inferir regras só para ele, trocar um id
  repetido).

## O gcode

- A aba do `.gform` ganha o seletor Código, Dividido e Desenho, no canto da aba como no Android
  Studio. O modo fica guardado por arquivo, no estado da janela.
- O Desenho é o `Designer` da biblioteca, que edita o mesmo `TextBuffer` da aba. Por isso o
  desfazer é um só e nada precisa ser salvo para trocar de modo.
- **O autocompletar** sai da tabela `TAGS` da glove-ui (as tags e os atributos) e da árvore do
  arquivo:
  - os ids que já existem, depois de `topo="`;
  - os lados, depois do ponto.

## Quem julga e como se mede

- **O comportamento ao redimensionar:** testes do `glove-layout` com as telas de referência, um
  quadro esperado por largura. Eles rodam no `cargo test` e no CI.
- **Igual no desenho e no app:** um teste carrega a tela pelo carregador (o do app) e pelo
  desenhador e compara os retângulos em cada largura.
- **O tempo do motor:** um teste de 200 componentes com regras, medido em modo release (menos de
  0,5 ms).
- **Os 60 quadros ao arrastar:** a auditoria de quadros na sessão oculta, arrastando um componente
  numa tela de 200.
- **Feito só com o mouse:** as três telas de referência montadas na sessão oculta por um roteiro
  de cliques e arrastos (sem digitar XML), comparadas com o arquivo esperado.
- **O texto da pessoa:** os testes de `edit.rs`, um por ação do desenho (ligar, desligar,
  arrastar, redimensionar, alinhar).
