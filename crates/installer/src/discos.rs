#![cfg_attr(target_os = "freebsd", allow(dead_code))]
//! Os discos do computador, pelo `lsblk` (só leitura, sem precisar de root):
//! tamanho, modelo, partições e os espaços livres entre elas.

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
struct Dev {
    name: String,
    path: String,
    size: u64,
    #[serde(rename = "type")]
    kind: String,
    model: Option<String>,
    tran: Option<String>,
    rm: bool,
    ro: bool,
    fstype: Option<String>,
    parttype: Option<String>,
    #[serde(default)]
    mountpoints: Vec<Option<String>>,
    label: Option<String>,
    pttype: Option<String>,
    start: Option<u64>,
    #[serde(rename = "log-sec")]
    log_sec: Option<u64>,
    #[serde(default)]
    children: Vec<Dev>,
}

#[derive(Deserialize)]
struct Lsblk {
    blockdevices: Vec<Dev>,
}

/// GUID da partição de sistema EFI.
pub const ESP_TYPE: &str = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b";

#[derive(Clone, Debug, PartialEq)]
pub struct Particao {
    pub path: String,
    pub numero: u32,
    pub tamanho: u64,
    pub fs: String,
    pub rotulo: String,
    pub esp: bool,
    pub inicio: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Disco {
    pub path: String,
    pub nome: String,
    pub tamanho: u64,
    pub removivel: bool,
    /// "gpt", "dos" ou vazio (sem tabela).
    pub tabela: String,
    pub setor: u64,
    pub particoes: Vec<Particao>,
    /// Maior espaço livre: (setor inicial, setores).
    pub livre: Option<(u64, u64)>,
    /// É o pendrive/DVD de onde o Glove ao vivo está rodando.
    pub ao_vivo: bool,
}

impl Disco {
    pub fn livre_bytes(&self) -> u64 {
        self.livre.map(|(_, n)| n * self.setor).unwrap_or(0)
    }
    pub fn esp(&self) -> Option<&Particao> {
        self.particoes.iter().find(|p| p.esp)
    }
}

pub fn part_path(disk: &str, n: u32) -> String {
    if disk.chars().last().is_some_and(|c| c.is_ascii_digit()) {
        format!("{disk}p{n}")
    } else {
        format!("{disk}{n}")
    }
}

fn numero(disk: &str, part: &str) -> u32 {
    part.strip_prefix(disk).map(|r| r.trim_start_matches('p')).and_then(|r| r.parse().ok()).unwrap_or(0)
}

/// "500 GB", "1,2 TB" (unidades de 1000, como nos discos).
pub fn tamanho(b: u64) -> String {
    let v = b as f64;
    let s = if v >= 1e12 { format!("{:.1} TB", v / 1e12) } else if v >= 1e9 { format!("{:.0} GB", v / 1e9) } else { format!("{:.0} MB", v / 1e6) };
    s.replace('.', glove_config::virgula())
}

/// O maior espaço livre entre as partições (já em ordem): (setor inicial, setores),
/// alinhado a 1 MiB; o fim do GPT guarda 34 setores.
fn maior_livre(tamanho: u64, setor: u64, parts: &[Particao]) -> Option<(u64, u64)> {
    let total = tamanho / setor;
    let align = (1 << 20) / setor;
    let mut livre: Option<(u64, u64)> = None;
    let mut pos = align;
    let mut gap = |a: u64, b: u64| {
        let a = a.div_ceil(align) * align;
        if b > a && livre.is_none_or(|(_, n)| b - a > n) {
            livre = Some((a, b - a));
        }
    };
    for p in parts {
        gap(pos, p.inicio);
        pos = pos.max(p.inicio + p.tamanho / setor);
    }
    gap(pos, total.saturating_sub(64));
    livre
}

fn monta(d: &Dev) -> Disco {
    let setor = d.log_sec.unwrap_or(512).max(512);
    let mut parts: Vec<Particao> = d
        .children
        .iter()
        .filter(|c| c.kind == "part")
        .map(|c| Particao {
            path: c.path.clone(),
            numero: numero(&d.path, &c.path),
            tamanho: c.size,
            fs: c.fstype.clone().unwrap_or_default(),
            rotulo: c.label.clone().unwrap_or_default(),
            esp: c.parttype.as_deref().is_some_and(|t| t.eq_ignore_ascii_case(ESP_TYPE)),
            inicio: c.start.unwrap_or(0),
        })
        .collect();
    parts.sort_by_key(|p| p.inicio);
    let livre = maior_livre(d.size, setor, &parts);
    let ao_vivo = d.children.iter().chain(std::iter::once(d)).any(|c| c.mountpoints.iter().flatten().any(|m| m.starts_with("/run/live")));
    let modelo = d.model.clone().unwrap_or_default().trim().to_string();
    let via = d.tran.clone().unwrap_or_default().to_uppercase();
    let nome = match (modelo.is_empty(), via.is_empty()) {
        (false, false) => format!("{modelo} ({via})"),
        (false, true) => modelo,
        _ => d.name.clone(),
    };
    Disco { path: d.path.clone(), nome, tamanho: d.size, removivel: d.rm, tabela: d.pttype.clone().unwrap_or_default(), setor, particoes: parts, livre, ao_vivo }
}

pub fn parse(json: &str) -> Vec<Disco> {
    let Ok(l) = serde_json::from_str::<Lsblk>(json) else { return Vec::new() };
    l.blockdevices.iter().filter(|d| d.kind == "disk" && !d.ro && d.size >= 8_000_000_000).map(monta).collect()
}

/// What GEOM knows of the disks (FreeBSD): `sysctl kern.geom.conftxt` (the tree of disks,
/// partitions and labels, by depth) and the model of each disk from `geom disk list`.
/// The live medium is the disk under the label iso9660/GLOVE_OS.
#[cfg_attr(not(target_os = "freebsd"), allow(dead_code))]
pub fn parse_geom(conftxt: &str, models: &std::collections::HashMap<String, String>) -> Vec<Disco> {
    struct Raw {
        name: String,
        size: u64,
        setor: u64,
        tabela: String,
        parts: Vec<Particao>,
        ao_vivo: bool,
    }
    let mut disks: Vec<Raw> = Vec::new();
    // The partition the last LABEL lines belong to (by depth).
    let mut part_depth: Option<usize> = None;
    for l in conftxt.lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        if f.len() < 4 {
            continue;
        }
        let depth: usize = f[0].parse().unwrap_or(0);
        let key = |k: &str| f.iter().position(|x| *x == k).and_then(|i| f.get(i + 1)).copied();
        match f[1] {
            "DISK" if depth == 0 => {
                disks.push(Raw { name: f[2].to_string(), size: f[3].parse().unwrap_or(0), setor: f.get(4).and_then(|s| s.parse().ok()).unwrap_or(512).max(512), tabela: String::new(), parts: Vec::new(), ao_vivo: false });
                part_depth = None;
            }
            _ if depth == 0 => {
                // Memory disks and the rest: not a place to install.
                disks.push(Raw { name: String::new(), size: 0, setor: 512, tabela: String::new(), parts: Vec::new(), ao_vivo: false });
                part_depth = None;
            }
            "PART" => {
                let Some(d) = disks.last_mut() else { continue };
                let setor = d.setor;
                let ty = key("ty").unwrap_or("");
                d.tabela = match key("xs") {
                    Some("GPT") => "gpt".into(),
                    Some("MBR") => "dos".into(),
                    Some(o) => o.to_lowercase(),
                    None => d.tabela.clone(),
                };
                let fs = match ty {
                    "efi" => "vfat",
                    "ms-basic-data" | "ntfs" => "ntfs",
                    "linux-data" => "ext4",
                    "linux-swap" | "freebsd-swap" => "swap",
                    "freebsd-zfs" => "zfs",
                    "freebsd-ufs" => "ufs",
                    "apple-apfs" => "apfs",
                    o => o,
                };
                d.parts.push(Particao {
                    path: format!("/dev/{}", f[2]),
                    numero: key("i").and_then(|i| i.parse().ok()).unwrap_or(0),
                    tamanho: f[3].parse().unwrap_or(0),
                    fs: fs.to_string(),
                    rotulo: String::new(),
                    esp: ty == "efi" || key("xt").is_some_and(|t| t.eq_ignore_ascii_case(ESP_TYPE)),
                    inicio: key("o").and_then(|o| o.parse::<u64>().ok()).unwrap_or(0) / setor,
                });
                part_depth = Some(depth);
            }
            "LABEL" => {
                let Some(d) = disks.last_mut() else { continue };
                let label = f[2];
                if label.starts_with("iso9660/GLOVE") {
                    d.ao_vivo = true;
                }
                // A name given to the partition (gpt/…, ntfs/…, msdosfs/…), not its id.
                if let (Some(pd), Some(p)) = (part_depth, d.parts.last_mut()) {
                    if depth == pd + 1 && p.rotulo.is_empty() && !label.starts_with("gptid/") && !label.starts_with("diskid/") {
                        p.rotulo = label.split_once('/').map(|(_, n)| n).unwrap_or(label).to_string();
                    }
                }
            }
            _ => {}
        }
    }
    disks
        .into_iter()
        .filter(|d| !d.name.is_empty() && d.size >= 8_000_000_000 && !d.name.starts_with("cd"))
        .map(|mut d| {
            d.parts.sort_by_key(|p| p.inicio);
            let livre = maior_livre(d.size, d.setor, &d.parts);
            let via = if d.name.starts_with("nda") || d.name.starts_with("nvd") {
                "NVMe"
            } else if d.name.starts_with("ada") {
                "SATA"
            } else if d.name.starts_with("da") {
                "USB"
            } else {
                ""
            };
            let modelo = models.get(&d.name).cloned().unwrap_or_default();
            let nome = match (modelo.is_empty(), via.is_empty()) {
                (false, false) => format!("{modelo} ({via})"),
                (false, true) => modelo,
                _ => d.name.clone(),
            };
            Disco { path: format!("/dev/{}", d.name), nome, tamanho: d.size, removivel: d.name.starts_with("da") || d.name.starts_with("mmcsd"), tabela: d.tabela, setor: d.setor, particoes: d.parts, livre, ao_vivo: d.ao_vivo }
        })
        .collect()
}

