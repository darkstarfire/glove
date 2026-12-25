//! Bateria do computador, pelo caminho que funcionar (vindo do Mide):
//!
//! 1. o kernel (`/sys/class/power_supply`), o caminho de sempre;
//! 2. sem bateria presente no kernel, o arquivo `/run/cros-ec-battery.json` do serviço
//!    `cros-ec-battery` (github.com/fabioaacarneiro/chromebook-linux-fixes), que lê a
//!    bateria direto do EC como root;
//! 3. o próprio EC do Chromebook (`/dev/cros_ec`), quando o usuário pode lê-lo.
//!
//! No FreeBSD, as sysctl `hw.acpi.battery.*` e `hw.acpi.acline` do ACPI (que qualquer
//! usuário lê, sem abrir processo).
//!
//! Por que existe: em Chromebooks com firmware alternativo, o firmware diz ao Linux
//! "bateria ausente" quando não reconhece o modelo da bateria (comum com baterias
//! paralelas), embora o EC converse com ela normalmente.
//!
//! Baterias paralelas em notebooks comuns também enganam o kernel de outros jeitos, e
//! aqui cada um tem um remendo:
//! - sem `capacity`: a carga sai da energia (ou carga) atual sobre a cheia;
//! - estado "Unknown": na tomada vira "na tomada, sem carregar"; fora, "na bateria";
//! - corrente ou potência com sinal (negativa ao descarregar): vale o valor absoluto;
//! - capacidade de projeto sem sentido (o chip diz menos que a carga cheia de hoje, ou
//!   quase nada): sem "saúde", em vez de mostrar um número falso;
//! - sem potência nenhuma: o tempo sai de quanto a carga caiu (ou subiu) nos últimos
//!   minutos (`Estimate`).

pub mod gamemode;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// De onde veio a leitura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Kernel,
    /// `/run/cros-ec-battery.json` do serviço do Chromebook.
    EcService,
    /// `/dev/cros_ec` lido pelo próprio Glove.
    Ec,
}

/// O que a bateria está fazendo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Charging,
    Discharging,
    /// Carregada, na tomada.
    Full,
    /// Na tomada sem carregar (limite de carga, carregador fraco).
    NotCharging,
    Unknown,
}

/// Leitura da bateria: carga (0 a 100) e o que mais o caminho souber.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Battery {
    pub percent: u8,
    pub state: State,
    pub charging: bool,
    /// Na tomada (adaptador ligado, ou o estado diz que sim).
    pub on_ac: bool,
    pub source: Source,
    /// Energia agora, cheia hoje e de projeto (Wh).
    pub energy_wh: Option<f64>,
    pub full_wh: Option<f64>,
    pub design_wh: Option<f64>,
    /// Potência entrando ou saindo (W, sempre positiva).
    pub power_w: Option<f64>,
    /// Saúde: capacidade cheia de hoje sobre a de projeto (%).
    pub health_percent: Option<f64>,
    pub cycles: Option<u32>,
    /// Tempos já calculados pela fonte (o serviço do Chromebook, ou o kernel), em
    /// segundos. Sem eles, `Estimate` calcula.
    pub time_to_empty_s: Option<u64>,
    pub time_to_full_s: Option<u64>,
}

impl Battery {
    fn new(percent: u8, state: State, source: Source) -> Self {
        Self {
            percent: percent.min(100),
            state,
            charging: state == State::Charging,
            on_ac: matches!(state, State::Charging | State::Full | State::NotCharging),
            source,
            energy_wh: None,
            full_wh: None,
            design_wh: None,
            power_w: None,
            health_percent: None,
            cycles: None,
            time_to_empty_s: None,
            time_to_full_s: None,
        }
    }

    /// Saúde pela capacidade cheia sobre a de projeto, quando a fonte não a deu.
    fn with_health(mut self) -> Self {
        if self.health_percent.is_none()
            && let (Some(full), Some(design)) = (self.full_wh, self.design_wh)
            && design > 0.0
            && full > 0.0
        {
            self.health_percent = sane_health(full * 100.0 / design);
        }
        self
    }
}

/// Saúde acima de 110% ou abaixo de 10%: o chip da bateria (paralela, quase sempre)
/// informa uma capacidade de projeto inventada. Melhor não mostrar.
fn sane_health(h: f64) -> Option<f64> {
    (10.0..=110.0).contains(&h).then_some(h.min(100.0))
}

/// O arquivo do serviço vale se foi gravado há pouco (ele grava a cada 5 s).
const SERVICE_MAX_AGE_S: f64 = 60.0;

