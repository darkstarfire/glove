#!/bin/sh
# Glove setup tool: builds and installs on any Linux, uninstalls, makes the packages
# (.deb, Slackware .tgz, .rpm, Arch), enables the login screen and builds the live ISO.
# Messages are in English; in Portuguese when the system locale is Portuguese.
# Help: ./glove-setup-tool.sh help
set -e
cd "$(dirname "$0")"
root_dir=$(pwd)
# The tool itself by its full path, to run again as root: "sh glove-setup-tool.sh", a
# call from another folder or a copy without the execute bit all work this way.
self="$root_dir/$(basename "$0")"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# A test version (0.16.0-teste.3, the Testes channel) is 0.16.0~teste.3 in the package: the
# tilde puts it below 0.16.0 and above every 0.15 (canais-de-atualizacao).
version=$(echo "$version" | sed 's/-teste\./~teste./')
arch=$(uname -m)
out_dir="$root_dir/pacotes"
# The modern icon theme (mide-icons, the Mide project's fork of WhiteSur), packaged as
# glove-mide-icons from this fixed commit. Its own version: bump both when updating.
# The browser (Jangada, its own repository): the version the Glove OS ships.
jangada_version=2.3.5
# Glove Code (the editor, its own repository: github.com/fabioaacarneiro/glove-code): the .deb of
# its release goes into the apt repository beside Glove, which depends on it.
glove_code_version=1.5.21
# Glove Forms (the designer of the screens, gforms; its own repository:
# github.com/fabioaacarneiro/glove-forms): the same, its .deb beside Glove, which depends on it.
glove_forms_version=0.3.14
# Glove Nearby (finds and pairs the computers with Glove on the network; its own repository:
# github.com/fabioaacarneiro/glove-nearby): the same.
glove_nearby_version=0.7.0
# The Calculator (glove-calc; its own repository: github.com/fabioaacarneiro/glove-calc, a Glove
# Code project with Glove Forms screens; it was crates/calc here): the same, its .deb beside
# Glove, which depends on it.
glove_calc_version=0.1.0
# The Network Utility (glove-netutil; its own repository: github.com/fabioaacarneiro/glove-netutil,
# a Glove Code project with Glove Forms screens; it was crates/netutil here): the same.
glove_netutil_version=0.1.0
# The driver of the Goodix 27c6:55b4 fingerprint readers (its own repository, a fork:
# github.com/fabioaacarneiro/libfprint-goodix55b4-milan): the .deb of its release goes into the
# apt repository and, as a file, into the ISO. It takes the place of libfprint-2-2, so only the
# computers with one of these readers install it.
goodix_driver_version=1.94.100.m11-2
goodix_driver_sha256=d5427aa8683039fff7f1c5df5d655e7722b499b2286030513989911c5b090df5
# Slackware 15.0: o GTK 4 e o compilador dele são velhos para o WebKitGTK atual; nele a
# Jangada fica na 1.15 (a do motor do Chromium).
jangada_version_slack15=1.15.1
mide_icons_repo="https://github.com/fabioaacarneiro/mide-icons"
mide_icons_commit=11f848417aba8abbb2889439d374803a6c6f0cbf
mide_icons_version=1.0
url="https://github.com/fabioaacarneiro/glove"
summary="Light Wayland desktop inspired by Mac OS X Tiger"
description="Wayland compositor with a global menu bar, a magnifying Dock, Exposé,
Dashboard and its own apps (Files, Preferences, Terminal, Text Editor and more),
with original code-drawn artwork in the style of the 2000s."

# --- utilities ----------------------------------------------------------------

# Message language: Portuguese if the system locale is Portuguese, English otherwise.
case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in pt*) lang=pt ;; *) lang=en ;; esac
# t "texto em português" "text in English"
t() { if [ "$lang" = pt ]; then printf '%s' "$1"; else printf '%s' "$2"; fi; }

msg() { printf '\033[1m==>\033[0m %s\n' "$*"; }
die() { printf '%s %s\n' "$(t 'Erro:' 'Error:')" "$*" >&2; exit 1; }
has() { command -v "$1" >/dev/null 2>&1; }

# System root to install into (for tests only: DESTDIR=/tmp/x).
sysroot=${DESTDIR:-}

# Runs as root: directly if already root (or testing in a DESTDIR), else through sudo (or doas).
root() {
    if [ "$(id -u)" = 0 ] || [ -n "$sysroot" ]; then "$@"
    elif has sudo; then sudo "$@"
    elif has doas; then doas "$@"
    else die "$(t "precisa de root para: $*" "root is needed for: $*")"; fi
}

ask() {
    # ask "question" y|n (the default answer)  ->  0 = yes
    if [ "$lang" = pt ]; then yes_key=S; else yes_key=Y; fi
    if [ "$2" = y ]; then op="[$yes_key/n]"; else op="[$(echo $yes_key | tr SY sy)/N]"; fi
    printf '%s %s ' "$1" "$op"
    read -r r || r=""
    [ -z "$r" ] && r=$2
    case "$r" in y|Y|yes|s|S|sim) return 0 ;; *) return 1 ;; esac
}

# The distribution, by the package manager that exists.
distro() {
    if has apt-get; then echo debian
    elif has dnf; then echo fedora
    elif has pacman; then echo arch
    elif has zypper; then echo suse
    elif has xbps-install; then echo void
    elif has apk; then echo alpine
    elif [ -f /etc/slackware-version ]; then echo slackware
    else echo other; fi
}

# The maintainer's e-mail for the packages: the Git one; in CI (no Git identity), the
# author of the commit being packaged.
maintainer_email() {
    git config user.email 2>/dev/null || git log -1 --format=%ae 2>/dev/null || echo glove@localhost
}

# --- dependencies ---------------------------------------------------------------

install_deps() {
    d=$(distro)
    msg "$(t "Instalando o que falta para compilar ($d)" "Installing what’s missing to build ($d)")"
    case $d in
        debian) root apt-get install -y build-essential pkg-config cmake libudev-dev libinput-dev libseat-dev \
                    libgbm-dev libdrm-dev libxkbcommon-dev libegl-dev libgles-dev libpipewire-0.3-dev libclang-dev fontconfig fonts-dejavu-core ;;
        fedora) root dnf install -y gcc pkgconf-pkg-config cmake systemd-devel libinput-devel libseat-devel \
                    mesa-libgbm-devel libdrm-devel libxkbcommon-devel mesa-libEGL-devel pipewire-devel clang-devel fontconfig dejavu-sans-fonts ;;
        arch)   root pacman -S --needed --noconfirm base-devel pkgconf cmake systemd-libs libinput seatd mesa libdrm \
                    libxkbcommon libpipewire clang fontconfig ttf-dejavu ;;
        suse)   root zypper install -y gcc pkg-config cmake systemd-devel libinput-devel libseat-devel libgbm-devel \
                    libdrm-devel libxkbcommon-devel Mesa-libEGL-devel pipewire-devel clang-devel fontconfig dejavu-fonts ;;
        void)   root xbps-install -Sy base-devel pkg-config cmake eudev-libudev-devel libinput-devel libseat-devel \
                    mesa-devel libdrm-devel libxkbcommon-devel pipewire-devel clang-devel fontconfig dejavu-fonts-ttf ;;
        alpine) root apk add build-base pkgconf cmake eudev-dev libinput-dev seatd-dev mesa-dev libdrm-dev \
                    libxkbcommon-dev pipewire-dev clang-dev fontconfig font-dejavu ;;
        slackware) echo "$(t "Slackware: a instalação completa já traz quase tudo; falta só o seatd (libseat), pelo SlackBuilds.org." "Slackware: a full installation already has almost everything; only seatd (libseat) is missing, from SlackBuilds.org.")" ;;
        *) echo "$(t "Instale: compilador C, pkg-config, cmake e os pacotes de desenvolvimento de udev, libinput, libseat, gbm, libdrm, xkbcommon, EGL, PipeWire e libclang." "Install: a C compiler, pkg-config, cmake and the development packages for udev, libinput, libseat, gbm, libdrm, xkbcommon, EGL, PipeWire and libclang.")" ;;
    esac
    if ! has cargo; then
        echo
        echo "$(t "Falta o Rust (1.89 ou mais novo). O jeito mais simples, em qualquer distribuição:" "Rust (1.89 or newer) is missing. The simplest way, on any distribution:")"
        echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    fi
}

# --- build ------------------------------------------------------------------------

# glove-ui (the apps' library) is a Git submodule in ui/. This brings it to the version
# this Glove asks for. "git pull" does not update the submodule by itself: without
# this, the new Glove builds against the old glove-ui and fails.
update_submodule() {
    if [ -d .git ] && has git; then
        if [ ! -f ui/Cargo.toml ]; then
            msg "$(t "Baixando a glove-ui (submódulo)" "Downloading glove-ui (submodule)")"
        fi
        # A developer may have glove-ui ahead of the recorded version: leave it alone then.
        reg=$(git ls-tree HEAD ui 2>/dev/null | awk '{print $3}')
        current=$(git -C ui rev-parse HEAD 2>/dev/null || true)
        if [ -n "$current" ] && [ -n "$reg" ] && [ "$current" != "$reg" ] && git -C ui merge-base --is-ancestor "$reg" "$current" 2>/dev/null; then
            return 0
        fi
        git submodule sync --quiet
        git submodule update --init --recursive || die "$(t "não deu para atualizar a glove-ui (pasta ui/); rode: git submodule update --init --recursive" "could not update glove-ui (ui/ folder); run: git submodule update --init --recursive")"
    elif [ ! -f ui/Cargo.toml ]; then
        die "$(t "falta a pasta ui/ (glove-ui): clone com git clone --recursive" "the ui/ folder (glove-ui) is missing: clone with git clone --recursive")"
    fi
}

compile() {
    update_submodule
    # Run with sudo: root does not see the Rust that rustup put in the user's home.
    if ! has cargo && [ "$(id -u)" = 0 ] && [ -n "${SUDO_USER:-}" ]; then
        die "$(t "rode sem o sudo: ./glove-setup-tool.sh install (o Rust é da sua conta, e o script pede a senha só nos passos que precisam)" "run it without sudo: ./glove-setup-tool.sh install (Rust belongs to your account, and the script asks for the password only where needed)")"
    fi
    has cargo || die "$(t "falta o Rust (cargo). Rode: ./glove-setup-tool.sh deps" "Rust (cargo) is missing. Run: ./glove-setup-tool.sh deps")"
    # The Rust of some distributions (Debian 13 has 1.85) is older than the one the
    # dependencies need: say so plainly instead of letting the build fail.
    need=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml | head -1)
    have=$(rustc --version 2>/dev/null | awk '{print $2}')
    if [ -n "$need" ] && [ -n "$have" ] && [ "$(printf '%s\n%s\n' "$need" "$have" | sort -V | head -1)" != "$need" ]; then
        die "$(t "o Glove precisa do Rust $need ou mais novo (este é o $have). Instale pelo rustup: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh  (ou: rustup update)" "Glove needs Rust $need or newer (this is $have). Install it with rustup: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh  (or: rustup update)")"
    fi
    msg "$(t "Compilando o Glove $version (alguns minutos)" "Building Glove $version (a few minutes)")"
    if has pkg-config && pkg-config --exists libpipewire-0.3 && ! pkg-config --atleast-version=0.3.65 libpipewire-0.3; then
        # Slackware 15.0: its PipeWire is too old for sharing the screen; all the rest works.
        cargo build --release --locked --workspace --exclude glove-portal
        cargo build --release --locked -p glove-portal --no-default-features
    else
        cargo build --release --locked
    fi
}

# The app shortcuts (glove-files, glove-prefs…) are links to glove-apps: the names
# come from glove-apps itself (crates/apps/src/main.rs), not from the links that its
# build.rs leaves in target/ (where they land depends on the Cargo version).
app_links() {
    sed -n 's/^ *"\([a-z][a-z-]*\)" => .*/\1/p' crates/apps/src/main.rs | sort
}

