## Why

Quem tem mais de um computador com o Glove hoje precisa de pendrive, e-mail ou um programa de acesso
remoto (AnyDesk, TeamViewer) para passar um arquivo ou usar o teclado de um no outro. No Mac isso é do
sistema: o AirDrop manda arquivos para quem está perto, e o Controle Universal leva o mouse e o
teclado para o outro aparelho pela borda da tela, sem instalar nada.

O Glove pode ter o mesmo de um jeito mais simples que os outros ambientes Linux. Ele é o compositor:
recebe toda tecla e todo movimento do mouse antes de qualquer app, e decide o que vai para a tela. O
GNOME e o KDE precisam de portais e da libei para isso. No Glove, é código dele.

## What Changes

Uma mudança, em seis etapas publicáveis, na ordem:

1. **Aparelhos por perto e pareamento** (a base das outras):
   - cada Glove se anuncia na rede local (mDNS e DNS-SD, `_glove._tcp`) com o nome do computador e
     o ícone, e vê os outros;
   - Preferências ▸ **Aparelhos por Perto**: a lista, com "Parear…";
   - o pareamento é feito uma vez, com o mesmo código de 6 dígitos nas duas telas, ou lendo um
     QR Code. O QR leva a impressão digital da chave, e não só o IP, para outro aparelho da rede
     não se passar pelo Glove. Depois, cada aparelho guarda a chave do outro e reconhece só ele;
   - um interruptor geral "Deixar os outros me acharem", com três escolhas: Ninguém, Só os
     pareados e Todos na rede.
2. **Enviar arquivos** (como o AirDrop):
   - no Finder, "Enviar para ▸ Glove do Fabio", no menu do arquivo e arrastando para o aparelho na
     barra lateral;
   - quem recebe vê o aviso "Fabio quer enviar 3 arquivos (120 MB)", com Aceitar e Recusar. Entre
     pareados, dá para aceitar sem perguntar;
   - os arquivos vão para Downloads, com o progresso nas duas pontas, a velocidade e o cancelamento;
   - compatível com o protocolo do LocalSend: o celular com esse app também envia e recebe.
3. **Área de transferência compartilhada:** entre pareados, copiar num e colar no outro (texto,
   imagem e arquivos). Pode ser desligada, e só vale com os dois desbloqueados.
4. **Um teclado e um mouse para os dois** (como o Controle Universal):
   - em Preferências ▸ Monitores, o outro Glove aparece como uma tela a mais, para arrastar para o
     lado certo;
   - a seta que passa da borda vai para o outro. O teclado e o mouse deste lado passam a mandar os
     eventos pela rede, e o outro Glove os trata como se fossem dele. Voltar pela borda devolve
     tudo;
   - arrastar um arquivo de uma tela para a outra usa a etapa 2;
   - se a rede cair ou o outro lado não responder em 1 s, a seta volta sozinha para este lado.
     Ctrl+Alt+Esc também traz a seta de volta na hora. O teclado nunca fica preso no outro.
5. **Monitor virtual: o celular, o tablet ou outro PC como uma tela a mais.** A ideia veio da
   análise de um app em Python de um amigo do mantenedor, revista em 27/12/2026.
   - O compositor cria uma saída virtual que vale como um monitor real: resolução, taxa,
     escala, rotação e posição (à esquerda, à direita ou espelhada).
     - A base existe: a saída de teste `fakeout` do compositor.
   - Cada quadro é desenhado na GPU e vai direto para o codificador de vídeo da placa, sem cópia
     para a CPU: NVENC na NVIDIA, VA-API na AMD e na Intel. Codificar na CPU não é aceito, pela
     regra de pintura na GPU.
   - O outro lado não instala nada:
     - o QR Code abre uma página no navegador, e o vídeo chega por WebRTC;
     - o toque e o mouse de lá voltam como ponteiro naquela tela;
     - outro Glove usa o mesmo caminho, sem navegador.
   - Preferências ▸ Monitores: criar, ajustar e encerrar a tela virtual, e os aparelhos de
     confiança.
   - O ícone de monitor que já existe na barra reúne as ações rápidas: o estado, mostrar o QR de
     novo, pausar e encerrar, e o atalho para as Preferências.
   - Quando o aparelho desconecta, as janelas daquela tela voltam para a principal. Um jogo em
     tela cheia nunca vai para a tela virtual sem o usuário pedir.
6. **Ver e controlar a tela de outro Glove, sob demanda.**
   - Durante o controle da etapa 4, o Glove controlado pergunta ao controlador se ele quer
     receber a tela.
     - Recusar ou ignorar deixa só o teclado e o mouse, sem vídeo.
     - Aceitar transmite a tela real do controlado pelo codificador da etapa 5. A tela é
       capturada direto, sem criar um monitor espelhado, que gastaria mais e mexeria no layout
       das janelas.
   - O controlador pode devolver a tela a qualquer momento e seguir só no teclado e no mouse.
   - Só entre aparelhos Glove, ou com um agente do Glove do outro lado.

