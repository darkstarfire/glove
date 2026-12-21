//! Os sistemas de arquivos que o Discos cria, com os limites e as opções do GParted
//! (src/fat16.cc, btrfs.cc, xfs.cc, nilfs2.cc, ntfs.cc e Utils.cc
//! `get_filesystem_label_maxlength`): tamanho mínimo e máximo, tamanho do nome, o tipo
//! de partição que combina e o programa (e o pacote do Debian) que o cria.

use glove_config::tr;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const MIB: u64 = 1024 * 1024;
const TIB: u64 = 1024 * 1024 * MIB;

/// Tipo de partição: GPT (GUID) e MBR (byte).
pub const LINUX_DATA: (&str, &str) = ("0fc63daf-8483-4772-8e79-3d69d8477de4", "0x83");
pub const MS_DATA: (&str, &str) = ("ebd0a0a2-b9e5-4433-87c0-68b6b72699c7", "0x07");
pub const LINUX_SWAP: (&str, &str) = ("0657fd6d-a4ab-43c4-84e5-0933c84b4f4f", "0x82");

pub struct Fmt {
    /// A chave do Discos ("fat16"), diferente do tipo do udisks quando o mesmo programa
    /// cria dois formatos.
    pub key: &'static str,
    /// O tipo no `Block.Format` do udisks ("vfat").
    pub kind: &'static str,
    /// O que vai em `mkfs-args`.
    pub args: &'static [&'static str],
    pub min: u64,
    pub max: u64,
    /// Caracteres no nome do volume (0 = sem nome).
    pub label_max: usize,
    pub ptype: (&'static str, &'static str),
    /// O programa que o udisks usa e o pacote do Debian que o traz.
    pub tool: &'static str,
    pub package: &'static str,
}

#[allow(clippy::too_many_arguments)]
const fn f(key: &'static str, kind: &'static str, args: &'static [&'static str], min: u64, max: u64, label_max: usize, ptype: (&'static str, &'static str), tool: &'static str, package: &'static str) -> Fmt {
    Fmt { key, kind, args, min, max, label_max, ptype, tool, package }
}

/// Na ordem da lista: os mais usados primeiro.
#[cfg(not(target_os = "freebsd"))]
pub static ALL: [Fmt; 14] = [
    f("ext4", "ext4", &[], 0, u64::MAX, 16, LINUX_DATA, "mkfs.ext4", "e2fsprogs"),
    f("fat32", "vfat", &["-F", "32"], 33 * MIB, 2 * TIB, 11, ("ebd0a0a2-b9e5-4433-87c0-68b6b72699c7", "0x0c"), "mkfs.vfat", "dosfstools"),
    f("exfat", "exfat", &[], 0, u64::MAX, 11, MS_DATA, "mkfs.exfat", "exfatprogs"),
    f("ntfs", "ntfs", &[], 2 * MIB, u64::MAX, 128, MS_DATA, "mkntfs", "ntfs-3g"),
    f("btrfs", "btrfs", &[], 256 * MIB, u64::MAX, 255, LINUX_DATA, "mkfs.btrfs", "btrfs-progs"),
    f("xfs", "xfs", &[], 300 * MIB, u64::MAX, 12, LINUX_DATA, "mkfs.xfs", "xfsprogs"),
    f("ext3", "ext3", &[], 0, 16 * TIB - MIB, 16, LINUX_DATA, "mkfs.ext3", "e2fsprogs"),
    f("ext2", "ext2", &[], 0, 16 * TIB - MIB, 16, LINUX_DATA, "mkfs.ext2", "e2fsprogs"),
    f("f2fs", "f2fs", &[], 0, u64::MAX, 127, LINUX_DATA, "mkfs.f2fs", "f2fs-tools"),
    f("nilfs2", "nilfs2", &[], 128 * MIB + 4096, u64::MAX, 80, LINUX_DATA, "mkfs.nilfs2", "nilfs-tools"),
    f("fat16", "vfat", &["-F", "16"], 16 * MIB, 4095 * MIB, 11, ("ebd0a0a2-b9e5-4433-87c0-68b6b72699c7", "0x0e"), "mkfs.vfat", "dosfstools"),
    f("udf", "udf", &[], 0, u64::MAX, 126, MS_DATA, "mkudffs", "udftools"),
    f("swap", "swap", &[], 0, u64::MAX, 15, LINUX_SWAP, "mkswap", "util-linux"),
    f("empty", "empty", &[], 0, u64::MAX, 0, LINUX_DATA, "", ""),
];

