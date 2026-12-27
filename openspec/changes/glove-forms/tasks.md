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
- [ ] 3.3 Verificar a prévia no quadro seguinte. Ajuda e as versões.

## 4. Etapa 3: `gforms run` e backends
- [ ] 4.1 O `gforms run`: o JSON-RPC por stdio e por socket, os eventos, `mudar`, `dados`, `abrir`, `avisar` e a
      ligação de dados.
- [ ] 4.2 As bibliotecas de Python, JavaScript e Go, e o exemplo de cadastro em cada uma.
- [ ] 4.3 Verificar a ida e volta (eco em Python), o backend lento e o mesmo teste da tela com os três backends.

## 0. Repositório
- [ ] 0.1 O repositório `glove-forms` (como o glove-code): o binário `gforms`, o `.deb`, o ícone, o
      tipo `.gform` no Finder e o CI.

## 5. Etapa 4: o desenhador (`gforms`)
- [ ] 5.1 O desenhador:
      - a paleta;
      - arrastar, redimensionar e as guias;
      - a seleção múltipla, alinhar e distribuir;
      - o desfazer do editor;
      - o inspetor de propriedades e de estilo, e os eventos levando ao backend.
- [ ] 5.2 O botão "Abrir no Glove Forms" no gcode, e o arquivo salvo num lado se atualizando no outro.
- [ ] 5.3 Verificar a fidelidade do arquivo e que mudar uma propriedade muda uma linha só. Ajuda e as versões.

## 6. Etapa 5: o que falta
- [ ] 6.1 Componentes próprios em XML e em Rust na paleta, recarregar a tela com o app aberto e a macro dos ids.