# Stages the installation in $1 (a temporary folder) with the prefix $2.
# $3 = PAM style: debian (common-auth) or other (system-auth).
stage() {
    dest=$1; prefix=$2; pam=$3
    # Always build first: cargo only redoes what is missing or changed (seconds when
    # nothing did). Checking for one or two programs was a trap: after a "git pull", or
    # with a partial build, it staged old programs, or stopped on a missing one.
    # stage_no_build: the Arch recipe calls this right after its own build.
    [ -n "${stage_no_build:-}" ] || compile
    for b in glove glove-apps glove-portal glove-chooser glove-battery glove-art glove-hid-id glove-fingerprint-check glove-askpass libpam_glove.so; do
        [ -x "target/release/$b" ] || die "$(t "falta o programa target/release/$b; compile com: cargo build --release" "the program target/release/$b is missing; build with: cargo build --release")"
    done
    [ "$(app_links | wc -l)" -ge 30 ] || die "$(t "não achei a lista de apps em crates/apps/src/main.rs" "could not find the app list in crates/apps/src/main.rs")"
    bin="$dest$prefix/bin"
    mkdir -p "$bin"
    for b in glove glove-apps glove-portal glove-chooser glove-battery; do
        install -m 755 "target/release/$b" "$bin/$b"
    done
    for a in $(app_links); do
        ln -sf glove-apps "$bin/$a"
    done
    install -m 755 data/glove-session "$bin/glove-session"
    # Login screen: the glove-login service (greetd with Glove's configuration).
    # To enable: sudo systemctl enable --force glove-login
    mkdir -p "$dest$prefix/lib/glove" "$dest$prefix/lib/systemd/system"
    install -m 755 data/glove-login-greetd "$dest$prefix/lib/glove/glove-login-greetd"
    install -m 755 data/glove-nvidia-early "$dest$prefix/lib/glove/glove-nvidia-early"
    install -m 755 data/glove-nvidia-uncompress "$dest$prefix/lib/glove/glove-nvidia-uncompress"
    # Custom keyboards: the user of the session gets the configuration interface, and only it
    # (the typing ones stay closed). Before 73-seat-late.rules, which gives the access.
    install -m 755 target/release/glove-hid-id "$dest$prefix/lib/glove/glove-hid-id"
    udev_rules="$prefix/lib/udev/rules.d"
    mkdir -p "$dest$udev_rules"
    sed "s|@PREFIX@|$prefix|" data/60-glove-keyboard.rules > "$dest$udev_rules/60-glove-keyboard.rules"
    chmod 644 "$dest$udev_rules/60-glove-keyboard.rules"
    sed "s|@PREFIX@|$prefix|" data/glove-login.service > "$dest$prefix/lib/systemd/system/glove-login.service"
    chmod 644 "$dest$prefix/lib/systemd/system/glove-login.service"
    sed "s|@PREFIX@|$prefix|" data/glove-nvidia-early.service > "$dest$prefix/lib/systemd/system/glove-nvidia-early.service"
    chmod 644 "$dest$prefix/lib/systemd/system/glove-nvidia-early.service"
    sed "s|@PREFIX@|$prefix|" data/glove-nvidia-uncompress.service > "$dest$prefix/lib/systemd/system/glove-nvidia-uncompress.service"
    chmod 644 "$dest$prefix/lib/systemd/system/glove-nvidia-uncompress.service"
    install -m 644 data/glove-grub-theme.service "$dest$prefix/lib/systemd/system/glove-grub-theme.service"
    # Chromebook battery the firmware does not recognise: glove-battery reads it from
    # the EC as root (the service only runs on Chromebooks) and a sleep hook checks it
    # while suspended.
    sed "s|@PREFIX@|$prefix|" data/glove-battery.service > "$dest$prefix/lib/systemd/system/glove-battery.service"
    chmod 644 "$dest$prefix/lib/systemd/system/glove-battery.service"
    mkdir -p "$dest$prefix/lib/systemd/system-sleep"
    sed "s|@PREFIX@|$prefix|" data/glove-battery.sleep > "$dest$prefix/lib/systemd/system-sleep/glove-battery"
    chmod 755 "$dest$prefix/lib/systemd/system-sleep/glove-battery"
    # Glove Init (only the Testes channel has it): PID 1, the supervisor, glove-seat and the
    # glove-svc command, one program. Nothing changes until it is turned on in Preferences.
    if [ -x target/release/glove-init ]; then
        install -m 755 target/release/glove-init "$dest$prefix/lib/glove/glove-init"
        ln -sf ../lib/glove/glove-init "$bin/glove-svc"
        mkdir -p "$dest$prefix/lib/glove/canal-testes.d" "$dest/usr/share/polkit-1/rules.d"
        install -m 755 data/init/canal-testes-glove-init "$dest$prefix/lib/glove/canal-testes.d/glove-init"
        install -m 644 data/init/49-glove-init.rules "$dest/usr/share/polkit-1/rules.d/49-glove-init.rules"
    fi
    # Session entry (every login screen reads /usr/share/wayland-sessions).
    mkdir -p "$dest/usr/share/wayland-sessions"
    sed "s|^Exec=.*|Exec=$prefix/bin/glove-session|" data/glove.desktop > "$dest/usr/share/wayland-sessions/glove.desktop"
    chmod 644 "$dest/usr/share/wayland-sessions/glove.desktop"
    # The three window buttons in the GTK apps (Firefox): a GSettings default only for
    # the Glove session. The packages' triggers compile the schemas; a direct install here.
    mkdir -p "$dest/usr/share/glib-2.0/schemas"
    install -m 644 data/glib/90_glove.gschema.override "$dest/usr/share/glib-2.0/schemas/90_glove.gschema.override"
    if [ -z "$dest" ] && has glib-compile-schemas; then
        glib-compile-schemas /usr/share/glib-2.0/schemas 2>/dev/null || true
    fi
    # PAM for unlocking the screen (only checks the password).
    mkdir -p "$dest/etc/pam.d"
    if [ "$pam" = debian ]; then
        printf '# Glove screen unlock\nauth    optional  pam_faildelay.so delay=2000000\n@include common-auth\n@include common-account\n' > "$dest/etc/pam.d/glove"
    else
        printf '# Glove screen unlock\nauth     include  system-auth\naccount  include  system-auth\n' > "$dest/etc/pam.d/glove"
    fi
    chmod 644 "$dest/etc/pam.d/glove"
    # The login screen with a finger (see data/pam): the module, the program that reads the
    # finger and the PAM service, which only glove-login-greetd uses.
    if [ -f target/release/libpam_glove.so ] && [ -x target/release/glove-fingerprint-check ]; then
        install -m 644 target/release/libpam_glove.so "$dest$prefix/lib/glove/pam_glove.so"
        install -m 755 target/release/glove-fingerprint-check "$dest$prefix/lib/glove/glove-fingerprint-check"
        sed "s|/usr/lib/glove/|$prefix/lib/glove/|g" "data/pam/glove-login.$pam" > "$dest/etc/pam.d/glove-login"
        chmod 644 "$dest/etc/pam.d/glove-login"
        # The requests of polkit too. Only where polkit keeps its own file in /usr/lib (Debian):
        # in other places /etc/pam.d/polkit-1 may be of the polkit package.
        if [ "$pam" = debian ]; then
            sed "s|/usr/lib/glove/|$prefix/lib/glove/|g" data/pam/polkit-1.debian > "$dest/etc/pam.d/polkit-1"
            chmod 644 "$dest/etc/pam.d/polkit-1"
            # And the commands of the apps with sudo (sudo -A). A mistake in sudoers would leave
            # the computer without sudo: checked before it goes in.
            install -m 755 target/release/glove-askpass "$dest$prefix/lib/glove/glove-askpass"
            sed "s|/usr/lib/glove/|$prefix/lib/glove/|g" data/pam/glove-sudo > "$dest/etc/pam.d/glove-sudo"
            chmod 644 "$dest/etc/pam.d/glove-sudo"
            # sudo in the Terminal. Without these files, the sudoers below would lock sudo out.
            for f in glove-terminal glove-terminal-i; do
                sed "s|/usr/lib/glove/|$prefix/lib/glove/|g" "data/pam/$f" > "$dest/etc/pam.d/$f"
                chmod 644 "$dest/etc/pam.d/$f"
            done
            if ! has visudo || visudo -cqf data/sudoers-glove; then
                mkdir -p "$dest/etc/sudoers.d"
                install -m 440 data/sudoers-glove "$dest/etc/sudoers.d/glove"
            fi
        fi
    fi
    # More inotify instances: the default 128 per user runs out with an editor and a few
    # apps open, and then Glove apps stop seeing configuration changes (the theme).
    mkdir -p "$dest$prefix/lib/sysctl.d"
    printf '# Glove: every app watches its configuration with inotify\nfs.inotify.max_user_instances = 1024\n' > "$dest$prefix/lib/sysctl.d/60-glove-inotify.conf"
    chmod 644 "$dest$prefix/lib/sysctl.d/60-glove-inotify.conf"
    # Icon theme (drawn by code, the same as the glove-icons repository).
    target/release/glove-art icons "$dest$prefix/share/icons/Glove" >/dev/null
    # Wallpapers (the Glove OS one is the default).
    mkdir -p "$dest$prefix/share/glove/wallpapers"
    install -m 644 data/wallpapers/*.png "$dest$prefix/share/glove/wallpapers/"
    # The key of the Glove repositories: on Fedora and Arch the package manager checks
    # the Glove updates with it (Software Update adds the repository).
    install -m 644 data/glove-os/glove-os-repositorio.asc "$dest$prefix/share/glove/glove-os-repositorio.asc"
    # Documentation and license.
    mkdir -p "$dest$prefix/share/doc/glove"
    install -m 644 README.md LICENSE "$dest$prefix/share/doc/glove/"
    install -m 644 docs/PLANO.md docs/MEMORIA.md "$dest$prefix/share/doc/glove/"
    # Folders with the default permission (whatever the builder's umask is).
    find "$dest" -type d -exec chmod 755 {} +
    find "$dest" -type f -exec chmod go-w {} +
}

# After installing (packages and "install"): systemd sees the login screen service
# and the icon theme gets indexed.
post_install_sh='command -v systemctl >/dev/null 2>&1 && systemctl daemon-reload 2>/dev/null || true
# The wallpaper of each user for the login screen (each session keeps its copy here; the
# sticky bit lets each one replace only their own file, as in /tmp).
mkdir -p /var/lib/glove/wallpapers && chmod 1777 /var/lib/glove/wallpapers
# The inotify limit of sysctl.d/60-glove-inotify.conf, right now (not only after a reboot).
cur=$(cat /proc/sys/fs/inotify/max_user_instances 2>/dev/null || echo 0)
[ "$cur" -ge 1024 ] 2>/dev/null || { echo 1024 > /proc/sys/fs/inotify/max_user_instances; } 2>/dev/null || true
# The rule of the custom keyboards for one that is already connected.
if command -v udevadm >/dev/null 2>&1; then
  udevadm control --reload 2>/dev/null || true
  udevadm trigger --subsystem-match=hidraw --action=change 2>/dev/null || true
fi
# Chromebook battery (the service skips itself on other computers). Up to 0.14 the service
# was called glove-bateria: what an older install left enabled goes away.
if command -v systemctl >/dev/null 2>&1; then
  systemctl disable --now glove-bateria.service 2>/dev/null || true
  rm -f /etc/systemd/system/multi-user.target.wants/glove-bateria.service
  systemctl enable glove-battery.service 2>/dev/null || true
  systemctl start glove-battery.service 2>/dev/null || true
fi
# The Glove Init turned on but no longer installed (back from the Testes channel without
# turning it off): the boot goes back to the previous init now, not after 3 failed boots.
if [ -e /etc/grub.d/01_glove_init ] && [ ! -x /usr/lib/glove/glove-init ]; then
  rm -f /etc/grub.d/01_glove_init /etc/default/grub.d/glove-init.cfg
  command -v grub-editenv >/dev/null 2>&1 && grub-editenv /boot/grub/grubenv set glove_init=off glove_init_tries=0 2>/dev/null || true
  command -v update-grub >/dev/null 2>&1 && update-grub 2>/dev/null || true
fi
# Up to 0.15.1 the note of the login manager that was there before had a Portuguese name.
if [ -f /etc/glove/login/gerenciador-anterior ]; then
  [ -f /etc/glove/login/previous-manager ] || mv /etc/glove/login/gerenciador-anterior /etc/glove/login/previous-manager
  rm -f /etc/glove/login/gerenciador-anterior
fi
# Up to 0.15.0 the appearance of the login screen was stored under its Portuguese name.
login_config=/etc/glove/login/config.toml
if [ -f "$login_config" ]; then
  sed -i -e "s/^theme = \"claro\"/theme = \"light\"/" -e "s/^theme = \"listras\"/theme = \"pinstripe\"/" \
    -e "s/^theme = \"grafite\"/theme = \"graphite\"/" -e "s/^theme = \"moderno\"/theme = \"modern\"/" \
    -e "s/^theme = \"moderno-escuro\"/theme = \"modern-dark\"/" "$login_config" 2>/dev/null || true
fi
for t in /usr/share/icons/Glove /usr/local/share/icons/Glove; do
  [ -d "$t" ] && command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -f "$t" 2>/dev/null || true
done
echo "Glove installed. To use the Glove login screen: sudo systemctl enable --force glove-login"
echo "To go back to the previous one (e.g. GDM): sudo systemctl enable --force gdm"'

# Before removing: if the Glove login screen is the main one, go back to the previous
# one (the one saved by "glove-setup-tool.sh login", or the first one installed), so
# the computer is not left without a login screen.
pre_remove_sh='command -v systemctl >/dev/null 2>&1 && systemctl disable --now glove-battery.service 2>/dev/null || true
if command -v systemctl >/dev/null 2>&1 && systemctl is-enabled glove-login >/dev/null 2>&1; then
  systemctl disable glove-login 2>/dev/null || true
  previous=$(cat /etc/glove/login/previous-manager 2>/dev/null || true)
  for d in $previous gdm gdm3 lightdm sddm lxdm greetd; do
    if systemctl cat "$d.service" >/dev/null 2>&1 && systemctl enable --force "$d.service" 2>/dev/null; then
      echo "Glove: the login screen goes back to $d."
      break
    fi
  done
fi'

# Size in KB of a staged folder.
size_kb() { du -sk "$1" | cut -f1; }

# --- install / uninstall ----------------------------------------------------------

manifest_path() { echo "$1/share/glove/installed.txt"; }
# The list of an installation already in the prefix $1 (nothing if there is none). Up to
# 0.15.1 the file had a Portuguese name: an installation made then is still found by it.
existing_manifest() {
    for name in installed.txt instalados.txt; do
        if [ -f "$sysroot$1/share/glove/$name" ]; then echo "$1/share/glove/$name"; return; fi
    done
}

# Copies the staged tree ($1) to the system ($2), replacing each file by name: copies
# it as ".new" and renames it. This way Glove can be installed while it is running (a
# program in use cannot be overwritten, "Text file busy"; renamed, the current
# session keeps the old one in memory and the next one opens the new one). The
# files end up owned by root, not by whoever built them.
copy_sh='cd "$1" || exit 1
find . -type d | while IFS= read -r d; do mkdir -p "$2/${d#./}" || exit 1; done
find . ! -type d | while IFS= read -r f; do
  target="$2/${f#./}"
  rm -f "$target.new"
  cp -a "$f" "$target.new" && mv -f "$target.new" "$target" || exit 1
  if [ "$(id -u)" = 0 ]; then chown -h root:root "$target"; fi
done'

# The package manager Glove is installed with as a package (deb, rpm, arch), or nothing.
installed_package() {
    if has dpkg-query && dpkg-query -W -f='${Status}' glove 2>/dev/null | grep -q "ok installed"; then echo deb
    elif has rpm && rpm -q glove >/dev/null 2>&1; then echo rpm
    elif has pacman && pacman -Q glove >/dev/null 2>&1; then echo arch
    fi
}

install_glove() {
    prefix=${1:-/usr/local}
    case "$prefix" in /*) ;; *) die "$(t "o prefixo precisa ser um caminho absoluto" "the prefix must be an absolute path")" ;; esac
    # The build itself happens in "stage" (always: cargo only redoes what changed).
    if ! has cargo || ! has pkg-config; then
        ask "$(t "Faltam ferramentas para compilar. Instalar agora?" "Build tools are missing. Install them now?")" y && install_deps
    fi
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    case $(distro) in debian) pam_style=debian ;; *) pam_style=other ;; esac
    msg "$(t "Montando a instalação em $prefix" "Preparing the installation in $prefix")"
    stage "$tmp" "$prefix" "$pam_style"
    # List of what was installed: this is what "uninstall" deletes.
    list=$(manifest_path "$prefix")
    previous=$(existing_manifest "$prefix")
    mkdir -p "$tmp$(dirname "$list")"
    (cd "$tmp" && find . ! -type d | sed 's|^\.||' | sort) > "$tmp$list"
    echo "$list" >> "$tmp$list"
    # Also installed as a package: both use the same session entry (and the login
    # would open one version or the other). Better to keep only one.
    if [ -z "$sysroot" ]; then
        pg=$(installed_package)
        if [ -n "$pg" ]; then
            if ask "$(t "O Glove também está instalado por pacote ($pg). Os dois brigam pela mesma sessão. Remover o pacote antes de instalar?" "Glove is also installed as a package ($pg). Both use the same session. Remove the package before installing?")" y; then
                case $pg in
                    deb) root apt-get remove -y glove ;;
                    rpm) root rpm -e glove ;;
                    arch) root pacman -R --noconfirm glove ;;
                esac
            else
                echo "$(t "Aviso: com o pacote instalado, a sessão pode continuar abrindo a versão dele." "Warning: with the package installed, the session may keep running its version.")" >&2
            fi
        fi
    fi
    msg "$(t "Copiando para o sistema (pede a senha)" "Copying to the system (asks for your password)")"
    root mkdir -p "$sysroot/"
    # What the installation that was there had and this one does not (programs that changed
    # name, the old list itself) goes away, so nothing stale is left to be opened by mistake.
    stale=""
    if [ -n "$previous" ]; then
        stale=$(mktemp)
        grep -vxFf "$tmp$list" "$sysroot$previous" > "$stale" || true
    fi
    root sh -c "$copy_sh" sh "$tmp" "$sysroot" || die "$(t "a cópia para o sistema falhou" "copying to the system failed")"
    if [ -n "$stale" ]; then
        root sh -c 'while IFS= read -r f; do [ -n "$f" ] && rm -f "$2$f"; done < "$1"' sh "$stale" "$sysroot" || true
        rm -f "$stale"
    fi
    if [ -z "$sysroot" ]; then
        root sh -c "$post_install_sh"
    fi
    # O Glove Code (o editor, repositório próprio): no Debian, o pacote da release dele.
    if [ -z "$sysroot" ] && ! has gcode; then
        if [ "$(distro)" = debian ]; then
            f="$out_dir/glove-code_${glove_code_version}_amd64.deb"
            mkdir -p "$out_dir"
            if curl -fsSL --max-time 300 "https://github.com/fabioaacarneiro/glove-code/releases/download/v$glove_code_version/glove-code_${glove_code_version}_amd64.deb" -o "$f.parte" && mv "$f.parte" "$f"; then
                root apt-get install -y "$f" || echo "$(t "Aviso: o Glove Code não foi instalado." "Warning: Glove Code was not installed.")" >&2
            else
                rm -f "$f.parte"
                echo "$(t "Aviso: não deu para baixar o Glove Code." "Warning: could not download Glove Code.")" >&2
            fi
        else
            echo "$(t "O Glove Code (o editor) fica num repositório próprio: https://github.com/fabioaacarneiro/glove-code" "Glove Code (the editor) has its own repository: https://github.com/fabioaacarneiro/glove-code")"
        fi
    fi
    # O Glove Forms (o desenhador das telas, repositório próprio): o mesmo, no Debian.
    if [ -z "$sysroot" ] && ! has gforms && [ "$(distro)" = debian ]; then
        f="$out_dir/glove-forms_${glove_forms_version}_amd64.deb"
        mkdir -p "$out_dir"
        if curl -fsSL --max-time 300 "https://github.com/fabioaacarneiro/glove-forms/releases/download/v$glove_forms_version/glove-forms_${glove_forms_version}_amd64.deb" -o "$f.parte" && mv "$f.parte" "$f"; then
            root apt-get install -y "$f" || echo "$(t "Aviso: o Glove Forms não foi instalado." "Warning: Glove Forms was not installed.")" >&2
        else
            rm -f "$f.parte"
            echo "$(t "Aviso: não deu para baixar o Glove Forms." "Warning: could not download Glove Forms.")" >&2
        fi
    fi
    # O Glove Nearby (os aparelhos por perto, repositório próprio): o mesmo, no Debian.
    if [ -z "$sysroot" ] && ! has glove-nearby && [ "$(distro)" = debian ]; then
        f="$out_dir/glove-nearby_${glove_nearby_version}_amd64.deb"
        mkdir -p "$out_dir"
        if curl -fsSL --max-time 300 "https://github.com/fabioaacarneiro/glove-nearby/releases/download/v$glove_nearby_version/glove-nearby_${glove_nearby_version}_amd64.deb" -o "$f.parte" && mv "$f.parte" "$f"; then
            root apt-get install -y "$f" || echo "$(t "Aviso: o Glove Nearby não foi instalado." "Warning: Glove Nearby was not installed.")" >&2
        else
            rm -f "$f.parte"
            echo "$(t "Aviso: não deu para baixar o Glove Nearby." "Warning: could not download Glove Nearby.")" >&2
        fi
    fi
    # A Calculadora (repositório próprio): o mesmo, no Debian. Pelo dpkg, não por "has": o
    # link antigo /usr/bin/glove-calc (para o glove-apps) pode ainda estar lá.
    if [ -z "$sysroot" ] && ! dpkg -s glove-calc >/dev/null 2>&1 && [ "$(distro)" = debian ]; then
        f="$out_dir/glove-calc_${glove_calc_version}_amd64.deb"
        mkdir -p "$out_dir"
        if curl -fsSL --max-time 300 "https://github.com/fabioaacarneiro/glove-calc/releases/download/v$glove_calc_version/glove-calc_${glove_calc_version}_amd64.deb" -o "$f.parte" && mv "$f.parte" "$f"; then
            root apt-get install -y "$f" || echo "$(t "Aviso: a Calculadora não foi instalada." "Warning: the Calculator was not installed.")" >&2
        else
            rm -f "$f.parte"
            echo "$(t "Aviso: não deu para baixar a Calculadora." "Warning: could not download the Calculator.")" >&2
        fi
    fi
    # O Utilitário de Rede (repositório próprio): o mesmo, no Debian. Pelo dpkg, não por "has": o
    # link antigo /usr/bin/glove-netutil (para o glove-apps) pode ainda estar lá.
    if [ -z "$sysroot" ] && ! dpkg -s glove-netutil >/dev/null 2>&1 && [ "$(distro)" = debian ]; then
        f="$out_dir/glove-netutil_${glove_netutil_version}_amd64.deb"
        mkdir -p "$out_dir"
        if curl -fsSL --max-time 300 "https://github.com/fabioaacarneiro/glove-netutil/releases/download/v$glove_netutil_version/glove-netutil_${glove_netutil_version}_amd64.deb" -o "$f.parte" && mv "$f.parte" "$f"; then
            root apt-get install -y "$f" || echo "$(t "Aviso: o Utilitário de Rede não foi instalado." "Warning: the Network Utility was not installed.")" >&2
        else
            rm -f "$f.parte"
            echo "$(t "Aviso: não deu para baixar o Utilitário de Rede." "Warning: could not download the Network Utility.")" >&2
        fi
    fi
    # O navegador do Glove (Jangada): o pacote da versão fixada, pelo gerenciador de pacotes.
    if [ -z "$sysroot" ]; then
        if has jangada; then
            :
        elif [ "$(distro)" = debian ]; then
            echo
            if ask "$(t "Instalar também a Jangada, o navegador do Glove (o motor, o WebKitGTK, vem pela distribuição)?" "Also install Jangada, Glove's browser (its engine, WebKitGTK, comes from the distribution)?")" y; then
                package_jangada
                root apt-get install -y "$out_dir/jangada_${jangada_version}_amd64.deb" || echo "$(t "Aviso: a Jangada não foi instalada." "Warning: Jangada was not installed.")" >&2
            fi
        elif jangada_nome "$(distro)" >/dev/null; then
            # Fedora, Arch e Slackware: o pacote da release da Jangada.
            echo
            if ask "$(t "Instalar também a Jangada, o navegador do Glove?" "Also install Jangada, Glove's browser?")" y; then
                n=$(jangada_nome "$(distro)")
                jv=$(jangada_versao "$(distro)")
                mkdir -p "$out_dir"
                velho=$(echo "$n" | sed 's/-1_glove\.tgz$/-1.tgz/')
                if { curl -fsSL --max-time 900 "$jangada_repo/releases/download/v$jv/$n" -o "$out_dir/$n.parte" || curl -fsSL --max-time 900 "$jangada_repo/releases/download/v$jv/$velho" -o "$out_dir/$n.parte"; } && mv "$out_dir/$n.parte" "$out_dir/$n"; then
                    case "$(distro)" in
                        fedora) root dnf install -y "$out_dir/$n" ;;
                        arch) root pacman -U --noconfirm "$out_dir/$n" ;;
                        slackware) root installpkg "$out_dir/$n" ;;
                    esac || echo "$(t "Aviso: a Jangada não foi instalada." "Warning: Jangada was not installed.")" >&2
                else
                    rm -f "$out_dir/$n.parte"
                    echo "$(t "Aviso: não deu para baixar a Jangada: $jangada_repo" "Warning: could not download Jangada: $jangada_repo")" >&2
                fi
            fi
        else
            echo "$(t "A Jangada (o navegador do Glove) tem pacotes para Debian, Ubuntu, Fedora, Arch e Slackware: $jangada_repo" "Jangada (Glove's browser) has packages for Debian, Ubuntu, Fedora, Arch and Slackware: $jangada_repo")"
        fi
    fi
    echo
    echo "$(t "Glove $version instalado em $prefix. Saia da sessão e escolha \"Glove\" na tela de login." "Glove $version installed in $prefix. Log out and choose \"Glove\" on the login screen.")"
    echo "$(t "Tela de login do Glove: ./glove-setup-tool.sh login (ou sudo systemctl enable --force glove-login)." "Glove login screen: ./glove-setup-tool.sh login (or sudo systemctl enable --force glove-login).")"
    # The GRUB screen: asked once (not again when it already has the Glove image).
    if [ -z "$sysroot" ]; then
        gdir=$(grub_dir)
        if [ -n "$gdir" ] && [ ! -f "$gdir/glove-os.png" ]; then
            echo
            if ask "$(t "Trocar também a tela do GRUB (o menu que aparece ao ligar) pelo papel de parede do Glove OS?" "Also change the GRUB screen (the menu shown at power-on) to the Glove OS wallpaper?")" n; then
                grub_screen yes
            else
                echo "$(t "Para trocar depois: ./glove-setup-tool.sh grub" "To change it later: ./glove-setup-tool.sh grub")"
            fi
        fi
    fi
}

# The old copy in /usr/local when Glove is also installed as a .deb: /usr/local comes
# first (PATH, the glove-login service), so the session keeps opening the old one.
# Removes only that copy: the files in its list that the package does not own.
remove_local_copy() {
    list=$(existing_manifest /usr/local)
    msg "$(t "Removendo a cópia antiga de /usr/local (o pacote fica)" "Removing the old copy in /usr/local (the package stays)")"
    root sh -c '
login=$(systemctl is-enabled glove-login 2>/dev/null || true)
own=$(mktemp)
dpkg -L glove > "$own" || exit 1
grep -vxFf "$own" "$1" | while IFS= read -r f; do [ -n "$f" ] && rm -f "$f"; done
rm -f "$own"
rm -rf /usr/local/share/glove /usr/local/share/icons/Glove /usr/local/share/doc/glove
command -v systemctl >/dev/null 2>&1 && systemctl daemon-reload 2>/dev/null || true
# The login screen was the /usr/local service: now the package one.
if [ "$login" = enabled ]; then systemctl enable --force glove-login.service; fi' sh "$list" || die "$(t "não deu para remover a cópia de /usr/local" "could not remove the copy in /usr/local")"
    echo "$(t "Pronto. Reinicie o computador para a tela de login e a sessão usarem o pacote." "Done. Restart the computer so the login screen and the session use the package.")"
}

uninstall_glove() {
    if [ -z "$sysroot" ] && has dpkg-query && dpkg-query -W -f='${Status}' glove 2>/dev/null | grep -q "ok installed" && [ -n "$(existing_manifest /usr/local)" ]; then
        if ask "$(t "O Glove está instalado pelo pacote e também há uma cópia antiga em /usr/local, que a sessão usa no lugar dele. Remover só a cópia de /usr/local?" "Glove is installed as a package and there is also an old copy in /usr/local, which the session uses instead. Remove only the copy in /usr/local?")" y; then
            remove_local_copy
            return
        fi
    fi
    # Installed as a package: the package manager is the one that removes it.
    if [ -z "$sysroot" ] && has dpkg-query && dpkg-query -W glove >/dev/null 2>&1; then
        ask "$(t "O Glove foi instalado pelo pacote .deb. Remover com o apt?" "Glove was installed from the .deb package. Remove it with apt?")" y && root apt-get remove -y glove; return
    fi
    if [ -z "$sysroot" ] && has rpm && rpm -q glove >/dev/null 2>&1; then
        ask "$(t "O Glove foi instalado pelo pacote .rpm. Remover?" "Glove was installed from the .rpm package. Remove it?")" y && root rpm -e glove; return
    fi
    if [ -z "$sysroot" ] && has pacman && pacman -Q glove >/dev/null 2>&1; then
        ask "$(t "O Glove foi instalado pelo pacote do Arch. Remover?" "Glove was installed from the Arch package. Remove it?")" y && root pacman -R --noconfirm glove; return
    fi
    if [ -z "$sysroot" ] && ls /var/log/packages/glove-[0-9]* >/dev/null 2>&1; then
        ask "$(t "O Glove foi instalado pelo pacote do Slackware. Remover?" "Glove was installed from the Slackware package. Remove it?")" y && root removepkg glove; return
    fi
    found=""
    for p in /usr/local /usr /opt/glove "$1"; do
        [ -n "$p" ] && [ -n "$(existing_manifest "$p")" ] && found="$found $p"
    done
    [ -n "$found" ] || die "$(t "não achei uma instalação do Glove feita por este instalador" "no Glove installation made by this tool was found")"
    for p in $found; do
        list="$sysroot$(existing_manifest "$p")"
        ask "$(t "Remover o Glove instalado em $p?" "Remove the Glove installed in $p?")" y || continue
        [ -z "$sysroot" ] && root sh -c "$pre_remove_sh"
        msg "$(t "Removendo $(wc -l < "$list") arquivos" "Removing $(wc -l < "$list") files")"
        # Deletes each file in the list, then Glove's own folders.
        root sh -c 'while IFS= read -r f; do [ -n "$f" ] && rm -f "$2$f"; done < "$1"' sh "$list" "$sysroot" || true
        root sh -c 'for d in "$1/share/icons/Glove" "$1/share/doc/glove" "$1/share/glove"; do rm -rf "$d"; done' sh "$sysroot$p"
    done
    # The GRUB screen with the Glove image: back to what it was.
    gdir=$(grub_dir)
    if [ -z "$sysroot" ] && [ -n "$gdir" ] && [ -f "$gdir/glove-os.png" ]; then
        grub_screen remove
    fi
    echo "$(t "Glove removido. Sua configuração pessoal (~/.config/glove) foi mantida." "Glove removed. Your personal settings (~/.config/glove) were kept.")"
}

# --- packages -----------------------------------------------------------------------

# Packages Glove needs to run and the ones that improve it (per distribution).
deps_deb="glove-code (>= 1.0.0), glove-forms (>= 0.1.0), glove-nearby (>= 0.7.0), glove-calc (>= 0.1.0), glove-netutil (>= 0.1.0), libgbm1, libseat1, libudev1, libinput10 | libinput-bin, libxkbcommon0, libdrm2, libegl1, libgles2, libgl1-mesa-dri, libpipewire-0.3-0t64 | libpipewire-0.3-0, fontconfig, fonts-dejavu-core, greetd, libpoppler-glib8t64 | libpoppler-glib8"
rec_deb="mesa-va-drivers, xdg-user-dirs, polkitd, fprintd, udisks2, wimtools, exfatprogs, ntfs-3g, btrfs-progs, xfsprogs, f2fs-tools, nilfs-tools, udftools, libblockdev-tools, xwayland, mpv, libmpv2, ffmpeg, poppler-utils, dict-freedict-eng-por, dict-freedict-por-eng, pipewire-bin, wireplumber, xdg-utils, desktop-file-utils, dbus-bin, libfuse2t64 | libfuse2, glove-mide-icons, jangada"
deps_rpm="mesa-libEGL mesa-libGLES mesa-dri-drivers fontconfig dejavu-sans-fonts dejavu-sans-mono-fonts greetd"
rec_rpm="xorg-x11-server-Xwayland mpv mpv-libs ffmpeg poppler-utils poppler-glib pipewire-utils wireplumber xdg-utils desktop-file-utils jangada"
deps_arch="mesa libinput libxkbcommon seatd systemd-libs libdrm libpipewire fontconfig ttf-dejavu greetd"
opt_arch="xorg-xwayland:X11_apps mpv:Video ffmpeg:animated_wallpaper poppler:PDF_in_the_Viewer poppler-glib:PDF_in_the_Viewer pipewire:sound wireplumber:volume xdg-utils:Open_With desktop-file-utils:Open_With jangada:the_browser"

package_deb() {
    has dpkg-deb || die "$(t "falta o dpkg-deb (pacote dpkg)" "dpkg-deb is missing (dpkg package)")"
    tmp=$(mktemp -d)
    stage "$tmp" /usr debian
    mkdir -p "$tmp/DEBIAN"
    case $arch in x86_64) a=amd64 ;; aarch64) a=arm64 ;; *) a=$arch ;; esac
    cat > "$tmp/DEBIAN/control" <<EOF
Package: glove
Version: $version
Architecture: $a
Maintainer: Fabio Carneiro <$(maintainer_email)>
Installed-Size: $(size_kb "$tmp")
Depends: $deps_deb
Recommends: $rec_deb
Suggests: plymouth
Section: x11
Priority: optional
Homepage: $url
Description: $summary
$(echo "$description" | sed 's/^/ /')
EOF
    printf '#!/bin/sh\nset -e\n%s\n' "$post_install_sh" > "$tmp/DEBIAN/postinst"
    # Only on a real removal (not on an upgrade).
    printf '#!/bin/sh\nset -e\nif [ "$1" = remove ] || [ "$1" = purge ]; then\n%s\nfi\n' "$pre_remove_sh" > "$tmp/DEBIAN/prerm"
    printf '#!/bin/sh\nset -e\ncommand -v systemctl >/dev/null 2>&1 && systemctl daemon-reload 2>/dev/null || true\n' > "$tmp/DEBIAN/postrm"
    chmod 755 "$tmp/DEBIAN/postinst" "$tmp/DEBIAN/prerm" "$tmp/DEBIAN/postrm"
    mkdir -p "$out_dir"
    f="$out_dir/glove_${version}_$a.deb"
    dpkg-deb --root-owner-group -Zxz --build "$tmp" "$f" >/dev/null
    rm -rf "$tmp"
    msg "$(t "Pacote Debian/Ubuntu: $f" "Debian/Ubuntu package: $f")"
}

# The browser: Jangada (its own repository, github.com/fabioaacarneiro/jangada). Its
# engine is the system WebKitGTK (the packages depend on it). The package of the pinned
# version comes ready from its release; without it (offline, or the release not out yet),
# it is built from the source of that version (needs libwebkitgtk-6.0-dev and
# libgtk-4-dev). glove-os depends on it.
jangada_repo="https://github.com/fabioaacarneiro/jangada"
# The Jangada version for a distribution: Slackware 15.0 stays on 1.15 (Chromium engine).
jangada_versao() {
    if [ "$1" = slackware ] && grep -qx "Slackware 15.0" /etc/slackware-version 2>/dev/null; then
        echo "$jangada_version_slack15"
    else
        echo "$jangada_version"
    fi
}
# The name of Jangada's release package for a distribution (fails for the others).
jangada_nome() {
    jv=$(jangada_versao "$1")
    case "$1" in
        fedora) echo "jangada-${jv}-1.x86_64.rpm" ;;
        arch) echo "jangada-${jv}-1-x86_64.pkg.tar.zst" ;;
        # With the mark of third-party packages (-1_glove) from Jangada 2.1.8; the download
        # tries the old name too (the 1.15 of Slackware 15.0 and the versions before).
        slackware) echo "jangada-${jv}-x86_64-1_glove.tgz" ;;
        *) return 1 ;;
    esac
}
package_jangada() {
    f="$out_dir/jangada_${jangada_version}_amd64.deb"
    mkdir -p "$out_dir"
    [ -f "$f" ] && { msg "$(t "Jangada: $f (já estava)" "Jangada: $f (already there)")"; return; }
    if curl -fsSL --max-time 900 "$jangada_repo/releases/download/v$jangada_version/jangada_${jangada_version}_amd64.deb" -o "$f.parte" && dpkg-deb -I "$f.parte" >/dev/null 2>&1; then
        mv "$f.parte" "$f"
        msg "$(t "Jangada $jangada_version: o pacote da release" "Jangada $jangada_version: the release package")"
        return
    fi
    rm -f "$f.parte"
    has git || die "$(t "falta o git" "git is missing")"
    msg "$(t "Jangada $jangada_version: sem o pacote pronto; compilando do código" "Jangada $jangada_version: no ready package; building from source")"
    # O motor e o GTK 4 para compilar (no CI, o contêiner já os tem).
    if ! pkg-config --exists webkitgtk-6.0 2>/dev/null; then
        root apt-get install -y --no-install-recommends libwebkitgtk-6.0-dev libgtk-4-dev pkg-config || die "$(t "não deu para instalar o WebKitGTK para compilar a Jangada" "could not install WebKitGTK to build Jangada")"
    fi
    src=$(mktemp -d)
    git clone -q --depth 1 --recursive --branch "v$jangada_version" "$jangada_repo" "$src/jangada" || die "$(t "não deu para baixar a Jangada" "could not download Jangada")"
    (cd "$src/jangada" && ./empacotar.sh) || die "$(t "o empacotamento da Jangada falhou" "the Jangada packaging failed")"
    cp "$src/jangada/pacotes/jangada_${jangada_version}_amd64.deb" "$f"
    rm -rf "$src"
}

# The glove-mide-icons package: the mide-icons theme (light and modern, SVG) as an
# alternative to the Glove icons, in Preferences > Appearance. Three themes: Mide,
# Mide Claro and Mide Escuro (the folders mide, mide-light and mide-dark).
# The driver of the Goodix fingerprint readers: the package of its release, checked.
goodix_driver_deb() {
    echo "libfprint-goodix55b4_$(echo "$goodix_driver_version" | sed 's/-\([0-9]*\)$/-1+glove\1/')_debian13_amd64.deb"
}
package_goodix_driver() {
    gd_name=$(goodix_driver_deb)
    mkdir -p "$out_dir"
    curl -fsSL --retry 3 --max-time 300 "https://github.com/fabioaacarneiro/libfprint-goodix55b4-milan/releases/download/glove-$goodix_driver_version/$gd_name" -o "$out_dir/$gd_name.parte" || die "$(t "não deu para baixar o driver do leitor Goodix" "could not download the driver of the Goodix reader")"
    echo "$goodix_driver_sha256  $out_dir/$gd_name.parte" | sha256sum -c --quiet - || die "$(t "o driver do leitor Goodix veio diferente do esperado" "the driver of the Goodix reader is not the expected one")"
    mv "$out_dir/$gd_name.parte" "$out_dir/$gd_name"
}

package_mide_icons() {
    has dpkg-deb || die "$(t "falta o dpkg-deb (pacote dpkg)" "dpkg-deb is missing (dpkg package)")"
    has git || die "$(t "falta o git" "git is missing")"
    has gtk-update-icon-cache || die "$(t "falta o gtk-update-icon-cache (pacote gtk-update-icon-cache)" "gtk-update-icon-cache is missing (gtk-update-icon-cache package)")"
    src=$(mktemp -d)
    tmp=$(mktemp -d)
    git -C "$src" init -q
    git -C "$src" fetch -q --depth 1 "$mide_icons_repo" "$mide_icons_commit" || die "$(t "não deu para baixar o mide-icons" "could not download mide-icons")"
    git -C "$src" checkout -q FETCH_HEAD
    icons="$tmp/usr/share/icons"
    mkdir -p "$icons"
    (cd "$src" && bash ./install.sh -n mide -d "$icons" >/dev/null) || die "$(t "o install.sh do mide-icons falhou" "mide-icons install.sh failed")"
    # Names in the Preferences list (without Apple names in the description).
    for v in mide:Mide mide-light:"Mide Claro" mide-dark:"Mide Escuro"; do
        dir=${v%%:*}
        name=${v#*:}
        sed -i "s/^Name=.*/Name=$name/; s/^Comment=.*/Comment=Modern icons from the Mide project (a WhiteSur fork)/" "$icons/$dir/index.theme"
    done
    mkdir -p "$tmp/usr/share/doc/glove-mide-icons"
    cp "$src/COPYING" "$src/AUTHORS" "$tmp/usr/share/doc/glove-mide-icons/"
    printf 'mide-icons %s\nfrom %s (a fork of WhiteSur by Vince Liuice, GPL-3.0)\n' "$mide_icons_commit" "$mide_icons_repo" > "$tmp/usr/share/doc/glove-mide-icons/SOURCE"
    rm -rf "$src"
    find "$tmp" -type d -exec chmod 755 {} +
    find "$tmp" -type f -exec chmod 644 {} +
    mkdir -p "$tmp/DEBIAN"
    {
        echo "Package: glove-mide-icons"
        echo "Version: $mide_icons_version"
        echo "Architecture: all"
        echo "Maintainer: Fabio Carneiro <$(maintainer_email)>"
        echo "Installed-Size: $(size_kb "$tmp")"
        echo "Enhances: glove"
        # Its first name (0.12.67 to 0.12.70) was in Portuguese: this replaces it.
        echo "Conflicts: glove-icones-mide"
        echo "Replaces: glove-icones-mide"
        echo "Section: x11"
        echo "Priority: optional"
        echo "Homepage: $mide_icons_repo"
        echo "Description: Mide icon theme for Glove (modern alternative)"
        echo " The mide-icons theme from the Mide project, a fork of the WhiteSur icon theme"
        echo " by Vince Liuice (GPL-3.0) without Apple artwork: Mide, Mide Claro and Mide"
        echo " Escuro. Glove offers it in Preferences > Appearance as the modern alternative"
        echo " to its own icons."
    } > "$tmp/DEBIAN/control"
    mkdir -p "$out_dir"
    f="$out_dir/glove-mide-icons_${mide_icons_version}_all.deb"
    dpkg-deb --root-owner-group -Zxz --build "$tmp" "$f" >/dev/null
    rm -rf "$tmp"
    msg "$(t "Pacote dos ícones do Mide: $f" "Mide icons package: $f")"
}

