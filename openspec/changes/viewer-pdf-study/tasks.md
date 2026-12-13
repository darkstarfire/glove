# Tarefas

## 1. Medição antes do código

- [x] 1.1 PDF de teste gerado pelo próprio teste (texto conhecido em 3 páginas) e funções que chamam `pdftotext`, `pdfinfo` e `pdftoppm` como juízes
- [x] 1.2 Medida de partida anotada (feita em 13/12/2026: 331–2254 ms por página com o `pdftoppm`; ver `resources.md`)
- [x] 1.3 Roteiro da sessão oculta para o Visualizador: abrir o PDF, zoom por passos, rolar, medir preparo e tempo dos ladrilhos

## 2. Motor e zoom (etapa publicável)

- [x] 2.1 `pdf/ffi.rs`: carregar poppler-glib, cairo, glib; abrir, páginas, tamanho, desenhar
- [x] 2.2 `pdf/engine.rs`: linha de execução do documento, pedidos com prioridade e geração, ladrilhos
- [x] 2.3 `pdf/reader.rs`: rolagem contínua, ladrilhos por `draw_sprite`, memória com teto, fundo em escala baixa
- [x] 2.4 Zoom: esticar o que há, pedir o nítido quando parar, ponto do ponteiro fixo, sem limite de dpi
- [x] 2.5 Miniaturas, ir para a página, ajustar à largura e à página, título com página atual
- [x] 2.6 Caminho antigo quando a biblioteca falta; dependência no pacote
- [x] 2.7 Verificação: teste de nitidez contra o `pdftoppm`; sessão oculta com os tempos; capturas nos 4 temas; publicar

## 3. Texto (etapa publicável)

- [x] 3.1 Texto e caixas por página; linhas e palavras (`pdf/model.rs`)
- [x] 3.2 Seleção por arrasto, palavra e linha; copiar; realce pela GPU
- [x] 3.3 Busca no documento com achados marcados e próximo/anterior
- [x] 3.4 Sumário do PDF na barra lateral; links internos e externos
- [x] 3.5 Verificação: texto copiado e busca contra o `pdftotext`; publicar

## 4. Marcações, comentários e gravação (etapa publicável)

- [x] 4.1 Ler as anotações do PDF; modelo e conversão de coordenadas com teste
- [x] 4.2 Barra da seleção: seis cores, outra cor, sublinhar, riscar, comentar; última cor lembrada; modo marca-texto
- [x] 4.3 Clicar numa marcação: trocar cor, comentar, apagar
- [x] 4.4 Caixa de comentário; nota solta; ícone e texto ao passar o mouse
- [x] 4.5 Gravação automática por temporário + `rename`; arquivo mudado por fora; salvar uma cópia
- [x] 4.6 Verificação: criar, gravar, reabrir e conferir; bytes do original; `pdfinfo`/`pdftotext`; cor no pixel pelo `pdftoppm`; original intacto na falha; publicar

## 5. Caderno, marcadores e lugar (etapa publicável)

- [ ] 5.1 `pdf/store.rs`: arquivo por livro (marcadores, lugar, zoom, cor da página, vocabulário)
- [ ] 5.2 Marcador de página; reabrir no lugar; progresso
- [ ] 5.3 Painel do caderno: lista por página, filtros, ir ao lugar, apagar
- [ ] 5.4 Exportar em Markdown e texto
- [ ] 5.5 Verificação: teste da exportação e do arquivo por livro; publicar

## 6. Consulta e cor da página (etapa publicável)

- [ ] 6.1 Dicionário: módulo `dict` público, cartão de definição, vocabulário
- [ ] 6.2 Tradução com concordância na primeira vez; Wikipédia
- [ ] 6.3 Cor da página: branca, sépia, noite
- [ ] 6.4 Dicionários na lista de pacotes da ISO
- [ ] 6.5 Verificação: teste da concordância (nada sai sem ela), da busca de palavra flexionada e das cores; publicar

## 7. Fechamento

- [ ] 7.1 Teste de 0 pixels na CPU nas peças novas; anotar a exceção dos ladrilhos na spec `gpu-drawing`
- [ ] 7.2 Traduções em `locales/en.po`; testes do glove-view, glove-dictionary e glove-i18n
- [ ] 7.3 Capturas nos 4 temas e bateria de desempenho anotada
- [ ] 7.4 PLANO, publicar, acompanhar a CI e arquivar a change
