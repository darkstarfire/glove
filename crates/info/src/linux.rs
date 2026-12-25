//! The sections of System Information on Linux: what /proc, /sys and a few of the system's
//! commands tell. Every section is a list of (label, value); a row with an empty label is
//! the title of a block (a card, a disk, a network interface). The parsing is apart from
//! the reading, so the tests run on sample data.

use glove_config::tr;
use std::process::Command;

/// The sections, in the order of the list on the left.
pub const SECTIONS: [&str; 14] = ["Hardware", "Memória", "Gráficos", "Monitores", "Armazenamento", "Rede", "Bluetooth", "USB", "Áudio", "Entrada", "Sensores", "Energia", "Jogos", "Software"];

type Rows = Vec<(String, String)>;

fn read(p: &str) -> String {
    std::fs::read_to_string(p).map(|s| s.trim().to_string()).unwrap_or_default()
}

/// A command's output (in C, so the words are the ones parsed here); empty when it is not there.
fn cmd(c: &str, args: &[&str]) -> String {
    Command::new(c).args(args).env("LC_ALL", "C").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// The output of a command only when it worked: nvidia-smi writes its errors ("Failed to
/// initialize NVML: Driver/library version mismatch", between an update of the driver and the
/// restart) where its answer goes.
fn cmd_ok(c: &str, args: &[&str]) -> String {
    Command::new(c).args(args).env("LC_ALL", "C").output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

fn kv(k: &str, v: impl Into<String>) -> (String, String) {
    let v = v.into();
    (k.to_string(), if v.trim().is_empty() { "—".into() } else { v })
}

fn title(t: impl Into<String>) -> (String, String) {
    (String::new(), t.into())
}

/// "1,5" in Portuguese, "1.5" in English.
fn dec(v: f64, places: usize) -> String {
    format!("{v:.places$}").replace('.', glove_config::virgula())
}

fn gb_from_kb(kb: u64) -> String {
    format!("{} GB", dec(kb as f64 / 1024.0 / 1024.0, 1))
}

/// Bytes as the box says (powers of 1000): "500 GB", "1,0 TB", "512 MB".
fn size_text(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1e12 {
        format!("{} TB", dec(b / 1e12, 1))
    } else if b >= 1e9 {
        format!("{} GB", dec(b / 1e9, 0))
    } else {
        format!("{} MB", dec(b / 1e6, 0))
    }
}

fn yes_no(b: bool) -> String {
    if b { tr!("sim").into() } else { tr!("não").into() }
}

pub fn section(i: usize) -> Rows {
    match SECTIONS.get(i).copied().unwrap_or("") {
        "Hardware" => hardware(),
        "Memória" => memory(),
        "Gráficos" => graphics(),
        "Monitores" => monitors(),
        "Armazenamento" => storage(),
        "Rede" => network(),
        "Bluetooth" => bluetooth(),
        "USB" => usb(),
        "Áudio" => audio(),
        "Entrada" => input(),
        "Sensores" => sensors(),
        "Energia" => power(),
        "Jogos" => games(),
        _ => software(),
    }
}

// --- Hardware ---------------------------------------------------------------------------

fn hardware() -> Rows {
    let cpu = read("/proc/cpuinfo");
    let field = |k: &str| cpu.lines().find_map(|l| l.strip_prefix(k)).map(|v| v.trim_start_matches([' ', '\t', ':']).to_string()).unwrap_or_default();
    let threads = cpu.lines().filter(|l| l.starts_with("processor")).count();
    let ghz = |khz: &str| khz.parse::<f64>().ok().map(|k| format!("{} GHz", dec(k / 1e6, 2))).unwrap_or_default();
    // Now: the average of the cores (the speed changes all the time).
    let now: Vec<f64> = (0..threads).filter_map(|c| read(&format!("/sys/devices/system/cpu/cpu{c}/cpufreq/scaling_cur_freq")).parse().ok()).collect();
    let now = if now.is_empty() { String::new() } else { ghz(&(now.iter().sum::<f64>() / now.len() as f64).to_string()) };
    let lscpu = cmd("lscpu", &[]);
    let lsc = |k: &str| lscpu.lines().find_map(|l| l.strip_prefix(k)).map(|v| v.trim_start_matches(':').trim().to_string()).unwrap_or_default();
    // The placeholders makers leave in the firmware are not names.
    let dmi = |f: &str| {
        let v = read(&format!("/sys/class/dmi/id/{f}"));
        let junk = ["default string", "to be filled by o.e.m.", "system product name", "system manufacturer", "not applicable", "none", "o.e.m.", "0123456789"];
        if junk.contains(&v.to_lowercase().as_str()) { String::new() } else { v }
    };
    let joined = |a: &str, b: &str| format!("{} {}", dmi(a), dmi(b)).trim().to_string();
    let caches = [("L2", lsc("L2 cache")), ("L3", lsc("L3 cache"))].iter().filter(|(_, v)| !v.is_empty()).map(|(n, v)| format!("{n} {}", cache_text(v))).collect::<Vec<_>>().join(" · ");
    let uefi = std::path::Path::new("/sys/firmware/efi").exists();
    let secure = secure_boot();
    vec![
        kv(tr!("Modelo"), joined("sys_vendor", "product_name")),
        kv(tr!("Placa-mãe"), format!("{} {}", joined("board_vendor", "board_name"), dmi("board_version")).trim().to_string()),
        kv(tr!("Processador"), field("model name")),
        kv(tr!("Arquitetura"), std::env::consts::ARCH),
        kv(tr!("Núcleos"), field("cpu cores")),
        kv(tr!("Processadores lógicos"), threads.to_string()),
        kv(tr!("Velocidade máxima"), ghz(&read("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq"))),
        kv(tr!("Velocidade agora"), now),
        kv("Cache", caches),
        kv(tr!("Virtualização"), lsc("Virtualization")),
        kv("Firmware", format!("{} {}", joined("bios_vendor", "bios_version"), dmi("bios_date")).trim().to_string()),
        kv(tr!("Inicialização"), if uefi { "UEFI" } else { tr!("BIOS legado") }),
        kv("Secure Boot", secure.map(|on| if on { tr!("ligado") } else { tr!("desligado") }).unwrap_or("")),
        kv(tr!("Número de série"), dmi("product_serial")),
    ]
}

/// "35 MiB (1 instance)" → "35 MB".
fn cache_text(v: &str) -> String {
    v.split(" (").next().unwrap_or(v).replace("MiB", "MB").replace("KiB", "KB").replace('.', glove_config::virgula())
}

/// The SecureBoot variable of the firmware: 4 bytes of attributes, then 1 = on.
fn secure_boot() -> Option<bool> {
    let dir = std::fs::read_dir("/sys/firmware/efi/efivars").ok()?;
    let f = dir.flatten().find(|e| e.file_name().to_string_lossy().starts_with("SecureBoot-"))?;
    std::fs::read(f.path()).ok()?.get(4).map(|b| *b == 1)
}

// --- Memória ----------------------------------------------------------------------------

fn memory() -> Rows {
    let m = read("/proc/meminfo");
    let get = |k: &str| m.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let total = get("MemTotal:");
    let avail = get("MemAvailable:");
    vec![
        kv("Total", gb_from_kb(total)),
        kv(tr!("Em uso"), gb_from_kb(total.saturating_sub(avail))),
        kv(tr!("Disponível"), gb_from_kb(avail)),
        kv(tr!("Em cache"), gb_from_kb(get("Cached:"))),
        kv("Swap", tr!("{} ({} livres)", gb_from_kb(get("SwapTotal:")), gb_from_kb(get("SwapFree:")))),
    ]
}

// --- Gráficos ---------------------------------------------------------------------------

/// "8.0 GT/s PCIe" and "16" → "PCIe 3.0 ×16".
pub fn pcie_text(speed: &str, width: &str) -> String {
    let gts: f64 = speed.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let version = match gts {
        g if g >= 60.0 => "6.0",
        g if g >= 30.0 => "5.0",
        g if g >= 15.0 => "4.0",
        g if g >= 7.0 => "3.0",
        g if g >= 4.0 => "2.0",
        g if g > 0.0 => "1.0",
        _ => return String::new(),
    };
    if width.trim().is_empty() { format!("PCIe {version}") } else { format!("PCIe {version} ×{}", width.trim()) }
}

/// The cards in `vulkaninfo --summary`: (device name, API version, driver info).
pub fn vulkan_devices(text: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let mut cur: (String, String, String) = Default::default();
    for l in text.lines() {
        let Some((k, v)) = l.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim().to_string());
        match k {
            "apiVersion" => {
                if !cur.0.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                cur.1 = v;
            }
            "deviceName" => cur.0 = v,
            "driverInfo" => cur.2 = v,
            _ => {}
        }
    }
    if !cur.0.is_empty() {
        out.push(cur);
    }
    out
}

fn graphics() -> Rows {
    let mut v = Vec::new();
    // Without a display: vulkaninfo then skips the window test (which can fail and print nothing).
    let vk_out = Command::new("vulkaninfo").arg("--summary").env("LC_ALL", "C").env_remove("WAYLAND_DISPLAY").env_remove("DISPLAY").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let vulkan = vulkan_devices(&vk_out);
    let mut cards: Vec<String> = std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("card") && !n.contains('-')).collect();
    cards.sort();
    let outputs = glove_config::OutputsInfo::load();
    for card in cards {
        let dev = format!("/sys/class/drm/{card}/device");
        let slot = std::fs::read_link(&dev).ok().and_then(|p| p.file_name().map(|f| f.to_string_lossy().into_owned())).unwrap_or_default();
        let module = std::fs::read_link(format!("{dev}/driver")).ok().and_then(|p| p.file_name().map(|f| f.to_string_lossy().into_owned())).unwrap_or_default();
        let nvidia = module == "nvidia";
        let smi = if nvidia { cmd_ok("nvidia-smi", &["--query-gpu=name,memory.total,temperature.gpu,power.draw,fan.speed,vbios_version", "--format=csv,noheader,nounits"]) } else { String::new() };
        let smi: Vec<String> = smi.lines().next().unwrap_or("").split(',').map(|s| s.trim().to_string()).collect();
        let smi = |i: usize| smi.get(i).filter(|s| !s.is_empty() && !s.contains("N/A") && !s.contains("Not Supported")).cloned().unwrap_or_default();
        let lspci = cmd("lspci", &["-s", &slot]);
        let pci_name = lspci.lines().next().and_then(|l| l.split_once(": ")).map(|x| x.1.split(" (rev").next().unwrap_or(x.1).to_string()).unwrap_or_default();
        let name = if smi(0).is_empty() { pci_name.clone() } else { smi(0) };
        v.push(title(if name.is_empty() { card.clone() } else { name.clone() }));
        if !pci_name.is_empty() && pci_name != name {
            v.push(kv(tr!("Placa"), pci_name));
        }
        // The version: the NVIDIA module's own, or Mesa (the card's line in vulkaninfo).
        let vk = vulkan.iter().find(|d| !name.is_empty() && (d.0.contains(&name) || name.contains(&d.0)) || (nvidia && d.2.chars().next().is_some_and(|c| c.is_ascii_digit())));
        let version = if nvidia { read("/sys/module/nvidia/version") } else { vk.map(|d| d.2.split(" (").next().unwrap_or(&d.2).to_string()).unwrap_or_default() };
        v.push(kv("Driver", format!("{module} {version}").trim().to_string()));
        if nvidia {
            let pkg = ["nvidia-driver", "nvidia-open", "cuda-drivers"].iter().find_map(|p| {
                let ver = cmd("dpkg-query", &["-W", "-f", "${Version}", p]);
                (!ver.trim().is_empty()).then(|| format!("{p} {}", ver.trim()))
            });
            v.push(kv(tr!("Pacote do driver"), pkg.unwrap_or_default()));
            // Where it comes from, and a newer one waiting in the update.
            let repo = std::fs::read_dir("/etc/apt/sources.list.d").into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).find_map(|n| n.strip_prefix("cuda-").and_then(|n| n.strip_suffix("-x86_64.list")).map(str::to_string));
            let origin = if std::path::Path::new(glove_welcome::extras::nvidia::PIN).exists() {
                format!("{} ({})", tr!("repositório da NVIDIA"), repo.unwrap_or_default())
            } else {
                "Debian".to_string()
            };
            v.push(kv(tr!("Origem do driver"), origin));
            let policy = cmd("apt-cache", &["policy", "nvidia-driver"]);
            let field = |k: &str| policy.lines().find_map(|l| l.trim().strip_prefix(k).map(|v| v.trim().to_string())).unwrap_or_default();
            let (inst, cand) = (field("Installed:"), field("Candidate:"));
            if !cand.is_empty() && cand != "(none)" && cand != inst {
                v.push(kv(tr!("Versão disponível"), format!("{cand} ({})", tr!("em Atualização de Software"))));
            }
            if let Some(ver) = glove_welcome::extras::nvidia::reverted() {
                v.push(kv(tr!("Aviso"), tr!("o driver {} não carregou na partida e o Glove voltou ao do Debian").replace("{}", &ver)));
            }
        }
        let vram = if nvidia {
            smi(1).parse::<f64>().map(|mib| format!("{} GB", dec(mib / 1024.0, 0))).unwrap_or_default()
        } else {
            read(&format!("{dev}/mem_info_vram_total")).parse::<u64>().map(size_text).unwrap_or_default()
        };
        v.push(kv(tr!("Memória de vídeo"), vram));
        v.push(kv("Vulkan", vk.map(|d| d.1.clone()).unwrap_or_default()));
        v.push(kv(tr!("Conexão"), pcie_text(&read(&format!("{dev}/current_link_speed")), &read(&format!("{dev}/current_link_width")))));
        // Temperature, power and fan: nvidia-smi, or the hwmon of the card (amdgpu, nouveau).
        let hw = std::fs::read_dir(format!("{dev}/hwmon")).into_iter().flatten().flatten().next().map(|e| e.path());
        let hwv = |f: &str| hw.as_ref().map(|p| read(&p.join(f).to_string_lossy())).unwrap_or_default();
        let temp = if nvidia { smi(2) } else { hwv("temp1_input").parse::<f64>().map(|m| (m / 1000.0).round().to_string()).unwrap_or_default() };
        v.push(kv(tr!("Temperatura"), if temp.is_empty() { temp } else { format!("{temp} °C") }));
        let power = if nvidia { smi(3).parse::<f64>().ok() } else { hwv("power1_average").parse::<f64>().ok().map(|u| u / 1e6) };
        v.push(kv(tr!("Consumo"), power.map(|w| format!("{} W", dec(w, 0))).unwrap_or_default()));
        if nvidia {
            v.push(kv(tr!("Ventoinha"), if smi(4).is_empty() { String::new() } else { format!("{} %", smi(4)) }));
            v.push(kv("VBIOS", smi(5)));
        }
        if let Some(o) = &outputs {
            v.push(kv(tr!("Sincronia explícita"), yes_no(o.explicit_sync)));
        }
    }
    v
}

