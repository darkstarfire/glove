**Nenhuma versão, tag ou publicação antes de as quatro fases estarem prontas** (decisão do usuário; vale sobre a
publicação por etapa do `openspec/config.yaml`). O trabalho fica separado da outra implementação em andamento.

**O que faltar no glove-ui é criado no glove-ui**, em qualquer fase, como peça geral e com teste no kit.

Escritas no teclado de verdade e gravação de firmware são sempre testes do usuário.

## 1. Preparação e medição

- [x] 1.0 Branch e worktree próprios, no Glove e no submódulo `ui/`, sem mudar o número da versão.
- [x] 1.1 `crates/keyboard` com o transporte separado do protocolo e um teclado simulado, com respostas do silakka54.
- [x] 1.2 Corpus de descrições e respostas inválidas (curtas, atrasadas, enormes, fora da matriz) e o teste de que
  nenhuma derruba nem trava.
- [x] 1.3 Conferência da tabela de códigos com as constantes do QMK, para as versões 5 e 6.
- [x] 1.4 Medidor do tempo de abertura e de troca de tecla.

## 2. Fase 1: teclas e camadas

- [x] 2.1 `glove-hid-id` e a regra do udev; instalação pelo `glove-setup-tool.sh` em todos os pacotes e na ISO.
- [x] 2.2 Achar teclados, conectar e desconectar ao vivo, thread com prazo e novas tentativas.
- [x] 2.3 Identificação, descrição (LZMA com limites), matriz, camadas, encoders e opções de montagem.
- [x] 2.4 Tabela de códigos, com os desconhecidos preservados.
- [x] 2.5 glove-ui: conferir tudo o que o editor precisa e completar o que falta, a começar pelo giro nas formas da
  GPU, nas letras e no clique, com testes no kit.
- [x] 2.6 Aba "Teclados Customizados" e janela do editor, só com o glove-ui.
- [x] 2.7 Desenho do teclado na GPU, com giro e tamanhos; camadas; legendas pelo layout ativo.
- [x] 2.8 Paleta com grupos e busca; trocar, reler e Desfazer.
- [x] 2.9 Arquivo `.glovekbd`: cópia automática, salvar, comparar e restaurar.
- [x] 2.10 Ajuda (pt e en) e traduções.
- [x] 2.11 Verificação: testes, sessão oculta, cpu-audit, tempos e permissões das três interfaces.
  Feito: testes, quadros fora da tela (0 pixels de CPU), cpu-audit, tempos, arquivos do pacote. Falta: sessão oculta
  (sem o Xvfb nesta máquina) e as permissões numa instalação limpa.
  27/12/2026, na sessão oculta, com GLOVE_FAKE_KEYBOARD=1: a aba Teclados Customizados, o editor (Teclas, Macros, Ajustes) e o assistente de firmware abrem e desenham pela GPU. Permissões: a regra 60-glove-keyboard.rules instalada pelo pacote passa no `udevadm verify`; os hidraw comuns continuam fechados ao usuário.
- [x] 2.12 Teste do usuário no silakka54: trocar teclas, reconectar, salvar e restaurar.

## 3. Fase 2: macros e teclas com mais de uma função

- [x] 3.1 Desbloqueio guiado, com cancelar e novo bloqueio ao fim.
- [x] 3.2 Macros: texto, teclas, pausas, espaço usado.
- [x] 3.3 Tap dance, combos, key overrides e repetição alternativa.
- [x] 3.4 Tudo isso no arquivo de configuração, lendo os arquivos da fase 1.
- [x] 3.5 Ajuda, traduções e verificação no teclado simulado e na sessão oculta.
  Feito: Ajuda, traduções, teclado simulado, leitura do silakka54 (451 ms). Falta: sessão oculta (sem o Xvfb nesta
  máquina).
  27/12/2026: macros conferidas na sessão oculta (ver 2.11).
- [x] 3.6 Teste do usuário no silakka54.

## 4. Fase 3: luzes, ajustes e teste

- [x] 4.1 Luzes, conforme o tipo declarado; gravar ao soltar o controle.
- [x] 4.2 Ajustes do firmware informados pelo teclado e voltar ao padrão.
- [x] 4.3 Teste das teclas.
- [x] 4.4 Luzes e ajustes no arquivo de configuração.
- [x] 4.5 Ajuda, traduções e verificação (o silakka54 não declara luzes: elas ficam no teclado simulado até haver
  um teclado com luzes).
  Feito: Ajuda, traduções, teclado simulado, leitura do silakka54 (555 ms, 20 ajustes, sem luzes). Falta: sessão
  oculta (sem o Xvfb nesta máquina).
  27/12/2026: ajustes conferidos na sessão oculta (ver 2.11). As luzes seguem só no teclado simulado, até haver um teclado com luzes.
- [x] 4.6 Teste do usuário no silakka54.

## 5. Fase 4: gravar firmware

- [x] 5.1 Confirmar com o usuário o chip do silakka54 e se ele tem o firmware original. Se não for RP2040, o teste de
  verdade espera um teclado que seja.
  Resposta: o chip é RP2040 (placas RP2040-Zero). Nenhum arquivo `.uf2` foi achado na pasta pessoal do usuário.
- [x] 5.2 Leitor de UF2 e corpus: válidos, cortados, de outra família, fora da flash, blocos repetidos.
- [ ] 5.3 Achar só o disco de gravação novo, testado com discos de imagem e um pendrive comum presente.
  Feito: árvore falsa do sistema (disco do chip, pendrive comum, pendrive do mesmo fabricante, disco interno) e escrita
  numa pasta. Falta: montar um disco RP2040 de verdade, que só acontece no teste do usuário.
- [x] 5.4 Assistente: cópia da configuração, arquivo, alerta, confirmação, modo de gravação, cópia e retorno.
- [x] 5.5 Recuperação e o caminho das duas metades.
- [x] 5.6 Ajuda com os riscos e a recuperação (pt e en) e traduções.
- [ ] 5.7 Verificação completa sem teclado: nenhum caminho escreve antes da confirmação nem em outro disco.
  Feito: leitor, disco, thread e assistente contra o teclado simulado. Falta: sessão oculta e disco de verdade.
  27/12/2026, na sessão oculta: o assistente abre como "Experimental", e Continuar fica desligado sem arquivo. A escrita num disco de verdade espera o teste da 5.8.
- [ ] 5.8 Teste do usuário: gravar as duas metades e restaurar a configuração.
  Adiado por decisão do usuário (2026-12-25): a fase 4 fecha só com o ensaio no teclado simulado. **A gravação não foi
  testada em um teclado real**; o teste, e a parte de disco real de 5.3 e 5.7, esperam o firmware original.

## 6. Versão única

- [ ] 6.1 As quatro fases prontas e testadas juntas, com todas as metas do "Pronto quando" conferidas.
  Falta conferir: gravação num teclado real (5.8), instalação limpa e sessão oculta.
- [x] 6.2 Perguntar ao usuário se já pode juntar com o trabalho principal e publicar.
- [x] 6.3 Juntar, repetir os testes, e só então a versão do glove-ui, a do Glove OS e a CI.
  Glove OS 0.15.235 e glove-ui 0.2.197; a CI começa com a tag.
