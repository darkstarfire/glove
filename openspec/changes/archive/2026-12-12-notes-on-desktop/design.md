# Design: Lembretes na mesa

## Context

`crates/notes` abre uma janela comum por nota, com `app_id` `glove.Notes`. Cada nota tem um texto simples (`<n>.txt`) e uma cor (`<n>.color`). O compositor não distingue uma nota de outra janela:
- coloca a nota no centro, em cascata (`shell.rs`, `new_window_loc`);
- a sobe ao ativá-la (`space.raise_element`, em 11 lugares).

O Glove Writer já tem o que o texto rico precisa: documento (`rich.rs`), RTF (`rtf.rs`) e área de edição (`view.rs`). A área tem modo ajustado à janela e camadas de ladrilhos pela GPU.

## Goals / Non-Goals

Goals: os requisitos da spec `notes`.

Non-Goals:
- um protocolo Wayland novo;
- um serviço separado para as notas;
- imagens nas notas;
- sincronizar notas entre computadores.

## Decisions

### 1. Como o compositor reconhece cada nota
Cada janela de nota usa o `app_id` `glove.Notes.<n>`.

`canonical_app_id` devolve `glove.Notes` para todos eles. Assim o Dock, os Itens Recentes, os menus e o nome do app continuam iguais. Uma função `note_id(w)` lê o `app_id` cru e devolve `<n>`.

Por que assim:
- o `app_id` é por janela e já chega ao compositor;
- não precisa de protocolo novo nem de mensagem no socket de menus.

Alternativa descartada: mandar a posição pelo socket de menus. Ele fala por processo, não por janela, e não sabe qual janela é qual nota.

### 2. Camada da mesa
A ordem é uma regra conferida, não um cuidado em cada chamada. `sink_notes` olha a pilha de janelas e, se houver uma nota acima de uma janela comum, sobe as janelas comuns de novo, sem ativar e na mesma ordem. As notas ficam embaixo, na ordem delas.

Ela roda em três momentos:
- antes de cada quadro;
- logo depois de uma janela receber o foco;
- ao colocar uma nota na tela.

Assim, qualquer caminho que suba uma nota (clique, Dock, troca de apps, nota nova, volta de outra mesa) termina com ela na camada da mesa. A decisão de quem sobe é uma função pura (`sink_order`), que é o que o teste confere.

Alternativa descartada: trocar as 11 chamadas de `raise_element` por uma função única. `map_element` também sobe a janela, e uma chamada nova no futuro furaria a regra.

O foco do teclado não depende da ordem, então uma nota pode ter o foco embaixo de outra janela.

Fora da camada:
- O Exposé não mostra as notas como miniaturas. No modo Mesa elas continuam à vista, no lugar.
- A troca de apps mostra o app Lembretes, não cada nota.
- As mesas virtuais (`mesas.rs`) não guardam nem tiram as notas ao trocar de mesa, e elas não deslizam junto.

Cantos e sombra: o compositor já arredonda os quatro cantos e põe a sombra nas janelas de moldura própria (`pede_moldura`). As notas entram nessa regra, com raio de 8 pt em qualquer tema.

### 3. Lugar
O compositor grava `~/.local/share/glove/notes/places`, com uma linha por nota: `<n> <monitor> <x> <y>`, separados por tabulação (o nome de um monitor pode ter espaços). A posição é relativa ao canto do monitor. A gravação acontece:
- ao soltar o arrasto (`move_grab.rs`);
- quando uma nota nova é colocada pela primeira vez.

`place_new_window` usa o lugar gravado:
- se o monitor sumiu, usa o principal e prende a nota dentro da área útil;
- sem lugar gravado, usa a regra de hoje (centro, em cascata).

A gravação usa um arquivo temporário e depois renomeia.

### 4. Estado da nota e volta com a sessão
Cada nota ganha `<n>.meta` (chave=valor):
- `visible` (está na mesa);
- `width` e `height` (o tamanho da folha aberta);
- `collapsed` (só o cabeçalho aparece).