// --- Monitores --------------------------------------------------------------------------

/// What an EDID says: the name, the maker (its PNP code, or the brand) and the year.
#[derive(Debug, Default, PartialEq)]
pub struct Edid {
    pub name: String,
    pub maker: String,
    pub year: Option<u32>,
}

pub fn parse_edid(e: &[u8]) -> Option<Edid> {
    if e.len() < 128 || e[..8] != [0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0] {
        return None;
    }
    let v = u16::from_be_bytes([e[8], e[9]]);
    let code: String = [(v >> 10) & 31, (v >> 5) & 31, v & 31].iter().map(|c| (b'A' + *c as u8 - 1) as char).collect();
    let maker = match code.as_str() {
        "GSM" => "LG",
        "SAM" | "SEC" => "Samsung",
        "DEL" => "Dell",
        "AOC" => "AOC",
        "ACR" => "Acer",
        "AUS" => "ASUS",
        "BNQ" => "BenQ",
        "HWP" | "HPN" => "HP",
        "LEN" => "Lenovo",
        "PHL" => "Philips",
        "VSC" => "ViewSonic",
        "MSI" => "MSI",
        "SNY" => "Sony",
        "SHP" => "Sharp",
        "BOE" => "BOE",
        "AUO" => "AU Optronics",
        "CMN" => "Innolux",
        "LGD" => "LG Display",
        "APP" => "Apple",
        "GBT" => "Gigabyte",
        "HKC" => "HKC",
        "IVM" => "Iiyama",
        "NEC" => "NEC",
        "EIZ" => "EIZO",
        "XMI" => "Xiaomi",
        _ => "",
    };
    let maker = if maker.is_empty() { code } else { maker.to_string() };
    let year = (e[17] > 0).then(|| 1990 + e[17] as u32);
    let mut name = String::new();
    for d in [54, 72, 90, 108] {
        let b = &e[d..d + 18];
        if b[0] == 0 && b[1] == 0 && b[3] == 0xfc {
            name = String::from_utf8_lossy(&b[5..]).split('\n').next().unwrap_or("").trim().to_string();
        }
    }
    Some(Edid { name, maker, year })
}

