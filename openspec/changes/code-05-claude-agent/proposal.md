## Why

O usuário quer usar o Claude no gcode como usa no Zed, mas nativo do editor. O Zed fala com o Claude Code
pelo **Agent Client Protocol (ACP)**, um JSON-RPC por stdin/stdout. O adaptador
`@agentclientprotocol/claude-agent-acp` liga o ACP ao Claude Agent SDK. Com o ACP, o agente pede ao
editor para ler e escrever arquivos e rodar comandos. As mudanças passam pelo editor, que as mostra como
diff para revisar, e cada ferramenta pede licença na própria janela. O mide já conversava com o
`claude -p` pelo `stream-json`. O ACP é mais completo (revisão, seguir o agente, terminais, menções) e
serve a outros agentes também.

## What Changes

1. **Painel do agente** (Ctrl+Shift+L, à direita):
   - a conversa com o Claude Code no projeto aberto, com texto formatado, blocos de código, a lista
     de tarefas (TODO) e as chamadas de ferramentas;
   - vários tópicos com histórico (`session/list`, `session/load`), parar (`session/cancel`), modos
     (`session/set_mode`) e o modelo e o esforço (`session/set_config_option`);
   - os comandos com barra (`/`) do Claude Code.
2. **Menções e contexto:**
   - `@arquivo`, `@pasta`, `@símbolo` (pelo LSP), a seleção, os problemas (diagnósticos) e a saída
     do terminal ou do último teste;
   - imagens coladas;
   - "Perguntar ao Claude sobre isto" no menu de contexto do editor, dos Problemas e dos testes que
     falharam.
3. **O editor faz o trabalho do agente** (o lado do cliente do ACP):
   - `fs/read_text_file` lê do editor, inclusive o texto ainda não salvo;
   - `fs/write_text_file` vira uma mudança pendente no editor, em vez de escrever direto;
   - `terminal/*` roda no painel de baixo, visível.
4. **Revisão das mudanças:**
   - cada arquivo mudado pelo agente mostra o diff no próprio editor;
   - aceitar ou recusar por trecho, por arquivo, ou tudo;
   - "Seguir o agente" abre o arquivo e a linha que ele está mexendo;
   - um Ctrl+Z desfaz o que foi aceito.
5. **Licenças:** `session/request_permission` abre o pedido no painel, com Permitir, Recusar e
   Sempre permitir nesta conversa, e o comando ou o diff visível.
6. **Assistente na seleção** (Ctrl+Enter, como o Inline Assist do Zed): com uma seleção ou na linha
   atual, o usuário escreve o pedido. O Claude responde como diff no lugar, para aceitar ou recusar.
   Roda numa sessão ACP curta só com o arquivo e a seleção.
7. **Conta e instalação:**
   - usa o login do Claude Code (a assinatura, sem chave de API), ou o `/login` pelo painel;
   - o adaptador é instalado na pasta do usuário pelo npm, sem sudo, junto com o Node se faltar
     (Boas-vindas ▸ extras também oferece);
   - outros agentes ACP (Gemini CLI, Codex…) podem ser acrescentados no `settings.json`
     (`agent_servers`, como no Zed).
8. **MCP:** o gcode oferece ao agente um servidor MCP próprio pelo ACP (MCP-over-ACP), com
   ferramentas do editor:
   - os diagnósticos do projeto;
   - os símbolos e as referências pelo LSP;
   - rodar um teste;
   - abrir um arquivo na linha.

## Fora do escopo

- **Previsão de edições enquanto se digita** (o "edit prediction" do Zed): precisa de um modelo próprio,
  rápido, por tecla. Fica para depois, e só como opção.
- Usar a API do Claude direto com chave. O caminho é o Claude Code, pela assinatura.

## Pronto quando

- **Testes do cliente ACP com um agente falso** (`tests/fake_acp.rs`, que segue um roteiro):
  - inicializar;
  - abrir uma sessão;
  - mandar um pedido;
  - receber as atualizações;
  - o pedido de licença;
  - ler e escrever arquivos (a escrita vira mudança pendente, não vai ao disco);
  - o terminal;
  - cancelar.
- **Com o Claude real** (na sessão oculta, quando o usuário estiver logado), no corpus Java da mudança 4:
  - "adicione um endpoint GET /ping que responde pong" gera o diff;
  - aceitar só o trecho do controller e recusar o resto deixa no disco só aquele trecho;
  - o projeto compila.
- Assistente na seleção: pedir "transforme em record" numa classe dá um diff no lugar, e Esc o
  descarta sem mudar nada.
- Leveza: com o agente respondendo em streaming, o preparo do quadro continua ≤ 8 ms (p99), e o
  painel só redesenha o que chegou.

## Impact

- `crates/code/src/core/acp/`: o cliente ACP, as mudanças pendentes e o MCP do editor.
- `code_view`: o diff no lugar, com aceitar e recusar por trecho (também usado pelo Git, mudança 7).
- O painel do agente e o assistente na seleção.
- Ajuda "Claude no Glove Code" (pt e en). Traduções.
