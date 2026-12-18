//! Painel Bluetooth: ligar o rádio, aparelhos pareados (conectar, desconectar,
//! esquecer) e procurar novos, pelo `bluetoothctl`. No FreeBSD (pilha própria, sem
//! BlueZ), pelo `glove-bluetooth`, que roda como root pelo sudo (sem senha para os
//! administradores) com o hccontrol, hcsecd, bthidd e virtual_oss do sistema.

use glove_config::tr;
use std::process::Command;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use glove_ui::{
    paint::{draw::*, Color},
    Rect, Ui,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub mac: String,
    pub name: String,
    pub paired: bool,
    pub connected: bool,
}

/// "Device AA:BB:… Nome" → (mac, nome).
pub fn parse_devices(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix("Device ")?;
            let (mac, name) = rest.split_once(' ').unwrap_or((rest, ""));
            Some((mac.to_string(), name.trim().to_string()))
        })
        .collect()
}

/// Consulta ao Bluetooth. Com limite de tempo: sem o serviço (bluetoothd) rodando, o
/// `bluetoothctl` espera para sempre, e o painel travaria junto.
fn ctl(args: &[&str]) -> Option<String> {
    let out = glove_config::comando::output_within(Command::new("bluetoothctl").args(args), Duration::from_secs(2))?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Há um adaptador Bluetooth no computador (mesmo sem o serviço rodando)?
fn has_adapter() -> bool {
    std::fs::read_dir("/sys/class/bluetooth").is_ok_and(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with("hci")))
}