/// Bateria do computador, se houver uma (por qualquer caminho).
/// `GLOVE_POWER_SUPPLY` troca a pasta do kernel e desliga os outros caminhos (para os
/// testes e para simular uma bateria).
pub fn read() -> Option<Battery> {
    if let Some(dir) = std::env::var_os("GLOVE_POWER_SUPPLY") {
        return from_kernel(Path::new(&dir));
    }
    #[cfg(target_os = "freebsd")]
    return from_acpi(sysctl_int("hw.acpi.battery.life")?, sysctl_int("hw.acpi.battery.state")?, sysctl_int("hw.acpi.battery.time").unwrap_or(-1), sysctl_int("hw.acpi.acline"));
    #[allow(unreachable_code)]
    from_kernel(Path::new("/sys/class/power_supply"))
        .or_else(|| from_service(Path::new("/run/cros-ec-battery.json"), now()))
        .or_else(|| from_ec(Path::new("/dev/cros_ec")))
}

/// An integer sysctl (FreeBSD), without a process.
#[cfg(target_os = "freebsd")]
fn sysctl_int(name: &str) -> Option<i32> {
    let name = std::ffi::CString::new(name).ok()?;
    let mut v: libc::c_int = 0;
    let mut len = std::mem::size_of::<libc::c_int>();
    let r = unsafe { libc::sysctlbyname(name.as_ptr(), (&mut v as *mut libc::c_int).cast(), &mut len, std::ptr::null(), 0) };
    (r == 0).then_some(v)
}

/// The battery of the FreeBSD ACPI: `life` (%), `state` (bits: 1 discharging,
/// 2 charging, 4 critical; 7 = no battery), `time` (minutes left, -1 unknown) and
/// `acline` (1 on the charger).
pub fn from_acpi(life: i32, state: i32, time: i32, acline: Option<i32>) -> Option<Battery> {
    if state == 7 || !(0..=100).contains(&life) {
        return None;
    }
    let on_ac = acline == Some(1);
    let st = if state & 2 != 0 {
        State::Charging
    } else if state & 1 != 0 {
        State::Discharging
    } else if on_ac && life >= 95 {
        State::Full
    } else if on_ac {
        State::NotCharging
    } else {
        State::Unknown
    };
    let mut b = Battery::new(life as u8, st, Source::Kernel);
    b.on_ac = on_ac || b.on_ac;
    if st == State::Discharging && time > 0 {
        b.time_to_empty_s = Some(time as u64 * 60);
    }
    Some(b)
}

fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or_default()
}

fn read_str(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).map(|s| s.trim().to_string()).ok()
}

/// Primeira bateria presente do kernel, e se algum adaptador está ligado.
fn from_kernel(root: &Path) -> Option<Battery> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(root).ok()?.flatten().map(|e| e.path()).collect();
    entries.sort();
    // Adaptador: "Mains" ou carregador USB-C ("USB", "USB_PD"...), do computador.
    let on_ac = entries.iter().any(|d| {
        let t = read_str(&d.join("type")).unwrap_or_default();
        (t == "Mains" || t.starts_with("USB"))
            && read_str(&d.join("scope")).is_none_or(|s| s != "Device")
            && read_str(&d.join("online")).is_some_and(|o| o == "1")
    });
    entries.into_iter().find_map(|path| {
        let read = |name: &str| read_str(&path.join(name));
        // Os valores do kernel vêm em micro (µWh, µAh, µW, µA, µV). Corrente e
        // potência podem vir com sinal (negativas ao descarregar): vale o tamanho.
        let micro = |name: &str| read(name).and_then(|v| v.parse::<f64>().ok()).map(|v| v.abs() / 1e6);
        let is_battery = read("type").map_or_else(|| path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("BAT")), |t| t == "Battery");
        // "present" 0: o firmware diz que não há bateria (o caso do Chromebook).
        if !is_battery || read("present").is_some_and(|p| p == "0") || read("scope").is_some_and(|s| s == "Device") {
            return None;
        }
        // Energia (µWh) e potência (µW), ou carga (µAh) e corrente (µA) vezes a tensão.
        let (energy, full, design, power) = if micro("energy_now").is_some() {
            (micro("energy_now"), micro("energy_full"), micro("energy_full_design"), micro("power_now"))
        } else {
            let volts = micro("voltage_now").filter(|v| *v > 0.0).or_else(|| micro("voltage_min_design"));
            let design_volts = micro("voltage_min_design").filter(|v| *v > 0.0).or(volts);
            let wh = |charge: Option<f64>, v: Option<f64>| charge.zip(v).map(|(c, v)| c * v);
            (wh(micro("charge_now"), volts), wh(micro("charge_full"), volts), wh(micro("charge_full_design"), design_volts), micro("current_now").zip(volts).map(|(a, v)| a * v))
        };
        let full = full.filter(|f| *f > 0.0);
        // Sem "capacity" (ou com lixo): a carga pela energia sobre a cheia.
        let percent = read("capacity")
            .and_then(|c| c.parse::<f64>().ok())
            .filter(|c| (0.0..=150.0).contains(c))
            .or_else(|| energy.zip(full.or(design)).filter(|(_, f)| *f > 0.0).map(|(e, f)| e * 100.0 / f))?
            .round()
            .clamp(0.0, 100.0) as u8;
        let state = match read("status").as_deref() {
            Some("Charging") => State::Charging,
            Some("Discharging") if on_ac && percent >= 98 => State::Full,
            Some("Discharging") => State::Discharging,
            Some("Full") => State::Full,
            Some("Not charging") => State::NotCharging,
            // "Unknown" (ou nada): diz pelo adaptador.
            _ if on_ac => {
                if percent >= 95 {
                    State::Full
                } else {
                    State::NotCharging
                }
            }
            _ => State::Discharging,
        };
        let mut b = Battery::new(percent, state, Source::Kernel);
        b.on_ac |= on_ac;
        b.energy_wh = energy;
        b.full_wh = full;
        b.design_wh = design.filter(|d| *d > 0.0);
        b.power_w = power.filter(|p| *p > 0.0);
        b.cycles = read("cycle_count").and_then(|c| c.parse().ok()).filter(|c| *c > 0);
        let secs = |name: &str| read(name).and_then(|t| t.parse().ok()).filter(|t| *t > 0);
        b.time_to_empty_s = secs("time_to_empty_now").or_else(|| secs("time_to_empty_avg"));
        b.time_to_full_s = secs("time_to_full_now").or_else(|| secs("time_to_full_avg"));
        Some(b.with_health())
    })
}

