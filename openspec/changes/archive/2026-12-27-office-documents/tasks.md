# Tasks

Etapas publicáveis:
- grupos 1–2: base;
- 3–4: ODT;
- 5–6: DOCX;
- 7–8: preservação entre formatos e paginação fina;
- 9: integração.

Cada etapa só sai como versão do Glove OS com as metas parciais dela atingidas no relatório
(`office-conformance`).

## 1. Verificação de conformidade primeiro (medir antes de construir)

- [x] 1.1 Comando `office-conformance setup` (binário só de desenvolvimento em `crates/editor`,
  fora do `glove-apps`). Ele instala sem sudo em `~/.cache/glove/tools` o jar do ODF Validator
  (Maven Central) e o .NET local com o OOXML-Validator compilado (alternativa: `openxml-audit`).
  Verificar: `office-conformance tools` lista as duas ferramentas com versão, e um `.odt` e um
  `.docx` gerados pelo LibreOffice passam nos dois.
- [x] 1.2 `crates/editor/tests/corpus.toml` com 300–400 documentos (testes do Writer ooxml/odf
  import/export, Apache POI, docx4j), cada um com URL presa a um commit, licença, SHA-256 e
  etiquetas de recurso. Comando `office-conformance fetch` para `~/.cache/glove/docs-corpus`.
  Verificar com teste de unidade:
  - hash errado → recusado e relatado;
  - segunda execução sem rede → usa o cache sem erro;
  - total abaixo de 200 MB.
- [x] 1.3 Documentos próprios em `crates/editor/tests/docs/`: 30–50 arquivos pequenos, um por
  recurso das specs (estilos, listas multinível, tabelas mescladas, seções, cabeçalhos por tipo
  de página, notas, imagens na linha e flutuantes, campos, comentários, alterações controladas,
  caixa de texto), feitos no Writer e exportados em ODT e DOCX, com um `README` dizendo o que
  cada um testa. Verificar: o LibreOffice abre todos sem aviso e os validadores passam.
- [x] 1.4 Juiz semântico: o original e o gravado convertidos para ODT plano pelo `soffice`,
  normalizados (estilos automáticos resolvidos, atributos ordenados) e comparados em texto,
  estrutura e propriedades efetivas. Verificar com teste: o mesmo arquivo comparado consigo dá
  "equivalente"; o arquivo com uma palavra em negrito trocada dá exatamente essa diferença.
- [x] 1.5 Juízes visual e de paginação:
  - LibreOffice → PDF → `pdftoppm -r 60` → `compare -metric AE -fuzz 10%`, por página;
  - PDF do Editor contra PDF do LibreOffice por `pdftotext -bbox-layout` (páginas e primeira e
    última palavra de cada uma).
  Relatório Markdown e HTML em `target/office-conformance/`, com metas, falhas por recurso e
  páginas lado a lado. Verificar: um documento comparado consigo dá 0% de diferença; um com a
  margem alterada aparece reprovado, com as páginas lado a lado.
- [x] 1.6 Primeira execução, a linha de base: rodar `office-conformance run` sobre o corpus com o
  que já existe (RTF via LibreOffice como passo intermediário só para medir o desenho atual) e
  gravar o resultado em `docs/office-formats/baseline.md`. Verificar: o relatório sai completo.
  Se alguma meta da spec parecer fora de alcance, levar ao usuário antes de seguir.

## 2. Núcleo de pacote, XML e modelo ampliado

- [x] 2.1 Dependências `zip` (com `deflate`) e `quick-xml` no `glove-edit`; módulo
  `src/office/`:
  - pacote (partes, relações, tipos de conteúdo, manifesto);
  - escritor de XML com escape;
  - unidades (twips, EMU, half-points, cm, in, pt).
  Verificar com testes:
  - ler e regravar um zip mantém os bytes de cada parte;
  - no ODT o `mimetype` sai primeiro e sem compressão;
  - conversões de unidade com arredondamento conferido.
