//! Glove OS BSD: the disks of Disk Utility from FreeBSD itself (there is no udisks).
//!
//! The kernel describes every disk, partition table and partition in GEOM
//! (`sysctl kern.geom.confxml`); the `glove-media` helper (root, through sudo without a
//! password for the operator group) says which disks are USB and which filesystem each
//! device holds (fstyp needs to read the device), and mounts, unmounts and ejects the
//! removable ones. The operations that change a disk (gpart, newfs_msdos, mkexfatfs,
//! mkntfs, mke2fs, newfs, fsck…) run as administrator: sudo with the password asked in
//! the Glove password window, kept for a few minutes so one action asks once.

use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use glove_config::discos::{bsd_disk, bsd_media, BSD_MEDIA};
use glove_config::tr;

use crate::udisks::{Block, Drive, Model, Part};

// --- a small XML reader (the GEOM tree has no attributes that matter) ----------------

#[derive(Debug, Default)]
pub struct El {
    pub name: String,
    pub text: String,
    pub kids: Vec<El>,
}

impl El {
    pub fn kid(&self, name: &str) -> Option<&El> {
        self.kids.iter().find(|k| k.name == name)
    }
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a El> + 'a {
        self.kids.iter().filter(move |k| k.name == name)
    }
    /// The text of a child ("" without it).
    pub fn get(&self, name: &str) -> &str {
        self.kid(name).map(|k| k.text.trim()).unwrap_or("")
    }
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// Reads the elements of `xml` under a root without a name.
pub fn parse_xml(xml: &str) -> El {
    let mut stack = vec![El::default()];
    let mut rest = xml;
    while let Some(lt) = rest.find('<') {
        let text = &rest[..lt];
        if !text.trim().is_empty() {
            stack.last_mut().unwrap().text.push_str(&unescape(text));
        }
        rest = &rest[lt..];
        let Some(gt) = rest.find('>') else { break };
        let tag = &rest[1..gt];
        rest = &rest[gt + 1..];
        if tag.starts_with('?') || tag.starts_with('!') {
            continue;
        }
        if let Some(name) = tag.strip_prefix('/') {
            if stack.len() > 1 && stack.last().is_some_and(|e| e.name == name.trim()) {
                let done = stack.pop().unwrap();
                stack.last_mut().unwrap().kids.push(done);
            }
            continue;
        }
        let closed = tag.ends_with('/');
        let name = tag.trim_end_matches('/').split_whitespace().next().unwrap_or("").to_string();
        let el = El { name, ..Default::default() };
        if closed {
            stack.last_mut().unwrap().kids.push(el);
        } else {
            stack.push(el);
        }
    }
    while stack.len() > 1 {
        let done = stack.pop().unwrap();
        stack.last_mut().unwrap().kids.push(done);
    }
    stack.pop().unwrap()
}

// --- what the helper says ------------------------------------------------------------

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Probe {
    /// disk → "usb" / "sdio".
    pub bus: HashMap<String, String>,
    /// device → (fstyp type, label).
    pub fs: HashMap<String, (String, String)>,
    /// md unit → image file.
    pub md: HashMap<String, String>,
}

pub fn parse_probe(text: &str) -> Probe {
    let mut p = Probe::default();
    for l in text.lines() {
        let mut w = l.splitn(4, ' ');
        match (w.next(), w.next(), w.next()) {
            (Some("bus"), Some(d), Some(b)) => {
                p.bus.insert(d.to_string(), b.to_string());
            }
            (Some("fs"), Some(d), Some(t)) => {
                p.fs.insert(d.to_string(), (t.to_string(), w.next().unwrap_or("").to_string()));
            }
            (Some("md"), Some(u), Some(f)) => {
                let file = l.splitn(3, ' ').nth(2).unwrap_or(f);
                p.md.insert(u.to_string(), file.to_string());
            }
            _ => {}
        }
    }
    p
}

/// The probe without the helper (an account outside the operator group): fstyp reads
/// what this account can read.
fn local_probe(xml: &El) -> Probe {
    let mut p = Probe::default();
    for class in xml.all("class") {
        for g in class.all("geom") {
            for pr in g.all("provider") {
                let name = pr.get("name");
                if name.contains('/') {
                    continue;
                }
                // Without the helper, the bus comes from the name: da (USB), SD cards.
                if class.get("name") == "DISK" {
                    if name.starts_with("da") {
                        p.bus.insert(name.to_string(), "usb".into());
                    } else if name.starts_with("mmcsd") || name.starts_with("sdda") {
                        p.bus.insert(name.to_string(), "sdio".into());
                    }
                }
                if let Ok(o) = Command::new("fstyp").arg("-l").arg(format!("/dev/{name}")).stderr(Stdio::null()).output() {
                    let t = String::from_utf8_lossy(&o.stdout).trim().to_string();
                    if o.status.success() && !t.is_empty() {
                        let (ty, label) = t.split_once(' ').unwrap_or((&t, ""));
                        p.fs.insert(name.to_string(), (ty.to_string(), label.to_string()));
                    }
                }
            }
        }
    }
    p
}

/// fstyp's name → the name Disk Utility uses (the same as on Linux).
pub fn fs_kind(t: &str) -> &str {
    match t {
        "msdosfs" => "vfat",
        "ext2fs" => "ext4",
        "cd9660" => "iso9660",
        o => o,
    }
}

// --- the model -----------------------------------------------------------------------

/// "/dev/gpt/efiboot0" → "vtbd0p1": the GEOM LABEL names of each device.
fn labels(xml: &El) -> HashMap<String, String> {
    let mut m = HashMap::new();
    for class in xml.all("class").filter(|c| c.get("name") == "LABEL") {
        for g in class.all("geom") {
            for pr in g.all("provider") {
                m.insert(pr.get("name").to_string(), g.get("name").to_string());
            }
        }
    }
    m
}

