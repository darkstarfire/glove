//! The installation on the BSD base: ZFS, as the system's own disk format.
//!
//! 1. Partitions (gpart): the whole disk (GPT: the EFI partition, the BIOS boot code,
//!    4 GB of swap and ZFS in the rest), or ZFS in the largest free space or in a chosen
//!    partition (next to another system, reusing its EFI partition).
//! 2. The pool "glove" (zstd compression) with boot environments: glove/ROOT/default is
//!    the system (bectl can keep a copy before each update and go back to it), apart
//!    from /home, /tmp and /var/log.
//! 3. The live system is copied as it came on the disc (not the copies in memory): the
//!    root, through a read-only nullfs view of it, and /usr, from its compressed image.
//! 4. Configures: what is only of the live system goes away (its account, the automatic
//!    login, the installer at the start, the root on the disc), then the computer's name,
//!    time zone, keyboard of the console, the account (administrator: wheel) and the
//!    Glove preferences.
//! 5. The loader (no GRUB: the system's own), in the EFI partition and, on the whole disk,
//!    for BIOS too; the pool is exported.

use glove_config::tr;

use crate::discos::part_path;
use crate::motor::{Acao, Escolhas, Modo, Passo, ALVO};

/// The name of the pool.
pub const POOL: &str = "glove";
/// Where the live system is seen as it came on the disc.
pub const ORIGEM: &str = "/var/run/glove-install-source";
/// How many entries the copy has (written when the image was made).
pub const CONTAGEM: &str = "/etc/glove/live-files";

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}
fn rodar(args: &[&str]) -> Acao {
    Acao::Rodar { args: s(args), entrada: None, opcional: false, secreto: false }
}
fn opcional(args: &[&str]) -> Acao {
    Acao::Rodar { args: s(args), entrada: None, opcional: true, secreto: false }
}
fn escrever(caminho: &str, conteudo: String) -> Acao {
    Acao::Escrever { caminho: format!("{ALVO}{caminho}"), conteudo }
}
fn alvo(p: &str) -> String {
    format!("{ALVO}{p}")
}

/// "/dev/nda0" → "nda0" (gpart wants the name).
fn nome(path: &str) -> &str {
    path.strip_prefix("/dev/").unwrap_or(path)
}

/// The console keymap for an X keyboard layout, if the system has one.
pub fn keymap(layout: &str, variante: &str, existe: &dyn Fn(&str) -> bool) -> Option<String> {
    let tries = [format!("{layout}.{variante}.kbd"), format!("{layout}.kbd")];
    tries.into_iter().filter(|k| !variante.is_empty() || !k.contains("..")).find(|k| existe(&format!("/usr/share/vt/keymaps/{k}")))
}

