# Fontes de referência (conferidas em 27/12/2026)

## O systemd, que o init novo lê em parte
- `systemd.service(5)`, o formato das unidades: https://www.freedesktop.org/software/systemd/man/latest/systemd.service.html
- `sd_notify(3)`, o protocolo de pronto: https://www.freedesktop.org/software/systemd/man/latest/sd_notify.html
- `tmpfiles.d(5)`: https://www.freedesktop.org/software/systemd/man/latest/tmpfiles.d.html
- `org.freedesktop.login1`, a interface D-Bus do logind: https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html
- `systemd-udevd`: https://www.freedesktop.org/software/systemd/man/latest/systemd-udevd.service.html
- `systemd-analyze`, a comparação do tempo de boot: https://www.freedesktop.org/software/systemd/man/latest/systemd-analyze.html
- A estabilidade das interfaces do systemd: https://www.freedesktop.org/wiki/Software/systemd/InterfacePortabilityAndStabilityChart/
- `deb-systemd-invoke` (os scripts dos pacotes do Debian): https://manpages.debian.org/trixie/init-system-helpers/deb-systemd-invoke.1p.en.html

## Outros inits e peças, como referência
- seatd e libseat (o protocolo que o glove-seat fala): https://git.sr.ht/~kennylevinsen/seatd
- elogind (o logind separado do systemd): https://github.com/elogind/elogind
- eudev (o udev sem o systemd): https://github.com/eudev-project/eudev
- s6: https://skarnet.org/software/s6/
- dinit: https://github.com/davmac314/dinit

## O kernel e o GRUB
- `reboot(2)`: https://man7.org/linux/man-pages/man2/reboot.2.html
- `PR_SET_CHILD_SUBREAPER`: https://man7.org/linux/man-pages/man2/PR_SET_CHILD_SUBREAPER.2const.html
- `signalfd(2)`: https://man7.org/linux/man-pages/man2/signalfd.2.html
- Os parâmetros do kernel (`panic=`, `init=`): https://docs.kernel.org/admin-guide/kernel-parameters.html
- O watchdog: https://docs.kernel.org/watchdog/watchdog-api.html
- O bloco de ambiente do GRUB: https://www.gnu.org/software/grub/manual/grub/html_node/Environment-block.html
- `save_env`: https://www.gnu.org/software/grub/manual/grub/html_node/save_005fenv.html

## O laboratório
- QEMU (as opções, o watchdog e o console serial): https://www.qemu.org/docs/master/system/invocation.html