/// device → its mount points, from the mount table (labels turned into devices).
pub fn parse_mount_p(text: &str, labels: &HashMap<String, String>) -> HashMap<String, Vec<String>> {
    let mut m: HashMap<String, Vec<String>> = HashMap::new();
    for l in text.lines() {
        let mut w = l.split_whitespace();
        let (Some(dev), Some(at)) = (w.next(), w.next()) else { continue };
        let Some(dev) = dev.strip_prefix("/dev/") else { continue };
        let dev = labels.get(dev).cloned().unwrap_or_else(|| dev.to_string());
        m.entry(dev).or_default().push(at.replace("\\040", " "));
    }
    m
}

/// Disks that come and go (USB, cards, discs); the others are inside the computer.
pub fn removable_name(name: &str) -> bool {
    ["da", "mmcsd", "sdda", "cd"].iter().any(|p| name.strip_prefix(p).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit())))
}

/// MBR types come as decimal numbers ("12"); Disk Utility uses "0x0c".
fn ptype_of(scheme: &str, raw: &str) -> String {
    if scheme == "MBR" {
        raw.parse::<u32>().map(|n| format!("0x{n:02x}")).unwrap_or_else(|_| raw.to_string())
    } else {
        raw.to_ascii_lowercase()
    }
}

/// The open count of a provider ("r1w1e1" → e = 1): something holds it (a ZFS pool, the
/// swap, a mounted filesystem).
fn exclusive(mode: &str) -> bool {
    mode.rsplit_once('e').is_some_and(|(_, n)| n.parse::<u32>().unwrap_or(0) > 0)
}

const MOUNTABLE: [&str; 7] = ["vfat", "exfat", "ntfs", "ext4", "ufs", "iso9660", "udf"];

pub fn model_from(xml: &El, probe: &Probe, mounts: &HashMap<String, Vec<String>>) -> Model {
    let mut m = Model::default();
    let mut parts: HashMap<String, (String, String, &El)> = HashMap::new(); // dev → (disk, scheme, provider)
    let mut tables: HashMap<String, String> = HashMap::new(); // disk → scheme
    for class in xml.all("class").filter(|c| c.get("name") == "PART") {
        for g in class.all("geom") {
            let scheme = g.kid("config").map(|c| c.get("scheme")).unwrap_or("").to_string();
            if scheme != "GPT" && scheme != "MBR" {
                continue;
            }
            tables.insert(g.get("name").to_string(), scheme.clone());
            for pr in g.all("provider") {
                parts.insert(pr.get("name").to_string(), (g.get("name").to_string(), scheme.clone(), pr));
            }
        }
    }
    // `mode`: the open count, only for devices without partitions (a disk is open while
    // one of its partitions is mounted).
    let block = |name: &str, size: u64, drive: &str, mode: &str| -> Block {
        let (t, label) = probe.fs.get(name).cloned().unwrap_or_default();
        let fstype = fs_kind(&t).to_string();
        let at = mounts.get(name).cloned().unwrap_or_default();
        let in_media = at.iter().any(|a| a.starts_with("/media/"));
        let system = (exclusive(mode) && !in_media) || at.iter().any(|a| !a.starts_with("/media/") && !a.starts_with("/tmp/"));
        Block {
            path: format!("/dev/{name}"),
            device: format!("/dev/{name}"),
            size,
            drive: drive.to_string(),
            usage: if MOUNTABLE.contains(&fstype.as_str()) { "filesystem".into() } else if fstype.is_empty() { String::new() } else { "other".into() },
            mounts: MOUNTABLE.contains(&fstype.as_str()).then_some(at),
            fstype,
            label,
            system,
            read_only: name.starts_with("cd"),
            ..Default::default()
        }
    };
    for class in xml.all("class") {
        let cname = class.get("name");
        if cname != "DISK" && cname != "MD" {
            continue;
        }
        for g in class.all("geom") {
            for pr in g.all("provider") {
                let name = pr.get("name");
                let size = pr.get("mediasize").parse().unwrap_or(0);
                let cfg = pr.kid("config");
                let drive = if cname == "DISK" {
                    let path = format!("/dev/{name}");
                    let removable = removable_name(name);
                    let rot = cfg.map(|c| c.get("rotationrate")).unwrap_or("");
                    m.drives.push(Drive {
                        path: path.clone(),
                        model: cfg.map(|c| c.get("descr")).unwrap_or("").to_string(),
                        serial: cfg.map(|c| c.get("ident")).unwrap_or("").to_string(),
                        size,
                        removable,
                        ejectable: removable,
                        can_power_off: false,
                        bus: probe.bus.get(name).cloned().unwrap_or_default(),
                        rotation: if rot == "0" { 0 } else { rot.parse().unwrap_or(-1) },
                        optical: name.starts_with("cd"),
                        ..Default::default()
                    });
                    path
                } else {
                    String::new()
                };
                let mode = if tables.contains_key(name) { "" } else { pr.get("mode") };
                let mut b = block(name, size, &drive, mode);
                if let Some(s) = tables.get(name) {
                    b.table = Some(if s == "GPT" { "gpt" } else { "dos" }.into());
                    b.mounts = None;
                    b.usage = String::new();
                }
                if cname == "MD" {
                    b.loop_file = Some(probe.md.get(name).cloned().unwrap_or_default());
                }
                m.blocks.push(b);
            }
        }
    }
    let mut names: Vec<&String> = parts.keys().collect();
    names.sort();
    for name in names {
        let (disk, scheme, pr) = &parts[name];
        let cfg = pr.kid("config");
        let get = |k: &str| cfg.map(|c| c.get(k)).unwrap_or("").to_string();
        let drive = m.blocks.iter().find(|b| b.device == format!("/dev/{disk}")).map(|b| b.drive.clone()).unwrap_or_default();
        let mut b = block(name, pr.get("mediasize").parse().unwrap_or(0), &drive, pr.get("mode"));
        let ptype = ptype_of(scheme, &get("rawtype"));
        let t = get("type");
        if t.ends_with("-swap") {
            b.fstype = "swap".into();
            b.usage = "other".into();
        } else if t == "freebsd-zfs" && b.fstype.is_empty() {
            b.fstype = "zfs".into();
            b.usage = "other".into();
        }
        if b.fstype == "zfs" {
            b.mounts = None;
        }
        b.part = Some(Part { number: get("index").parse().unwrap_or(0), offset: get("offset").parse().unwrap_or(0), ptype, name: get("label"), table: format!("/dev/{disk}"), ..Default::default() });
        m.blocks.push(b);
    }
    // A disk with a partition the system uses is the system's.
    let busy: Vec<String> = m.blocks.iter().filter(|b| b.system).filter_map(|b| b.part.as_ref().map(|p| p.table.clone())).collect();
    for b in m.blocks.iter_mut() {
        if busy.contains(&b.path) {
            b.system = true;
        }
    }
    m.drives.sort_by(|a, b| (a.removable, &a.path).cmp(&(b.removable, &b.path)));
    m.blocks.sort_by(|a, b| natural(&a.device).cmp(&natural(&b.device)));
    m
}