No início da sessão (`startup.rs`, junto dos Itens de Início), o compositor lê os `*.meta`. Se algum tiver `visible=1`, roda `glove-notes restore`. O app então abre só as notas visíveis e sai se não houver nenhuma.

Os comandos do app:
- **×** e "Tirar da mesa" gravam `visible=0`. Um fechamento que não veio do × (fim da sessão, encerrar o app) não muda `visible`: a nota volta na próxima sessão.
- **Dock e Launchpad** (`glove-notes` sem argumento) marcam todas como visíveis e as abrem.
- **Apagar** pede confirmação e remove os arquivos e o lugar.

### 5. Texto rico
O `glove-edit` passa a expor um módulo pequeno, `note_area`, que esconde o resto do Writer. Ele traz:
- `NoteArea` (Doc + DocView em modo ajustado + FontBook);
- `from_rtf` / `from_plain` / `to_rtf` / `plain_text`;
- `ui(ui, rect, paper) -> mudou`;
- as ações de formatação: negrito, itálico, sublinhado, tachado, maior, menor, cor e lista;
- as ações de edição.

O `DocView` ganha três opções para o modo ajustado:
- `paper`, o fundo, que era branco fixo;
- as margens;
- `bare_scroll`, sem a barra de rolagem do kit: o texto usa a largura toda e uma marca fina mostra a posição quando ele não cabe. O app `glove-notes` depende do `glove-edit`; os dois já vão no mesmo executável `glove-apps`, então o tamanho não muda.

Gravação: `<n>.rtf` (temporário + renomear) a cada mudança. Na primeira leitura, `<n>.txt` vira `<n>.rtf` e o `.txt` é apagado só depois que o `.rtf` está gravado. A nota convertida fica `visible=1`, porque hoje toda nota guardada abre com o app.

### 6. Visual e GPU
A folha é a janela inteira (`use_own_frame`):
- **Papel.** O corpo tem a cor da nota. O cabeçalho, de 22 pt, é o mesmo papel um pouco mais claro no alto.
- **Cantos e sombra.** Vêm do compositor (decisão 2).
- **Botões.** Só aparecem com o mouse sobre a nota: fechar à esquerda, seis bolinhas de cor mais "+" (outra cor), e recolher à direita.
- **Recolhida.** O cabeçalho mostra a primeira linha do texto.
- **Tinta.** As marcas são escuras em papel claro e claras em papel escuro.

O desenho do cabeçalho é uma função pura (`draw_header`), separada dos cliques. Ela só usa o que a GPU grava: retângulos, círculos, letras e faixas em malha (o × são duas faixas). O teste conta os `GCmd::Image`.

## Risks / Trade-offs

- **Nota coberta com foco.** O usuário pode digitar numa nota escondida atrás de uma janela. É o comportamento pedido (as janelas sempre por cima).
- **Monitores trocados.** Uma posição relativa a um monitor que mudou de resolução é presa dentro da área útil.
- **Peso da área do Writer numa nota pequena.** A área diagrama por parágrafo, com cache, e uma nota tem poucos parágrafos. O preparo é medido (meta de 2 ms).

## Quem julga e como se mede

- **Testes automáticos:**
  - ordem das janelas: uma função pura de reordenação, testada com uma lista de janelas comuns e notas;
  - ida e volta do RTF com os sete estilos;
  - migração do `.txt` byte a byte;
  - leitura e gravação do arquivo `places` e do `.meta`;
  - moldura com 0 pixels pintados na CPU.
- **Sessão oculta** (Xvfb + winit + `GLOVE_DEBUG_CTL`):
  - criar, arrastar e reiniciar, comparando a posição pelo arquivo `places` e pela captura;
  - medir o preparo ao digitar com `GLOVE_PROF`;
  - fazer capturas nos 4 temas.
- As fontes estão em `resources.md`.
