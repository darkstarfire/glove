//! O udisks2 (o serviço de discos do sistema) pelo D-Bus: lê os discos, as
//! partições e os sistemas de arquivos, e pede as operações. As que mudam o
//! disco passam pelo polkit (a janela de senha do Glove, `glove-auth`). No Glove OS BSD,
//! cada operação vai para o `geom` (o próprio FreeBSD).

use std::collections::HashMap;

use zbus::blocking::Connection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

const BUS: &str = "org.freedesktop.UDisks2";
const MIB: u64 = 1024 * 1024;

type Props = HashMap<String, OwnedValue>;
type Objects = HashMap<OwnedObjectPath, HashMap<String, Props>>;

fn get<T: TryFrom<OwnedValue>>(p: &Props, k: &str) -> Option<T> {
    p.get(k)?.try_clone().ok()?.try_into().ok()
}

/// A configuration item of a block (udisks' `Configuration`: what /etc/fstab and
/// /etc/crypttab say of it).
type ConfItem = (String, HashMap<String, OwnedValue>);

/// The /etc/fstab lines of a block.
fn fstab_items(b: &Props) -> Vec<ConfItem> {
    get::<Vec<ConfItem>>(b, "Configuration").unwrap_or_default().into_iter().filter(|(kind, _)| kind == "fstab").collect()
}

/// A text field of a configuration item (an `ay` ending in zero).
fn item_bytes(item: &ConfItem, k: &str) -> String {
    let v: Vec<u8> = item.1.get(k).and_then(|v| v.try_clone().ok()).and_then(|v| v.try_into().ok()).unwrap_or_default();
    String::from_utf8_lossy(v.split(|b| *b == 0).next().unwrap_or(&[])).into_owned()
}

/// Texto de um `ay` (caminhos e nomes vêm terminados em zero).
fn bytes(p: &Props, k: &str) -> String {
    let v: Vec<u8> = get(p, k).unwrap_or_default();
    String::from_utf8_lossy(v.split(|b| *b == 0).next().unwrap_or(&[])).into_owned()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drive {
    pub path: String,
    pub model: String,
    pub vendor: String,
    pub serial: String,
    pub size: u64,
    pub removable: bool,
    pub ejectable: bool,
    pub can_power_off: bool,
    /// "usb", "sdio", "ieee1394" ou vazio (interno).
    pub bus: String,
    /// 0 = SSD; > 0 = disco que gira (RPM); -1 = gira, velocidade desconhecida.
    pub rotation: i32,
    pub optical: bool,
    pub health: Option<Health>,
}

/// Saúde do disco (SMART dos SATA, ou o do NVMe).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Health {
    pub supported: bool,
    /// O próprio disco diz que vai falhar (SATA), ou há aviso crítico (NVMe).
    pub failing: bool,
    pub warnings: Vec<String>,
    pub temp_c: Option<f64>,
    pub power_on_hours: Option<u64>,
    pub bad_sectors: Option<i64>,
    pub attrs_failing: i32,
    pub selftest: String,
    pub selftest_remaining: i32,
    pub nvme: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub number: u32,
    pub offset: u64,
    /// Tipo: GUID (GPT) ou "0x83" (MBR).
    pub ptype: String,
    pub name: String,
    pub table: String,
    pub flags: u64,
    /// A partição estendida (MBR) que guarda as lógicas.
    pub container: bool,
    pub contained: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    pub path: String,
    pub device: String,
    pub size: u64,
    pub drive: String,
    pub fstype: String,
    /// A versão do sistema de arquivos ("FAT16", "FAT32", "1.0").
    pub version: String,
    pub usage: String,
    pub label: String,
    pub uuid: String,
    pub read_only: bool,
    pub system: bool,
    pub ignore: bool,
    /// "gpt" ou "dos" quando o bloco tem tabela de partições.
    pub table: Option<String>,
    pub part: Option<Part>,
    /// Pontos de montagem (só quando tem sistema de arquivos).
    pub mounts: Option<Vec<String>>,
    /// Arquivo por trás de um disco de imagem (loop).
    pub loop_file: Option<String>,
    /// Mounted when the computer starts: a line of its own in /etc/fstab (without noauto).
    pub at_boot: bool,
}

impl Block {
    pub fn mounted(&self) -> Option<&str> {
        self.mounts.as_ref()?.first().map(String::as_str)
    }
    pub fn has_fs(&self) -> bool {
        self.mounts.is_some()
    }
}

/// Um pedaço do mapa de um disco: partição ou espaço livre.
#[derive(Clone, Debug, PartialEq)]
pub enum Slot {
    /// Índice em `Model::blocks`.
    Part(usize),
    Free { offset: u64, size: u64 },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub drives: Vec<Drive>,
    pub blocks: Vec<Block>,
}

/// Um disco da lista da esquerda: o bloco inteiro e o aparelho, se houver.
#[derive(Clone, Debug, PartialEq)]
pub struct Disk {
    pub block: usize,
    pub drive: Option<usize>,
}