/// "Geom name: ada0 … descr: Samsung SSD" → ada0 → Samsung SSD.
#[cfg_attr(not(target_os = "freebsd"), allow(dead_code))]
pub fn geom_models(list: &str) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let mut name = String::new();
    for l in list.lines() {
        let l = l.trim();
        if let Some(n) = l.strip_prefix("Geom name:") {
            name = n.trim().to_string();
        } else if let Some(d) = l.strip_prefix("descr:") {
            if !name.is_empty() {
                out.insert(name.clone(), d.trim().to_string());
            }
        }
    }
    out
}

/// Os discos onde dá para instalar (sem o pendrive do Glove ao vivo).
#[cfg(target_os = "freebsd")]
pub fn listar() -> Vec<Disco> {
    let run = |c: &str, a: &[&str]| std::process::Command::new(c).args(a).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    parse_geom(&run("sysctl", &["-n", "kern.geom.conftxt"]), &geom_models(&run("geom", &["disk", "list"])))
}

/// Os discos onde dá para instalar (sem o pendrive do Glove ao vivo).
#[cfg(not(target_os = "freebsd"))]
pub fn listar() -> Vec<Disco> {
    let out = std::process::Command::new("lsblk").args(["-J", "-b", "-o", "NAME,PATH,SIZE,TYPE,MODEL,TRAN,RM,RO,FSTYPE,PARTTYPE,MOUNTPOINTS,LABEL,PTTYPE,START,LOG-SEC"]).output();
    let json = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    parse(&json)
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = r#"{"blockdevices":[
      {"name":"sda","path":"/dev/sda","size":500107862016,"type":"disk","model":"Disco Teste","tran":"sata","rm":false,"ro":false,"fstype":null,"parttype":null,"mountpoints":[null],"label":null,"pttype":"gpt","start":null,"log-sec":512,
       "children":[
         {"name":"sda1","path":"/dev/sda1","size":536870912,"type":"part","model":null,"tran":null,"rm":false,"ro":false,"fstype":"vfat","parttype":"c12a7328-f81f-11d2-ba4b-00a0c93ec93b","mountpoints":[null],"label":null,"pttype":"gpt","start":2048,"log-sec":512},
         {"name":"sda2","path":"/dev/sda2","size":200000000000,"type":"part","model":null,"tran":null,"rm":false,"ro":false,"fstype":"ntfs","parttype":"ebd0a0a2-b9e5-4433-87c0-68b6b72699c7","mountpoints":[null],"label":"Windows","pttype":"gpt","start":1050624,"log-sec":512}
       ]},
      {"name":"sdb","path":"/dev/sdb","size":16000000000,"type":"disk","model":"Pendrive","tran":"usb","rm":true,"ro":false,"fstype":"iso9660","parttype":null,"mountpoints":["/run/live/medium"],"label":"Glove","pttype":"dos","start":null,"log-sec":512},
      {"name":"loop0","path":"/dev/loop0","size":4096,"type":"loop","model":null,"tran":null,"rm":false,"ro":true,"fstype":"squashfs","parttype":null,"mountpoints":["/x"],"label":null,"pttype":null,"start":null,"log-sec":512}
    ]}"#;

    #[test]
    fn discos() {
        let d = parse(JSON);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].nome, "Disco Teste (SATA)");
        assert!(d[0].esp().is_some());
        assert_eq!(d[0].particoes[1].rotulo, "Windows");
        // Depois do Windows sobram uns 299 GB livres.
        let l = d[0].livre_bytes();
        assert!(l > 290_000_000_000 && l < 300_000_000_000, "{l}");
        assert!(d[1].ao_vivo);
        assert_eq!(part_path("/dev/nvme0n1", 2), "/dev/nvme0n1p2");
        assert_eq!(part_path("/dev/sda", 2), "/dev/sda2");
    }

    const CONFTXT: &str = "0 DISK nda0 512110190592 512 hd 0 sc 0