/// O arquivo gravado pelo serviço `cros-ec-battery`, se for recente.
fn from_service(path: &Path, now: f64) -> Option<Battery> {
    let text = std::fs::read_to_string(path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    if json.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        return None;
    }
    let ts = json.get("ts").and_then(|v| v.as_f64())?;
    if (now - ts).abs() > SERVICE_MAX_AGE_S {
        return None;
    }
    let percent = json.get("percent").and_then(|v| v.as_f64())?;
    let f = |key: &str| json.get(key).and_then(|v| v.as_f64());
    let state = match json.get("state").and_then(|v| v.as_str()) {
        Some("charging") => State::Charging,
        Some("discharging") => State::Discharging,
        Some("full") => State::Full,
        Some("not-charging") => State::NotCharging,
        _ => State::Unknown,
    };
    let mut b = Battery::new(percent.round().clamp(0.0, 100.0) as u8, state, Source::EcService);
    b.on_ac |= json.get("ac").and_then(|v| v.as_bool()) == Some(true);
    b.power_w = f("power_w").map(f64::abs).filter(|p| *p > 0.0);
    b.health_percent = f("health_percent").and_then(sane_health);
    b.cycles = f("cycles").map(|c| c as u32).filter(|c| *c > 0);
    b.time_to_empty_s = f("time_to_empty_s").map(|t| t as u64).filter(|t| *t > 0);
    b.time_to_full_s = f("time_to_full_s").map(|t| t as u64).filter(|t| *t > 0);
    // Energia em Wh pela carga (mAh) e a tensão de projeto (mV), quando vierem.
    let volts = f("design_mv").or(f("voltage_mv")).map(|mv| mv / 1000.0);
    let wh = |key: &str| f(key).zip(volts).map(|(mah, v)| mah / 1000.0 * v);
    b.energy_wh = wh("remaining_mah");
    b.full_wh = wh("full_mah");
    b.design_wh = wh("design_mah");
    Some(b.with_health())
}

// Memória compartilhada do EC (ec_commands.h): a bateria fica em 0x40..0x80.
const MEMMAP_BATT_BASE: u32 = 0x40;
const MEMMAP_BATT_LEN: u32 = 0x40;
const FLAG_AC: u8 = 0x01;
const FLAG_DISCHARGING: u8 = 0x04;
const FLAG_CHARGING: u8 = 0x08;
/// `struct cros_ec_readmem { u32 offset; u32 bytes; u8 buffer[255]; }`, 264 bytes.
const READMEM_SIZE: usize = 264;
/// `CROS_EC_DEV_IOCRDMEM = _IOWR(0xEC, 1, struct cros_ec_readmem)`.
const IOC_RDMEM: u64 = (3 << 30) | ((READMEM_SIZE as u64) << 16) | (0xEC << 8) | 1;

/// O EC do Chromebook direto (precisa de permissão de leitura no `/dev/cros_ec`).
fn from_ec(dev: &Path) -> Option<Battery> {
    parse_ec(&read_ec_memory(dev).ok()?)
}