/// The partitions: (ZFS, EFI as (device now, name in the fstab), swap in the fstab) and the
/// steps that make them.
#[allow(clippy::type_complexity)]
fn particoes(e: &Escolhas) -> (String, Option<(String, String)>, Option<String>, Vec<Acao>) {
    let d = &e.disco;
    let disk = nome(&d.path);
    let mut v = Vec::new();
    match e.modo {
        Modo::Inteiro => {
            v.push(opcional(&["swapoff", "-a"]));
            for p in &d.particoes {
                v.push(opcional(&["umount", "-f", &p.path]));
            }
            v.push(opcional(&["gpart", "destroy", "-F", disk]));
            // GPT labels of their own: the fstab finds the partitions by them, whatever
            // name the disk gets (another port, another disk plugged in first).
            let label = rotulo();
            v.push(rodar(&["gpart", "create", "-s", "gpt", disk]));
            v.push(rodar(&["gpart", "add", "-a", "1m", "-s", "260m", "-t", "efi", "-l", &format!("{label}-efi"), disk]));
            v.push(rodar(&["gpart", "add", "-a", "4k", "-s", "512k", "-t", "freebsd-boot", disk]));
            v.push(rodar(&["gpart", "bootcode", "-b", "/boot/pmbr", "-p", "/boot/gptzfsboot", "-i", "2", disk]));
            v.push(rodar(&["gpart", "add", "-a", "1m", "-s", "4g", "-t", "freebsd-swap", "-l", &format!("{label}-swap"), disk]));
            v.push(rodar(&["gpart", "add", "-a", "1m", "-t", "freebsd-zfs", "-l", &format!("{label}-zfs"), disk]));
            let esp = part_path(&d.path, 1);
            v.push(rodar(&["newfs_msdos", "-F", "32", "-c", "1", "-L", "EFISYS", &esp]));
            let fstab_esp = format!("/dev/gpt/{label}-efi");
            (part_path(&d.path, 4), Some((esp, fstab_esp)), Some(format!("/dev/gpt/{label}-swap")), v)
        }
        Modo::Livre => {
            let (inicio, setores) = d.livre.unwrap_or((2048, 0));
            // gpart takes the first free index: the partition is found by its label.
            let label = rotulo();
            v.push(rodar(&["gpart", "add", "-b", &inicio.to_string(), "-s", &setores.to_string(), "-t", "freebsd-zfs", "-l", &label, disk]));
            (format!("/dev/gpt/{label}"), d.esp().map(|p| (p.path.clone(), p.path.clone())), None, v)
        }
        Modo::Particao(n) => {
            let raiz = d.particoes.iter().find(|p| p.numero == n).map(|p| p.path.clone()).unwrap_or_else(|| part_path(&d.path, n));
            v.push(opcional(&["swapoff", "-a"]));
            v.push(opcional(&["umount", "-f", &raiz]));
            // Its type: ZFS of the BSD (Windows and the other systems leave it alone).
            v.push(rodar(&["gpart", "modify", "-i", &n.to_string(), "-t", "freebsd-zfs", disk]));
            v.push(opcional(&["zpool", "labelclear", "-f", &raiz]));
            (raiz, d.esp().map(|p| (p.path.clone(), p.path.clone())), None, v)
        }
    }
}

/// A label of its own for the partition ("glove" and a few letters of the time).
fn rotulo() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros()).unwrap_or(0);
    format!("glove{:06x}", t & 0xff_ffff)
}

/// The pool and its datasets, mounted under the target.
fn zfs(dev: &str) -> Vec<Acao> {
    let mut v = vec![
        opcional(&["kldload", "-n", "zfs"]),
        rodar(&["mkdir", "-p", ALVO]),
        rodar(&["zpool", "create", "-f", "-o", &format!("altroot={ALVO}"), "-O", "compression=zstd", "-O", "atime=off", "-O", "mountpoint=none", POOL, dev]),
        rodar(&["zfs", "create", "-o", "mountpoint=none", "glove/ROOT"]),
        rodar(&["zfs", "create", "-o", "mountpoint=/", "-o", "canmount=noauto", "glove/ROOT/default"]),
        rodar(&["zfs", "mount", "glove/ROOT/default"]),
        rodar(&["zfs", "create", "-o", "mountpoint=/home", "glove/home"]),
        rodar(&["zfs", "create", "-o", "mountpoint=/tmp", "-o", "exec=on", "-o", "setuid=off", "glove/tmp"]),
        rodar(&["zfs", "create", "-o", "mountpoint=/var", "-o", "canmount=off", "glove/var"]),
        rodar(&["zfs", "create", "-o", "setuid=off", "glove/var/log"]),
        rodar(&["zfs", "create", "-o", "setuid=off", "glove/var/tmp"]),
        rodar(&["zfs", "create", "-o", "exec=off", "-o", "setuid=off", "glove/var/crash"]),
        rodar(&["zpool", "set", "bootfs=glove/ROOT/default", POOL]),
    ];
    v.push(rodar(&["chmod", "1777", &alvo("/tmp"), &alvo("/var/tmp")]));
    v
}

