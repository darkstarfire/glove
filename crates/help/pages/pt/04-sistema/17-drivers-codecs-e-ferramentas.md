# Drivers, codecs e ferramentas
Esta tela instala o que o Glove OS não traz de fábrica: drivers e firmwares de terceiros, codecs de áudio e vídeo e ferramentas para programar (e, no primeiro uso, os jogos). Ela aparece no assistente do primeiro uso, depois da sua foto, e pode ser aberta de novo quando quiser.
## Abrir
- No primeiro uso: as etapas Drivers e codecs, Jogos e Desenvolvimento vêm antes de Tudo pronto.
- Depois, os drivers e codecs: no Informações do Sistema, embaixo da seção de cada peça (Gráficos: o driver de vídeo e os codecs; Áudio: os codecs; Rede: o firmware do Wi-Fi; Hardware: o microcódigo e os firmwares; Software: os repositórios de terceiros), com “Instalado” ou o botão Instalar…, que abre a instalação numa janela própria. Preferências ▸ Atualização de Software ▸ Drivers e Codecs… abre o Informações do Sistema em Gráficos.
- Depois, as ferramentas para programar: Preferências ▸ Atualização de Software ▸ Ferramentas para Programar…
- Nada vem marcado: marque só o que quer. Continuar sem marcar nada não instala nada e não pede senha.
## Drivers e codecs
- Repositórios de drivers e firmwares de terceiros: liga as partes contrib, non-free e non-free-firmware do Debian (no Ubuntu, universe, restricted e multiverse). Os arquivos de repositórios ganham uma cópia com o final .glove-bak antes da mudança, e só as linhas do repositório oficial mudam.
- Ao marcar os repositórios, as opções que o seu computador pede vêm marcadas junto; ao desmarcar, saem as que dependem deles.
- Driver de vídeo da NVIDIA: só aparece com uma placa NVIDIA. No Debian, o driver da própria NVIDIA, para GeForce GTX 750 ou mais novas; no Ubuntu, o driver que o próprio Ubuntu indica. Com o Secure Boot ligado, a tela avisa que o driver só carrega depois de registrar a chave dele. No Debian, o Glove instala junto as peças que ele precisa para desenhar a tela com a placa (GBM e EGL para Wayland), a gravação pela placa (NVENC) e liga o modo de vídeo do driver (modeset); reinicie o computador depois de instalar. Vem junto o painel da NVIDIA (NVIDIA Settings), na pasta Aplicativos, e o nvidia-smi para ver o uso da placa no Terminal.
- Firmware de vídeo da AMD, Firmware da rede sem fio e Microcódigo do processador: só aparecem quando o computador tem a placa ou o processador que pede cada um.
- Todos os firmwares não livres: firmwares de outras placas e periféricos.
- Codecs de áudio e vídeo: para tocar MP3, AAC, H.264, HEVC e outros formatos em todos os apps.
## Jogos
- No primeiro uso, a etapa Jogos vem depois de Drivers e codecs. Depois, ela abre por Preferências ▸ Jogos .
- Steam: a loja e o app de jogos da Valve, com o Proton para os jogos do Windows. Liga os pacotes de 32 bits (i386) do sistema e instala os que ele usa; com o driver da NVIDIA, a parte de 32 bits dele.
- GameMode: deixa o processador no máximo enquanto um jogo está na frente; o modo jogo do Glove o chama sozinho.
- MangoHud e vkcube: o ritmo dos quadros, a CPU e a placa por cima do jogo, e o cubo de teste do Vulkan. Veja Jogos.
## Desenvolvimento
- Ferramentas de compilação, Git e SSH: build-essential, make, cmake, ninja, meson, pkg-config, gdb, Git, Git LFS, o cliente SSH e o curl.
- “Quer instalar a suíte de desenvolvimento do Glove e do Rust?”: instala o Rust estável pelo rustup, com rustfmt, clippy e rust-analyzer, mais as bibliotecas para compilar o Glove. Marca junto as ferramentas de compilação. O Rust fica na sua pasta pessoal; os comandos cargo e rustc funcionam num Terminal novo.
- Linguagens: Python (pip, venv e pipx), Node.js (npm), PHP (Composer), Java (JDK e Maven), Go e Ruby.
## Instalar
- Com algo marcado, o botão da etapa Desenvolvimento vira Instalar. A senha de administrador é pedida uma vez só.
- A etapa Instalando mostra cada parte: ligar os repositórios, atualizar a lista de pacotes, instalar os pacotes e preparar o Rust na sua conta, com a barra de andamento.
- Se algo falhar, a tela mostra a última mensagem do erro e o botão Tentar de Novo. O que já entrou não é instalado de novo.
- O que já está instalado aparece marcado, apagado, com “Instalado.”.
- Alguns drivers só passam a valer depois de reiniciar o computador.
## Limites
- Só para sistemas Debian e Ubuntu (e os feitos a partir deles). Em outros sistemas a tela só mostra um aviso.
- Na sessão do pendrive nada é instalado: as opções aparecem depois de instalar o Glove OS.
- Para remover o que foi instalado, use a Central de Apps.
