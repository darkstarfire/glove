## Contexto

O painel Teclado (`crates/prefs/src/main.rs`, `teclado`) cuida da repetição, do layout, dos atalhos e do Menu de
Entrada, tudo do lado do sistema. Esta mudança cuida do que fica **dentro** do teclado. Fontes: `resources.md`.

Teclado de referência, lido em 25/12/2026 só com comandos de leitura:

| Dado | silakka54 |
|---|---|
| USB | `feed:0000`, três interfaces HID; a de configuração é a página de uso `0xFF60`, uso `0x61` |
| Versões | protocolo básico 9, estendido 6 |
| Matriz | 10 linhas × 6 colunas, 54 teclas, sem encoder |
| Camadas | 4 (480 bytes de mapa) |
| Descrição | 280 bytes compactados |
| Macros | 16, em 2580 bytes |
| Tap dance / combos / key overrides / repetição alternativa | 32 / 32 / 32 / 0 |
| Desbloqueio | bloqueado; segurar as teclas (0,0) e (0,1) |
| Luzes | nenhuma declarada |

O chip **não** foi confirmado: a leitura não o informa, e `feed:0000` é um identificador genérico. Confirmar é a
primeira tarefa da fase 4.

## Decisões

### Implementação própria em Rust
`crates/keyboard` é escrito para o Glove a partir da descrição do protocolo abaixo, sem código copiado de outros
programas. Se algum trecho vier a ser portado, os créditos e a licença de origem entram junto.

### Achar o teclado e a permissão
A interface é reconhecida pelo descritor HID (página `0xFF60`, uso `0x61`), não por fabricante, modelo ou nome; o
teclado é compatível se responder à identificação e entregar uma descrição válida.

O udev não lê o descritor numa regra, então um programa pequeno (`glove-hid-id`, no molde do `fido_id` do systemd)
o lê no sysfs e marca o dispositivo; a regra dá `uaccess` só ao marcado. A regra vem antes da `73-seat-late.rules`,
que aplica o acesso. As interfaces de digitação continuam só do root: liberá-las deixaria qualquer programa ler o
que se digita. Qualquer programa da sessão poderá mudar a configuração do teclado; o desbloqueio do firmware
protege as macros e a tecla de gravação.

### Protocolo
Mensagens de 32 bytes por `/dev/hidraw*` (na escrita, mais o byte 0 do relatório). Uma thread por teclado, um
pedido por vez, prazo de 500 ms e novas tentativas só para leituras e escritas repetíveis.

| Operação | Pedido | Resposta ou observação |
|---|---|---|
| Versão básica | `01` | bytes 1–2, big-endian |
| Ler / mudar opções de montagem | `02 02` / `03 02` + u32 BE | leitura nos bytes 2–5 |
| Estado das teclas (teste) | `02 03` | exige desbloqueio nas versões novas |
| Mudar tecla | `05 camada linha coluna` + u16 BE | vale na hora |
| Luzes: mudar / ler / guardar | `07` / `08` / `09` | conforme o tipo de luz declarado |
| Macros: número / tamanho | `0C` / `0D` | byte 1 / bytes 1–2 BE |
| Macros: ler / gravar | `0E` / `0F` + posição u16 BE + tamanho | até 28 bytes por vez |
| Número de camadas | `11` | byte 1 |
| Ler o mapa | `12` + posição u16 BE + tamanho | até 28 bytes, a partir do byte 4 |
| Identificação | `FE 00` | versão u32 LE + identificador u64 LE |
| Descrição: tamanho / bloco | `FE 01` / `FE 02` + bloco u32 LE | JSON compactado em LZMA |
| Encoder: ler / mudar | `FE 03` / `FE 04` | por camada, encoder e sentido |
| Desbloqueio: estado / iniciar / acompanhar / bloquear | `FE 05` / `06` / `07` / `08` | o estado traz aberto, esperando e as teclas a segurar; acompanhar traz aberto, esperando e quanto falta |
| Ajustes: listar / ler / mudar / padrão | `FE 09` / `0A` / `0B` / `0C` | identificador u16 LE |
| Tap dance, combos, overrides, repetição | `FE 0D` + operação | operação 0 devolve as quantidades; ler `1 3 5 7` + número (resposta: 0 e a entrada), mudar `2 4 6 8` + número + entrada |

As leituras usadas na tabela do silakka54 foram conferidas nele; as escritas são conferidas na fase de cada uma.

