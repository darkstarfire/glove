# Linha de base da conformidade ODT/DOCX

Primeira execução de `office-conformance run` (tarefa 1.6 da mudança OpenSpec
`office-documents`), em 03/12/2026, antes de existir leitor ou escritor nativo.

## Como foi medido

O Editor ainda não abre ODT nem DOCX. Para medir o desenho atual, cada documento fez este
caminho:

1. o LibreOffice converte o original para RTF;
2. o Editor abre o RTF e o regrava (ida e volta do `rtf.rs`), e faz o PDF dele;
3. o LibreOffice converte o RTF regravado de volta para o formato original.

Depois os juízes comparam o original com o arquivo do passo 3:

- validadores: ODF Validator 0.13.0 (`-1.3 -c`) e OOXML-Validator 2.1.6 (Office 2019);
- juiz semântico: ODT plano normalizado;
- visual: `pdftoppm -r 60` e `compare -fuzz 10%`, aprovado com até 1% dos pixels diferentes
  por página;
- paginação: PDF do Editor contra PDF do LibreOffice, por `pdftotext -bbox-layout`.

Os documentos foram 451: 68 próprios (34 em ODT e 34 em DOCX) e 383 do corpus. Rodou com
`--jobs 3` em cerca de 25 minutos. O relatório completo fica em
`target/office-conformance/report.{md,html}` e não vai para o git.

## Resultado

| Meta | Alvo | Linha de base | Documentos |
|---|---|---|---|
| Validadores, documentos próprios | 100% | 1,5% | 1/68 |
| Validadores, corpus | 100% | 13,8% | 53/383 |
| Ida e volta equivalente, documentos próprios | 100% | 0,0% | 0/68 |
| Ida e volta equivalente, corpus | 98% | 0,0% | 0/383 |
| Mesma aparência no LibreOffice (≤1% por página) | 95% | 51,2% | 231/451 |
| Editor pagina como o LibreOffice | 90% | 58,3% | 263/451 |

Quantidade de páginas: 409 documentos saíram com o mesmo número de páginas e 40 com número
diferente. Em 2 documentos o LibreOffice não conseguiu fazer o RTF do original.

Por formato (aparência / paginação aprovadas):

| Formato | As duas | Só aparência | Só paginação | Nenhuma |
|---|---|---|---|---|
| DOCX (303) | 121 | 41 | 55 | 86 |
| ODT (148) | 49 | 20 | 38 | 41 |

Todos os recursos etiquetados no corpus têm pelo menos uma falha, porque nenhum documento
passa no juiz semântico.

## Por que os números estão assim

**Validadores.** Quase todos os erros vêm do LibreOffice, que gravou o arquivo final:

- ODT: `office:version`/`manifest:version` com o valor 1.4 (565 e 147 ocorrências), que o
  validador 0.13 não conhece;
- ODT: atributos e elementos `loext:` (584 e 147 ocorrências);
- DOCX: `w:docGrid w:charSpace="4294959103"`, um número negativo gravado sem sinal
  (248 ocorrências).

Nada disso mede o Editor. O escritor nativo grava ODF 1.3 estrito e OOXML sem esses
defeitos. Esta meta só passa a dizer algo quando o Editor gravar os arquivos (tarefas 4 e 6).

**Juiz semântico.** O RTF do Editor não carrega boa parte do que os documentos têm. Pela
contagem das diferenças, as maiores perdas são estas:

- nomes de estilo: tudo vira `Standard`, e Título, Corpo de texto e afins somem;
- idioma dos trechos: pt-BR vira en-US;
- páginas-mestras, cabeçalhos e rodapés por tipo de página;
- metadados (`dc:title`);
- listas definidas, campos, comentários, alterações controladas, caixas de texto e formas,
  que somem ou viram texto.

Contagem das linhas de diferença:

| Tipo | Ocorrências |
|---|---|
| format | 2179 |
| removed | 1420 |
| moved | 1115 |
| text | 690 |
| chars | 422 |
| added | 24 |

Era o esperado: o caminho por RTF não tem como preservar o que o modelo não guarda. Por isso
mesmo o modelo foi ampliado no grupo 2, com `Origin`, `Foreign` e `Residue`.

**Aparência e paginação.** Metade dos documentos já sai com a mesma cara e 58% com as mesmas
quebras de página, mesmo passando por RTF. As falhas se concentram em:

- seções com orientação e colunas;
- cabeçalhos de primeira página e de páginas pares;
- imagens flutuantes;
- tabelas mescladas;
- notas de fim;
- fontes trocadas (Calibri e Cambria sem as equivalentes métricas).

Essas falhas correspondem às tarefas 2.5 a 2.8.

## Alcance das metas

Nenhuma meta parece fora de alcance:

- as duas de validadores dependem só do escritor nativo;
- as de equivalência dependem da preservação, já desenhada (design 2);
- as de aparência e paginação partem de 51% e 58%, com causas conhecidas e tarefas
  marcadas para cada uma.

Quando o leitor e o escritor nativos existirem, o `run` passa a usá-los no lugar do RTF. As
execuções seguintes comparam o resultado com este arquivo.
