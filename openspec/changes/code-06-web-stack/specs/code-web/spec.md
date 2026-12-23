## ADDED Requirements

### Requirement: Criar projetos web
A janela Novo Projeto SHALL criar projetos Next.js, Vite (React, Vue, Svelte e outros), Angular, SvelteKit e
Nuxt pelos criadores oficiais, com as opções de cada um, e SHALL abri-los em seguida.

#### Scenario: Next com Tailwind
- **WHEN** o usuário escolhe Next.js com TypeScript, Tailwind e ESLint
- **THEN** o criador roda no terminal do painel, o projeto abre no fim, e `npm run build` passa

### Requirement: Full stack com Spring Boot
O Novo Projeto SHALL criar um Spring Boot e um front-end na mesma pasta, já ligados pelo proxy do servidor de
desenvolvimento, com o CORS e uma configuração "Rodar tudo".

#### Scenario: Rodar tudo
- **WHEN** o usuário cria um full stack Spring + Next e escolhe "Rodar tudo"
- **THEN** os dois sobem em abas do painel, e uma chamada a `/api/...` pelo endereço do Next chega ao
  Spring

### Requirement: Scripts do package.json
O editor SHALL listar e rodar os scripts do `package.json` (e dos pacotes de um monorepo), SHALL mostrar a
porta de um servidor de desenvolvimento e SHALL abri-la no navegador.

#### Scenario: npm run dev
- **WHEN** o usuário roda o script `dev`
- **THEN** a saída aparece no painel, a porta aparece no painel Scripts, e "Abrir no navegador" a abre

### Requirement: Linguagens da web
O editor SHALL ligar sozinho, conforme o projeto, os servidores de TypeScript, HTML, CSS, JSON, ESLint,
Tailwind, Angular, Svelte e Vue. Quando o projeto usa o Prettier, SHALL formatar com ele.

#### Scenario: ESLint ao salvar
- **WHEN** o arquivo tem um erro do ESLint que se corrige sozinho e o usuário salva
- **THEN** o erro é corrigido, e o sublinhado some

#### Scenario: Prettier do projeto
- **WHEN** o projeto tem `.prettierrc` e o usuário formata o arquivo
- **THEN** o texto fica igual ao do `npx prettier --write` no mesmo arquivo

### Requirement: Renomear arquivos atualiza os imports
Mover ou renomear um arquivo na árvore SHALL atualizar os imports dos outros arquivos pelo servidor da
linguagem.

#### Scenario: Renomear um componente
- **WHEN** o usuário renomeia `Card.tsx` para `ProductCard.tsx` na árvore
- **THEN** os imports dos outros arquivos mudam, e `npm run build` continua passando

### Requirement: Metas da web
No corpus web, cada critério do proposal SHALL passar. Com vtsls, ESLint e Tailwind ligados juntos, digitar
SHALL manter o preparo do quadro em ≤ 8 ms (p99).

#### Scenario: Corpus web
- **WHEN** roda o teste de integração web com o Node instalado
- **THEN** os cinco projetos do corpus passam em todos os critérios