/// No Glove OS BSD: o UFS do FreeBSD primeiro, e os que o geom sabe criar.
#[cfg(target_os = "freebsd")]
pub static ALL: [Fmt; 5] = [
    f("ufs", "ufs", &[], 0, u64::MAX, 32, ("516e7cb6-6ecf-11d6-8ff8-00022d09712b", "0xa5"), "newfs", ""),
    f("fat32", "vfat", &[], 33 * MIB, 2 * TIB, 11, ("ebd0a0a2-b9e5-4433-87c0-68b6b72699c7", "0x0c"), "newfs_msdos", ""),
    f("exfat", "exfat", &[], 0, u64::MAX, 11, MS_DATA, "mkexfatfs", "exfat-utils"),
    f("ntfs", "ntfs", &[], 2 * MIB, u64::MAX, 128, MS_DATA, "mkntfs", "fusefs-ntfs"),
    f("ext4", "ext4", &[], 0, u64::MAX, 16, LINUX_DATA, "mke2fs", "e2fsprogs"),
];

/// O que vai para o mkfs neste tamanho. O `mkfs.fat` sozinho faz FAT16 abaixo de
/// 512 MiB e FAT32 dali para cima; o `-F` só vai quando a escolha é a outra, porque o
/// udisks pede a senha de administrador para qualquer `mkfs-args` (até num pendrive,
/// que se formata sem senha).
pub fn mkfs_args(key: &str, size: u64) -> &'static [&'static str] {
    let Some(f) = get(key) else { return &[] };
    match key {
        "fat32" if size >= FAT_AUTO_32 => &[],
        "fat16" if size < FAT_AUTO_32 => &[],
        _ => f.args,
    }
}

/// Daqui para cima o `mkfs.fat` faz FAT32 sem que se peça (dosfstools 4.2).
pub const FAT_AUTO_32: u64 = 512 * MIB;

pub fn get(key: &str) -> Option<&'static Fmt> {
    ALL.iter().find(|f| f.key == key)
}

/// O formato de um volume que já existe (pelo tipo e versão do udisks/blkid).
pub fn of_volume(fstype: &str, version: &str) -> Option<usize> {
    let key = match (fstype, version) {
        ("vfat", v) if v.eq_ignore_ascii_case("FAT16") || v.eq_ignore_ascii_case("FAT12") => "fat16",
        ("vfat", _) => "fat32",
        (t, _) => t,
    };
    ALL.iter().position(|f| f.key == key)
}

/// O nome na lista, com para que serve.
pub fn desc(key: &str) -> String {
    match key {
        "ext4" if cfg!(target_os = "freebsd") => tr!("Ext4 — Linux").into(),
        "ext4" => tr!("Ext4 — Linux (recomendado para o Glove OS)").into(),
        "ufs" => tr!("UFS — FreeBSD (recomendado para o Glove OS BSD)").into(),
        "fat32" => tr!("FAT32 — todos os sistemas (arquivos até 4 GB)").into(),
        "exfat" => tr!("exFAT — pendrives e cartões (Windows, Mac, Linux)").into(),
        "ntfs" => tr!("NTFS — Windows").into(),
        "btrfs" => tr!("Btrfs — Linux (instantâneos)").into(),
        "xfs" => tr!("XFS — Linux (arquivos grandes, servidores)").into(),
        "ext3" => tr!("Ext3 — Linux (sistemas antigos)").into(),
        "ext2" => tr!("Ext2 — Linux, sem diário (pendrives, /boot)").into(),
        "f2fs" => tr!("F2FS — Linux (memória flash, cartões)").into(),
        "nilfs2" => tr!("NILFS2 — Linux (guarda versões contínuas)").into(),
        "fat16" => tr!("FAT16 — aparelhos antigos (até 4 GB)").into(),
        "udf" => tr!("UDF — DVD, Blu-ray e discos para todos os sistemas").into(),
        "swap" => tr!("Troca (swap) — memória extra do Linux").into(),
        "empty" => tr!("Sem formato — a partição vazia").into(),
        o => o.to_string(),
    }
}

/// Os formatos que o udisks pode criar neste computador (sem o programa, o nome dele).
static AVAILABLE: OnceLock<Mutex<HashMap<&'static str, Result<(), String>>>> = OnceLock::new();