A descrição vem de fora e é tratada como não confiável: limite de tamanho compactado e descompactado, matriz e
camadas dentro do protocolo, e toda tecla dentro da matriz. A posição segue o formato do keyboard-layout-editor.

### Códigos das teclas
Uma tabela única (`keycodes.rs`) com nome, grupo, legenda e valor por versão: os valores mudaram entre a versão 5 e a
6 do protocolo estendido. Código desconhecido aparece em hexadecimal e é preservado, nunca trocado por "nada".

O teclado manda posições, não letras. A legenda vem do layout ativo pela libxkbcommon (já dependência do Glove);
trocar o layout do sistema muda as legendas, não o teclado.

### Desbloqueio
Acompanhar conta só com as teclas seguradas e com mais de 100 ms entre os pedidos (antes disso a contagem recomeça);
o Glove pergunta a cada 150 ms, e a contagem do firmware é de 50. **Não há pedido para cancelar**: iniciado o
desbloqueio, o firmware devolve sem fazer qualquer outra mudança até as teclas serem seguradas ou o cabo sair. Por
isso Cancelar desiste da gravação, diz que o teclado continua esperando, e a próxima troca (de qualquer tipo) passa
pelo mesmo desbloqueio. Durante a espera a janela ignora o teclado, porque as teclas seguradas também digitam.

### Macros
Todas numa memória só, cada uma terminada em zero. Texto em ASCII; `01` marca tecla (`01`/`02`/`03`: tocar, apertar,
soltar), espera (`04`, dois bytes em base 255 somados de 1) e tecla de dois bytes (`05`/`06`/`07`; com o byte baixo
zero vai como `alto FF`). Enquanto o último byte da memória não é zero o firmware não toca nenhuma: o Glove o marca
antes de gravar e o zera no fim, então uma gravação interrompida nunca é tocada pela metade.

O firmware escreve o texto pelo layout americano. O editor converte entre o texto do layout ativo e as posições (no
ABNT2 "ç" vai como ";", "á" como "[a", e "/" como tecla). Uma macro que o Glove não entende é guardada como está.

### Luzes
O tipo vem de `lighting` na descrição (luz de fundo, luzes do gabinete, luz por tecla); a luz por tecla também é
anunciada no bit 0 do byte 12 da identificação, e os efeitos dela vêm do teclado. Mudar (`07`) só mostra; guardar
(`09`) grava. Enquanto o controle se move o Glove só mostra, no máximo a cada 40 ms, e grava uma vez ao soltar. O
brilho volta arredondado ou limitado: vale o que foi lido. Sem teclado com luzes, foi conferido só no simulado.

### Ajustes do firmware
`FE 09` lista os identificadores maiores que o pedido, até `FFFF`. O Glove mostra os que conhece (tabela em
`settings.rs`) e não mexe nos outros. "Voltar ao padrão" usa o pedido do firmware, e Desfazer regrava os anteriores.

### Teste das teclas
`02 03` devolve um bit por tecla, só com o teclado desbloqueado: aberto, qualquer programa da sessão poderia ler o que
se digita. Por isso o teste usa o desbloqueio guiado, e o teclado é bloqueado de novo ao terminar, trocar de página,
fechar a janela ou o app, ou depois de 2 minutos sem tecla. Se o app for morto à força no meio, ele só volta a ficar
bloqueado ao reconectar o cabo. Matrizes que não cabem em 28 bytes não têm o teste.

### Interface toda em glove-ui
A aba, o editor, os diálogos e o assistente usam só o glove-ui (`ui/crates/ui` e `ui/crates/paint`): nada de Qt, GTK
próprio ou página web. `crates/keyboard` não depende dele. Os diálogos usam `Ui::open_dialog_window`, como o Discos.

Faltava no kit, visto em 25/12/2026: o clique (`Ui::hit`) só aceitava retângulos retos, e as letras não giravam. As
formas da GPU já aceitavam qualquer caminho, inclusive girado. O kit ganhou `Turn` (o giro em torno de um ponto),
`Ui::hit_turned` e `Fonts::draw_turned`, para as teclas do polegar que muitos teclados têm giradas.

Regra para as quatro fases (decisão do usuário): todo recurso de interface que o glove-ui não oferecer é criado nele,
como peça geral que os outros apps também possam usar, com teste no kit. Nada de contornar a falta com um desenho
particular no Preferências nem com outra biblioteca de interface.

