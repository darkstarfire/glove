## 1. Medição
- [x] 1.1 `tools/java-corpus.sh`: baixa (clone raso, numa pasta de cache) o spring-petclinic e o
      gs-rest-service; os projetos de teste ficam em `crates/code/tests/java/`:
      - o Eclipse com `lib/*.jar`;
      - o só IntelliJ com `.iml`, biblioteca e testes;
      - o com Lombok;
      - a classe-teste para gerar código, com os textos esperados.
- [x] 1.2 Teste de integração (pulado sem JDK/jdtls) que importa cada projeto do corpus e conta os erros
      de classpath; passo do `code-bench` para o tempo do completar no petclinic.

## 2. JDK e jdtls
- [x] 2.1 Achar os JDKs (`/usr/lib/jvm`, `~/.sdkman/candidates/java`, `~/.jdks`, `JAVA_HOME`) com a
      versão de cada um (o arquivo `release`); escolher o do projeto (pelo `pom.xml`, `build.gradle`,
      `.classpath`, `.iml`) e o que roda o jdtls (≥ 21).
- [x] 2.2 Baixar o jdtls (milestone, soma conferida) e um JDK Temurin (API da Adoptium) para
      `~/.local/share/glove/code/`, sem sudo; a faixa "Instalar o Java" ao abrir um projeto Java sem JDK.
- [x] 2.3 Ligar o jdtls: a pasta de trabalho por projeto, `vmargs`, o Lombok, as
      `extendedClientCapabilities` e a tabela dos comandos e pedidos do cliente, copiada do vscode-java
      (design, decisão 1).
- [x] 2.4 `jdt://` → `java/classFileContents` em aba só leitura; baixar as fontes; a barra "Fonte não
      encontrada: código descompilado".

## 3. Abrir projetos
- [x] 3.1 Eclipse, Maven, Gradle e vários módulos pelo jdtls; recarregar ao salvar o
      `pom.xml`/`build.gradle` (`java/projectConfigurationUpdate`); o estado da importação na barra.
- [x] 3.2 Importar IntelliJ (`.idea/`, `.iml`, `libraries/*.xml`, `misc.xml`) para as opções de projeto
      não gerenciado; decidir com o corpus se os vários módulos pedem a reserva do design (decisão 3);
      testes do leitor de `.iml`.
- [x] 3.3 Explorador Java: pacotes, Bibliotecas (do `java.project.getClasspaths`), JDK; abrir a classe de
      um `.jar`.

## 4. Criar
- [x] 4.1 Janela Novo Projeto (própria): Java simples (Eclipse), Maven, Gradle, Spring Boot.
- [x] 4.2 Java simples e Maven escritos pelo gcode; testes do formato (`.project`, `.classpath`,
      `pom.xml`).
- [x] 4.3 Gradle (`gradle init` ou a distribuição baixada).
- [x] 4.4 Spring Initializr: `GET /metadata/client` (versões, linguagens, dependências com busca),
      `GET /starter.zip`, extrair e abrir; sem rede, uma mensagem clara.
- [x] 4.5 Novo arquivo Java (classe, interface, enum, record, anotação, pacote, `package-info`,
      `module-info`, teste JUnit da classe aberta), com o pacote pela pasta de código.

## 5. Escrever
- [x] 5.1 Organizar imports (com a escolha quando há dois candidatos) e importar ao completar.
- [x] 5.2 Janela Gerar (campos e métodos, com marcar todos): getters/setters, construtores, `toString`,
      `equals`/`hashCode`, sobrescrever/implementar, delegados.
- [x] 5.3 Refatorar: extrair (variável, constante, campo, método), inline, mover (com a escolha do
      pacote), mudar a assinatura, renomear com o arquivo.
- [x] 5.4 Hierarquia de tipos e de chamadas (mudança 3) com os pedidos próprios do jdtls; Javadoc no
      hover.

## 6. Rodar e testar
- [x] 6.1 Code lens "Rodar | Testar"; rodar com o classpath do jdtls num terminal do painel; links das
      pilhas.
- [x] 6.2 Configurações de execução (argumentos, variáveis, JDK, perfil do Spring) em
      `.glove/code/run.json` e lidas do `.vscode/launch.json` (só os campos de rodar); janela própria.
- [x] 6.3 Explorador de Testes: o JUnit Console Standalone, o relatório XML, a árvore, rodar de novo os
      que falharam, ir para a linha do erro.
