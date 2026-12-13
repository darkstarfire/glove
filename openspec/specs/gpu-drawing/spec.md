# gpu-drawing Specification

## Purpose

TBD - created by archiving change compositor-pieces-on-gpu. Update Purpose after archive.

## Requirements

### Requirement: Peças do compositor pela GPU
Toda peça do compositor que vira textura SHALL ser gravada como lista de comandos e desenhada pelo GLES do compositor quando a GPU está disponível. As peças cobertas são estas: Dock, ícones da mesa, seleção, Exposé, alternadores, Forçar Encerrar, Central de Controle, avisos de volume e brilho, bloqueio, telas de saída, avisos, mesas e Launchpad. Sem GPU, com placa emulada ou com "Desenhar sem a placa de vídeo", elas SHALL voltar sozinhas à CPU com os mesmos pixels.

#### Scenario: Rótulo do Dock
- **WHEN** o mouse passa sobre um ícone do Dock numa máquina com GLES
- **THEN** o rótulo é gravado como lista de comandos e a CPU não pinta os pixels dele

#### Scenario: Reserva pela CPU
- **WHEN** `GLOVE_NO_GPU_CHROME=1` está definido
- **THEN** as mesmas peças são pintadas pela CPU e aparecem iguais

### Requirement: O que fica na CPU
Tudo o que o Glove desenha SHALL ser gravado como lista de comandos e pintado pela GPU, inclusive os desfoques (bloqueio, tela de login, fundo do Launchpad), o tecido da pasta do Launchpad, as faixas curvas do protetor e do papel "ondas" e os papéis desenhados por código. SHALL ficar na CPU só o que a placa não faz ou que pesaria mais nela: abrir a imagem de um papel de parede e ajustá-la ao tamanho da tela, numa linha de execução própria, fora do quadro. Sem a GPU, as mesmas peças SHALL sair iguais pela CPU.

#### Scenario: Bloqueio
- **WHEN** a tela é bloqueada com as peças pela GPU
- **THEN** o fundo é o papel daquela tela desfocado pela GPU a partir da textura dele, sem pixels pintados nem lidos pela CPU

#### Scenario: Papel "ondas"
- **WHEN** o papel "ondas" é desenhado com as peças pela GPU
- **THEN** as faixas vão como malhas com a borda suavizada, e a diferença para a CPU fica abaixo de 24 em todo pixel

#### Scenario: Protetores
- **WHEN** qualquer protetor de tela desenha um quadro em modo GPU
- **THEN** a lista não tem imagem pintada pela CPU

### Requirement: Ícones guardados pela GPU
Os ícones desenhados uma vez e guardados (do Glove e dos temas) SHALL entrar na lista de comandos como referência a uma imagem guardada pela GPU, sem cópia dos pixels a cada desenho, e SHALL dar os mesmos pixels quando tocados pela CPU.

#### Scenario: Ícone do Dock
- **WHEN** o Dock desenha o ícone do Arquivos em modo GPU
- **THEN** a lista tem um comando de imagem guardada com o id do ícone, e tocada pela CPU dá os mesmos pixels

### Requirement: Ponteiros do relógio girados pela GPU
Com o Painel de Widgets aberto, o relógio SHALL ter o mostrador desenhado só quando a cidade, o tema ou a escala mudam, e os ponteiros SHALL ser girados pela GPU a cada segundo. Sem o programa de girar, o relógio SHALL voltar a ser desenhado inteiro pela CPU.

#### Scenario: Um segundo com o Painel aberto
- **WHEN** o Painel está aberto e passa um segundo
- **THEN** nenhum pixel do relógio é pintado pela CPU, e o ponteiro dos segundos avança

### Requirement: Formas pela GPU
No modo GPU, o preenchimento e o contorno de retângulos arredondados, círculos e elipses com cor lisa ou degradê (linear ou radial, até 8 paradas) SHALL ser desenhados pela GPU, sem pintura pela CPU. A diferença para a CPU SHALL ficar na borda suavizada.

#### Scenario: Calculadora do Painel
- **WHEN** o widget da calculadora é desenhado em modo GPU
- **THEN** os 74 botões e fundos arredondados entram na lista como formas, e a diferença para a CPU fica só nos pixels da borda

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
