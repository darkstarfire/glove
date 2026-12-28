## Why

O usuário conversou em 26/12/2026 sobre um RAD como o Lazarus para o Glove. A conversa chegou num
modelo melhor que o do Lazarus, o do FXML do Java e dos layouts do Android:

- **a tela num arquivo XML**, com ids;
- **o código buscando os componentes pelo id**;
- **um desenhador que só lê e grava o XML.**

> **Nome (27/12/2026):** o conjunto se chama **Glove Forms**, e no terminal abre como `gforms`.
> Antes era "glove-telas". Ele segue a mecânica do Glove Code: repositório próprio
> (`glove-forms`), pacote `.deb` e funcionamento em qualquer Linux com Wayland.

Esse modelo dá liberdade. O app não fica preso ao RAD: o XML pode ser escrito à mão, desenhado no
Glove Forms ou gerado. A lógica pode ficar em Rust ou num backend em **qualquer
linguagem** (Python, Go, Java, JavaScript, C#), com o front nativo do Glove, desenhado na GPU.

Esta proposta registra as decisões da conversa. Com ela, o Glove Code fecha a sua fase 1. Depois
vem o nearby-devices.

Onde fica cada parte:
- **glove-ui:** o formato e o carregador, porque qualquer app do Glove abre um `.gform`;
- **glove-forms**, um repositório próprio como o glove-code: o desenhador e o `gforms`;
- **glove-code:** os modos Código e Dividido do `.gform`, e um botão que abre o arquivo no Glove
  Forms.

## Decisões tomadas

1. **XML, e não um formato novo.** Quem vem do Java e do Android reconhece. O gcode já tem a
   gramática e as cores do XML. O KDL foi estudado e ficou de fora (resources.md).
2. **O Glove Forms nunca toca no código do usuário.** Ele só lê e grava o `.gform`. O ponto mais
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
8. **Front com backend em qualquer linguagem: o `gforms run`.** Um programa do Glove carrega o
   `.gform` e o `.gcss`, desenha com o glove-ui e conversa com o backend, outro processo, por
   JSON-RPC por stdio ou por socket local, no modelo do LSP:
   - a tela manda os eventos ("clicou salvar", "mudou busca");
   - o backend manda as mudanças ("texto de nome = Ana") e os dados.
9. **Ligação de dados:** `valor="{cliente.nome}"`, `linhas="{clientes}"`. O backend só atualiza
   os dados, e a tela se redesenha sozinha.
10. **Bibliotecas pequenas por linguagem:** o Glove traz as de Python, JavaScript e Go, umas
    centenas de linhas cada. O protocolo fica documentado para qualquer outra.
11. **O Glove Forms é um app próprio, e o gcode conversa com ele:**
    - o `gforms` abre o desenhador (a paleta, a tela, o inspetor e o estilo), como o `gcode`
      abre o editor. Ele também abre pelo ícone "Glove Forms" e pelo clique duplo num `.gform`
      no Finder;
    - o `gforms run tela.gform -- <backend>` roda a tela com um backend em qualquer linguagem;
    - no gcode, o `.gform` abre com dois modos na aba: Código e Dividido (o XML e a prévia ao
      vivo, com o clique no componente levando à linha dele). Um botão "Abrir no Glove Forms"
      leva ao desenho, e o arquivo salvo de um lado se atualiza no outro;
    - no inspetor, o evento de um componente leva à função dele no backend, quando ela existe.

## What Changes

Cinco etapas publicáveis, nesta ordem:

1. **Formato e carregador no glove-ui:**
   - o `.gform` com os componentes do kit, a disposição (linhas, colunas, grade e âncoras) e os
     ids;
   - os atributos de estilo na tag e as variáveis do tema;
   - a API por id em Rust.

   Já dá para fazer apps de verdade com a tela em XML.
2. **No gcode:**
   - os modos Código e Dividido para o `.gform`, com o autocompletar das tags e dos atributos e
     os erros do XML;
   - as folhas `.gcss` com as classes e os estados. Editar o `.gcss` atualiza a prévia na hora.
3. **O `gforms run`:** o protocolo, a ligação de dados e as bibliotecas de Python, JavaScript e
   Go, com um exemplo de cadastro em cada linguagem.
4. **O desenhador do Glove Forms (`gforms`):**
   - a paleta;
   - arrastar, alinhar e redimensionar com guias;
   - a seleção múltipla e o desfazer;
   - o inspetor e os eventos;
   - o botão "Abrir no Glove Forms" no gcode.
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
  - ler um `.gform` de 100 componentes leva menos de 1 ms;
  - o tempo de um quadro de uma tela em XML fica a menos de 5% da mesma tela escrita à mão com o
    glove-ui (medido com a auditoria de CPU, `tools/cpu-audit`);
  - nenhum desenho na CPU.
- **Prévia ao vivo:** uma tecla no XML ou no `.gcss` aparece na prévia no quadro seguinte.
- **Backend:** a ida e volta de um evento pelo `gforms run` com um backend em Python leva menos de
  1 ms no percentil 99. Um backend que demora 2 s numa resposta não trava a tela.
- **O mesmo app em três linguagens:** o exemplo de cadastro funciona igual com o backend em Rust,
  em Python e em Go, conferido pelo mesmo teste da tela.
- **O Glove Forms não estraga nada:** abrir e salvar um `.gform` escrito à mão sem mudar nada
  deixa o arquivo idêntico, com os comentários e a ordem dos atributos. Mudar uma propriedade muda
  só aquela linha.
- **Tema:** a mesma tela, sem estilo, fica certa nos temas claro, escuro e Aqua (capturas na
  sessão oculta).

## Impact

- glove-ui: o carregador, os estilos, as variáveis do tema e a API por id.
- glove-forms (repositório novo, `.deb` próprio, como o glove-code): o `gforms` (o desenhador e
  o `gforms run`), o protocolo e as bibliotecas de Python, JavaScript e Go. Onde elas serão
  publicadas fica para a etapa 3.
- glove-code: os modos Código e Dividido do `.gform` e o botão "Abrir no Glove Forms".
- Ajuda "Glove Forms: telas em XML" e "Glove Forms" (pt e en). Traduções.
