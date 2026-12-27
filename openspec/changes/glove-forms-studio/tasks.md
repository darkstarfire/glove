## 0. Ícone
- [ ] 0.1 O `Icon::Forms` (glove-paint): o ladrilho de gel do Glove Code em violeta, com a janela sendo desenhada
      e o botão selecionado. Usar no pacote do Glove Forms (`examples/icones.rs`) e na lista de apps do Glove.
      - Feito o desenho (27/12/2026), conferido em 256 e 48. Falta publicar na glove-ui e no Glove Forms.

## 1. O motor e o `<restricoes>` (glove-ui)
- [ ] 1.1 O crate `glove-layout`:
      - os eixos e o grafo das regras;
      - as margens, os recuos e os tamanhos (fixo, `conteudo`, `preencher`, `restricao`, %, mínimos e máximos);
      - os vieses, as cadeias com os pesos, as guias, as barreiras, os grupos e a proporção;
      - o círculo, o `fluxo` e o `visivel=some` com as margens de quando some;
      - os ciclos como erro.
- [ ] 1.2 Os contêineres em fluxo completos: o `peso`, a `gravidade` e o `alinhar` na `coluna` e na `linha`, o
      `<camadas>` e a `rolagem` horizontal.
- [ ] 1.3 O carregador:
      - o `<restricoes>` desenhado pelo motor;
      - o motor rodando de novo só quando algo muda;
      - a janela com o tamanho, os mínimos e o redimensionável.
- [ ] 1.4 As telas de teste da tabela de equivalência (design.md), uma por linha, e as três telas de referência
      com os quadros esperados em 360, 600, 840, 1280 e 1920. O teste de 200 componentes em menos de 0,5 ms.
- [ ] 1.5 A Ajuda "Telas em XML" com o `<restricoes>`, e a versão do kit.

## 2. O desenhador, parte 1 (glove-forms)
- [ ] 2.1 O desenhador como biblioteca (`glove-forms-designer`) e os três modos (Código, Dividido, Desenho) no `gforms`,
      com o editor de código da glove-ui.
- [ ] 2.2 A camada de edição:
      - a seleção;
      - os círculos das âncoras e ligar e desligar com o mouse;
      - as linhas das regras com a distância;
      - as oito alças;
      - arrastar livre com o encaixe;
      - as guias com o mouse.
- [ ] 2.3 O painel de atributos:
      - o quadro das regras (as âncoras, as margens, os vieses e o modo da largura e da altura);
      - os atributos comuns, e todos os atributos com busca;
      - as variáveis do tema.
- [ ] 2.4 A árvore de componentes (reordenar arrastando, o olho, os avisos), a Planta, e a prévia com as alças de
      tamanho e os tamanhos prontos.
- [ ] 2.5 Os testes de `edit.rs` de cada ação (ligar, desligar, arrastar, redimensionar), a tela de login feita só
      com o mouse na sessão oculta, e o teste do desenho igual ao app.

## 3. O desenhador, parte 2
- [ ] 3.1 A seleção múltipla, alinhar e distribuir, as cadeias pelo menu, empacotar e expandir.
- [ ] 3.2 A ligação automática e Inferir regras.
- [ ] 3.3 Os avisos com o conserto (sem regra, ciclo, id repetido, texto cortado).
- [ ] 3.4 O teclado inteiro, copiar e colar entre telas, duplicar, o zoom, arrastar a vista e as réguas.
- [ ] 3.5 O tema e o idioma da prévia (também um idioma da direita para a esquerda).
- [ ] 3.6 As telas de cadastro e de mestre e detalhe feitas só com o mouse, os 60 quadros ao arrastar com 200
      componentes, a Ajuda "Glove Forms" reescrita, e a versão.

## 4. O gcode com os três modos
- [ ] 4.1 O seletor Código, Dividido e Desenho na aba do `.gform`, guardado por arquivo. O Desenho com o
      `Designer` embutido, editando o mesmo texto da aba e com um desfazer só.
- [ ] 4.2 O autocompletar das tags, dos atributos, dos ids nas âncoras e dos lados.
- [ ] 4.3 Conferir os três modos com a tela de cadastro na sessão oculta, a Ajuda do Glove Code e a versão.

## 5. As variantes por tamanho
- [ ] 5.1 A `<variante>` no carregador (as classes de tamanho do Android) e no desenhador (o seletor de tamanho
      mostra qual vale, e editar numa variante grava nela).
- [ ] 5.2 A tela de mestre e detalhe com a variante abaixo de 600, conferida nos cinco tamanhos.
