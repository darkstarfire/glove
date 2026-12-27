## ADDED Requirements

### Requirement: Disposição por regras
O carregador do `.gform` SHALL dispor os filhos de um `<restricoes>` pelas âncoras de cada um:
- os lados, o início e o fim, e a linha de base;
- o alvo no pai, em outro componente, numa guia ou numa barreira;
- as margens, os vieses, as cadeias, a proporção e os tamanhos fixo, `conteudo`, `preencher` e
  `restricao`.

A disposição SHALL ser a mesma no desenhador e no app, em qualquer tamanho de janela.

#### Scenario: O botão preso embaixo
- **WHEN** uma tela tem `<botao id="entrar" baixo="pai.baixo" fim="pai.fim" margem-baixo="16" margem-fim="16"/>` e a janela vai de 400 para 900 de altura
- **THEN** o botão fica sempre a 16 da borda de baixo e da direita

#### Scenario: O campo que vai até a borda
- **WHEN** um campo tem `largura="restricao" inicio="rotulo.fim" fim="pai.fim"` e a janela cresce 300 em largura
- **THEN** o campo cresce 300 e o rótulo não se mexe

#### Scenario: Regras em ciclo
- **WHEN** `a` tem `topo="b.baixo"` e `b` tem `topo="a.baixo"`
- **THEN** a tela abre, os dois ficam no topo do pai, e o desenhador mostra o aviso do ciclo com os dois ids

### Requirement: Componentes que somem
Um componente com `visivel="some"` SHALL não ocupar lugar. As âncoras ligadas a ele SHALL passar ao alvo dele, com
a margem de quando some, se houver.

#### Scenario: O aviso escondido
- **WHEN** o rótulo `erro` está entre o campo e o botão e passa a `visivel="some"`
- **THEN** o botão sobe para logo abaixo do campo

### Requirement: Os três modos
O `gforms` e a aba do `.gform` no gcode SHALL oferecer os modos Código, Dividido e Desenho. Os três SHALL editar o
mesmo texto, com um desfazer só.

#### Scenario: Trocar de modo sem salvar
- **WHEN** o usuário liga uma âncora no Desenho, passa para Código e aperta Ctrl+Z
- **THEN** a âncora some do XML e do Desenho

### Requirement: Ligar âncoras com o mouse
No Desenho, o componente selecionado SHALL mostrar um círculo em cada lado. Arrastar um círculo até um alvo
válido SHALL criar a regra, com a margem igual à distância atual, mudando só o atributo da regra no arquivo.

#### Scenario: Prender na borda de baixo
- **WHEN** o usuário arrasta o círculo de baixo do botão até a borda de baixo da janela, estando a 40 dela
- **THEN** o XML do botão ganha `baixo="pai.baixo" margem-baixo="40"`, nada mais no arquivo muda, e o botão não pula

### Requirement: A prévia em vários tamanhos
O Desenho SHALL deixar redimensionar a janela da prévia e escolher entre tamanhos prontos, refazendo a tela ao
vivo com o mesmo motor do app.

#### Scenario: Ver a janela crescer
- **WHEN** o usuário puxa a borda direita da prévia de 420 até 1280
- **THEN** cada quadro mostra a tela como o app ficaria naquela largura, e a variante que vale é indicada