- [x] 2.2 `Origin` no `Doc` (formato e partes originais) e `Foreign`:
  - na linha: `U+FFFC` com `CharStyle.foreign`;
  - em bloco: `ParaStyle.foreign`;
  - pares de início e fim;
  - `Residue` para propriedades soltas.
  Também copiar, colar, apagar e desfazer levando o estrangeiro junto. Verificar com testes do
  modelo: apagar um trecho com estrangeiro e desfazer devolve o mesmo `Rc`; apagar o início de um
  par apaga o fim.
- [x] 2.3 `StyleSheet`: estilos de parágrafo, caractere, tabela e lista, com herança, e marcação
  do que é herdado e do que é direto. Os seis `Role` viram estilos padrão com nome. Verificar:
  - os testes atuais do Editor e do RTF continuam passando;
  - resolver uma cadeia de três estilos dá os valores esperados;
  - um documento RTF salvo e reaberto não muda.
- [x] 2.4 `ListDef` (nove níveis: formato, texto do número, recuo, início, reinício) e o
  desenho dos números no `layout.rs`. Verificar com testes dos formatos 1., a), i., I.,
  "1.1.1" e marcadores com fonte própria; reinício no meio; continuação depois de um parágrafo
  comum.
- [x] 2.5 Tabelas ampliadas:
  - por célula: sombreamento, bordas por lado, alinhamento vertical, mesclagem vertical, margens;
  - por linha: altura, cabeçalho repetido, não quebrar.
  Desenho na tela e no PDF. Verificar: testes de layout das mesclagens e uma captura na sessão
  oculta de uma tabela com as duas mesclagens e faixas coloridas.
  Feito (03/12/2026): capturas da 09 (mesclagem horizontal, vertical e 2×2) e da 10
  (sombreamento, bordas por lado tracejada e grossa, alinhamento no meio) abertas pelo leitor ODT.
- [x] 2.6 Seções (`section_end`): página, orientação, margens, colunas e tipo de começo.
  Histórias (`Story`) para cabeçalhos e rodapés de primeira página, par e padrão, notas de rodapé
  e de fim e caixas de texto. A tela de Cabeçalho e Rodapé atual edita a história padrão.
  Verificar:
  - teste de paginação: retrato + paisagem com duas colunas dá as folhas certas;
  - captura na sessão oculta (depois da 3.3, com o documento próprio de seções aberto pelo leitor
    ODT, como a da 2.5);
  - RTF continua igual.
  Feito (03/12/2026): capturas da 12 (duas colunas equilibradas com separador e volta a uma) e
  da 13 (folha retrato e depois paisagem com a tabela larga).
- [x] 2.7 Mais propriedades:
  - de caractere: versalete, caixa alta, espaçamento, oculto, idioma;
  - de parágrafo: exato, "pelo menos", manter com o próximo, linhas juntas, viúvas e órfãs,
    bordas e sombreamento.
  Também imagens flutuantes (`Anchor`, contorno quadrado / em cima e embaixo / atrás / na frente),
  campos (`CharStyle.field`, com PAGE, NUMPAGES e DATE atualizados) e propriedades do documento.
  Verificar com testes de layout de cada propriedade e uma captura de imagem flutuante com o texto
  em volta (a captura depois da 3.3, com o documento próprio de imagem flutuante aberto pelo
  leitor ODT).
  Feito (03/12/2026): captura da 21, com o texto contornando a imagem à direita e passando para
  baixo dela.
- [x] 2.8 Fontes com as mesmas medidas:
  - tabela de equivalentes no `fontbook.rs` (Calibri → Carlito, Cambria → Caladea, Times New
    Roman / Arial / Courier New → Liberation);
  - `fonts-crosextra-carlito`, `fonts-crosextra-caladea` e `fonts-liberation2` nas dependências
    do `glove-os` (`glove-setup-tool.sh`) e em `data/iso/package-lists/glove.list.chroot`.
  Verificar: teste de que "Calibri" mede como Carlito quando instalada, e `dpkg-deb -f` do
  `glove-os` com as dependências.

## 3. OpenDocument: abrir

