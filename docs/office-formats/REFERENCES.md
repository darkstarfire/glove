# Referências: ODT e DOCX

O que consultar para mexer no leitor e nos gravadores ODT e DOCX do Editor
(`crates/editor/src/odt`, `docx`, `office`). Foi montado na mudança OpenSpec
`office-documents`.

As fontes de verdade são as normas e as notas da Microsoft. O LibreOffice é a referência que
roda: mostra o que ele faz com cada elemento e, pelos testes dele, como o Word se comporta.

O fim do documento guarda o que só se descobriu medindo.

## Normas

| Formato | Documento | Onde | Uso |
|---|---|---|---|
| ODF | OpenDocument 1.3 (OASIS Standard, 2021), partes 1–4 | https://docs.oasis-open.org/office/OpenDocument/v1.3/ | Versão que o Editor grava (o Word 2021/365 lê ODF 1.3) |
| ODF | OpenDocument 1.4 (OASIS Standard, out. 2025; anunciada em dez. 2025) | https://docs.oasis-open.org/office/OpenDocument/v1.4/ | Leitura dos arquivos do LibreOffice atual (26.x grava 1.4 estendido) |
| ODF | Esquemas RelaxNG (OpenDocument-schema, -manifest-schema, -dsig-schema) | nas pastas acima (`schemas/`) | Validação local com `xmllint --relaxng` e pelo ODF Validator |
| OOXML | ECMA-376, 5ª edição, Parte 1 "Fundamentals and Markup Language Reference" (dez. 2016) = ISO/IEC 29500-1:2016 | https://ecma-international.org/publications-and-standards/standards/ecma-376/ | WordprocessingML, DrawingML, estilos, numeração |
| OOXML | ECMA-376 Parte 2 "Open Packaging Conventions" | mesma página | Pacote zip, `[Content_Types].xml`, relações |
| OOXML | ECMA-376 Parte 3 "Markup Compatibility and Extensibility" | mesma página | `mc:AlternateContent`, `mc:Ignorable` (preservação) |
| OOXML | ECMA-376 Parte 4 "Transitional Migration Features" | mesma página | Elementos Transitional (VML) que o Word ainda grava |

## Como o Word se afasta das normas (Microsoft Open Specifications)

| Documento | Onde | Uso |
|---|---|---|
| Índice "Word, Excel, and PowerPoint Standards Support" | https://learn.microsoft.com/en-us/openspecs/office_standards/ | Ponto de partida |
| MS-OI29500: implementação do ISO/IEC 29500 no Office | https://learn.microsoft.com/en-us/openspecs/office_standards/ms-oi29500/ | Regras do Word para cada elemento do DOCX (requisito "Regras de compatibilidade do Word") |
| MS-DOCX: extensões do Word ao formato (w14, w15, w16…) | https://learn.microsoft.com/en-us/openspecs/office_standards/ms-docx/ | Elementos novos do Word que devem ser preservados |
| MS-ODRAWXML: extensões do DrawingML | https://learn.microsoft.com/en-us/openspecs/office_standards/ms-odrawxml/ | Imagens e formas modernas |
| Notas de suporte a ODF do Office (MS-OODF*) | no índice acima | Como o Word lê e grava ODT (o que esperar quando um `.odt` do Editor abre no Word) |

## Validadores (só para teste, instalados sem sudo em `~/.cache/glove/tools`)

| Ferramenta | Formato | Onde | Observação |
|---|---|---|---|
| ODF Validator (odftoolkit, The Document Foundation) | ODT | https://tdf.github.io/odftoolkit/conformance/ODFValidator.html ; jar em Maven Central `org.odftoolkit:odfvalidator` | `java -jar odfvalidator-<v>-jar-with-dependencies.jar -1.3 arquivo.odt`; o Java 25 já está instalado |
| OOXML-Validator (CLI sobre o Open XML SDK) | DOCX | https://github.com/mikeebowen/OOXML-Validator | Precisa do .NET: instalar com o `dotnet-install.sh` na pasta do usuário (sem sudo); saída JSON |
| openxml-audit (porte em Python da validação do SDK) | DOCX, ODT | https://pypi.org/project/openxml-audit/ | Alternativa se o .NET não der; conferir antes se acompanha o SDK |
| LibreOffice sem tela (`soffice --headless --convert-to`) | ambos | já instalado (26.8) | Abrir sem aviso de reparo, converter para PDF e para ODT plano (`fodt`) na comparação |
| `pdftoppm` (poppler) e `compare` (ImageMagick) | — | já instalados | Comparação visual página a página |
| `pdftotext -bbox-layout` (poppler) | — | já instalado | Comparar onde cada página começa e termina |