/// "3840x2160@60" → "3840 × 2160 a 60 Hz".
fn mode_text(m: &str) -> String {
    let (res, hz) = m.split_once('@').unwrap_or((m, ""));
    let res = res.replace('x', " × ");
    if hz.is_empty() { res } else { tr!("{} a {} Hz", res, hz) }
}

fn monitors() -> Rows {
    let mut v = Vec::new();
    let Some(info) = glove_config::OutputsInfo::load() else { return v };
    for o in info.outputs {
        let edid = std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().find(|e| e.file_name().to_string_lossy().ends_with(&format!("-{}", o.name))).and_then(|e| std::fs::read(e.path().join("edid")).ok()).and_then(|b| parse_edid(&b));
        let name = edid.as_ref().map(|e| e.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| o.description.clone());
        v.push(title(format!("{name} ({})", o.name)));
        if let Some(e) = &edid {
            v.push(kv(tr!("Fabricante"), e.maker.clone()));
            v.push(kv(tr!("Fabricado em"), e.year.map(|y| y.to_string()).unwrap_or_default()));
        }
        let inches = glove_config::screen_inches(o.size_mm);
        let size = match inches {
            Some(i) => tr!("{} polegadas ({} × {} cm)", dec(i, 1), o.size_mm.0 / 10, o.size_mm.1 / 10),
            None => String::new(),
        };
        v.push(kv(tr!("Tamanho"), size));
        if o.active {
            v.push(kv(tr!("Em uso"), mode_text(&o.current)));
        } else {
            v.push(kv(tr!("Em uso"), tr!("desligado")));
        }
        v.push(kv(tr!("Resolução nativa"), mode_text(&o.preferred)));
        if o.active {
            let (lw, lh) = (o.rect.2, o.rect.3);
            let pct = (o.scale * 100.0).round();
            v.push(kv(tr!("Escala"), if lw > 0 { tr!("{} % (parece {} × {})", pct, lw, lh) } else { format!("{pct} %") }));
        }
        v.push(kv(tr!("Taxa variável"), yes_no(o.vrr)));
        v.push(kv(tr!("Principal"), yes_no(o.primary)));
    }
    v
}