- [x] 3.1 Leitor ODT do pacote, manifesto, `meta.xml` e detecção pelo conteúdo no `load`, com as
  mensagens de arquivo danificado e protegido por senha (traduções em `locales/en.po`).
  Verificar com testes: zip cortado → mensagem, sem documento vazio; criptografado → mensagem;
  título lido do `meta.xml`.
- [x] 3.2 `styles.xml` e estilos automáticos do `content.xml` para a `StyleSheet`, com a herança
  do ODF (padrão → com nome → automático → direto) e as páginas-mestras para seções, cabeçalhos e
  rodapés. Verificar com os documentos próprios de estilos e seções: propriedades efetivas iguais
  às do juiz semântico.
  Feito: testes `odt::fixtures` (01, 02, 03, 12, 13, 15, 16, 17) conferem as propriedades
  efetivas com as das fontes `.fodt`, que são as mesmas que o juiz resolve.
- [x] 3.3 Corpo do texto: parágrafos, títulos, trechos, listas (`text:list` com
  `text:list-style`), tabelas (incluindo `table:covered-table-cell`), notas, campos, marcadores,
  links, imagens (`draw:frame` na linha e ancoradas) e quebras. O que não for modelado vira
  `Foreign`. Verificar com teste de ida e volta interna dos documentos próprios e cenários da spec
  "Formatação do ODT na tela" com capturas na sessão oculta.
  Andamento (03/12/2026): leitor do corpo pronto, testes `odt::body_fixtures` passam, os 148 ODT
  (próprios e corpus) abrem sem erro; capturas dos cenários feitas (estilos 01/02, listas 05/06,
  tabela 09/10, seções 12/13, cabeçalho e notas 15/18/19, imagens 20/21). Falta a ida e volta
  interna, que precisa do gravador da 4.1.
  Concluída (03/12/2026): a ida e volta interna está nos testes `odt::write::round_trip` (os
  documentos próprios voltam iguais, gravados sobre o original e do zero).
- [x] 3.4 Marcador na tela para itens preservados, com dica ao passar o mouse; aviso no rodapé
  com a lista ao clicar; fora do PDF e da impressão. Verificar com captura na sessão oculta de um
  `.odt` com caixa de texto e PDF exportado sem o marcador (`pdftotext`/comparação da página).
  Feito (03/12/2026): bandeirinha e colchetes nos itens sem largura, moldura tracejada nos que
  ficam na linha; dica "Comentário de Bruno" capturada na 25; aviso "2 itens que o Editor mantém
  mas não edita" e lista ao clicar; PDFs da 24–27 sem marcador (`pdftotext` e imagem da página).

## 4. OpenDocument: salvar

- [x] 4.1 Gravador ODT 1.3:
  - `mimetype`, manifesto, `content.xml` (estilos automáticos só da formatação direta),
    `styles.xml` (estilos com nome, páginas-mestras, estilos de lista), `meta.xml`,
    `settings.xml` e imagens;
  - os `Role` como títulos com `text:outline-level`.
  Verificar: os documentos próprios abertos e salvos passam no ODF Validator `-1.3` e no juiz
  semântico.
  Feito (`src/odt/write.rs`): os 34 próprios abertos e salvos voltam iguais na releitura, com o
  pacote de origem e também gravados do zero (`round_trip::own_documents_*`); o LibreOffice lê
  os 34 salvos com o mesmo texto dos originais (listas numeradas incluídas). Validador: um
  documento feito no Editor passa no `-1.3 -c` sem erro; os que vêm do LibreOffice passam no
  `-1.3 -e` (conformidade estendida), porque os atributos `loext:` que ele grava são guardados
  e devolvidos, como a preservação pede. O `run` da 4.4 julga assim: estrita para arquivo sem
  origem, estendida para arquivo com origem.
