## 1. Medição
- [ ] 1.1 `tools/java-corpus.sh`: baixa (clone raso, numa pasta de cache) o spring-petclinic e o
      gs-rest-service; os projetos de teste ficam em `crates/code/tests/java/`:
      - o Eclipse com `lib/*.jar`;
      - o só IntelliJ com `.iml`, biblioteca e testes;
      - o com Lombok;
      - a classe-teste para gerar código, com os textos esperados.
- [ ] 1.2 Teste de integração (pulado sem JDK/jdtls) que importa cada projeto do corpus e conta os erros
      de classpath; passo do `code-bench` para o tempo do completar no petclinic.

## 2. JDK e jdtls
- [ ] 2.1 Achar os JDKs (`/usr/lib/jvm`, `~/.sdkman/candidates/java`, `~/.jdks`, `JAVA_HOME`) com a
      versão de cada um (o arquivo `release`); escolher o do projeto (pelo `pom.xml`, `build.gradle`,
      `.classpath`, `.iml`) e o que roda o jdtls (≥ 21).
- [x] 2.2 Baixar o jdtls (milestone, soma conferida) e um JDK Temurin (API da Adoptium) para
      `~/.local/share/glove/code/`, sem sudo; a faixa "Instalar o Java" ao abrir um projeto Java sem JDK.
- [ ] 2.3 Ligar o jdtls: a pasta de trabalho por projeto, `vmargs`, o Lombok, as
      `extendedClientCapabilities` e a tabela dos comandos e pedidos do cliente, copiada do vscode-java
      (design, decisão 1).
- [ ] 2.4 `jdt://` → `java/classFileContents` em aba só leitura; baixar as fontes; a barra "Fonte não
      encontrada: código descompilado".

## 3. Abrir projetos
- [ ] 3.1 Eclipse, Maven, Gradle e vários módulos pelo jdtls; recarregar ao salvar o
      `pom.xml`/`build.gradle` (`java/projectConfigurationUpdate`); o estado da importação na barra.
- [ ] 3.2 Importar IntelliJ (`.idea/`, `.iml`, `libraries/*.xml`, `misc.xml`) para as opções de projeto
      não gerenciado; decidir com o corpus se os vários módulos pedem a reserva do design (decisão 3);
      testes do leitor de `.iml`.
- [ ] 3.3 Explorador Java: pacotes, Bibliotecas (do `java.project.getClasspaths`), JDK; abrir a classe de
      um `.jar`.

## 4. Criar
- [x] 4.1 Janela Novo Projeto (própria): Java simples (Eclipse), Maven, Gradle, Spring Boot.
- [x] 4.2 Java simples e Maven escritos pelo gcode; testes do formato (`.project`, `.classpath`,
      `pom.xml`).
- [ ] 4.3 Gradle (`gradle init` ou a distribuição baixada).
- [x] 4.4 Spring Initializr: `GET /metadata/client` (versões, linguagens, dependências com busca),
      `GET /starter.zip`, extrair e abrir; sem rede, uma mensagem clara.
- [x] 4.5 Novo arquivo Java (classe, interface, enum, record, anotação, pacote, `package-info`,
      `module-info`, teste JUnit da classe aberta), com o pacote pela pasta de código.

## 5. Escrever
- [x] 5.1 Organizar imports (com a escolha quando há dois candidatos) e importar ao completar.
- [ ] 5.2 Janela Gerar (campos e métodos, com marcar todos): getters/setters, construtores, `toString`,
      `equals`/`hashCode`, sobrescrever/implementar, delegados.
- [ ] 5.3 Refatorar: extrair (variável, constante, campo, método), inline, mover (com a escolha do
      pacote), mudar a assinatura, renomear com o arquivo.
- [ ] 5.4 Hierarquia de tipos e de chamadas (mudança 3) com os pedidos próprios do jdtls; Javadoc no
      hover.

## 6. Rodar e testar
- [ ] 6.1 Code lens "Rodar | Testar"; rodar com o classpath do jdtls num terminal do painel; links das
      pilhas.
- [ ] 6.2 Configurações de execução (argumentos, variáveis, JDK, perfil do Spring) em
      `.glove/code/run.json` e lidas do `.vscode/launch.json` (só os campos de rodar); janela própria.
- [ ] 6.3 Explorador de Testes: o JUnit Console Standalone, o relatório XML, a árvore, rodar de novo os
      que falharam, ir para a linha do erro.
- [ ] 6.4 Painel Maven/Gradle: fases do Maven, `gradlew tasks --all`, rodar no terminal do painel.

## 7. Spring Boot
- [ ] 7.1 Completar, hover e validar o `application.properties`/`.yml` pelos metadados dos `.jar`; os
      perfis (`application-<perfil>.properties`).
- [ ] 7.2 Painel Spring: aplicações (rodar, parar, a porta lida da saída, "Abrir no navegador"),
      endpoints e beans.
- [ ] 7.3 Spring Tools LS como extra opcional (instalar e ligar).

