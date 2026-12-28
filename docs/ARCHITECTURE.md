# Arquitetura do Glove System

**Situação:** referência da Fase 0 do roteiro (`openspec/ROADMAP-GLOVE-OS.md`), levantada a partir do código
do Glove OS 0.15.103 e do glove-ui 0.2.136 em 12/12/2026. A spec normativa fica em
`openspec/specs/glove-system-architecture/spec.md`; este documento é o inventário e o mapa que ela exige.
**Regra de manutenção:** toda mudança que troque quem é a autoridade de uma função (seção 4) atualiza
este documento na mesma versão.

## 1. Camadas

```
┌──────────────────────────────────────────────────────────────────────────┐
│ Apps do Glove (glove-apps, multi-call: 41 apps por links glove-<app>)    │  repo glove
│ glove-portal · glove-chooser · glove-auth (agente polkit) · glove-art    │
├──────────────────────────────────────────────────────────────────────────┤
│ glove-ui (kit: glove-ui, glove-paint, glove-config, glove-i18n)          │  repo glove-ui (submódulo ui/)
├──────────────────────────────────────────────────────────────────────────┤
│ Compositor `glove` (Smithay 0.7): sessão, janelas, Dock, menus, bloqueio,│  repo glove
│ notificações, bandeja, tela de login (--greeter), XWayland próprio       │
├──────────────────────────────────────────────────────────────────────────┤
│ Integração da distro: glove-session, glove-login.service (greetd),       │  repo glove (data/, ci/,
│ pacotes glove / glove-os, ISO (live-build), instalador, repositório APT  │  glove-setup-tool.sh)
├──────────────────────────────────────────────────────────────────────────┤
│ Userspace Linux reutilizado: systemd (PID 1, logind), udev, D-Bus, PAM,  │  Debian 13 (trixie)
│ greetd, polkit, UDisks2, NetworkManager, PipeWire, BlueZ, CUPS, APT,     │
│ Flatpak, GRUB, initramfs-tools, Plymouth                                 │
├──────────────────────────────────────────────────────────────────────────┤
│ Kernel Linux: DRM/KMS, evdev, sysfs, ALSA, rede, filesystems, firmware   │  Debian
└──────────────────────────────────────────────────────────────────────────┘
```

## 2. Repositórios e direção das dependências

| Repositório | Conteúdo hoje | Versão |
|---|---|---|
| `glove` | 47 crates em `crates/` (compositor, apps, libs internas `apptheme`, `power`, `recorder`), `data/` (sessão, login, GRUB, Plymouth, ISO), `ci/`, `glove-setup-tool.sh`, `locales/`, `openspec/`, `docs/` | `Cargo.toml` `[workspace.package]` = 0.15.103; tag `vX.Y.Z` |
| `glove-ui` (submódulo `ui/`) | `glove-i18n` ← `glove-paint`/`glove-config` ← `glove-ui`; `modelo/` (modelo de app) | `ui/Cargo.toml` = 0.2.136; tags `v0.2.x` |

- Direção permitida: `glove` → `glove-ui`. O `glove-ui` **não** depende de nada do repo `glove` (conferido:
  só dependências internas do próprio kit). Os crates do kit entram no `glove` como dependências por caminho
  (`path = "../../ui/crates/..."`), não como membros do workspace.
- Dentro do `glove`: compositor → glove-config, glove-paint, glove-power, glove-apptheme, glove-recorder
  (não usa glove-ui); cada app → glove-ui + glove-config; `glove-apps` → todos os apps.
- **Os apps ficam no repo `glove`** (decisão D2). Um app é uma lib com `pub fn main()`; `crates/apps` despacha
  pelo nome do executável (`crates/apps/src/main.rs`), e cada app roda em processo próprio.
