# Problemas comuns
## Um app parou de responder
- O cursor vira o disco girando sobre ele. Use Forçar Encerrar (Ctrl+Alt+Esc) para fechá-lo.
## Sem som
- Veja se o som não está mudo no ícone da barra e em Preferências ▸ Som ▸ Saída.
## Sem rede
- Abra Preferências ▸ Rede e veja a luz de cada interface; Wi-Fi desligado aparece em vermelho.
## O computador está lento
- Em Preferências ▸ Aparência, ligue Reduzir efeitos: as animações ficam quase instantâneas.
- O app Monitor mostra os apps que mais usam memória e processador.
## Tela preta depois de instalar o driver da NVIDIA
- O driver precisa do modo de vídeo ligado (modeset) e das peças que ligam a tela à placa (GBM e EGL para Wayland). Atualize o Glove pela Atualização e instale de novo o driver em Drivers, Codecs e Ferramentas, ou entre num terminal de texto com Ctrl+Alt+F3 e rode:
- sudo sh -c "printf 'options nvidia-drm modeset=1 fbdev=1\noptions nvidia-current-drm modeset=1 fbdev=1\n' > /etc/modprobe.d/glove-nvidia.conf"
- sudo apt install libnvidia-allocator1 libegl-nvidia0 libnvidia-egl-gbm1 libnvidia-egl-wayland1
- sudo update-initramfs -u, e depois sudo reboot.
## Ver o que aconteceu
- O app Registros mostra o registro da sessão do Glove e do sistema.