impl Model {
    pub fn read(conn: &Connection) -> zbus::Result<Model> {
        let reply = conn.call_method(Some(BUS), "/org/freedesktop/UDisks2", Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &())?;
        let objects: Objects = reply.body().deserialize()?;
        Ok(Self::from_objects(&objects))
    }

    fn from_objects(objects: &Objects) -> Model {
        let mut m = Model::default();
        for (path, ifaces) in objects {
            let path = path.as_str().to_string();
            if let Some(d) = ifaces.get("org.freedesktop.UDisks2.Drive") {
                m.drives.push(Drive {
                    path: path.clone(),
                    model: get(d, "Model").unwrap_or_default(),
                    vendor: get(d, "Vendor").unwrap_or_default(),
                    serial: get(d, "Serial").unwrap_or_default(),
                    size: get(d, "Size").unwrap_or(0),
                    removable: get(d, "Removable").unwrap_or(false) || get(d, "MediaRemovable").unwrap_or(false),
                    ejectable: get(d, "Ejectable").unwrap_or(false),
                    can_power_off: get(d, "CanPowerOff").unwrap_or(false),
                    bus: get(d, "ConnectionBus").unwrap_or_default(),
                    rotation: get(d, "RotationRate").unwrap_or(0),
                    optical: get::<Vec<String>>(d, "MediaCompatibility").unwrap_or_default().iter().any(|c| c.starts_with("optical")),
                    health: health(ifaces),
                });
            }
            let Some(b) = ifaces.get("org.freedesktop.UDisks2.Block") else { continue };
            let drive: OwnedObjectPath = get(b, "Drive").unwrap_or_else(|| OwnedObjectPath::try_from("/").unwrap());
            let mut block = Block {
                path: path.clone(),
                device: bytes(b, "Device"),
                size: get(b, "Size").unwrap_or(0),
                drive: if drive.as_str() == "/" { String::new() } else { drive.as_str().to_string() },
                fstype: get(b, "IdType").unwrap_or_default(),
                version: get(b, "IdVersion").unwrap_or_default(),
                usage: get(b, "IdUsage").unwrap_or_default(),
                label: get(b, "IdLabel").unwrap_or_default(),
                uuid: get(b, "IdUUID").unwrap_or_default(),
                read_only: get(b, "ReadOnly").unwrap_or(false),
                system: get(b, "HintSystem").unwrap_or(false),
                ignore: get(b, "HintIgnore").unwrap_or(false),
                ..Default::default()
            };
            block.at_boot = fstab_items(b).iter().any(|item| !item_bytes(item, "opts").split(',').any(|o| o == "noauto"));
            if let Some(t) = ifaces.get("org.freedesktop.UDisks2.PartitionTable") {
                block.table = Some(get(t, "Type").unwrap_or_default());
            }
            if let Some(p) = ifaces.get("org.freedesktop.UDisks2.Partition") {
                let table: OwnedObjectPath = get(p, "Table").unwrap_or_else(|| OwnedObjectPath::try_from("/").unwrap());
                block.part = Some(Part {
                    number: get(p, "Number").unwrap_or(0),
                    offset: get(p, "Offset").unwrap_or(0),
                    ptype: get(p, "Type").unwrap_or_default(),
                    name: get(p, "Name").unwrap_or_default(),
                    table: table.as_str().to_string(),
                    flags: get(p, "Flags").unwrap_or(0),
                    container: get(p, "IsContainer").unwrap_or(false),
                    contained: get(p, "IsContained").unwrap_or(false),
                });
            }
            if let Some(f) = ifaces.get("org.freedesktop.UDisks2.Filesystem") {
                let mounts: Vec<Vec<u8>> = get(f, "MountPoints").unwrap_or_default();
                block.mounts = Some(mounts.iter().map(|m| String::from_utf8_lossy(m.split(|b| *b == 0).next().unwrap_or(&[])).into_owned()).collect());
            }
            if let Some(l) = ifaces.get("org.freedesktop.UDisks2.Loop") {
                block.loop_file = Some(bytes(l, "BackingFile"));
            }
            m.blocks.push(block);
        }
        m.drives.sort_by(|a, b| (a.removable, &a.path).cmp(&(b.removable, &b.path)));
        m.blocks.sort_by(|a, b| natural(&a.device).cmp(&natural(&b.device)));
        m
    }

    /// Os discos da lista: os aparelhos (com mídia) e os discos de imagem em uso.
    pub fn disks(&self) -> Vec<Disk> {
        let mut out = Vec::new();
        for (di, d) in self.drives.iter().enumerate() {
            if let Some(bi) = self.blocks.iter().position(|b| b.drive == d.path && b.part.is_none() && !b.device.contains("boot") && b.size > 0) {
                out.push(Disk { block: bi, drive: Some(di) });
            } else if d.removable {
                // Leitor sem mídia (cartão, DVD): aparece, vazio.
                if let Some(bi) = self.blocks.iter().position(|b| b.drive == d.path && b.part.is_none()) {
                    out.push(Disk { block: bi, drive: Some(di) });
                }
            }
        }
        for (bi, b) in self.blocks.iter().enumerate() {
            let snap = b.loop_file.as_deref().is_some_and(|f| f.contains("/snap") || f.ends_with(".snap"));
            if b.loop_file.as_deref().is_some_and(|f| !f.is_empty()) && b.part.is_none() && !snap && b.size > 0 {
                out.push(Disk { block: bi, drive: None });
            }
        }
        out
    }