// --- Armazenamento ----------------------------------------------------------------------

pub fn storage_rows(json: &str) -> Rows {
    let mut v = Vec::new();
    let Ok(j) = serde_json::from_str::<serde_json::Value>(json) else { return v };
    for d in j["blockdevices"].as_array().into_iter().flatten() {
        let s = |x: &serde_json::Value, k: &str| x[k].as_str().unwrap_or("").trim().to_string();
        if s(d, "type") != "disk" || s(d, "name").starts_with("zram") {
            continue;
        }
        let model = s(d, "model");
        v.push(title(if model.is_empty() { s(d, "name") } else { format!("{model} ({})", s(d, "name")) }));
        v.push(kv(tr!("Capacidade"), size_text(d["size"].as_u64().unwrap_or(0))));
        let tran = s(d, "tran");
        let rota = d["rota"].as_bool().unwrap_or(false);
        let kind = match (tran.as_str(), rota, d["rm"].as_bool().unwrap_or(false)) {
            ("nvme", _, _) => tr!("SSD NVMe"),
            ("usb", _, true) => tr!("pendrive ou cartão"),
            ("usb", true, _) => tr!("HD externo"),
            ("usb", false, _) => tr!("SSD externo"),
            (_, true, _) => tr!("HD"),
            _ => tr!("SSD"),
        };
        v.push(kv(tr!("Tipo"), kind));
        v.push(kv(tr!("Conexão"), match tran.as_str() { "nvme" => "NVMe".into(), "sata" => "SATA".into(), "usb" => "USB".into(), t => t.to_uppercase() }));
        for p in d["children"].as_array().into_iter().flatten() {
            let fs = s(p, "fstype");
            let label = s(p, "label");
            let mounts: Vec<String> = p["mountpoints"].as_array().into_iter().flatten().filter_map(|m| m.as_str().map(String::from)).collect();
            let mut t = size_text(p["size"].as_u64().unwrap_or(0));
            if !fs.is_empty() {
                t = format!("{t}, {fs}");
            }
            if !label.is_empty() {
                t = format!("{t} «{label}»");
            }
            if let Some(m) = mounts.first() {
                let used = s(p, "fsuse%");
                t = if used.is_empty() { tr!("{}, em {}", t, m) } else { tr!("{}, em {} ({} usado)", t, m, used) };
            }
            v.push(kv(&s(p, "name"), t));
        }
    }
    v
}

fn storage() -> Rows {
    storage_rows(&cmd("lsblk", &["-J", "-b", "-o", "NAME,TYPE,SIZE,MODEL,TRAN,ROTA,RM,FSTYPE,LABEL,MOUNTPOINTS,FSUSE%"]))
}

// --- Rede -------------------------------------------------------------------------------