- [x] 6.4 Painel Maven/Gradle: fases do Maven, `gradlew tasks --all`, rodar no terminal do painel.

## 7. Spring Boot
- [x] 7.1 Completar, hover e validar o `application.properties`/`.yml` pelos metadados dos `.jar`; os
      perfis (`application-<perfil>.properties`).
- [x] 7.2 Painel Spring: aplicações (rodar, parar, a porta lida da saída, "Abrir no navegador"),
      endpoints e beans.
- [ ] 7.3 Spring Tools LS como extra opcional (instalar e ligar). — dispensado nesta change: o
      completar das propriedades do Spring, os endpoints e os beans já vêm do próprio Glove Code.

## 8. Fim
- [x] 8.1 Todos os critérios do proposal com o corpus, anotando os números aqui; Ajuda "Java no Glove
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

## Feito em 0.15.216
- 2.1: os JDKs também do SDKMAN! (`~/.sdkman/candidates/java`), do IntelliJ (`~/.jdks`), de `/opt`,
  `/usr/local` e do `JAVA_HOME`.
- 2.4: "Fonte não encontrada: este é o código descompilado" na barra quando a classe vem do decompilador.
- 3.1: o cliente manda `workspace/didChangeWatchedFiles` (o salvar e o que muda no disco); com o
  `updateBuildConfiguration: automatic` o jdtls importa de novo ao salvar o `pom.xml`/`build.gradle`
  (medido: a dependência nova aparece nas Dependências sem reabrir).
- 3.3, em parte: as Dependências (do `java.project.getClasspaths`, escopo test) no painel JAVA, com o
  artefato, a versão e o grupo tirados do caminho do cache do Maven e do Gradle.
- 4.3: o `gradlew` (o `gradle wrapper` de um Gradle do computador, senão os três arquivos de um projeto
  Gradle do Initializr), mantendo o `gradle-wrapper.properties`.
- 4.5: `package-info.java` e `module-info.java` na Nova Classe Java.
- 5.4: hierarquia de chamadas (Ctrl+Alt+H, Shift+Alt+H: `textDocument/prepareCallHierarchy`,
  `incomingCalls`/`outgoingCalls`) e de tipos (Ctrl+Alt+U — o F4 do Eclipse é do Glove: `prepareTypeHierarchy`,
  `subtypes`/`supertypes`) como árvore no painel JAVA, aberta sob demanda; um tipo de biblioteca abre
  descompilado.
- 6.2: Configurações de Execução (janela própria): argumentos, VM, variáveis, perfis do Spring, JDK, em
  `.glove/code/run.json`; sem ele, as `java`/`launch` do `.vscode/launch.json`. Com o jdtls viram o
  arquivo de argumentos do `java`; sem ele, as opções do `spring-boot:run` e do `bootRun`.
- 6.3: Explorador de Testes no painel JAVA: as classes e os métodos lidos das fontes (sem servidor), os
  resultados dos relatórios JUnit XML (`target/surefire-reports`, `build/test-results/test`, módulos
  incluídos; uma rodada parcial junta com os resultados que já havia), Rodar Todos, Repetir as Falhas
  (`-Dtest=A#m1+m2,B` / `--tests A.m`), o ▶ de cada um, a falha abre a linha da pilha; a margem vermelha.
  O JUnit Console Standalone não foi preciso: os relatórios do Maven e do Gradle bastam.
- 6.4: Painel Maven/Gradle: as fases e tarefas mais usadas e, no Gradle, `tasks --all`.
- 7.1: servidor de propriedades do Spring embutido no próprio gcode (`GLOVE_CODE_SERVER=spring-properties`,
  o mesmo executável): lê `META-INF/spring-configuration-metadata.json` (e o `additional-…`) dos jars do
  Spring Boot da versão do projeto nos caches do Maven/Gradle (a pasta do usuário do `/etc/passwd` também:
  é onde o Java põe o `~/.m2`) e do classpath do jdtls; completar das chaves (com o filtro pela palavra,
  o YAML aninhado) e dos valores (dicas, true/false; abrem logo depois da chave), hover, aviso de chave
  desconhecida (com o `relaxed binding`, os mapas e as listas) e de obsoleta com a substituta. Vale para
  `application*.properties`, `application*.yml` e `bootstrap*`.