fn available_map() -> &'static Mutex<HashMap<&'static str, Result<(), String>>> {
    AVAILABLE.get_or_init(Default::default)
}

/// Pergunta ao udisks, numa thread, quais formatos ele cria (`Manager.CanFormat`).
pub fn probe() {
    if cfg!(target_os = "freebsd") {
        return;
    }
    std::thread::spawn(|| {
        for f in ALL.iter().filter(|f| f.kind != "empty") {
            let r = crate::udisks::can_format(f.kind);
            if let Ok(mut m) = available_map().lock() {
                m.insert(f.key, r);
            }
        }
    });
}

/// O que falta para criar o formato: `None` = pode criar (ou ainda não se sabe).
pub fn missing(key: &str) -> Option<String> {
    let f = get(key)?;
    let m = available_map().lock().ok()?;
    match m.get(key)? {
        Ok(()) => None,
        Err(tool) => {
            let tool = if tool.is_empty() { f.tool } else { tool.as_str() };
            Some(if f.package.is_empty() { tr!("Falta o programa {}.", tool) } else { tr!("Falta instalar o pacote {} (o programa {}).", f.package, tool) })
        }
    }
}

/// Para mostrar tamanhos dos limites: em MiB abaixo de 1 GiB.
fn size_text(n: u64) -> String {
    if n >= TIB {
        format!("{} TiB", n / TIB)
    } else if n >= 1024 * MIB && n.is_multiple_of(1024 * MIB) {
        format!("{} GiB", n / (1024 * MIB))
    } else {
        format!("{} MiB", n / MIB)
    }
}

/// O tamanho não cabe no formato: o porquê.
pub fn size_problem(key: &str, size: u64) -> Option<String> {
    let f = get(key)?;
    if size < f.min {
        return Some(tr!("{} precisa de pelo menos {}.", short(key), size_text(f.min)));
    }
    if size > f.max {
        return Some(tr!("{} vai até {}: escolha outro formato ou uma partição menor.", short(key), size_text(f.max)));
    }
    None
}

/// O nome curto ("FAT16").
pub fn short(key: &str) -> String {
    match key {
        "ext4" | "ext3" | "ext2" => format!("Ext{}", &key[3..]),
        "fat32" => "FAT32".into(),
        "fat16" => "FAT16".into(),
        "exfat" => "exFAT".into(),
        "ntfs" => "NTFS".into(),
        "btrfs" => "Btrfs".into(),
        "xfs" => "XFS".into(),
        "f2fs" => "F2FS".into(),
        "nilfs2" => "NILFS2".into(),
        "udf" => "UDF".into(),
        "ufs" => "UFS".into(),
        "swap" => tr!("Troca (swap)").into(),
        o => o.to_string(),
    }
}

/// O nome do volume como o formato aceita: no FAT, até 11 letras maiúsculas sem
/// acentos; nos outros, cortado no tamanho máximo.
pub fn clean_label(key: &str, name: &str) -> String {
    let Some(f) = get(key) else { return name.to_string() };
    if f.kind == "vfat" {
        return name.to_uppercase().chars().filter(|c| c.is_ascii_alphanumeric() || " _-".contains(*c)).take(11).collect();
    }
    name.chars().take(f.label_max).collect()
}

fn random_bytes<const N: usize>() -> [u8; N] {
    use std::io::Read;
    let mut b = [0u8; N];
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_err() {
        // Sem /dev/urandom (não acontece no Linux): o relógio e o processo.
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0) ^ ((std::process::id() as u128) << 64);
        for (i, x) in b.iter_mut().enumerate() {
            *x = (t >> ((i % 16) * 8)) as u8 ^ (i as u8).wrapping_mul(151);
        }
    }
    b
}