fn network() -> Rows {
    let mut v = Vec::new();
    let mut ifs: Vec<String> = std::fs::read_dir("/sys/class/net").into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n != "lo").collect();
    ifs.sort();
    // The Wi-Fi network in use: "yes:SSID:SIGNAL:FREQ" (the ':' in a name come as '\:').
    let wifi = cmd("nmcli", &["-t", "-f", "ACTIVE,SSID,SIGNAL,FREQ", "dev", "wifi", "list", "--rescan", "no"]);
    let wifi = wifi.lines().find_map(|l| l.strip_prefix("yes:")).map(|l| l.replace("\\:", "\u{1}")).map(|l| l.split(':').map(|s| s.replace('\u{1}', ":")).collect::<Vec<_>>());
    for n in ifs {
        let base = format!("/sys/class/net/{n}");
        let wireless = std::path::Path::new(&format!("{base}/wireless")).exists();
        let virt = std::fs::read_link(&base).map(|p| p.to_string_lossy().contains("/virtual/")).unwrap_or(false);
        let kind = if wireless { "Wi-Fi" } else if virt { tr!("Virtual") } else { tr!("Cabo (Ethernet)") };
        v.push(title(format!("{kind} ({n})")));
        let state = read(&format!("{base}/operstate"));
        v.push(kv("Estado", if state == "up" { tr!("conectado").to_string() } else { tr!("desconectado").to_string() }));
        let speed: i64 = read(&format!("{base}/speed")).parse().unwrap_or(-1);
        if speed > 0 {
            v.push(kv(tr!("Velocidade"), if speed >= 1000 { format!("{} Gb/s", dec(speed as f64 / 1000.0, if speed % 1000 == 0 { 0 } else { 1 })) } else { format!("{speed} Mb/s") }));
        }
        if wireless && state == "up" && let Some(w) = &wifi {
            v.push(kv(tr!("Rede Wi-Fi"), w.first().cloned().unwrap_or_default()));
            v.push(kv(tr!("Sinal"), w.get(1).map(|s| format!("{s} %")).unwrap_or_default()));
            v.push(kv(tr!("Frequência"), w.get(2).cloned().unwrap_or_default().replace(" MHz", "").parse::<f64>().map(|m| format!("{} GHz", dec(m / 1000.0, 1))).unwrap_or_default()));
        }
        let ip4 = cmd("ip", &["-4", "-o", "addr", "show", &n]).split_whitespace().skip_while(|w| *w != "inet").nth(1).unwrap_or("").to_string();
        let ip6 = cmd("ip", &["-6", "-o", "addr", "show", &n, "scope", "global"]).split_whitespace().skip_while(|w| *w != "inet6").nth(1).unwrap_or("").to_string();
        v.push(kv(tr!("Endereço IP"), ip4));
        if !ip6.is_empty() {
            v.push(kv("IPv6", ip6));
        }
        v.push(kv(tr!("Endereço MAC"), read(&format!("{base}/address"))));
        let show = cmd("nmcli", &["-t", "dev", "show", &n]);
        let get = |k: &str| show.lines().filter_map(|l| l.strip_prefix(k)).map(|s| s.trim_start_matches(':').trim().to_string()).filter(|s| !s.is_empty() && s != "--").collect::<Vec<_>>();
        if state == "up" {
            v.push(kv("Gateway", get("IP4.GATEWAY").join(", ")));
            v.push(kv("DNS", (1..4).flat_map(|i| get(&format!("IP4.DNS[{i}]"))).collect::<Vec<_>>().join(", ")));
        }
        if !virt {
            let drv = std::fs::read_link(format!("{base}/device/driver")).ok().and_then(|p| p.file_name().map(|f| f.to_string_lossy().into_owned())).unwrap_or_default();
            v.push(kv("Driver", drv));
        }
    }
    v
}

// --- Bluetooth --------------------------------------------------------------------------

fn bluetooth() -> Rows {
    let mut v = Vec::new();
    let mut hcis: Vec<String> = std::fs::read_dir("/sys/class/bluetooth").into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.contains(':')).collect();
    hcis.sort();
    // Blocked by the switch (rfkill): "soft" by the system, "hard" by a key or the BIOS.
    let blocked = std::fs::read_dir("/sys/class/rfkill").into_iter().flatten().flatten().any(|e| {
        let p = e.path();
        read(&p.join("type").to_string_lossy()) == "bluetooth" && (read(&p.join("soft").to_string_lossy()) == "1" || read(&p.join("hard").to_string_lossy()) == "1")
    });
    for h in hcis {
        v.push(title(tr!("Adaptador {}", h)));
        let prop = |p: &str| cmd("busctl", &["--system", "get-property", "org.bluez", &format!("/org/bluez/{h}"), "org.bluez.Adapter1", p]);
        let address = prop("Address");
        // Without the Bluetooth service (bluez), the adapter is there but nothing answers.
        if address.trim().is_empty() {
            v.push(kv(tr!("Serviço"), tr!("o serviço de Bluetooth (bluez) não está rodando")));
            continue;
        }
        let addr = address.split('"').nth(1).unwrap_or("").to_string();
        let powered = prop("Powered").contains("true");
        v.push(kv(tr!("Endereço"), addr));
        v.push(kv(tr!("Ligado"), if blocked { tr!("não (bloqueado)").to_string() } else { yes_no(powered) }));
        let devs = cmd("busctl", &["--system", "--json=short", "call", "org.bluez", "/", "org.freedesktop.DBus.ObjectManager", "GetManagedObjects"]);
        for (name, connected) in paired_devices(&devs, &h) {
            v.push(kv(tr!("Pareado"), if connected { tr!("{} (conectado)", name) } else { name }));
        }
    }
    v
}

/// The paired devices of adapter `hci` in the GetManagedObjects answer (busctl --json=short).
pub fn paired_devices(json: &str, hci: &str) -> Vec<(String, bool)> {
    let Ok(j) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let mut out = Vec::new();
    let prefix = format!("/org/bluez/{hci}/dev_");
    if let Some(objs) = j["data"][0].as_object() {
        for (path, ifaces) in objs {
            if !path.starts_with(&prefix) {
                continue;
            }
            let d = &ifaces["org.bluez.Device1"];
            if d["Paired"]["data"].as_bool() != Some(true) {
                continue;
            }
            let name = d["Alias"]["data"].as_str().or_else(|| d["Name"]["data"].as_str()).unwrap_or("").to_string();
            out.push((name, d["Connected"]["data"].as_bool() == Some(true)));
        }
    }
    out.sort();
    out
}

// --- USB --------------------------------------------------------------------------------

fn usb() -> Rows {
    cmd("lsusb", &[])
        .lines()
        .filter(|l| !l.contains("root hub"))
        .map(|l| kv(tr!("Aparelho"), l.splitn(7, ' ').nth(6).unwrap_or(l).to_string()))
        .collect()
}

// --- Áudio ------------------------------------------------------------------------------

/// The node.description of a `wpctl inspect` answer.
fn wp_description(text: &str) -> String {
    text.lines().find_map(|l| l.trim().trim_start_matches("* ").strip_prefix("node.description = ")).map(|v| v.trim_matches('"').to_string()).unwrap_or_default()
}