pub fn plano(e: &Escolhas, existe: &dyn Fn(&str) -> bool) -> Vec<Passo> {
    let (raiz, esp, swap, mut part) = particoes(e);
    part.extend(zfs(&raiz));
    let mut passos = vec![Passo { nome: tr!("Preparando o disco").into(), peso: 0.07, acoes: part }];
    passos.push(Passo { nome: tr!("Copiando o sistema").into(), peso: 0.72, acoes: vec![Acao::Copiar] });

    let u = &e.usuario;
    let rc = alvo("/etc/rc.conf");
    let mut cfg = vec![
        // The graphics drivers back where the system loads them (in the live image they
        // were in the compressed /usr).
        rodar(&["rm", "-f", &alvo("/boot/modules")]),
        rodar(&["mv", &alvo("/usr/local/boot/modules"), &alvo("/boot/modules")]),
        opcional(&["kldxref", &alvo("/boot/kernel"), &alvo("/boot/modules")]),
        // What is only of the live system.
        rodar(&["rm", "-rf", &alvo("/conf"), &alvo("/etc/diskless"), &alvo("/etc/rc.conf.local"), &alvo("/boot/loader.conf.d/glove-live.conf"), &alvo("/etc/glove/autologin"), &alvo("/etc/glove/live-files"), &alvo("/etc/xdg/autostart/glove-installer.desktop"), &alvo("/usr/local/share/applications/glove-installer.desktop"), &alvo("/usr/local/etc/sudoers.d/glove-live"), &alvo("/usr.uzip")]),
        opcional(&["pw", "-R", ALVO, "userdel", "glove", "-r"]),
        escrever("/boot/loader.conf.d/glove-disk.conf", "# Glove OS on its disk: the system is on ZFS (the pool glove).\nzfs_load=\"YES\"\n".into()),
    ];
    let mut fstab = String::from("# Glove OS (the system is on ZFS: no line for it)\n");
    if let Some(esp) = &esp {
        fstab.push_str(&format!("{}\t/boot/efi\tmsdosfs\trw\t2\t2\n", esp.1));
    }
    if let Some(sw) = &swap {
        fstab.push_str(&format!("{sw}\tnone\tswap\tsw\t0\t0\n"));
    }
    cfg.push(escrever("/etc/fstab", fstab));
    for kv in [format!("hostname={}", e.computador), "zfs_enable=YES".into(), format!("glove_login_lang={}", e.idioma)] {
        cfg.push(rodar(&["sysrc", "-f", &rc, &kv]));
    }
    if let Some(k) = keymap(&e.layout, &e.variante, existe) {
        cfg.push(rodar(&["sysrc", "-f", &rc, &format!("keymap={k}")]));
    }
    cfg.push(rodar(&["tzsetup", "-s", "-C", ALVO, &e.fuso]));
    // Fresh randomness for the first boot of the new system.
    cfg.push(opcional(&["dd", "if=/dev/random", &format!("of={ALVO}/boot/entropy"), "bs=4096", "count=1"]));
    // The account: administrator (wheel, with its password for sudo), the graphics cards
    // (video) and turning the computer off and sleep (operator). zsh, as on the Mac.
    cfg.push(rodar(&["pw", "-R", ALVO, "useradd", "-n", u, "-c", &e.nome, "-m", "-s", "/usr/local/bin/zsh", "-G", "wheel,video,operator"]));
    cfg.push(Acao::Rodar { args: s(&["pw", "-R", ALVO, "usermod", "-n", u, "-h", "0"]), entrada: Some(format!("{}\n", e.senha)), opcional: false, secreto: true });
    cfg.push(rodar(&["mkdir", "-p", &alvo("/usr/local/etc/sudoers.d")]));
    cfg.push(escrever("/usr/local/etc/sudoers.d/glove-admin", "# Glove OS: administrators (group wheel) with their password.\nDefaults lecture=never\n%wheel ALL=(ALL:ALL) ALL\n".into()));
    cfg.push(rodar(&["chmod", "440", &alvo("/usr/local/etc/sudoers.d/glove-admin")]));
    // The Glove preferences, the same as on the Debian base.
    let home = format!("/home/{u}");
    cfg.push(rodar(&["mkdir", "-p", &alvo(&format!("{home}/.config/glove")), &alvo("/etc/glove/login")]));
    cfg.push(escrever(&format!("{home}/.config/glove/config.toml"), crate::motor::user_config(e)));
    cfg.push(escrever("/etc/glove/login/config.toml", crate::motor::login_config(e)));
    cfg.push(escrever(&format!("{home}/.config/glove/environment.conf"), format!("LANG={}\n", e.idioma)));
    cfg.push(rodar(&["chroot", ALVO, "chown", "-R", &format!("{u}:{u}"), &format!("{home}/.config")]));
    passos.push(Passo { nome: tr!("Configurando o sistema").into(), peso: 0.12, acoes: cfg });

    // The loader: in the EFI partition (the firmware's list, and on the whole disk also
    // the path every firmware tries); for BIOS the boot code already went in with gpart.
    let mut boot = Vec::new();
    if let Some(esp) = &esp {
        let efi = alvo("/boot/efi");
        boot.push(rodar(&["mkdir", "-p", &efi]));
        boot.push(rodar(&["mount", "-t", "msdosfs", &esp.0, &efi]));
        boot.push(rodar(&["mkdir", "-p", &format!("{efi}/EFI/glove"), &format!("{efi}/EFI/freebsd")]));
        boot.push(rodar(&["cp", &alvo("/boot/loader.efi"), &format!("{efi}/EFI/glove/loader.efi")]));
        // From the first line, graphics mode and no text (only key=value lines: the loader
        // reads /efi/freebsd/loader.env of the partition it started from).
        boot.push(Acao::Escrever { caminho: format!("{efi}/EFI/freebsd/loader.env"), conteudo: "screen.textmode=0\nteken.fg_color=black\nteken.bg_color=black\n".into() });
        if e.modo == Modo::Inteiro {
            boot.push(rodar(&["mkdir", "-p", &format!("{efi}/EFI/BOOT")]));
            boot.push(rodar(&["cp", &alvo("/boot/loader.efi"), &format!("{efi}/EFI/BOOT/BOOTX64.EFI")]));
        }
        if e.uefi {
            boot.push(opcional(&["efibootmgr", "-a", "-c", "-l", &format!("{efi}/EFI/glove/loader.efi"), "-L", "Glove OS"]));
        }
        boot.push(rodar(&["umount", &efi]));
    }
    boot.push(opcional(&["sync"]));
    boot.push(opcional(&["zfs", "umount", "-a"]));
    boot.push(rodar(&["zpool", "export", POOL]));
    passos.push(Passo { nome: tr!("Instalando o carregador de boot").into(), peso: 0.09, acoes: boot });
    passos
}