# The glove-os package: the identity of the Glove OS distro (name, logo, fastfetch
# and neofetch, GRUB). Only for Glove OS (the ISO): the glove package alone,
# installed on another distro, does not change its name.
package_glove_os() {
    has dpkg-deb || die "$(t "falta o dpkg-deb (pacote dpkg)" "dpkg-deb is missing (dpkg package)")"
    d="$root_dir/data/glove-os"
    tmp=$(mktemp -d)
    o="$tmp/usr/share/glove-os"
    mkdir -p "$o" "$tmp/DEBIAN" "$tmp/etc/xdg/fastfetch" "$tmp/etc/skel/.config/neofetch" "$tmp/etc/apt/apt.conf.d" "$tmp/etc/default/grub.d" "$tmp/usr/share/pixmaps"
    echo "$version" > "$o/version"
    install -m 755 "$d/identity" "$d/boot-screen" "$d/grub-theme" "$o/"
    # The GRUB menu themes (made by glove-art grub; the one of the appearance goes to /boot
    # by grub-theme).
    for t in glove glove-modern glove-modern-dark; do
        mkdir -p "$o/grub-themes/$t/icons"
        install -m 644 "$root_dir/data/grub/themes/$t"/*.png "$root_dir/data/grub/themes/$t/theme.txt" "$o/grub-themes/$t/"
        install -m 644 "$root_dir/data/grub/themes/$t"/icons/*.png "$o/grub-themes/$t/icons/"
        # The glove in its sizes and the doubled corners of the highlight (grub-theme picks
        # by the screen).
        mkdir -p "$o/grub-themes/$t/luvas" "$o/grub-themes/$t/2x"
        install -m 644 "$root_dir/data/grub/themes/$t"/luvas/*.png "$o/grub-themes/$t/luvas/"
        install -m 644 "$root_dir/data/grub/themes/$t"/2x/*.png "$o/grub-themes/$t/2x/"
    done
    # Boot and shutdown screen: the Glove Plymouth themes (boot-screen turns on the
    # classic one; "Use the appearance everywhere" switches to the Modern ones).
    for p in glove glove-modern glove-modern-dark; do
        mkdir -p "$tmp/usr/share/plymouth/themes/$p"
        install -m 644 "$root_dir"/data/plymouth/$p/* "$tmp/usr/share/plymouth/themes/$p/"
    done
    install -m 644 "$d/logo.txt" "$d/logo-neofetch.txt" "$o/"
    install -m 644 "$d/glove-os.png" "$o/logo.png"
    install -m 644 "$d/fastfetch.jsonc" "$tmp/etc/xdg/fastfetch/config.jsonc"
    install -m 644 "$d/neofetch.conf" "$tmp/etc/skel/.config/neofetch/config.conf"
    # zsh, the default shell of the accounts (as on the Mac): the starting .zshrc (the
    # Mac prompt, history, completion) and new accounts made with useradd and adduser.
    install -m 644 "$d/zshrc" "$tmp/etc/skel/.zshrc"
    install -m 644 "$d/apt-glove-os.conf" "$tmp/etc/apt/apt.conf.d/99glove-os"
    mkdir -p "$tmp/etc/modprobe.d"
    install -m 644 "$d/glove-nvidia.conf" "$tmp/etc/modprobe.d/glove-nvidia.conf"
    install -m 644 "$d/grub-glove-os.cfg" "$tmp/etc/default/grub.d/glove-os.cfg"
    mkdir -p "$tmp/etc/grub.d"
    install -m 755 "$root_dir/data/grub/06_glove" "$tmp/etc/grub.d/06_glove"
    for f in "$d"/icons/glove-os-*.png; do
        s=$(basename "$f" .png | sed 's/glove-os-//')
        mkdir -p "$tmp/usr/share/icons/hicolor/${s}x${s}/apps"
        install -m 644 "$f" "$tmp/usr/share/icons/hicolor/${s}x${s}/apps/glove-os.png"
    done
    install -m 644 "$d/icons/glove-os-256.png" "$tmp/usr/share/pixmaps/glove-os.png"
    # Updates of Glove itself: the Glove OS apt repository (built by CI for every
    # version, on GitHub Pages) and its public key. Debian keeps coming from Debian.
    mkdir -p "$tmp/usr/share/keyrings" "$tmp/etc/apt/sources.list.d"
    install -m 644 "$d/glove-os-repositorio.gpg" "$tmp/usr/share/keyrings/glove-os-repositorio.gpg"
    printf 'Types: deb\nURIs: https://fabioaacarneiro.github.io/glove\nSuites: glove\nComponents: main\nSigned-By: /usr/share/keyrings/glove-os-repositorio.gpg\n' > "$tmp/etc/apt/sources.list.d/glove-os.sources"
    chmod 644 "$tmp/etc/apt/sources.list.d/glove-os.sources"
    # O tema do Glove para o Firefox (metal escovado, como o Safari clássico), instalado
    # e ligado para todos pelas políticas; sem assinatura da Mozilla, por isso a pref.
    if [ -x target/release/glove-art ] && has zip; then
        fx="$tmp/fx"
        target/release/glove-art firefox "$fx" >/dev/null
        mkdir -p "$o/firefox" "$tmp/etc/firefox/policies" "$tmp/etc/firefox-esr"
        (cd "$fx" && zip -qX9 "$o/firefox/glove-tema.xpi" manifest.json metal.png)
        rm -rf "$fx"
        chmod 644 "$o/firefox/glove-tema.xpi"
        cat > "$tmp/etc/firefox/policies/policies.json" <<'FIM'
{
  "policies": {
    "ExtensionSettings": {
      "glove-tema@glove-os": {
        "installation_mode": "normal_installed",
        "install_url": "file:///usr/share/glove-os/firefox/glove-tema.xpi"
      }
    },
    "Preferences": {
      "extensions.activeThemeID": { "Value": "glove-tema@glove-os", "Status": "default" }
    }
  }
}
FIM
        printf '// Glove OS: o tema do Glove não passa pela assinatura da Mozilla.\npref("xpinstall.signatures.required", false);\n' > "$tmp/etc/firefox-esr/glove-os.js"
        chmod 644 "$tmp/etc/firefox/policies/policies.json" "$tmp/etc/firefox-esr/glove-os.js"
    else
        echo "$(t "aviso: sem o glove-art compilado ou o zip, o pacote sai sem o tema do Firefox" "warning: no built glove-art or zip, the package goes without the Firefox theme")" >&2
    fi
    # The default browser is the Firefox (the Jangada comes too, for who wants it): for
    # xdg-open and the apps from outside, with both installed, the Firefox answers the links.
    printf '[Default Applications]\nx-scheme-handler/http=firefox-esr.desktop;firefox.desktop;jangada.desktop;\nx-scheme-handler/https=firefox-esr.desktop;firefox.desktop;jangada.desktop;\ntext/html=firefox-esr.desktop;firefox.desktop;jangada.desktop;\napplication/xhtml+xml=firefox-esr.desktop;firefox.desktop;jangada.desktop;\n' > "$tmp/etc/xdg/glove-mimeapps.list"
    chmod 644 "$tmp/etc/xdg/glove-mimeapps.list"
    install -m 755 "$d/postinst" "$d/postrm" "$tmp/DEBIAN/"
    (cd "$tmp" && find etc -type f | sort | sed 's|^|/|') > "$tmp/DEBIAN/conffiles"
    {
        echo "Package: glove-os"
        echo "Version: $version"
        echo "Architecture: all"
        echo "Maintainer: Fabio Carneiro <$(maintainer_email)>"
        echo "Installed-Size: $(size_kb "$tmp")"
        # glove-mide-icons, the Firefox (the default browser) and jangada (Glove's own
        # browser, alongside) are Depends (not Recommends) so that updates install them.
        # qt-style-kvantum: the Qt apps drawn with the theme of the visual (Fase 29).
        # zsh: the default shell of new accounts (as on the Mac), with /etc/skel/.zshrc.
        # Carlito, Caladea and Liberation measure like Calibri, Cambria, Times New Roman,
        # Arial and Courier New: Word documents keep their lines and pages in the Editor.
        echo "Depends: glove (>= $version), base-files, glove-mide-icons, firefox-esr | firefox, jangada, qt-style-kvantum, fonts-crosextra-carlito, fonts-crosextra-caladea, fonts-liberation2, zsh"
        echo "Recommends: plymouth, plymouth-label"
        # The gel wallpapers (glove-papeis, 0.12.58 and 0.12.59) were withdrawn: this
        # removes them on the next update.
        echo "Conflicts: glove-papeis"
        echo "Replaces: glove-papeis"
        echo "Section: misc"
        echo "Priority: optional"
        echo "Homepage: $url"
        echo "Description: Glove OS: distro identity (Debian inside)"
        echo " Makes the system present itself as Glove OS: the name in os-release (ID=debian"
        echo " and the Debian version stay the same, for programs), logo, fastfetch,"
        echo " neofetch, console screen, GRUB menu, the boot screen (Plymouth theme) and"
        echo " the Glove theme for Firefox."
        echo " Only for Glove OS."
    } > "$tmp/DEBIAN/control"
    mkdir -p "$out_dir"
    f="$out_dir/glove-os_${version}_all.deb"
    dpkg-deb --root-owner-group -Zxz --build "$tmp" "$f" >/dev/null
    rm -rf "$tmp"
    msg "$(t "Pacote da identidade Glove OS: $f" "Glove OS identity package: $f")"
}

package_slackware() {
    tmp=$(mktemp -d)
    stage "$tmp" /usr other
    mkdir -p "$tmp/install"
    # slack-desc: 11 lines starting with the package name (pkgtools requires the ruler).
    {
        echo "     |-----handy-ruler------------------------------------------------------|"
        echo "glove: glove ($summary)"
        echo "glove:"
        echo "$description" | tr '\n' ' ' | fold -s -w 70 | sed 's/ *$//; s/^/glove: /'
        echo
        echo "glove:"
        echo "glove: Needs seatd and greetd (SlackBuilds.org)."
        echo "glove: Site: $url"
        echo "glove:"
        echo "glove:"
    } | head -12 > "$tmp/install/slack-desc"
    cat > "$tmp/install/doinst.sh" <<'EOF'
if [ -x /usr/bin/gtk-update-icon-cache ]; then
  /usr/bin/gtk-update-icon-cache -q -f usr/share/icons/Glove >/dev/null 2>&1
fi
# Login screen: with systemd, sudo systemctl enable --force glove-login; without
# systemd (the Slackware default), run /usr/lib/glove/glove-login-greetd in place of
# the login manager (in /etc/rc.d/rc.4).
EOF
    mkdir -p "$out_dir"
    # The mark of third-party packages (as slackpkg+ expects): name-version-arch-build_tag.
    f="$out_dir/glove-$version-$arch-1_glove.tgz"
    (cd "$tmp" && tar --owner=0 --group=0 --numeric-owner -czf "$f" .)
    rm -rf "$tmp"
    msg "$(t "Pacote Slackware: $f (instale com: installpkg $(basename "$f"))" "Slackware package: $f (install with: installpkg $(basename "$f"))")"
}

package_rpm() {
    tmp=$(mktemp -d)
    stage "$tmp/stage" /usr other
    mkdir -p "$out_dir"
    spec="$out_dir/glove.spec"
    {
        cat <<EOF
Name:           glove
Version:        $version
Release:        1
Summary:        $summary
License:        GPL-3.0-or-later
URL:            $url
Requires:       $deps_rpm
Recommends:     $(echo "$rec_rpm" | sed 's/ /, /g')
%global debug_package %{nil}
%global __os_install_post %{nil}

%description
$description

%install
cp -a %{_stage}/. %{buildroot}/

%post
$post_install_sh

%preun
if [ \$1 -eq 0 ]; then
$pre_remove_sh
fi

%postun
systemctl daemon-reload 2>/dev/null || :

%files
EOF
        (cd "$tmp/stage" && find . ! -type d | sed 's|^\.||' | sort | sed 's|^\(/etc/.*\)|%config(noreplace) \1|')
        (cd "$tmp/stage" && find ./usr/share/icons/Glove ./usr/share/doc/glove -type d | sed 's|^\.|%dir |' | sort)
    } > "$spec"
    if has rpmbuild; then
        rpmbuild -bb --define "_topdir $tmp/rpm" --define "_stage $tmp/stage" "$spec" >/dev/null
        cp "$tmp"/rpm/RPMS/*/glove-*.rpm "$out_dir/"
        msg "$(t "Pacote Fedora: $(ls "$out_dir"/glove-*.rpm | tail -1)" "Fedora package: $(ls "$out_dir"/glove-*.rpm | tail -1)")"
    else
        msg "$(t "Sem o rpmbuild aqui: deixei a receita em $spec" "No rpmbuild here: the recipe is in $spec")"
        echo "$(t "  No Fedora: sudo dnf install rpm-build; no Debian/Ubuntu: sudo apt install rpm." "  On Fedora: sudo dnf install rpm-build; on Debian/Ubuntu: sudo apt install rpm.")"
        echo "$(t "  Depois rode de novo: ./glove-setup-tool.sh rpm" "  Then run again: ./glove-setup-tool.sh rpm")"
    fi
    rm -rf "$tmp"
}