fn audio() -> Rows {
    let mut v: Rows = read("/proc/asound/cards").lines().filter(|l| l.contains('[')).map(|l| kv(tr!("Placa de som"), l.split_once(" - ").map(|x| x.1.trim().to_string()).unwrap_or_default())).collect();
    let out = wp_description(&cmd("wpctl", &["inspect", "@DEFAULT_AUDIO_SINK@"]));
    let inp = wp_description(&cmd("wpctl", &["inspect", "@DEFAULT_AUDIO_SOURCE@"]));
    if !out.is_empty() || !inp.is_empty() {
        v.push(kv(tr!("Saída"), out));
        v.push(kv(tr!("Entrada"), inp));
    }
    let s = cmd("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]);
    if let Some(vol) = s.split_whitespace().nth(1).and_then(|x| x.parse::<f64>().ok()) {
        let mut t = format!("{} %", (vol * 100.0).round());
        if s.contains("[MUTED]") {
            t = tr!("{} (sem som)", t);
        }
        v.push(kv("Volume", t));
    }
    let pw = cmd("pipewire", &["--version"]);
    let pw = pw.lines().find_map(|l| l.split("libpipewire ").nth(1)).unwrap_or("").trim().to_string();
    v.push(kv(tr!("Servidor de som"), if pw.is_empty() { String::new() } else { format!("PipeWire {pw}") }));
    v
}

// --- Entrada ----------------------------------------------------------------------------

/// The keyboards, mice and game controllers in /proc/bus/input/devices: (kind, name).
pub fn input_devices(text: &str) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&'static str, String)> = Vec::new();
    for block in text.split("\n\n") {
        let name = block.lines().find_map(|l| l.strip_prefix("N: Name=")).map(|n| n.trim_matches('"').to_string()).unwrap_or_default();
        let handlers = block.lines().find_map(|l| l.strip_prefix("H: Handlers=")).unwrap_or("");
        let ev = block.lines().find_map(|l| l.strip_prefix("B: EV=")).unwrap_or("");
        let has = |h: &str| handlers.split_whitespace().any(|x| x.starts_with(h));
        let lower = name.to_lowercase();
        // A keyboard has the "kbd" handler and repeats keys (EV bit 20): leaves out the power
        // button, the lid and the volume keys of a mouse.
        let repeats = u64::from_str_radix(ev.trim(), 16).is_ok_and(|e| e & (1 << 20) != 0);
        let kind = if has("js") {
            "Controle de jogo"
        } else if lower.contains("touchpad") {
            "Touchpad"
        } else if has("mouse") {
            "Mouse"
        } else if has("kbd") && repeats && !lower.contains("button") && !lower.contains("consumer control") && !lower.contains("system control") {
            "Teclado"
        } else {
            continue;
        };
        if !name.is_empty() && !out.iter().any(|(k, n)| *k == kind && *n == name) {
            out.push((kind, name));
        }
    }
    out
}

fn input() -> Rows {
    input_devices(&read("/proc/bus/input/devices")).into_iter().map(|(k, n)| kv(glove_config::tr(k), n)).collect()
}

// --- Sensores ---------------------------------------------------------------------------

fn sensors() -> Rows {
    let mut v = Vec::new();
    let mut mons: Vec<std::path::PathBuf> = std::fs::read_dir("/sys/class/hwmon").into_iter().flatten().flatten().map(|e| e.path()).collect();
    mons.sort();
    for m in mons {
        let r = |f: &str| read(&m.join(f).to_string_lossy());
        let chip = r("name");
        let mut rows = Vec::new();
        for i in 1..64 {
            let t = r(&format!("temp{i}_input"));
            if t.is_empty() {
                continue;
            }
            let label = r(&format!("temp{i}_label"));
            if let Ok(mc) = t.parse::<f64>() {
                rows.push(kv(&if label.is_empty() { tr!("Temperatura {}", i) } else { label }, format!("{} °C", dec(mc / 1000.0, 0))));
            }
        }
        for i in 1..16 {
            let f = r(&format!("fan{i}_input"));
            if f.is_empty() {
                continue;
            }
            let label = r(&format!("fan{i}_label"));
            rows.push(kv(&if label.is_empty() { tr!("Ventoinha {}", i) } else { label }, format!("{f} RPM")));
        }
        if !rows.is_empty() {
            v.push(title(sensor_chip_name(&chip)));
            v.extend(rows);
        }
    }
    v
}

fn sensor_chip_name(chip: &str) -> String {
    match chip {
        "coretemp" | "k10temp" | "zenpower" => tr!("Processador").into(),
        "nvme" => tr!("SSD NVMe").into(),
        "amdgpu" | "nouveau" | "i915" | "xe" => tr!("Placa de vídeo").into(),
        "acpitz" => tr!("Placa-mãe").into(),
        c if c.starts_with("iwlwifi") => "Wi-Fi".into(),
        c => c.to_string(),
    }
}

// --- Energia ----------------------------------------------------------------------------

fn power() -> Rows {
    let mut v = Vec::new();
    let mut supplies: Vec<std::path::PathBuf> = std::fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten().map(|e| e.path()).collect();
    supplies.sort();
    let mut ac = None;
    for s in supplies {
        let r = |f: &str| read(&s.join(f).to_string_lossy());
        match r("type").as_str() {
            "Battery" if r("scope") != "Device" => {
                let name = s.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                v.push(title(tr!("Bateria ({})", name)));
                v.push(kv(tr!("Carga"), if r("capacity").is_empty() { String::new() } else { format!("{} %", r("capacity")) }));
                let status = match r("status").as_str() {
                    "Charging" => tr!("carregando"),
                    "Discharging" => tr!("descarregando"),
                    "Full" => tr!("carregada"),
                    "Not charging" => tr!("na tomada, sem carregar"),
                    _ => "",
                };
                v.push(kv("Estado", status));
                // Health: what it holds now against what it held new.
                let full = r("energy_full").parse::<f64>().or_else(|_| r("charge_full").parse::<f64>());
                let design = r("energy_full_design").parse::<f64>().or_else(|_| r("charge_full_design").parse::<f64>());
                if let (Ok(f), Ok(d)) = (full, design)
                    && d > 0.0
                {
                    v.push(kv(tr!("Saúde"), tr!("{} % da capacidade original", ((f / d) * 100.0).round())));
                }
                v.push(kv(tr!("Ciclos"), r("cycle_count").trim_start_matches('0').to_string()));
                v.push(kv(tr!("Fabricante"), format!("{} {}", r("manufacturer"), r("model_name")).trim().to_string()));
            }
            "Mains" => ac = Some(r("online") == "1"),
            _ => {}
        }
    }
    if v.is_empty() {
        v.push(kv(tr!("Bateria"), tr!("nenhuma (computador de mesa)")));
    }
    if let Some(on) = ac {
        v.push(kv(tr!("Na tomada"), yes_no(on)));
    }
    v
}

