## ADDED Requirements

### Requirement: Páginas de PDF em ladrilhos da GPU
As páginas de um PDF SHALL ser desenhadas (transformar o PDF em pixels) numa linha de execução própria, fora do quadro, e entregues à GPU como ladrilhos que ela guarda, move, estica e compõe. Esse desenho é a única parte do leitor de PDF que fica na CPU: a placa não interpreta PDF. Durante um quadro, nenhum pixel do leitor SHALL ser pintado na CPU.

#### Scenario: Zoom
- **WHEN** o usuário dá zoom num PDF
- **THEN** a GPU estica os ladrilhos que já tem no mesmo quadro, e os ladrilhos nítidos chegam depois, vindos da outra linha de execução

### Requirement: Controles do kit pela GPU
Os controles do kit usados nas janelas dos apps SHALL ir para a GPU: os segmentos de um controle segmentado como retângulos de cantos arredondados; o texto, a seleção e o cursor de campos e áreas de texto como retângulos e letras recortados à área; e os desenhos livres pequenos (ícones dos botões, a lupa, o "x", setas, a sombra interna de um campo) como figuras pintadas uma única vez e guardadas pela GPU, colocadas dali em diante sem pintar de novo.

#### Scenario: Janela do leitor
- **WHEN** a janela do leitor de PDF é desenhada em modo GPU, com barra de ferramentas, campo de busca, barra lateral, caixa de comentário ou cartão de consulta
- **THEN** a lista de comandos não tem imagem pintada pela CPU, em nenhuma aparência e em nenhuma escala testada
