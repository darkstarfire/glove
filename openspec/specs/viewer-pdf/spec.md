# viewer-pdf Specification

## Purpose

TBD - created by archiving change viewer-pdf-study. Update Purpose after archive.

## Requirements

### Requirement: Motor de PDF dentro do app
O Visualizador SHALL abrir PDF com a biblioteca do poppler carregada no próprio app, numa linha de execução separada da interface. Se a biblioteca não estiver instalada, o PDF SHALL abrir pelo caminho antigo, só para leitura, com um aviso de que marcações não estão disponíveis.

#### Scenario: Abrir um PDF
- **WHEN** o usuário abre um PDF de 300 páginas
- **THEN** a primeira página aparece sem esperar o resto do documento, e a janela continua respondendo

#### Scenario: PDF com senha ou estragado
- **WHEN** o PDF não pode ser aberto
- **THEN** o app mostra o motivo e continua aberto

### Requirement: Zoom na hora e nítido em seguida
Ao mudar o zoom (Ctrl + roda, pinça, menu ou teclado), a página SHALL aparecer no tamanho novo no quadro seguinte, esticada pela GPU a partir do que já está desenhado. Quando o gesto para, a parte visível SHALL ser redesenhada na resolução nova, sem limite fixo de dpi. O ponto sob o ponteiro SHALL ficar no lugar.

#### Scenario: Ampliar um livro
- **WHEN** o usuário gira a roda com Ctrl para ir de 100% a 400%
- **THEN** a página cresce junto com a roda, e as letras ficam nítidas logo depois de a roda parar

#### Scenario: Zoom muito alto
- **WHEN** o zoom está em 1600%
- **THEN** as letras continuam nítidas, e só a parte visível é desenhada

### Requirement: Rolagem contínua e navegação
As páginas SHALL ficar uma abaixo da outra, roláveis sem troca de página. O app SHALL oferecer miniaturas, o sumário do PDF quando ele existe, "ir para a página", ajuste à largura e à página inteira, e SHALL mostrar a página atual e o total.

#### Scenario: Rolar entre páginas
- **WHEN** o usuário rola até o fim de uma página
- **THEN** a página seguinte aparece em continuação, sem tela de espera

#### Scenario: Sumário
- **WHEN** o PDF tem sumário e o usuário clica num capítulo
- **THEN** a leitura vai para o começo daquele capítulo

### Requirement: Texto selecionável, copiável e pesquisável
O usuário SHALL poder selecionar texto arrastando, uma palavra com clique duplo e uma linha com clique triplo, e copiar a seleção. A busca SHALL achar o termo no documento inteiro, marcar os achados e ir ao próximo e ao anterior. Links internos SHALL levar ao destino, e links externos SHALL abrir no app padrão.

#### Scenario: Copiar um trecho
- **WHEN** o usuário arrasta de uma palavra a outra e pressiona Ctrl+C
- **THEN** a área de transferência recebe exatamente aquele texto, na ordem de leitura

#### Scenario: Buscar
- **WHEN** o usuário busca uma palavra que aparece em cinco páginas
- **THEN** todas as ocorrências ficam marcadas, e Enter leva de uma à seguinte

### Requirement: Marca-texto com escolha de cor
Com texto selecionado, o app SHALL oferecer marca-texto em seis cores prontas e "Outra Cor…", além de sublinhar e riscar. A última cor usada SHALL ser lembrada. Um modo marca-texto SHALL aplicar a cor escolhida a cada seleção nova. Clicar numa marcação SHALL permitir trocar a cor, comentar e apagar.

#### Scenario: Marcar um trecho
- **WHEN** o usuário seleciona uma frase e escolhe a cor verde
- **THEN** a frase fica marcada em verde, seguindo as linhas do texto

#### Scenario: Trocar a cor
- **WHEN** o usuário clica numa marcação amarela e escolhe azul
- **THEN** a marcação fica azul

#### Scenario: Apagar
- **WHEN** o usuário clica numa marcação e escolhe Apagar
- **THEN** a marcação some, e o texto continua como era

### Requirement: Comentários
O usuário SHALL poder comentar um trecho marcado ou um ponto qualquer da página. O app SHALL abrir uma caixa de texto; ao salvar, a anotação SHALL aparecer na página como um ícone de nota. O texto SHALL aparecer ao passar o mouse e SHALL poder ser editado e apagado.

#### Scenario: Comentar um trecho
- **WHEN** o usuário seleciona um parágrafo, escolhe Comentar, escreve e salva
- **THEN** o parágrafo fica marcado, e um ícone de nota aparece no fim dele

#### Scenario: Nota solta
- **WHEN** o usuário escolhe a ferramenta de nota e clica na margem
- **THEN** a caixa de texto abre ali, e ao salvar o ícone da nota fica naquele ponto

#### Scenario: Cancelar
- **WHEN** o usuário abre a caixa e pressiona Esc sem escrever
- **THEN** nada é criado