- Repositório `glove-system`: **não existe e não é criado agora** (decisão D3). O papel dele ("arquitetura,
  contratos, protocolos comuns") é cumprido por este documento e pela spec `glove-system-architecture`.

## 3. Cadeia de vida do sistema (como é hoje)

1. **Firmware → GRUB.** GRUB instalado pelo `glove-installer` (`crates/installer/src/motor.rs`): UEFI com
   `--bootloader-id=Glove` (e `--removable` no disco inteiro) ou BIOS `i386-pc`. `/etc/default/grub` é escrito
   pelo instalador; o pacote `glove-os` acrescenta `/etc/default/grub.d/glove-os.cfg` e `/etc/grub.d/06_glove`.
   **Sem Secure Boot** (GRUB não assinado; `docs/USAGE.md`).
2. **Kernel + initramfs** do Debian (`initramfs-tools`, `update-initramfs`). Tela de partida: Plymouth com os
   temas `glove`, `glove-modern`, `glove-modern-dark` (`data/plymouth`, `data/glove-os/boot-screen`).
3. **PID 1: systemd** (`systemd-sysv` na lista da ISO). O Glove instala as unidades de sistema
   `glove-login.service` (Alias `display-manager.service`) e `glove-battery.service` (só Chromebook), e o gancho
   `system-sleep` da bateria. Nenhuma unidade de usuário.
4. **Login:** `glove-login.service` → `/usr/lib/glove/glove-login-greetd` (gera `/run/glove/greetd.toml`, `exec`
   greetd no vt7) → greetd roda `glove --greeter` como `_greetd` → o compositor abre `glove-login`, que fala o
   IPC do greetd (`crates/login/src/greetd.rs`). O PAM do login é o do greetd.
5. **Sessão:** greetd executa `glove-session` (`data/glove-session`): abre `dbus-run-session` se não houver
   barramento, exporta o ambiente Wayland/XDG, importa-o no `systemctl --user`, manda o log para
   `~/.local/state/glove/session.log` e faz `exec glove --session`.
6. **Compositor:** libseat (logind) → DRM/GBM/EGL → libinput via udev; XWayland próprio; serviços de sessão
   próprios (notificações, bandeja, portal); inicia o autostart XDG, `glove-auth` e
   `glove-prefs --check-updates` (`crates/compositor/src/startup.rs`).

## 4. Quem é a autoridade de cada função

Legenda: **G** = componente Glove; **L** = componente Linux reutilizado; **G→L** = o Glove decide e pede ao Linux.

| Função | Autoridade hoje | Como o Glove se integra (evidência) | Observação |
|---|---|---|---|
| Boot (bootloader) | L: GRUB | instalador grava; `glove-os` estiliza; Preferências usa `efibootmgr` (`crates/prefs/src/outros.rs`) | GRUB escrito em 3 lugares; sem Secure Boot |
| initramfs | L: initramfs-tools | `update-initramfs` no instalador e nas Preferências | — |
| Tela de partida | L: Plymouth | temas Glove; `glove-prefs --system-theme` troca | — |
| PID 1 / serviços | L: systemd | 2 unidades de sistema; `systemctl` por comando | nenhuma unidade de usuário |
| Gerenciador de login | L: greetd | G: `glove-login` (UI) + `glove-login-greetd` | dois caminhos de instalação do greetd (`data/install-login.sh` × `glove-login.service`) |
| Sessão/assento | L: logind via libseat | Smithay `backend_session_libseat` (`crates/compositor/src/udev.rs`) | — |
| Tampa e repouso | **G→L** | trava `handle-lid-switch` (block) e `sleep` (delay) no logind; o Glove executa a ação do `HandleLidSwitch*` (`crates/compositor/src/lock.rs`) | duplicação consciente desde 0.15.100 |
| Desligar/reiniciar/suspender | L: systemd/logind | `systemctl poweroff/reboot/suspend` (compositor, login, power) | não usa o D-Bus do logind para isso |
| Dispositivos (descoberta) | L: kernel + udev | Smithay `backend_udev`/libinput; montagens lidas em `/proc/mounts` a cada 1 s | não há serviço de dispositivos Glove |
| Discos/montagem | L: UDisks2 | D-Bus zbus (`crates/disks/src/udisks.rs`), `udisksctl`, `gio mount` | — |
| Bateria | **G** (lê sysfs) | `/sys/class/power_supply` (`crates/power/src/lib.rs`); Chromebook: `glove-battery` como root | não usa UPower |
| Brilho | L: logind | `SetBrightness` via `busctl`; teclado com recurso direto ao sysfs | — |
| Rede | L: NetworkManager | `nmcli` | não usa o D-Bus do NM |
| Bluetooth | L: BlueZ | `bluetoothctl`, `rfkill` | — |
| Áudio | L: PipeWire | `wpctl`, `pw-dump`, `pw-play`/`pw-cat`/`pw-record` | — |
| Impressão | L: CUPS | `lp`, `lpstat`, `lpoptions`, `lpadmin` | — |
| Autenticação (login) | L: PAM via greetd | `glove-login` só repassa as perguntas | — |
| Autenticação (bloqueio) | L: PAM | `dlopen("libpam.so.0")`, serviço `glove` (ou `login`) (`lock.rs`) | `/etc/pam.d/glove` |
| Autorização (polkit) | L: polkit | G: agente `glove-auth` em `/org/glove/PolkitAgent` | — |
| Privilégio nos apps | **G** com `sudo -S` | Preferências, Central de Apps e instalador mandam a senha ao `sudo -S` (`crates/prefs/src/admin.rs`) | não passa pelo polkit |
| Segredos | L: Secret Service (gnome-keyring) | `glove-keychain` é cliente | — |
| Notificações | **G** | `org.freedesktop.Notifications` no compositor (`avisos.rs`) | — |
| Bandeja | **G** | `org.kde.StatusNotifierWatcher` no compositor (`bandeja.rs`) | — |
| Portais | L: xdg-desktop-portal | G: `glove-portal` (FileChooser, Settings, ScreenCast, FileManager1); o compositor monta `~/.local/share/glove/portals` e para os portais do usuário | — |
| Compartilhar a tela | L: xdg-desktop-portal + PipeWire | G: `glove-chooser` pergunta o monitor, ou o tamanho de uma tela virtual nova (`virtual_head.rs`: uma saída sem placa, à direita dos monitores, com relógio próprio, que some com a conexão que a pediu); o compositor (`screencast.rs`) entrega os quadros ao `glove-portal` por um socket local, em memória compartilhada, e ele os publica num nó do PipeWire (`cast.rs`) | só monitor inteiro, em BGRx, até 30 FPS e só quando a tela muda; uma tela virtual por vez; sem janela nem controle remoto (`RemoteDesktop`); no FreeBSD não há |
| Autostart XDG | **G** | o compositor executa `~/.config/autostart` e `/etc/xdg/autostart` | papel que o systemd-xdg-autostart-generator faria |
| Barramento da sessão | L: D-Bus | `dbus-run-session` quando não há barramento | pode existir ao lado do barramento do systemd do usuário |
| Logs | **G** (arquivo) | `tracing` em stderr → `~/.local/state/glove/session.log` | fora do journald |
| Pacotes | L: APT/dpkg + Flatpak | pacotes `.deb` montados à mão com `dpkg-deb`; Central de Apps e Preferências chamam `apt-get`/`flatpak` | sem `debian/` nem debhelper |
| Repositório | G: GitHub Pages | `ci/repositorios.sh` (apt-ftparchive, gpg), refeito a cada tag | sem histórico de versões no `pool/` |
| Atualizações | G→L | `novidades.json` + `apt list --upgradable`; aplica `apt-get full-upgrade` | sem rollback |
| Instalação | **G** | `glove-installer` (sfdisk, unsquashfs, useradd, grub-install) | sem Calamares nem debian-installer |
| ISO | G sobre live-build | `build_iso()` em `glove-setup-tool.sh`, `data/iso/` | live-build com `sed` aplicado |
| Recuperação | — | `glove-backup` só copia a pasta pessoal | sem entrada de recuperação nem snapshot do sistema |
| Ferramentas de linha de comando | L: GNU coreutils etc. | os apps chamam ~40 programas externos (seção 6) | — |

## 5. Contratos e interfaces do Glove

**Para fora (padrões, versionados pela especificação de origem):**
- Wayland: só protocolos padrão do Smithay (xdg-shell, decoration, fractional-scale, cursor-shape,
  pointer-gestures, viewporter, xdg-activation, dmabuf, data-device, xwayland-shell). Nenhum protocolo próprio.
- D-Bus exportado: `org.freedesktop.Notifications`, `org.kde.StatusNotifierWatcher`,
  `org.freedesktop.PolicyKit1.AuthenticationAgent`, `org.freedesktop.impl.portal.desktop.glove`
  (FileChooser, Settings, ScreenCast), `org.freedesktop.FileManager1`.
- D-Bus consumido: login1 (Manager e Session), PolicyKit1, UDisks2, Secret Service, Notifications,
  AccountsService.
- Sessão: `XDG_CURRENT_DESKTOP=Glove`, `wayland-sessions/glove.desktop`, IPC do greetd.

**Internos (contratos do Glove, hoje sem versão explícita):**

| Contrato | Forma | Produtor → consumidor | Onde |
|---|---|---|---|
| Menus globais | socket `$XDG_RUNTIME_DIR/glove-menus-<WAYLAND_DISPLAY>`, texto com TAB (`HELLO`, `BEGIN`, `MENU`, `ITEM`, `CTX`…; resposta `ACT`) | apps (glove-ui) → compositor | `crates/compositor/src/menus.rs` |
| Configuração | `~/.config/glove/config.toml` (inotify), `environment.conf`, arquivos por app | Preferências ↔ compositor ↔ apps | `ui/crates/config` |
| Telas | `$XDG_RUNTIME_DIR/glove-outputs` | compositor → Preferências | `ui/crates/config/src/lib.rs` |
| Login | `/etc/glove/login/config.toml`, `/etc/glove/greetd.toml`, `/etc/glove/autologin`, `/run/glove/greetd.toml` | pacote/Preferências → `glove-login-greetd` | `data/glove-login-greetd` |
| Instância única | `glove-notes.sock`, `glove-ejected`, `glove-quiet` | apps | — |
| Lembretes na mesa | `app_id` `glove.Notes.<n>` (uma janela por nota) e `~/.local/share/glove/notes/places` (`<n>` TAB monitor TAB x TAB y); o app guarda `<n>.rtf`, `<n>.color`, `<n>.meta` | Lembretes ↔ compositor | `crates/compositor/src/stickies.rs`, `crates/notes/src/main.rs` |
| Depuração | `glove-ctl` (só com `GLOVE_DEBUG_CTL`), `GLOVE_PROF`, `GLOVE_BACKEND` etc. | testes → compositor | `crates/compositor/src/main.rs` |
| Novidades | `novidades.json` no repositório | CI → Preferências | `ci/repositorios.sh`, `crates/prefs/src/atualizar.rs` |

## 6. Programas externos usados em tempo de execução

- Sistema: `systemctl`, `loginctl`, `busctl`, `timedatectl`, `hostnamectl`, `efibootmgr`,
  `plymouth-set-default-theme`, `update-alternatives`, `update-initramfs`, `update-grub`, `sudo`, `modprobe`,
  `useradd`, `usermod`, `chpasswd`, `passwd`, `dbus-update-activation-environment`, `xdg-user-dirs-update`.
- Integração do desktop: `gsettings`, `xdg-open`, `xdg-mime`, `gio`, `fc-*`, `notify-send`, `spd-say`.
- Mídia e documentos: `ffmpeg`, `ffprobe`, `mpv`, `pdftoppm`, `pdfinfo`, `zip`, `unzip`, `tar`, `wimlib-imagex`.
- Rede, dispositivos, impressão: `nmcli`, `bluetoothctl`, `rfkill`, `wpctl`, `pw-*`, `lp*`, `udisksctl`, `lsblk`,
  `ip`, `curl`, `journalctl`, `apt-get`, `apt`, `dpkg`, `flatpak`, `gpg`.

Esta lista é o contrato implícito do Glove com o userland: trocar qualquer um deles (Fase 5, coreutils)
exige conferir estes chamadores.

## 7. Decisões (ADR)

Formato: decisão — motivo — alternativa descartada.

- **D1. Linux e Debian continuam a fundação.** Kernel, drivers, firmware, Mesa e os serviços da seção 4
  continuam do Debian 13. — O Glove não tem hoje nenhum componente que substitua um serviço de sistema; tudo
  o que é dele roda por cima. — Descartado: escrever kernel, drivers ou base própria.
- **D2. Apps no repo `glove`; kit no `glove-ui`.** O multi-call `glove-apps` e as versões casadas
  (`glove` sobe a versão do kit quando o kit muda) dependem disso. — Descartado: separar os apps ou fundir
  o kit.
- **D3. `glove-system` é documento antes de ser repositório.** Contratos ficam neste arquivo e na spec.
  Um repositório só nasce quando houver código compartilhado por dois consumidores, API própria, testes
  e ciclo de versão (seção 9). — Descartado: criar agora os 6 repositórios do roteiro.
- **D4. Um componente novo começa como convidado, não como dono.** Ele roda ao lado do componente Linux
  (unidade systemd, cliente D-Bus, ferramenta), com o anterior como recurso, antes de assumir a função.
  — É o que já funcionou na tampa (0.15.100): trava do logind + ação feita pelo Glove, com logind intacto.
- **D5. Integração por interfaces padrão.** D-Bus, PAM, logind, udev, portais e protocolos Wayland padrão.
  Protocolo próprio só quando nenhum padrão serve, e então documentado aqui com versão
  (o socket de menus é o caso hoje). — Descartado: barramento de mensagens próprio.
- **D6. Rust por preferência.** Componente novo em Rust; programa maduro do Linux é reutilizado se
  reescrever não traz ganho medido.
- **D7. Autoridade única por função.** Cada linha da seção 4 tem um dono. Um segundo gerenciador
  (de serviços, de dispositivos, de pacotes) só entra com a coexistência escrita: quem decide, quem executa,
  quem é o recurso.
- **D8. Tudo pela GPU continua valendo** para o que o Glove desenha (regra forte do projeto); não muda
  com esta arquitetura.

## 8. Políticas

- **Compatibilidade.** Não quebrar: apps Wayland e X11 (XWayland), apps GTK/Qt/Flatpak, portais, D-Bus,
  PAM, scripts que chamam os programas da seção 6, sessões em outros gerenciadores de login (GDM, LightDM
  continuam funcionando com `glove.desktop`). Mudança que quebre algo disso precisa de proposta OpenSpec
  com motivo e caminho de migração.
- **Segurança.** Menor privilégio: serviço root só com motivo (hoje: `glove-battery` no Chromebook).
  Senha nunca em linha de comando nem em log. Entrada de arquivo e de IPC validada. Pacotes e repositório
  assinados (já: `InRelease`/`Release.gpg`). Pendências conhecidas na seção 10.
- **Versões.** `glove`: uma versão para o produto (`Cargo.toml`), commit "Glove OS X.Y.Z" + tag `vX.Y.Z`
  publica pacotes, repositório e ISO. `glove-ui`: versão própria, publicada antes do `glove` quando muda.
  Componente de sistema futuro: versão própria e tabela de compatibilidade com a versão do Glove.
  Contrato interno da seção 5 que mudar de forma incompatível ganha número de versão no próprio protocolo.
- **Rollback.** Todo componente novo diz como voltar ao anterior em uma ação (ex.: `glove-login`: o `prerm`
  já devolve o gerenciador de login anterior; `glove-os`: o `postrm` desfaz os `dpkg-divert`).
- **Testes.** Unidade e integração no CI; telas só na sessão oculta (Xvfb + winit); componentes de sistema
  (init, boot, dispositivos, pacotes) primeiro em QEMU/VM, nunca na máquina de desenvolvimento.
- **Logs.** Cada componente diz onde loga. Componentes de sistema novos logam no journald.

## 9. Quando um componente ganha repositório próprio

Todos os critérios, verificáveis:
1. tem ao menos um consumidor fora do próprio componente e uma API documentada (seção 5);
2. tem testes que rodam sem o resto do Glove;
3. tem versão própria e ciclo de publicação próprio;
4. a fronteira com o `glove` está escrita neste documento (o que ele faz, o que não faz, quem é o dono da função);
5. a extração não muda o comportamento do Glove OS para o usuário.

## 10. Riscos e pendências encontrados no inventário

| # | Achado | Evidência | Peso | Onde tratar |
|---|---|---|---|---|
| R1 | Sem Secure Boot (GRUB não assinado) | `docs/USAGE.md`, `crates/installer/src/motor.rs` | alto | `03-glove-boot` |
| R2 | Sem rollback do sistema nem entrada de recuperação; `full-upgrade` direto | `crates/prefs/src/outros.rs`, `crates/prefs/src/atualizar.rs` | alto | `05-glove-packages` / `03-glove-boot` |
| R3 | Repositório refeito a cada tag sem versões anteriores no `pool/` (não dá para voltar um pacote) | `ci/repositorios.sh` | médio | `05-glove-packages` |
| R4 | `.deb` montados por script de shell, sem `debian/` | `glove-setup-tool.sh` | médio | `05-glove-packages` |
| R5 | Privilégio nos apps por `sudo -S` em vez de polkit | `crates/prefs/src/admin.rs`, appcenter, installer | médio | proposta própria (antes de `02`) |
| R6 | GRUB configurado em 3 lugares | instalador, `glove-os`, `grub_screen` | médio | `03-glove-boot` |
| R7 | Dois caminhos de instalação do greetd e do gerenciador de login | `data/install-login.sh`, `install.sh`, `glove-setup-tool.sh` | baixo | limpeza |
| R8 | Logs fora do journald | `data/glove-session` | baixo | `02-glove-init` |
| R9 | Autostart XDG e barramento da sessão feitos pelo Glove, ao lado do systemd do usuário | `startup.rs`, `glove-session` | baixo | `02-glove-init` |
| R10 | Bateria por sysfs (sem UPower); montagens por leitura de `/proc/mounts` a cada 1 s | `crates/power`, `main.rs` | baixo | `04-glove-device` |
| R11 | Contratos internos (socket de menus, `glove-outputs`) sem versão | `menus.rs` | baixo | quando mudarem |
| R12 | `live-build` corrigido com `sed`; versões lidas por regex em scripts | `glove-setup-tool.sh` | baixo | `05-glove-packages` |

## 11. Ajustes ao roteiro (propostos; nada iniciado)

1. **Antes do `02-glove-init`, uma etapa de consolidação** que não troca nenhum dono: R5 (privilégio por
   polkit), R7 (um caminho só de login), R8/R9 (logs no journald, sessão como unidades de usuário do systemd
   com `graphical-session.target`). Isso dá ao init futuro uma sessão com fronteiras claras para supervisionar.
2. **`05-glove-packages` sobe para antes do `03-glove-boot`** na parte de empacotamento (R3, R4, R12): um
   `debian/` de verdade, repositório com histórico e versões fixas são pré-requisito de rollback e de boot
   de recuperação.
3. **`03-glove-boot` começa por Secure Boot com shim + GRUB assinado do Debian** (R1) e por uma entrada de
   recuperação, antes de qualquer gerenciador de boot próprio; UKI fica como avaliação.
4. **`04-glove-device` nasce como biblioteca, não serviço:** juntar o que hoje está espalhado (sysfs de
   bateria e brilho, `/proc/mounts`, eventos de udev, UDisks2) atrás de uma API usada pelo compositor e pelas
   Preferências; UPower como fonte quando existir.
5. **`06-glove-coreutils` usa a lista da seção 6** como corpus de compatibilidade.
6. **`02-glove-init` continua para depois**, em QEMU, sem tocar no PID 1 da máquina de desenvolvimento.