package_arch() {
    mkdir -p "$out_dir"
    # pacman steps on install, upgrade and remove.
    {
        echo "post_install() {"; echo "$post_install_sh"; echo "}"
        echo "post_upgrade() {"; echo "  command -v systemctl >/dev/null 2>&1 && systemctl daemon-reload 2>/dev/null || true"; echo "}"
        echo "pre_remove() {"; echo "$pre_remove_sh"; echo "}"
        echo "post_remove() {"; echo "  command -v systemctl >/dev/null 2>&1 && systemctl daemon-reload 2>/dev/null || true"; echo "}"
    } > "$out_dir/glove.install"
    # Recipe to build on Arch itself with makepkg (the Arch way).
    cat > "$out_dir/PKGBUILD" <<EOF
# Glove recipe for Arch (made by glove-setup-tool.sh).
pkgname=glove
pkgver=$version
pkgrel=1
pkgdesc="$summary"
arch=('x86_64' 'aarch64')
url="$url"
license=('GPL-3.0-or-later')
depends=($(echo "$deps_arch" | sed "s/[^ ]*/'&'/g"))
optdepends=($(echo "$opt_arch" | tr ' ' '\n' | sed "s/_/ /g; s/^/'/; s/\$/'/; s/:/: /" | tr '\n' ' '))
makedepends=('cargo' 'pkgconf' 'cmake' 'clang')
install=glove.install
source=("git+$url.git#tag=v$version")
sha256sums=('SKIP')

prepare() {
  cd glove
  git submodule update --init --recursive
  cargo fetch --locked --target "\$(rustc -vV | sed -n 's/host: //p')"
}

build() {
  cd glove
  cargo build --release --frozen
}

package() {
  cd glove
  ./glove-setup-tool.sh _stage "\$pkgdir" /usr other
}
EOF
    # GLOVE_NO_MAKEPKG (the CI): build the package directly from this tree even on Arch
    # (makepkg does not run as root, and the recipe would fetch the code again by tag).
    if has makepkg && [ -z "${GLOVE_NO_MAKEPKG:-}" ]; then
        (cd "$out_dir" && makepkg -f)
        msg "$(t "Pacote Arch: $(ls "$out_dir"/glove-*.pkg.tar.zst | tail -1)" "Arch package: $(ls "$out_dir"/glove-*.pkg.tar.zst | tail -1)")"
        return
    fi
    # Outside Arch: builds the package directly (same format makepkg produces).
    has zstd || die "$(t "falta o zstd" "zstd is missing")"
    tmp=$(mktemp -d)
    stage "$tmp" /usr other
    {
        echo "pkgname = glove"
        echo "pkgbase = glove"
        echo "pkgver = $version-1"
        echo "pkgdesc = $summary"
        echo "url = $url"
        echo "builddate = $(date +%s)"
        echo "packager = Glove glove-setup-tool.sh"
        echo "size = $(( $(size_kb "$tmp") * 1024 ))"
        echo "arch = $arch"
        echo "license = GPL-3.0-or-later"
        for d in $deps_arch; do echo "depend = $d"; done
        for d in $opt_arch; do echo "optdepend = $(echo "$d" | sed 's/_/ /g; s/:/: /')"; done
    } > "$tmp/.PKGINFO"
    cp "$out_dir/glove.install" "$tmp/.INSTALL"
    # .MTREE: the file list pacman uses to verify the installation.
    (
        cd "$tmp"
        echo "#mtree"
        echo "/set type=file uid=0 gid=0 mode=644"
        find . -mindepth 1 ! -name .PKGINFO ! -name .INSTALL | sort | while IFS= read -r p; do
            t=$(date -r "$p" +%s 2>/dev/null || echo 0)
            if [ -L "$p" ]; then
                echo "$p time=$t.0 mode=777 type=link link=$(readlink "$p")"
            elif [ -d "$p" ]; then
                echo "$p time=$t.0 mode=755 type=dir"
            else
                m=$(stat -c %a "$p")
                echo "$p time=$t.0 mode=$m size=$(stat -c %s "$p") sha256digest=$(sha256sum "$p" | cut -d' ' -f1)"
            fi
        done
    ) | gzip -9n > "$tmp/.MTREE.tmp"
    mv "$tmp/.MTREE.tmp" "$tmp/.MTREE"
    chmod 644 "$tmp/.PKGINFO" "$tmp/.MTREE" "$tmp/.INSTALL"
    f="$out_dir/glove-$version-1-$arch.pkg.tar.zst"
    (cd "$tmp" && tar --owner=0 --group=0 --numeric-owner -cf - .PKGINFO .INSTALL .MTREE $(ls -A | grep -v '^\.PKGINFO$\|^\.MTREE$\|^\.INSTALL$') | zstd -19 -q -f -o "$f")
    rm -rf "$tmp"
    msg "$(t "Pacote Arch: $f (instale com: sudo pacman -U $(basename "$f"))" "Arch package: $f (install with: sudo pacman -U $(basename "$f"))")"
    echo "$(t "  No Arch também dá para compilar lá: makepkg -si (com o PKGBUILD em $out_dir)" "  On Arch you can also build it there: makepkg -si (with the PKGBUILD in $out_dir)")"
}