/// "/dev/da0p10" after "/dev/da0p9".
fn natural(s: &str) -> (String, u64) {
    let digits = s.chars().rev().take_while(|c| c.is_ascii_digit()).count();
    let (a, n) = s.split_at(s.len() - digits);
    (a.to_string(), n.parse().unwrap_or(0))
}

/// Bumped after every operation: the probe is read again (a new filesystem has no new
/// device for the cache to notice).
static GENERATION: AtomicU64 = AtomicU64::new(0);
static PROBE: Mutex<Option<(String, Probe)>> = Mutex::new(None);

fn output(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd).args(args).stderr(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// The mounts as "device mountpoint type" lines (spaces as \040).
fn mount_table() -> String {
    #[cfg(target_os = "freebsd")]
    return glove_config::discos::bsd_mounts();
    #[allow(unreachable_code)]
    output("mount", &["-p"])
}

/// One reading of the disks.
pub fn read() -> Result<Model, String> {
    let raw = output("sysctl", &["-b", "kern.geom.confxml"]);
    let raw = raw.trim_end_matches('\0');
    if raw.is_empty() {
        return Err(tr!("O sistema não descreveu os discos (kern.geom.confxml).").into());
    }
    let xml = parse_xml(raw);
    let xml = xml.kid("mesh").unwrap_or(&xml);
    let mount_p = mount_table();
    // The helper runs again only when a device, a mount or an operation changed: sudo
    // writes each run to the system log.
    let devices: Vec<&str> = xml.all("class").flat_map(|c| c.all("geom")).flat_map(|g| g.all("provider")).map(|p| p.get("name")).collect();
    let key = format!("{}|{}|{}", GENERATION.load(Ordering::Relaxed), devices.join(","), mount_p);
    let mut cache = PROBE.lock().map_err(|e| e.to_string())?;
    let probe = match cache.as_ref() {
        Some((k, p)) if *k == key => p.clone(),
        _ => {
            let p = bsd_media(&["probe"]).map(|t| parse_probe(&t)).unwrap_or_else(|_| local_probe(xml));
            *cache = Some((key, p.clone()));
            p
        }
    };
    drop(cache);
    let mut m = model_from(xml, &probe, &parse_mount_p(&mount_p, &labels(xml)));
    for d in m.drives.iter_mut() {
        d.health = health(dev(&d.path)).0;
    }
    Ok(m)
}

// --- disk health (SMART) -------------------------------------------------------------

/// Disks smartctl reads: SATA (ada), SCSI/USB (da) and NVMe (nda, nvd).
pub fn smart_name(name: &str) -> bool {
    ["ada", "da", "nda", "nvd"].iter().any(|p| name.strip_prefix(p).is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_digit())))
}

type Wear = Option<(u8, u8)>;
/// disk → (when read, health, NVMe wear). Read again after 30 minutes (udisks does the
/// same), every 20 seconds while a self-test runs, and right after one starts.
static HEALTH: Mutex<Option<HashMap<String, (Instant, Option<crate::udisks::Health>, Wear)>>> = Mutex::new(None);

fn health(name: &str) -> (Option<crate::udisks::Health>, Wear) {
    if !smart_name(name) {
        return (None, None);
    }
    let Ok(mut cache) = HEALTH.lock() else { return (None, None) };
    let cache = cache.get_or_insert_with(HashMap::new);
    if let Some((t, h, w)) = cache.get(name) {
        let running = h.as_ref().is_some_and(|h| h.selftest == "inprogress");
        if t.elapsed() < if running { Duration::from_secs(20) } else { Duration::from_secs(1800) } {
            return (h.clone(), *w);
        }
    }
    let (h, w) = bsd_media(&["smart", name]).ok().and_then(|j| parse_smart(&j)).map(|(h, w)| (Some(h), w)).unwrap_or((None, None));
    cache.insert(name.to_string(), (Instant::now(), h.clone(), w));
    (h, w)
}

/// Forgets the health read of `drive` ("/dev/ada0"): the next reading asks smartctl.
pub fn smart_update(drive: &str) {
    if let Ok(mut c) = HEALTH.lock() {
        if let Some(c) = c.as_mut() {
            c.remove(dev(drive));
        }
    }
}

pub fn nvme_wear(drive: &str) -> Option<(u8, u8)> {
    health(dev(drive)).1
}