/// Um UUID novo no formato que o libblockdev aceita para o sistema de arquivos
/// (`None`: não dá para trocar).
pub fn new_uuid(fstype: &str) -> Option<String> {
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    match fstype {
        "ext2" | "ext3" | "ext4" | "xfs" | "btrfs" | "swap" | "nilfs2" => {
            let mut b: [u8; 16] = random_bytes();
            b[6] = (b[6] & 0x0f) | 0x40;
            b[8] = (b[8] & 0x3f) | 0x80;
            let h = hex(&b);
            Some(format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32]))
        }
        "vfat" | "exfat" => Some(hex(&random_bytes::<4>()).to_uppercase()),
        "ntfs" => Some(hex(&random_bytes::<8>()).to_uppercase()),
        "udf" => Some(hex(&random_bytes::<8>())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_os = "freebsd"))]
    #[test]
    fn limites_do_gparted() {
        assert_eq!(size_problem("fat16", 15 * MIB).is_some(), true);
        assert_eq!(size_problem("fat16", 16 * MIB), None);
        assert_eq!(size_problem("fat16", 4095 * MIB), None);
        assert!(size_problem("fat16", 4096 * MIB).unwrap().contains("4095 MiB"));
        assert!(size_problem("fat32", 32 * MIB).is_some());
        assert_eq!(size_problem("fat32", 33 * MIB), None);
        assert!(size_problem("fat32", 3 * TIB).is_some());
        assert!(size_problem("btrfs", 255 * MIB).is_some());
        assert!(size_problem("xfs", 299 * MIB).is_some());
        assert_eq!(size_problem("xfs", 300 * MIB), None);
        assert!(size_problem("nilfs2", 128 * MIB).is_some());
        assert_eq!(size_problem("ext4", MIB), None);
    }

    #[cfg(not(target_os = "freebsd"))]
    #[test]
    fn opcoes_do_mkfs_e_tipos() {
        assert_eq!(get("fat16").unwrap().args, &["-F", "16"]);
        assert_eq!(get("fat32").unwrap().args, &["-F", "32"]);
        assert_eq!(get("fat16").unwrap().ptype.1, "0x0e");
        assert_eq!(get("fat32").unwrap().ptype.1, "0x0c");
        assert_eq!(get("swap").unwrap().ptype, LINUX_SWAP);
        assert_eq!(get("ntfs").unwrap().ptype, MS_DATA);
        assert_eq!(get("xfs").unwrap().ptype, LINUX_DATA);
        assert_eq!(of_volume("vfat", "FAT16").map(|i| ALL[i].key), Some("fat16"));
        assert_eq!(of_volume("vfat", "FAT32").map(|i| ALL[i].key), Some("fat32"));
        assert_eq!(of_volume("ext4", "1.0").map(|i| ALL[i].key), Some("ext4"));
        // Todos com descrição própria.
        for f in ALL.iter() {
            assert_ne!(desc(f.key), f.key, "{}", f.key);
        }
    }

    #[cfg(not(target_os = "freebsd"))]
    #[test]
    fn fat_sem_opcoes_quando_o_mkfs_ja_escolhe() {
        assert!(mkfs_args("fat32", 600 * MIB).is_empty());
        assert_eq!(mkfs_args("fat32", 100 * MIB), &["-F", "32"]);
        assert!(mkfs_args("fat16", 100 * MIB).is_empty());
        assert_eq!(mkfs_args("fat16", 2048 * MIB), &["-F", "16"]);
        assert!(mkfs_args("ext4", 100 * MIB).is_empty());
    }

    #[cfg(not(target_os = "freebsd"))]
    #[test]
    fn nomes_dos_volumes() {
        assert_eq!(clean_label("fat32", "Meu pendrive ção 2024"), "MEU PENDRIV");
        assert_eq!(clean_label("ext4", "abcdefghijklmnopqrstu"), "abcdefghijklmnop");
        assert_eq!(clean_label("xfs", "abcdefghijklmnop"), "abcdefghijkl");
        assert_eq!(clean_label("swap", "abcdefghijklmnopqrst").chars().count(), 15);
        assert_eq!(clean_label("ntfs", "Documentos é"), "Documentos é");
        assert_eq!(clean_label("empty", "x"), "");
    }

    #[test]
    fn uuids_nas_regras_do_libblockdev() {
        let u = new_uuid("ext4").unwrap();
        let parts: Vec<&str> = u.split('-').collect();
        assert_eq!(parts.iter().map(|p| p.len()).collect::<Vec<_>>(), vec![8, 4, 4, 4, 12]);
        assert_eq!(&parts[2][0..1], "4");
        assert!("89ab".contains(&parts[3][0..1]));
        assert_ne!(new_uuid("ext4"), new_uuid("ext4"));
        let v = new_uuid("vfat").unwrap();
        assert!(v.len() == 8 && u32::from_str_radix(&v, 16).is_ok());
        let n = new_uuid("ntfs").unwrap();
        assert!(n.len() == 16 && u64::from_str_radix(&n, 16).is_ok());
        let d = new_uuid("udf").unwrap();
        assert!(d.len() == 16 && d.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)));
        assert_eq!(new_uuid("f2fs"), None);
    }
}
