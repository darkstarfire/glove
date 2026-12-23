## ADDED Requirements

### Requirement: Inteligência pelo LSP
Para cada arquivo com um servidor de linguagem, o editor SHALL oferecer:
- completar, diagnósticos, hover, assinatura;
- definição, referências, implementação;
- renomear, formatar, code actions;
- símbolos do arquivo e do projeto;
- inlay hints, semantic tokens, code lens.

O editor SHALL ligar vários servidores ao mesmo arquivo quando a linguagem pede.

#### Scenario: Renomear em todo o projeto
- **WHEN** o usuário aperta F2 sobre uma classe usada em cinco arquivos e digita o nome novo
- **THEN** os cinco arquivos mudam, inclusive os que não estavam abertos, e um Ctrl+Z em cada aba desfaz
  a mudança dela

#### Scenario: Servidor lento não trava
- **WHEN** o servidor demora 500 ms para responder ao completar
- **THEN** a digitação continua sem atraso, e a lista aparece quando a resposta chega, se o cursor
  ainda estiver no mesmo lugar

### Requirement: Instalar servidores sem sudo
Ao abrir um arquivo de uma linguagem sem servidor instalado, o editor SHALL oferecer instalá-lo na pasta do
usuário, e SHALL mostrar o estado e o registro de cada servidor.

#### Scenario: Primeiro arquivo TypeScript
- **WHEN** o usuário abre um `.ts` e o vtsls não está instalado
- **THEN** uma faixa oferece "Instalar o servidor de TypeScript"; ao aceitar, ele é instalado sem senha,
  liga sozinho, e a faixa some

### Requirement: Cores pelo tree-sitter
As cores, o dobrar e a seleção por estrutura SHALL vir do tree-sitter quando houver gramática, calculadas
fora da thread do desenho, sem piscar ao digitar.

#### Scenario: Arquivo grande
- **WHEN** o usuário digita num arquivo de 20 mil linhas
- **THEN** as cores já mostradas acompanham o texto, e as novas chegam sem segurar o quadro

### Requirement: Extensões do Zed
O editor SHALL instalar extensões do registro do Zed pela própria loja e SHALL usar delas as linguagens,
os servidores (WASM), os temas, os ícones e os trechos.

#### Scenario: Instalar uma linguagem
- **WHEN** o usuário instala pela loja uma extensão de linguagem com servidor em WASM
- **THEN** abrir um arquivo dessa linguagem dá cores e completar sem mais nenhum passo

### Requirement: Metas das linguagens
O corpus de linguagens SHALL passar com os servidores reais, e digitar com um servidor respondendo SHALL
manter o preparo do quadro em ≤ 8 ms (p99).

#### Scenario: Corpus
- **WHEN** roda o teste de integração com os servidores instalados
- **THEN** completar, diagnóstico, definição, renomear e formatar passam em cada linguagem do corpus