    pub fn block(&self, path: &str) -> Option<usize> {
        self.blocks.iter().position(|b| b.path == path)
    }

    /// As partições de um disco (pelo bloco inteiro), em ordem no disco.
    pub fn parts_of(&self, disk: usize) -> Vec<usize> {
        let path = &self.blocks[disk].path;
        let mut v: Vec<usize> = (0..self.blocks.len()).filter(|&i| self.blocks[i].part.as_ref().is_some_and(|p| &p.table == path)).collect();
        v.sort_by_key(|&i| self.blocks[i].part.as_ref().map(|p| p.offset).unwrap_or(0));
        v
    }

    /// O mapa do disco: partições (primárias e a estendida) e os espaços livres entre
    /// elas. Sem tabela, o disco inteiro é um pedaço só (sistema de arquivos ou vazio).
    pub fn layout(&self, disk: usize) -> Vec<Slot> {
        let b = &self.blocks[disk];
        if b.table.is_none() {
            return vec![Slot::Part(disk)];
        }
        let parts: Vec<usize> = self.parts_of(disk).into_iter().filter(|&i| !self.blocks[i].part.as_ref().unwrap().contained).collect();
        let spans: Vec<(u64, u64)> = parts.iter().map(|&i| (self.blocks[i].part.as_ref().unwrap().offset, self.blocks[i].size)).collect();
        let mut out = Vec::new();
        for (slot, (o, s)) in free_between(&spans, b.size) {
            match slot {
                Some(k) => out.push(Slot::Part(parts[k])),
                None => out.push(Slot::Free { offset: o, size: s }),
            }
        }
        out
    }

    /// As partições lógicas dentro da estendida, com os espaços livres dela.
    pub fn logical_layout(&self, ext: usize) -> Vec<Slot> {
        let Some(table) = self.blocks[ext].part.as_ref().map(|p| p.table.clone()) else { return Vec::new() };
        let start = self.blocks[ext].part.as_ref().unwrap().offset;
        let mut lg: Vec<usize> = (0..self.blocks.len()).filter(|&i| self.blocks[i].part.as_ref().is_some_and(|p| p.table == table && p.contained)).collect();
        lg.sort_by_key(|&i| self.blocks[i].part.as_ref().unwrap().offset);
        let spans: Vec<(u64, u64)> = lg.iter().map(|&i| (self.blocks[i].part.as_ref().unwrap().offset - start, self.blocks[i].size)).collect();
        free_between(&spans, self.blocks[ext].size)
            .into_iter()
            .map(|(slot, (o, s))| match slot {
                Some(k) => Slot::Part(lg[k]),
                None => Slot::Free { offset: start + o, size: s },
            })
            .collect()
    }
}

/// Junta pedaços ocupados (offset, tamanho) e os buracos entre eles. Buracos
/// menores que 1 MiB (alinhamento, cabeçalhos da tabela) não contam.
fn free_between(spans: &[(u64, u64)], total: u64) -> Vec<(Option<usize>, (u64, u64))> {
    let mut out = Vec::new();
    // GPT/MBR guardam o começo (1 MiB) e o GPT, o fim (cópia da tabela).
    let mut at = MIB;
    let end = total.saturating_sub(MIB);
    for (k, &(o, s)) in spans.iter().enumerate() {
        if o > at && o - at >= MIB {
            out.push((None, (at, o - at)));
        }
        out.push((Some(k), (o, s)));
        at = at.max(o + s);
    }
    if end > at && end - at >= MIB {
        out.push((None, (at, end - at)));
    }
    out
}

/// Saúde pelo SMART (SATA) ou pelo controlador NVMe.
fn health(ifaces: &HashMap<String, Props>) -> Option<Health> {
    if let Some(a) = ifaces.get("org.freedesktop.UDisks2.Drive.Ata") {
        if !get::<bool>(a, "SmartSupported").unwrap_or(false) {
            return None;
        }
        let temp: f64 = get(a, "SmartTemperature").unwrap_or(0.0);
        let secs: u64 = get(a, "SmartPowerOnSeconds").unwrap_or(0);
        return Some(Health {
            supported: true,
            failing: get(a, "SmartFailing").unwrap_or(false),
            warnings: Vec::new(),
            temp_c: (temp > 200.0).then(|| temp - 273.15),
            power_on_hours: (secs > 0).then_some(secs / 3600),
            bad_sectors: get::<i64>(a, "SmartNumBadSectors").filter(|n| *n >= 0),
            attrs_failing: get(a, "SmartNumAttributesFailing").unwrap_or(0),
            selftest: get(a, "SmartSelftestStatus").unwrap_or_default(),
            selftest_remaining: get(a, "SmartSelftestPercentRemaining").unwrap_or(-1),
            nvme: false,
        });
    }
    let n = ifaces.get("org.freedesktop.UDisks2.NVMe.Controller")?;
    let warnings: Vec<String> = get(n, "SmartCriticalWarning").unwrap_or_default();
    let temp: u16 = get(n, "SmartTemperature").unwrap_or(0);
    Some(Health {
        supported: true,
        failing: !warnings.is_empty(),
        warnings,
        temp_c: (temp > 200).then(|| temp as f64 - 273.15),
        power_on_hours: get(n, "SmartPowerOnHours"),
        bad_sectors: None,
        attrs_failing: 0,
        selftest: get(n, "SmartSelftestStatus").unwrap_or_default(),
        selftest_remaining: get(n, "SmartSelftestPercentRemaining").unwrap_or(-1),
        nvme: true,
    })
}

