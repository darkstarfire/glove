## Why

O usuário programa em Java, com Spring Boot, e quer trocar o Eclipse e o IntelliJ pelo gcode. Ser uma IDE
de Java é mais do que completar: é abrir qualquer projeto (Eclipse, Maven, Gradle, IntelliJ), criar projetos
como o Eclipse cria, gerar código, refatorar, rodar e testar, e entender o Spring Boot. O depurador fica de
fora por pedido do usuário. A base é o Eclipse JDT Language Server (jdtls), o motor do Eclipse, que o
VS Code também usa. O gcode fala com ele pelo LSP e pelas extensões próprias dele.

## What Changes

1. **JDK e jdtls sem complicação.**
   - Achar os JDKs instalados (`/usr/lib/jvm`, SDKMAN, `~/.jdks`, `JAVA_HOME`).
   - Oferecer baixar um JDK (Temurin) e o jdtls para a pasta do usuário, sem sudo.
   - Escolher o JDK de cada projeto. O jdtls roda com o mais novo (precisa do 21 ou mais), e o
     projeto compila com o que pede.
   - Uma pasta de trabalho do jdtls por projeto, a memória ajustável e o Lombok ligado sozinho
     quando o projeto o usa.
2. **Abrir qualquer projeto Java.**
   - Eclipse (`.project`/`.classpath`), Maven e Gradle, pelo próprio jdtls.
   - **IntelliJ sem Maven nem Gradle**: ler o `.idea/` e os `.iml` (pastas de código e de teste,
     bibliotecas, módulos, o JDK) e passar isso ao jdtls, sem escrever nada no projeto.
   - Projetos com vários módulos, recarregar ao mudar o `pom.xml` ou o `build.gradle`, e baixar as
     fontes das dependências.
3. **Explorador Java:** os pacotes, as Bibliotecas (dependências e JDK) e os arquivos da
   dependência abertos só para leitura (o código-fonte, ou o descompilado quando não há fonte).
4. **Criar projetos e arquivos (Novo Projeto, em janela própria, como no Eclipse):**
   - Java simples no formato do Eclipse (`src/`, `bin/`, `.project`, `.classpath`), que abre no
     Eclipse sem mudança;
   - Maven e Gradle;
   - **Spring Boot pelo Spring Initializr**: versão, Java, Maven ou Gradle, grupo, artefato, pacote e
     as dependências com busca;
   - Novo: classe, interface, enum, record, anotação, pacote, `module-info` e teste JUnit de uma
     classe, com o pacote certo pela pasta.
5. **Escrever Java como numa IDE:**
   - organizar imports (Shift+Alt+O) e importar ao completar;
   - gerar getters e setters, construtores, `toString`, `equals`/`hashCode`, sobrescrever e
     implementar métodos, e métodos delegados, com a janela de escolha dos campos e métodos, como
     no Eclipse;
   - refatorar: renomear (inclusive o arquivo), extrair variável, constante, campo e método, inline,
     mover e mudar a assinatura;
   - as correções rápidas do jdtls (Ctrl+.), a hierarquia de tipos e de chamadas, e o Javadoc no
     hover.
6. **Rodar e testar:**
   - "Rodar | Testar" (code lens) sobre o `main`, as classes `@SpringBootApplication` e os testes;
   - a saída no painel de baixo, com os links `Arquivo.java:42` clicáveis;
   - configurações de execução (argumentos, variáveis, perfil do Spring), lidas também do
     `.vscode/launch.json`;
   - o Explorador de Testes (JUnit 4 e 5): rodar tudo, a classe, o método ou os que falharam,
     com o resultado e o erro na linha;
   - o painel Maven/Gradle com as fases e as tarefas, pelo `mvnw`/`gradlew` do projeto.
7. **Spring Boot:**
   - completar e documentação no `application.properties` e no `application.yml`, a partir dos
     metadados das dependências (`spring-configuration-metadata.json`);
   - o painel Spring com as aplicações (rodar, parar, a porta, abrir no navegador), os endpoints
     (`@GetMapping`…) e os beans;
   - o Spring Tools Language Server como extra opcional, para mais recursos.

## Fora do escopo

- O depurador e a troca de código a quente.
- Profiler e editor gráfico de interfaces (Swing/JavaFX).
- O servidor de aplicação (Tomcat/WildFly externos). O Spring Boot traz o dele.
- Kotlin e Scala: funcionam pela extensão do Zed, se houver, mas sem recursos próprios.

## Pronto quando

Os critérios são medidos no **corpus Java** (tarefa 1.1, listado no resources.md):
- spring-petclinic (Maven e Gradle);
- gs-rest-service (Maven e Gradle);
- um projeto Eclipse escrito à mão, com um `.jar` em `lib/`;
- um projeto criado pelo próprio Novo Projeto;
- um projeto só IntelliJ (`.iml`), com biblioteca e pasta de testes;
- um projeto com Lombok.

| Critério | Meta |
|----------|------|
| Importar cada projeto | 0 erros de classpath ("cannot be resolved", "not on the classpath") |
| Completar, depois do jdtls pronto, no petclinic | ≤ 300 ms (p95), da tecla à lista |
| Testes do petclinic pelo Explorador | o mesmo número de testes e o mesmo resultado do `./mvnw test` |
| Rodar o petclinic pelo code lens | `GET http://localhost:8080` devolve 200 |
| Gerar getters/setters, construtor, `toString`, `equals`/`hashCode` na classe-teste | compila, e o texto bate com o esperado |
| Renomear uma classe | o arquivo é renomeado, todas as referências mudam, e o projeto compila |
| Ir para a definição de uma classe do Spring | abre o código-fonte (ou o descompilado), só para leitura |
| `application.properties` | completar `server.port` mostra o tipo e a documentação |
| Projeto Java simples criado | o `.project`/`.classpath` segue o formato do Eclipse, o jdtls importa sem erro e o `javac` compila |
| Projeto Spring Boot criado pelo Initializr | `./mvnw -q package` passa |

Tempo até o jdtls ficar pronto: registrado e comparado com o VS Code + Java no mesmo projeto, como
referência, sem meta dura, porque depende do jdtls.

## Impact

- `crates/code/src/core/java/`: JDK, jdtls, importar IntelliJ, Novo Projeto, rodar, testes,
  Maven/Gradle e Spring.
- O cliente LSP (mudança 3): as capacidades estendidas do jdtls e os pedidos próprios dele.
- Janelas próprias: Novo Projeto, Novo Arquivo Java, Gerar (campos e métodos), Configurações de
  Execução.
- Ajuda: uma página "Java no Glove Code" (pt e en). Traduções.