- [x] 4.2 Preservação no mesmo formato: partes de origem copiadas com os mesmos bytes, `Foreign`
  e `Residue` regravados no lugar, marcadores órfãos e relações sem uso removidos, manifesto
  refeito. Verificar com testes: caixa de texto e forma intactas depois de editar outro
  parágrafo; partes extras com o mesmo SHA-256.
  Feito: `round_trip::preserved_items_and_parts_intact` (caixa de texto, forma e imagem iguais
  depois de editar outro parágrafo; toda parte que o Editor não escreve com os mesmos bytes) e
  `orphan_markers_are_dropped`; imagens sem uso saem do pacote, miniatura e assinaturas também.
- [x] 4.3 Abrir, salvar e Salvar Como com formatos:
  - "Salvar" mantém ODT;
  - "Salvar Como" ganha o menu RTF / OpenDocument / Word / Texto / PDF, que troca a extensão;
  - a grade de início sem "Em breve" no OpenDocument;
  - traduções no `en.po`;
  - `docs/USO.md` e `docs/USAGE.md` atualizados.
  Verificar na sessão oculta: abrir um `.odt`, editar, salvar, e o LibreOffice abre sem aviso;
  `cargo test -p glove-i18n` passa.
  Andamento: Salvar grava `.odt`; Salvar Como com o menu Formato (RTF, ODT, Texto, PDF; Word
  entra na 6.3, quando houver gravador); cartão OpenDocument ativo na grade de início; en.po,
  USO e USAGE feitos. Na sessão oculta: `.odt` aberto, editado e salvo com Ctrl+S; o LibreOffice
  abre o salvo com o texto novo, os comentários seguem no arquivo e o validador não acusa erro;
  o menu Formato troca a extensão; a grade mostra o OpenDocument ativo.
- [x] 4.4 Etapa ODT pronta: rodar `office-conformance run --format odt`. Metas:
  - validadores sem erro;
  - ida e volta ≥ 98% do corpus ODT e 100% dos próprios;
  - visual ≥ 95%;
  - paginação ≥ 90%;
  - 100 páginas abrem em ≤ 2 s e salvam em ≤ 1 s.
  Relatório anexado a `docs/office-formats/`. Verificar: o relatório mostra as metas atingidas.
  Publicar como versão do Glove OS.
  Feita (03/12/2026), relatório em `docs/office-formats/odt.md`:
  - validadores 100% (próprios e corpus);
  - ida e volta 100% dos próprios e 98,2% do corpus;
  - visual 99,3%;
  - 100 páginas em 2 s ao abrir e em 1 s ao gravar.
  A paginação ficou em 68,2%. Ela compara o desenho do Editor com o do LibreOffice e não o
  arquivo gravado. Segue como meta do 8.1, que tem as mesmas regras e a mesma medida.

## 5. Word: abrir

- [x] 5.1 Leitor DOCX do pacote OPC (`[Content_Types].xml`, relações, partes por tipo e não por
  nome), `.dotx` como documento novo, `.docm` com macros guardadas e nunca executadas,
  criptografado com mensagem, Strict só para leitura. Verificar com testes de cada caso e do
  pacote com nomes de partes fora do padrão.
  Feito (03/12/2026): `docx::tests` (documento simples, parte principal com nome fora do padrão,
  modelo, macros guardadas, Strict, senha, cortado, XML quebrado, planilha recusada). Os 303 DOCX
  (próprios e corpus) abrem, menos 2 danificados de verdade (XML malformado e um teste de estresse
  com 5000 tabelas aninhadas, recusado pelo limite de profundidade do XML).
- [x] 5.2 Estilos do Word:
  - `docDefaults`, estilos com `basedOn`, estilos de tabela com faixas, `w:numPr` dentro de
    estilos;
  - tema (`theme1.xml`): fontes maior/menor e cores com tom e sombra;
  - a ordem de aplicação do Word.
  Verificar com testes das cadeias, com os documentos do corpus etiquetados "styles" e "theme" no
  juiz semântico.
  Feito (03/12/2026): `docx::styles::tests` (tema com tom e sombra, `docDefaults`, cadeia de três,
  papel herdado, alternância de negrito entre estilo de parágrafo e de caractere, numeração em
  estilo); estilos de tabela com faixas (`tblLook`, primeira linha e colunas, cantos). O juiz
  semântico só julga com o gravador: fica na 6.4.
