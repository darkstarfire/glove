## 1. Medição
- [ ] 1.1 `tests/fake_acp.rs`: agente falso por roteiro e a validação contra o esquema JSON do ACP
      (baixado para `tests/acp-schema.json`, com a versão anotada).
- [ ] 1.2 Passo do `code-bench`: agente falso mandando 200 pedaços por segundo; medir o quadro.

## 2. Cliente ACP
- [ ] 2.1 `core/acp/`: o transporte (uma mensagem por linha), `initialize` com as capacidades do cliente,
      `session/new`/`load`/`list`/`prompt`/`cancel`/`set_mode`/`set_config_option` e as notificações
      `session/update`.
- [ ] 2.2 O lado do cliente: `fs/read_text_file` (do documento aberto), `fs/write_text_file` (mudança
      pendente), `terminal/*` (painel de baixo) e `session/request_permission`.
- [ ] 2.3 Achar e instalar o adaptador (`@agentclientprotocol/claude-agent-acp`, npm com prefixo na pasta
      do usuário) e o Node; o estado do login e o `/login`; `agent_servers` no `settings.json`.
- [ ] 2.4 Reserva pelo `claude -p` (do mide `bin/mide-code/agent.rs`).

## 3. Revisão
- [ ] 3.1 Mudanças pendentes por arquivo; o diff no lugar no `code_view` (linhas tiradas e postas, com os
      botões de aceitar e recusar por trecho); aceitar ou recusar o arquivo e tudo; Ctrl+Z.
- [ ] 3.2 A lista "Mudanças do agente" no painel; Seguir o agente.

## 4. Painel
- [ ] 4.1 A conversa: markdown, blocos de código (copiar, inserir), chamadas de ferramentas recolhíveis,
      plano/TODO, pensamento recolhido; só redesenha o que chegou.
- [ ] 4.2 A caixa de mensagem: `@` para arquivo, pasta, símbolo, seleção, problemas, terminal e teste; `/`
      para os comandos do agente; colar imagem.
- [ ] 4.3 Tópicos e histórico, parar, modos, modelo e esforço.
- [ ] 4.4 Licenças dentro da conversa, com o comando ou o diff.
- [ ] 4.5 "Perguntar ao Claude sobre isto" no editor, nos Problemas e nos testes que falharam.

## 5. Assistente na seleção
- [ ] 5.1 Ctrl+Enter: a caixa sobre a seleção; a sessão curta; o diff no lugar; Enter aceita, Esc
      descarta.

## 6. MCP do editor
- [ ] 6.1 O servidor MCP pelo ACP com `diagnostics`, `symbols`, `references`, `run_test` e `open_at`.

## 7. Fim
- [ ] 7.1 Testes com o agente falso; o roteiro com o Claude real no corpus Java (proposal); `code-bench`;
      Ajuda "Claude no Glove Code" (pt e en); traduções; versão do Glove OS.
