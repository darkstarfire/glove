//! A volta automática ao init anterior ("tenta, volta, remove"), pelo GRUB.
//!
//! Ativar põe dois arquivos:
//! - `/etc/default/grub.d/glove-init.cfg`: a linha do kernel das entradas normais ganha
//!   `$glove_init_arg`, uma variável do GRUB (o Debian faz o mesmo com o `$vt_handoff`); a
//!   entrada de recuperação não, e liga sempre pelo init anterior;
//! - `/etc/grub.d/01_glove_init`: o trecho do menu que, **antes de ligar o kernel**, desconta
//!   uma tentativa no grubenv e grava (`save_env`); com tentativas, a variável vira
//!   `init=/usr/lib/glove/glove-init panic=10`; sem, o estado vira `voltou` e o boot é pelo
//!   init anterior.
//!
//! Só a sessão, ao chegar à área de trabalho, devolve as tentativas (`confirmar`). Um init que
//! trava, entra em pânico ou não leva à sessão não devolve nada, e no máximo 3 boots depois o
//! computador liga como antes, sem ninguém escolher nada.

use std::path::Path;
use std::process::Command;

pub const GRUBENV: &str = "/boot/grub/grubenv";
const CFG: &str = "/etc/default/grub.d/glove-init.cfg";
const MENU: &str = "/etc/grub.d/01_glove_init";
pub const TENTATIVAS: u32 = 3;

pub const CFG_TEXTO: &str = r#"# Glove Init (openspec/changes/02-glove-init): as entradas normais do menu ganham a variável
# $glove_init_arg, que o /etc/grub.d/01_glove_init preenche conforme as tentativas no grubenv.
# A entrada de recuperação não a tem: liga sempre pelo init anterior.
GRUB_CMDLINE_LINUX_DEFAULT="$GRUB_CMDLINE_LINUX_DEFAULT \$glove_init_arg"
"#;

/// O script do grub.d (ele imprime o trecho do menu).
pub fn menu_texto() -> String {
    format!(
        r#"#!/bin/sh
# Glove Init: as tentativas, descontadas antes de o kernel ligar (openspec/changes/02-glove-init).
# Gerado pelo glove-svc ativar; o glove-svc desativar o remove.
cat <<'FIM'
{}
FIM
"#,
        trecho_grub()
    )
}

/// O trecho do menu do GRUB. O 00_header já leu o grubenv (load_env).
pub fn trecho_grub() -> String {
    format!(
        r#"# Glove Init: as tentativas (glove_init=on, glove_init_tries=3..0).
set glove_init_arg=
if [ "${{glove_init}}" = "on" ]; then
  if [ "${{glove_init_tries}}" = "3" ]; then
    set glove_init_tries=2
  elif [ "${{glove_init_tries}}" = "2" ]; then
    set glove_init_tries=1
  elif [ "${{glove_init_tries}}" = "1" ]; then
    set glove_init_tries=0
  else
    set glove_init=voltou
  fi
  save_env glove_init glove_init_tries
  if [ "${{glove_init}}" = "on" ]; then
    # Sem o Plymouth: com o Glove Init ele não sobe nem no initramfs (ele disputava a placa
    # de vídeo e o terminal com o driver da NVIDIA e a tela de login).
    set glove_init_arg="init=/usr/lib/glove/glove-init panic=10 plymouth.enable=0"
    # mostrar_log no /etc/glove/init.toml: as mensagens do kernel e dos serviços na tela.
    if [ "${{glove_init_log}}" = "1" ]; then
      set glove_init_arg="${{glove_init_arg}} loglevel=6"
    fi
  fi
fi"#
    )
}

#[derive(Debug, PartialEq, Clone)]
pub struct Estado {
    /// on, voltou, off (ou vazio: nunca ativado).
    pub modo: String,
    pub tentativas: Option<u32>,
}

pub fn estado() -> Estado {
    estado_de(&std::fs::read_to_string(GRUBENV).unwrap_or_default())
}

pub fn estado_de(env: &str) -> Estado {
    let get = |k: &str| env.lines().find_map(|l| l.strip_prefix(&format!("{k}="))).map(str::to_string);
    Estado { modo: get("glove_init").unwrap_or_default(), tentativas: get("glove_init_tries").and_then(|t| t.parse().ok()) }
}