// --- Software ---------------------------------------------------------------------------

/// The games played in game mode, the newest first: the summary Glove writes when each
/// one ends (`~/.local/state/glove/jogos.jsonl`).
fn games() -> Rows {
    let base = std::env::var_os("XDG_STATE_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/state")));
    let text = base.map(|b| std::fs::read_to_string(b.join("glove/jogos.jsonl")).unwrap_or_default()).unwrap_or_default();
    games_rows(&text, |t| cmd("date", &["-d", &format!("@{t}"), "+%d/%m/%Y %H:%M"]).trim().to_string())
}

fn games_rows(text: &str, when: impl Fn(u64) -> String) -> Rows {
    let comma = |v: f64, d: usize| format!("{v:.d$}").replace('.', glove_config::virgula());
    let mut rows = Rows::new();
    let games: Vec<serde_json::Value> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    if games.is_empty() {
        rows.push((tr!("Partidas").into(), tr!("nenhuma ainda: um jogo em tela cheia por mais de 20 segundos deixa aqui o resumo").into()));
        return rows;
    }
    for g in games.iter().rev().take(30) {
        let f = |k: &str| g.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
        let title = g.get("title").and_then(|v| v.as_str()).filter(|t| !t.is_empty()).or_else(|| g.get("app").and_then(|v| v.as_str())).unwrap_or("?");
        rows.push((String::new(), format!("{title} — {}", when(f("start") as u64))));
        let min = f("minutes");
        rows.push((tr!("Tempo jogado").into(), if min < 1.0 { tr!("menos de 1 min").into() } else { tr!("{} min", comma(min, 0)) }));
        rows.push((tr!("Quadros por segundo").into(), tr!("média {}, 1% low {}", comma(f("fps"), 0), comma(f("low1"), 0))));
        rows.push((tr!("Engasgos").into(), tr!("{} quadros com mais que o dobro do tempo normal", f("hitches") as u64)));
        rows.push((tr!("Direto na tela").into(), tr!("{}% dos quadros (sem o Glove compor)", comma(f("direct_pct"), 0))));
        match g.get("governor").and_then(|v| v.as_str()).unwrap_or("") {
            "" => {}
            "performance" => rows.push((tr!("Processador").into(), tr!("no máximo durante o jogo").into())),
            other => rows.push((tr!("Processador").into(), tr!("no modo normal ({}): veja o GameMode em Preferências ▸ Jogos", other))),
        }
        let budget = if f("refresh") > 0.0 { 1000.0 / f("refresh") } else { 0.0 };
        let glove = if budget > 0.0 { tr!("{} ms por quadro (de {} ms)", comma(f("glove_ms"), 2), comma(budget, 1)) } else { tr!("{} ms por quadro", comma(f("glove_ms"), 2)) };
        rows.push((tr!("Tempo do Glove").into(), glove));
    }
    rows
}

