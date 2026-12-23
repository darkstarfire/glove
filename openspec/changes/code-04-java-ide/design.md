## Contexto

O jdtls faz o trabalho pesado: compila, importa Maven, Gradle e Eclipse, completa e refatora. Muitas das
coisas de "IDE" dele, porém, só existem se o cliente pedir e souber responder. É assim que o
vscode-java (o cliente do VS Code) faz, e ele é a referência de como falar com o jdtls (resources.md).

## Decisões

1. **Capacidades estendidas.** No `initializationOptions.extendedClientCapabilities`, o gcode diz
   ao jdtls que sabe:
   - `classFileContentsSupport`;
   - `generateToStringPromptSupport`, `hashCodeEqualsPromptSupport` e
     `generateConstructorsPromptSupport`;
   - `generateDelegateMethodsPromptSupport`, `overrideMethodsPromptSupport` e
     `advancedOrganizeImportsSupport`;
   - `advancedExtractRefactoringSupport`, `moveRefactoringSupport` e `inferSelectionSupport`;
   - `executeClientCommandSupport` e `actionableRuntimeNotificationSupport`.

   Com isso, as code actions do jdtls voltam como comandos do cliente (exemplo:
   `java.action.generateAccessorsPrompt`). O gcode responde a cada um com a janela de escolha e
   depois chama o pedido do jdtls (exemplo: `java/resolveUnimplementedAccessors` → janela →
   `java/generateAccessors`). A lista exata dos comandos e pedidos sai do código do vscode-java
   (`src/commands.ts`, `src/sourceAction.ts`, `src/refactorAction.ts`, `src/protocol.ts`; conferidos). A tarefa 2.3 a copia para
   uma tabela no código.
2. **Código das dependências.** As URIs `jdt://` abrem com o pedido `java/classFileContents`, numa
   aba só para leitura. As fontes das dependências do Maven e do Gradle são baixadas pela opção
   `java.maven.downloadSources`/`java.eclipse.downloadSources`.
3. **IntelliJ sem escrever no projeto.** O importador lê `.idea/modules.xml`, cada `.iml`
   (`content`, `sourceFolder` com `isTestSource`, `orderEntry` de biblioteca e de módulo),
   `.idea/libraries/*.xml` e o JDK do `misc.xml`. Ele traduz isso para as opções de projeto
   "não gerenciado" do jdtls: `java.project.sourcePaths`, `java.project.referencedLibraries`,
   `java.project.outputPath` e o runtime. Se o projeto tem `pom.xml` ou `build.gradle`, esses
   ganham, como no IntelliJ. Risco: um projeto IntelliJ com vários módulos que dependem um do outro
   pode não caber nas opções de projeto não gerenciado. A saída é gerar `.project`/`.classpath` numa
   pasta do gcode e apontar o jdtls para ela; isso é decidido na tarefa 3.2, com o corpus.
4. **Pasta de trabalho do jdtls:** `~/.cache/glove/code/jdtls/<hash do caminho>`. A memória vem de
   `"java.jdt.ls.vmargs"` (padrão `-Xmx1G -XX:+UseParallelGC`). O Lombok entra por `-javaagent`
   quando o classpath tem `lombok`.
5. **Rodar.** O classpath vem do comando `java.project.getClasspaths` do jdtls, e o programa roda
   com `java` do JDK do projeto, num terminal do painel de baixo (o mesmo do terminal integrado).
   Os links `Classe.java:42` e as pilhas de exceção viram links. O Spring Boot roda pela classe
   `@SpringBootApplication`, ou por `mvnw spring-boot:run`/`gradlew bootRun`, como o usuário
   escolher.
6. **Testes.** O JUnit Platform Console Standalone (baixado para a pasta do usuário) roda com
   `--select-method`/`--select-class` e `--reports-dir`. O gcode lê o XML do relatório e mostra a
   árvore. O JUnit 4 roda pelo motor vintage. Os testes são achados pelo code lens e pelos símbolos
   do jdtls.
7. **Spring sem pesar.** O completar do `application.properties`/`.yml` é do próprio gcode. Ele lê
   os `META-INF/spring-configuration-metadata.json` (e o `additional-…`) dos `.jar` do classpath:
   nomes, tipos, valores padrão, documentação e dicas. Os endpoints e os beans saem do tree-sitter
   (anotações) e dos símbolos do jdtls. O Spring Tools LS (resources.md) é um extra opcional: ele
   precisa de uma ponte com o jdtls e pesa mais.
8. **Novo Projeto.**
   - Java simples: os arquivos são escritos pelo gcode, no formato documentado do Eclipse, com o
     contêiner `org.eclipse.jdt.launching.JRE_CONTAINER/…/JavaSE-<versão>`.
   - Maven: o `pom.xml` mínimo é escrito pelo gcode, com o `mvnw` se o Maven estiver instalado.
   - Gradle: `gradle init` quando o Gradle está instalado; senão, o gcode baixa a distribuição para
     a pasta do usuário.
   - Spring Boot: a API do Initializr (`/metadata/client` para as opções e `/starter.zip` para o
     projeto). Nada do usuário é mandado além das opções do projeto.

## Quem julga

- O **corpus Java** (resources.md) e as ferramentas de fora dele: `./mvnw test`/`./gradlew test`
  (o número de testes e o resultado), o `javac` (o projeto criado compila), o `curl` (a aplicação
  responde) e os próprios diagnósticos do jdtls (0 erros de classpath).
- O tempo do completar é medido pelo `code-bench` (tecla → lista na tela), com o jdtls já pronto.
- A referência do tempo até o jdtls ficar pronto é o VS Code + Extension Pack for Java no mesmo
  projeto, medido uma vez pelo usuário.