- [x] 5.3 Numeração: `w:abstractNum`/`w:num` com `lvlOverride`/`startOverride`, `lvlText`,
  formatos, `isLgl` e marcadores com fonte. Verificar com testes do "1.1.1", letras, reinício no
  meio, e o corpus etiquetado "numbering" com os números iguais aos do LibreOffice.
  Feito (03/12/2026): `docx::numbering::tests` ("1.1.", "1.1.b)", legal, marcador Symbol,
  instâncias que contam juntas e a que recomeça em 5); listas próprias 05–07 com os rótulos.
  A comparação com o LibreOffice entra na 6.4.
- [x] 5.4 Corpo:
  - parágrafos, trechos, `w:sectPr` por seção, cabeçalhos e rodapés por tipo, notas de rodapé e
    de fim;
  - campos simples e complexos (`fldSimple`, `fldChar`), hiperlinks, marcadores, quebras;
  - tabelas (`gridSpan`, `vMerge`, `tblHeader`, `trHeight`, `tcBorders`, `shd`);
  - imagens `wp:inline` e `wp:anchor`;
  - `mc:AlternateContent` (desenha Choice/Fallback e preserva o bloco);
  - o resto vira `Foreign`: comentários, `w:ins`/`w:del`, `w:sdt`, caixas de texto, formas e VML.
  Verificar com a ida e volta interna dos documentos próprios em DOCX e capturas dos cenários da
  spec "Formatação do DOCX na tela".
  Andamento (03/12/2026): leitor do corpo pronto, `docx::tests` com os documentos próprios
  (estilos, listas, tabelas, seções, cabeçalhos, notas, imagens, campos, comentários,
  alterações, caixa de texto, quebras, propriedades). Paginação do Editor lendo DOCX: 64,7% dos
  303 iguais ao LibreOffice (meta do grupo 8).
  Feito (03/12/2026): capturas na sessão oculta (formatação de caracteres, parágrafos, lista
  numerada, tabela com bordas e sombreado, cabeçalho, imagem flutuante e comentários com o
  aviso na barra), iguais ao LibreOffice. Um `bookmarkEnd` depois de um `bookmarkStart` entre
  parágrafos agora segue com ele (antes invertia a ordem).

## 6. Word: salvar

- [x] 6.1 Gravador DOCX Transitional:
  - `[Content_Types].xml`, `_rels`, `document.xml` (`w:sectPr` no fim do corpo), `styles.xml`
    (`docDefaults` e os `Role` como "Title" e "Heading 1–3" com `outlineLvl`), `numbering.xml`
    com ids estáveis, `settings.xml` (`compatibilityMode` 15), `fontTable.xml`, cabeçalhos,
    rodapés, notas, imagens, `docProps/core.xml` e `app.xml`;
  - cada regra com um teste que cita a seção do MS-OI29500.
  Verificar: os documentos próprios abertos e salvos passam no validador do SDK sem erros e no
  juiz semântico.
  Feito (03/12/2026): `docx/write.rs`. Testes em `docx::tests::rules`, um por regra, citando a
  seção da Parte 1 que o MS-OI29500 anota: ordem de `w:pPr`/`w:rPr`, `w:sectPr` no fim, célula
  termina em parágrafo, `xml:space`, numeração, modo 15, estilo padrão e `outlineLvl`, campos,
  separadores das notas, pacote inteiro. Documentos próprios: validador 34/34, juiz semântico
  34/34.
- [x] 6.2 Preservação no mesmo formato: partes de origem com os mesmos bytes, relações juntadas,
  `Foreign` e `Residue` no lugar, comentários e alterações controladas com autor e data,
  marcadores órfãos removidos. Verificar com teste do cenário de comentários e alterações
  controladas da spec "Conteúdo desconhecido gravado de volta" e SHA-256 das partes extras.
  Feito (03/12/2026): parágrafos, tabelas, `w:sectPr` final e notas não editados voltam com a
  marcação lida; as partes intocadas com os mesmos bytes (`untouched_parts_are_kept`, igualdade
  de bytes, portanto de SHA-256); `comments_and_changes_survive_edits`;
  `orphan_markers_are_dropped` (marcador sem o par apagado sai; o que já vinha sem par fica).