/// Desgaste do SSD NVMe (% da vida útil já usada) e a reserva disponível (%).
pub fn nvme_wear(drive: &str) -> Option<(u8, u8)> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::nvme_wear(drive);
    }
    let m = call(drive, "org.freedesktop.UDisks2.NVMe.Controller", "SmartGetAttributes", &(no_options(),)).ok()?;
    let a: Props = m.body().deserialize().ok()?;
    Some((get::<u8>(&a, "percent_used")?, get::<u8>(&a, "avail_spare").unwrap_or(0)))
}

/// Começa o teste curto do próprio disco (uns 2 minutos; o disco continua usável).
pub fn selftest(drive: &str, nvme: bool) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        let _ = nvme;
        return crate::geom::selftest(drive);
    }
    let iface = if nvme { "org.freedesktop.UDisks2.NVMe.Controller" } else { "org.freedesktop.UDisks2.Drive.Ata" };
    call(drive, iface, "SmartSelftestStart", &("short", no_options())).map(|_| ())
}

/// Lê de novo o SMART (os valores do udisks são de até meia hora atrás).
pub fn smart_update(drive: &str, nvme: bool) {
    if cfg!(target_os = "freebsd") {
        let _ = nvme;
        crate::geom::smart_update(drive);
        return;
    }
    let iface = if nvme { "org.freedesktop.UDisks2.NVMe.Controller" } else { "org.freedesktop.UDisks2.Drive.Ata" };
    let _ = call(drive, iface, "SmartUpdate", &(no_options(),));
}

/// Monta só para leitura, sem a mesa mostrar o volume (para medir o espaço usado).
pub fn mount_quiet(block: &str, device: &str) -> Result<String, String> {
    glove_config::discos::mark_quiet(device);
    if cfg!(target_os = "freebsd") {
        return crate::geom::mount_quiet(block);
    }
    let mut o = no_options();
    o.insert("options", Value::from("ro"));
    let m = call(block, "org.freedesktop.UDisks2.Filesystem", "Mount", &(o,))?;
    m.body().deserialize::<String>().map_err(|e| e.to_string())
}

/// "sda10" depois de "sda9".
fn natural(s: &str) -> (String, u64) {
    let digits = s.chars().rev().take_while(|c| c.is_ascii_digit()).count();
    let (a, n) = s.split_at(s.len() - digits);
    (a.to_string(), n.parse().unwrap_or(0))
}

// --- operações --------------------------------------------------------------------

/// Opções vazias (o udisks pede a{sv} em todas): a janela de senha é permitida.
/// Com `GLOVE_DISKS_NO_AUTH` (o teste de integração), nada pede senha: o que precisaria
/// dela falha na hora, sem abrir a janela de senha na tela.
pub fn no_options() -> HashMap<&'static str, Value<'static>> {
    let mut o = HashMap::new();
    if std::env::var_os("GLOVE_DISKS_NO_AUTH").is_some() {
        o.insert("auth.no_user_interaction", Value::from(true));
    }
    o
}

/// Chama um método do udisks e devolve a resposta; o erro vem em texto para o usuário.
pub fn call<B>(path: &str, iface: &str, method: &str, body: &B) -> Result<zbus::message::Message, String>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    let conn = Connection::system().map_err(|e| e.to_string())?;
    conn.call_method(Some(BUS), path, Some(iface), method, body).map_err(|e| explain(&e))
}

/// Erro do udisks em português claro (o resto vem como o udisks escreveu).
pub fn explain(e: &zbus::Error) -> String {
    let t = e.to_string();
    if t.contains("NotAuthorized") || t.contains("not authorized") {
        return glove_config::tr!("A permissão de administrador não foi dada.").into();
    }
    if t.contains("DeviceBusy") || t.contains("target is busy") {
        return glove_config::tr!("O disco está em uso: feche os arquivos e programas que usam ele e tente de novo.").into();
    }
    // "org.freedesktop.UDisks2.Error.Failed: Error mounting …: mensagem"
    t.rsplit_once(": ").map(|(_, m)| m.to_string()).unwrap_or(t)
}

