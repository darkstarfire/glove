# Tarefas

## 1. Medição antes do código

- [x] 1.1 Teste de ordem: função pura que recebe a pilha (comuns e notas) e a janela subida, e devolve a pilha final (notas sempre abaixo das comuns)
- [x] 1.2 Teste do arquivo `places` e do `.meta` (gravar, ler, linha estragada ignorada)
- [x] 1.3 Teste de ida e volta do RTF da nota com negrito, itálico, sublinhado, tachado, tamanho, cor e lista
- [x] 1.4 Teste da migração `.txt` → `.rtf` (texto byte a byte, `.txt` só sai depois do `.rtf` gravado)
- [x] 1.5 Teste da moldura: 0 pixels pintados na CPU, nas escalas 1, 1,25 e 2
- [x] 1.6 Roteiro da sessão oculta: criar nota, arrastar, reiniciar o Glove e comparar a posição; medir o preparo ao digitar (roteiro no modo de teste; a partida restaura as notas também nele)

## 2. Compositor

- [x] 2.1 `canonical_app_id` junta `glove.Notes.<n>` em `glove.Notes`; `note_id(w)`
- [x] 2.2 `sink_notes` (antes de cada quadro, depois do foco e ao colocar uma nota): notas sempre abaixo das janelas comuns; cantos e sombra pelo compositor
- [x] 2.3 Exposé e mesas virtuais pulam as notas (no modo Mesa elas ficam à vista); o Dock sempre pede ao app para trazer todas
- [x] 2.4 Gravar o lugar ao soltar o arrasto; reabrir no lugar (monitor ausente → principal, dentro da área)
- [x] 2.5 Início da sessão: `glove-notes restore` quando há nota visível

## 3. Texto rico no glove-edit

- [x] 3.1 `DocView`: fundo (`paper`), margens e rolagem sem barra no modo ajustado
- [x] 3.2 Módulo `note_area`: área, RTF, texto simples, formatação e edição

## 4. App Lembretes

- [x] 4.1 `app_id` por nota, `.meta` (visível, tamanho, recolhido), comandos `restore` / sem argumento / `new`
- [x] 4.2 Texto rico com a `note_area`, gravação em `.rtf`, migração do `.txt`, importar e exportar `.rtf`/`.txt`
- [x] 4.3 Menu Formatar e atalhos (Ctrl+B/I/U, maior, menor, cor, lista)
- [x] 4.4 Moldura nova: papel com degradê, cantos, cabeçalho com botões no passar do mouse, bolinhas de cor, recolher com a primeira linha
- [x] 4.5 Apagar com confirmação; traduções em `locales/en.po`

## 5. Verificação e publicação

- [x] 5.1 Testes do glove, glove-notes, glove-edit e glove-i18n passando
- [x] 5.2 Sessão oculta: nota volta no mesmo ponto (0 px), só as visíveis reabrem, a janela comum fica por cima da nota ativada — conferido nos temas light, graphite, modern e modern-dark: 830,478 → 830,478 (e 830,482 → 830,482); a nota 2, tirada da mesa, não voltou
- [x] 5.3 Preparo médio ao digitar abaixo de 2 ms — 0,16 a 0,21 ms (máx. 0,31 ms), desenho 0,52 a 0,63 ms
- [x] 5.4 Capturas nos 4 temas
- [x] 5.5 Publicar o Glove OS (e o glove-ui antes, se mudar), acompanhar a CI, arquivar a change
