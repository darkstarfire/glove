## Why

Quem usa um teclado customizado (dividido, ortolinear, com camadas) precisa hoje de um programa de fora para mudar
as teclas, e no Linux ele ainda esbarra na permissão do dispositivo: o teclado é encontrado, mas não abre. O Glove
já tem o painel Teclado; falta ele cuidar também do que fica gravado dentro do teclado. O usuário tem um silakka54
e pensa em outros: o recurso deve servir a qualquer teclado com firmware compatível, sem cadastro por modelo.

## What Changes

A mudança tem quatro fases e sai numa versão só, quando as quatro estiverem prontas.

1. **Teclas e camadas**
   - Preferências ▸ Teclado ganha a aba "Teclados Customizados", que só aparece com um teclado compatível
     conectado, e abre o editor numa janela própria.
   - O editor desenha o teclado como ele é (posição, tamanho e giro de cada tecla, encoders), mostra as camadas e
     troca a tecla escolhida por outra da paleta. Vale na hora e fica guardado no teclado.
   - As legendas seguem o layout em uso no sistema (no ABNT2, aparece o ç).
   - Desfazer, e salvar e restaurar a configuração num arquivo.
   - O pacote passa a dar ao usuário da sessão acesso só à interface de configuração do teclado, sem comandos no
     Terminal.
2. **Macros e teclas com mais de uma função**
   - Macros (texto, teclas, pausas), tap dance, combos, trocas de tecla com modificador (key overrides) e a tecla de
     repetição alternativa, no número que o teclado oferecer.
   - Desbloqueio: quando o teclado exige, o Glove mostra no desenho quais teclas segurar.
3. **Luzes, ajustes e teste**
   - Luzes (efeito, cor, brilho, velocidade), ajustes do firmware (por exemplo, o tempo entre toque e segurar) e
     teste das teclas. Cada parte só aparece se o teclado a tiver.
4. **Gravar firmware (Avançado)**
   - Grava um arquivo `.uf2` escolhido pelo usuário em teclados com o chip RP2040, com cópia da configuração antes,
     conferência do arquivo, alerta bem visível dos riscos, confirmação digitada e instruções de recuperação.

## Capabilities

### New Capabilities

- `custom-keyboards`: configurar pelo Glove o que fica gravado num teclado compatível (fases 1 a 3).
- `keyboard-firmware-flashing`: gravar o firmware de um teclado RP2040 com proteções (fase 4).

### Modified Capabilities

(nenhuma)

## Impact

- `crates/keyboard` (novo, biblioteca): acesso ao dispositivo, protocolo, códigos das teclas, arquivo de
  configuração e, na fase 4, o leitor de UF2. Sem interface, testável sem teclado.
- `crates/prefs`: a aba e a janela do editor, feitas com o glove-ui.
- `ui/` (glove-ui): o que faltar no kit, a começar por formas da GPU e clique com giro.
- Regra do udev e o programa pequeno que reconhece a interface de configuração, instalados pelo
  `glove-setup-tool.sh` (todos os pacotes) e pela ISO.
- `crates/help` (`pane-keyboard.md`, pt e en) e `locales/en.po`.

## Fora do escopo

- Teclados que não descrevem a si mesmos pelo USB, ou cujo firmware não aceita configuração ao vivo.
- Compilar, baixar ou procurar firmware: o Glove só grava o arquivo que o usuário escolher.
- Gravar em chips que não sejam o RP2040 (ATmega32U4, STM32 e outros).
- Configuração por Bluetooth ou por receptor sem fio.
- Importar arquivos de configuração de outros programas.
- O Glove OS BSD (congelado): continua compilando, sem a aba.

## Pronto quando

- **Protocolo:** os testes passam contra um teclado simulado, com e sem cada recurso, inclusive respostas
  atrasadas, curtas, inválidas e o cabo tirado no meio. Nenhuma entrada do teclado derruba o app.
- **Teclado de verdade (silakka54):** as 54 teclas e as 4 camadas lidas são iguais às gravadas; salvar, mudar 20
  teclas e restaurar devolve o mapa idêntico, byte a byte, inclusive depois de reconectar.
- **Permissão:** numa instalação limpa, o teclado abre sem senha nem Terminal, e as interfaces de digitação do
  teclado continuam fechadas aos programas do usuário.
- **Tempo:** o editor mostra o silakka54 em até 1 s depois de aberto, e a troca de uma tecla é confirmada em até
  100 ms.
- **Desenho:** 0 pixels pintados na CPU por quadro no `cpu-audit`.
- **Firmware:** todos os arquivos inválidos do corpus são recusados antes de qualquer escrita, e o usuário grava as
  duas metades de um teclado RP2040 e restaura a configuração.
  A segunda parte foi adiada pelo usuário (2026-12-25): por ora vale o ensaio no teclado simulado, e a gravação segue
  registrada como não testada em um teclado real.