/// The copy: the root as it came on the disc (a read-only view of it, without the copies
/// in memory over /etc, /var…) and /usr, then the extractions counted against the number
/// written when the image was made. `sh -c` for the pipes; tar lists each entry ("x …").
pub fn script_copia() -> String {
    format!(
        "set -e; mkdir -p {ORIGEM}; mount | grep -q ' on {ORIGEM} ' || mount -t nullfs -o ro / {ORIGEM}; \
         tar -cf - -C {ORIGEM} --exclude ./usr.uzip --exclude ./efi . | tar -xpvf - -C {ALVO} 2>&1; \
         tar -cf - -C /usr . | tar -xpvf - -C {ALVO}/usr 2>&1; \
         umount {ORIGEM}"
    )
}

/// Cleans up after a failed installation (the pool and the view of the live system).
pub fn desfazer() -> Vec<Vec<String>> {
    vec![s(&["umount", "-f", &alvo("/boot/efi")]), s(&["zfs", "umount", "-a"]), s(&["zpool", "export", "-f", POOL]), s(&["umount", "-f", ORIGEM])]
}

/// Are we on the live system of the BSD base (the compressed /usr on the disc)?
pub fn ao_vivo() -> bool {
    std::path::Path::new("/usr.uzip").exists() && std::path::Path::new("/etc/diskless").exists()
}

