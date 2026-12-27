## 1. Medição
- [ ] 1.1 A tela de cadastro de referência, à mão e em `.gxml`. A comparação pela auditoria de CPU, o tempo de
      leitura de 100 componentes e o teste da fidelidade (abrir e salvar sem mudar).

## 2. Etapa 1: formato e carregador (glove-ui)
- [ ] 2.1 O parser do `.gxml`, com a posição de cada nó, os contêineres, os componentes, os ids e os atributos.
- [ ] 2.2 O carregador, o estado pelo id, a fila de eventos, a API em Rust, as variáveis do tema e os atributos de
      estilo.
- [ ] 2.3 Verificar as metas (o quadro, a leitura, os temas claro, escuro e Aqua). Ajuda e a versão do kit.

## 3. Etapa 2: gcode e estilos
- [ ] 3.1 O `.gcss`: seletores, estados e a tabela resolvida ao carregar e ao trocar de tema.
- [ ] 3.2 O gcode: os modos Código e Dividido, o autocompletar das tags e dos atributos, os erros, a prévia ao vivo
      e o clique na prévia levando à linha.
- [ ] 3.3 Verificar a prévia no quadro seguinte. Ajuda e as versões.

## 4. Etapa 3: `glove-tela` e backends
- [ ] 4.1 O `glove-tela`: o JSON-RPC por stdio e por socket, os eventos, `mudar`, `dados`, `abrir`, `avisar` e a
      ligação de dados.
- [ ] 4.2 As bibliotecas de Python, JavaScript e Go, e o exemplo de cadastro em cada uma.
- [ ] 4.3 Verificar a ida e volta (eco em Python), o backend lento e o mesmo teste da tela com os três backends.

## 5. Etapa 4: Desenhador de Telas
- [ ] 5.1 O modo Desenho:
      - a paleta;
      - arrastar, redimensionar e as guias;
      - a seleção múltipla, alinhar e distribuir;
      - o desfazer do editor;
      - o inspetor de propriedades e de estilo, e os eventos levando ao backend.
- [ ] 5.2 A janela própria (o ícone, o clique duplo no Finder, `gcode --desenhar`).
- [ ] 5.3 Verificar a fidelidade do arquivo e que mudar uma propriedade muda uma linha só. Ajuda e as versões.

## 6. Etapa 5: o que falta
- [ ] 6.1 Componentes próprios em XML e em Rust na paleta, recarregar a tela com o app aberto e a macro dos ids.