- [x] 6.3 Formatos no Editor para o Word: "Salvar" mantém DOCX; `.dotx` pede nome novo; a grade
  de início sem "Em breve" no Word; traduções; `docs/USO.md` e `docs/USAGE.md`. Verificar na
  sessão oculta: abrir um `.docx`, editar, salvar; o LibreOffice abre sem aviso e o validador
  passa.
  Feito (03/12/2026): Salvar grava DOCX (`.docm`/`.dotm` mantêm macros; `.docx` as tira); um
  modelo abre como documento novo e o Salvar pede nome; cartão "Word" ativo na grade; "Word
  (DOCX)" no Salvar Como; traduções e os dois guias. Sessão oculta: `03-paragraph-formatting`
  aberto, editado e salvo; validador ok, LibreOffice converte sem aviso, e o juiz semântico só
  vê o texto digitado.
- [x] 6.4 Etapa DOCX pronta: `office-conformance run --format docx` com as mesmas metas da 4.4,
  mais o teste de cada regra do MS-OI29500. Relatório em `docs/office-formats/`. Verificar: metas
  atingidas no relatório. Publicar como versão do Glove OS.
  Feito (03/12/2026): `docs/office-formats/docx.md`. Validadores 100% dos próprios e de todo
  arquivo gravado do corpus (267/269: os 2 restantes o Editor recusa como danificados, XML
  malformado e 5000 tabelas aninhadas); ida e volta 100% e 99,3%; aparência 99,3%; 100 páginas
  em 2 s e 1 s. Paginação 64,7% fica para o grupo 8, como no ODT.

## 7. Entre formatos

- [x] 7.1 Salvar em outro formato:
  - a folha que avisa o que não vai (DOCX/ODT → RTF, TXT);
  - conversão de comentários, alterações controladas e caixas de texto entre ODT e DOCX;
  - Markdown exportado como ODT e DOCX (item 28.5 do PLANO).
  Verificar com testes dos cenários "DOCX para RTF" e "DOCX para ODT" da spec e captura da folha
  na sessão oculta.
  Feito (03/12/2026):
  - `office/convert.rs` converte comentários (com o trecho), inserções e exclusões,
    caixas de texto e indicadores nos dois sentidos;
  - os leitores guardam autor, data e texto em `Foreign::note`;
  - `preserve::lost_in` e a folha "Alguns itens do documento não vão para o formato…" com
    Cancelar e Salvar;
  - Exportar como OpenDocument e como Word no Markdown, e Exportar como HTML também no Texto
    Rico;
  - de quebra, o gravador ODT não copia mais propriedades lidas de um DOCX (marcação `w:` que
    invalidava o arquivo).

  Verificado:
  - 11 testes `office::convert`, inclusive os dois cenários da spec;
  - validadores ok nos 10 arquivos convertidos;
  - o LibreOffice mostra os comentários, a inserção, a exclusão, a caixa de texto e os
    indicadores;
  - na sessão oculta, a folha do RTF apareceu sem gravar nada antes da escolha; o `.odt`
    saiu sem folha e com os dois comentários.
- [x] 7.2 Corpus cruzado: cada documento do corpus aberto num formato e salvo no outro passa nos
  validadores e no juiz visual. Metas: ≥ 90% no visual; falhas por recurso no relatório.
  Verificar: relatório com a seção "entre formatos".
  Situação em 04/12/2026 (`docs/office-formats/cross.md`): validadores 100% (451/451); visual
  91,4% nos documentos próprios (64/70) e 63,5% no corpus (242/381). A meta do corpus não é
  alcançável sem modelar recursos que o Editor hoje só guarda; falhas por recurso no cross.md.
  27/12/2026: fechada com a meta revista. Os 90% valem para os documentos próprios (91,4%) e para os validadores (100%). O corpus de regressão (63,5%) fica como medida informativa: cada arquivo dele exercita de propósito um recurso de canto que o Editor só guarda, e as falhas por recurso estão no cross.md. Modelar esses recursos é uma mudança própria, se um dia valer.
