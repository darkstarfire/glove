## Why

Quem tem mais de um computador com o Glove hoje precisa de pendrive, e-mail ou um programa de acesso
remoto (AnyDesk, TeamViewer) para passar um arquivo ou usar o teclado de um no outro. No Mac isso é do
sistema: o AirDrop manda arquivos para quem está perto, e o Controle Universal leva o mouse e o
teclado para o outro aparelho pela borda da tela, sem instalar nada.

O Glove pode ter o mesmo de um jeito mais simples que os outros ambientes Linux. Ele é o compositor:
recebe toda tecla e todo movimento do mouse antes de qualquer app, e decide o que vai para a tela. O
GNOME e o KDE precisam de portais e da libei para isso. No Glove, é código dele.

## What Changes

Revisto em 29/12/2026, com o mantenedor: quatro etapas publicáveis, nesta ordem. O vídeo (o monitor virtual e a
tela de outro Glove) saiu para a change `nearby-screens`.

1. **Encontrar e parear** (a base das outras):
   - cada Glove se anuncia na rede local (mDNS e DNS-SD, `_glove._udp`) e vê os outros;
   - Preferências ▸ **Aparelhos por Perto**: a lista, com "Parear…" e "Esquecer…". Com essa tela aberta, o
     computador aparece para os outros: para parear, basta abri-la nos dois;
   - os dois mostram o mesmo código de 6 dígitos, e a pessoa confirma em cada um. Depois, cada aparelho guarda a
     chave do outro e reconhece só ela;
   - "Quem pode me encontrar", com três escolhas: Ninguém, Só os pareados (o padrão) e Todos na rede.
2. **Um teclado e um mouse para todos** (como o Controle Universal):
   - uma tela simples: este computador no meio e quatro lugares em volta (em cima, embaixo, à esquerda e à direita).
     Arrastar um aparelho pareado para um lugar basta; cada lado tem o seu, e o outro aprende o lado oposto sozinho;
   - a seta que empurra essa borda vai para o outro aparelho, com o teclado. Voltar pela borda devolve os dois;
   - o empurrão evita a passagem sem querer (Dock, barra de menus, cantos ativos);
   - se a rede cair ou o outro lado não responder em 1 s, a seta volta sozinha. Super+Esc a traz na hora, o mesmo
     atalho que solta o teclado de um jogo (Ctrl+Alt+Esc já é o Forçar Encerrar).
3. **Enviar arquivos** (como o AirDrop):
   - no Arquivos, "Enviar para ▸ (aparelho)", no menu do arquivo, arrastando para o aparelho na barra lateral, e
     arrastando pela borda da etapa 2;
   - quem recebe vê "(aparelho) quer enviar 3 arquivos (120 MB)", com Aceitar e Recusar. Entre pareados, dá para
     aceitar sem perguntar;
   - os arquivos vão para Downloads, com o progresso nas duas pontas, a velocidade e o cancelamento;
   - compatível com o protocolo do LocalSend: o celular com esse app também envia e recebe.
4. **Área de transferência compartilhada:** entre pareados, copiar num e colar no outro (texto, imagem e arquivos).
   Pode ser desligada, e só vale com os dois desbloqueados.

**Projeto próprio.** Pela regra de 27/12/2026, o `glove-nearby` nasce como projeto próprio,
criado pelo Novo Projeto do gcode, com repositório e `.deb`, e não como mais um binário do
`glove-apps`. O motor (rede, mDNS, sessão) fica separado da interface. A lista e
o pareamento são telas das Preferências, que conversam com ele por um socket local.

## Fora do escopo

- O vídeo entre aparelhos: change `nearby-screens`.
- Acesso pela internet: só a rede local.
- Aparelhos que não são Glove para o teclado e o mouse (Windows, Mac, outros Linux). O protocolo
  fica documentado para um cliente futuro.
- iPhone e Android além do LocalSend: sem app próprio.
- Bluetooth: só a rede local (Wi-Fi ou cabo, a mesma sub-rede).

## Pronto quando

- **Descoberta:** com dois Glove na mesma rede, cada um aparece na lista do outro em menos de 3 s.
  Uma consulta DNS-SD feita por outro programa mostra os dois.
- **Pareamento:** sem a confirmação nos dois lados, nada é guardado. Um intermediário que troca as chaves dos dois
  produz códigos diferentes, e não consegue escolher as chaves para os códigos coincidirem (teste com um
  intermediário falso). Um aparelho não pareado não consegue enviar sem o
  aviso, nem usar a área de transferência ou a entrada. Testado com um cliente falso.
- **Arquivos:** 1 GB entre os dois chega com o mesmo SHA-256. A velocidade passa de 80% da medida
  pelo `iperf3` na mesma rede. Cancelar no meio não deixa arquivo pela metade em Downloads. O app
  LocalSend (a versão de resources.md) envia e recebe de um Glove.
- **Entrada:** a latência de um movimento do mouse até ele aparecer na tela do outro fica abaixo
  de 15 ms no percentil 99, em cabo, medida pelos dois relógios sincronizados no teste. Com
  `netem` de 20 ms e 1% de perda, nenhuma tecla fica presa: todo "apertou" tem o seu "soltou".
- **Segurança:** todo o tráfego é cifrado (TLS 1.3 pelo QUIC). Um `tcpdump` da sessão de teste não
  mostra nenhuma tecla nem nenhum nome de arquivo em claro.
- **Leveza:** sem nenhum aparelho pareado e com a tela fechada, o serviço nem roda. Com o recurso ligado e parado, o compositor não acorda mais que uma vez por segundo
  por causa dele. A rede roda numa thread à parte e nunca segura o quadro.

## Impact

- Um serviço novo, `glove-nearby`, em projeto próprio feito no gcode (repositório e `.deb`), com
  o anúncio, o pareamento e as transferências. Ele roda na sessão do usuário, sem root.
- Compositor: o envio da entrada para o outro lado e a injeção da entrada recebida, a borda
  virtual e a área de transferência compartilhada, conversando com o `glove-nearby` por um socket
  local.
- Arquivos ("Enviar para"), Preferências (Aparelhos por Perto), avisos
  e o Dock (o progresso).
- Firewall: a porta UDP do QUIC e a 5353 do mDNS. As Preferências avisam quando o firewall bloqueia.
- Bibliotecas novas: mdns-sd, quinn e rustls (resources.md).
- Ajuda "Aparelhos por Perto" (pt e en). Traduções.
