## 1. Medição
- [ ] 1.1 Teste de integração (pulado sem Node): gera o corpus web pelo próprio Novo Projeto numa pasta de
      cache, roda `npm run build` e confere os critérios do proposal; passo do `code-bench` com vtsls,
      ESLint e Tailwind ligados.

## 2. Criar
- [ ] 2.1 Página Web do Novo Projeto: os criadores (Next, Vite com os modelos, Angular, SvelteKit,
      Nuxt), as opções de cada um e o gerenciador de pacotes; roda no terminal do painel e abre o
      projeto no fim.
- [ ] 2.2 Página Full stack: Initializr + front-end em `backend/` e `frontend/`, o proxy (`next.config`,
      `vite.config`, `proxy.conf.json` do Angular), o CORS do Spring (perfil `dev`) e o "Rodar tudo".

## 3. Rodar
- [ ] 3.1 Painel Scripts (`package.json` e monorepos: workspaces do npm, pnpm e yarn), rodar no
      terminal, a porta pela saída e "Abrir no navegador".
- [ ] 3.2 Links dos erros de compilação (`arquivo:linha:coluna`) clicáveis no terminal.
- [ ] 3.3 Configurações compostas ("Rodar tudo") em `.glove/code/run.json` (mudança 4, tarefa 6.2).

## 4. Linguagens
- [ ] 4.1 Ligar os servidores pelo projeto (`package.json`, `angular.json`, `svelte.config.*`,
      `vite.config.*`, `tailwind.config.*` ou o `@import "tailwindcss"` do Tailwind 4).
- [ ] 4.2 ESLint: diagnósticos, code actions e "corrigir tudo" ao salvar.
- [ ] 4.3 Prettier: achar o do projeto (`node_modules/.bin/prettier`) e formatar pelo processo dele,
      mantido aberto; a reserva é o formatador do servidor.
- [ ] 4.4 Esquemas JSON (`package.json`, `tsconfig.json`, `.eslintrc`) no servidor de JSON.
- [ ] 4.5 `workspace/willRenameFiles` ao mover e renomear na árvore.

## 5. Detalhes
- [ ] 5.1 Cores do CSS (`textDocument/documentColor`) com amostra e o seletor de cor do Glove.
- [ ] 5.2 `.env` com cores; pré-visualização de Markdown, SVG e imagens.

## 6. Fim
- [ ] 6.1 Os critérios do proposal com o corpus; Ajuda "Web no Glove Code" (pt e en); traduções;
      versão do Glove OS.