/// Os 64 bytes da bateria na memória do EC (`/dev/cros_ec`, módulo cros_ec_chardev).
pub fn read_ec_memory(dev: &Path) -> std::io::Result<Vec<u8>> {
    use std::os::fd::AsRawFd;
    let file = std::fs::File::open(dev)?;
    let mut buf = [0u8; READMEM_SIZE];
    buf[0..4].copy_from_slice(&MEMMAP_BATT_BASE.to_le_bytes());
    buf[4..8].copy_from_slice(&MEMMAP_BATT_LEN.to_le_bytes());
    // SAFETY: `buf` tem o tamanho da estrutura que o ioctl lê e escreve, e vive até o
    // fim da chamada; o descritor é do arquivo aberto acima.
    let ret = unsafe { libc::ioctl(file.as_raw_fd(), IOC_RDMEM as _, buf.as_mut_ptr()) };
    if ret < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(buf[8..8 + MEMMAP_BATT_LEN as usize].to_vec())
}

/// O kernel já enxerga uma bateria (o caso normal): o serviço do EC não é preciso.
pub fn kernel_has_battery() -> bool {
    if cfg!(target_os = "freebsd") {
        return read().is_some();
    }
    from_kernel(Path::new("/sys/class/power_supply")).is_some()
}

/// Algum carregador ("Mains") do kernel: Some(ligado) ou None se não houver nenhum.
pub fn ac_online() -> Option<bool> {
    #[cfg(target_os = "freebsd")]
    return sysctl_int("hw.acpi.acline").map(|v| v == 1);
    #[allow(unreachable_code)]
    let mut found = None;
    for e in std::fs::read_dir("/sys/class/power_supply").ok()?.flatten() {
        let p = e.path();
        if read_str(&p.join("type")).as_deref() != Some("Mains") {
            continue;
        }
        if read_str(&p.join("online")).as_deref() == Some("1") {
            return Some(true);
        }
        found = Some(false);
    }
    found
}

/// O estado no formato de `/run/cros-ec-battery.json` (o mesmo do serviço
/// `cros-ec-battery` do chromebook-linux-fixes), a partir da memória do EC.
/// `rate_ma` suavizada vem de fora (o serviço guarda a média entre leituras).
pub fn ec_json(d: &[u8], ac: Option<bool>, smooth_rate: Option<f64>, ts: f64) -> Option<serde_json::Value> {
    let u32_at = |at: usize| -> Option<u32> {
        let v = u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?);
        (v < 0x7FFF_FFFF).then_some(v)
    };
    let cstr = |a: usize, b: usize| -> String {
        let s = d.get(a..b).unwrap_or(&[]);
        String::from_utf8_lossy(s.split(|c| *c == 0).next().unwrap_or(&[])).trim().to_string()
    };
    let (volt, rate, cap) = (u32_at(0x00), u32_at(0x04), u32_at(0x08)?);
    let flags = *d.get(0x0C)?;
    let (design, design_mv, last_full, cycles) = (u32_at(0x10), u32_at(0x14), u32_at(0x18), u32_at(0x1C));
    let full = last_full.filter(|v| *v > 0).or(design.filter(|v| *v > 0))?;
    let pct = (cap as f64 * 100.0 / full as f64).clamp(0.0, 100.0);
    let ac = ac.unwrap_or(flags & FLAG_AC != 0);
    let state = if flags & FLAG_CHARGING != 0 {
        "charging"
    } else if ac && pct >= 95.0 {
        "full"
    } else if ac {
        "not-charging"
    } else {
        "discharging"
    };
    let r = smooth_rate.or(rate.map(f64::from)).unwrap_or(0.0);
    let (mut to_empty, mut to_full) = (None, None);
    if r > 20.0 {
        if state == "discharging" {
            to_empty = Some((cap as f64 / r * 3600.0) as u64);
        } else if state == "charging" {
            to_full = Some((full.saturating_sub(cap) as f64 / r * 3600.0) as u64);
        }
    }
    let health = last_full.zip(design).filter(|(_, d)| *d > 0).map(|(f, d)| (f as f64 * 1000.0 / d as f64).round() / 10.0);
    let power = volt.zip(rate).map(|(v, r)| (v as f64 * r as f64 / 1e4).round() / 100.0);
    Some(serde_json::json!({
        "ok": true,
        "ts": ts,
        "percent": (pct * 10.0).round() / 10.0,
        "state": state,
        "ac": ac,
        "critical": flags & 0x10 != 0,
        "time_to_empty_s": to_empty,
        "time_to_full_s": to_full,
        "health_percent": health,
        "power_w": power,
        "voltage_mv": volt,
        "design_mv": design_mv,
        "rate_ma": rate,
        "remaining_mah": cap,
        "full_mah": last_full,
        "design_mah": design,
        "cycles": cycles,
        "ec_present_flag": flags & 0x02 != 0,
        "manufacturer": cstr(0x20, 0x28),
        "model": cstr(0x28, 0x30),
    }))
}

