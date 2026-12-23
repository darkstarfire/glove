## ADDED Requirements

### Requirement: Claude no painel
O editor SHALL conversar com o Claude Code pelo Agent Client Protocol, num painel próprio, no projeto
aberto, com a conta do Claude Code do usuário (sem chave de API).

#### Scenario: Primeira conversa
- **WHEN** o usuário logado no Claude Code abre o painel (Ctrl+Shift+L) e pede "explique o
  OwnerController"
- **THEN** a resposta chega aos poucos, formatada, e as leituras de arquivo que o Claude fez aparecem como
  chamadas recolhidas

#### Scenario: Sem o adaptador
- **WHEN** o adaptador ACP não está instalado
- **THEN** o painel oferece instalá-lo, sem senha; até lá, a conversa usa o `claude -p`

### Requirement: Revisar o que o agente muda
O que o agente escreve SHALL virar uma mudança pendente, mostrada como diff no editor. Só os trechos que o
usuário aceita SHALL ir para o arquivo.

#### Scenario: Aceitar uma parte
- **WHEN** o Claude muda dois arquivos e o usuário aceita só o trecho do controller e recusa o resto
- **THEN** só aquele trecho fica no arquivo, o outro arquivo fica como estava, e o Claude é informado do
  que foi recusado

#### Scenario: Desfazer o aceito
- **WHEN** o usuário aceita um trecho e aperta Ctrl+Z no arquivo
- **THEN** o trecho volta a ser como era antes

### Requirement: Licenças
Cada ferramenta que o agente quer usar e que precisa de licença SHALL perguntar no painel, mostrando o
comando ou o diff, com Permitir, Recusar e Sempre permitir nesta conversa.

#### Scenario: Rodar um comando
- **WHEN** o Claude quer rodar `./mvnw test`
- **THEN** o pedido aparece na conversa com o comando; ao permitir, ele roda numa aba "Claude" do painel de
  baixo, e a saída aparece ao vivo

### Requirement: Menções
A caixa de mensagem SHALL aceitar `@arquivo`, `@pasta`, `@símbolo`, a seleção, os problemas, a saída do
terminal e a do último teste, e imagens coladas.

#### Scenario: Corrigir um teste
- **WHEN** o usuário clica em "Perguntar ao Claude" num teste que falhou
- **THEN** a caixa já vem com o teste, a mensagem de erro e o arquivo mencionados

### Requirement: Assistente na seleção
Ctrl+Enter SHALL abrir uma caixa sobre a seleção. O pedido SHALL voltar como diff no lugar: Enter aceita,
Esc descarta.

#### Scenario: Transformar em record
- **WHEN** o usuário seleciona uma classe de dados, aperta Ctrl+Enter e pede "transforme em record"
- **THEN** o diff aparece no lugar da classe, e Esc o descarta sem mudar nada

### Requirement: Leveza com o agente
Com o agente respondendo em streaming, o preparo do quadro SHALL continuar ≤ 8 ms (p99), e o painel SHALL
redesenhar só o que chegou.

#### Scenario: Resposta longa
- **WHEN** o agente falso manda 200 pedaços por segundo durante 30 s
- **THEN** o `code-bench` mede p99 ≤ 8 ms, e digitar no editor ao mesmo tempo não atrasa
