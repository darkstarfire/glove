# Design

## Context

Veja `proposal.md` (Why) e as specs em `specs/documents/`. As fontes de referência estão em
`resources.md`.

Estado atual do Editor (`crates/editor`, ~11 mil linhas):
- **Modelo (`rich.rs`).** Documento `Doc` com parágrafos `Para` (texto e trechos `Run`, cada um
  com `Rc<CharStyle>`) e estilo `ParaStyle`.
  - Seis papéis fixos (`Role`).
  - Listas só com "numerada ou não" e nível.
  - Tabelas como parágrafos marcados com `Cell {table,row,col,span}` e `TableProps`
    (larguras, bordas ligadas ou não).
  - Um `PageSetup` para o documento inteiro.
  - Cabeçalho e rodapé como três textos simples (esquerda, centro, direita).
  - Notas como `String`.
  - Imagens só na linha (caractere `NOTE_CHAR` com `CharStyle.image`).
- **Formatos.** RTF lido e gravado em `rtf.rs`; texto simples; Markdown no modo próprio.
  `main.rs::load` recusa `.docx/.odt`.
- **Desenho.** `layout.rs` (linhas de um parágrafo) e `view.rs` (folhas). O PDF próprio em
  `view/pdf.rs` repete o mesmo desenho.
- **Fontes.** Achadas pelo `fc-match` (`fontbook.rs`). Nesta máquina, Calibri vira Noto Sans e
  Cambria vira Noto Serif, que têm outras medidas.
- **Ferramentas disponíveis.** LibreOffice 26.8, Java 25, poppler e ImageMagick estão
  instalados. .NET não está. Não há Word, e o usuário decidiu medir só com o LibreOffice e os
  validadores.

## Goals / Non-Goals

**Goals:**
- Um modelo de documento só, ampliado, que os dois formatos (e o RTF) leem e gravam. A conversão
  entre formatos sai de graça e o desenho continua num lugar só.
- Ida e volta sem perda por construção: o que não vira modelo vira "conteúdo estrangeiro"
  guardado.
- Um juiz independente do nosso leitor: o LibreOffice e os validadores medem o resultado, para o
  leitor e o gravador não "concordarem" num erro.
- Medir desde o começo. A verificação de conformidade vem antes dos leitores, e cada etapa sobe
  as metas do relatório.

**Non-Goals:**
- Desenhar formas, gráficos e WordArt. Ficam preservados, com marcador.
- Reproduzir o motor de texto do Word por inteiro (hifenização, kerning, ajuste de grade
  asiática). A meta de paginação é 90% dos documentos, não todos.
- Telas novas de edição para tudo que passa a ser lido. Editam-se, como hoje, texto, estilos,
  listas, tabelas, cabeçalho e rodapé. O resto é mostrado e preservado.

## Decisions

### 1. Um modelo comum ampliado, não um DOM por formato
Os leitores convertem ODT ou DOCX para o `Doc`, e os gravadores fazem o inverso. O modelo ganha:
- **Folha de estilos com nome e herança** (`StyleSheet`):
  - estilos de parágrafo, de caractere, de tabela e de lista;
  - `ParaStyle.style` e `CharStyle.style` apontam para eles;
  - os valores efetivos ficam resolvidos no próprio `ParaStyle`/`CharStyle`, para o desenho não
    mudar;
  - a parte que veio do estilo fica marcada como herdada, para o gravador escrever só a
    formatação direta e não "achatar" o documento.
  - Os seis `Role` viram estilos padrão com nome (Title, Heading 1–3, Quote, Body Text) e mapeiam
    para os internos do Word e do Writer.
- **Definições de lista** (`ListDef`): nove níveis, cada um com formato (decimal, letras, romanos,
  marcador com caractere e fonte), texto do número ("%1.%2."), recuo, tabulação e início.
  `List` passa a apontar para a definição e guarda o reinício.
- **Tabelas**:
  - por célula: `CellProps` (sombreamento, bordas por lado, alinhamento vertical, mesclagem
    vertical como "continua de cima", margens);
  - por linha: altura (exata ou mínima), cabeçalho repetido, não quebrar;
  - por tabela: estilo de tabela com faixas, recuo e alinhamento.