pub fn mount(block: &str) -> Result<String, String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::mount(block);
    }
    let m = call(block, "org.freedesktop.UDisks2.Filesystem", "Mount", &(no_options(),))?;
    m.body().deserialize::<String>().map_err(|e| e.to_string())
}

/// The options of the line Glove writes in /etc/fstab: the disk mounts at boot when it is
/// there, and the computer starts all the same when it is not (nofail, waiting at most 10 s);
/// the desk and Files show it like any other disk (x-gvfs-show).
pub const AT_BOOT_OPTS: &str = "nosuid,nodev,nofail,x-systemd.device-timeout=10s,x-gvfs-show";

/// The fields of that line (`fsname` by the UUID, so a disk on another port is still found).
pub fn at_boot_item(uuid: &str, dir: &str) -> HashMap<&'static str, Value<'static>> {
    let ay = |t: &str| Value::from([t.as_bytes(), &[0]].concat());
    let mut d = HashMap::new();
    d.insert("fsname", ay(&format!("UUID={uuid}")));
    d.insert("dir", ay(dir));
    d.insert("type", ay("auto"));
    d.insert("opts", ay(AT_BOOT_OPTS));
    d.insert("freq", Value::from(0i32));
    d.insert("passno", Value::from(0i32));
    d
}

/// Mount the volume when the computer starts (a line in /etc/fstab, through udisks: the
/// administrator's password once), at `dir`; or no more (its lines go away).
pub fn set_at_boot(block: &str, uuid: &str, dir: &str, on: bool) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        return Err(glove_config::tr!("Ainda não disponível neste sistema.").into());
    }
    let conn = Connection::system().map_err(|e| e.to_string())?;
    let props = zbus::blocking::fdo::PropertiesProxy::builder(&conn)
        .destination(BUS)
        .and_then(|b| b.path(block))
        .and_then(|b| b.build())
        .map_err(|e| e.to_string())?;
    let all = props.get_all(zbus::names::InterfaceName::try_from("org.freedesktop.UDisks2.Block").map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    // What is there already goes first (also when turning on: one line only, Glove's).
    for item in fstab_items(&all) {
        call(block, "org.freedesktop.UDisks2.Block", "RemoveConfigurationItem", &(item, no_options()))?;
    }
    if on {
        call(block, "org.freedesktop.UDisks2.Block", "AddConfigurationItem", &(("fstab", at_boot_item(uuid, dir)), no_options()))?;
    }
    Ok(())
}

pub fn unmount(block: &str) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::unmount(block);
    }
    call(block, "org.freedesktop.UDisks2.Filesystem", "Unmount", &(no_options(),)).map(|_| ())
}

pub fn power_off(drive: &str) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        let _ = drive;
        return Ok(());
    }
    call(drive, "org.freedesktop.UDisks2.Drive", "PowerOff", &(no_options(),)).map(|_| ())
}

pub fn eject(drive: &str) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::eject(drive);
    }
    call(drive, "org.freedesktop.UDisks2.Drive", "Eject", &(no_options(),)).map(|_| ())
}

pub fn loop_delete(block: &str) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::loop_delete(block);
    }
    call(block, "org.freedesktop.UDisks2.Loop", "Delete", &(no_options(),)).map(|_| ())
}

/// Abre o disco inteiro para gravar uma imagem por cima (pede a senha se precisar).
pub fn open_for_restore(block: &str) -> Result<std::fs::File, String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::open_for_restore(block);
    }
    let m = call(block, "org.freedesktop.UDisks2.Block", "OpenForRestore", &(no_options(),))?;
    let fd: zbus::zvariant::OwnedFd = m.body().deserialize().map_err(|e| e.to_string())?;
    Ok(std::fs::File::from(std::os::fd::OwnedFd::from(fd)))
}

/// Abre o disco inteiro para ler (conferir uma gravação).
pub fn open_for_backup(block: &str) -> Result<std::fs::File, String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::open_for_backup(block);
    }
    let m = call(block, "org.freedesktop.UDisks2.Block", "OpenForBackup", &(no_options(),))?;
    let fd: zbus::zvariant::OwnedFd = m.body().deserialize().map_err(|e| e.to_string())?;
    Ok(std::fs::File::from(std::os::fd::OwnedFd::from(fd)))
}

/// Formata o bloco: "gpt"/"dos" (tabela nova, apaga tudo), "vfat", "ext4", "exfat",
/// "ntfs", "btrfs" ou "empty". `label` vazio = sem nome.
pub fn format(block: &str, kind: &str, label: &str) -> Result<(), String> {
    format_with(block, kind, label, false)
}

/// Formata; `zero` apaga com zeros antes (demora: o disco inteiro é escrito).
pub fn format_with(block: &str, kind: &str, label: &str, zero: bool) -> Result<(), String> {
    format_args(block, kind, label, zero, &[])
}