pub fn selftest(drive: &str) -> Result<(), String> {
    let r = bsd_media(&["smart-test", dev(drive)]).map(|_| ()).map_err(|e| explain(&e));
    smart_update(drive);
    r
}

/// The self-test result as udisks names it.
fn ata_selftest(code: u64) -> &'static str {
    match code {
        0 => "success",
        1 => "aborted",
        2 => "interrupted",
        3 => "fatal",
        5 => "error_electrical",
        6 => "error_servo",
        7 => "error_read",
        8 => "error_handling",
        15 => "inprogress",
        _ => "error_unknown",
    }
}

fn nvme_selftest(code: u64) -> &'static str {
    match code {
        0 => "success",
        5 => "fatal",
        6 | 7 => "error_unknown",
        _ => "aborted",
    }
}

/// smartctl's JSON (`smartctl -j -a`) → the health of Disk Utility, and the NVMe wear
/// (% of the life used, % of spare left). None when the disk has no SMART.
pub fn parse_smart(json: &str) -> Option<(crate::udisks::Health, Wear)> {
    use serde_json::Value;
    let j: Value = serde_json::from_str(json).ok()?;
    let passed = j.pointer("/smart_status/passed")?.as_bool()?;
    let u = |p: &str| j.pointer(p).and_then(Value::as_u64);
    let temp_c = u("/temperature/current").filter(|t| *t > 0).map(|t| t as f64);
    let power_on_hours = u("/power_on_time/hours");
    let mut h = crate::udisks::Health { supported: true, failing: !passed, temp_c, power_on_hours, selftest_remaining: -1, ..Default::default() };
    if let Some(n) = j.get("nvme_smart_health_information_log") {
        h.nvme = true;
        let cw = n.get("critical_warning").and_then(Value::as_u64).unwrap_or(0);
        const BITS: [&str; 6] = ["spare", "temperature", "degraded", "readonly", "volatile_mem", "pmr_readonly"];
        h.warnings = BITS.iter().enumerate().filter(|(i, _)| cw & (1 << i) != 0).map(|(_, w)| w.to_string()).collect();
        h.failing |= cw != 0;
        let log = j.get("nvme_self_test_log");
        let op = log.and_then(|l| l.pointer("/current_self_test_operation/value")).and_then(Value::as_u64).unwrap_or(0);
        if op != 0 {
            h.selftest = "inprogress".into();
            let done = log.and_then(|l| l.get("current_self_test_completion_percent")).and_then(Value::as_i64).unwrap_or(0);
            h.selftest_remaining = (100 - done) as i32;
        } else if let Some(r) = log.and_then(|l| l.pointer("/table/0/self_test_result/value")).and_then(Value::as_u64) {
            h.selftest = nvme_selftest(r).into();
        }
        let wear = Some((n.get("percentage_used").and_then(Value::as_u64).unwrap_or(0).min(255) as u8, n.get("available_spare").and_then(Value::as_u64).unwrap_or(0).min(255) as u8));
        return Some((h, wear));
    }
    if !j.pointer("/smart_support/available").and_then(Value::as_bool).unwrap_or(false) {
        return None;
    }
    let attrs = j.pointer("/ata_smart_attributes/table").and_then(Value::as_array).cloned().unwrap_or_default();
    h.attrs_failing = attrs.iter().filter(|a| a.get("when_failed").and_then(Value::as_str) == Some("now")).count() as i32;
    // Bad sectors: reallocated (5) and waiting to be (197), as udisks counts them.
    let raw = |id: u64| attrs.iter().find(|a| a.get("id").and_then(Value::as_u64) == Some(id)).and_then(|a| a.pointer("/raw/value")).and_then(Value::as_i64);
    h.bad_sectors = match (raw(5), raw(197)) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(0) + b.unwrap_or(0)),
    };
    if let Some(v) = u("/ata_smart_data/self_test/status/value") {
        h.selftest = ata_selftest(v >> 4).into();
        if v >> 4 == 15 {
            h.selftest_remaining = ((v & 15) * 10) as i32;
        }
    }
    Some((h, None))
}

// --- administrator -------------------------------------------------------------------

/// The password, kept for a few minutes: one action (format, then mount) asks once.
static PASSWORD: Mutex<Option<(String, Instant)>> = Mutex::new(None);
const KEEP: Duration = Duration::from_secs(300);