- **Seções**:
  - `ParaStyle.section_end: Option<Rc<Section>>` no último parágrafo de cada seção, como o Word
    faz com `w:sectPr`;
  - cada `Section` tem página (tamanho, orientação, margens), colunas, começo (página nova,
    contínua, par, ímpar) e as referências de cabeçalho e rodapé;
  - o `PageSetup` atual vira a seção final.
- **Histórias**: cabeçalhos e rodapés (primeira, par, padrão), notas de rodapé, notas de fim e
  caixas de texto passam a ser listas de parágrafos (`Story`), desenhadas com o mesmo `layout`.
  - O `HeaderFooter` de três textos fica como forma simples de editar: o Editor monta a história
    com tabulações centro e direita.
  - `Note.text` vira `Story`.
- **Mais propriedades**:
  - de caractere: versalete, caixa alta, espaçamento entre letras, oculto, idioma, fonte por
    escrita;
  - de parágrafo: espaçamento exato ou "pelo menos", manter com o próximo, manter as linhas
    juntas, controle de viúvas e órfãs, bordas e sombreamento do parágrafo, sem espaço entre
    parágrafos do mesmo estilo.
- **Imagens flutuantes**: `Anchor` (posição relativa a página, margem, coluna ou parágrafo, e o
  contorno: quadrado, em cima e embaixo, atrás, na frente). Contornos "justo" e "através" são
  desenhados como "quadrado".
- **Campos**: `CharStyle.field` (PAGE, NUMPAGES, DATE, TOC, REF…) com o último resultado
  guardado. O Editor atualiza PAGE, NUMPAGES e DATE e mostra o resultado guardado dos outros.
- **Propriedades do documento**: título, assunto, autor, palavras-chave e datas.

*Alternativa recusada:* manter o XML original como modelo e desenhar a partir dele. Seriam dois
desenhos (RTF/Markdown e XML), dois jeitos de editar e nenhuma conversão entre formatos.

### 2. Conteúdo estrangeiro em três camadas
- **Pacote.** O `Doc` guarda a origem (`Origin`: formato e todas as partes do zip com os bytes
  originais).
  - Ao salvar no mesmo formato, o gravador regrava só as partes que o Editor possui: documento,
    estilos, numeração, cabeçalhos e rodapés, notas, propriedades e imagens novas.
  - As outras partes vão com os mesmos bytes, e as relações e `[Content_Types].xml` (ou
    `manifest.xml`) são refeitos juntando as de origem com as novas.
- **Elementos.** Um elemento que o leitor não modela vira `Foreign`: o fragmento XML cru, as
  declarações de namespace em uso, o tipo legível ("Comentário", "Forma"…) e o formato de origem.
  - Na linha, entra como o caractere `U+FFFC` com `CharStyle.foreign`, igual às imagens de hoje.
  - Fora da linha, entra como parágrafo com `ParaStyle.foreign`.
  - Pares que abrem e fecham (comentário, marcador, alteração controlada que envolve trechos)
    viram dois marcadores, de início e de fim, mais o conteúdo visível no meio. O texto de uma
    exclusão controlada fica dentro do marcador, invisível.
- **Atributos e propriedades soltos.** Filhos desconhecidos de `w:pPr`/`w:rPr` e atributos
  desconhecidos de `style:paragraph-properties` ficam num `Rc<Residue>` no `ParaStyle`/`CharStyle`.
  Eles são regravados no mesmo elemento, desde que o Editor não tenha uma propriedade com o mesmo
  nome.
- **MCE (`mc:AlternateContent`).** O leitor desenha o primeiro `mc:Choice` que entende, senão o
  `mc:Fallback`, e guarda o bloco inteiro como `Foreign`, para gravar de volta igual.

*Alternativa recusada:* converter tudo para o modelo ("Converter o que der"), descartado pelo
usuário.

