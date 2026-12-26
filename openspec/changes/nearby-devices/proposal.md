## Why

Quem tem mais de um computador com o Glove hoje precisa de pendrive, e-mail ou um programa de acesso
remoto (AnyDesk, TeamViewer) para passar um arquivo ou usar o teclado de um no outro. No Mac isso é do
sistema: o AirDrop manda arquivos para quem está perto, e o Controle Universal leva o mouse e o
teclado para o outro aparelho pela borda da tela, sem instalar nada.

O Glove pode ter o mesmo de um jeito mais simples que os outros ambientes Linux. Ele é o compositor:
recebe toda tecla e todo movimento do mouse antes de qualquer app, e decide o que vai para a tela. O
GNOME e o KDE precisam de portais e da libei para isso. No Glove, é código dele.

## What Changes

Uma mudança, em quatro etapas publicáveis, na ordem:

1. **Aparelhos por perto e pareamento** (a base das outras):
   - cada Glove se anuncia na rede local (mDNS e DNS-SD, `_glove._tcp`) com o nome do computador e
     o ícone, e vê os outros;
   - Preferências ▸ **Aparelhos por Perto**: a lista, com "Parear…";
   - o pareamento é feito uma vez, com o mesmo código de 6 dígitos nas duas telas. Depois, cada
     aparelho guarda a chave do outro e reconhece só ele;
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

## Fora do escopo

- **Acesso remoto pela internet** (ver a tela do outro de longe). Isso é outra mudança: o
  compartilhamento de tela.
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
- **Leveza:** com o recurso ligado e parado, o compositor não acorda mais que uma vez por segundo
  por causa dele. A rede roda numa thread à parte e nunca segura o quadro.

## Impact

- Um serviço novo, `glove-nearby`, que é um binário do `glove-apps`, com o anúncio, o pareamento
  e as transferências. Ele roda na sessão do usuário, sem root.
- Compositor: o envio da entrada para o outro lado e a injeção da entrada recebida, a borda
  virtual e a área de transferência compartilhada, conversando com o `glove-nearby` por um socket
  local.
- Finder ("Enviar para"), Preferências (Aparelhos por Perto e a tela a mais em Monitores), avisos
  e o Dock (o progresso).
- Firewall: a porta UDP do QUIC e a 5353 do mDNS. As Preferências avisam quando o firewall bloqueia.
- Bibliotecas novas: mdns-sd, quinn e rustls (resources.md).
- Ajuda "Aparelhos por Perto" (pt e en). Traduções.
