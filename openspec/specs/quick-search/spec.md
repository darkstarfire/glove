# quick-search Specification

## Purpose

A Busca Rápida é o painel único do Glove para achar e agir: abre apps, painéis e arquivos, faz contas,
roda ações do sistema e comandos do usuário, tudo pelo teclado.

## Requirements

### Requirement: Ações por resultado

Cada resultado SHALL ter uma ação principal (Enter) e, quando fizer sentido, uma segunda ação
(Ctrl+Enter). Ctrl+K SHALL abrir a lista de todas as ações do resultado escolhido, filtrável pelo que
for digitado. O rodapé do painel SHALL dizer o que Enter e Ctrl+Enter fazem no item escolhido.

#### Scenario: Segunda ação de um arquivo
- **WHEN** um arquivo está escolhido e o usuário aperta Ctrl+Enter
- **THEN** o Arquivos abre a pasta dele com o arquivo selecionado

#### Scenario: Menu de ações
- **WHEN** um arquivo está escolhido e o usuário aperta Ctrl+K e digita "cam"
- **THEN** a lista mostra só "Copiar Caminho" e Enter copia o caminho

### Requirement: Calculadora na linha de busca

Quando o texto digitado for uma conta ou uma conversão válida, o primeiro resultado SHALL ser a
resposta. Enter SHALL copiar a resposta. A calculadora MUST aceitar as quatro operações, parênteses,
potência, porcentagem ("15% de 240", "240 + 15%"), vírgula ou ponto como separador decimal, e
conversões de comprimento, massa, volume, área, velocidade, tempo, dados e temperatura
("10 km em milhas", "72 f em c", "2 h em min"). Texto que não é conta MUST NOT produzir resposta.

#### Scenario: Conta simples
- **WHEN** o usuário digita "(12+3)*4"
- **THEN** o primeiro resultado mostra "60" e Enter põe "60" na área de transferência

#### Scenario: Nome de app com número
- **WHEN** o usuário digita "7zip"
- **THEN** nenhuma resposta de calculadora aparece

### Requirement: Ações do sistema

A Busca SHALL oferecer, pelo nome, as ações: Bloquear a Tela, Dormir, Reiniciar, Desligar, Encerrar
Sessão, Protetor de Tela, Abrir o Lixo, Esvaziar o Lixo, Mudo, Aumentar e Diminuir o Volume, Volume em
0/25/50/75/100%, Tocar/Pausar, Próxima e Faixa Anterior, Mostrar a Mesa, Alternar Claro/Escuro e
Ocultar os Outros. Reiniciar, Desligar, Encerrar Sessão e Esvaziar o Lixo MUST pedir confirmação
(Enter confirma, Esc cancela). As ações SHALL poder ser desligadas nas Preferências.

#### Scenario: Ação destrutiva
- **WHEN** o usuário escolhe "Reiniciar" e aperta Enter
- **THEN** aparece a confirmação, e Esc fecha sem reiniciar

### Requirement: Busca de arquivos

Com texto digitado, um arquivo SHALL casar quando todas as palavras aparecem no nome, em qualquer
ordem, sem diferenciar maiúsculas nem acentos. A tela "Buscar Arquivos" SHALL mostrar os 20 arquivos
mudados mais recentemente quando nada foi digitado, filtrar por tipo (Pastas, Documentos, Imagens,
Áudio, Vídeos, Compactados) e oferecer: Abrir, Mostrar no Arquivos, Olhada Rápida (Ctrl+Y), Copiar
Caminho, Copiar Nome e Mover para o Lixo. Pastas excluídas nas Preferências MUST NOT aparecer.

#### Scenario: Palavras fora de ordem
- **WHEN** existe "relatório vendas 2026.pdf" e o usuário digita "2026 relatorio"
- **THEN** o arquivo aparece nos resultados

### Requirement: Atalhos web, apelidos, favoritos e comandos próprios

O usuário SHALL poder guardar atalhos web (nome + endereço com `{texto}` opcional), dar um apelido a
qualquer resultado, marcar favoritos (mostrados com o painel vazio) e criar comandos próprios (nome +
linha de shell com `{texto}` opcional). Um comando próprio MUST rodar só quando escolhido pelo
usuário e MUST NOT rodar com privilégios de administrador.

#### Scenario: Atalho web com argumento
- **WHEN** existe o atalho "wiki" para `https://pt.wikipedia.org/wiki/{texto}` e o usuário digita "wiki tigre" e aperta Enter
- **THEN** o navegador padrão abre o endereço com "tigre" no lugar de `{texto}`

### Requirement: Metas de pronto

O painel SHALL ser desenhado pela GPU. Com o índice de 30.000 arquivos, a lista de resultados de uma
tecla MUST ficar pronta em menos de 8 ms e o preparo do quadro do painel MUST ficar abaixo de 2 ms
(medidos com `GLOVE_PROF`). O corpus de teste da calculadora (pelo menos 120 expressões, incluídas 30
que não são contas) MUST passar inteiro. O painel MUST ser conferido nos temas claro, grafite,
moderno e moderno escuro.

#### Scenario: Corpus da calculadora
- **WHEN** os testes de unidade rodam
- **THEN** todas as expressões do corpus dão a resposta esperada, e nenhum dos textos que não são contas dá resposta