/// As opções do `Format` do udisks: nome, zeros, dono e o que vai para o mkfs
/// (`mkfs-args`, udisks 2.10: "-F 16" faz o FAT16).
fn format_options(kind: &str, label: &str, zero: bool, args: &[&str]) -> HashMap<&'static str, Value<'static>> {
    let mut o = no_options();
    if zero {
        o.insert("erase", Value::from("zero"));
    }
    if !label.is_empty() {
        o.insert("label", Value::from(label.to_string()));
    }
    // O dono do sistema de arquivos novo é quem pediu (pode gravar nele sem root): só nos
    // que guardam o dono dos arquivos.
    if matches!(kind, "ext2" | "ext3" | "ext4" | "btrfs" | "xfs" | "f2fs" | "nilfs2") {
        o.insert("take-ownership", Value::from(true));
    }
    if !args.is_empty() {
        o.insert("mkfs-args", Value::from(args.iter().map(|a| a.to_string()).collect::<Vec<String>>()));
    }
    o
}

/// Formata com opções do mkfs (`args`).
pub fn format_args(block: &str, kind: &str, label: &str, zero: bool, args: &[&str]) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::format(block, kind, label, zero);
    }
    call(block, "org.freedesktop.UDisks2.Block", "Format", &(kind, format_options(kind, label, zero, args))).map(|_| ())
}

/// O udisks sabe criar este formato? Sem o programa, o nome dele.
pub fn can_format(kind: &str) -> Result<(), String> {
    let m = call("/org/freedesktop/UDisks2/Manager", "org.freedesktop.UDisks2.Manager", "CanFormat", &(kind,))?;
    let (ok, util): (bool, String) = m.body().deserialize().map_err(|e| e.to_string())?;
    if ok { Ok(()) } else { Err(util) }
}

/// Cria uma partição na tabela (offset e tamanho em bytes; 0 = o resto do disco) e a
/// formata; devolve o caminho dela no udisks.
pub fn create_partition(table: &str, offset: u64, size: u64, ptype: &str, fs: &str, label: &str) -> Result<String, String> {
    create_partition_with(table, offset, size, ptype, "", fs, label, &[])
}

/// Cria a partição: `kind` (MBR) "primary", "extended" ou "logical" ("" = o udisks
/// escolhe); `fs` vazio = sem formatar (a estendida, ou a cópia que vai ser colada).
#[allow(clippy::too_many_arguments)]
pub fn create_partition_with(table: &str, offset: u64, size: u64, ptype: &str, kind: &str, fs: &str, label: &str, args: &[&str]) -> Result<String, String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::create_partition(table, offset, size, ptype, if fs.is_empty() { "empty" } else { fs }, label);
    }
    let mut po = no_options();
    if !kind.is_empty() {
        po.insert("partition-type", Value::from(kind.to_string()));
    }
    let m = if fs.is_empty() || kind == "extended" {
        call(table, "org.freedesktop.UDisks2.PartitionTable", "CreatePartition", &(offset, size, ptype, "", po))?
    } else {
        call(table, "org.freedesktop.UDisks2.PartitionTable", "CreatePartitionAndFormat", &(offset, size, ptype, "", po, fs, format_options(fs, label, false, args)))?
    };
    let p: OwnedObjectPath = m.body().deserialize().map_err(|e| e.to_string())?;
    Ok(p.as_str().to_string())
}

/// As marcas da partição (GPT: os bits dos atributos; MBR: 0x80 = ativa).
pub fn set_flags(block: &str, flags: u64) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        let _ = (block, flags);
        return Err(glove_config::tr!("O Glove OS BSD ainda não muda as marcas da partição.").into());
    }
    call(block, "org.freedesktop.UDisks2.Partition", "SetFlags", &(flags, no_options())).map(|_| ())
}

/// Troca o UUID do sistema de arquivos (desmontado).
pub fn set_fs_uuid(block: &str, uuid: &str) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        let _ = (block, uuid);
        return Err(glove_config::tr!("O Glove OS BSD ainda não troca o UUID.").into());
    }
    call(block, "org.freedesktop.UDisks2.Filesystem", "SetUUID", &(uuid, no_options())).map(|_| ())
}

pub fn delete_partition(block: &str) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::delete_partition(block);
    }
    call(block, "org.freedesktop.UDisks2.Partition", "Delete", &(no_options(),)).map(|_| ())
}

pub fn set_partition_type(block: &str, ptype: &str) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::set_partition_type(block, ptype);
    }
    call(block, "org.freedesktop.UDisks2.Partition", "SetType", &(ptype, no_options())).map(|_| ())
}

pub fn set_partition_name(block: &str, name: &str) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::set_partition_name(block, name);
    }
    call(block, "org.freedesktop.UDisks2.Partition", "SetName", &(name, no_options())).map(|_| ())
}

pub fn set_label(block: &str, label: &str) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::set_label(block, label);
    }
    call(block, "org.freedesktop.UDisks2.Filesystem", "SetLabel", &(label, no_options())).map(|_| ())
}

/// Confere (e conserta, com `repair`) o sistema de arquivos; Ok(true) = sem problemas.
pub fn check(block: &str, repair: bool) -> Result<bool, String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::check(block, repair);
    }
    let m = call(block, "org.freedesktop.UDisks2.Filesystem", if repair { "Repair" } else { "Check" }, &(no_options(),))?;
    m.body().deserialize::<bool>().map_err(|e| e.to_string())
}

