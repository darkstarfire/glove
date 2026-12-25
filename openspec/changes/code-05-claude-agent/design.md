## Contexto

O ACP (resources.md) é JSON-RPC 2.0 por stdin/stdout, como o LSP sem o cabeçalho `Content-Length`: uma
mensagem por linha. O editor é o cliente e roda o agente como processo filho.

Pedidos do cliente ao agente:
- `initialize`;
- `session/new`, `session/load` e `session/list`;
- `session/prompt`, `session/cancel`;
- `session/set_mode` e `session/set_config_option`.

O agente manda ao cliente:
- notificações `session/update` (pedaços da mensagem, pensamento, chamadas de ferramentas, plano);
- os pedidos `session/request_permission`, `fs/read_text_file` e `fs/write_text_file`;
- os pedidos `terminal/create`, `terminal/output`, `terminal/wait_for_exit`, `terminal/kill` e
  `terminal/release`.

## Decisões

1. **Cliente próprio em Rust** (`core/acp/`), na mesma forma do cliente LSP do mide: uma thread lê as
   mensagens, e uma fila é lida a cada quadro. Não há SDK de Node no editor: o Node só roda o
   adaptador.
2. **A escrita do agente não vai ao disco.** O `fs/write_text_file` responde ok e guarda uma
   **mudança pendente** (o texto novo do arquivo). O editor mostra o diff, e só o que o usuário
   aceita vai ao documento (e ao disco, ao salvar ou com "Aceitar e salvar"). A leitura seguinte do
   agente recebe o texto com as mudanças pendentes, para ele não se perder. Nas capacidades do
   cliente, o gcode diz que faz `fs.readTextFile`, `fs.writeTextFile` e `terminal`.
3. **Terminais do agente** rodam no painel de baixo, numa aba "Claude", com o emulador do glove-term.
   A saída volta ao agente pelo `terminal/output`.
4. **Licenças** aparecem no próprio painel, sem janela: são uma pergunta dentro da conversa, e não um
   diálogo modal. "Sempre permitir" vale para a sessão e é dito ao agente pela opção que ele oferece
   no pedido.
5. **O assistente na seleção** abre uma sessão própria, curta, com um prompt que leva o arquivo, a
   seleção e o pedido, e a instrução de mudar só aquele trecho. O resultado chega pelo mesmo caminho
   das mudanças pendentes e aparece no lugar.
6. **Reserva:** se o adaptador ACP não estiver disponível, o painel usa o caminho do mide
   (`claude -p --output-format stream-json --permission-prompt-tool stdio`, vindo do
   `bin/mide-code/agent.rs`). Esse caminho não tem revisão por trecho: as escritas vão direto, e o
   diff aparece depois, pelo Git.
7. **MCP do editor:** pelo MCP-over-ACP, o gcode oferece as ferramentas `diagnostics`, `symbols`,
   `references`, `run_test` e `open_at`. Elas leem do núcleo, e nada sai da máquina além do que o
   Claude Code já manda.

## Quem julga

- O agente falso (`tests/fake_acp.rs`) segue um roteiro de mensagens conforme o esquema do ACP. O
  teste confere as respostas do cliente contra o esquema JSON publicado (resources.md).
- Com o Claude real, o juiz é o disco e o compilador: o que ficou no arquivo (só os trechos aceitos)
  e o `./mvnw -q compile`.
- O `code-bench` mede o quadro com o streaming de um agente falso que manda 200 pedaços por segundo.

## O que a implementação mostrou

- O adaptador do Claude Code não usa o `fs/write_text_file` do cliente: as ferramentas Edit e Write do
  Claude Code gravam no disco (depois da licença, no modo Manual). A revisão, então, não é de mudanças
  pendentes antes do disco, mas de um registro (`core/agentlog.rs`): o texto de cada arquivo antes do
  agente (lido quando a ferramenta começa, ou o `originalFile` que o adaptador manda em
  `_meta.claudeCode.toolResponse`) contra o texto de agora. Recusar um trecho põe de volta as linhas de
  antes e salva. O `fs/write_text_file` de outros agentes vira uma mudança no editor, não salva.
- Os arquivos que o agente muda pelos comandos (o Bash) entram no registro quando o vigia do disco os vê
  mudar durante o turno (só os abertos: dos outros não há o texto de antes).
- O diff no lugar usa as linhas fantasma do `code_view` (glove-ui 0.2.196) para as linhas tiradas, e o
  fundo verde da linha para as postas.