/// Lê a bateria da memória do EC: carga restante sobre a capacidade cheia (ou a de
/// projeto), estado pelas marcas, e energia, potência e ciclos.
fn parse_ec(d: &[u8]) -> Option<Battery> {
    let u32_at = |at: usize| -> Option<u32> {
        let v = u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?);
        // O EC usa 0xFFFFFFFF (e afins) para "desconhecido".
        (v < 0x7FFF_FFFF).then_some(v)
    };
    let remaining = u32_at(0x08)?;
    let design = u32_at(0x10).filter(|v| *v > 0);
    let last_full = u32_at(0x18).filter(|v| *v > 0);
    let full = last_full.or(design)?;
    let flags = *d.get(0x0C)?;
    let percent = (remaining as f64 * 100.0 / full as f64).round().clamp(0.0, 100.0) as u8;
    let state = if flags & FLAG_CHARGING != 0 {
        State::Charging
    } else if flags & FLAG_DISCHARGING != 0 {
        State::Discharging
    } else if flags & FLAG_AC != 0 {
        if percent >= 95 { State::Full } else { State::NotCharging }
    } else {
        State::Unknown
    };
    let mut b = Battery::new(percent, state, Source::Ec);
    b.on_ac |= flags & FLAG_AC != 0;
    // Carga em mAh e tensão em mV: Wh = mAh × V / 1000.
    let volts = u32_at(0x00).filter(|v| *v > 0).map(|mv| mv as f64 / 1000.0);
    let design_volts = u32_at(0x14).filter(|v| *v > 0).map(|mv| mv as f64 / 1000.0).or(volts);
    let wh = |mah: Option<u32>, v: Option<f64>| mah.zip(v).map(|(c, v)| c as f64 / 1000.0 * v);
    b.energy_wh = wh(Some(remaining), design_volts);
    b.full_wh = wh(last_full, design_volts);
    b.design_wh = wh(design, design_volts);
    b.power_w = u32_at(0x04).zip(volts).map(|(ma, v)| ma as f64 / 1000.0 * v).filter(|p| *p > 0.0);
    b.cycles = u32_at(0x1C).filter(|c| *c > 0);
    Some(b.with_health())
}

/// Abaixo disto (W), a potência não dá um tempo confiável: sem estimativa por ela.
const MIN_POWER_W: f64 = 0.5;
/// Constante de tempo da média da potência: a estimativa segue o uso em ~1 min, sem
/// pular a cada leitura.
const SMOOTHING_S: f64 = 60.0;
/// Sem potência: a tendência da carga nos últimos 20 minutos...
const TREND_WINDOW: Duration = Duration::from_secs(20 * 60);
/// ...depois de pelo menos 3 minutos de leituras.
const TREND_MIN: Duration = Duration::from_secs(3 * 60);

/// Tempo até acabar e até carregar: pela potência suavizada (média móvel exponencial
/// no tempo) ou, sem potência, pela queda (ou subida) da carga nos últimos minutos.
/// Recomeça quando o estado muda.
#[derive(Debug, Default)]
pub struct Estimate {
    power: Option<f64>,
    state: Option<State>,
    at: Option<Instant>,
    /// (quando, nível): em Wh se a fonte dá energia, senão em pontos de porcentagem.
    samples: VecDeque<(Instant, f64)>,
    in_wh: bool,
}