# --- login screen (greetd) -----------------------------------------------------------

# Makes the Glove login screen (the glove-login service, which comes with the
# installation and the packages) the main one, remembering the previous one; "login
# remove" brings it back. Same as: sudo systemctl enable --force glove-login
login() {
    if [ "$(id -u)" != 0 ]; then
        # Full path and through sh: works however the tool was started
        # ("sh glove-setup-tool.sh" gives a bare name that sudo can't find).
        [ -f "$self" ] || die "$(t "rode a ferramenta da pasta dela (./glove-setup-tool.sh login)" "run the tool from its folder (./glove-setup-tool.sh login)")"
        if has sudo; then exec sudo sh "$self" login "$@"
        elif has doas; then exec doas sh "$self" login "$@"
        else die "$(t "precisa de root (sudo ou doas)" "root is needed (sudo or doas)")"; fi
    fi
    state_dir=/etc/glove/login
    # Old versions of this tool replaced greetd's own configuration: put the original
    # back (the glove-login service uses a configuration of its own). The copy they kept
    # had a Portuguese name up to 0.15.1.
    for kept in /etc/greetd/config.toml.before-glove /etc/greetd/config.toml.antes-do-glove; do
        if [ -f "$kept" ]; then
            mv "$kept" /etc/greetd/config.toml
            systemctl disable greetd 2>/dev/null || true
        fi
    done
    # The note of the previous login manager had a Portuguese name up to 0.15.1.
    if [ -f "$state_dir/gerenciador-anterior" ]; then
        [ -f "$state_dir/previous-manager" ] || mv "$state_dir/gerenciador-anterior" "$state_dir/previous-manager"
        rm -f "$state_dir/gerenciador-anterior"
    fi
    if [ "${1:-}" = remove ]; then
        previous=$(cat "$state_dir/previous-manager" 2>/dev/null || true)
        systemctl disable glove-login 2>/dev/null || true
        for d in $previous gdm gdm3 lightdm sddm lxdm greetd; do
            if systemctl cat "$d.service" >/dev/null 2>&1 && systemctl enable --force "$d.service" 2>/dev/null; then
                echo "$(t "A tela de login volta a ser a do $d (vale no próximo boot)." "The login screen goes back to $d (from the next boot).")"
                break
            fi
        done
        rm -f "$state_dir/previous-manager"
        return
    fi
    systemctl cat glove-login.service >/dev/null 2>&1 || die "$(t "o Glove não está instalado (instale o pacote ou rode: ./glove-setup-tool.sh install)" "Glove isn’t installed (install the package or run: ./glove-setup-tool.sh install)")"
    if ! has greetd; then
        msg "$(t "Instalando o greetd" "Installing greetd")"
        case $(distro) in
            debian) apt-get install -y greetd ;;
            fedora) dnf install -y greetd ;;
            arch) pacman -S --needed --noconfirm greetd ;;
            suse) zypper install -y greetd ;;
            void) xbps-install -Sy greetd ;;
            alpine) apk add greetd ;;
            *) die "$(t "instale o greetd pelo gerenciador de pacotes e rode de novo" "install greetd with the package manager and run again")" ;;
        esac
    fi
    mkdir -p "$state_dir"
    # The login screen uses the settings of whoever installed it (display, scale, keyboard and theme).
    # (sudo says who called it in SUDO_USER; doas, in DOAS_USER.)
    by=${SUDO_USER:-${DOAS_USER:-}}
    if [ -n "$by" ]; then
        home_dir=$(getent passwd "$by" | cut -d: -f6)
        if [ -f "$home_dir/.config/glove/config.toml" ]; then
            install -m 644 "$home_dir/.config/glove/config.toml" "$state_dir/config.toml"
            echo "$(t "Tela de login com os ajustes de $by (monitor, escala, teclado e tema)." "Login screen with $by’s settings (display, scale, keyboard and theme).")"
        fi
    fi
    # No login manager enabled: no link (readlink -f would still answer "display-manager").
    current=""
    if [ -L /etc/systemd/system/display-manager.service ]; then
        current=$(basename "$(readlink -f /etc/systemd/system/display-manager.service)" .service)
    fi
    if [ "$current" = glove-login ]; then
        echo "$(t "A tela de login do Glove já é a principal." "The Glove login screen is already the main one.")"
        return
    fi
    echo "$(t "A tela de login atual é ${current:-desconhecida}." "The current login screen is ${current:-unknown}.")"
    if ask "$(t "Trocar pela tela de login do Glove (vale a partir do próximo boot)?" "Switch to the Glove login screen (from the next boot)?")" y; then
        [ -n "$current" ] && echo "$current" > "$state_dir/previous-manager"
        systemctl enable --force glove-login
        echo "$(t "Pronto: reinicie para ver a tela de login do Glove." "Done: restart to see the Glove login screen.")"
        echo "$(t "Para voltar à do ${current:-sistema}: ./glove-setup-tool.sh login remove" "To go back to ${current:-the system’s}: ./glove-setup-tool.sh login remove")"
    fi
}