fn software() -> Rows {
    let os = read("/etc/os-release");
    let pretty = os.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map(|v| v.trim_matches('"').to_string()).unwrap_or_default();
    // The base under Glove: /etc/os-release is Glove's own, the Debian version is apart.
    let codename = os.lines().find_map(|l| l.strip_prefix("VERSION_CODENAME=")).map(|v| v.trim_matches('"').to_string()).unwrap_or_default();
    let debian = read("/etc/debian_version");
    let pretty = if debian.is_empty() { pretty } else if codename.is_empty() { format!("Debian {debian}") } else { format!("Debian {debian} ({codename})") };
    let up = read("/proc/uptime").split_whitespace().next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) as u64;
    let pkg = |p: &str| cmd("dpkg-query", &["-W", "-f", "${Version}", p]).trim().to_string();
    let mesa = pkg("libgl1-mesa-dri");
    let xwayland = pkg("xwayland");
    let count = cmd("dpkg-query", &["-W", "-f", ".\n"]).lines().count();
    let session = if std::env::var_os("WAYLAND_DISPLAY").is_some() { "Glove (Wayland)" } else { "" };
    let mut v = vec![
        kv(tr!("Sistema"), format!("Glove OS {}", env!("CARGO_PKG_VERSION"))),
        kv(tr!("Sistema base"), pretty),
        kv(tr!("Canal do Debian"), {
            let (on, _) = glove_welcome::extras::backports::state();
            if on { tr!("estável + backports").to_string() } else { tr!("estável").to_string() }
        }),
        kv("Kernel", {
            let k = cmd("uname", &["-r"]).trim().to_string();
            let test = read(&format!("{}/test", glove_welcome::extras::backports::KDIR));
            if !test.is_empty() && test == k { format!("{k} ({})", tr!("em teste: fica se a tela de entrada abrir")) } else { k }
        }),
        kv(tr!("Sessão"), session),
        kv("Xwayland", xwayland.split(':').next_back().unwrap_or("").split('-').next().unwrap_or("").to_string()),
        kv("Mesa", mesa.split('-').next().unwrap_or("").to_string()),
        kv(tr!("Pacotes instalados"), if count > 0 { count.to_string() } else { String::new() }),
        kv(tr!("Nome do computador"), read("/proc/sys/kernel/hostname")),
        kv(tr!("Usuário"), std::env::var("USER").unwrap_or_default()),
        kv(tr!("Ligado há"), tr!("{} h {} min", up / 3600, up / 60 % 60)),
    ];
    if let Some(k) = glove_welcome::extras::backports::kernel_failed() {
        v.push(kv(tr!("Aviso"), tr!("o kernel {} não abriu a tela de entrada e o Glove voltou ao anterior").replace("{}", &k)));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcie_link() {
        assert_eq!(pcie_text("8.0 GT/s PCIe", "16"), "PCIe 3.0 ×16");
        assert_eq!(pcie_text("16.0 GT/s PCIe", "4"), "PCIe 4.0 ×4");
        assert_eq!(pcie_text("", ""), "");
    }

    #[test]
    fn vulkan_cards() {
        let t = "\tapiVersion         = 1.3.277\n\tdeviceName         = NVIDIA GeForce GTX 1080\n\tdriverName         = NVIDIA\n\tdriverInfo         = 550.163.01\n\tapiVersion         = 1.4.305\n\tdeviceName         = llvmpipe (LLVM 19.1.7, 256 bits)\n\tdriverInfo         = Mesa 25.0.7-2+deb13u1 (LLVM 19.1.7)\n";
        let v = vulkan_devices(t);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0], ("NVIDIA GeForce GTX 1080".into(), "1.3.277".into(), "550.163.01".into()));
        assert_eq!(v[1].2, "Mesa 25.0.7-2+deb13u1 (LLVM 19.1.7)");
    }

    #[test]
    fn edid_name_maker_year() {
        let mut e = vec![0u8; 128];
        e[..8].copy_from_slice(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]);
        e[8] = 0x1e;
        e[9] = 0x6d; // GSM
        e[17] = 35; // 2025
        e[54 + 3] = 0xfc;
        e[59..59 + 13].copy_from_slice(b"LG HDR 4K\n   ");
        assert_eq!(parse_edid(&e), Some(Edid { name: "LG HDR 4K".into(), maker: "LG".into(), year: Some(2025) }));
        assert_eq!(parse_edid(&[0u8; 10]), None);
    }

    #[test]
    fn disks_and_partitions() {
        let j = r#"{"blockdevices":[
          {"name":"sda","type":"disk","size":500106780160,"model":"ST500DM002","tran":"sata","rota":true,"rm":false,"fstype":null,"label":null,"mountpoints":[null],"fsuse%":null,
           "children":[{"name":"sda1","type":"part","size":500104691712,"model":null,"tran":null,"rota":true,"rm":false,"fstype":"ext4","label":"Dados","mountpoints":["/media/fabio/Dados"],"fsuse%":"3%"}]},
          {"name":"zram0","type":"disk","size":8000000000,"model":null,"tran":null,"rota":false,"rm":false,"fstype":"swap","label":null,"mountpoints":["[SWAP]"],"fsuse%":null}]}"#;
        let v = storage_rows(j);
        assert_eq!(v[0], title("ST500DM002 (sda)"));
        assert!(v.contains(&kv("Tipo", "HD")));
        assert!(v.contains(&kv("Conexão", "SATA")));
        assert!(v.iter().any(|(k, val)| k == "sda1" && val.contains("ext4") && val.contains("«Dados»") && val.contains("/media/fabio/Dados") && val.contains("3%")));
        assert!(!v.iter().any(|(_, val)| val.contains("zram")));
    }

    #[test]
    fn keyboards_mice_controllers() {
        let t = "I: Bus=0019\nN: Name=\"Power Button\"\nH: Handlers=kbd event0\nB: EV=3\n\nI: Bus=0003\nN: Name=\"USB Keyboard\"\nH: Handlers=sysrq kbd leds event3\nB: EV=120013\n\nI: Bus=0003\nN: Name=\"Lenovo ThinkPad Laser Wireless Mouse\"\nH: Handlers=mouse0 event2\nB: EV=17\n\nI: Bus=0003\nN: Name=\"Xbox Wireless Controller\"\nH: Handlers=event7 js0\nB: EV=20000b\n";
        let v = input_devices(t);
        assert_eq!(v, vec![("Teclado", "USB Keyboard".to_string()), ("Mouse", "Lenovo ThinkPad Laser Wireless Mouse".to_string()), ("Controle de jogo", "Xbox Wireless Controller".to_string())]);
    }

    #[test]
    fn bluetooth_paired() {
        let j = r#"{"type":"a{oa{sa{sv}}}","data":[{"/org/bluez/hci0":{},"/org/bluez/hci0/dev_AA":{"org.bluez.Device1":{"Alias":{"type":"s","data":"Fones"},"Paired":{"type":"b","data":true},"Connected":{"type":"b","data":true}}},"/org/bluez/hci0/dev_BB":{"org.bluez.Device1":{"Alias":{"type":"s","data":"TV"},"Paired":{"type":"b","data":false},"Connected":{"type":"b","data":false}}}}]}"#;
        assert_eq!(paired_devices(j, "hci0"), vec![("Fones".to_string(), true)]);
    }

    #[test]
    fn every_section_answers() {
        for i in 0..SECTIONS.len() {
            let _ = section(i);
        }
        assert!(!section(SECTIONS.len() - 1).is_empty());
    }

    #[test]
    fn games_show_the_newest_first() {
        let a = r#"{"title":"Stray","app":"steam_app_1","start":1,"minutes":42.0,"fps":61.2,"low1":48.0,"hitches":3,"direct_pct":98.0,"glove_ms":0.3,"refresh":60.0,"governor":"performance"}"#;
        let b = r#"{"title":"","app":"jogo.exe","start":2,"minutes":0.4,"fps":30.0,"low1":20.0,"hitches":0,"direct_pct":0.0,"glove_ms":1.25,"refresh":0.0}"#;
        let rows = games_rows(&format!("{a}\n{b}\nlixo\n"), |t| t.to_string());
        assert_eq!(rows[0].1, "jogo.exe — 2");
        assert_eq!(rows[6].1, "Stray — 1");
        assert!(rows[8].1.contains("61") && rows[8].1.contains("48"));
        // The processor's mode only where the summary has it, and GameMode's failure named.
        assert_eq!(rows.iter().filter(|r| r.0 == "Processador").map(|r| r.1.as_str()).collect::<Vec<_>>(), ["no máximo durante o jogo"]);
        let slow = games_rows(&a.replace("performance", "schedutil"), |t| t.to_string());
        assert!(slow.iter().any(|r| r.1.contains("schedutil") && r.1.contains("GameMode")));
        assert!(games_rows("", |t| t.to_string())[0].1.contains("nenhuma"));
    }
}
