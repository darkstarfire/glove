## 1. Medição
- [x] 1.1 Teste de integração (pulado sem Node): gera o corpus web pelo próprio Novo Projeto numa pasta de
      cache, roda `npm run build` e confere os critérios do proposal; passo do `code-bench` com vtsls,
      ESLint e Tailwind ligados.

## 2. Criar
- [x] 2.1 Página Web do Novo Projeto: os criadores (Next, Vite com os modelos, Angular, SvelteKit,
      Nuxt), as opções de cada um e o gerenciador de pacotes; roda no terminal do painel e abre o
      projeto no fim.
- [x] 2.2 Página Full stack: Initializr + front-end em `backend/` e `frontend/`, o proxy (`next.config`,
      `vite.config`, `proxy.conf.json` do Angular), o CORS do Spring (perfil `dev`) e o "Rodar tudo".

## 3. Rodar
- [x] 3.1 Painel Scripts (`package.json` e monorepos: workspaces do npm, pnpm e yarn), rodar no
      terminal, a porta pela saída e "Abrir no navegador".
- [x] 3.2 Links dos erros de compilação (`arquivo:linha:coluna`) clicáveis no terminal.
- [x] 3.3 Configurações compostas ("Rodar tudo") em `.glove/code/run.json` (mudança 4, tarefa 6.2).

## 4. Linguagens
- [x] 4.1 Ligar os servidores pelo projeto (`package.json`, `angular.json`, `svelte.config.*`,
      `vite.config.*`, `tailwind.config.*` ou o `@import "tailwindcss"` do Tailwind 4).
- [x] 4.2 ESLint: diagnósticos, code actions e "corrigir tudo" ao salvar.
- [x] 4.3 Prettier: achar o do projeto (`node_modules/.bin/prettier`) e formatar pelo processo dele,
      mantido aberto; a reserva é o formatador do servidor.
- [x] 4.4 Esquemas JSON (`package.json`, `tsconfig.json`, `.eslintrc`) no servidor de JSON.
- [x] 4.5 `workspace/willRenameFiles` ao mover e renomear na árvore.

## 5. Detalhes
- [x] 5.1 Cores do CSS (`textDocument/documentColor`) com amostra e o seletor de cor do Glove.
- [x] 5.2 `.env` com cores; pré-visualização de Markdown, SVG e imagens.

## 6. Fim
- [x] 6.1 Os critérios do proposal com o corpus; Ajuda "Web no Glove Code" (pt e en); traduções;
      versão do Glove OS.

## Notas da implementação
- Os criadores rodam no terminal do painel com as opções na linha de comando (nada pergunta); um
  arquivo em `$XDG_RUNTIME_DIR` com o código de saída diz quando acabaram, e então vêm os retoques
  (Tailwind no Vite: o plugin e o `@import`) e o projeto abre. O SvelteKit 3 pede o Node.js 22.17: a
  janela avisa quando o da máquina é mais velho (o Debian 13 tem o 20.19), e o corpus pula o caso.
- Full stack: o back-end vem do Initializr (Spring Web e DevTools) numa thread; depois o front-end
  no terminal, sem `git init` próprio. Proxy: `rewrites` no `next.config`, `server.proxy` no
  `vite.config` (Vite e SvelteKit), `proxy.conf.json` + `angular.json` no Angular, `routeRules` no
  Nuxt. CORS só no perfil `dev`. "Rodar tudo" é um `compounds` do `.glove/code/run.json`; o
  `dependsOn` das tarefas do VS Code vira um composto também.
- O Vue 3 (híbrido): o servidor do Vue pede ao tsserver por `tsserver/request` e o Glove Code repassa
  ao `typescript-language-server` (`typescript.tsserverRequest`), com o `@vue/typescript-plugin` nos
  `plugins` da inicialização. Os parâmetros vão embrulhados (`[[id, corpo]]`), como o
  vscode-jsonrpc espera.
- O ESLint 10 não tem mais o `FlatESLint`: o `experimental.useFlatConfig` só vai ligado para o
  ESLint antes do 8.57 (antes, o servidor não acusava nada num projeto Next novo).
- O Prettier roda num `node` que fica aberto (formatar leva milissegundos), com o `resolveConfig` e o
  `.prettierignore` do projeto.
- As cores: amostra na margem, como no IntelliJ (a kit não tem inlays); o painel Cores do Glove e o
  `colorPresentation` no mesmo formato que o arquivo usava.
- O Enter do campo de renomear da árvore ia também para o editor (achado no teste do
  `willRenameFiles`): corrigido.
- `GLOVE_CODE_LSP_TRACE=arquivo` registra as mensagens com os servidores.
