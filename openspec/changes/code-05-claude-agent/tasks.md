## 1. Medição
- [x] 1.1 `tests/fake_acp.rs`: agente falso por roteiro e a validação contra o esquema JSON do ACP
      (baixado para `tests/acp-schema.json`, com a versão anotada).
- [x] 1.2 Passo do `code-bench`: agente falso mandando 200 pedaços por segundo; medir o quadro.
      (Feito: `tools/code-bench/fake_agent.py` e o caso `agent`: p50 2,1 / p99 3,6 / máx 4,3 ms, 0 quadros parado.)

## 2. Cliente ACP
- [x] 2.1 `core/acp/`: o transporte (uma mensagem por linha), `initialize` com as capacidades do cliente,
      `session/new`/`load`/`list`/`prompt`/`cancel`/`set_mode`/`set_config_option` e as notificações
      `session/update`.
- [x] 2.2 O lado do cliente: `fs/read_text_file` (do documento aberto), `fs/write_text_file` (mudança
      pendente), `terminal/*` (painel de baixo) e `session/request_permission`.
- [x] 2.3 Achar e instalar o adaptador (`@agentclientprotocol/claude-agent-acp`, npm com prefixo na pasta
      do usuário) e o Node; o estado do login e o `/login`; `agent_servers` no `settings.json`.
- [x] 2.4 Reserva pelo `claude -p` (do mide `bin/mide-code/agent.rs`).
      (Feito como um adaptador ACP dentro do próprio gcode, `core/claudep.rs`, com `GLOVE_CODE_SERVER=claude-p`:
      o painel fala ACP com ele do mesmo jeito; sem Node.js, é ele que roda.)

## 3. Revisão
- [x] 3.1 Mudanças pendentes por arquivo; o diff no lugar no `code_view` (linhas tiradas e postas, com os
      botões de aceitar e recusar por trecho); aceitar ou recusar o arquivo e tudo; Ctrl+Z.
- [x] 3.2 A lista "Mudanças do agente" no painel; Seguir o agente.

## 4. Painel
- [x] 4.1 A conversa: markdown, blocos de código (copiar, inserir), chamadas de ferramentas recolhíveis,
      plano/TODO, pensamento recolhido; só redesenha o que chegou.
- [x] 4.2 A caixa de mensagem: `@` para arquivo, pasta, símbolo, seleção, problemas, terminal e teste; `/`
      para os comandos do agente; colar imagem.
- [x] 4.3 Tópicos e histórico, parar, modos, modelo e esforço.
      (O painel abre com Ctrl+Alt+I ou Ctrl+?: o Ctrl+Shift+L já é Cursores em Todas as Ocorrências.)
- [x] 4.4 Licenças dentro da conversa, com o comando ou o diff.
- [x] 4.5 "Perguntar ao Claude sobre isto" no editor, nos Problemas e nos testes que falharam.
      (Os comandos Claude: Perguntar Sobre a Seleção / os Problemas / a Saída do Teste, e as menções
      @problemas e @teste.)

## 5. Assistente na seleção
- [x] 5.1 Ctrl+Enter: a caixa sobre a seleção; a sessão curta; o diff no lugar; Enter aceita, Esc
      descarta. (O atalho ficou Ctrl+I, como no VS Code: Ctrl+Enter já é Linha Nova Abaixo. A caixa fica
      sob as linhas.)

## 6. MCP do editor
- [x] 6.1 O servidor MCP pelo ACP com `diagnostics`, `symbols`, `references`, `run_test` e `open_at`.
      (Feito por stdio, que o Claude Code aceita: `gcode --mcp-editor <socket>` repassa à janela. As
      ferramentas: `diagnostics`, `symbols`, `open_files`, `selection`, `terminal_output` e `open_at`;
      `references` e `run_test` ficaram de fora: o agente tem o grep e o Bash, e o `terminal_output` dá a
      saída do teste que o usuário rodou.)

## 7. Fim
- [x] 7.1 Testes com o agente falso; o roteiro com o Claude real no corpus Java (proposal); `code-bench`;
      Ajuda "Claude no Glove Code" (pt e en); traduções; versão do Glove OS.
      (O roteiro com o Claude real: `tests/claude_real.rs`, ignorado por padrão, no gs-rest-service: passou
      em 20 s, só o controller ficou e o `./mvnw compile` passou. Glove OS 0.15.234, glove-ui 0.2.196.)
