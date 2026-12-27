# Delta for update-channels

## ADDED Requirements

### Requirement: Dois canais de atualização

O Glove OS MUST oferecer os canais Estável e Testes. Quem está no Estável MUST NOT receber uma versão
de teste. Quem está no Testes MUST receber a maior versão entre a de teste e a estável.

#### Scenario: Estável não recebe teste

- **WHEN** o computador está no Estável e sai a versão `0.16.0~teste.3`
- **THEN** o apt não a oferece, e a Atualização de Software diz "Tudo em dia"

#### Scenario: Uma estável nova não passa por cima do Testes

- **WHEN** o computador está no Testes com `0.16.0~teste.3` e sai a estável `0.15.255`
- **THEN** ele continua com a de teste, que traz essa correção na próxima versão de teste

#### Scenario: O Testes aprovado

- **WHEN** sai a estável `0.16.0`
- **THEN** quem está no Testes com `0.16.0~teste.N` a recebe como atualização

### Requirement: Escolher o canal

A Atualização de Software MUST mostrar o canal e permitir trocar, com a confirmação em janela própria e
a senha de administrador. A volta ao Estável MUST oferecer esperar a próxima estável ou voltar agora;
voltar agora MUST desligar antes o que só existe no Testes.

#### Scenario: Trocar para Testes

- **WHEN** o usuário escolhe Testes e confirma com a senha
- **THEN** em menos de 30 s com internet o canal é Testes, e "Buscar Atualizações" oferece a versão
  de teste

#### Scenario: Voltar agora com o Glove Init ligado

- **WHEN** o usuário volta agora ao Estável com o Glove Init ativo
- **THEN** o Glove Init é desligado (o próximo boot é pelo systemd), a última estável é instalada e a
  sessão pede para encerrar

#### Scenario: Esperar a próxima estável

- **WHEN** o usuário escolhe esperar
- **THEN** nada é instalado agora; a janela mostra "Estável (esperando a 0.16.0)", e quando ela sai o
  computador a recebe e a marca some

### Requirement: Um canal não estraga o outro

Cada publicação MUST manter o suite do outro canal como está no ar, assinado, e MUST NOT publicar se
algum dos dois suites ficar sem `InRelease` válido ou o não mexido mudar.

#### Scenario: Versão estável com o Testes no ar

- **WHEN** sai uma versão estável
- **THEN** o `dists/glove-testing/Packages` publicado é o mesmo de antes, byte a byte

#### Scenario: Versão de teste

- **WHEN** sai uma versão de teste
- **THEN** a release do GitHub é pré-lançamento, o `/releases/latest` continua a estável, e a ISO não
  é montada