pub struct Out {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

fn out(o: std::process::Output) -> Out {
    Out { ok: o.status.success(), stdout: String::from_utf8_lossy(&o.stdout).into_owned(), stderr: String::from_utf8_lossy(&o.stderr).into_owned() }
}

fn denied() -> String {
    tr!("A permissão de administrador não foi dada.").into()
}

/// Runs `args` as root: without a password when sudo allows, otherwise with the
/// password of the Glove window. Err only when it did not run (no permission).
pub fn admin(args: &[&str]) -> Result<Out, String> {
    GENERATION.fetch_add(1, Ordering::Relaxed);
    let o = Command::new("sudo").arg("-n").args(args).env("LC_ALL", "C").stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    let o = out(o);
    if !o.stderr.contains("a password is required") {
        if o.stderr.contains("not in the sudoers") || o.stderr.contains("not allowed to") {
            return Err(tr!("Só uma conta de administrador pode mudar os discos.").into());
        }
        return Ok(o);
    }
    for attempt in 0..2 {
        let pass = match PASSWORD.lock().ok().and_then(|p| p.clone()).filter(|(_, t)| t.elapsed() < KEEP) {
            Some((p, _)) if attempt == 0 => p,
            _ => ask()?,
        };
        let mut c = Command::new("sudo").args(["-S", "-k", "-p", ""]).args(args).env("LC_ALL", "C").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        if let Some(mut i) = c.stdin.take() {
            use std::io::Write;
            let _ = writeln!(i, "{pass}");
        }
        let o = out(c.wait_with_output().map_err(|e| e.to_string())?);
        if o.stderr.contains("incorrect password") || o.stderr.contains("Sorry, try again") {
            if let Ok(mut p) = PASSWORD.lock() {
                *p = None;
            }
            continue;
        }
        if let Ok(mut p) = PASSWORD.lock() {
            *p = Some((pass, Instant::now()));
        }
        return Ok(o);
    }
    Err(denied())
}

/// The Glove password window (glove-auth), waited for in this thread (the operations run
/// outside the window's thread).
fn ask() -> Result<String, String> {
    use glove_config::senha::{Pedido, Resposta};
    let mut p = Pedido::novo(&tr!("Mudar os discos (Utilitário de Disco).")).ok_or_else(denied)?;
    loop {
        match p.resposta() {
            Resposta::Esperando => std::thread::sleep(Duration::from_millis(50)),
            Resposta::Cancelado => return Err(denied()),
            Resposta::Senha(s) => return Ok(s),
        }
    }
}

/// A shell script as root; Err with its last error line when it fails.
fn admin_sh(script: &str) -> Result<String, String> {
    let o = admin(&["/bin/sh", "-c", script])?;
    if o.ok {
        Ok(o.stdout.trim().to_string())
    } else {
        Err(explain(&o.stderr))
    }
}

/// The helper's (English) errors in the person's words.
pub fn explain(e: &str) -> String {
    let last = e.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    if last.contains("busy") {
        return tr!("O disco está em uso: feche os arquivos e programas que usam ele e tente de novo.").into();
    }
    if last.contains("the system uses this disk") {
        return tr!("O sistema usa este disco.").into();
    }
    if last.contains("self-tests not supported") {
        return tr!("Este disco não tem o teste próprio.").into();
    }
    if last.contains("no filesystem that Glove knows") {
        return tr!("Este volume não tem um sistema de arquivos que o Glove saiba montar.").into();
    }
    last.to_string()
}

/// For a shell script: 'it''s' quoting.
pub fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn dev(block: &str) -> &str {
    block.trim_start_matches("/dev/")
}

/// "da0p2" → ("da0", 2).
pub fn part_of(block: &str) -> Option<(String, u32)> {
    let name = dev(block);
    let disk = bsd_disk(name);
    let rest = name.strip_prefix(&disk)?;
    let n = rest.trim_start_matches(['p', 's']).trim_end_matches(|c: char| c.is_ascii_lowercase());
    Some((disk, n.parse().ok()?))
}

fn mine() -> (u32, u32) {
    unsafe { (libc::getuid(), libc::getgid()) }
}

// --- operations ----------------------------------------------------------------------

/// Removable devices go through the helper without a password; internal disks and
/// images, as administrator.
fn media(args: &[&str], block: &str) -> Result<String, String> {
    if removable_name(dev(block)) {
        GENERATION.fetch_add(1, Ordering::Relaxed);
        return bsd_media(args).map_err(|e| explain(&e));
    }
    let mut all = vec!["env", "GLOVE_MEDIA_ANY=1", BSD_MEDIA];
    all.extend_from_slice(args);
    let o = admin(&all)?;
    if o.ok { Ok(o.stdout.trim().to_string()) } else { Err(explain(&o.stderr)) }
}

/// The folder is the helper's last line (FUSE mounts may print a banner first).
fn last_line(s: String) -> String {
    s.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string()
}

pub fn mount(block: &str) -> Result<String, String> {
    media(&["mount", dev(block)], block).map(last_line)
}

pub fn mount_quiet(block: &str) -> Result<String, String> {
    media(&["mount", dev(block), "ro"], block).map(last_line)
}

pub fn unmount(block: &str) -> Result<(), String> {
    media(&["unmount", dev(block)], block).map(|_| ())
}

pub fn eject(drive: &str) -> Result<(), String> {
    media(&["eject", dev(drive)], drive).map(|_| ())
}

/// Formats: "gpt"/"dos" (a new table), "empty", or a filesystem on the device.
pub fn format(block: &str, kind: &str, label: &str, zero: bool) -> Result<(), String> {
    let d = dev(block);
    let path = format!("/dev/{d}");
    let (uid, gid) = mine();
    let mut s = String::from("set -e\n");
    if zero {
        s += &format!("dd if=/dev/zero of={path} bs=1m 2>/dev/null || true\n");
    }
    let wipe = format!("gpart destroy -F {d} >/dev/null 2>&1 || true\ndd if=/dev/zero of={path} bs=1m count=2 2>/dev/null || true\n");
    let l = quote(label);
    let has = !label.is_empty();
    s += &match kind {
        "gpt" => format!("{wipe}gpart create -s GPT {d}\n"),
        "dos" => format!("{wipe}gpart create -s MBR {d}\n"),
        "empty" => wipe,
        "vfat" => format!("newfs_msdos {} {path} >/dev/null\n", if has { format!("-L {l}") } else { String::new() }),
        "exfat" => format!("mkexfatfs {} {path} >/dev/null\n", if has { format!("-n {l}") } else { String::new() }),
        "ntfs" => format!("mkntfs -Q -F {} {path} >/dev/null\n", if has { format!("-L {l}") } else { String::new() }),
        "ext4" => format!("mke2fs -F -q -t ext4 -E root_owner={uid}:{gid} {} {path}\n", if has { format!("-L {l}") } else { String::new() }),
        "ufs" => {
            let ufs: String = label.chars().filter(|c| c.is_ascii_alphanumeric() || "_-.".contains(*c)).collect();
            format!("newfs -U {} {path} >/dev/null\nm=$(mktemp -d)\nmount -t ufs {path} \"$m\"\nchown {uid}:{gid} \"$m\"\numount \"$m\"\nrmdir \"$m\"\n", if ufs.is_empty() { String::new() } else { format!("-L {ufs}") })
        }
        other => return Err(tr!("O Glove OS BSD não formata em {}.", crate::udisks::fs_name(other))),
    };
    admin_sh(&s).map(|_| ())
}

/// gpart's type: "!<guid>" (GPT) or "!<decimal>" (MBR, from "0x0c").
pub fn gpart_type(ptype: &str) -> String {
    match ptype.strip_prefix("0x") {
        Some(h) => format!("!{}", u32::from_str_radix(h, 16).unwrap_or(0)),
        None => format!("!{ptype}"),
    }
}

fn sector_size(disk: &str) -> u64 {
    let raw = output("sysctl", &["-b", "kern.geom.confxml"]);
    let xml = parse_xml(raw.trim_end_matches('\0'));
    let xml = xml.kid("mesh").unwrap_or(&xml);
    xml.all("class").flat_map(|c| c.all("geom")).flat_map(|g| g.all("provider")).find(|p| p.get("name") == disk).and_then(|p| p.get("sectorsize").parse().ok()).unwrap_or(512)
}

pub fn create_partition(table: &str, offset: u64, size: u64, ptype: &str, fs: &str, label: &str) -> Result<String, String> {
    let d = dev(table);
    let ss = sector_size(d).max(1);
    let mut args = vec!["gpart".to_string(), "add".into(), "-t".into(), gpart_type(ptype), "-a".into(), "1m".into()];
    if offset > 0 {
        args.extend(["-b".into(), (offset / ss).to_string()]);
    }
    if size > 0 {
        args.extend(["-s".into(), (size / ss).to_string()]);
    }
    args.push(d.to_string());
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let o = admin(&a)?;
    if !o.ok {
        return Err(explain(&o.stderr));
    }
    // "da0p1 added"
    let part = o.stdout.split_whitespace().next().unwrap_or("").to_string();
    if part.is_empty() {
        return Err(explain(&o.stderr));
    }
    let path = format!("/dev/{part}");
    wait_device(&path);
    if !fs.is_empty() && fs != "empty" {
        format(&path, fs, label, false)?;
    }
    Ok(path)
}

fn wait_device(path: &str) {
    for _ in 0..50 {
        if std::path::Path::new(path).exists() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn gpart_on(block: &str, args: &[&str]) -> Result<(), String> {
    let (disk, n) = part_of(block).ok_or_else(|| tr!("Isto não é uma partição.").to_string())?;
    let n = n.to_string();
    let mut all = vec!["gpart"];
    all.extend_from_slice(args);
    all.extend(["-i", &n, &disk]);
    let o = admin(&all)?;
    if o.ok { Ok(()) } else { Err(explain(&o.stderr)) }
}

pub fn delete_partition(block: &str) -> Result<(), String> {
    gpart_on(block, &["delete"])
}

pub fn set_partition_type(block: &str, ptype: &str) -> Result<(), String> {
    gpart_on(block, &["modify", "-t", &gpart_type(ptype)])
}

pub fn set_partition_name(block: &str, name: &str) -> Result<(), String> {
    gpart_on(block, &["modify", "-l", name])
}

pub fn set_label(block: &str, label: &str) -> Result<(), String> {
    let p = format!("/dev/{}", dev(block));
    let l = quote(label);
    admin_sh(&format!(
        "case $(fstyp {p}) in\n\
         msdosfs) MTOOLS_SKIP_CHECK=1 mlabel -i {p} ::{l} ;;\n\
         exfat) exfatlabel {p} {l} ;;\n\
         ntfs) ntfslabel {p} {l} ;;\n\
         ext2fs) e2label {p} {l} ;;\n\
         ufs) tunefs -L {l} {p} ;;\n\
         *) echo 'unknown filesystem' >&2; exit 1 ;;\n\
         esac"
    ))
    .map(|_| ())
}

/// Ok(true) = no problems (or repaired, with `repair`).
pub fn check(block: &str, repair: bool) -> Result<bool, String> {
    let p = format!("/dev/{}", dev(block));
    let (n, y) = if repair { ("", "-y") } else { ("-n", "-n") };
    let s = format!(
        "t=$(fstyp {p})\n\
         case $t in\n\
         msdosfs) fsck_msdosfs {y} {p} ;;\n\
         exfat) exfatfsck {y} {p} ;;\n\
         ntfs) ntfsfix {n} {p} ;;\n\
         ext2fs) e2fsck -f {} {p}; r=$?; [ $r -eq 1 ] && exit 0; exit $r ;;\n\
         ufs) fsck_ffs {y} {p} ;;\n\
         *) echo 'unknown filesystem' >&2; exit 2 ;;\n\
         esac",
        if repair { "-p" } else { "-n" }
    );
    let o = admin(&["/bin/sh", "-c", &s])?;
    if o.stderr.contains("unknown filesystem") {
        return Err(tr!("O Glove OS BSD não sabe verificar este sistema de arquivos.").into());
    }
    Ok(o.ok)
}

/// (can grow, can shrink, mounted).
pub fn can_resize(fs: &str) -> (bool, bool, bool) {
    match fs {
        "ufs" => (true, false, false),
        "ext4" | "ntfs" => (true, true, false),
        _ => (false, false, false),
    }
}

pub fn resize_partition(block: &str, size: u64) -> Result<(), String> {
    let (disk, _) = part_of(block).ok_or_else(|| tr!("Isto não é uma partição.").to_string())?;
    let s = (size / sector_size(&disk).max(1)).to_string();
    gpart_on(block, &["resize", "-s", &s])
}

/// 0 = fill the partition.
pub fn resize_fs(block: &str, size: u64) -> Result<(), String> {
    let p = format!("/dev/{}", dev(block));
    let kib = size / 1024;
    let (ext, ntfs) = if size == 0 { (String::new(), String::new()) } else { (format!("{kib}K"), format!("-s {size}")) };
    admin_sh(&format!(
        "case $(fstyp {p}) in\n\
         ufs) growfs -y {p} >/dev/null ;;\n\
         ext2fs) e2fsck -f -p {p} >/dev/null; resize2fs {p} {ext} >/dev/null ;;\n\
         ntfs) echo y | ntfsresize -f {ntfs} {p} >/dev/null ;;\n\
         *) echo 'unknown filesystem' >&2; exit 1 ;;\n\
         esac"
    ))
    .map(|_| ())
}

/// An image file as a disk (read-only): "/dev/md0".
pub fn loop_setup(file: &std::path::Path) -> Result<String, String> {
    let f = file.to_str().ok_or_else(|| tr!("O nome do arquivo não é válido.").to_string())?;
    let o = admin(&["mdconfig", "-a", "-t", "vnode", "-o", "readonly", "-f", f])?;
    if !o.ok {
        return Err(explain(&o.stderr));
    }
    let path = format!("/dev/{}", o.stdout.trim());
    wait_device(&path);
    Ok(path)
}

pub fn loop_delete(block: &str) -> Result<(), String> {
    let o = admin(&["mdconfig", "-d", "-u", dev(block)])?;
    if o.ok { Ok(()) } else { Err(explain(&o.stderr)) }
}

/// Waits for a filesystem on the device (right after formatting or attaching an image).
pub fn wait_fs(block: &str) -> Result<(), String> {
    let name = dev(block).to_string();
    for k in 0..50 {
        let direct = Command::new("fstyp").arg(block).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        if direct || (k % 5 == 4 && bsd_media(&["probe"]).is_ok_and(|t| parse_probe(&t).fs.contains_key(&name))) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err(tr!("O sistema de arquivos não apareceu a tempo.").into())
}

/// The device for writing a whole image; a disk the account cannot write becomes its
/// own for the open (an administrator action), then goes back to root.
pub fn open_for_restore(block: &str) -> Result<std::fs::File, String> {
    let p = format!("/dev/{}", dev(block));
    // USB drives and discs: the operator group writes them (devfs.rules of Glove).
    if let Ok(f) = std::fs::OpenOptions::new().write(true).open(&p) {
        return Ok(f);
    }
    let (uid, _) = mine();
    admin_sh(&format!("chown {uid} {p}"))?;
    let f = std::fs::OpenOptions::new().write(true).open(&p).map_err(|e| e.to_string());
    let _ = admin_sh(&format!("chown root {p}"));
    f
}

/// The device for reading (the operator group reads disks; otherwise as administrator).
pub fn open_for_backup(block: &str) -> Result<std::fs::File, String> {
    let p = format!("/dev/{}", dev(block));
    if let Ok(f) = std::fs::File::open(&p) {
        return Ok(f);
    }
    let (uid, _) = mine();
    admin_sh(&format!("chown {uid} {p}"))?;
    let f = std::fs::File::open(&p).map_err(|e| e.to_string());
    let _ = admin_sh(&format!("chown root {p}"));
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0"?>
<mesh>
 <class id="1"><name>DISK</name>
  <geom id="2"><class ref="1"/><name>da0</name><rank>1</rank><config></config>
   <provider id="3"><geom ref="2"/><mode>r0w0e0</mode><name>da0</name><mediasize>268435456</mediasize><sectorsize>512</sectorsize>
    <config><rotationrate>unknown</rotationrate><ident>1-0000</ident><descr>SanDisk Cruzer &amp; Co</descr></config></provider>
  </geom>
  <geom id="4"><class ref="1"/><name>vtbd0</name><config></config>
   <provider id="5"><geom ref="4"/><mode>r2w2e5</mode><name>vtbd0</name><mediasize>64424509440</mediasize><sectorsize>512</sectorsize>
    <config><rotationrate>0</rotationrate><ident/><descr></descr></config></provider>
  </geom>
 </class>
 <class id="6"><name>PART</name>
  <geom id="7"><class ref="6"/><name>da0</name><config><scheme>GPT</scheme></config>
   <provider id="8"><geom ref="7"/><mode>r1w1e1</mode><name>da0p1</name><mediasize>268394496</mediasize>
    <config><index>1</index><type>ms-basic-data</type><offset>1048576</offset><label/><rawtype>EBD0A0A2-B9E5-4433-87C0-68B6B72699C7</rawtype></config></provider>
  </geom>
  <geom id="9"><class ref="6"/><name>vtbd0</name><config><scheme>GPT</scheme></config>
   <provider id="10"><geom ref="9"/><mode>r1w1e1</mode><name>vtbd0p5</name><mediasize>63315411968</mediasize>
    <config><index>5</index><type>freebsd-zfs</type><offset>1109076992</offset><label>rootfs</label><rawtype>516e7cba-6ecf-11d6-8ff8-00022d09712b</rawtype></config></provider>
   <provider id="11"><geom ref="9"/><mode>r0w0e0</mode><name>vtbd0p1</name><mediasize>272629760</mediasize>
    <config><index>1</index><type>efi</type><offset>20480</offset><label>efiboot0</label><rawtype>c12a7328-f81f-11d2-ba4b-00a0c93ec93b</rawtype></config></provider>
  </geom>
 </class>
 <class id="12"><name>LABEL</name>
  <geom id="13"><class ref="12"/><name>vtbd0p1</name>
   <provider id="14"><geom ref="13"/><mode>r0w0e0</mode><name>gpt/efiboot0</name><mediasize>272629760</mediasize></provider>
  </geom>
 </class>
</mesh>
"#;

    #[test]
    fn le_os_discos_do_geom() {
        let x = parse_xml(XML);
        let x = x.kid("mesh").unwrap();
        let probe = parse_probe("bus da0 usb\nfs da0p1 msdosfs PENDRIVE 2\nfs vtbd0p1 msdosfs EFISYS\n");
        assert_eq!(probe.fs["da0p1"], ("msdosfs".into(), "PENDRIVE 2".into()));
        let mounts = parse_mount_p("zroot/ROOT/default\t/\tzfs rw 0 0\n/dev/gpt/efiboot0 /boot/efi msdosfs rw 2 2\n/dev/da0p1 /media/glove/PENDRIVE\\0402 msdosfs rw 0 0\n", &labels(x));
        assert_eq!(mounts["vtbd0p1"], vec!["/boot/efi"]);
        let m = model_from(x, &probe, &mounts);
        assert_eq!(m.drives.len(), 2);
        // Internal first, then the removable.
        assert_eq!(m.drives[1].path, "/dev/da0");
        assert!(m.drives[1].removable && m.drives[1].ejectable);
        assert_eq!(m.drives[1].bus, "usb");
        assert_eq!(m.drives[1].model, "SanDisk Cruzer & Co");
        assert_eq!(m.drives[0].rotation, 0);
        let stick = &m.blocks[m.block("/dev/da0p1").unwrap()];
        assert_eq!(stick.fstype, "vfat");
        assert_eq!(stick.label, "PENDRIVE 2");
        assert_eq!(stick.mounted(), Some("/media/glove/PENDRIVE 2"));
        assert!(!stick.system, "mounted in /media is not the system's");
        assert_eq!(stick.part.as_ref().unwrap().ptype, "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7");
        assert_eq!(stick.part.as_ref().unwrap().table, "/dev/da0");
        let disk = &m.blocks[m.block("/dev/da0").unwrap()];
        assert_eq!(disk.table.as_deref(), Some("gpt"));
        assert!(!disk.system);
        let zfs = &m.blocks[m.block("/dev/vtbd0p5").unwrap()];
        assert_eq!(zfs.fstype, "zfs");
        assert!(zfs.system && zfs.mounts.is_none());
        assert!(m.blocks[m.block("/dev/vtbd0").unwrap()].system);
        // The disk list and its map work as with udisks.
        let disks = m.disks();
        assert_eq!(disks.len(), 2);
        assert_eq!(m.parts_of(m.block("/dev/vtbd0").unwrap()).len(), 2);
    }

    #[test]
    fn saude_do_disco() {
        let ata = r#"{"smart_support":{"available":true,"enabled":true},"smart_status":{"passed":true},
            "temperature":{"current":31},"power_on_time":{"hours":1200},
            "ata_smart_data":{"self_test":{"status":{"value":249}}},
            "ata_smart_attributes":{"table":[{"id":5,"when_failed":"","raw":{"value":3}},{"id":197,"when_failed":"now","raw":{"value":1}},{"id":9,"when_failed":"","raw":{"value":1200}}]}}"#;
        let (h, w) = parse_smart(ata).unwrap();
        assert!(!h.failing && !h.nvme && w.is_none());
        assert_eq!((h.temp_c, h.power_on_hours, h.bad_sectors, h.attrs_failing), (Some(31.0), Some(1200), Some(4), 1));
        assert_eq!((h.selftest.as_str(), h.selftest_remaining), ("inprogress", 90));
        let nvme = r#"{"smart_support":{"available":true},"smart_status":{"passed":true,"nvme":{"value":0}},
            "temperature":{"current":50},"power_on_time":{"hours":7},
            "nvme_smart_health_information_log":{"critical_warning":5,"available_spare":97,"percentage_used":12},
            "nvme_self_test_log":{"current_self_test_operation":{"value":0},"table":[{"self_test_result":{"value":0}}]}}"#;
        let (h, w) = parse_smart(nvme).unwrap();
        assert!(h.nvme && h.failing);
        assert_eq!(h.warnings, vec!["spare", "degraded"]);
        assert_eq!(h.selftest, "success");
        assert_eq!(w, Some((12, 97)));
        // A disk without SMART (USB stick) and smartctl's error.
        assert!(parse_smart(r#"{"smart_support":{"available":false},"smart_status":{"passed":true}}"#).is_none());
        assert!(parse_smart(r#"{"smartctl":{"exit_status":2}}"#).is_none());
        assert_eq!(explain("self-tests not supported\n"), tr!("Este disco não tem o teste próprio."));
        assert!(smart_name("ada0") && smart_name("nda12") && smart_name("da1") && !smart_name("da0p1") && !smart_name("vtbd0") && !smart_name("cd0"));
    }

    #[test]
    fn nomes_e_tipos() {
        assert_eq!(part_of("/dev/da0p2"), Some(("da0".into(), 2)));
        assert_eq!(part_of("/dev/da1s3a"), Some(("da1".into(), 3)));
        assert_eq!(part_of("/dev/da0"), None);
        assert_eq!(gpart_type("0x0c"), "!12");
        assert_eq!(gpart_type("ebd0a0a2-b9e5-4433-87c0-68b6b72699c7"), "!ebd0a0a2-b9e5-4433-87c0-68b6b72699c7");
        assert_eq!(ptype_of("MBR", "12"), "0x0c");
        assert!(removable_name("da0") && removable_name("cd1") && removable_name("mmcsd0s1"));
        assert!(!removable_name("ada0") && !removable_name("nvd0") && !removable_name("dasomething"));
        assert_eq!(quote("it's"), "'it'\\''s'");
        assert!(exclusive("r1w1e1") && !exclusive("r0w0e0"));
        let p = parse_probe("md md0 /home/glove/Windows 11.iso\n");
        assert_eq!(p.md["md0"], "/home/glove/Windows 11.iso");
    }
}
