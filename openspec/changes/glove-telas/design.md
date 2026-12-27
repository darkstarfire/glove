## Contexto

As fontes ficam em `resources.md`, e as decisões, na proposta. Aqui fica o desenho das peças e como
as metas são medidas.

## O formato `.gxml`
- A raiz é `<tela>`, com o título, o tamanho e a folha de estilo (`estilo="app.gcss"`).
- **Contêineres:** `<coluna>`, `<linha>`, `<grade>`, `<abas>`, `<painel>` e `<rolagem>`.
- **Componentes:** os que o glove-ui já tem, com o nome em português na tag: `<botao>`,
  `<campo>`, `<rotulo>`, `<caixa>`, `<lista>`, `<tabela>`, `<menu>`, `<imagem>` e outros.
- Todo componente aceita `id`, `classe`, os atributos de estilo, `visivel`, `ativo` e `dica`.
- **Âncoras e tamanhos:** `largura="200"`, `largura="*"` (preencher), `ancora="direita baixo"`.
- O parser guarda a posição de cada nó no texto (linha e coluna). É isso que permite a prévia
  levar o clique à linha certa, e o desenhador mudar só a linha da propriedade.

## O carregador
- Lê o `.gxml` numa árvore guardada (com os estilos já resolvidos) e, a cada quadro, a percorre
  chamando o glove-ui. É a mesma chamada que o código escrito à mão faria.
- O estado dos componentes (o texto de um campo, a linha escolhida, a caixa marcada) fica na
  árvore, pelo id.
- Os eventos do quadro ficam numa fila que o app lê: `tela.clicou("salvar")`.

## Estilos
- O `.gcss` vira, ao carregar e ao trocar de tema, uma tabela com o estilo pronto de cada
  combinação de classe e estado. A cada quadro não há busca de seletor.
- **Seletores:** tag, `.classe`, `#id`, o estado e a combinação simples (`botao.perigo:hover`).
  Sem descendentes, para o custo ficar sempre previsível.

## `glove-tela` e o protocolo
- **Transporte:** JSON-RPC 2.0 por stdio (o backend é um processo filho) ou por socket Unix (o
  backend já está rodando).
- **Da tela para o backend:**
  - `evento {id, tipo, valor}`;
  - `pronto {tela}`.
- **Do backend para a tela:**
  - `mudar {id, propriedade, valor}`;
  - `dados {caminho, valor}`, para a ligação de dados;
  - `abrir {tela}`;
  - `avisar {texto}`;
  - `fechar`.
- A tela nunca espera o backend no quadro. As respostas entram quando chegam.

## Desenhador de Telas
- No modo Desenho, a tela é o próprio carregador, com uma camada por cima para as alças, as guias
  e a seleção.
- Cada mudança vira uma edição mínima no texto do `.gxml` (pela posição guardada pelo parser),
  dentro do desfazer do editor.

## Quem julga e como se mede
- **Desempenho:** a auditoria de CPU (`tools/cpu-audit`) compara a tela do XML com a mesma tela à
  mão.
- **A ida e volta do backend:** um backend de eco em Python, que marca o tempo no evento.
- **A fidelidade do arquivo:** o mesmo `.gxml` aberto e salvo pelo desenhador, comparado byte a
  byte com o original.
- **O mesmo app em três linguagens:** um teste da tela pela sessão oculta (clicar, digitar,
  conferir o texto), rodado com cada backend.