/// O udisks sabe redimensionar este sistema de arquivos? (pode crescer, pode encolher, montado?)
pub fn can_resize(fs: &str) -> (bool, bool, bool) {
    if cfg!(target_os = "freebsd") {
        return crate::geom::can_resize(fs);
    }
    let Ok(m) = call("/org/freedesktop/UDisks2/Manager", "org.freedesktop.UDisks2.Manager", "CanResize", &(fs,)) else { return (false, false, false) };
    // (b available, t mode, s util): mode = BDFSResizeFlags (2 diminuir desmontado, 4 aumentar
    // desmontado, 8 diminuir montado, 16 aumentar montado). Ext4 = 22.
    let Ok((ok, mode, _)) = m.body().deserialize::<(bool, u64, String)>() else { return (false, false, false) };
    (ok && mode & (4 | 16) != 0, ok && mode & (2 | 8) != 0, ok && mode & (8 | 16) != 0)
}

/// Muda o tamanho da partição (bytes).
pub fn resize_partition(block: &str, size: u64) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::resize_partition(block, size);
    }
    call(block, "org.freedesktop.UDisks2.Partition", "Resize", &(size, no_options())).map(|_| ())
}

/// Muda o tamanho do sistema de arquivos (bytes; 0 = ocupar a partição toda).
pub fn resize_fs(block: &str, size: u64) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::resize_fs(block, size);
    }
    call(block, "org.freedesktop.UDisks2.Filesystem", "Resize", &(size, no_options())).map(|_| ())
}

/// Liga um arquivo de imagem como disco (só leitura); devolve o bloco dele.
pub fn loop_setup(file: &std::path::Path) -> Result<String, String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::loop_setup(file);
    }
    loop_setup_mode(file, true)
}

/// Liga um arquivo de imagem como disco, gravável com `read_only` falso (o teste de
/// integração: o disco de imagem de quem o ligou é mexido sem senha).
pub fn loop_setup_mode(file: &std::path::Path, read_only: bool) -> Result<String, String> {
    let f = std::fs::OpenOptions::new().read(true).write(!read_only).open(file).map_err(|e| e.to_string())?;
    let mut o = no_options();
    o.insert("read-only", Value::from(read_only));
    let fd = zbus::zvariant::Fd::from(&f);
    let m = call("/org/freedesktop/UDisks2/Manager", "org.freedesktop.UDisks2.Manager", "LoopSetup", &(fd, o))?;
    let p: OwnedObjectPath = m.body().deserialize().map_err(|e| e.to_string())?;
    Ok(p.as_str().to_string())
}

/// Espera o udisks mostrar a tabela de partições do disco (logo depois de criá-la).
pub fn wait_table(block: &str) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        return Ok(());
    }
    let conn = Connection::system().map_err(|e| e.to_string())?;
    for _ in 0..50 {
        let p = zbus::blocking::Proxy::new(&conn, BUS, block, "org.freedesktop.DBus.Properties").map_err(|e| e.to_string())?;
        let has: Result<OwnedValue, _> = p.call("Get", &("org.freedesktop.UDisks2.PartitionTable", "Type"));
        if has.is_ok() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Err(glove_config::tr!("A tabela de partições não apareceu a tempo.").into())
}