# --- boot menu screen (GRUB) ---------------------------------------------------------

# GRUB's folder in /boot ("" when this system does not boot with GRUB).
grub_dir() {
    [ -d "$sysroot/etc/grub.d" ] || return 0
    for d in /boot/grub /boot/grub2; do
        # (On some systems only root can look inside the folder.)
        if [ -f "$sysroot$d/grub.cfg" ] || { [ -d "$sysroot$d" ] && [ ! -r "$sysroot$d" ]; }; then echo "$d"; return 0; fi
    done
}

# Puts the Glove OS wallpaper behind the GRUB menu (the screen where the system to
# start is chosen), with white menu text; "grub remove" undoes it. What it writes:
#   /boot/grub/glove-os.png           the image (in /boot, where GRUB can always read it)
#   /etc/default/grub.d/glove.cfg     GRUB_BACKGROUND (Debian, Ubuntu…), or lines marked
#                                     "# glove-setup-tool" at the end of /etc/default/grub
#   /etc/grub.d/06_glove              the text colors
# "grub yes" does not ask (used right after the question at the end of "install").
grub_screen() {
    if [ "$(id -u)" != 0 ] && [ -z "$sysroot" ]; then
        root sh "$self" grub "$@"
        return
    fi
    gdir=$(grub_dir)
    [ -n "$gdir" ] || die "$(t "não achei o GRUB neste sistema (ele usa outro carregador de início?)" "GRUB was not found on this system (does it use another bootloader?)")"
    img="$gdir/glove-os.png"
    dropin=/etc/default/grub.d/glove.cfg
    main=/etc/default/grub
    colors=/etc/grub.d/06_glove
    mark="# glove-setup-tool"
    refresh() {
        [ -z "$sysroot" ] || return 0
        msg "$(t "Refazendo o menu do GRUB" "Rebuilding the GRUB menu")"
        if has update-grub; then update-grub
        elif has grub-mkconfig; then grub-mkconfig -o "$gdir/grub.cfg"
        elif has grub2-mkconfig; then grub2-mkconfig -o "$gdir/grub.cfg"
        else die "$(t "não achei o update-grub nem o grub-mkconfig" "neither update-grub nor grub-mkconfig was found")"; fi
    }
    case "${1:-}" in
        remove)
            rm -f "$sysroot$img" "$sysroot$dropin" "$sysroot$colors"
            if [ -f "$sysroot$main" ]; then sed -i "/$mark\$/d" "$sysroot$main"; fi
            refresh
            echo "$(t "A tela do GRUB voltou a ser a de antes." "The GRUB screen is back to what it was.")"
            return ;;
    esac
    src=""
    for f in "$root_dir/data/wallpapers/glove-os.png" /usr/local/share/glove/wallpapers/glove-os.png /usr/share/glove/wallpapers/glove-os.png; do
        if [ -f "$f" ]; then src=$f; break; fi
    done
    [ -n "$src" ] || die "$(t "não achei o papel de parede do Glove OS (glove-os.png)" "the Glove OS wallpaper (glove-os.png) was not found")"
    if [ "${1:-}" != yes ]; then
        ask "$(t "Trocar a tela do GRUB (o menu que aparece ao ligar) pelo papel de parede do Glove OS?" "Change the GRUB screen (the menu shown at power-on) to the Glove OS wallpaper?")" y || return 0
    fi
    install -m 644 "$src" "$sysroot$img"
    install -m 755 "$root_dir/data/grub/06_glove" "$sysroot$colors"
    lines="GRUB_BACKGROUND=\"$img\""
    if [ -f "$sysroot$main" ]; then
        sed -i "/$mark\$/d" "$sysroot$main"
        # A theme hides the background image: off while the Glove image is in place.
        if grep -q '^GRUB_THEME=' "$sysroot$main"; then
            lines="$lines
