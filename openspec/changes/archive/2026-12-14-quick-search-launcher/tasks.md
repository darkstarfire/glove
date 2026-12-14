# Tasks

## 1. Medição e base

- [ ] 1.1 (não feito: a Busca antiga não foi medida antes da troca; as metas foram medidas direto na nova) Medir a Busca de hoje na sessão oculta (`GLOVE_PROF`): tempo dos resultados por tecla com 30.000 arquivos e preparo do quadro; anotar os números no design (referência das metas)
- [x] 1.2 Escrever o corpus da calculadora (≥120 expressões, 30 delas textos que não são contas) como teste que falha até a calculadora existir
- [x] 1.3 Escrever os testes de geometria do encaixe (um e dois monitores, com e sem folga) como testes que falham até `tile` existir

## 2. Etapa 1 — Busca Rápida como lançador

- [x] 2.1 Dividir `search.rs` em `search/` com provedores e `Row`/`Action`; a Busca se comporta como antes (testes atuais passam, captura igual à de antes)
- [x] 2.2 glove-ui: linha com subtítulo, rodapé de ações e lista de ações em `chrome.rs`, com seleção desenhada por cima; teste de pintura e captura nos quatro temas
- [x] 2.3 Enter / Ctrl+Enter / Ctrl+K e telas empilhadas com Esc voltando; teste de unidade da pilha e conferência na sessão oculta
- [x] 2.4 Calculadora e conversões como provedor; o corpus da 1.2 passa inteiro
- [x] 2.5 Ações do sistema com confirmação nas destrutivas e chave nas Preferências ▸ Busca; teste de que as destrutivas nunca rodam sem confirmação
- [x] 2.6 Arquivos: casamento por todas as palavras, tela "Buscar Arquivos" com recentes, filtro e ações, Olhada Rápida; testes de casamento e conferência na sessão oculta
- [x] 2.7 Atalhos web, apelidos, favoritos e comandos próprios, com edição nas Preferências ▸ Busca; testes da troca de `{texto}` e de leitura/gravação
- [ ] 2.8 (parcial: traduções 0 faltando; resultados 3,6 ms de mediana e 5,6 ms no pior caso com 30.000 arquivos; quadro 0,40 ms de mediana, mas 14–31 ms na primeira vez que ícones de apps instalados aparecem; conferido em claro, grafite, moderno e moderno escuro; publicado na 0.15.120) Traduções em `locales/en.po` (0 faltando) e medições: resultados < 8 ms por tecla, quadro < 2 ms, quatro temas conferidos; publicar a versão

## 3. Etapa 2 — Histórico da área de transferência

- [x] 3.1 Tela do histórico no painel com busca e filtro por tipo; teste do filtro e captura nos quatro temas
- [x] 3.2 Ações: colar, copiar, texto puro, fixar (Ctrl+1…0), apagar, apagar tudo; teste de que fixados sobrevivem
- [x] 3.3 Colar em sequência com atalho opcional; teste da ordem A, B, C
- [x] 3.4 Guarda entre sessões com prazo, apps excluídos, senhas fora, arquivo 0600; testes de prazo, de senha e do modo do arquivo
- [x] 3.5 Preferências, traduções e medições (1.000 itens < 8 ms por tecla, quadro < 2 ms); publicar a versão

## 4. Etapa 3 — Arrumar janelas

- [x] 4.1 `tile(area, command, gap, min_size)`; os testes da 1.3 passam
- [x] 4.2 Aplicar na janela em uso com a animação existente, guardar a posição anterior e Restaurar; conferência na sessão oculta com duas janelas
- [x] 4.3 Mover para o próximo/anterior monitor; teste de geometria com dois monitores
- [x] 4.4 Comandos na Busca, ações de atalho novas (config, compositor, Preferências ▸ Atalhos), folga e alternância ½/⅓/⅔ nas Preferências; decidir os atalhos de fábrica sem colisão
- [x] 4.5 Traduções e bateria de desempenho da animação (quadro < 16,7 ms, números relatados); publicar a versão

Nota da etapa 3: não havia animação de tamanho de janela para reaproveitar (o zoom também troca direto); a mudança é direta e a animação ficou como item 38.6 do PLANO. Mover entre monitores foi conferido só nos testes de geometria (a sessão de teste tem um monitor).

## 5. Etapa 4 — Emoji e trechos

- [x] 5.1 Conferir (e, se faltar, implementar) glifos coloridos no glove-paint pela GPU; teste de pintura de um emoji
- [x] 5.2 Script em `tools/` que gera a tabela de emoji com nomes em português e inglês; teste de que "foguete" e "rocket" acham 🚀
- [x] 5.3 glove-ui: grade de células; tela "Emoji e Símbolos" com mais usados, tons de pele, colar e copiar; captura nos quatro temas
- [x] 5.4 Trechos: arquivo em `~/.config/glove/`, marcadores `{data}`, `{hora}`, `{area}` com testes, telas "Buscar Trechos" e "Criar Trecho", edição nas Preferências
- [x] 5.5 Traduções e medições (busca de emoji < 8 ms por tecla, quadro < 2 ms); publicar a versão

## Workflow follow-up

- [x] Registrar cada etapa no `docs/PLANO.md` e arquivar a mudança depois da etapa 4.
