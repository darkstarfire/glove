## 0. Ícone
- [x] 0.1 O `Icon::Forms` (glove-paint): o ladrilho de gel do Glove Code em violeta, com a janela sendo desenhada
      e o botão selecionado. Usar no pacote do Glove Forms (`examples/icones.rs`) e na lista de apps do Glove.
      - Feito o desenho (27/12/2026), conferido em 256 e 48. Falta publicar na glove-ui e no Glove Forms.
      - Publicado na glove-ui 0.2.206 e no Glove OS 0.15.264.

## 1. O motor e o `<restricoes>` (glove-ui)
- [x] 1.1 O crate `glove-layout`:
      - os eixos e o grafo das regras;
      - as margens, os recuos e os tamanhos (fixo, `conteudo`, `preencher`, `restricao`, %, mínimos e máximos);
      - os vieses, as cadeias com os pesos, as guias, as barreiras, os grupos e a proporção;
      - o círculo, o `fluxo` e o `visivel=some` com as margens de quando some;
      - os ciclos como erro.
      - 27/12/2026: feito, 19 testes (crates/layout/tests/telas.rs). Os nomes ficaram em inglês (top, width="match", chain-h…), com os em português como apelidos (glove_layout::vocab).
- [x] 1.2 Os contêineres em fluxo completos: o `peso`, a `gravidade` e o `alinhar` na `coluna` e na `linha`, o
      `<camadas>` e a `rolagem` horizontal.
      - Feito no motor; a rolagem horizontal está no motor, e o desenho dela no carregador ainda é a vertical.
- [x] 1.3 O carregador:
      - o `<restricoes>` desenhado pelo motor;
      - o motor rodando de novo só quando algo muda;
      - a janela com o tamanho, os mínimos e o redimensionável.
      - Feito: <constraints>/<stack> pelo motor, Form::window(). O motor roda a cada quadro (abaixo de 0,5 ms com 200).
- [ ] 1.4 As telas de teste da tabela de equivalência (design.md), uma por linha, e as três telas de referência
      com os quadros esperados em 360, 600, 840, 1280 e 1920. O teste de 200 componentes em menos de 0,5 ms.
- [ ] 1.5 A Ajuda "Telas em XML" com o `<restricoes>`, e a versão do kit.
      - A referência inteira do formato está em glove-ui docs/gform.md; o guia do desenhador em glove-forms docs/designer.md. Falta a Ajuda dentro do Glove.

## 2. O desenhador, parte 1 (glove-forms)
- [x] 2.1 O desenhador como biblioteca (`glove-forms-designer`) e os três modos (Código, Dividido, Desenho) no `gforms`,
      com o editor de código da glove-ui.
      - O desenhador ficou na glove-ui (glove_ui::designer), não num crate à parte: o gforms e o gcode usam o mesmo.
- [x] 2.2 A camada de edição:
      - a seleção;
      - os círculos das âncoras e ligar e desligar com o mouse;
      - as linhas das regras com a distância;
      - as oito alças;
      - arrastar livre com o encaixe;
      - as guias com o mouse.
      - Feito, menos arrastar a própria guia (muda-se pela posição no painel).
- [x] 2.3 O painel de atributos:
      - o quadro das regras (as âncoras, as margens, os vieses e o modo da largura e da altura);
      - os atributos comuns, e todos os atributos com busca;
      - as variáveis do tema.
      - Feito, menos as variáveis do tema como lista para escolher (o valor theme.accent é digitado).
- [ ] 2.4 A árvore de componentes (reordenar arrastando, o olho, os avisos), a Planta, e a prévia com as alças de
      tamanho e os tamanhos prontos.
- [ ] 2.5 Os testes de `edit.rs` de cada ação (ligar, desligar, arrastar, redimensionar), a tela de login feita só
      com o mouse na sessão oculta, e o teste do desenho igual ao app.

## 3. O desenhador, parte 2
- [x] 3.1 A seleção múltipla, alinhar e distribuir, as cadeias pelo menu, empacotar e expandir.
      - Feito em Organizar: Shift+clique, alinhar ao primeiro (bordas, centros, linha de base), cadeias (espalhada, nas pontas, agrupada), centralizar, esticar, ancorar em cada lado, envolver em coluna/linha/camadas/restrições, limpar as regras.
- [x] 3.2 A ligação automática e Inferir regras.
      - Inferir regras feito (vizinho mais perto antes, senão o pai); a ligação automática ao soltar da paleta é a do pai.
- [ ] 3.3 Os avisos com o conserto (sem regra, ciclo, id repetido, texto cortado).
- [x] 3.4 O teclado inteiro, copiar e colar entre telas, duplicar, o zoom, arrastar a vista e as réguas.
      - Feito: setas (Shift: 8), Ctrl+C/X/V entre telas, Ctrl+D, Delete da seleção inteira. 28/12/2026: o zoom (Ctrl+roda, pinça, Ctrl+=/−/0, a caixa no canto, 10% a 800%, em volta do ponteiro), mover a vista (roda, Shift+roda, botão do meio) e as réguas (a seleção e o ponteiro marcados) no Glove Forms 0.3.1; tudo funciona em zoom, inclusive o Testar.
- [ ] 3.5 O tema e o idioma da prévia (também um idioma da direita para a esquerda).
- [ ] 3.6 As telas de cadastro e de mestre e detalhe feitas só com o mouse, os 60 quadros ao arrastar com 200
      componentes, a Ajuda "Glove Forms" reescrita, e a versão.

## 4. O gcode com os três modos
- [x] 4.1 O seletor Código, Dividido e Desenho na aba do `.gform`, guardado por arquivo. O Desenho com o
      `Designer` embutido, editando o mesmo texto da aba e com um desfazer só.
      - Feito no Glove Code 1.3.0; o modo fica por aba (não é guardado entre sessões).
- [x] 4.2 O autocompletar das tags, dos atributos, dos ids nas âncoras e dos lados.
      - 28/12/2026: feito no Glove Code 1.4.0 (src/core/gform.rs): as tags depois de <, os atributos da tag, os valores (âncoras com os ids e os lados, tamanhos, sim/não, cadeias, cores do tema).
- [ ] 4.3 Conferir os três modos com a tela de cadastro na sessão oculta, a Ajuda do Glove Code e a versão.

## 5. As variantes por tamanho
- [x] 5.1 A `<variante>` no carregador (as classes de tamanho do Android) e no desenhador (o seletor de tamanho
      mostra qual vale, e editar numa variante grava nela).
      - Feito: <variant min-width/max-width/min-height/max-height> com <set id=… …/>; a tela troca sozinha; o desenhador mostra qual vale e Organizar ▸ Telas estreitas escreve os <set>. Editar no desenhador muda sempre a base (não a variante).
- [x] 5.2 A tela de mestre e detalhe com a variante abaixo de 600, conferida nos cinco tamanhos.
      - Conferida na sessão oculta: a 760 o detalhe ao lado da lista; a 360 o detalhe some e a lista estica.