### Uma versão só, no fim
Por decisão do usuário, esta mudança não segue a publicação por etapa do `openspec/config.yaml`: nenhuma versão,
tag ou publicação (do Glove ou do glove-ui) sai antes de as quatro fases estarem prontas e testadas. Há outra
implementação grande em andamento, e as duas não podem se misturar: o trabalho fica em branch e worktree próprios,
também no submódulo `ui/`, sem mexer no número da versão. No fim, o usuário diz quando juntar e publicar.

### Editor
Janela própria do Preferências: teclado em cima, camadas ao lado, paleta com busca embaixo. Teclas são formas da
GPU, com giro, e as legendas usam os glifos guardados pela placa. Cada troca é gravada, lida de volta e só então
mostrada como feita. Desfazer grava o valor anterior.

### Arquivo de configuração
JSON próprio e versionado (`.glovekbd`): identificador, versões do protocolo e, conforme a fase, mapa, encoders,
macros, demais entradas, luzes e ajustes. Os códigos vão pelo nome, com o valor bruto quando não há nome, para
atravessar versões. Restaurar mostra antes o que muda; se falhar no meio, diz o que foi aplicado e oferece voltar.

### Gravar firmware
- Só RP2040. O modo de gravação fica na ROM do chip e aparece como um disco com `INFO_UF2.TXT`; por isso um
  firmware errado normalmente se resolve gravando de novo.
- Entrar nesse modo é pelo botão do teclado, com instruções. O disco precisa ter aparecido depois do início do
  assistente; com mais de um, o Glove não escolhe sozinho.
- O disco é reconhecido por três sinais que precisam concordar: o USB da ROM (`2e8a:0003`), o ponto de montagem com o
  mesmo número de dispositivo e `Board-ID: RPI-RP2` no `INFO_UF2.TXT`. A pasta fica aberta por descritor, e atalhos não
  são seguidos. A montagem usa o `udisksctl`, sem senha.
- O leitor confere cada bloco: marcas, tamanho, numeração, família `0xE48BFF56` e endereços dentro da flash; e a soma
  dos primeiros 256 bytes, que o chip confere antes de ligar. São gravados os bytes conferidos, não o arquivo relido.
- O UF2 não diz com segurança para qual teclado foi feito. Se o identificador do modelo estiver no arquivo, o Glove
  diz; se não, avisa que não deu para confirmar e deixa a decisão ao usuário.
- Um corte no meio nunca vira sucesso, mesmo que o teclado responda depois. Fechar o app durante a escrita espera ela
  terminar.
- Cada metade guarda a própria configuração: a tela final pede o USB na metade de sempre antes de restaurar.
- Um teclado que só tem o modo de gravação faz a aba aparecer, para poder ser recuperado.
- O disco some quando o chip reinicia, às vezes antes de a cópia confirmar o fim. Sucesso é o teclado voltar e
  responder, não o retorno da cópia.
- Por esse modo não há como copiar o firmware atual: o alerta pede ter à mão o arquivo original.
- Num teclado dividido, cada metade é gravada pelo próprio USB. O cabo entre as metades só é ligado ou desligado
  com o USB fora.

## Quem julga

- **Teclado simulado** (`/dev/uhid` ou um transporte em memória), com respostas gravadas do silakka54: independe
  da interface. O corpus tem também descrições e respostas estragadas.
- **QMK:** a tabela de códigos é comparada com as constantes publicadas por ele, para as duas versões.
- **O sistema:** `evtest`/`libinput debug-events` mostram o que a tecla trocada realmente manda.
- **UF2:** arquivos gerados pela ferramenta da especificação, e os mesmos arquivos estragados de propósito.
- **`tools/cpu-audit`** e a sessão oculta, para o desenho e as janelas.
- **O usuário**, no teclado de verdade: escritas e gravação de firmware nunca são testadas nele sem ele pedir.

## Riscos

- **Ficar sem uma tecla necessária:** as trocas valem na hora. Cópia automática ao abrir o editor pela primeira vez
  em cada teclado, Desfazer e edição toda pelo mouse.
- **Outro programa configurando ao mesmo tempo:** respostas trocadas. O Glove confere o eco dos comandos que o têm e
  relê o que gravou; se não bater, para e avisa.
- **Memória do teclado tem vida limitada:** gravar só o que mudou; controles deslizantes gravam ao soltar.
- **Teclado sem funcionar depois da gravação:** proteções da fase 4 e recuperação mostrada antes de começar.