### Requirement: Anotações gravadas no próprio PDF
Marcações e comentários SHALL ser gravados no arquivo como anotações padrão do PDF, em atualização incremental, de forma automática. O original SHALL NOT ser perdido se a gravação falhar. Anotações feitas em outros leitores SHALL aparecer e SHALL poder ser editadas. Se o arquivo não puder ser escrito, o app SHALL avisar e oferecer salvar uma cópia.

#### Scenario: Reabrir
- **WHEN** o usuário marca um trecho, fecha o app e abre o PDF de novo
- **THEN** a marcação está lá

#### Scenario: Outro leitor
- **WHEN** o PDF anotado é aberto em outro leitor de PDF
- **THEN** as marcações e os comentários aparecem nele

#### Scenario: Arquivo só para leitura
- **WHEN** o PDF está numa pasta sem permissão de escrita e o usuário marca um trecho
- **THEN** o app avisa que não pode gravar ali e oferece salvar uma cópia com as anotações

### Requirement: Caderno
Um painel SHALL listar marcações, comentários e marcadores de página, em ordem de página, com o trecho marcado e o comentário. Ele SHALL filtrar por cor e por tipo, levar ao lugar com um clique, e exportar tudo em Markdown ou texto.

#### Scenario: Ir a uma anotação
- **WHEN** o usuário clica num item do caderno
- **THEN** a leitura vai para a página daquele item, com ele à vista

#### Scenario: Exportar
- **WHEN** o usuário exporta o caderno
- **THEN** o arquivo traz cada trecho marcado com a página e o comentário

### Requirement: Marcadores de página e lugar da leitura
O usuário SHALL poder pôr e tirar um marcador em qualquer página. O app SHALL lembrar, para cada PDF, a página, a posição e o zoom em que a leitura parou, e SHALL mostrar o progresso da leitura.

#### Scenario: Voltar ao livro
- **WHEN** o usuário fecha um livro na página 87 e o abre no dia seguinte
- **THEN** ele abre na página 87, no mesmo ponto

### Requirement: Consulta sem sair da página
Com uma palavra ou trecho selecionado, o app SHALL oferecer a definição nos dicionários instalados, a tradução e a busca na Wikipédia. A tradução usa um serviço da internet: o app SHALL pedir a concordância do usuário na primeira vez, dizendo que o texto selecionado sai do computador, e SHALL NOT enviar nada sem ela. As palavras consultadas SHALL entrar numa lista de vocabulário.

#### Scenario: Definição
- **WHEN** o usuário seleciona uma palavra e escolhe Dicionário
- **THEN** a definição aparece num cartão ao lado da palavra

#### Scenario: Sem dicionário instalado
- **WHEN** não há dicionário para a palavra
- **THEN** o cartão diz isso e indica como instalar dicionários

#### Scenario: Primeira tradução
- **WHEN** o usuário pede a tradução pela primeira vez
- **THEN** o app explica que o trecho será enviado a um serviço da internet e só traduz se ele aceitar

### Requirement: Cor da página
O usuário SHALL poder ler com a página branca, sépia ou noite. As marcações SHALL continuar legíveis nas três.

#### Scenario: Ler à noite
- **WHEN** o usuário escolhe Noite
- **THEN** o fundo das páginas fica escuro e o texto claro

### Requirement: Leitor de PDF desenhado pela GPU
As páginas SHALL ser guardadas pela GPU em ladrilhos e movidas, esticadas e compostas por ela. A seleção, as marcações em edição, a barra da seleção, a caixa de comentário, os cartões e o caderno SHALL ser desenhados como comandos da GPU. O desenho do conteúdo de cada ladrilho pelo poppler SHALL acontecer fora do quadro, noutra linha de execução.

#### Scenario: Rolar
- **WHEN** o usuário rola um PDF já desenhado
- **THEN** nenhum pixel é pintado na CPU durante o quadro

### Requirement: Metas de pronto do leitor de PDF
O leitor SHALL cumprir estas metas, medidas como descrito no design:
- ladrilhos nítidos da parte visível em menos de 150 ms depois de o zoom parar;
- preparo do quadro na CPU abaixo de 2 ms em média durante zoom e rolagem;
- texto copiado igual ao do `pdftotext` para o mesmo trecho;
- arquivo anotado que começa com os bytes do original e é lido sem erro pelo `pdfinfo` e pelo `pdftotext`;
- 0 pixels pintados na CPU nas peças novas da interface.

#### Scenario: Conferência das metas
- **WHEN** a bateria de testes e as medições da sessão oculta rodam
- **THEN** todas as metas acima são cumpridas e os números ficam anotados no `tasks.md`

### Requirement: Marcação na hora
Uma marcação feita pelo usuário SHALL aparecer no mesmo quadro do pedido, desenhada pela janela (pela GPU), sem esperar o motor do PDF. Quando o motor a põe no documento, SHALL ser redesenhados só os ladrilhos que a marcação toca — os outros ladrilhos da página ficam como estão —, e a janela deixa de desenhá-la quando a página já a mostra.

#### Scenario: Marcar numa tela grande
- **WHEN** o usuário marca uma linha numa página que ocupa dezenas de ladrilhos
- **THEN** a cor aparece no mesmo quadro e só os ladrilhos daquela linha (e a miniatura) são desenhados de novo