## 8. Fim
- [ ] 8.1 Todos os critérios do proposal com o corpus, anotando os números aqui; Ajuda "Java no Glove
      Code" (pt e en); traduções; versão do Glove OS.

## Feito em 0.15.212
- 2.2: o jdtls (milestone mais nova, soma da Eclipse) e o Lombok em `~/.local/share/glove/code/servers/jdtls/`;
  o jdtls 1.64 roda só no Java 25 (os bundles da plataforma Eclipse pedem `osgi.ee` 25): com o Java do
  sistema mais antigo, um JRE Temurin 25 (API da Adoptium, soma conferida) só para rodar o servidor.
- Parte de 2.1 e 2.3: os JDKs de `/usr/lib/jvm` viram `java.configuration.runtimes` (o do `java` do PATH
  é o padrão) e o `JAVA_HOME` do jdtls; a pasta de trabalho por projeto em `~/.cache/glove/code/jdtls/`;
  `vmargs`, Lombok e as `extendedClientCapabilities` (com `resolveAdditionalTextEditsSupport`).
- Parte de 2.4: `jdt://` → `java/classFileContents` numa aba só de leitura.
- 5.1: os imports ao completar e o organizar imports (Shift+Alt+O); a escolha entre dois candidatos ainda
  não (o jdtls escolhe sem `advancedOrganizeImportsSupport`).

## Feito em 0.15.213
- 4.1, 4.2, 4.4: a janela Novo Projeto (diálogo próprio, como o assistente do Eclipse) com Projeto Java
  (`.project`, `.classpath`, `.settings/org.eclipse.jdt.core.prefs`, `src`, `lib`), Maven (`pom.xml` com o
  JUnit 5 pelo BOM e `exec.mainClass`), Gradle e Spring Boot; o pacote acompanha o grupo e o nome. O Spring
  Initializr pelo `/metadata/client` (só as versões lançadas) e pelo `starter.tgz` (o `tar` do sistema, sem
  depender do `unzip`); sem rede, a mensagem na janela.
- 4.3, em parte: o Gradle sem `gradle init` — o `build.gradle` e o `settings.gradle` escritos pelo gcode, e o
  `gradle-wrapper.properties` com a versão atual (o jdtls/Buildship baixa essa distribuição); o Testar usa
  o `gradlew`, o `gradle` do PATH ou o baixado em `~/.gradle/wrapper/dists`. Falta o `gradlew` (o jar do
  wrapper).
- 4.5: Nova Classe Java (classe, interface, enum, record, anotação, teste JUnit) com o pacote pela pasta; o
  cursor no corpo. Faltam `package-info` e `module-info`.
- 5.2, em parte: o Gerar pelas ações do jdtls (Ctrl+.): getters/setters, construtores, `toString`,
  `hashCode`/`equals`; o código gerado é formatado (`rangeFormatting`) porque o jdtls copia o espaçamento
  dos vizinhos. A janela com os campos marcados ainda não (pede os `*PromptSupport`).
- 6.1, em parte: Executar (F5) com `java.project.getClasspaths` (escopo runtime) e um arquivo de argumentos
  (`java @arquivo`), num terminal do painel que se reaproveita (Ctrl+C no que rodava, a linha 400 ms
  depois); sem o servidor, `spring-boot:run`/`bootRun`, `exec:java`/`run` ou `javac`+`java`. Testar
  (Ctrl+Shift+F10) com `mvn test -Dtest=` ou `gradle test --tests`. Faltam o code lens e os links das pilhas.
- O terminal embutido (`glove-term`) volta os sinais ao padrão no shell: um app aberto em segundo plano por
  um script herdava o SIGINT ignorado, e o Ctrl+C não parava o programa.

## Feito em 0.15.215
- 5.2: a janela Gerar (diálogo próprio) pelos `*PromptSupport` do jdtls: `java/resolveUnimplementedAccessors` →
  `java/generateAccessors`, `checkConstructorsStatus` → `generateConstructors` (o construtor da superclasse
  numa lista), `checkToStringStatus` → `generateToString`, `checkHashCodeEqualsStatus` →
  `generateHashCodeEquals` (com `regenerate` quando já existem), `listOverridableMethods` →
  `addOverridableMethods`; os campos com caixa, Marcar Todos e Nenhum. A ação que escreve direto some da lista
  quando há a com janela. Falta "delegados".
- 5.3, em parte: as refatorações do jdtls pelo Ctrl+. com a seleção (extrair variável, campo, constante e
  método, try/catch); depois de extrair, o Renomear abre no nome novo (o primeiro identificador que não existia).
  Faltam mover, mudar a assinatura e inline com janela (`advancedExtractRefactoringSupport`).
- 6.1: o ▶ na margem (`main`, a classe de testes e cada `@Test`, com o filtro `Classe#metodo` do Maven e
  `Classe.metodo` do Gradle) e o Ctrl+clique no terminal nas pilhas, nos erros do `javac` e do Maven
  (`glove-term` entrega a linha clicada ao app que o embute).