fn run(args: &[&str]) -> Result<(), String> {
    // Parear e conectar demoram; mais que isto, o serviço não está respondendo.
    let out = glove_config::comando::output_within(Command::new("bluetoothctl").args(args), Duration::from_secs(60)).ok_or_else(|| tr!("o Bluetooth não respondeu").to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    // O bluetoothctl sai com 0 mesmo quando falha: confere a frase.
    if out.status.success() && !text.contains("Failed") && !text.contains("not available") {
        return Ok(());
    }
    Err(text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(tr!("o Bluetooth recusou")).trim().to_string())
}

/// FreeBSD: the helper of the glove package (bsd/libexec/glove-bluetooth).
const BSD_HELPER: &str = "/usr/local/libexec/glove-bluetooth";

/// Runs the helper through `sudo -n` (the sudoers rule of the package lets the
/// administrators run it without a password). Ok(stdout) or the last line of the error.
fn bsd_helper(args: &[&str], limit: Duration) -> Result<String, String> {
    let out = glove_config::comando::output_within(Command::new("sudo").arg("-n").arg(BSD_HELPER).args(args), limit).ok_or_else(|| tr!("o Bluetooth não respondeu").to_string())?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    if err.contains("password is required") || err.contains("not allowed") || err.contains("may not run sudo") {
        return Err(tr!("só uma conta de administrador pode usar o Bluetooth.").into());
    }
    Err(err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(tr!("o Bluetooth recusou")).trim().to_string())
}

/// The `status` of the helper → a reading of the pane.
pub fn parse_bsd_status(text: &str) -> FotoBt {
    let mut powered = None;
    let mut name = String::new();
    let mut devices = Vec::new();
    for l in text.lines() {
        let (k, v) = l.split_once(' ').unwrap_or((l, ""));
        match k {
            "adapter" if v == "none" => return FotoBt::SemAdaptador,
            "powered" => powered = Some(v == "yes"),
            "name" => name = v.to_string(),
            "device" => {
                let f: Vec<&str> = v.splitn(5, '|').collect();
                if f.len() == 5 {
                    let shown = if f[4].trim().is_empty() || f[4] == f[0] { tr!("Aparelho sem nome").to_string() } else { f[4].to_string() };
                    devices.push(Device { mac: f[0].to_uppercase(), name: shown, paired: f[1] == "paired", connected: f[2] == "yes" });
                }
            }
            _ => {}
        }
    }
    let Some(powered) = powered else { return FotoBt::Mudo };
    devices.sort_by_key(|d| (!d.paired, !d.connected, d.name.to_lowercase()));
    FotoBt::Pronto { powered, name, devices }
}

fn ler_bsd() -> FotoBt {
    match bsd_helper(&["status"], Duration::from_secs(5)) {
        Ok(t) => parse_bsd_status(&t),
        Err(_) => FotoBt::Mudo,
    }
}

/// One action of the pane on FreeBSD (on, off, scan, pair, connect, disconnect, forget).
fn run_bsd(args: &[&str]) -> Result<(), String> {
    bsd_helper(args, Duration::from_secs(90)).map(|_| ())
}

/// What one reading of the Bluetooth brings (the `bluetoothctl` of the pane, done apart
/// from the window: `ler`).
#[derive(Clone, Debug, PartialEq)]
pub enum FotoBt {
    /// No Bluetooth adapter in the computer.
    SemAdaptador,
    /// There is an adapter, but the Bluetooth did not answer (the service is not running).
    Mudo,
    /// The Bluetooth answered without a controller.
    SemControlador,
    Pronto { powered: bool, name: String, devices: Vec<Device> },
}

/// Reads the adapter and the devices (sorted: paired first). Only reads:
/// `Bluetooth::aplicar` puts it in the pane.
pub fn ler() -> FotoBt {
    if cfg!(target_os = "freebsd") {
        return ler_bsd();
    }
    if !has_adapter() {
        return FotoBt::SemAdaptador;
    }
    let Some(show) = ctl(&["show"]) else { return FotoBt::Mudo };
    if !show.contains("Controller") {
        return FotoBt::SemControlador;
    }
    let get = |k: &str| show.lines().find_map(|l| l.trim().strip_prefix(&format!("{k}: "))).unwrap_or("").to_string();
    let paired = parse_devices(&ctl(&["devices", "Paired"]).unwrap_or_default());
    let all = parse_devices(&ctl(&["devices"]).unwrap_or_default());
    let connected = parse_devices(&ctl(&["devices", "Connected"]).unwrap_or_default());
    let mut devices: Vec<Device> = all
        .iter()
        .map(|(mac, name)| Device { mac: mac.clone(), name: if name.is_empty() || name.replace('-', ":") == *mac { tr!("Aparelho sem nome").into() } else { name.clone() }, paired: paired.iter().any(|p| p.0 == *mac), connected: connected.iter().any(|c| c.0 == *mac) })
        .collect();
    // Pareados primeiro; os encontrados na busca depois.
    devices.sort_by_key(|d| (!d.paired, !d.connected, d.name.to_lowercase()));
    FotoBt::Pronto { powered: get("Powered") == "yes", name: get("Alias"), devices }
}

#[derive(Default)]
pub struct Bluetooth {
    /// None = sem adaptador (ou sem o bluetoothctl).
    powered: Option<bool>,
    name: String,
    devices: Vec<Device>,
    sel: Option<usize>,
    loaded: bool,
    busy: Option<String>,
    done: Arc<Mutex<Option<Result<String, String>>>>,
    message: Option<(bool, String)>,
    /// Há adaptador, mas o Bluetooth não respondeu (o serviço não está rodando).
    silent: bool,
    /// Sem resposta: só pergunta de novo depois disto (cada tentativa segura o painel
    /// pelo tempo do limite, e o painel se atualiza a cada 2 s).
    retry_at: Option<Instant>,
    /// The reading under way (`ler`, in a thread): its generation and where it arrives.
    lendo: Option<(u64, Receiver<(u64, FotoBt)>)>,
    /// The generation of the last reading asked for: one that arrives from before is dropped.
    geracao: u64,
}

impl Bluetooth {
    /// Asks for a reading in a thread (the `bluetoothctl` of the pane do not hold the
    /// window). Without an answer before, only after the wait (`retry_at`). `nova`: one
    /// made from now on is needed (the pane opened, a job ended): the one under way is
    /// dropped. Otherwise (the beat), only if none is under way.
    pub fn pedir(&mut self, nova: bool) {
        self.pedir_com(nova, ler);
    }

    /// `pedir`, with the reading given (`ler`; in the tests, a made-up one).
    fn pedir_com(&mut self, nova: bool, read: impl FnOnce() -> FotoBt + Send + 'static) {
        if self.retry_at.is_some_and(|t| Instant::now() < t) || (self.lendo.is_some() && !nova) {
            return;
        }
        self.geracao += 1;
        let g = self.geracao;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send((g, read()));
        });
        self.lendo = Some((g, rx));
    }

    /// A reading is under way.
    pub fn lendo(&self) -> bool {
        self.lendo.is_some()
    }

    /// Takes the reading that arrived, if it is the last one asked for. Returns whether it
    /// brought something different from the one before (the window is redrawn only then).
    pub fn receber(&mut self) -> bool {
        let Some((_, rx)) = &self.lendo else { return false };
        let (g, f) = match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                self.lendo = None;
                return false;
            }
        };
        self.lendo = None;
        if g != self.geracao {
            return false;
        }
        let before = (self.powered, self.name.clone(), self.devices.clone(), self.silent, self.loaded);
        self.aplicar(f);
        (self.powered, self.name.clone(), self.devices.clone(), self.silent, self.loaded) != before
    }

    /// Puts a reading in the pane, keeping the device chosen (found again by its MAC).
    /// Without an answer, it asks again only after 30 s (`retry_at`).
    pub fn aplicar(&mut self, f: FotoBt) {
        self.loaded = true;
        self.retry_at = None;
        self.silent = false;
        match f {
            FotoBt::SemAdaptador | FotoBt::SemControlador => self.powered = None,
            FotoBt::Mudo => {
                self.powered = None;
                self.silent = true;
                self.retry_at = Some(Instant::now() + Duration::from_secs(30));
            }
            FotoBt::Pronto { powered, name, devices } => {
                self.powered = Some(powered);
                self.name = name;
                let sel_mac = self.sel.and_then(|i| self.devices.get(i)).map(|d| d.mac.clone());
                self.devices = devices;
                self.sel = sel_mac.and_then(|m| self.devices.iter().position(|d| d.mac == m));
            }
        }
    }

    fn start(&mut self, what: String, ok: String, job: impl FnOnce() -> Result<(), String> + Send + 'static) {
        self.busy = Some(what);
        self.message = None;
        let done = self.done.clone();
        std::thread::spawn(move || {
            let r = job().map(|_| ok);
            *done.lock().unwrap() = Some(r);
        });
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        let finished = self.done.lock().unwrap().take();
        if let Some(r) = finished {
            self.busy = None;
            self.message = Some(match r {
                Ok(m) => (true, m),
                Err(e) => (false, e),
            });
            // The job changed the Bluetooth: read again (and drop a reading from before).
            self.pedir(true);
        }
        if self.busy.is_some() {
            ui.wake_after(Duration::from_millis(250));
        }
        if !self.loaded {
            // The first reading has not arrived yet.
            if self.lendo.is_none() {
                self.pedir(false);
            }
            ui.spinner(14.0);
            return;
        }
        let Some(powered) = self.powered else {
            ui.small(if self.silent && cfg!(target_os = "freebsd") {
                tr!("O Bluetooth não respondeu (só uma conta de administrador pode usar o Bluetooth).")
            } else if self.silent {
                tr!("O Bluetooth não respondeu. Confira se o serviço de Bluetooth (bluetoothd) está rodando.")
            } else if cfg!(target_os = "freebsd") {
                tr!("Nenhum adaptador Bluetooth USB encontrado.")
            } else {
                tr!("Nenhum adaptador Bluetooth encontrado (ou o bluetoothctl não está instalado).")
            });
            return;
        };
        let mut on = powered;
        ui.horizontal(|ui| {
            ui.set_active(self.busy.is_none());
            if ui.checkbox(&mut on, tr!("Bluetooth ligado")) {
                let arg = if on { "on" } else { "off" };
                self.start(if on { tr!("Ligando…").into() } else { tr!("Desligando…").into() }, if on { tr!("Bluetooth ligado.").into() } else { tr!("Bluetooth desligado.").into() }, move || if cfg!(target_os = "freebsd") { run_bsd(&[arg]) } else { run(&["power", arg]) });
            }
            ui.set_active(true);
        });
        let t = tr!("Este computador aparece como “{}”.", self.name);
        ui.small(&t);
        ui.space(6.0);
        // Lista de aparelhos.
        let w = ui.available_width();
        let (row, lh) = (34.0, 200.0 + crate::grow());
        let r = ui.alloc(w, lh);
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(rgba(130, 130, 135, 255)));
        ui.c.fill_rect(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0, &solid(Color::WHITE));
        if !powered {
            ui.fonts.draw(ui.c, tr!("O Bluetooth está desligado."), r.x + 12.0, r.y + 22.0, 11.0, false, rgba(110, 110, 116, 255));
        } else if self.devices.is_empty() {
            ui.fonts.draw(ui.c, tr!("Nenhum aparelho. Use “Procurar” para achar um por perto."), r.x + 12.0, r.y + 22.0, 11.0, false, rgba(110, 110, 116, 255));
        }
        let mut clicked = None;
        for (k, d) in self.devices.iter().enumerate().take(((lh - 2.0) / row) as usize).filter(|_| powered) {
            let y = r.y + 1.0 + k as f32 * row;
            let rr = Rect::new(r.x + 1.0, y, r.w - 2.0, row);
            let sel = self.sel == Some(k);
            if sel {
                ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(ui.theme.accent));
            } else if k % 2 == 1 {
                ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(rgba(237, 243, 254, 255)));
            }
            let ink = if sel { Color::WHITE } else { rgba(20, 20, 20, 255) };
            let light = if d.connected { rgba(80, 190, 70, 255) } else if d.paired { rgba(200, 200, 204, 255) } else { rgba(120, 170, 240, 255) };
            gel_circle(ui.c, rr.x + 16.0, y + row / 2.0, 5.0, light);
            ui.fonts.draw(ui.c, &d.name, rr.x + 30.0, y + 15.0, 12.0, true, ink);
            let state = if d.connected { tr!("Conectado") } else if d.paired { tr!("Pareado, desconectado") } else { tr!("Encontrado por perto") };
            ui.fonts.draw(ui.c, state, rr.x + 30.0, y + 29.0, 10.0, false, if sel { Color::WHITE } else { rgba(100, 100, 106, 255) });
            if ui.hit(rr).clicked {
                clicked = Some(k);
            }
        }
        if let Some(k) = clicked {
            self.sel = Some(k);
        }
        ui.space(6.0);
        let dev = self.sel.and_then(|i| self.devices.get(i)).cloned();
        let idle = self.busy.is_none() && powered;
        let (mut scan, mut connect, mut forget) = (false, false, false);
        ui.horizontal(|ui| {
            ui.set_active(idle);
            scan = ui.button(tr!("Procurar"));
            ui.set_active(idle && dev.is_some());
            connect = ui.default_button(match &dev {
                Some(d) if d.connected => tr!("Desconectar"),
                Some(d) if !d.paired => tr!("Parear"),
                _ => tr!("Conectar"),
            });
            ui.set_active(idle && dev.as_ref().is_some_and(|d| d.paired));
            forget = ui.button(tr!("Esquecer"));
            ui.set_active(true);
        });
        if scan {
            self.start(tr!("Procurando aparelhos (10 s)…").into(), tr!("Busca concluída.").into(), || if cfg!(target_os = "freebsd") { run_bsd(&["scan"]) } else { run(&["--timeout", "10", "scan", "on"]) });
        }
        if let (true, Some(d)) = (connect, dev.clone()) {
            let mac = d.mac.clone();
            if d.connected {
                self.start(tr!("Desconectando “{}”…", d.name), "Desconectado.".into(), move || if cfg!(target_os = "freebsd") { run_bsd(&["disconnect", &mac]) } else { run(&["disconnect", &mac]) });
            } else if !d.paired {
                self.start(tr!("Pareando “{}”…", d.name), "Pareado e conectado.".into(), move || {
                    if cfg!(target_os = "freebsd") {
                        return run_bsd(&["pair", &mac]);
                    }
                    run(&["--timeout", "20", "pair", &mac])?;
                    let _ = run(&["trust", &mac]);
                    run(&["--timeout", "15", "connect", &mac])
                });
            } else {
                self.start(tr!("Conectando “{}”…", d.name), "Conectado.".into(), move || if cfg!(target_os = "freebsd") { run_bsd(&["connect", &mac]) } else { run(&["--timeout", "15", "connect", &mac]) });
            }
        }
        if let (true, Some(d)) = (forget, dev) {
            let mac = d.mac.clone();
            self.start(tr!("Esquecendo “{}”…", d.name), "Aparelho esquecido.".into(), move || if cfg!(target_os = "freebsd") { run_bsd(&["forget", &mac]) } else { run(&["remove", &mac]) });
        }
        ui.space(4.0);
        if let Some(b) = &self.busy {
            let b = b.clone();
            ui.horizontal(|ui| {
                ui.spinner(14.0);
                ui.small(&b);
            });
        } else if let Some((ok, m)) = self.message.clone() {
            let t = if ok { m } else { tr!("Não deu certo: {}", m) };
            ui.small(&t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(mac: &str, name: &str) -> Device {
        Device { mac: mac.into(), name: name.into(), paired: true, connected: false }
    }

    #[test]
    fn a_leitura_mantem_o_aparelho_escolhido_pelo_mac() {
        let mut b = Bluetooth::default();
        b.aplicar(FotoBt::Pronto { powered: true, name: "pc".into(), devices: vec![dev("AA", "Fone"), dev("BB", "Teclado")] });
        b.sel = Some(1);
        // Another order (one connected went up): the same device stays chosen.
        b.aplicar(FotoBt::Pronto { powered: true, name: "pc".into(), devices: vec![dev("CC", "Mouse"), dev("BB", "Teclado"), dev("AA", "Fone")] });
        assert_eq!(b.sel, Some(1));
        b.aplicar(FotoBt::Pronto { powered: true, name: "pc".into(), devices: vec![dev("BB", "Teclado")] });
        assert_eq!(b.sel, Some(0));
        // It is gone (forgotten): nothing chosen.
        b.aplicar(FotoBt::Pronto { powered: false, name: "pc".into(), devices: vec![dev("AA", "Fone")] });
        assert_eq!(b.sel, None);
        assert_eq!(b.powered, Some(false));
    }

    #[test]
    fn sem_resposta_so_pergunta_de_novo_depois_de_30_s() {
        let mut b = Bluetooth::default();
        b.aplicar(FotoBt::Mudo);
        assert!(b.silent && b.powered.is_none());
        assert!(b.retry_at.is_some_and(|t| t > Instant::now() + Duration::from_secs(25)));
        // While it waits, nothing is asked (not even when the pane opens again).
        b.pedir(true);
        assert!(!b.lendo());
        // An answer clears the wait.
        b.aplicar(FotoBt::Pronto { powered: true, name: "pc".into(), devices: vec![] });
        assert!(!b.silent && b.retry_at.is_none());
        b.aplicar(FotoBt::SemAdaptador);
        assert!(!b.silent && b.powered.is_none() && b.retry_at.is_none());
    }

    #[test]
    fn a_leitura_vem_da_thread_e_so_muda_o_painel_quando_e_outra() {
        let mut b = Bluetooth::default();
        let wait = |b: &mut Bluetooth| {
            let t = Instant::now();
            let mut changed = false;
            while b.lendo() && t.elapsed() < Duration::from_secs(5) {
                changed |= b.receber();
                std::thread::yield_now();
            }
            changed
        };
        let foto = || FotoBt::Pronto { powered: true, name: "pc".into(), devices: vec![dev("AA", "Fone")] };
        b.pedir_com(false, foto);
        assert!(wait(&mut b) && b.loaded);
        // The same again: nothing to redraw.
        b.pedir_com(false, foto);
        assert!(!wait(&mut b));
        // A newer one asked for while one is under way: the one under way is dropped.
        b.pedir_com(false, || FotoBt::Pronto { powered: false, name: "velho".into(), devices: vec![] });
        b.pedir_com(true, || FotoBt::Pronto { powered: true, name: "novo".into(), devices: vec![] });
        assert!(wait(&mut b));
        assert_eq!(b.name, "novo");
    }

    #[test]
    fn le_aparelhos() {
        let d = super::parse_devices("Device D4:17:61:7C:FE:8C POCO X7 Pro\nDevice F4:3D:26:FC:5D:B1 GD108BT5.0\nlixo\n");
        assert_eq!(d, [("D4:17:61:7C:FE:8C".to_string(), "POCO X7 Pro".to_string()), ("F4:3D:26:FC:5D:B1".to_string(), "GD108BT5.0".to_string())]);
    }

    #[test]
    fn le_o_status_do_freebsd() {
        assert_eq!(parse_bsd_status("adapter none\n"), FotoBt::SemAdaptador);
        assert_eq!(parse_bsd_status("adapter ubt0\npowered no\n"), FotoBt::Pronto { powered: false, name: String::new(), devices: vec![] });
        assert_eq!(parse_bsd_status(""), FotoBt::Mudo);
        let f = parse_bsd_status("adapter ubt0\npowered yes\nname glove-pc\ndevice aa:bb:cc:dd:ee:03|found|no|00:25:80|\ndevice aa:bb:cc:dd:ee:01|paired|yes|24:04:04|JBL | Tune\n");
        let FotoBt::Pronto { powered, name, devices } = f else { panic!() };
        assert!(powered && name == "glove-pc");
        assert_eq!(devices[0], Device { mac: "AA:BB:CC:DD:EE:01".into(), name: "JBL | Tune".into(), paired: true, connected: true });
        assert!(!devices[1].paired && devices[1].name == tr!("Aparelho sem nome"));
    }
}