GRUB_THEME=\"\""
            echo "$(t "O tema do GRUB configurado em $main fica desligado enquanto a imagem do Glove estiver ativa." "The GRUB theme set in $main stays off while the Glove image is in place.")"
        fi
        # Text-only menu (Fedora's default): the image needs the graphical one.
        if grep -q '^GRUB_TERMINAL_OUTPUT=.*console' "$sysroot$main"; then
            lines="$lines
GRUB_TERMINAL_OUTPUT=\"gfxterm\""
        fi
        if grep -q '^GRUB_TERMINAL=.*console' "$sysroot$main"; then
            echo "$(t "Aviso: $main tem GRUB_TERMINAL=console (menu só de texto); a imagem só aparece sem essa linha." "Warning: $main has GRUB_TERMINAL=console (text-only menu); the image only shows without that line.")" >&2
        fi
    fi
    mkconfig=$(command -v grub-mkconfig 2>/dev/null || command -v grub2-mkconfig 2>/dev/null || true)
    if [ -d "$sysroot/etc/default/grub.d" ] || { [ -n "$mkconfig" ] && grep -q 'default/grub\.d' "$mkconfig"; }; then
        mkdir -p "$sysroot/etc/default/grub.d"
        {
            echo "# Glove: the Glove OS wallpaper behind the GRUB menu."
            echo "# Written by glove-setup-tool.sh; undo with: ./glove-setup-tool.sh grub remove"
            echo "$lines"
        } > "$sysroot$dropin"
    else
        echo "$lines" | sed "s/\$/ $mark/" >> "$sysroot$main"
    fi
    refresh
    echo "$(t "Pronto: o papel de parede do Glove OS aparece no menu do GRUB no próximo início." "Done: the Glove OS wallpaper shows in the GRUB menu on the next boot.")"
    echo "$(t "Para desfazer: ./glove-setup-tool.sh grub remove" "To undo: ./glove-setup-tool.sh grub remove")"
}

# --- Glove live ISO (Debian) ----------------------------------------------------------
# Downloads Debian's official live-build and debootstrap (the live-build from other
# distributions is usually too old) into iso/ferramentas, builds the image in
# iso/build and leaves the ISO in iso/. The iso/ folder stays out of Git.

