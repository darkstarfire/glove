## ADDED Requirements

### Requirement: Abrir qualquer projeto Java
O editor SHALL abrir projetos Eclipse, Maven, Gradle e IntelliJ (inclusive os só com `.iml`) sem o
usuário configurar nada, e SHALL não escrever arquivos no projeto para isso.

#### Scenario: Projeto do IntelliJ
- **WHEN** o usuário abre uma pasta com `.idea/` e um `.iml` com uma biblioteca e uma pasta de testes
- **THEN** o código e os testes compilam sem erro de classpath, e `git status` não mostra arquivo novo

#### Scenario: Sem Java instalado
- **WHEN** o usuário abre um projeto Java numa máquina sem JDK
- **THEN** uma faixa oferece "Instalar o Java"; ao aceitar, o JDK e o jdtls vão para a pasta do usuário
  sem senha, e o projeto abre

### Requirement: Criar projetos como no Eclipse
A janela Novo Projeto SHALL criar projetos Java simples (formato do Eclipse), Maven, Gradle e Spring Boot
(pelo Spring Initializr, com as dependências escolhidas), e SHALL abri-los em seguida.

#### Scenario: Spring Boot com Web e JPA
- **WHEN** o usuário escolhe Spring Boot, Maven, Java 21, as dependências "Spring Web" e "Spring Data JPA",
  e confirma
- **THEN** o projeto aparece aberto, o jdtls o importa sem erro, e `./mvnw -q package` passa

#### Scenario: Projeto Java simples abre no Eclipse
- **WHEN** o usuário cria um projeto Java simples
- **THEN** a pasta tem `src/`, `.project` e `.classpath` no formato do Eclipse, e o projeto abre no
  Eclipse sem mudança

### Requirement: Gerar código e refatorar
O editor SHALL gerar getters e setters, construtores, `toString`, `equals`/`hashCode`, sobrescrever,
implementar e delegar métodos, numa janela de escolha. SHALL organizar imports e SHALL refatorar:
renomear, extrair, inline, mover e mudar a assinatura.

#### Scenario: Getters e setters
- **WHEN** numa classe com três campos o usuário pede Gerar ▸ Getters e Setters e marca dois campos
- **THEN** aparecem os quatro métodos desses dois campos, e o arquivo compila

#### Scenario: Renomear a classe
- **WHEN** o usuário renomeia `ClienteService` para `CustomerService`
- **THEN** o arquivo passa a se chamar `CustomerService.java`, todas as referências mudam, e o projeto
  compila

### Requirement: Rodar e testar
O editor SHALL rodar o `main` e as aplicações Spring Boot pelo code lens e pelas configurações de execução,
e SHALL rodar os testes JUnit 4 e 5 com um Explorador de Testes.

#### Scenario: Rodar um teste que falha
- **WHEN** o usuário clica em "Testar" sobre um método de teste que falha
- **THEN** o Explorador marca o teste em vermelho, mostra a mensagem, e um clique leva à linha do erro

#### Scenario: Rodar a aplicação Spring
- **WHEN** o usuário clica em "Rodar" sobre a classe `@SpringBootApplication`
- **THEN** a saída aparece no painel, o painel Spring mostra a porta, e "Abrir no navegador" abre a página

### Requirement: Spring Boot
O editor SHALL completar, documentar e validar as chaves do `application.properties` e do
`application.yml` pelos metadados das dependências, e SHALL mostrar os endpoints e os beans do projeto.

#### Scenario: Chave desconhecida
- **WHEN** o usuário escreve `server.prot=8081`
- **THEN** a chave fica sublinhada como desconhecida, com a sugestão `server.port`

### Requirement: Metas Java
No corpus Java, o editor SHALL:
- importar cada projeto com 0 erros de classpath;
- mostrar o completar em ≤ 300 ms (p95) no petclinic, com o jdtls pronto;
- dar no Explorador de Testes o mesmo número de testes e o mesmo resultado do `./mvnw test`;
- rodar o petclinic até ele responder 200 na porta 8080.

#### Scenario: Corpus
- **WHEN** roda o teste de integração Java com o JDK e o jdtls instalados
- **THEN** todos os critérios da tabela do proposal passam