/// Dá para ativar aqui? (O GRUB precisa conseguir gravar o grubenv: ext2/3/4, fora de LVM,
/// RAID e criptografia. Sem isso não há como contar as tentativas, e sem elas não há volta.)
pub fn pode_ativar() -> Result<(), String> {
    for (p, o_que) in [("/usr/lib/glove/glove-init", "o Glove Init"), ("/usr/sbin/update-grub", "o update-grub"), ("/usr/bin/grub-editenv", "o grub-editenv"), ("/etc/grub.d/00_header", "o GRUB")] {
        if !Path::new(p).exists() {
            return Err(format!("falta {o_que} ({p})"));
        }
    }
    let o = Command::new("findmnt").args(["-no", "FSTYPE,SOURCE", "-T", "/boot/grub"]).output().map_err(|e| format!("findmnt: {e}"))?;
    let t = String::from_utf8_lossy(&o.stdout).to_string();
    let mut w = t.split_whitespace();
    let (fs, dev) = (w.next().unwrap_or(""), w.next().unwrap_or(""));
    disco_aceito(fs, dev)
}

pub fn disco_aceito(fs: &str, dev: &str) -> Result<(), String> {
    if !matches!(fs, "ext2" | "ext3" | "ext4") {
        return Err(format!("o /boot/grub está em {fs}, onde o GRUB não grava as tentativas (precisa de ext4)"));
    }
    if dev.starts_with("/dev/mapper/") || dev.starts_with("/dev/md") || dev.starts_with("/dev/dm-") {
        return Err(format!("o /boot/grub está em {dev} (LVM, RAID ou criptografia), onde o GRUB não grava as tentativas"));
    }
    Ok(())
}

fn editenv(args: &[&str]) -> Result<(), String> {
    if !Path::new(GRUBENV).exists() {
        let _ = Command::new("grub-editenv").args([GRUBENV, "create"]).status();
    }
    let ok = Command::new("grub-editenv").arg(GRUBENV).arg("set").args(args).status().map(|s| s.success()).unwrap_or(false);
    ok.then_some(()).ok_or_else(|| "o grub-editenv falhou".to_string())
}

fn update_grub() -> Result<(), String> {
    let o = Command::new("update-grub").output().map_err(|e| format!("update-grub: {e}"))?;
    o.status.success().then_some(()).ok_or_else(|| format!("o update-grub falhou: {}", String::from_utf8_lossy(&o.stderr).trim()))
}

/// Ativa: o próximo boot já é pelo Glove Init, com 3 tentativas.
pub fn ativar() -> Result<(), String> {
    pode_ativar()?;
    std::fs::create_dir_all("/etc/default/grub.d").map_err(|e| e.to_string())?;
    std::fs::write(CFG, CFG_TEXTO).map_err(|e| format!("{CFG}: {e}"))?;
    std::fs::write(MENU, menu_texto()).map_err(|e| format!("{MENU}: {e}"))?;
    unsafe { libc::chmod(c"/etc/grub.d/01_glove_init".as_ptr(), 0o755) };
    update_grub()?;
    let cfg = std::fs::read_to_string("/boot/grub/grub.cfg").unwrap_or_default();
    if !cfg.contains("$glove_init_arg") || !cfg.contains("glove_init_tries") {
        let _ = desativar();
        return Err("o grub.cfg novo não tem o Glove Init; nada foi mudado".into());
    }
    editenv(&["glove_init=on", &format!("glove_init_tries={TENTATIVAS}")])?;
    sincronizar_log(crate::config::ler().mostrar_log)
}

/// Depois de uma atualização: o trecho do menu instalado por uma versão anterior é trocado pelo
/// desta (o update-grub só roda se mudou). Nada a fazer se o Glove Init não está ativado.
pub fn atualizar_menu() -> Result<bool, String> {
    if !Path::new(MENU).exists() {
        return Ok(false);
    }
    let novo = menu_texto();
    let cfg_ok = std::fs::read_to_string(CFG).is_ok_and(|t| t == CFG_TEXTO);
    if std::fs::read_to_string(MENU).is_ok_and(|t| t == novo) && cfg_ok {
        return Ok(false);
    }
    std::fs::write(CFG, CFG_TEXTO).map_err(|e| format!("{CFG}: {e}"))?;
    std::fs::write(MENU, &novo).map_err(|e| format!("{MENU}: {e}"))?;
    unsafe { libc::chmod(c"/etc/grub.d/01_glove_init".as_ptr(), 0o755) };
    update_grub()?;
    Ok(true)
}

/// Desativa: o boot volta a ser sempre pelo init anterior.
pub fn desativar() -> Result<(), String> {
    editenv(&["glove_init=off", "glove_init_tries=0"])?;
    let _ = std::fs::remove_file(CFG);
    let _ = std::fs::remove_file(MENU);
    update_grub()
}

