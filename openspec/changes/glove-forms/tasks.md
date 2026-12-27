## 1. Medição
- [ ] 1.1 A tela de cadastro de referência, à mão e em `.gform`. A comparação pela auditoria de CPU, o tempo de
      leitura de 100 componentes e o teste da fidelidade (abrir e salvar sem mudar).

## 2. Etapa 1: formato e carregador (glove-ui)
- [x] 2.1 O parser do `.gform`, com a posição de cada nó, os contêineres, os componentes, os ids e os atributos.
- [x] 2.2 O carregador, o estado pelo id, a fila de eventos, a API em Rust, as variáveis do tema e os atributos de
      estilo.
- [ ] 2.3 Verificar as metas (o quadro, a leitura, os temas claro, escuro e Aqua). Ajuda e a versão do kit.
      - Feito no glove-ui 0.2.202 (27/12/2026):
        - a leitura de 100 componentes em menos de 1 ms (teste);
        - o cadastro de exemplo conferido na sessão oculta, no Aqua e no Moderno Escuro, sem estilo;
        - os eventos pelo id;
        - a seção no GUIA/GUIDE.
      - Falta a comparação do quadro com a tela à mão na auditoria de CPU (1.1).

## 3. Etapa 2: gcode e estilos
- [ ] 3.1 O `.gcss`: seletores, estados e a tabela resolvida ao carregar e ao trocar de tema.
- [ ] 3.2 O gcode: os modos Código e Dividido, o autocompletar das tags e dos atributos, os erros, a prévia ao vivo
      e o clique na prévia levando à linha.
      - Feito no Glove Code 1.2.0 (27/12/2026): o modo Dividido, a prévia ao vivo, o erro com a última tela boa e
        o clique no erro levando à linha e à coluna.
      - Falta o autocompletar das tags e dos atributos (pela tabela `TAGS` da glove-ui) e o clique num componente
        da prévia levando à linha dele.
- [ ] 3.3 Verificar a prévia no quadro seguinte. Ajuda e as versões.

## 4. Etapa 3: `gforms run` e backends
- [ ] 4.1 O `gforms run`: o JSON-RPC por stdio e por socket, os eventos, `mudar`, `dados`, `abrir`, `avisar` e a
      ligação de dados.
- [ ] 4.2 As bibliotecas de Python, JavaScript e Go, e o exemplo de cadastro em cada uma.
- [ ] 4.3 Verificar a ida e volta (eco em Python), o backend lento e o mesmo teste da tela com os três backends.

## 0. Repositório
- [x] 0.1 O repositório `glove-forms` (como o glove-code): o binário `gforms`, o `.deb`, o ícone, o
      tipo `.gform` no Finder e o CI. Feito: github.com/fabioaacarneiro/glove-forms, 0.1.0 (27/12/2026), com o
      `.deb` pelo CI, o tipo `application/x-glove-form` e o pacote `glove` dependendo dele. O ícone é o de janela
      até haver um próprio.

## 5. Etapa 4: o desenhador (`gforms`)
> **27/12/2026:** o desenhador passa para a proposta `glove-forms-studio` (o motor de regras, os três modos e o
> desenhador no nível do Android Studio). O que está aqui é a 0.1.
- [ ] 5.1 O desenhador:
      - a paleta;
      - arrastar, redimensionar e as guias;
      - a seleção múltipla, alinhar e distribuir;
      - o desfazer do editor;
      - o inspetor de propriedades e de estilo, e os eventos levando ao backend.
      - Feito no Glove Forms 0.1.0 (27/12/2026):
        - a paleta (clique ou arrasto, com a linha do lugar);
        - mover arrastando;
        - a largura pela alça;
        - o desfazer e refazer;
        - o inspetor das propriedades;
        - Apagar;
        - os modos Desenhar e Testar;
        - recarregar quando o arquivo muda fora.
      - As guias, a seleção múltipla, alinhar e distribuir não cabem no fluxo da glove-ui (a posição vem do
        contêiner): ficam como mover entre contêineres e o `espaco`.
      - Falta o inspetor de estilo (com o `.gcss`) e os eventos levando ao backend (com o `gforms run`).
- [x] 5.2 O botão "Abrir no Glove Forms" no gcode, e o arquivo salvo num lado se atualizando no outro. Feito no
      Glove Code 1.2.1 e no Glove Forms 0.1.0, conferido na sessão oculta.
- [ ] 5.3 Verificar a fidelidade do arquivo e que mudar uma propriedade muda uma linha só. Ajuda e as versões.
      - Conferido: pelos testes de `edit.rs` e pelo `diff` do arquivo depois de mexer no desenhador.
      - Falta a página da Ajuda.

## 6. Etapa 5: o que falta
- [ ] 6.1 Componentes próprios em XML e em Rust na paleta, recarregar a tela com o app aberto e a macro dos ids.