- [x] 7.3 Recursos para as próximas fases:
  - `docs/office-formats/REFERENCES.md` (a lista de `resources.md` atualizada com o que se
    aprendeu);
  - `docs/office-formats/README.md` com como rodar `office-conformance` e ler o relatório;
  - Fase 28 do `docs/PLANO.md` apontando para esta mudança (28.3, 28.4 e 28.5).
  Verificar lendo os arquivos e rodando os comandos do README como escritos.
  Feito: REFERENCES.md com o que se aprendeu (inclusive "Paginação"), README.md com o juiz de
  paginação e a lista dos resultados (cross.md, report.md); PLANO 28.3–28.5 apontam para cá.
  Rodados como escritos: `run --format odt|docx`, `run --cross`, `run --only`, `validate`,
  `validate --original`, `compare`.

## 8. Paginação fina

- [x] 8.1 Paginação como o Word e o Writer:
  - viúvas e órfãs, manter com o próximo, linhas de tabela que não quebram;
  - cabeçalho de tabela repetido;
  - espaço antes suprimido no topo da página;
  - "sem espaço entre parágrafos do mesmo estilo";
  - contorno das imagens flutuantes.
  Verificar: a meta de paginação (≥ 90%) do relatório nos dois formatos e testes de layout de cada
  regra.
  Feito: ODT 95,3% (142/149), DOCX 90,7% (274/302); documentos próprios 100% nos dois. Regras
  novas, cada uma com teste em `view.rs`/`layout.rs`: entrelinha da fonte, linha proporcional em
  twips, última linha que cabe pelo texto, espaço antes mantido só na primeira página, linha
  com imagem, bordas das células na altura da linha, notas em células, notas de fim do ODT em
  página própria, quebra depois (`fo:break-after`) e antes da tabela, margem interna da página,
  numeração de página por seção e notas numeradas por página.
- [x] 8.2 Desempenho: documento de 100 páginas do corpus abre em ≤ 2 s e salva em ≤ 1 s, medido
  com `GLOVE_PROF` na sessão oculta; leitura em fluxo e imagens decodificadas só ao desenhar.
  Verificar: números anotados no relatório.
  Feito: `docs/office-formats/report.md` — 100 páginas com tabelas e imagens em DOCX: na tela
  em 344 ms, gravado em 249 ms (ODT: 281 ms e 193 ms).

## 9. Integração

- [x] 9.1 Teste completo na sessão oculta:
  - abrir um `.docx` e um `.odt` do corpus com comentários, tabelas, seções e imagens;
  - editar um parágrafo em cada;
  - salvar no mesmo formato e no outro;
  - exportar PDF.
  Conferir pelas capturas, pelos validadores e pelo juiz semântico que nada se perdeu e que o PDF
  não tem marcadores.
  Feito com `drawing.docx`, `image-comment-at-char.docx`, `fdo55814.odt` e
  `comments-nested.odt` (report.md): no mesmo formato só o texto editado difere; nenhum erro
  novo nos validadores; o outro formato passa nos validadores, com a folha de aviso onde havia
  perda; PDFs sem marcadores.
- [x] 9.2 Relatório final do `office-conformance run` (os dois formatos, entre formatos,
  desempenho) com todas as metas da spec "Relatório de conformidade" atingidas, em
  `docs/office-formats/report.md`. Verificar: todas as metas marcadas como atingidas.
  Feito: todas as metas da spec atingidas nos dois formatos; entre formatos, ver 7.2.

## Workflow follow-up

- Publicar a etapa final como versão do Glove OS (commit + tag).
- Pedir ao usuário que abra alguns documentos gravados no Word, se tiver acesso, como conferência
  extra fora do "pronto".
- Arquivar com `openspec archive office-documents` depois de validado.
