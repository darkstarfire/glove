## ADDED Requirements

### Requirement: A tela em XML
O glove-ui SHALL carregar telas descritas em `.gform` (contêineres, componentes, ids, atributos e estilos) e SHALL
desenhá-las com os mesmos widgets e a mesma aparência de uma tela escrita à mão.

#### Scenario: Um botão pelo id
- **WHEN** um app carrega uma tela com `<botao id="salvar" texto="Salvar"/>` e o usuário clica nele
- **THEN** `tela.clicou("salvar")` dá verdadeiro naquele quadro

### Requirement: Estilos
A tela SHALL aceitar estilo na tag e em folhas `.gcss`, com classes, estados e as variáveis do tema. Sem estilo,
SHALL seguir o tema do Glove escolhido pelo usuário.

#### Scenario: O estado ao passar o mouse
- **WHEN** um botão tem a classe `perigo`, com `.perigo:hover { fundo: #e44; }`, e o mouse passa sobre ele
- **THEN** o fundo do botão fica `#e44` enquanto o mouse está em cima

### Requirement: Backend em qualquer linguagem
O `gforms run` SHALL desenhar uma tela `.gform` e SHALL trocar eventos e dados com um backend em outro processo por
JSON-RPC, sem esperar o backend no quadro.

#### Scenario: Backend em Python
- **WHEN** a tela de cadastro roda com o backend em Python, e o usuário digita um nome e clica em Salvar
- **THEN** o backend recebe o evento com o nome, e o aviso "Salvo!" que ele manda aparece na tela

#### Scenario: Backend lento
- **WHEN** o backend demora 2 s para responder a um evento
- **THEN** a tela continua respondendo ao mouse e ao teclado nesse tempo

### Requirement: Glove Forms
O `gforms` SHALL abrir o desenhador de um `.gform` (também pelo ícone e pelo clique duplo no Finder), e o
`gforms run` SHALL rodar a tela com um backend. O gcode SHALL abrir o `.gform` nos modos Código e Dividido, com um
botão que o abre no Glove Forms. O desenhador MUST NOT mudar nada no arquivo além do que o usuário mudou.

#### Scenario: Abrir e salvar sem mudar
- **WHEN** o usuário abre no `gforms` um `.gform` escrito à mão, com comentários, e salva sem mexer
- **THEN** o arquivo fica idêntico ao original

#### Scenario: Da prévia ao código
- **WHEN** no modo Dividido o usuário clica num botão da prévia
- **THEN** o cursor do XML vai para a linha da tag daquele botão

### Requirement: Metas das telas em XML
As telas SHALL cumprir as metas medidas da proposta:
- ler 100 componentes em menos de 1 ms;
- o quadro a menos de 5% da tela à mão;
- nada desenhado na CPU;
- a prévia no quadro seguinte;
- o evento do backend em menos de 1 ms no percentil 99.

#### Scenario: Igual à tela à mão
- **WHEN** a auditoria de CPU mede a tela de cadastro em XML e a mesma tela escrita à mão
- **THEN** a diferença no tempo do quadro fica abaixo de 5%