- 7.2: Painel Spring: a aplicação (rodando ou parada pelo `tcgetpgrp` do terminal, a porta lida da saída
  "started on port"), Executar, Parar (Ctrl+C), Reiniciar, Abrir no Navegador; endpoints (`@RequestMapping`
  da classe + `@Get/Post/Put/Delete/PatchMapping`) e beans (estereótipos, `@Bean`, repositórios do Spring Data),
  lidos das fontes.
- 7.3: dispensado por ora: o servidor embutido cobre as propriedades sem o Spring Tools (~100 MB).

## Feito em 0.15.217
- 5.3: renomear uma classe (F2) renomeia o arquivo depois das edições, a aba e a árvore acompanham
  (`WorkspaceEdit` com `renames`); Mover… (`moveRefactoringSupport`: `java/getMoveDestinations`,
  `java/move`) numa janela com os pacotes por pasta de código, e um pacote novo escrito na hora;
  Mudar a Assinatura (`java/getChangeSignatureInfo` e `java/getRefactorEdit` `changeSignature`) numa
  janela com nome, visibilidade, retorno, parâmetros (↑ ↓ −, o valor das chamadas para os novos),
  exceções e "manter o antigo"; inline e as outras do `java.action.applyRefactoringCommand` pelo
  `java/getRefactorEdit`; o `java.action.rename` depois delas; o Renomear abre também depois de
  Introduzir Parâmetro; o "Internal error." do jdtls vira a causa (e o índice ainda sendo feito).
- 5.2: Métodos Delegados na janela Gerar (`generateDelegateMethodsPromptSupport`).
- 3.2: o projeto só IntelliJ (`.idea/modules.xml`, `*.iml`, `.idea/libraries/*.xml`, `misc.xml`) vira
  `java.project.sourcePaths`, `referencedLibraries` e `outputPath` (`core/intellij.rs`); de novo quando
  um `.iml` muda; o painel Java e o Executar valem para ele.
- 3.3: DEPENDÊNCIAS com o JDK, e cada biblioteca abre nos pacotes e nas classes (lidos do `.jar` ou da
  pasta); a classe abre pelo `workspace/symbol` (o `jdt://`), só para leitura. O painel desenha
  enquanto o servidor não está pronto (antes ficava vazio).
- 1.1 e 1.2: `tools/java-corpus.sh` e `crates/code/tests/java_corpus.rs` (com `--ignored`), com os
  projetos de `crates/code/tests/java/` (Eclipse com `lib/`, só IntelliJ com testes do JUnit, Lombok,
  a classe de gerar com o texto esperado).
- Explorador de testes: os testes das classes `@Nested` (`Externa$Interna#metodo`, como o Maven e o
  Gradle os chamam) e `@Testcontainers` não é mais um `@Test`.
- Executar uma classe do código principal num projeto Maven: sem `target/test-classes` (que o jdtls
  dá até no escopo `runtime`) e com as dependências de execução pelo próprio Maven
  (`dependency:build-classpath -DincludeScope=runtime`, guardado até o `pom.xml` mudar), que o jdtls
  não dá (o H2 e os drivers).

## Números (corpus, 2026-12-24, Xeon, JDK 21, jdtls 1.64.0)
| Projeto | Pronto em | Arquivos | No classpath | Erros de classpath |
|---|---|---|---|---|
| Eclipse com `lib/` | 3,6 s | 1 | 2 | 0 |
| Só IntelliJ | 3,5 s | 2 | 5 | 0 |
| Lombok | 3,6 s | 2 | 2 | 0 |
| Gerar | 3,6 s | 1 | 1 | 0 |
| spring-petclinic (Maven) | 20,4 s (55 s no primeiro import) | 50 | 160 | 0 |
| gs-rest-service | 11,4 s | 4 | 74 | 0 |

- Completar no petclinic (`owner.`): a primeira lista em 334 ms; 20 vezes: mediana 30 ms, p95 252 ms
  (critério: p95 ≤ 300 ms).
- Gerar getters/setters, construtor, `toString`, `hashCode`/`equals` igual ao texto esperado e compila;
  renomear a classe renomeia o arquivo.
- Ir para a definição de `SpringApplication` abre o código da biblioteca.
- Explorador de testes no petclinic: 84 rodados, 80 passaram, 4 pulados, igual ao `./mvnw test`.
- O petclinic roda pelo ▶ na margem: no ar em 5 s, `GET /` e `GET /owners` → 200.
- Ajuda "Java no Glove Code" (pt e en) e as traduções em dia.