debian_suite=${GLOVE_DEBIAN:-trixie}
# Debian mirror: GLOVE_MIRROR.
mirror=${GLOVE_MIRROR:-http://deb.debian.org/debian}

download() {
    if has curl; then curl -fsSL "$1" -o "$2"; elif has wget; then wget -q "$1" -O "$2"; else die "$(t "falta o curl ou o wget" "curl or wget is missing")"; fi
}

# Downloads the newest version (no backports) of a Debian "all" package and extracts it into $2.
fetch_tool() {
    name=$1; dest=$2
    [ -d "$dest/usr" ] && return 0
    folder="$mirror/pool/main/$(printf %s "$name" | cut -c1)/$name/"
    list=$(mktemp)
    download "$folder" "$list"
    deb=$(grep -o "${name}_[^\"]*_all.deb" "$list" | grep -v '~bpo' | sort -uV | tail -1)
    rm -f "$list"
    [ -n "$deb" ] || die "$(t "não achei o $name em $folder" "could not find $name in $folder")"
    msg "$(t "Baixando $deb" "Downloading $deb")"
    download "$folder$deb" "$dest.deb"
    mkdir -p "$dest"
    dpkg-deb -x "$dest.deb" "$dest"
    rm -f "$dest.deb"
}

build_iso() {
    case $arch in x86_64) ;; *) die "$(t "a ISO é só para x86_64 (amd64)" "the ISO is x86_64 (amd64) only")" ;; esac
    has dpkg-deb || die "$(t "falta o dpkg-deb (pacote dpkg)" "dpkg-deb is missing (dpkg package)")"
    has sudo || die "$(t "falta o sudo" "sudo is missing")"
    # live-build checks for the system's debootstrap even when it uses the downloaded one.
    [ -x /usr/sbin/debootstrap ] || die "$(t "falta o debootstrap (sudo apt install debootstrap)" "debootstrap is missing (sudo apt install debootstrap)")"
    # GLOVE_USE_PACKAGES: the .deb files of this version are already in pacotes/ (CI).
    if [ -n "${GLOVE_USE_PACKAGES:-}" ] && [ -f "$out_dir/glove_${version}_amd64.deb" ] && [ -f "$out_dir/glove-os_${version}_all.deb" ] && [ -f "$out_dir/glove-mide-icons_${mide_icons_version}_all.deb" ]; then
        msg "$(t "Usando os pacotes prontos em $out_dir" "Using the ready packages in $out_dir")"
    else
        package_deb
        package_glove_os
        package_mide_icons
    fi
    base="$root_dir/iso"
    tools_dir="$base/ferramentas"
    mkdir -p "$tools_dir"
    fetch_tool live-build "$tools_dir/live-build"
    fetch_tool debootstrap "$tools_dir/debootstrap"
    # The tree live-build uses outside the system (like its source tree).
    lbt="$tools_dir/lb"
    if [ ! -e "$lbt/scripts/build.sh" ]; then
        mkdir -p "$lbt"
        ln -sfn ../live-build/usr/lib/live "$lbt/scripts"
        ln -sfn ../live-build/usr/share/live/build "$lbt/share"
        ln -sfn ../live-build/usr/share/live/build/functions "$lbt/functions"
        ln -sfn ../live-build/usr/share/live/build/data "$lbt/data"
    fi
    export PATH="$tools_dir/live-build/usr/bin:$tools_dir/debootstrap/usr/sbin:$PATH"
    export LIVE_BUILD="$lbt"
    # Its version comes from /usr/share; outside the system, read it from the downloaded tree.
    sed -i 's#cat /usr/share/live/build/VERSION#cat "${LIVE_BUILD}/share/VERSION"#' "$tools_dir/live-build/usr/share/live/build/functions/common.sh"
    # The boot menu with the Glove OS name (instead of "Live system").
    sed -i 's/"Live system/"Glove OS/g' "$tools_dir/live-build/usr/lib/live/build/binary_grub_cfg"
    sed -i 's/Live system/Glove OS/g' "$tools_dir/live-build/usr/share/live/build/bootloaders/syslinux_common/live.cfg.in"
    # The boot menu starts Glove OS by itself after 5 seconds (live-build waits forever).
    bl="$tools_dir/live-build/usr/share/live/build/bootloaders"
    grep -q '^set timeout=' "$bl/grub-pc/config.cfg" || sed -i 's/^set default=0$/set default=0\nset timeout=5/' "$bl/grub-pc/config.cfg"
    sed -i 's/^timeout 0$/timeout 50/' "$bl/isolinux/isolinux.cfg" "$bl/syslinux/syslinux.cfg" "$bl/extlinux/extlinux.conf"
    export DEBOOTSTRAP_DIR="$tools_dir/debootstrap/usr/share/debootstrap"
    build_dir="$base/build"
    # A previous build: start clean (the downloaded packages stay in the cache).
    if [ -d "$build_dir" ]; then
        (cd "$build_dir" && sudo env PATH="$PATH" LIVE_BUILD="$LIVE_BUILD" DEBOOTSTRAP_DIR="$DEBOOTSTRAP_DIR" lb clean) || true
    fi
    mkdir -p "$build_dir"
    cd "$build_dir"
    msg "$(t "Configurando a imagem (Debian $debian_suite)" "Configuring the image (Debian $debian_suite)")"
    lb config \
        --distribution "$debian_suite" \
        --archive-areas "main contrib non-free non-free-firmware" \
        --mirror-bootstrap "$mirror" --mirror-chroot "$mirror" --mirror-binary "$mirror" \
        --debian-installer none \
        --binary-images iso-hybrid \
        --apt-recommends false \
        --firmware-chroot false \
        --memtest none \
        --iso-application "Glove OS" --iso-publisher "Glove OS - $url" --iso-volume "Glove OS $version" \
        --bootappend-live "boot=live components quiet splash username=glove user-fullname=Glove hostname=glove-os locales=pt_BR.UTF-8 keyboard-layouts=br"
    cp -r "$root_dir/data/iso/package-lists/." config/package-lists/
    mkdir -p config/hooks/normal config/packages.chroot
    cp -r "$root_dir/data/iso/hooks/normal/." config/hooks/normal/
    # GLOVE_NO_REPOSITORY: the Glove apt repository is not online (a fork without the
    # signing key, Pages off): the image goes without it, or apt would stop the build.
    if [ -n "${GLOVE_NO_REPOSITORY:-}" ]; then
        printf '#!/bin/sh\n# The Glove repository was offline when this ISO was built.\nrm -f /etc/apt/sources.list.d/glove-os.sources\n' > config/hooks/normal/0050-sem-repositorio.hook.chroot
        chmod +x config/hooks/normal/0050-sem-repositorio.hook.chroot
    fi
    rm -f config/packages.chroot/glove_*.deb config/packages.chroot/glove-os_*.deb config/packages.chroot/glove-mide-icons_*.deb config/packages.chroot/jangada_*.deb config/packages.chroot/glove-web_*.deb config/packages.chroot/glove-code_*.deb config/packages.chroot/glove-forms_*.deb config/packages.chroot/glove-nearby_*.deb config/packages.chroot/glove-calc_*.deb config/packages.chroot/glove-netutil_*.deb
    cp "$out_dir/glove_${version}_amd64.deb" "$out_dir/glove-os_${version}_all.deb" "$out_dir/glove-mide-icons_${mide_icons_version}_all.deb" config/packages.chroot/
    # The browser (glove-os depends on it): the Jangada package of the pinned version.
    (cd "$root_dir" && package_jangada)
    cp "$out_dir/jangada_${jangada_version}_amd64.deb" config/packages.chroot/
    # Glove Code (glove depends on it): the package of its release, already in pacotes/ in CI.
    gc="$out_dir/glove-code_${glove_code_version}_amd64.deb"
    if [ ! -f "$gc" ]; then
        curl -fsSL --retry 3 --max-time 300 "https://github.com/fabioaacarneiro/glove-code/releases/download/v$glove_code_version/glove-code_${glove_code_version}_amd64.deb" -o "$gc.parte" && mv "$gc.parte" "$gc" || die "$(t "não deu para baixar o Glove Code" "could not download Glove Code")"
    fi
    cp "$gc" config/packages.chroot/
    # Glove Forms (glove depends on it too): the same.
    gf="$out_dir/glove-forms_${glove_forms_version}_amd64.deb"
    if [ ! -f "$gf" ]; then
        curl -fsSL --retry 3 --max-time 300 "https://github.com/fabioaacarneiro/glove-forms/releases/download/v$glove_forms_version/glove-forms_${glove_forms_version}_amd64.deb" -o "$gf.parte" && mv "$gf.parte" "$gf" || die "$(t "não deu para baixar o Glove Forms" "could not download Glove Forms")"
    fi
    cp "$gf" config/packages.chroot/
    # Glove Nearby (glove depends on it too): the same.
    gn="$out_dir/glove-nearby_${glove_nearby_version}_amd64.deb"
    if [ ! -f "$gn" ]; then
        curl -fsSL --retry 3 --max-time 300 "https://github.com/fabioaacarneiro/glove-nearby/releases/download/v$glove_nearby_version/glove-nearby_${glove_nearby_version}_amd64.deb" -o "$gn.parte" && mv "$gn.parte" "$gn" || die "$(t "não deu para baixar o Glove Nearby" "could not download Glove Nearby")"
    fi
    cp "$gn" config/packages.chroot/
    # The Calculator (glove depends on it too): the same.
    gk="$out_dir/glove-calc_${glove_calc_version}_amd64.deb"
    if [ ! -f "$gk" ]; then
        curl -fsSL --retry 3 --max-time 300 "https://github.com/fabioaacarneiro/glove-calc/releases/download/v$glove_calc_version/glove-calc_${glove_calc_version}_amd64.deb" -o "$gk.parte" && mv "$gk.parte" "$gk" || die "$(t "não deu para baixar a Calculadora" "could not download the Calculator")"
    fi
    cp "$gk" config/packages.chroot/
    # The Network Utility (glove depends on it too): the same.
    gu="$out_dir/glove-netutil_${glove_netutil_version}_amd64.deb"
    if [ ! -f "$gu" ]; then
        curl -fsSL --retry 3 --max-time 300 "https://github.com/fabioaacarneiro/glove-netutil/releases/download/v$glove_netutil_version/glove-netutil_${glove_netutil_version}_amd64.deb" -o "$gu.parte" && mv "$gu.parte" "$gu" || die "$(t "não deu para baixar o Utilitário de Rede" "could not download the Network Utility")"
    fi
    cp "$gu" config/packages.chroot/
    # The driver of the Goodix fingerprint readers goes as a file (in packages.chroot it would be
    # installed): the installer puts it in the computers that have one, also without Internet.
    gd="$out_dir/$(goodix_driver_deb)"
    [ -f "$gd" ] || (cd "$root_dir" && package_goodix_driver)
    mkdir -p config/includes.chroot/usr/share/glove-os/drivers
    install -m 644 "$gd" config/includes.chroot/usr/share/glove-os/drivers/libfprint-goodix55b4.deb
    # Boot menu (BIOS and UEFI): the Glove OS wallpaper as the background image, and
    # the menu placed below the glove (live-build copies config/bootloaders over its own).
    mkdir -p config/includes.binary config/bootloaders
    cp -r "$root_dir/data/iso/includes.binary/." config/includes.binary/
    cp -r "$root_dir/data/iso/bootloaders/." config/bootloaders/
    msg "$(t "Montando a ISO (pede a senha do sudo; leva de 15 a 40 minutos e baixa uns 1,5 GB)" "Building the ISO (asks for the sudo password; takes 15 to 40 minutes and downloads about 1.5 GB)")"
    sudo env PATH="$PATH" LIVE_BUILD="$LIVE_BUILD" DEBOOTSTRAP_DIR="$DEBOOTSTRAP_DIR" lb build
    iso=$(ls -t ./*.iso 2>/dev/null | head -1)
    [ -n "$iso" ] || die "$(t "a ISO não foi gerada; veja $build_dir/build.log" "the ISO was not built; see $build_dir/build.log")"
    final="$base/glove-os-${version}-amd64.iso"
    sudo mv "$iso" "$final"
    sudo chown "$(id -u):$(id -g)" "$final"
    cd "$root_dir"
    msg "$(t "ISO pronta: $final" "ISO ready: $final")"
    echo "$(t "Para testar numa máquina virtual: ./glove-setup-tool.sh iso test" "To try it in a virtual machine: ./glove-setup-tool.sh iso test")"
    echo "$(t "Para gravar num pendrive (apaga o pendrive!): sudo dd if=$final of=/dev/sdX bs=4M status=progress oflag=sync" "To write it to a USB stick (erases the stick!): sudo dd if=$final of=/dev/sdX bs=4M status=progress oflag=sync")"
}

# Starts the ISO in a virtual machine (QEMU), with a 32 GB virtual disk to try the installer.
test_iso() {
    final=$(ls -t "$root_dir"/iso/glove-os-*-amd64.iso "$root_dir"/iso/glove-*-amd64.iso 2>/dev/null | head -1)
    [ -n "$final" ] || die "$(t "nenhuma ISO em iso/; rode ./glove-setup-tool.sh iso" "no ISO in iso/; run ./glove-setup-tool.sh iso")"
    has qemu-system-x86_64 || die "$(t "falta o QEMU (sudo apt install qemu-system-x86 ovmf)" "QEMU is missing (sudo apt install qemu-system-x86 ovmf)")"
    disk="$root_dir/iso/disco-teste.qcow2"
    [ -f "$disk" ] || qemu-img create -f qcow2 "$disk" 32G >/dev/null
    uefi=""
    for f in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd /usr/share/ovmf/OVMF.fd; do
        if [ -f "$f" ]; then
            vars="$root_dir/iso/ovmf-vars.fd"
            [ -f "$vars" ] || cp "$(dirname "$f")/$(basename "$f" | sed 's/CODE/VARS/')" "$vars" 2>/dev/null || true
            if [ -f "$vars" ]; then uefi="-drive if=pflash,format=raw,readonly=on,file=$f -drive if=pflash,format=raw,file=$vars"; else uefi="-bios $f"; fi
            break
        fi
    done
    kvm=""
    [ -w /dev/kvm ] && kvm="-enable-kvm -cpu host"
    msg "$(t "Ligando a máquina virtual (feche a janela para desligar)" "Starting the virtual machine (close the window to turn it off)")"
    # shellcheck disable=SC2086
    qemu-system-x86_64 $kvm -m 4096 -smp 2 $uefi -drive file="$disk",if=virtio -cdrom "$final" -boot menu=on -vga virtio -display gtk,gl=off -device intel-hda -device hda-duplex -nic user
}

show_help() {
    if [ "$lang" = pt ]; then cat <<'END'
Ferramenta de instalação do Glove (qualquer Linux)

  ./glove-setup-tool.sh                      menu
  ./glove-setup-tool.sh install [PREFIXO]    compila e instala (padrão: /usr/local)
  ./glove-setup-tool.sh uninstall            o inverso de install
  ./glove-setup-tool.sh deb|slackware|rpm|arch|all   gera os pacotes em pacotes/
  ./glove-setup-tool.sh jangada              baixa (ou compila) o pacote do navegador, a Jangada
  ./glove-setup-tool.sh deps                 instala o que falta para compilar
  ./glove-setup-tool.sh login [remove]       torna a tela de login do Glove a principal
                                             (= sudo systemctl enable --force glove-login)
  ./glove-setup-tool.sh grub [remove]        põe o papel de parede do Glove OS na tela do GRUB
                                             (o menu que aparece ao ligar o computador)
  ./glove-setup-tool.sh iso                  monta a ISO do Glove ao vivo (Debian) em iso/
  ./glove-setup-tool.sh iso test             liga a ISO numa máquina virtual (QEMU)

O pacote e o "install" trazem tudo, inclusive a tela de login (serviço glove-login,
sobre o greetd). Detalhes: README.md, seção "Instalar no sistema".
Para testar sem instalar nada: ./install.sh (usa os programas do projeto).
END
    else cat <<'END'
Glove setup tool (any Linux)

  ./glove-setup-tool.sh                      menu
  ./glove-setup-tool.sh install [PREFIX]     build and install (default: /usr/local)
  ./glove-setup-tool.sh uninstall            the reverse of install
  ./glove-setup-tool.sh deb|slackware|rpm|arch|all   build packages into pacotes/
  ./glove-setup-tool.sh deps                 install what's missing to build
  ./glove-setup-tool.sh login [remove]       make the Glove login screen the main one
                                             (= sudo systemctl enable --force glove-login)
  ./glove-setup-tool.sh grub [remove]        put the Glove OS wallpaper on the GRUB screen
                                             (the menu shown when the computer starts)
  ./glove-setup-tool.sh iso                  build the Glove live ISO (Debian) into iso/
  ./glove-setup-tool.sh iso test             start the ISO in a virtual machine (QEMU)

The package and "install" bring everything, including the login screen (the glove-login
service, on top of greetd). Details: README.en.md, "Installing" section.
To try it without installing anything: ./install.sh (uses the project's programs).
END
    fi
}

# --- menu ---------------------------------------------------------------------------

menu() {
    echo "$(t "Glove $version — instalador ($(distro), $arch)" "Glove $version — setup tool ($(distro), $arch)")"
    echo
    echo "$(t "  1) Instalar (compila e instala em /usr/local)" "  1) Install (builds and installs in /usr/local)")"
    echo "$(t "  2) Desinstalar" "  2) Uninstall")"
    echo "$(t "  3) Pacote .deb (Debian, Ubuntu, Mint…)" "  3) .deb package (Debian, Ubuntu, Mint…)")"
    echo "$(t "  4) Pacote .tgz (Slackware)" "  4) .tgz package (Slackware)")"
    echo "$(t "  5) Pacote .rpm (Fedora, openSUSE…)" "  5) .rpm package (Fedora, openSUSE…)")"
    echo "$(t "  6) Pacote do Arch (.pkg.tar.zst e PKGBUILD)" "  6) Arch package (.pkg.tar.zst and PKGBUILD)")"
    echo "$(t "  7) Todos os pacotes" "  7) All packages")"
    echo "$(t "  8) Instalar o que falta para compilar" "  8) Install what’s missing to build")"
    echo "$(t "  9) Tela de login do Glove (greetd)" "  9) Glove login screen (greetd)")"
    echo "$(t " 10) ISO do Glove ao vivo (Debian)" " 10) Glove live ISO (Debian)")"
    echo "$(t " 11) Tela do GRUB com o papel de parede do Glove OS" " 11) GRUB screen with the Glove OS wallpaper")"
    echo "$(t "  0) Sair" "  0) Quit")"
    printf '%s ' "$(t 'Escolha:' 'Choose:')"
    read -r op || op=0
    case "$op" in
        1) install_glove ;;
        2) uninstall_glove ;;
        3) package_deb ;;
        4) package_slackware ;;
        5) package_rpm ;;
        6) package_arch ;;
        7) package_deb; package_slackware; package_rpm; package_arch ;;
        8) install_deps ;;
        9) login ;;
        10) build_iso ;;
        11) grub_screen ;;
        *) exit 0 ;;
    esac
}

case "${1:-}" in
    "") menu ;;
    install) install_glove "$2" ;;
    uninstall|remove) uninstall_glove "$2" ;;
    deb) package_deb ;;
    glove-os) package_glove_os ;;
    mide-icons) package_mide_icons ;;
    goodix-driver) package_goodix_driver ;;
    jangada|web|browser) package_jangada ;;
    slackware|slack|tgz) package_slackware ;;
    rpm|fedora) package_rpm ;;
    arch|pacman) package_arch ;;
    all|packages) package_deb; package_slackware; package_rpm; package_arch ;;
    deps|dependencies) install_deps ;;
    login) shift; login "$@" ;;
    grub|bootloader) shift; grub_screen "$@" ;;
    iso) case "${2:-}" in test) test_iso ;; *) build_iso ;; esac ;;
    _stage) stage_no_build=1; stage "$2" "$3" "$4" ;;
    -h|--help|help) show_help ;;
    *) die "$(t "opção desconhecida: $1 (veja ./glove-setup-tool.sh help)" "unknown option: $1 (see ./glove-setup-tool.sh help)")" ;;
esac
