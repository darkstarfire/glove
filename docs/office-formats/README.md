# Conformidade ODT e DOCX: como medir

O `office-conformance` mede se os arquivos que o Editor grava abrem e se parecem no LibreOffice.
Também passa cada arquivo pelos validadores dos dois formatos. O Word não entra na medição.

É uma ferramenta de desenvolvimento: um exemplo do Cargo, que a compilação normal
(`cargo build --release`, pacotes, ISO) não inclui. Nada aqui pede `sudo`, e o Editor não usa
nada disto quando roda.

## Antes da primeira vez

Rode da raiz do repositório:

```sh
# compila a ferramenta (e o Editor junto)
CARGO_BUILD_JOBS=4 nice -n 19 cargo build --release -p glove-edit --example office-conformance

cd crates/editor
T=../../target/release/examples/office-conformance

$T setup   # baixa os validadores (versão e SHA-256 fixos) para ~/.cache/glove/tools
$T tools   # mostra o que está pronto
$T fetch   # baixa o corpus de crates/editor/tests/corpus.toml para ~/.cache/glove/docs-corpus
```

Para isso você precisa de:

- LibreOffice (`soffice`), `pdftoppm` e `pdftotext` (poppler) e `compare` (ImageMagick);
- Java, para o ODF Validator;
- o `setup` instala o .NET do OOXML-Validator na pasta do usuário.

Os documentos próprios ficam em `crates/editor/tests/docs/`, feitos a partir de
`tests/docs/src/*.fodt`. Para refazê-los, rode `$T fixtures`.

## Comandos

Rode de `crates/editor`, com `T` como acima.

| Comando | O que faz |
|---|---|
| `$T run --format odt` | O Editor abre e grava cada ODT; depois julga e escreve o relatório |
| `$T run --format docx` | O mesmo para DOCX |
| `$T run --cross` | O Editor abre cada documento e grava no outro formato (ODT ↔ DOCX); julgam os validadores e a aparência |
| `$T run` (sem `--format`) | Linha de base pelo RTF, para comparar com o que havia antes |
| `$T convert entrada saída` | Grava um ODT como DOCX, ou o contrário, como o `run --cross` faz, para olhar um caso só |
| `$T validate arquivo...` | Valida arquivos soltos; `--original` aceita as extensões do programa que fez o arquivo |
| `$T compare a b` | Juiz semântico: as diferenças de texto, estrutura e propriedades |
| `$T visual a b` | Juiz visual: página a página, com relatório das páginas que diferem |

Opções do `run`:

- `--own` só os documentos próprios; `--corpus` só os do corpus (sem as duas, roda os dois);
- `--only texto` só os documentos cujo nome contém o texto;
- `--limit n` só os n primeiros;
- `--jobs n` quantos julgamentos ao mesmo tempo (`3` deixa a máquina usável).

Exemplo: `nice -n 19 $T run --format docx --own --only table --jobs 3`.

Uma execução completa leva de 10 a 25 minutos. Não abra a sessão de teste do Glove enquanto ela
roda.

## Como ler o relatório

O relatório fica em `target/office-conformance/report.md` e `report.html`, e não vai para o git.
O HTML mostra, lado a lado, as páginas que diferem: original, gravado e as diferenças em
vermelho.

O terminal termina com as metas, `met` ou `NOT MET`, e o relatório repete a tabela. Cada meta
corresponde a um juiz:

| Juiz | Passa quando |
|---|---|
| Validadores | O arquivo gravado não traz erro que o original não tenha. O mesmo erro em outra posição conta como do original. |
| Ida e volta | O ODT plano que o LibreOffice faz do gravado diz o mesmo que o do original: texto, estrutura e propriedades efetivas. |
| Aparência | Cada página do PDF do LibreOffice difere em até 1% dos pixels. Páginas cujo tamanho difere em até 2 pixels são comparadas na área comum. |
| Paginação | O PDF do próprio Editor quebra as páginas onde o do LibreOffice quebra: mesmo número de páginas, e cada página começa e termina com as mesmas palavras (entre as que os dois desenham). |
| Tempo | O documento de 100 páginas abre em até 2 s e grava em até 1 s. |

No modo `--cross`, só valem os validadores e a aparência. A seção de falhas por recurso se
chama "Between formats".

Um original que o Editor recusa por estar danificado (XML malformado, aninhamento além do
limite) aparece na tabela, mas não entra em nenhuma meta: nada foi gravado.

Abaixo das metas vêm:

- **as falhas por recurso**: a etiqueta de cada documento, quantos falham e a proporção. Os
  piores aparecem primeiro e mostram onde trabalhar;
- **a tabela dos documentos**: o resultado de cada juiz e as notas, como "o Editor não abriu" e
  os erros do validador;
- **os detalhes**: para cada documento que falha, os erros novos do validador, as diferenças
  semânticas e as páginas.

Para investigar um caso, pegue o arquivo gravado em `target/office-conformance/work/saved/`. Os
nomes `dNNNN` seguem a ordem do relatório. Depois use `compare` e `visual` contra o original.

## Resultados guardados

- `baseline.md`: a linha de base pelo RTF;
- `odt.md` e `docx.md`: a conformidade de cada formato;
- `cross.md`: entre formatos;
- `report.md`: o relatório final da mudança, com todas as metas e o desempenho;
- `REFERENCES.md`: normas, validadores e o que se aprendeu.
