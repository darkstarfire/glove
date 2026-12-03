# Recursos de referência: ODT e DOCX

O que consultar para implementar e verificar `office-documents`. Normas e notas da Microsoft são a
fonte da verdade; o LibreOffice é a referência executável (o que ele faz com cada elemento, e
como o Word se comporta, segundo os testes dele). Na tarefa 7.3 esta lista vai para
`docs/office-formats/REFERENCES.md`, para as próximas fases.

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