### 3. Pacote e XML: `zip` + `quick-xml`
- `quick-xml` lê em fluxo, com namespaces, e é rápido o bastante para a meta de 2 s em 100
  páginas. Também guarda a origem exata de cada evento, o que deixa copiar fragmentos crus para o
  `Foreign` sem reconstruir.
- `zip` com o recurso `deflate` (que usa o `miniz_oxide` já presente) lê e grava. No ODT, o
  `mimetype` vai primeiro e sem compressão.
- Um módulo comum (`crates/editor/src/office/`) tem:
  - o pacote (partes, relações, tipos);
  - a escrita de XML com escape correto;
  - unidades (twips, EMU, half-points, cm/in/pt) com testes de arredondamento.
- Por cima dele ficam `odt/` (leitor e gravador) e `docx/` (leitor e gravador).

*Alternativa recusada:* `docx-rs` e afins. Cobrem só o DOCX, têm modelo próprio (seria mais uma
conversão) e não preservam o que não conhecem.

### 4. Juiz independente: o LibreOffice e os validadores, não o nosso leitor
- **Ida e volta dentro do Rust (`cargo test`).** Lê, grava, lê de novo e compara os `Doc`. É
  rápida, mas o leitor e o gravador são nossos.
- **Ferramenta `office-conformance`.** Um binário só de desenvolvimento em `crates/editor`, fora
  do `glove-apps`. Para cada documento do corpus e dos testes, e para cada formato:
  1. abre e salva pelo Editor sem tela;
  2. roda os validadores;
  3. converte o original e o gravado para ODT plano (`soffice --convert-to fodt`), normaliza
     (resolve os estilos automáticos e ordena os atributos) e compara texto, estrutura e
     propriedades efetivas;
  4. converte os dois para PDF pelo LibreOffice, rasteriza com `pdftoppm -r 60` e compara com
     `compare -metric AE -fuzz 10%`; a meta é 1% dos pixels por página;
  5. compara o PDF do próprio Editor com o PDF do LibreOffice do original, por
     `pdftotext -bbox-layout`, olhando página e primeiras e últimas palavras.
  - O resultado é um relatório Markdown e HTML em `target/office-conformance/`, com as metas,
    as falhas agrupadas por recurso e as páginas lado a lado.
- **Ferramentas.** Ficam em `~/.cache/glove/tools`, preparadas por `office-conformance setup`:
  - o jar do ODF Validator, de Maven Central;
  - o .NET, pelo `dotnet-install.sh` na pasta do usuário, e o OOXML-Validator compilado.
  - Sem sudo. Se o .NET falhar, cai no `openxml-audit`.

### 5. Corpus fixo: lista com hash no repositório, arquivos no cache
- `crates/editor/tests/corpus.toml` lista cada documento com URL fixa (commit do repositório de
  origem), licença, SHA-256 e etiquetas de recurso.
- `office-conformance fetch` baixa para `~/.cache/glove/docs-corpus`, confere os hashes e
  funciona sem rede com o que já tem.
- **Seleção inicial**: uns 300 a 400 documentos de texto dos testes do Writer (ooxml e odf,
  import e export), do POI e do docx4j, escolhidos por cobrirem os recursos das specs, com
  tamanho total abaixo de 200 MB.
- **Documentos próprios** em `crates/editor/tests/docs/`: 30 a 50 pequenos, um por recurso, feitos
  no Writer e exportados para os dois formatos. Rodam no `cargo test` (ida e volta interna) e no
  `office-conformance`.

### 6. Regras do Word como testes que citam o MS-OI29500
Cada coisa que o gravador DOCX escreve tem um teste com um comentário `// MS-OI29500 §2.1.x`.
Exemplos:
- `w:compat` com `compatibilityMode` 15;
- `w:abstractNum` e `w:num` com ids estáveis;
- tabela de fontes com `w:panose1` e família;
- `w:sectPr` no fim do `w:body`;
- larguras de tabela em `dxa`.

O gravador ODT segue as notas de ODF do Office, para o `.odt` também abrir bem no Word.

### 7. Fontes com as mesmas medidas
- `glove-os` passa a depender de `fonts-crosextra-carlito`, `fonts-crosextra-caladea` e
  `fonts-liberation2`, também na lista da ISO.