/// Does this computer start by UEFI? (machdep.bootmethod: "UEFI" or "BIOS").
pub fn uefi() -> bool {
    std::process::Command::new("sysctl").args(["-n", "machdep.bootmethod"]).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "UEFI")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discos::{Disco, Particao};

    fn esc(modo: Modo, uefi: bool) -> Escolhas {
        let disco = Disco {
            path: "/dev/nda0".into(),
            nome: "Teste".into(),
            tamanho: 500_000_000_000,
            removivel: false,
            tabela: "gpt".into(),
            setor: 512,
            particoes: vec![Particao { path: "/dev/nda0p1".into(), numero: 1, tamanho: 260 << 20, fs: "vfat".into(), rotulo: String::new(), esp: true, inicio: 2048 }],
            livre: Some((1050624, 400_000_000)),
            ao_vivo: false,
        };
        Escolhas { idioma: "pt_BR.UTF-8".into(), layout: "br".into(), variante: String::new(), fuso: "America/Sao_Paulo".into(), disco, modo, nome: "Ana".into(), usuario: "ana".into(), senha: "segredo".into(), computador: "pc-ana".into(), uefi, tema: "modern".into(), goodix: false }
    }

    fn cmds(p: &[Passo]) -> Vec<String> {
        p.iter().flat_map(|x| x.acoes.iter()).filter_map(|a| if let Acao::Rodar { args, .. } = a { Some(args.join(" ")) } else { None }).collect()
    }

    fn escritos(p: &[Passo]) -> Vec<(String, String)> {
        p.iter().flat_map(|x| x.acoes.iter()).filter_map(|a| if let Acao::Escrever { caminho, conteudo } = a { Some((caminho.clone(), conteudo.clone())) } else { None }).collect()
    }

    #[test]
    fn the_whole_disk_on_zfs() {
        let p = plano(&esc(Modo::Inteiro, true), &|k| k.ends_with("/br.kbd"));
        let c = cmds(&p);
        assert!(c.iter().any(|x| x == "gpart create -s gpt nda0"));
        assert!(c.iter().any(|x| x == "gpart bootcode -b /boot/pmbr -p /boot/gptzfsboot -i 2 nda0"));
        assert!(c.iter().any(|x| x == "newfs_msdos -F 32 -c 1 -L EFISYS /dev/nda0p1"));
        assert!(c.iter().any(|x| x.starts_with("zpool create") && x.ends_with("glove /dev/nda0p4")));
        assert!(c.iter().any(|x| x == "zpool set bootfs=glove/ROOT/default glove"));
        assert!(c.iter().any(|x| x.ends_with("keymap=br.kbd")));
        assert!(c.iter().any(|x| x.contains("EFI/BOOT/BOOTX64.EFI")));
        assert!(c.iter().any(|x| x.starts_with("efibootmgr")));
        assert_eq!(c.last().unwrap(), "zpool export glove");
        // The password never shows in the arguments.
        assert!(!c.iter().any(|x| x.contains("segredo")));
        let w = escritos(&p);
        let fstab = &w.iter().find(|(c, _)| c.ends_with("/etc/fstab")).unwrap().1;
        // By the GPT labels made with the partitions, not by the disk's name.
        assert!(fstab.contains("/dev/gpt/glove") && fstab.contains("-efi\t/boot/efi\tmsdosfs") && fstab.contains("-swap\tnone\tswap"));
        assert!(!fstab.contains("nda0"));
        assert!(w.iter().any(|(c, t)| c.ends_with("/home/ana/.config/glove/config.toml") && t.contains("theme = \"modern\"")));
    }

    #[test]
    fn next_to_another_system_keeps_it() {
        let c = cmds(&plano(&esc(Modo::Livre, true), &|_| false));
        assert!(!c.iter().any(|x| x.starts_with("gpart destroy") || x.starts_with("gpart create") || x.starts_with("newfs_msdos")));
        assert!(c.iter().any(|x| x.starts_with("gpart add -b 1050624 -s 400000000 -t freebsd-zfs -l glove")));
        assert!(c.iter().any(|x| x.starts_with("zpool create") && x.contains("/dev/gpt/glove")));
        assert!(c.iter().any(|x| *x == format!("mount -t msdosfs /dev/nda0p1 {ALVO}/boot/efi")));
        // The firmware's default path stays the other system's.
        assert!(!c.iter().any(|x| x.contains("BOOTX64")));
        let c = cmds(&plano(&esc(Modo::Particao(2), true), &|_| false));
        assert!(c.iter().any(|x| x == "gpart modify -i 2 -t freebsd-zfs nda0"));
        assert!(c.iter().any(|x| x.ends_with("glove /dev/nda0p2")));
    }

    #[test]
    fn console_keymaps() {
        assert_eq!(keymap("br", "", &|k| k.ends_with("/br.kbd")), Some("br.kbd".into()));
        assert_eq!(keymap("us", "intl", &|k| k.ends_with("/us.intl.kbd") || k.ends_with("/us.kbd")), Some("us.intl.kbd".into()));
        assert_eq!(keymap("xx", "", &|_| false), None);
    }
}