/// A sessão chegou à área de trabalho pelo Glove Init: as tentativas voltam a 3.
pub fn confirmar() -> Result<(), String> {
    if !Path::new("/run/glove/init").exists() {
        return Ok(()); // pelo init anterior: nada a confirmar
    }
    if estado().modo != "on" {
        return Ok(());
    }
    editenv(&[&format!("glove_init_tries={TENTATIVAS}")])
}

/// O `mostrar_log` do init.toml no grubenv (o GRUB o lê antes de o kernel ligar).
pub fn sincronizar_log(mostrar: bool) -> Result<(), String> {
    let atual = std::fs::read_to_string(GRUBENV).unwrap_or_default().lines().any(|l| l == "glove_init_log=1");
    if atual == mostrar {
        return Ok(());
    }
    editenv(&[if mostrar { "glove_init_log=1" } else { "glove_init_log=0" }])
}

/// O modo de emergência: o próximo boot é pelo init anterior.
pub fn voltar_ao_anterior() {
    let _ = std::process::Command::new("mount").args(["-o", "remount,rw", "/"]).status();
    let _ = editenv(&["glove_init=voltou", "glove_init_tries=0"]);
    unsafe { libc::sync() };
}

/// Ligou pelo Glove Init, mas o grubenv continua com todas as tentativas: o GRUB não está
/// gravando (o save_env falhou), e sem isso não há volta. O Glove Init se desliga (este boot
/// segue).
pub fn conferir_contagem() {
    let cmdline = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    if !cmdline.split_whitespace().any(|w| w == "init=/usr/lib/glove/glove-init") {
        return;
    }
    let e = estado();
    if e.modo == "on" && e.tentativas == Some(TENTATIVAS) {
        eprintln!("glove-svc: o GRUB não descontou a tentativa (o save_env não grava neste disco); o Glove Init foi desligado");
        let _ = editenv(&["glove_init=off", "glove_init_tries=0"]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_estado_no_grubenv() {
        let env = "# GRUB Environment Block\nsaved_entry=0\nglove_init=on\nglove_init_tries=2\n#######";
        assert_eq!(estado_de(env), Estado { modo: "on".into(), tentativas: Some(2) });
        assert_eq!(estado_de("# GRUB\n"), Estado { modo: String::new(), tentativas: None });
    }

    #[test]
    fn os_discos() {
        assert!(disco_aceito("ext4", "/dev/nvme0n1p2").is_ok());
        assert!(disco_aceito("btrfs", "/dev/sda2").is_err());
        assert!(disco_aceito("ext4", "/dev/mapper/vg-root").is_err());
        assert!(disco_aceito("ext4", "/dev/md0").is_err());
        assert!(disco_aceito("vfat", "/dev/sda1").is_err());
    }

    /// The GRUB script is valid for the GRUB itself (grub-script-check, when there is one).
    #[test]
    fn o_trecho_do_grub_e_valido() {
        let t = trecho_grub();
        assert!(t.contains("save_env glove_init glove_init_tries"));
        // The attempt is taken before the variable is set (and so before the kernel starts).
        assert!(t.find("save_env").unwrap() < t.find("init=/usr/lib/glove/glove-init").unwrap());
        let f = std::env::temp_dir().join(format!("glove-init-grub-{}.cfg", std::process::id()));
        std::fs::write(&f, &t).unwrap();
        if let Ok(o) = std::process::Command::new("grub-script-check").arg(&f).output() {
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        }
        let _ = std::fs::remove_file(&f);
        // The grub.d script is valid shell and prints the same code.
        let m = std::env::temp_dir().join(format!("glove-init-menu-{}.sh", std::process::id()));
        std::fs::write(&m, menu_texto()).unwrap();
        let out = std::process::Command::new("sh").arg(&m).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), t.trim());
        let _ = std::fs::remove_file(&m);
    }

    /// The line of the default file keeps the variable for the GRUB (not expanded by the shell).
    #[test]
    fn a_variavel_chega_ao_grub() {
        let f = std::env::temp_dir().join(format!("glove-init-cfg-{}.sh", std::process::id()));
        std::fs::write(&f, format!("GRUB_CMDLINE_LINUX_DEFAULT=\"quiet splash\"\n{CFG_TEXTO}echo \"$GRUB_CMDLINE_LINUX_DEFAULT\"\n")).unwrap();
        let out = std::process::Command::new("sh").arg(&f).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "quiet splash $glove_init_arg");
        let _ = std::fs::remove_file(&f);
    }
}
