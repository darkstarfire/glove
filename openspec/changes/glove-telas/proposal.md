## Why

O usuário conversou em 26/12/2026 sobre um RAD como o Lazarus para o Glove. A conversa chegou num
modelo melhor que o do Lazarus, o do FXML do Java e dos layouts do Android:

- **a tela num arquivo XML**, com ids;
- **o código buscando os componentes pelo id**;
- **um desenhador que só lê e grava o XML.**

Esse modelo dá liberdade. O app não fica preso ao RAD: o XML pode ser escrito à mão, desenhado no
Desenhador de Telas ou gerado. A lógica pode ficar em Rust ou num backend em **qualquer
linguagem** (Python, Go, Java, JavaScript, C#), com o front nativo do Glove, desenhado na GPU.

Esta proposta registra as decisões da conversa. As etapas vêm depois da separação do gcode
(`code-10-repositorio-proprio`): o formato e o carregador ficam no glove-ui, e o desenhador fica
no repositório do gcode.

## Decisões tomadas

1. **XML, e não um formato novo.** Quem vem do Java e do Android reconhece. O gcode já tem a
   gramática e as cores do XML. O KDL foi estudado e ficou de fora (resources.md).
2. **O desenhador nunca toca no código do usuário.** Ele só lê e grava o `.gxml`. O ponto mais
   arriscado do modelo do Lazarus (inserir funções no código sem estragar) não existe aqui.
3. **O código fala com a tela pelos ids**, do jeito do modo imediato do glove-ui:
   `tela.clicou("salvar")`, `tela.texto("nome")`. Uma macro opcional confere os ids na compilação
   (`tela.salvar.clicou()`) e tira até a consulta pelo nome.
4. **O layout não precisa compilar.** O XML é lido ao abrir a tela. Durante o desenvolvimento, a
   tela se recarrega com o app aberto quando o arquivo muda. Isso contorna a lentidão do Rust para
   compilar.
5. **Estilo em quatro níveis:**
   - atributos na tag;
   - folhas de estilo `.gcss`, um subconjunto pequeno do CSS, com classes, os estados
     `:hover`, `:pressed`, `:disabled`, `:focus` e `:checked`, e as variáveis do tema
     (`tema.acento`, `tema.fundo-painel`…);
   - componentes próprios em XML (`<componente nome="CartaoContato" params="…">`);
   - componentes próprios em Rust, para o que o XML não alcança (um gráfico, um mostrador).
6. **A identidade do Glove é o padrão.** Sem estilo nenhum, todo componente fica com a cara do
   Glove e segue o tema do usuário (claro, escuro, Aqua). O estilo é uma camada por cima, de
   preferência mudando as variáveis do tema.
7. **O estilo não custa nada no quadro.** Ele é resolvido ao carregar e ao trocar de tema, e vira
   só o que a GPU já desenha: preenchimentos, degradês, bordas, cantos e sombras. A regra de
   desenhar tudo na GPU vale também aqui.
8. **Front com backend em qualquer linguagem: o `glove-tela`.** Um programa do Glove carrega o
   `.gxml` e o `.gcss`, desenha com o glove-ui e conversa com o backend, outro processo, por
   JSON-RPC por stdio ou por socket local, no modelo do LSP:
   - a tela manda os eventos ("clicou salvar", "mudou busca");
   - o backend manda as mudanças ("texto de nome = Ana") e os dados.
9. **Ligação de dados:** `valor="{cliente.nome}"`, `linhas="{clientes}"`. O backend só atualiza
   os dados, e a tela se redesenha sozinha.
10. **Bibliotecas pequenas por linguagem:** o Glove traz as de Python, JavaScript e Go, umas
    centenas de linhas cada. O protocolo fica documentado para qualquer outra.
11. **O Desenhador de Telas é uma interface do gcode e também uma janela própria, com o mesmo
    código:**
    - no gcode, o `.gxml` abre com três modos na aba: Código, Dividido (o XML e a prévia ao
      vivo, com o clique no componente levando à linha dele) e Desenho (a paleta, a tela, o
      inspetor e o estilo);
    - o mesmo desenhador abre sozinho (o ícone "Desenhador de Telas", o clique duplo no `.gxml`
      no Finder, `gcode --desenhar`) para quem usa outro editor;
    - no inspetor, o evento de um componente leva à função dele no backend, quando ela existe.

## What Changes

Cinco etapas publicáveis, nesta ordem:

1. **Formato e carregador no glove-ui:**
   - o `.gxml` com os componentes do kit, a disposição (linhas, colunas, grade e âncoras) e os
     ids;
   - os atributos de estilo na tag e as variáveis do tema;
   - a API por id em Rust.

   Já dá para fazer apps de verdade com a tela em XML.
2. **No gcode:**
   - os modos Código e Dividido para o `.gxml`, com o autocompletar das tags e dos atributos e
     os erros do XML;
   - as folhas `.gcss` com as classes e os estados. Editar o `.gcss` atualiza a prévia na hora.
3. **O `glove-tela`:** o protocolo, a ligação de dados e as bibliotecas de Python, JavaScript e
   Go, com um exemplo de cadastro em cada linguagem.
4. **O Desenhador de Telas:**
   - o modo Desenho no gcode: a paleta, arrastar, alinhar e redimensionar com guias, a seleção
     múltipla, desfazer, o inspetor e os eventos;
   - a janela própria, com o mesmo código.
5. **O que falta:**
   - os componentes próprios em XML e em Rust, que aparecem na paleta;
   - recarregar a tela com o app aberto;
   - a macro dos ids conferidos na compilação.

## Fora do escopo (por agora)

- Componentes ligados a banco de dados (os DB-aware do Lazarus).
- Uma linguagem própria, mais simples que o Rust.
- Converter telas do Lazarus, do FXML ou do Android.
- Animações livres no estilo, além dos estados.

## Pronto quando

- **Desempenho:**
  - ler um `.gxml` de 100 componentes leva menos de 1 ms;
  - o tempo de um quadro de uma tela em XML fica a menos de 5% da mesma tela escrita à mão com o
    glove-ui (medido com a auditoria de CPU, `tools/cpu-audit`);
  - nenhum desenho na CPU.
- **Prévia ao vivo:** uma tecla no XML ou no `.gcss` aparece na prévia no quadro seguinte.
- **Backend:** a ida e volta de um evento pelo `glove-tela` com um backend em Python leva menos de
  1 ms no percentil 99. Um backend que demora 2 s numa resposta não trava a tela.
- **O mesmo app em três linguagens:** o exemplo de cadastro funciona igual com o backend em Rust,
  em Python e em Go, conferido pelo mesmo teste da tela.
- **O desenhador não estraga nada:** abrir e salvar um `.gxml` escrito à mão sem mudar nada
  deixa o arquivo idêntico, com os comentários e a ordem dos atributos. Mudar uma propriedade muda
  só aquela linha.
- **Tema:** a mesma tela, sem estilo, fica certa nos temas claro, escuro e Aqua (capturas na
  sessão oculta).

## Impact

- glove-ui: o carregador, os estilos, as variáveis do tema e a API por id.
- glove-code (o repositório próprio): os modos da aba, o Desenhador de Telas e a janela própria.
- `glove-tela`: o binário novo, o protocolo e as bibliotecas de Python, JavaScript e Go (onde elas
  serão publicadas fica para a etapa 3).
- Ajuda "Telas em XML" e "Desenhador de Telas" (pt e en). Traduções.
