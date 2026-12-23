## ADDED Requirements

### Requirement: Mudanças na margem
O editor SHALL marcar na margem as linhas novas, mudadas e apagadas em relação ao último commit, e SHALL
permitir desfazer ou preparar um trecho pela marca.

#### Scenario: Desfazer um trecho
- **WHEN** o usuário clica na marca de um trecho mudado e escolhe "Desfazer o trecho"
- **THEN** o trecho volta ao texto do último commit, e a marca some

### Requirement: Preparar por trecho e commit
O painel Controle de Versão SHALL preparar e despreparar arquivos, trechos e linhas, e SHALL fazer commit,
amend, push, pull e fetch.

#### Scenario: Commit de um trecho só
- **WHEN** um arquivo tem dois trechos mudados, e o usuário prepara só o primeiro e faz commit
- **THEN** o commit tem só o primeiro trecho, e o segundo continua como mudança não preparada

### Requirement: Ramos e conflitos
O editor SHALL criar, trocar, juntar e apagar ramos, guardar e aplicar stash, e SHALL resolver conflitos
com "Aceitar o atual / o que chega / os dois".

#### Scenario: Resolver um conflito
- **WHEN** um merge deixa um arquivo em conflito, e o usuário aceita "os dois" e termina o merge
- **THEN** o arquivo tem os dois lados, sem marcadores, e `git status` fica limpo

### Requirement: Histórico e autoria
O editor SHALL mostrar o histórico do arquivo e da linha, e o blame discreto na linha atual.

#### Scenario: Quem mudou a linha
- **WHEN** o cursor para numa linha
- **THEN** no fim dela aparece, apagado, o autor, a data e o título do commit que a mudou por último

### Requirement: Metas do Git
Cada ação do painel SHALL dar o mesmo resultado do `git` no corpus Git, e o Git SHALL nunca segurar o
quadro, mesmo num repositório de 50 mil arquivos.

#### Scenario: Igual ao git add -p
- **WHEN** o teste prepara um trecho pelo painel e o mesmo trecho pelo `git add -p` numa cópia
- **THEN** os dois `git diff --cached` são iguais
