## Contexto

O editor tem de ser leve e rápido como o resto do Glove, e o glove-ui desenha tudo pela GPU. O
`TextBuffer` atual do kit (`ui/crates/ui/src/text.rs`) serve ao Editor de textos: ele tem um cursor e
o texto numa `String`, e o desfazer guarda as edições. O mide-ui guardava cópias do texto inteiro e
recusava arquivos de mais de 16 MB. Fontes de referência: veja o resources.md.

## Decisões

1. **Rope (`ropey`) no kit.** As edições custam O(log n), contar linhas e colunas é barato, e uma
   cópia do texto é barata para as threads de cores e de LSP. O desfazer guarda as edições
   (posição, texto removido, texto inserido) agrupadas por tempo e por tipo, como no mide
   (`Change` + `last_change`).
2. **Só as linhas visíveis.** A cada quadro, o `code_view` monta os comandos da GPU só das linhas na
   tela, mais uma margem. As linhas já moldadas (shaping) ficam num cache por (linha, versão), e
   rolar é mexer na transformação.
3. **Núcleo sem interface.** `crates/code/src/core/` tem o documento, o projeto, a sessão, a busca,
   as configurações e as edições de linhas, tudo testável sem janela. A interface fica em
   `crates/code/src/ui/`. É a mesma divisão do mide, o que permite trazer os arquivos dele.
4. **Uma instância.** O primeiro `gcode` escuta em `$XDG_RUNTIME_DIR/glove-code.sock`. Os
   seguintes mandam o pedido (pastas, arquivos, posição, `--wait`) em JSON por uma linha e saem, ou
   esperam a resposta "fechou" com `--wait`. Se o socket estiver morto, o gcode o apaga e abre a
   janela.
5. **Configurações:**
   - `~/.config/glove/code/settings.json` e `keymap.json`, com as chaves do Zed quando ele tem a
     opção, para dar para copiar trechos (vem do `settings_json.rs` do mide);
   - as Preferências gráficas gravam no mesmo arquivo;
   - importar do Zed (`~/.config/zed`) e do VS Code (`~/.config/Code/User/settings.json`, só as
     chaves equivalentes).
6. **Terminal integrado** com o emulador do glove-term, o mesmo do Terminal do Glove, num painel
   embaixo, com abas.

## Quem julga

- **`tools/code-bench`** (novo, tarefa 1.1), independente do app. Ele abre o gcode pelo
  `GLOVE_DEBUG_CTL` na sessão oculta, digita, rola e abre os arquivos do corpus, e lê os tempos que o
  app registra:
  - abrir a janela;
  - o preparo de cada quadro na CPU;
  - a memória, pelo `/proc/<pid>/status`;
  - os quadros desenhados parado.
- O **corpus** é gerado pela própria ferramenta: um arquivo de 1 milhão de linhas, um de 50 MB e um
  projeto falso de 5 mil arquivos.
- **Referência:** o VS Code no mesmo projeto e na mesma máquina, medido pelo usuário uma vez.
  O valor fica anotado na spec.
- O `tools/cpu-audit` continua sendo o juiz da regra de GPU.

## Riscos

- O shaping de linhas muito longas (JSON de uma linha, arquivo minificado) é o ponto caro. Acima de
  10 mil caracteres, a linha é moldada em pedaços e as cores ficam só no trecho visível.
- Mudar o kit afeta os outros apps. O `code_view` é um componente novo, e o `text_area` não muda.
