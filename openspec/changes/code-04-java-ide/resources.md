# Fontes (endereços conferidos em 23/12/2026)

## O servidor e o cliente de referência
- Eclipse JDT Language Server (jdtls): https://github.com/eclipse-jdtls/eclipse.jdt.ls
- Rodar o jdtls pela linha de comando (argumentos, `-data`, configuração): https://github.com/eclipse-jdtls/eclipse.jdt.ls/wiki/Running-the-JAVA-LS-server-from-the-command-line
- Downloads do jdtls (milestones): https://download.eclipse.org/jdtls/milestones/
- vscode-java, o cliente do VS Code e a referência das capacidades estendidas, dos comandos e dos
  pedidos próprios (`src/protocol.ts`, `src/sourceAction.ts`, `src/refactorAction.ts`): https://github.com/redhat-developer/vscode-java
- vscode-java-test (como o VS Code acha e roda os testes): https://github.com/microsoft/vscode-java-test
- Gradle (servidor e tarefas no VS Code): https://github.com/microsoft/vscode-gradle

## Java, testes e Spring
- JDK Temurin (API de download): https://adoptium.net/
- JUnit (Console Launcher, relatórios XML): https://github.com/junit-team/junit-framework
- Lombok: https://github.com/projectlombok/lombok
- Spring Initializr (API): https://start.spring.io/metadata/client e a documentação https://docs.spring.io/initializr/docs/current/reference/html/
- Spring Tools (Spring Boot Language Server, extra opcional): https://github.com/spring-projects/spring-tools

## Formatos de projeto
- Eclipse (`.project`, `.classpath`): https://help.eclipse.org/latest/index.jsp (Platform Plug-in
  Developer Guide ▸ Project description file; JDT ▸ classpath)
- IntelliJ (módulos e `.iml`): https://www.jetbrains.com/help/idea/creating-and-managing-modules.html

## Corpus
- spring-petclinic (Maven e Gradle): https://github.com/spring-projects/spring-petclinic
- gs-rest-service (Maven e Gradle, pasta `complete/`): https://github.com/spring-guides/gs-rest-service