impl Estimate {
    /// Junta a leitura e devolve (até acabar, até carregar), em segundos. Os tempos dados
    /// pela própria fonte valem como estão.
    pub fn update(&mut self, b: &Battery, now: Instant) -> (Option<u64>, Option<u64>) {
        let in_wh = b.energy_wh.is_some();
        if self.state != Some(b.state) || self.in_wh != in_wh {
            self.power = None;
            self.samples.clear();
        }
        self.state = Some(b.state);
        self.in_wh = in_wh;
        if let Some(p) = b.power_w.filter(|p| *p > 0.0) {
            let dt = self.at.map_or(0.0, |at| now.saturating_duration_since(at).as_secs_f64());
            self.power = Some(match self.power {
                Some(old) => old + (p - old) * (1.0 - (-dt / SMOOTHING_S).exp()),
                None => p,
            });
        }
        self.at = Some(now);
        let level = b.energy_wh.unwrap_or(b.percent as f64);
        self.samples.push_back((now, level));
        while self.samples.len() > 2 && self.samples.front().is_some_and(|(t, _)| now.saturating_duration_since(*t) > TREND_WINDOW) {
            self.samples.pop_front();
        }
        // Quanto o nível muda por segundo (positivo: no sentido do estado).
        let trend = || {
            let (&(t0, l0), &(t1, l1)) = (self.samples.front()?, self.samples.back()?);
            let dt = t1.saturating_duration_since(t0);
            let delta = if b.state == State::Charging { l1 - l0 } else { l0 - l1 };
            (dt >= TREND_MIN && delta > 0.0).then(|| delta / dt.as_secs_f64())
        };
        let power = self.power.filter(|p| *p >= MIN_POWER_W);
        let empty = match b.state {
            State::Discharging => b
                .time_to_empty_s
                .or_else(|| Some((b.energy_wh? / power? * 3600.0) as u64))
                .or_else(|| Some((level / trend()?) as u64)),
            _ => None,
        };
        let full = match b.state {
            State::Charging => b
                .time_to_full_s
                .or_else(|| Some(((b.full_wh? - b.energy_wh?).max(0.0) / power? * 3600.0) as u64))
                .or_else(|| {
                    let top = if in_wh { b.full_wh? } else { 100.0 };
                    Some(((top - level).max(0.0) / trend()?) as u64)
                }),
            _ => None,
        };
        // Mais de 2 dias: leitura sem sentido.
        let sane = |t: Option<u64>| t.filter(|t| *t > 0 && *t < 48 * 3600);
        (sane(empty), sane(full))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("glove-power-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(dir: &Path, files: &[(&str, &str)]) {
        std::fs::create_dir_all(dir).unwrap();
        for (name, value) in files {
            std::fs::write(dir.join(name), format!("{value}\n")).unwrap();
        }
    }

    fn close(a: Option<f64>, b: f64) -> bool {
        a.is_some_and(|a| (a - b).abs() < 0.01)
    }

    #[test]
    fn acpi_do_freebsd() {
        assert!(from_acpi(-1, 7, -1, Some(1)).is_none());
        let b = from_acpi(64, 1, 95, Some(0)).unwrap();
        assert_eq!((b.percent, b.state, b.on_ac, b.time_to_empty_s), (64, State::Discharging, false, Some(5700)));
        let c = from_acpi(80, 2, -1, Some(1)).unwrap();
        assert!(c.charging && c.on_ac && c.time_to_empty_s.is_none());
        assert_eq!(from_acpi(100, 0, -1, Some(1)).unwrap().state, State::Full);
        assert_eq!(from_acpi(85, 0, -1, Some(1)).unwrap().state, State::NotCharging);
    }

    #[test]
    fn kernel_ignora_bateria_ausente_e_de_aparelhos() {
        let root = tmp("kernel");
        let bat = root.join("BAT0");
        write(&bat, &[("type", "Battery"), ("present", "0"), ("capacity", "0")]);
        // O firmware diz "ausente": o kernel não serve, vale o próximo caminho.
        assert_eq!(from_kernel(&root), None);
        write(&bat, &[("present", "1"), ("capacity", "73"), ("status", "Charging")]);
        let b = from_kernel(&root).unwrap();
        assert_eq!((b.percent, b.charging, b.on_ac, b.state, b.source), (73, true, true, State::Charging, Source::Kernel));
        // Bateria de mouse sem fio (scope Device) não é a do computador.
        write(&root.join("hidpp_battery_0"), &[("type", "Battery"), ("scope", "Device"), ("capacity", "10")]);
        std::fs::remove_dir_all(&bat).unwrap();
        assert_eq!(from_kernel(&root), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn kernel_em_energia_e_em_carga() {
        let root = tmp("energia");
        // Em energia: 30 Wh de 40 (projeto 50), gastando 10 W, 120 ciclos.
        write(&root.join("BAT0"), &[
            ("type", "Battery"), ("capacity", "75"), ("status", "Discharging"),
            ("energy_now", "30000000"), ("energy_full", "40000000"), ("energy_full_design", "50000000"),
            ("power_now", "10000000"), ("cycle_count", "120"),
        ]);
        let b = from_kernel(&root).unwrap();
        assert_eq!((b.state, b.on_ac), (State::Discharging, false));
        assert!(close(b.energy_wh, 30.0) && close(b.full_wh, 40.0) && close(b.power_w, 10.0));
        assert!(close(b.health_percent, 80.0));
        assert_eq!(b.cycles, Some(120));
        // Em carga: 2 Ah de 4 (projeto 5) a 10 V, 0,5 A carregando.
        let _ = std::fs::remove_dir_all(&root);
        write(&root.join("BAT1"), &[
            ("type", "Battery"), ("capacity", "50"), ("status", "Charging"),
            ("charge_now", "2000000"), ("charge_full", "4000000"), ("charge_full_design", "5000000"),
            ("current_now", "500000"), ("voltage_now", "10000000"), ("voltage_min_design", "10000000"),
            ("cycle_count", "0"),
        ]);
        let b = from_kernel(&root).unwrap();
        assert!(close(b.energy_wh, 20.0) && close(b.full_wh, 40.0) && close(b.design_wh, 50.0) && close(b.power_w, 5.0));
        assert!(close(b.health_percent, 80.0));
        assert_eq!(b.cycles, None);
        write(&root.join("BAT1"), &[("status", "Full")]);
        assert_eq!(from_kernel(&root).unwrap().state, State::Full);
        write(&root.join("BAT1"), &[("status", "Not charging")]);
        assert_eq!(from_kernel(&root).unwrap().state, State::NotCharging);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn bateria_paralela_no_kernel() {
        let root = tmp("paralela");
        // Sem capacity, corrente negativa, status Unknown e projeto inventado (1 Ah).
        write(&root.join("AC"), &[("type", "Mains"), ("online", "0")]);
        write(&root.join("BAT0"), &[
            ("type", "Battery"), ("status", "Unknown"),
            ("charge_now", "1500000"), ("charge_full", "3000000"), ("charge_full_design", "1000000"),
            ("current_now", "-800000"), ("voltage_now", "11000000"),
        ]);
        let b = from_kernel(&root).unwrap();
        assert_eq!((b.percent, b.state, b.on_ac), (50, State::Discharging, false));
        assert!(close(b.power_w, 8.8));
        // Saúde de 300%: não mostra.
        assert_eq!(b.health_percent, None);
        // Na tomada (carregador USB-C), ainda "Unknown": na tomada, sem carregar.
        write(&root.join("ucsi-source-psy-1"), &[("type", "USB"), ("online", "1")]);
        let b = from_kernel(&root).unwrap();
        assert_eq!((b.state, b.on_ac), (State::NotCharging, true));
        // Capacity com lixo: vale a conta.
        write(&root.join("BAT0"), &[("capacity", "255")]);
        assert_eq!(from_kernel(&root).unwrap().percent, 50);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn arquivo_do_servico_do_chromebook() {
        let dir = tmp("servico");
        let file = dir.join("cros-ec-battery.json");
        std::fs::write(&file, r#"{"ok": true, "ts": 1000.0, "percent": 56.6, "state": "charging", "ac": true,
            "time_to_full_s": 4500, "time_to_empty_s": null, "health_percent": 91.5, "power_w": 18.2, "cycles": 210,
            "remaining_mah": 2000, "full_mah": 3600, "design_mah": 4000, "design_mv": 11400}"#).unwrap();
        let b = from_service(&file, 1005.0).unwrap();
        assert_eq!((b.percent, b.charging, b.on_ac, b.state, b.source), (57, true, true, State::Charging, Source::EcService));
        assert_eq!((b.time_to_full_s, b.time_to_empty_s, b.cycles), (Some(4500), None, Some(210)));
        assert!(close(b.health_percent, 91.5) && close(b.power_w, 18.2) && close(b.energy_wh, 22.8));
        // Velho (o serviço parou): não vale.
        assert_eq!(from_service(&file, 2000.0), None);
        std::fs::write(&file, r#"{"ok": true, "ts": 1000.0, "percent": 20.0, "state": "discharging"}"#).unwrap();
        let b = from_service(&file, 1001.0).unwrap();
        assert_eq!((b.percent, b.charging, b.on_ac, b.state, b.health_percent), (20, false, false, State::Discharging, None));
        std::fs::write(&file, r#"{"ok": false, "error": "sem EC"}"#).unwrap();
        assert_eq!(from_service(&file, 1001.0), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn servico_grava_o_que_o_glove_le() {
        // A memória do EC na bateria: 2400 de 3200 mAh, descarregando a 800 mA.
        let mut d = [0u8; 0x40];
        d[0x00..0x04].copy_from_slice(&11_400u32.to_le_bytes());
        d[0x04..0x08].copy_from_slice(&800u32.to_le_bytes());
        d[0x08..0x0C].copy_from_slice(&2_400u32.to_le_bytes());
        d[0x0C] = FLAG_DISCHARGING | 0x02;
        d[0x10..0x14].copy_from_slice(&4_000u32.to_le_bytes());
        d[0x14..0x18].copy_from_slice(&11_400u32.to_le_bytes());
        d[0x18..0x1C].copy_from_slice(&3_200u32.to_le_bytes());
        d[0x1C..0x20].copy_from_slice(&42u32.to_le_bytes());
        d[0x20..0x24].copy_from_slice(b"SMP\0");
        let json = ec_json(&d, Some(false), None, 1000.0).unwrap();
        assert_eq!(json["state"], "discharging");
        assert_eq!(json["time_to_empty_s"], 10800);
        assert_eq!(json["manufacturer"], "SMP");
        let dir = tmp("servico_ec");
        let f = dir.join("cros-ec-battery.json");
        std::fs::write(&f, json.to_string()).unwrap();
        let b = from_service(&f, 1010.0).unwrap();
        assert_eq!((b.percent, b.state, b.on_ac, b.cycles, b.time_to_empty_s), (75, State::Discharging, false, Some(42), Some(10800)));
        assert!(close(b.health_percent, 80.0));
        // Na tomada, carregada: "full".
        d[0x0C] = FLAG_AC;
        d[0x08..0x0C].copy_from_slice(&3_100u32.to_le_bytes());
        assert_eq!(ec_json(&d, None, None, 0.0).unwrap()["state"], "full");
    }

    #[test]
    fn memoria_do_ec() {
        let mut d = [0u8; 0x40];
        d[0x00..0x04].copy_from_slice(&12_000u32.to_le_bytes()); // tensão (mV)
        d[0x04..0x08].copy_from_slice(&1_000u32.to_le_bytes()); // corrente (mA)
        d[0x08..0x0C].copy_from_slice(&2_400u32.to_le_bytes()); // restante (mAh)
        d[0x0C] = FLAG_AC | 0x02 | FLAG_CHARGING;
        d[0x10..0x14].copy_from_slice(&4_000u32.to_le_bytes()); // projeto (mAh)
        d[0x14..0x18].copy_from_slice(&10_000u32.to_le_bytes()); // tensão de projeto
        d[0x18..0x1C].copy_from_slice(&3_200u32.to_le_bytes()); // cheia hoje (mAh)
        d[0x1C..0x20].copy_from_slice(&150u32.to_le_bytes()); // ciclos
        let b = parse_ec(&d).unwrap();
        assert_eq!((b.percent, b.charging, b.on_ac, b.state, b.source, b.cycles), (75, true, true, State::Charging, Source::Ec, Some(150)));
        assert!(close(b.power_w, 12.0) && close(b.energy_wh, 24.0) && close(b.full_wh, 32.0));
        assert!(close(b.health_percent, 80.0));
        // Capacidade cheia desconhecida: usa a de projeto (e a saúde fica sem dado).
        d[0x18..0x1C].copy_from_slice(&u32::MAX.to_le_bytes());
        d[0x0C] = FLAG_DISCHARGING;
        let b = parse_ec(&d).unwrap();
        assert_eq!((b.percent, b.on_ac, b.state, b.health_percent), (60, false, State::Discharging, None));
        d[0x0C] = FLAG_AC;
        assert_eq!(parse_ec(&d).unwrap().state, State::NotCharging);
        d[0x08..0x0C].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(parse_ec(&d), None);
    }

    #[test]
    fn estimativa_suave_e_sem_tempo_com_potencia_baixa() {
        let mut b = Battery::new(50, State::Discharging, Source::Kernel);
        b.energy_wh = Some(20.0);
        b.full_wh = Some(40.0);
        b.power_w = Some(10.0);
        let t0 = Instant::now();
        let mut e = Estimate::default();
        // 20 Wh a 10 W: 2 h.
        assert_eq!(e.update(&b, t0), (Some(7200), None));
        // Um pico de 40 W por um instante quase não mexe na estimativa.
        b.power_w = Some(40.0);
        let (empty, _) = e.update(&b, t0 + Duration::from_secs(1));
        assert!(empty.is_some_and(|t| t > 6800 && t < 7200), "{empty:?}");
        // Carregando: recomeça a média; faltam 20 Wh a 10 W = 2 h.
        b.state = State::Charging;
        b.power_w = Some(10.0);
        assert_eq!(e.update(&b, t0 + Duration::from_secs(2)), (None, Some(7200)));
        // Potência quase zero (e nada para comparar): sem tempo.
        b.power_w = Some(0.1);
        let mut e = Estimate::default();
        assert_eq!(e.update(&b, t0), (None, None));
        // Tempo dado pela fonte vale como está.
        b.state = State::Discharging;
        b.time_to_empty_s = Some(5400);
        assert_eq!(e.update(&b, t0).0, Some(5400));
    }

    #[test]
    fn estimativa_pela_queda_da_carga() {
        // Bateria que só diz a porcentagem: caiu 3 pontos em 6 minutos (0,5 por min).
        let mut b = Battery::new(60, State::Discharging, Source::Kernel);
        let t0 = Instant::now();
        let mut e = Estimate::default();
        assert_eq!(e.update(&b, t0), (None, None));
        b.percent = 59;
        // Só 2 minutos: ainda cedo.
        assert_eq!(e.update(&b, t0 + Duration::from_secs(120)), (None, None));
        b.percent = 57;
        // 57 pontos a 0,5 por minuto: 114 min.
        assert_eq!(e.update(&b, t0 + Duration::from_secs(360)).0, Some(114 * 60));
        // Carregando, pela energia: de 10 a 12 Wh em 4 min, cheia com 40: 56 min.
        let mut b = Battery::new(25, State::Charging, Source::Kernel);
        b.energy_wh = Some(10.0);
        b.full_wh = Some(40.0);
        let mut e = Estimate::default();
        e.update(&b, t0);
        b.energy_wh = Some(12.0);
        assert_eq!(e.update(&b, t0 + Duration::from_secs(240)).1, Some(56 * 60));
    }
}