1 PART nda0p2 214748364800 512 i 2 o 105906176 ty ms-basic-data xs GPT xt ebd0a0a2-b9e5-4433-87c0-68b6b72699c7
2 LABEL ntfs/Windows 214748364800 512 i 0 o 0
1 PART nda0p1 104857600 512 i 1 o 1048576 ty efi xs GPT xt c12a7328-f81f-11d2-ba4b-00a0c93ec93b
2 LABEL gpt/EFI%20system%20partition 104857600 512 i 0 o 0
0 DISK da0 16008609792 512 hd 255 sc 63
1 LABEL iso9660/GLOVE_OS 998500352 2048 i 0 o 0
1 PART da0p2 4194304 512 i 2 o 32768 ty efi xs GPT xt c12a7328-f81f-11d2-ba4b-00a0c93ec93b
0 DISK cd0 998500352 2048 hd 0 sc 0
0 MD md0 2147483648 512 i 0 o 0
";

    #[test]
    fn discos_pelo_geom() {
        let models = geom_models("Geom name: nda0\nProviders:\n   Mediasize: 512110190592\n   descr: Samsung SSD 970\nGeom name: da0\n   descr: SanDisk Ultra\n");
        let d = parse_geom(CONFTXT, &models);
        assert_eq!(d.len(), 2);
        let n = &d[0];
        assert_eq!(n.path, "/dev/nda0");
        assert_eq!(n.nome, "Samsung SSD 970 (NVMe)");
        assert_eq!(n.tabela, "gpt");
        assert_eq!(n.particoes[0].path, "/dev/nda0p1");
        assert!(n.esp().is_some_and(|p| p.numero == 1));
        assert_eq!(n.particoes[1].rotulo, "Windows");
        assert_eq!(n.particoes[1].fs, "ntfs");
        // After Windows, about 297 GB are free.
        let l = n.livre_bytes();
        assert!(l > 290_000_000_000 && l < 300_000_000_000, "{l}");
        assert!(!n.ao_vivo);
        assert!(d[1].ao_vivo && d[1].removivel);
    }
}
