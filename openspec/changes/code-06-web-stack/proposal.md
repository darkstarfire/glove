## Why

A pilha do usuário é Java no back-end com um front-end web: Next/React, Angular, Svelte ou Vue, com CSS ou
Tailwind. Para trocar o VS Code, o gcode tem de:
- criar esses projetos;
- rodar os servidores de desenvolvimento;
- conhecer o `package.json`;
- formatar com o Prettier e apontar os erros do ESLint;
- completar o CSS, o Tailwind e os componentes de cada framework;
- e ligar o front-end ao Spring Boot num projeto só.

## What Changes

1. **Novo Projeto ▸ Web**, pelos criadores oficiais:
   - Next.js (`create-next-app`);
   - React, Vue, Svelte, Preact, Solid e Lit pelo Vite (`create vite`);
   - Angular (`ng new`), SvelteKit (`sv create`) e Nuxt;
   - as opções de cada um (TypeScript, Tailwind, ESLint, roteador…) numa janela própria, rodando o
     criador no terminal do painel;
   - escolha do gerenciador (npm, pnpm, yarn, bun) pelo que estiver instalado.
2. **Novo Projeto ▸ Full stack:** Spring Boot (Initializr, mudança 4) + um front-end, numa pasta com
   `backend/` e `frontend/`. Já vem configurado:
   - o proxy do servidor de desenvolvimento para a API (`/api` → `localhost:8080`);
   - o CORS do Spring para o servidor de desenvolvimento;
   - uma configuração "Rodar tudo", que liga os dois.
3. **Scripts e servidores:**
   - o painel Scripts com os `scripts` do `package.json` (e dos pacotes de um monorepo), que rodam no
     terminal do painel;
   - a porta lida da saída, com "Abrir no navegador";
   - os links `arquivo:linha:coluna` dos erros clicáveis;
   - "Rodar tudo" para back + front.
4. **Linguagens da web** (os servidores da mudança 3), ligados sozinhos pelo projeto:
   - TypeScript/JavaScript (vtsls), HTML, CSS/SCSS/Less, JSON com os esquemas
     (`package.json`, `tsconfig.json`);
   - ESLint (diagnósticos e "corrigir tudo" ao salvar), Tailwind (completar das classes, cores,
     ordenar), Emmet;
   - Angular, Svelte e Vue (Volar), cada um quando o projeto o usa;
   - Prettier como formatador, quando o projeto tem configuração dele ou o `prettier` nas
     dependências; senão, o formatador do servidor.
5. **Detalhes que o VS Code tem:**
   - cores no CSS com a amostra e o seletor de cor;
   - atualizar os imports ao mover e renomear arquivos (`workspace/willRenameFiles`);
   - os caminhos do `tsconfig` (`@/…`);
   - `.env` com cores;
   - pré-visualização de Markdown e de SVG e imagens no editor.

## Fora do escopo

- Depurar no navegador e no Node.
- Pré-visualização da página dentro do editor: o navegador do Glove abre ao lado.
- Ferramentas de banco de dados. Ficam para depois, numa mudança própria.

## Pronto quando

- **Corpus web**: um projeto de cada criador (Next, Vite React, Vite Vue, Vite Svelte, Angular),
  gerado pelo próprio Novo Projeto na sessão oculta e com `npm run build` passando. Em cada um, o
  teste confere:
  - completar de TypeScript em um componente;
  - um erro do ESLint aparece e some com "corrigir";
  - completar de uma classe do Tailwind;
  - formatar com o Prettier dá o mesmo texto do `npx prettier --write`;
  - o script `dev` mostra a porta, e "Abrir no navegador" a abre.
- **Full stack**: o projeto Spring + Next criado, com "Rodar tudo" ligado, responde em
  `/api/…` pelo servidor do Next (pelo proxy).
- Renomear um componente atualiza os imports dos outros arquivos, e `npm run build` continua passando.
- Leveza: com vtsls, ESLint e Tailwind ligados juntos, digitar mantém o preparo do quadro ≤ 8 ms
  (p99).

## Impact

- `crates/code/src/core/web/`: os criadores, os scripts, o full stack, o Prettier e os servidores por
  projeto.
- A janela Novo Projeto (mudança 4) ganha as páginas Web e Full stack.
- Ajuda "Web no Glove Code" (pt e en). Traduções.
