# Proposal

## Why

O Editor de Texto do Glove só abre e grava RTF e texto simples; um `.docx` ou `.odt` recebido por
e-mail ou da faculdade é recusado com "Salve o arquivo como RTF no outro programa". Para o Glove OS
servir como computador do dia a dia, o Editor precisa abrir, editar e salvar os dois formatos de
escritório que todo mundo usa, de modo que o arquivo volte para o Microsoft Word ou o LibreOffice
Writer com a formatação intacta. Isso já está no roteiro (itens 28.3 e 28.4 do `docs/PLANO.md`).

O usuário pediu "o mais perto de 100% de compatibilidade". Como não há Word nesta máquina, o
"pronto" precisa ser medido por critérios objetivos (normas, validadores oficiais, um corpus de
documentos reais e comparação com o LibreOffice), e esses recursos fazem parte da própria mudança.

## What Changes

- O Editor abre `.odt` (OpenDocument Text) e `.docx` (Office Open XML / Word) por conta própria,
  sem depender do LibreOffice instalado, e mostra o documento com a formatação: estilos com nome,
  fontes, cores, parágrafos, listas de vários níveis e formatos, tabelas (bordas, sombreamento,
  células mescladas nos dois sentidos), cabeçalhos e rodapés ricos (primeira página, pares e
  ímpares), notas de rodapé e de fim, imagens na linha e flutuantes, quebras de página e de seção,
  orientação e margens por seção, colunas, links, marcadores e campos comuns (página, total,
  data, sumário).
- "Salvar" grava no mesmo formato em que o documento foi aberto; "Salvar Como" oferece RTF, ODT,
  DOCX, TXT e PDF. Documentos novos de Texto Rico continuam em RTF, e a grade de início deixa de
  marcar OpenDocument e Word como "Em breve".
- **Preservação do que o Editor não desenha nem edita**: caixas de texto, formas, gráficos,
  comentários, controle de alterações, campos desconhecidos, controles de conteúdo, macros
  referenciadas, temas e partes extras do pacote ficam guardados e são gravados de volta como
  vieram. Na tela, aparece um marcador discreto no lugar e um aviso no rodapé da janela ("este
  documento tem N itens que o Editor mantém mas não edita").
- O modelo de documento do Editor cresce: estilos com nome e herança, listas com formatos de
  numeração, propriedades de tabela e de célula, seções, cabeçalhos e rodapés ricos, imagens
  flutuantes e propriedades do documento (título, autor).
- Um conjunto de verificação de conformidade, que também diz quando o trabalho está pronto:
  - validadores oficiais dos dois formatos;
  - um corpus de documentos de teste com hash fixo, num cache fora do git, mais documentos
    pequenos próprios dentro do repositório;
  - testes de ida e volta (abrir e salvar sem mexer);
  - comparação página a página entre o que o LibreOffice desenha do original e do arquivo gravado
    pelo Glove;
  - um relatório por documento.
- Os recursos de referência (normas ECMA-376/ISO 29500 e ODF 1.3/1.4, notas de implementação da
  Microsoft, validadores, corpus) ficam listados em `resources.md` nesta mudança, e depois em
  `docs/` para as próximas fases.

Fora do escopo:
- `.doc` binário, `.pages` e `.rtfd`.
- Documentos protegidos por senha.
- Executar macros.
- Gravar OOXML "Strict".
- Telas de edição novas para os recursos preservados, como editar uma caixa de texto ou aceitar
  uma alteração controlada.
- Edição em conjunto.

## Capabilities

### New Capabilities
- `documents/opendocument-text`: abrir e salvar `.odt` no Editor, com o que cada elemento do ODF
  vira no documento e volta ao arquivo.
- `documents/word-document`: abrir e salvar `.docx` no Editor, com as regras de compatibilidade do
  Word (modo de compatibilidade atual, notas de implementação da Microsoft).
- `documents/foreign-content`: o que o Editor faz com conteúdo que não desenha nem edita (guardar,
  marcar na tela, avisar e gravar de volta sem perda).
- `documents/format-conformance`: os critérios objetivos de compatibilidade (validadores, corpus,
  ida e volta, comparação com o LibreOffice, metas numéricas) e o relatório que diz se está pronto.

### Modified Capabilities
(nenhuma: ainda não há specs arquivadas do Editor)

## Impact

- **Código**:
  - `crates/editor`: novos módulos `odt/` e `docx/`, um núcleo comum de pacote zip e XML, e
    mudanças em `rich.rs`, `layout.rs`, `table.rs`, `view.rs` e `view/pdf.rs` para o modelo
    ampliado.
  - `main.rs`: abrir, salvar e Salvar Como com formatos, e a grade de início.
  - O RTF passa a usar o modelo ampliado onde couber.
- **Dependências novas** (crates Rust): um leitor/gravador de zip e um leitor de XML em fluxo
  (`zip`, `quick-xml`).
- **Ferramentas só de teste**, nunca em tempo de execução nem nos pacotes, instaladas sem sudo
  num cache do usuário:
  - LibreOffice em modo sem tela (já instalado);
  - ODF Validator (Java, já instalado);
  - validador do Open XML SDK (via .NET local);
  - `pdftoppm` e ImageMagick.
- **CI**: os testes com documentos do repositório rodam no `cargo test`; o corpus grande e a
  comparação com o LibreOffice rodam por um comando próprio, fora do CI de release.
- **Traduções**: as mensagens novas entram em `locales/en.po`.
- **Documentação**: `docs/USO.md` e `docs/USAGE.md` (formatos aceitos), Fase 28 do `docs/PLANO.md`.