**Confiança por nível.** A lista de pareados é uma só para tudo, mas não vale igual:
- um aparelho de confiança reconecta sozinho como monitor virtual;
- ver a tela ou controlar outro Glove pede confirmação no lado controlado a cada sessão, mesmo
  entre pareados. Um aviso fixo fica na barra enquanto a sessão durar;
- "Esquecer" corta tudo na hora.

**Projeto próprio.** Pela regra de 27/12/2026, o `glove-nearby` nasce como projeto próprio,
criado pelo Novo Projeto do gcode, com repositório e `.deb`, e não como mais um binário do
`glove-apps`. O motor (rede, mDNS, sessão, vídeo) fica separado da interface.

## Fora do escopo

- **Acesso remoto pela internet:** ver ou controlar outro Glove fora da rede local. As etapas 5
  e 6 cobrem a rede local; a internet pede NAT, um servidor de encontro e outra análise de
  segurança.
- Jogos pela tela virtual: a latência do Wi-Fi não serve para isso.
- Aparelhos que não são Glove para o teclado e o mouse (Windows, Mac, outros Linux). O protocolo
  fica documentado para um cliente futuro.
- iPhone e Android além do LocalSend: sem app próprio.
- Bluetooth: só a rede local (Wi-Fi ou cabo, a mesma sub-rede).

## Pronto quando

- **Descoberta:** com dois Glove na mesma rede, cada um aparece na lista do outro em menos de 3 s.
  `avahi-browse -rt _glove._tcp` mostra os dois.
- **Pareamento:** um código errado não pareia. Um aparelho não pareado não consegue enviar sem o
  aviso, nem usar a área de transferência ou a entrada. Testado com um cliente falso.
- **Arquivos:** 1 GB entre os dois chega com o mesmo SHA-256. A velocidade passa de 80% da medida
  pelo `iperf3` na mesma rede. Cancelar no meio não deixa arquivo pela metade em Downloads. O app
  LocalSend (a versão de resources.md) envia e recebe de um Glove.
- **Entrada:** a latência de um movimento do mouse até ele aparecer na tela do outro fica abaixo
  de 15 ms no percentil 99, em cabo, medida pelos dois relógios sincronizados no teste. Com
  `netem` de 20 ms e 1% de perda, nenhuma tecla fica presa: todo "apertou" tem o seu "soltou".
- **Segurança:** todo o tráfego é cifrado (TLS 1.3 pelo QUIC). Um `tcpdump` da sessão de teste não
  mostra nenhuma tecla nem nenhum nome de arquivo em claro.
- **Monitor virtual:**
  - um celular Android e um iPad, pelo navegador e sem app, mostram a tela a mais em 1920x1080 a
    60 quadros por segundo;
  - a latência do quadro, do compositor até a tela do aparelho, fica abaixo de 60 ms no
    percentil 95 em Wi-Fi de 5 GHz;
  - o uso de CPU do Glove com a tela virtual ligada sobe menos de 5% de um núcleo, porque a
    codificação é na GPU. Medido no PC (NVENC) e no L14 (VA-API);
  - desconectar o aparelho devolve as janelas à tela principal em menos de 1 s.
- **Tela de outro Glove:**
  - sem o aceite no lado controlado, nenhum quadro sai: o `tcpdump` não mostra fluxo de vídeo;
  - devolver a tela encerra o vídeo em menos de 1 s, e o teclado e o mouse continuam.
- **Leveza:** com o recurso ligado e parado, o compositor não acorda mais que uma vez por segundo
  por causa dele. A rede roda numa thread à parte e nunca segura o quadro.

## Impact

- Um serviço novo, `glove-nearby`, em projeto próprio feito no gcode (repositório e `.deb`), com
  o anúncio, o pareamento, as transferências e o vídeo. Ele roda na sessão do usuário, sem root.
- Compositor: a saída virtual, a captura das saídas na GPU e a entrega dos quadros ao
  codificador (NVENC ou VA-API).
- Compositor: o envio da entrada para o outro lado e a injeção da entrada recebida, a borda
  virtual e a área de transferência compartilhada, conversando com o `glove-nearby` por um socket
  local.
- Finder ("Enviar para"), Preferências (Aparelhos por Perto e a tela a mais em Monitores), avisos
  e o Dock (o progresso).
- Firewall: a porta UDP do QUIC e a 5353 do mDNS. As Preferências avisam quando o firewall bloqueia.
- Bibliotecas novas: mdns-sd, quinn e rustls (resources.md).
- Ajuda "Aparelhos por Perto" (pt e en). Traduções.