- O `fontbook` ganha uma tabela de equivalentes (Calibri → Carlito, Cambria → Caladea, Times New
  Roman → Liberation Serif…), consultada antes do `fc-match` e usada também na medida do texto.
- O nome original da fonte continua no documento e volta ao arquivo.

### 8. Paginação mais perto da do Word e do Writer
O `view.rs` ganha:
- seções com página e colunas próprias;
- histórias de cabeçalho e rodapé por tipo de página;
- notas de fim;
- imagens flutuantes, cujo contorno tira um retângulo das linhas ao lado;
- controle de viúvas e órfãs, manter com o próximo e linhas de tabela que não quebram;
- linha de cabeçalho repetida;
- o espaço antes suprimido no topo da página, como os dois fazem.
A meta de 90% (spec "Editor desenha como o LibreOffice") é medida a cada etapa.

### 9. Formatos em abrir e salvar
- `load` escolhe pelo conteúdo, não só pela extensão: zip com `mimetype` de texto ODF, ou zip com
  `word/document.xml`.
- O `Doc` guarda o formato de origem. "Salvar" grava nele.
- "Salvar Como" ganha um menu de formato (RTF, OpenDocument, Word, Texto, PDF), que troca a
  extensão do nome.
- A grade de início tira o "Em breve".
- `.dotx` abre como documento novo, sem caminho.

## Risks / Trade-offs

- [Tamanho: é a maior mudança do Editor até agora] → As etapas viram versões publicáveis:
  1. núcleo e verificação;
  2. ODT completo;
  3. DOCX completo;
  4. preservação entre formatos e paginação fina.
  Cada etapa só sai com as metas parciais dela no relatório.
- [Leitor e gravador concordando num erro] → O juiz é o LibreOffice e os validadores
  (decisão 4). A ida e volta interna é só a primeira barreira.
- [Sem Word, comportamentos do Word escapam] → Testes do MS-OI29500, o corpus vindo de testes do
  Writer (muitos feitos no Word e ligados a bugs de compatibilidade) e o validador do SDK. Fica
  registrado que a conferência no Word não faz parte do "pronto".
- [Metas numéricas impossíveis com o motor de texto atual] → A primeira execução do relatório
  (tarefa 1.6) dá a linha de base. Se uma meta se mostrar fora de alcance, a spec volta ao usuário
  antes de seguir, sem baixar a meta por conta própria.
- [Partes preservadas que apontam para conteúdo editado] → Por exemplo, um comentário cujo
  trecho foi apagado. Apagar o início apaga o par inteiro: ao gravar, o gravador remove os
  marcadores órfãos e as relações que ficaram sem uso. Isso tem teste.
- [Desempenho com documentos grandes] → Leitura em fluxo e imagens decodificadas só ao desenhar.
  O cálculo de layout atual já é incremental (fase 27). Medido com `GLOVE_PROF`.
- [.NET pesado (~200 MB) só para validar] → Fica no cache do usuário, fora do repositório e dos
  pacotes. A alternativa em Python está documentada.
- [Licenças do corpus] → Os arquivos nunca entram no git. A lista guarda a licença de cada um.

## Migration Plan

- Sem migração de dados: RTF e Markdown continuam iguais, e documentos novos de Texto Rico
  continuam em RTF.
- As versões saem por etapa (veja os riscos). Para voltar atrás, publica-se a versão anterior. Os
  arquivos gravados nas versões novas são ODT e DOCX válidos e continuam abrindo em qualquer
  programa.
- As fontes novas entram como dependência do `glove-os` na mesma versão em que o DOCX passa a
  abrir.
- Ao fim, a lista de recursos vai para `docs/office-formats/REFERENCES.md`, e o guia de uso
  (`docs/USO.md`, `docs/USAGE.md`) passa a citar os formatos.

## Open Questions

- Quais elementos do DrawingML moderno (w14/w15) aparecem no corpus com frequência suficiente para
  valer desenhá-los em vez de só preservar? A resposta sai do relatório de recursos mais
  frequentes. Não muda as specs (preservar vale para todos).