/// Espera o udisks mostrar o sistema de arquivos do bloco (logo depois de formatar
/// ou de ligar uma imagem, ele ainda está lendo).
pub fn wait_fs(block: &str) -> Result<(), String> {
    if cfg!(target_os = "freebsd") {
        return crate::geom::wait_fs(block);
    }
    let conn = Connection::system().map_err(|e| e.to_string())?;
    for _ in 0..50 {
        let p = zbus::blocking::Proxy::new(&conn, BUS, block, "org.freedesktop.DBus.Properties").map_err(|e| e.to_string())?;
        let has: Result<OwnedValue, _> = p.call("Get", &("org.freedesktop.UDisks2.Filesystem", "MountPoints"));
        if has.is_ok() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Err(glove_config::tr!("O sistema de arquivos não apareceu a tempo.").into())
}

// --- nomes para gente ----------------------------------------------------------

/// Nome do tipo de partição (GPT ou MBR).
pub fn ptype_name(t: &str) -> String {
    use glove_config::tr;
    let t = t.to_ascii_lowercase();
    match t.as_str() {
        "c12a7328-f81f-11d2-ba4b-00a0c93ec93b" | "0xef" => tr!("Sistema EFI").into(),
        "0fc63daf-8483-4772-8e79-3d69d8477de4" | "0x83" => "Linux".into(),
        "4f68bce3-e8cd-4db1-96e7-fbcaf984b709" => tr!("Linux (raiz)").into(),
        "933ac7e1-2eb4-4f13-b844-0e14e2aef915" => tr!("Linux (pessoal)").into(),
        "0657fd6d-a4ab-43c4-84e5-0933c84b4f4f" | "0x82" => tr!("Linux (troca)").into(),
        "e6d6d379-f507-44c2-a23c-238f2a3df928" | "0x8e" => "Linux LVM".into(),
        "a19d880f-05fc-4d3b-a006-743f0f84911e" | "0xfd" => "Linux RAID".into(),
        "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7" | "0x07" => tr!("Dados do Windows").into(),
        "0x0b" | "0x0c" => "FAT32".into(),
        "0x0e" | "0x06" => "FAT16".into(),
        "e3c9e316-0b5c-4db8-817d-f92df00215ae" => tr!("Reservada do Windows").into(),
        "de94bba4-06d1-4d40-a16a-bfd50179d6ac" | "0x27" => tr!("Recuperação do Windows").into(),
        "21686148-6449-6e6f-744e-656564454649" => tr!("Inicialização da BIOS").into(),
        "48465300-0000-11aa-aa11-00306543ecac" | "0xaf" => "Mac (HFS+)".into(),
        "7c3457ef-0000-11aa-aa11-00306543ecac" => "Mac (APFS)".into(),
        "516e7cb6-6ecf-11d6-8ff8-00022d09712b" | "0xa5" => "FreeBSD (UFS)".into(),
        "516e7cba-6ecf-11d6-8ff8-00022d09712b" => "FreeBSD (ZFS)".into(),
        "516e7cb5-6ecf-11d6-8ff8-00022d09712b" => tr!("FreeBSD (troca)").into(),
        "83bd6b9d-7f41-11dc-be0b-001560b84f0f" => tr!("Inicialização do FreeBSD").into(),
        "0x05" | "0x0f" | "0x85" => tr!("Estendida").into(),
        _ => t,
    }
}

/// Nome do conteúdo (sistema de arquivos).
pub fn fs_name(t: &str) -> String {
    use glove_config::tr;
    match t {
        "ext4" => "Ext4 (Linux)".into(),
        "ext3" => "Ext3 (Linux)".into(),
        "ext2" => "Ext2 (Linux)".into(),
        "btrfs" => "Btrfs (Linux)".into(),
        "xfs" => "XFS (Linux)".into(),
        "f2fs" => "F2FS (Linux)".into(),
        "vfat" => "FAT".into(),
        "exfat" => "exFAT".into(),
        "ntfs" => "NTFS (Windows)".into(),
        "swap" => tr!("Troca (swap)").into(),
        "crypto_LUKS" => tr!("Criptografado (LUKS)").into(),
        "iso9660" => "ISO 9660 (CD/DVD)".into(),
        "udf" => "UDF (DVD)".into(),
        "hfsplus" => "HFS+ (Mac)".into(),
        "apfs" => "APFS (Mac)".into(),
        "LVM2_member" => "LVM".into(),
        "ufs" => "UFS (FreeBSD)".into(),
        "zfs" | "zfs_member" => "ZFS".into(),
        "" => tr!("Desconhecido").into(),
        o => o.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn espacos_livres() {
        const G: u64 = 1024 * MIB;
        // Disco de 10 GiB: uma partição de 1 MiB a 2 GiB e outra de 5 a 8 GiB.
        let v = free_between(&[(MIB, 2 * G - MIB), (5 * G, 3 * G)], 10 * G);
        let kinds: Vec<Option<usize>> = v.iter().map(|x| x.0).collect();
        assert_eq!(kinds, vec![Some(0), None, Some(1), None]);
        assert_eq!(v[1].1, (2 * G, 3 * G));
        assert_eq!(v[3].1, (8 * G, 2 * G - MIB));
        // Disco vazio (só a tabela): tudo livre menos o começo e o fim.
        assert_eq!(free_between(&[], 10 * G), vec![(None, (MIB, 10 * G - 2 * MIB))]);
    }

    #[test]
    fn ordem_natural() {
        let mut v = vec!["/dev/sda10", "/dev/sda2", "/dev/sda1"];
        v.sort_by_key(|s| natural(s));
        assert_eq!(v, vec!["/dev/sda1", "/dev/sda2", "/dev/sda10"]);
    }
}

#[cfg(test)]
mod at_boot_tests {
    use super::*;

    /// Reads the disks of this computer (nothing changes): `cargo test -p glove-disks -- --ignored at_boot`.
    #[test]
    #[ignore]
    fn at_boot_of_the_real_disks() {
        let conn = Connection::system().unwrap();
        for b in Model::read(&conn).unwrap().blocks.iter().filter(|b| b.has_fs()) {
            println!("{} {} at_boot={}", b.device, b.label, b.at_boot);
        }
    }

    #[test]
    fn the_line_glove_writes() {
        let d = at_boot_item("1234-ABCD", "/media/ana/Dados");
        let text = |k: &str| -> String { let v: Vec<u8> = d[k].try_clone().unwrap().try_into().unwrap(); String::from_utf8(v).unwrap() };
        assert_eq!(text("fsname"), "UUID=1234-ABCD\0");
        assert_eq!(text("dir"), "/media/ana/Dados\0");
        assert!(text("opts").contains("nofail"));
    }
}
