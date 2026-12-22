# Gravação de tela
A Gravação de tela faz um vídeo do que acontece na tela: a tela inteira, uma área ou uma janela, com ou sem som.
## Abrir
- Aperte Shift+Super+5: o painel Gravação de tela aparece. Com uma gravação em andamento, o mesmo atalho a para.
## Gravar
- Em O quê, escolha Tela inteira, Uma área (arraste) ou Uma janela (clique).
- Marque Áudio do sistema para gravar o som que o computador toca, e Microfone para gravar a sua voz. Dá para marcar os dois.
- Em Codificador, escolha quem codifica o vídeo: Automático (a placa de vídeo quando ela consegue; senão, o processador), Placa de vídeo ou Processador. A linha embaixo diz quem vai gravar, por exemplo "Grava pela placa de vídeo: NVIDIA (NVENC)" ou "Intel (VA-API)".
- Em Formato, escolha H.264 (toca em qualquer lugar), HEVC (arquivo menor) ou AV1 (o menor, para players novos). HEVC e AV1 só aparecem quando a placa de vídeo do computador grava esses formatos.
- Em Qualidade, escolha Alta, Média ou Pequena: quanto menor, menor o arquivo. A escala é a mesma em qualquer placa.
- Em Quadros, escolha 30 ou 60 por segundo. 60 deixa movimentos e jogos mais lisos e o arquivo maior.
- Desmarque Mostrar o ponteiro para o mouse não aparecer no vídeo.
## Câmera
- Marque Mostrar a câmera para aparecer na gravação: a imagem da webcam surge numa bolha por cima da tela assim que você marca, e fica lá enquanto o painel está aberto e durante a gravação. Ela entra no vídeo e some da tela quando a gravação para.
- Clique na bolha e arraste para colocá-la onde quiser, em qualquer monitor. O lugar fica guardado para as próximas gravações.
- Em Largura e Altura, escolha o tamanho da bolha (de 120 a 800 pontos). Em Cantos, vá de Vivos (cantos retos) até Redonda. Com a mesma largura e altura e os cantos em Redonda, a bolha fica um círculo; com larguras diferentes, uma pílula.
- A imagem da câmera preenche a bolha sem deformar: o que sobra dos lados (ou em cima e embaixo) é cortado.
- Espelhar mostra você como num espelho. Desmarque para a imagem sair como a câmera vê (textos aparecem do jeito certo).
- Com mais de uma câmera, escolha qual em Câmera. Sem câmera, o painel avisa e a gravação sai sem a bolha.
- A câmera só fica ligada enquanto a bolha aparece: fechar o painel sem gravar, ou parar a gravação, desliga a câmera em até um segundo.
## Começar
- Clique em Gravar (ou aperte Enter). O painel fecha, para não aparecer no vídeo, e a gravação começa. Na área e na janela, você escolhe na tela antes: arraste a área ou clique na janela.
- Enquanto grava, a barra de menus mostra uma bolinha e o tempo. Clique nela e escolha Parar Gravação.
- O vídeo vai para a pasta Vídeos ▸ Gravações de tela, e um aviso aparece quando ele está salvo.
## Atalhos
- Shift+Super+5: abrir o painel ou parar a gravação.
- Alt+Shift+Super+3: gravar a tela inteira na hora, sem o painel.
- Alt+Shift+Super+4: gravar uma área, sem o painel.
- Enter: Gravar.
- Esc ou Ctrl+W: fechar o painel sem gravar.
## Ajustes
- Os três atalhos podem ser mudados em Preferências ▸ Teclado ▸ Atalhos de Teclado: “Gravação de tela: abrir ou parar”, “Gravar a tela” e “Gravar uma área”.
- O painel lembra tudo o que você escolheu (o quê, o áudio, o codificador, o formato, a qualidade, os quadros, o ponteiro e a câmera), e os atalhos que gravam sem o painel usam as mesmas escolhas.
## Bom saber
- A gravação usa o programa ffmpeg do sistema. No Automático, a placa de vídeo grava primeiro: NVENC nas placas NVIDIA com o driver da NVIDIA (o nouveau não tem), VA-API nas placas Intel e AMD. Para a NVIDIA, instale o driver em Informações do Sistema ▸ Gráficos.
- Na primeira vez, o Glove testa o que a placa grava ("Verificando a placa de vídeo…") e guarda o resultado; o teste só se repete quando o ffmpeg, o driver ou a placa mudam.
- Pelo processador, o vídeo é gravado rápido e comprimido depois que você para, com pouca prioridade: o arquivo fica pronto alguns instantes depois, e um aviso diz quando.
- O vídeo sai em MP4.
- Se a placa de vídeo parar de gravar no meio, a gravação continua pelo processador sem você fazer nada, e ao parar tudo vira um arquivo só.
- A gravação não começa com menos de 1 GB livre no disco, e para sozinha, salvando o que gravou, se o espaço livre cair abaixo de 300 MB.
- Se a gravação for interrompida por um erro, o que já foi gravado é salvo e um aviso aparece.