## Corpus de documentos (cache em `~/.cache/glove/docs-corpus`, lista com SHA-256 no repositório)

| Fonte | Onde | Licença | Por quê |
|---|---|---|---|
| Testes de exportação/importação do Writer | LibreOffice core: `sw/qa/extras/ooxmlexport/data`, `sw/qa/extras/ooxmlimport/data`, `sw/qa/extras/odfexport/data`, `sw/qa/extras/odfimport/data` (https://git.libreoffice.org/core) | MPL-2.0 | Milhares de casos difíceis, muitos feitos no Word, cada um ligado a um bug conhecido |
| Apache POI test-data | https://github.com/apache/poi (`test-data/document`) | Apache-2.0 | DOCX de várias versões do Word, inclusive quebrados |
| docx4j e python-docx (pastas de teste) | https://github.com/plutext/docx4j ; https://github.com/python-openxml/python-docx | Apache-2.0 / MIT | Casos de numeração, seções e tabelas |
| Documentos próprios do repositório | `crates/editor/tests/docs/` | do projeto | 30–50 arquivos pequenos, um por recurso, feitos no Writer e exportados para DOCX e ODT; rodam no `cargo test` |

## Fontes com as mesmas medidas das do Word (paginação)

| Fonte do Word | Substituta com as mesmas medidas | Pacote Debian |
|---|---|---|
| Calibri | Carlito | `fonts-crosextra-carlito` |
| Cambria | Caladea | `fonts-crosextra-caladea` |
| Times New Roman, Arial, Courier New | Liberation Serif/Sans/Mono | `fonts-liberation2` |

Sem elas, o fontconfig troca Calibri por Noto Sans (verificado nesta máquina), que tem outras
larguras, e a paginação nunca bate com a do Word e do LibreOffice.

## Código de referência para consulta (não copiar: licenças diferentes)

- Filtros do LibreOffice: `writerfilter/` (leitura de DOCX), `sw/source/filter/ww8/` (gravação de
  DOCX), `xmloff/` (ODF). Úteis para saber como um elemento esquisito do Word deve ser
  interpretado.
- `docx-rs` e `quick-xml` (crates Rust): API de referência para o núcleo de pacote e XML.

## O que se aprendeu medindo

Nenhum destes pontos está claro nas normas. Todos apareceram no `office-conformance`
(`README.md`).

### Os dois formatos

- **Marcação de um formato nunca entra no outro.** Propriedades que o Editor não modela
  (`Residue`), elementos preservados (`Foreign`) e a marcação original de um campo trazem o
  formato de onde vieram. Cada gravador só copia o que é do próprio formato. Uma única
  propriedade `w:` dentro do `styles.xml` já invalida o ODT.
- **O LibreOffice julga pelo programa que fez o arquivo.** O ODT guarda o `meta:generator`
  original porque o LibreOffice escolhe as opções de compatibilidade por ele.
- **Comentários, alterações controladas, caixas de texto e indicadores** têm equivalente direto
  (`office/convert.rs`). Num DOCX, o comentário tem três marcadores: início, fim e referência,
  com o texto em `comments.xml`. No ODT são dois, com o texto no início. Uma inserção ODF pode
  atravessar parágrafos. O `w:ins` não pode e fecha a cada parágrafo.
- **Comentários só no corpo.** O Word não aceita `w:commentRangeStart` em cabeçalho, rodapé ou
  nota: um comentário de ODT nesses lugares fica de fora do DOCX.
- **Tabulações.** O ODT do LibreOffice mede cada parada a partir do recuo do parágrafo
  (`TabsRelativeToIndent`, ligado quando o arquivo não diz). O Word mede a partir da margem.
  Ao converter, o Editor soma o recuo. O tipo da parada (direita, centro, decimal) e o
  preenchimento (pontos) também passam, senão um sumário perde os pontos e quebra a linha.
- **Quebra de página depois.** O ODT tem `fo:break-after` em parágrafo e em tabela; o DOCX não.
  Ao converter, a quebra vira `w:pageBreakBefore` no parágrafo seguinte, e a quebra antes de
  uma tabela vai para o primeiro parágrafo dela.
- **Cor da página.** O ODT tem uma por estilo de página; o DOCX tem uma para o documento todo
  (`w:background`, e `w:displayBackgroundShape` em `settings.xml` para aparecer).
- **Caixa de texto.** A linha, o preenchimento e a margem interna passam de um formato ao outro
  (`BoxLook`). Sem `draw:fill="none"`, o LibreOffice pinta de azul a caixa que o ODT não diz
  como preencher.

### Paginação (o que o PDF do LibreOffice mostra)

- **O entrelinha da fonte conta.** A linha tem a subida, a descida e o `lineGap` da fonte
  (`AddExternalLeading`, ligado no ODT e no DOCX importado). Sem ele, a Liberation Serif de
  12 pt dá 15,28 pt em vez de 15,85 pt a 115%, e 100 páginas viram 95.
- **Twips inteiros.** O Writer arredonda a altura do texto para twips (1/20 pt) e corta para
  baixo o resultado do espaçamento proporcional: 13,8 pt × 1,15 = 317 twips (15,85 pt), não
  15,87 pt. A diferença de 0,02 pt por linha muda a quebra de uma página em dez.
- **A última linha da página cabe pelo texto.** Com espaçamento proporcional, a sobra que ele
  põe abaixo do texto pode passar da margem de baixo. Vale também para o "manter com o
  próximo" e para as viúvas e órfãs.
- **Espaço antes no topo.** Fica no topo da primeira página do documento e some no topo das
  outras, mesmo depois de uma quebra manual.
- **Linha com imagem.** Quando a imagem passa da altura das letras, a linha tem a imagem e a
  descida da fonte, sem o espaçamento proporcional.
- **Bordas das células.** A espessura da borda entra na altura da linha da tabela. No ODT
  entram as de cima e de baixo; no DOCX, só a de cima, e a de baixo apenas na última linha.
  Depois da tabela não há espaço, a não ser o `fo:margin-bottom` dela.
- **Notas em células** vão para o pé da página onde a linha da tabela cai.
- **Notas de fim no ODT** começam numa página própria; no DOCX seguem o texto.
- **Largura de tabela ausente.** Um `w:tblW` sem valor é escrito como `5000 pct` (largura da
  coluna de texto); `auto` faria o LibreOffice encolher a tabela ao conteúdo.
- **Quebras que vêm do estilo.** O ODT pode pedir `fo:break-after` num parágrafo ou numa
  tabela, e `fo:break-before` no estilo da tabela; o layout respeita os dois.
- **Margem interna da página.** O `fo:padding` do layout de página afasta o texto mesmo sem
  borda. O Editor soma às margens ao ler e grava como margem.
- **Cabeçalho da primeira página.** O LibreOffice anterior ao ODF 1.3 grava
  `loext:header-first` e `loext:footer-first`; valem como os `style:`.
- **Numeração que recomeça.** A seção pode começar as páginas em outro número
  (`w:pgNumType w:start` no DOCX, `style:page-number` no parágrafo que abre a página-mestra
  no ODT).
- **Como o juiz compara.** As palavras saem do `pdftotext -bbox-layout` em ordem geométrica
  (linhas pelo pé, com 3 pt de tolerância, e depois da esquerda para a direita). A primeira e
  a última palavra de cada página são escolhidas entre as que existem nos dois PDFs. Uma
  página sem nenhuma palavra em comum (só texto que um lado não desenha, como o de uma caixa
  de texto que o Editor guarda mas não desenha) não diz onde quebra: vale a contagem de
  páginas.

### DOCX

- **`compatibilityMode` abaixo de 15 (Word 2010 ou anterior, ou sem a configuração):**
  - o `w:tblInd` mede até o texto da primeira célula, não até a borda: o Editor tira a margem da
    célula ao ler e devolve ao gravar;
  - o Word 2013 em diante mede até a borda.
- **`w:doNotUseHTMLParagraphAutoSpacing`.** Sem ele, o espaço depois de um parágrafo e o espaço
  antes do seguinte não se somam no Word nem no LibreOffice: vale o maior. O Editor soma, então
  todo DOCX novo leva essa configuração.
- **Kerning.** O Word só aplica kerning a partir do tamanho que `w:kern` dá. Sem `w:kern` nos
  padrões não há kerning. No ODT do LibreOffice, `style:letter-kerning` vem ligado.
- **Relações.** Há arquivos que grafam o tipo da relação do `core.xml` de outro jeito. Procure
  a parte pelo destino, não pelo tipo, antes de criar outra relação.
- **Sem `w:sectPr` no fim do corpo,** o Word e o LibreOffice usam papel Carta, não A4, com
  margens de 1,25 polegada dos lados e 1 polegada em cima e embaixo.
- **Nomes de estilo.** Em `w:name`, a vírgula separa os apelidos do estilo: um nome de ODT com
  vírgula precisa perdê-la.
- **`w:highlight` não vale em estilo.** Só no texto. No `rPr` de um estilo, o Editor usa
  `w:shd`.
- **O LibreOffice arredonda a página.** Um DOCX com `w:code` de papel conhecido fica com o
  tamanho desse papel, alguns décimos de ponto diferente. Por isso o juiz visual compara a
  área comum quando as páginas diferem em até 2 pixels.

### ODT

- **Bordas de tabela.** No modelo do Writer, cada célula desenha a própria borda, e duas células
  vizinhas mostram duas linhas. Com `table:border-model="collapsing"` no estilo padrão de
  tabela, desenham uma só, como o Word e o Editor. O LibreOffice escreve isso ao converter um
  DOCX, e o Editor escreve em todo ODT novo.
- **Opções de compatibilidade em `settings.xml`.** O que o arquivo não diz assume o valor dos
  arquivos antigos do Writer, não o do Word. Um ODT feito a partir de um DOCX leva o conjunto
  que o LibreOffice põe ao abrir um DOCX (`WORD_COMPAT` em `odt/write.rs`).
- **`settings.xml` precisa de `xmlns:ooo`.** O LibreOffice resolve o nome
  `ooo:configuration-settings`: sem o prefixo declarado, ignora o conjunto todo sem aviso.
  Algumas opções dependem do DOCX de origem: `AddParaTableSpacing` vem de
  `w:doNotUseHTMLParagraphAutoSpacing`, `AdjustTableLineHeightsToGridHeight` da grade em
  tabelas e `DoNotCaptureDrawObjsOnPage` do `compatibilityMode` 12 ou maior.
- **Nomes de estilo são NCName.** Um nome que começa com algarismo ("1", "10") invalida o ODT:
  o Editor escreve o primeiro caractere como `_31_` (o código dele entre `_`).
- **`fo:font-size` maior que zero.** Um tamanho 0 vindo do Word invalida o ODT.
- **Alterações controladas só no conteúdo.** `text:tracked-changes` não vale em `styles.xml`
  (cabeçalhos e rodapés).
- **ODF anterior ao 1.3:** cada `draw:id` precisa do `xml:id` que o 1.3 exige.
- **Arquivo em ODF 1.4:** o `office:version` continua 1.4.

### O que não tem equivalente

- **Notas de fim.** No Writer elas vão para uma página própria depois do texto. No Word ficam
  logo depois do texto. Um documento com notas de fim muda de número de páginas entre os
  formatos.
- **Bordas que dobram.** Um ODT que não diz `collapsing` desenha duas linhas entre as células.
  O DOCX desenha uma só. Ao converter, o Editor soma as duas larguras na borda interna, o que
  dá a mesma espessura. A linha dupla, porém, cai na grade de pixels de outro jeito, e a
  aparência ainda difere um pouco em tabelas longas.
- **Uma cor de página por estilo.** Um ODT com páginas de cores diferentes fica com a cor da
  última no DOCX.
- **Margem interna da página.** O ODT aceita `fo:padding` de qualquer tamanho entre a borda da
  página e o texto. O Word limita essa distância a 31 pt.
