//! Painel Rede: estado das interfaces, Wi-Fi (redes, conectar com senha) e
//! TCP/IP (DHCP ou manual), tudo pelo NetworkManager.

use glove_config::tr;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use glove_config::rede::{self, Iface, IpInfo, Wifi};
use glove_ui::{
    paint::{draw::*, Color},
    Rect, Ui,
};

#[derive(Default)]
pub struct Rede {
    /// 0 = Status da Rede; i + 1 = interface i.
    pub show: usize,
    /// None = sem NetworkManager.
    ifaces: Option<Vec<Iface>>,
    nets: Vec<Wifi>,
    wifi_on: Option<bool>,
    sel_net: Option<usize>,
    tab: usize,
    /// Endereços da interface mostrada e o formulário (endereço, máscara, roteador, DNS).
    ip: Option<(String, IpInfo)>,
    /// The address of each connected interface (device, address), read with them: the
    /// Network Status view shows them (it ran `nmcli` for each one at every frame).
    addrs: Vec<(String, String)>,
    form: [String; 4],
    manual: bool,
    form_dirty: bool,
    /// Pedido de senha: (rede, senha).
    pub prompt: Option<(String, String)>,
    /// A janela que pede a senha da rede (None = ainda não aberta; Some(None) = sem o
    /// glove-auth, a folha dentro do painel).
    prompt_win: Option<Option<glove_config::senha::Pedido>>,
    /// Trabalho em andamento ("Conectando a “X”…") e a resposta dele.
    busy: Option<String>,
    done: Arc<Mutex<Option<Result<String, String>>>>,
    message: Option<(bool, String)>,
    /// The reading under way (`ler`, in a thread): its generation and where it arrives.
    lendo: Option<(u64, Receiver<(u64, FotoRede)>)>,
    /// The generation of the last reading asked for: one that arrives from before is dropped.
    geracao: u64,
    /// A reading was already put in the pane (before it, the pane waits).
    lido: bool,
}

/// What one reading of the NetworkManager brings (all of the `nmcli` of the pane, done
/// apart from the window: `ler`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FotoRede {
    /// None = sem NetworkManager.
    pub ifaces: Option<Vec<Iface>>,
    /// With a Wi-Fi interface: whether the Wi-Fi is on, and the networks in range.
    pub wifi: Option<(Option<bool>, Vec<Wifi>)>,
    /// The addresses of the connected interfaces and of the one shown: (device, info).
    pub infos: Vec<(String, IpInfo)>,
}

/// What the pane shows from the readings: interfaces, Wi-Fi on, networks, addresses, the
/// interface being configured, its form, and whether anything was read.
type Mostrado = (Option<Vec<Iface>>, Option<bool>, Vec<Wifi>, Vec<(String, String)>, Option<(String, IpInfo)>, [String; 4], bool);

/// Reads the interfaces, the Wi-Fi and the addresses (`show`: the interface shown, as
/// in `Rede::show`). Only reads: `Rede::aplicar` puts it in the pane.
pub fn ler(show: usize) -> FotoRede {
    let ifaces = rede::devices();
    let list = ifaces.as_deref().unwrap_or(&[]);
    let wifi = list.iter().any(|i| i.kind == "wifi").then(|| (rede::wifi_enabled(), rede::wifi_list(false)));
    let shown = show.checked_sub(1).and_then(|k| list.get(k)).map(|i| i.device.clone());
    let infos = list.iter().filter(|i| i.connected() || shown.as_ref() == Some(&i.device)).map(|i| (i.device.clone(), rede::ip_info(i))).collect();
    FotoRede { ifaces, wifi, infos }
}

/// Linha de status (como no 10.4): (cor da luz, título, frase).
fn status_line(i: &Iface, ip: &str) -> (Color, String, String) {
    let name = i.label();
    if i.connected() {
        let addr = ip.split('/').next().unwrap_or("");
        let text = match (i.kind.as_str(), addr.is_empty()) {
            ("wifi", false) => tr!("{} está conectado à rede “{}” e tem o endereço IP {}.", name, i.connection, addr),
            ("wifi", true) => tr!("{} está conectado à rede “{}”, mas ainda não tem endereço IP.", name, i.connection),
            (_, false) => tr!("{} está ativo e tem o endereço IP {}.", name, addr),
            _ => tr!("{} está ativo, mas ainda não tem endereço IP.", name),
        };
        (if addr.is_empty() { rgba(240, 190, 40, 255) } else { rgba(80, 190, 70, 255) }, name.clone(), text)
    } else if i.state.starts_with("connecting") {
        (rgba(240, 190, 40, 255), name.clone(), tr!("{} está conectando…", name))
    } else if i.kind == "ethernet" {
        (rgba(220, 70, 60, 255), name, tr!("O cabo não está conectado.").into())
    } else if i.state == "unavailable" {
        (rgba(220, 70, 60, 255), name.clone(), tr!("{} está desligado.", name))
    } else {
        (rgba(220, 70, 60, 255), name.clone(), tr!("{} está ligado, mas não está conectado a nenhuma rede.", name))
    }
}

/// Bolinha de estado em gel.
fn light(ui: &mut Ui, cx: f32, cy: f32, c: Color) {
    gel_circle(ui.c, cx, cy, 6.0, c);
}

/// Barrinhas de sinal (0 a 100).
fn signal_bars(ui: &mut Ui, x: f32, y: f32, signal: u8, ink: Color) {
    let lit = match signal {
        0..=24 => 1,
        25..=49 => 2,
        50..=74 => 3,
        _ => 4,
    };
    for k in 0..4 {
        let h = 3.0 + k as f32 * 3.0;
        let c = if k < lit { ink } else { with_alpha(ink, 0.25) };
        ui.c.fill_rect(x + k as f32 * 5.0, y + 12.0 - h, 3.0, h, &solid(c));
    }
}

/// Cadeado pequeno (rede com senha).
fn lock_glyph(ui: &mut Ui, x: f32, y: f32, ink: Color) {
    ui.c.stroke(rrect(x + 2.0, y, 6.0, 7.0, 3.0), &solid(ink), 1.4);
    ui.c.fill(rrect(x, y + 5.0, 10.0, 8.0, 1.5), &solid(ink));
}

impl Rede {
    /// Asks for a reading in a thread (the `nmcli` of the pane do not hold the window).
    /// `nova`: one made from now on is needed (the pane opened, a job ended): the one under
    /// way, from before, is dropped. Otherwise (the beat), only if none is under way.
    pub fn pedir(&mut self, nova: bool) {
        let show = self.show;
        self.pedir_com(nova, move || ler(show));
    }

    /// `pedir`, with the reading given (`ler`; in the tests, a made-up one).
    fn pedir_com(&mut self, nova: bool, read: impl FnOnce() -> FotoRede + Send + 'static) {
        if self.lendo.is_some() && !nova {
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
        let before = self.foto();
        self.aplicar(f);
        self.foto() != before
    }

    /// What the pane shows from the readings (to know whether a reading changed it).
    fn foto(&self) -> Mostrado {
        (self.ifaces.clone(), self.wifi_on, self.nets.clone(), self.addrs.clone(), self.ip.clone(), self.form.clone(), self.lido)
    }

    /// Puts a reading in the pane, keeping what the user is doing: the network chosen
    /// (found again by its name) and the address form being edited (`form_dirty`).
    pub fn aplicar(&mut self, f: FotoRede) {
        self.lido = true;
        self.ifaces = f.ifaces;
        if let Some((on, nets)) = f.wifi {
            self.wifi_on = on;
            let sel = self.sel_net.and_then(|i| self.nets.get(i)).map(|w| w.ssid.clone());
            self.nets = nets;
            self.sel_net = sel.and_then(|s| self.nets.iter().position(|w| w.ssid == s));
        }
        let connected: Vec<&str> = self.ifaces.iter().flatten().filter(|i| i.connected()).map(|i| i.device.as_str()).collect();
        let addrs = f.infos.iter().filter(|(d, _)| connected.contains(&d.as_str())).map(|(d, info)| (d.clone(), info.address.clone())).collect();
        self.addrs = addrs;
        let shown = self.shown_iface().and_then(|i| f.infos.into_iter().find(|(d, _)| *d == i.device).map(|(_, info)| (i, info)));
        if let Some((i, info)) = shown {
            self.put_ip(&i, info, false);
        }
    }

    /// The address shown for `i`: the one read for the interface being configured, or the
    /// one read with the interfaces (only the connected ones have one).
    fn address_of(&self, i: &Iface) -> String {
        let read = || if i.connected() { self.addrs.iter().find(|(d, _)| *d == i.device).map(|(_, a)| a.clone()) } else { None };
        self.ip.as_ref().filter(|(d, _)| *d == i.device).map(|(_, info)| info.address.clone()).or_else(read).unwrap_or_default()
    }

    fn shown_iface(&self) -> Option<Iface> {
        self.show.checked_sub(1).and_then(|i| self.ifaces.as_ref()?.get(i).cloned())
    }

    /// Lê os endereços da interface mostrada; o formulário só é refeito se não estiver sendo editado.
    fn load_ip(&mut self, force: bool) {
        let Some(i) = self.shown_iface() else { return };
        let info = rede::ip_info(&i);
        self.put_ip(&i, info, force);
    }

    /// The addresses read for `i`; the form is made again only if it is not being edited.
    fn put_ip(&mut self, i: &Iface, info: IpInfo, force: bool) {
        let changed_iface = self.ip.as_ref().map(|(d, _)| d != &i.device).unwrap_or(true);
        if force || changed_iface || !self.form_dirty {
            let (addr, pre) = info.address.split_once('/').map(|(a, p)| (a.to_string(), p.parse().unwrap_or(24))).unwrap_or_default();
            self.form = [addr, if info.address.is_empty() { String::new() } else { rede::mask(pre) }, info.gateway.clone(), info.dns.join(", ")];
            self.manual = info.manual;
            self.form_dirty = false;
        }
        self.ip = Some((i.device.clone(), info));
    }

    /// Roda um trabalho do NetworkManager numa thread (a janela não trava).
    fn start(&mut self, what: String, ok: String, job: impl FnOnce() -> Result<(), String> + Send + 'static) {
        self.busy = Some(what);
        self.message = None;
        let done = self.done.clone();
        std::thread::spawn(move || {
            let r = job().map(|_| ok);
            *done.lock().unwrap() = Some(r);
        });
    }

    fn join(&mut self, ssid: String, password: Option<String>) {
        let s = ssid.clone();
        self.start(tr!("Conectando a “{}”…", ssid), format!("Conectado a “{ssid}”."), move || rede::connect(&s, password.as_deref()));
    }

    /// Escolher uma rede: as abertas e as já salvas conectam direto; as outras pedem a senha.
    pub fn choose(&mut self, ssid: &str) {
        let secure = self.nets.iter().find(|w| w.ssid == ssid).is_none_or(|w| w.secure);
        if secure && !rede::saved_connections().iter().any(|c| c == ssid) {
            self.prompt = Some((ssid.to_string(), String::new()));
        } else {
            self.join(ssid.to_string(), None);
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, wifi_menu: &mut bool) -> bool {
        let mut save = false;
        let finished = self.done.lock().unwrap().take();
        if let Some(r) = finished {
            self.busy = None;
            self.message = Some(match r {
                Ok(m) => (true, m),
                Err(e) => (false, e),
            });
            self.form_dirty = false;
            // The job changed the network: read again (and drop a reading from before).
            self.pedir(true);
        }
        if self.busy.is_some() {
            ui.wake_after(Duration::from_millis(200));
        }
        if !self.lido {
            // The first reading has not arrived yet.
            ui.spinner(14.0);
            return false;
        }
        let Some(ifaces) = self.ifaces.clone() else {
            ui.small(tr!("O NetworkManager não respondeu (o comando nmcli não está disponível)."));
            return false;
        };
        let mut names = vec![tr!("Status da Rede").to_string()];
        names.extend(ifaces.iter().map(|i| i.label()));
        self.show = self.show.min(ifaces.len());
        ui.horizontal(|ui| {
            ui.label_right(tr!("Mostrar:"), 150.0);
            if ui.popup(&mut self.show, &names, 200.0) {
                self.tab = 0;
                self.load_ip(true);
            }
        });
        ui.space(10.0);
        match self.shown_iface() {
            None => self.status(ui, &ifaces),
            Some(i) => self.iface(ui, &i),
        }
        ui.space(8.0);
        // Mensagem do último trabalho, ou o andamento.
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
        ui.space(4.0);
        if ui.checkbox(wifi_menu, tr!("Mostrar o Wi-Fi na barra de menu")) {
            save = true;
        }
        save
    }

    fn status(&mut self, ui: &mut Ui, ifaces: &[Iface]) {
        let w = ui.available_width();
        let row_h = 52.0;
        let h = (ifaces.len().max(1) as f32 * row_h + 8.0).max(80.0) + crate::grow();
        let r = ui.alloc(w, h);
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(rgba(130, 130, 135, 255)));
        ui.c.fill_rect(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0, &solid(Color::WHITE));
        if ifaces.is_empty() {
            ui.fonts.draw(ui.c, tr!("Nenhuma interface de rede encontrada."), r.x + 14.0, r.y + 30.0, 12.0, false, rgba(100, 100, 106, 255));
        }
        let mut open = None;
        for (k, i) in ifaces.iter().enumerate() {
            let y = r.y + 4.0 + k as f32 * row_h;
            let ip = self.address_of(i);
            let (c, title, text) = status_line(i, &ip);
            light(ui, r.x + 18.0, y + 16.0, c);
            ui.fonts.draw(ui.c, &title, r.x + 34.0, y + 20.0, 13.0, true, rgba(20, 20, 20, 255));
            let t = ui.fonts.ellipsize(&text, 11.0, false, r.w - 50.0);
            ui.fonts.draw(ui.c, &t, r.x + 34.0, y + 38.0, 11.0, false, rgba(80, 80, 86, 255));
            if k + 1 < ifaces.len() {
                ui.c.hline(r.x + 10.0, y + row_h - 1.0, r.w - 20.0, rgba(225, 225, 228, 255));
            }
            if ui.hit(Rect::new(r.x, y, r.w, row_h)).double {
                open = Some(k + 1);
            }
        }
        ui.space(6.0);
        ui.small(tr!("Clique duas vezes numa interface para configurá-la."));
        if let Some(s) = open {
            self.show = s;
            self.tab = 0;
            self.load_ip(true);
            ui.redraw = true;
        }
    }

    fn iface(&mut self, ui: &mut Ui, i: &Iface) {
        let wifi = i.kind == "wifi";
        let labels: Vec<&str> = if wifi { vec!["Wi-Fi", "TCP/IP"] } else { vec!["TCP/IP"] };
        let mut tab = self.tab.min(labels.len() - 1);
        let shown = tab;
        ui.tab_box(&mut tab, &labels, 250.0 + crate::grow(), |ui| {
            if wifi && shown == 0 {
                self.wifi_tab(ui, i);
            } else {
                self.tcpip_tab(ui, i);
            }
        });
        self.tab = tab;
    }

    fn wifi_tab(&mut self, ui: &mut Ui, i: &Iface) {
        let mut on = self.wifi_on.unwrap_or(false);
        ui.horizontal(|ui| {
            if ui.checkbox(&mut on, tr!("Wi-Fi ligado")) && self.busy.is_none() {
                self.start(if on { tr!("Ligando o Wi-Fi…").into() } else { tr!("Desligando o Wi-Fi…").into() }, if on { tr!("Wi-Fi ligado.").into() } else { tr!("Wi-Fi desligado.").into() }, move || rede::set_wifi(on));
                self.wifi_on = Some(on);
            }
        });
        ui.space(4.0);
        // Lista de redes: nome, cadeado e sinal.
        let w = ui.available_width();
        let row_h = 20.0;
        let list_h = 128.0 + crate::grow();
        let r = ui.alloc(w, list_h);
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(rgba(130, 130, 135, 255)));
        ui.c.fill_rect(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0, &solid(Color::WHITE));
        if !on {
            ui.fonts.draw(ui.c, tr!("O Wi-Fi está desligado."), r.x + 12.0, r.y + 22.0, 11.0, false, rgba(110, 110, 116, 255));
        } else if self.nets.is_empty() {
            ui.fonts.draw(ui.c, tr!("Nenhuma rede encontrada."), r.x + 12.0, r.y + 22.0, 11.0, false, rgba(110, 110, 116, 255));
        }
        let mut double = None;
        for (k, n) in self.nets.iter().enumerate().take(((list_h - 2.0) / row_h) as usize).filter(|_| on) {
            let y = r.y + 1.0 + k as f32 * row_h;
            let rr = Rect::new(r.x + 1.0, y, r.w - 2.0, row_h);
            let sel = self.sel_net == Some(k);
            if sel {
                ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(ui.theme.accent));
            } else if k % 2 == 1 {
                ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(rgba(237, 243, 254, 255)));
            }
            let ink = if sel { Color::WHITE } else { rgba(20, 20, 20, 255) };
            if n.in_use {
                ui.fonts.draw(ui.c, "✓", rr.x + 6.0, y + 15.0, 12.0, true, ink);
            }
            ui.fonts.draw(ui.c, &n.ssid, rr.x + 22.0, y + 15.0, 12.0, n.in_use, ink);
            if n.secure {
                lock_glyph(ui, rr.x + rr.w - 50.0, y + 4.0, ink);
            }
            signal_bars(ui, rr.x + rr.w - 30.0, y + 4.0, n.signal, ink);
            let h = ui.hit(rr);
            if h.clicked {
                self.sel_net = Some(k);
            }
            if h.double {
                double = Some(n.ssid.clone());
            }
        }
        ui.space(6.0);
        let sel = self.sel_net.and_then(|k| self.nets.get(k)).cloned();
        let idle = self.busy.is_none();
        let (mut join, mut leave, mut scan) = (false, false, false);
        ui.horizontal(|ui| {
            ui.set_active(idle && on);
            scan = ui.button(tr!("Buscar Redes"));
            ui.set_active(idle && on && i.connected());
            leave = ui.button(tr!("Desconectar"));
            ui.set_active(idle && on && sel.as_ref().is_some_and(|n| !n.in_use));
            join = ui.default_button(tr!("Conectar…"));
            ui.set_active(true);
        });
        if scan {
            self.start(tr!("Buscando redes…").into(), tr!("Busca concluída.").into(), || {
                rede::wifi_list(true);
                Ok(())
            });
        }
        if leave {
            let d = i.device.clone();
            self.start(tr!("Desconectando…").into(), tr!("Desconectado.").into(), move || rede::disconnect(&d));
        }
        if let Some(s) = double.or_else(|| join.then(|| sel.map(|n| n.ssid)).flatten()) {
            if idle {
                self.choose(&s);
            }
        }
    }

    fn tcpip_tab(&mut self, ui: &mut Ui, i: &Iface) {
        const LW: f32 = 170.0;
        let mut m = usize::from(self.manual);
        ui.form_row(tr!("Configurar IPv4"), LW, |ui| {
            if ui.popup(&mut m, &[tr!("Usando DHCP").to_string(), tr!("Manualmente").to_string()], 180.0) {
                self.manual = m == 1;
                self.form_dirty = true;
            }
        });
        ui.space(4.0);
        let labels = [tr!("Endereço IP"), tr!("Máscara de sub-rede"), tr!("Roteador"), tr!("Servidores DNS")];
        let manual = self.manual;
        for (k, l) in labels.iter().enumerate() {
            let mut v = self.form[k].clone();
            ui.push_id(l, |ui| {
                ui.form_row(l, LW, |ui| {
                    if manual {
                        if ui.text_field(&mut v, 200.0) {
                            self.form_dirty = true;
                        }
                    } else {
                        let t = if v.is_empty() { "—".to_string() } else { v.clone() };
                        ui.label(&t);
                    }
                });
            });
            self.form[k] = v;
        }
        if let Some((_, info)) = &self.ip {
            if !info.hwaddr.is_empty() {
                let t = tr!("Endereço MAC: {}", info.hwaddr);
                ui.form_note(LW, &t);
            }
        }
        ui.space(6.0);
        let can = self.form_dirty && self.busy.is_none() && !i.connection.is_empty();
        let mut apply = false;
        let mut revert = false;
        ui.horizontal(|ui| {
            ui.space(LW);
            ui.set_active(can);
            revert = ui.button(tr!("Reverter"));
            apply = ui.default_button(tr!("Aplicar"));
            ui.set_active(true);
        });
        if revert {
            self.load_ip(true);
        }
        if apply {
            let conn = i.connection.clone();
            if !self.manual {
                self.start(tr!("Aplicando…").into(), tr!("Usando DHCP.").into(), move || rede::set_ipv4(&conn, None));
                return;
            }
            let Some(pre) = rede::prefix(&self.form[1]) else {
                self.message = Some((false, tr!("a máscara de sub-rede não é válida (ex.: 255.255.255.0).").into()));
                return;
            };
            if self.form[0].parse::<std::net::Ipv4Addr>().is_err() {
                self.message = Some((false, tr!("o endereço IP não é válido (ex.: 192.168.0.20).").into()));
                return;
            }
            let addr = format!("{}/{pre}", self.form[0].trim());
            let (gw, dns) = (self.form[2].trim().to_string(), self.form[3].replace(' ', ""));
            self.start(tr!("Aplicando…").into(), tr!("Endereço manual aplicado.").into(), move || rede::set_ipv4(&conn, Some((&addr, &gw, &dns))));
        }
    }

    /// The password is asked inside this window (the sheet), and the rest waits for it. With
    /// the system's password window (its own window) the pane stays usable.
    pub fn sheet_open(&self) -> bool {
        self.prompt.is_some() && !matches!(self.prompt_win, Some(Some(_)))
    }

    /// Folha pedindo a senha da rede (por cima do painel).
    pub fn prompt_sheet(&mut self, ui: &mut Ui) {
        let Some((ssid, mut pw)) = self.prompt.clone() else { return };
        // A janela de senha do sistema; sem ela (glove-auth ausente), a folha.
        use glove_config::senha::{Formulario, Pedido, Valores};
        if self.prompt_win.is_none() {
            let title = tr!("A rede “{}” pede uma senha.", ssid);
            self.prompt_win = Some(Pedido::formulario(&Formulario {
                titulo: &title,
                mensagem: tr!("Digite a senha da rede Wi-Fi para conectar."),
                campos: &[(tr!("Senha:"), true)],
                botao: tr!("Conectar"),
                icone: "netutil",
                confirmar: None,
                erro: None,
            }));
        }
        if let Some(Some(w)) = &mut self.prompt_win {
            match w.valores() {
                Valores::Esperando => {
                    ui.wake_after(Duration::from_millis(150));
                    // The window stays usable: a line says where the password is asked, and
                    // Cancelar closes that window.
                    let cw = ui.c.w;
                    let r = Rect::new(20.0, ui.c.h - 34.0, cw - 40.0, 26.0);
                    ui.c.fill(glove_ui::paint::draw::rrect(r.x, r.y, r.w, r.h, 6.0), &glove_ui::paint::draw::solid(rgba(255, 244, 200, 255)));
                    let t = tr!("Digite a senha da rede “{}” na janela Autenticação.", ssid);
                    let t = ui.fonts.ellipsize(&t, 12.0, false, r.w - 120.0);
                    ui.fonts.draw(ui.c, &t, r.x + 10.0, r.y + 17.0, 12.0, false, rgba(60, 50, 10, 255));
                    let mut cancel = false;
                    ui.area(Rect::new(r.x + r.w - 96.0, r.y + 2.0, 90.0, 22.0), |ui| cancel = ui.small_button(tr!("Cancelar")));
                    if cancel {
                        self.prompt = None;
                        self.prompt_win = None;
                    }
                }
                Valores::Cancelado => {
                    self.prompt = None;
                    self.prompt_win = None;
                }
                Valores::Prontos(v) => {
                    self.prompt = None;
                    self.prompt_win = None;
                    if let Some(pw) = v.into_iter().next().filter(|p| !p.is_empty()) {
                        self.join(ssid, Some(pw));
                    }
                }
            }
            return;
        }
        let (w, _) = (ui.c.w, ui.c.h);
        let (sw, sh) = (400.0, 150.0);
        let x = ((w - sw) / 2.0).round();
        let y = 78.0;
        // A folha: sombra suave em volta e os cantos de baixo arredondados.
        ui.sheet_panel(Rect::new(x, y, sw, sh));
        let title = tr!("A rede “{}” pede uma senha.", ssid);
        ui.fonts.draw(ui.c, &title, x + 20.0, y + 26.0, 13.0, true, rgba(20, 20, 20, 255));
        ui.fonts.draw(ui.c, tr!("Senha:"), x + 20.0, y + 62.0, 13.0, false, rgba(20, 20, 20, 255));
        let enter = ui.password_field_in(Rect::new(x + 80.0, y + 46.0, sw - 100.0, 22.0), &mut pw, true);
        let (mut cancel, mut ok) = (false, false);
        ui.area(Rect::new(x + sw - 210.0, y + sh - 40.0, 200.0, 30.0), |ui| {
            ui.horizontal(|ui| {
                cancel = ui.button(tr!("Cancelar"));
                ok = ui.default_button(tr!("Conectar"));
            });
        });
        let esc = ui.keys().iter().any(|k| k.key == glove_ui::ui::Key::Escape);
        if cancel || esc {
            self.prompt = None;
        } else if (ok || enter) && !pw.is_empty() {
            self.prompt = None;
            self.join(ssid, Some(pw));
        } else {
            self.prompt = Some((ssid, pw));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iface(device: &str, state: &str) -> Iface {
        Iface { device: device.into(), kind: "ethernet".into(), state: state.into(), connection: String::new() }
    }

    #[test]
    fn o_status_usa_os_enderecos_lidos_sem_perguntar_no_desenho() {
        let mut r = Rede { addrs: vec![("eth0".into(), "10.0.0.2/24".into()), ("eth1".into(), "10.0.1.2/24".into())], ..Default::default() };
        let (eth0, eth1, eth2) = (iface("eth0", "connected"), iface("eth1", "connected"), iface("eth2", "unavailable"));
        assert_eq!(r.address_of(&eth0), "10.0.0.2/24");
        // Not connected: no address, even with an old one read.
        assert_eq!(r.address_of(&eth2), "");
        // The interface being configured: its own reading comes first.
        r.ip = Some(("eth1".into(), IpInfo { address: "192.168.0.9/24".into(), ..Default::default() }));
        assert_eq!(r.address_of(&eth1), "192.168.0.9/24");
        assert_eq!(r.address_of(&eth0), "10.0.0.2/24");
    }

    fn wifi(ssid: &str) -> Wifi {
        Wifi { ssid: ssid.into(), signal: 50, secure: true, in_use: false }
    }

    fn info(address: &str) -> IpInfo {
        IpInfo { address: address.into(), ..Default::default() }
    }

    #[test]
    fn a_leitura_mantem_a_rede_escolhida_pelo_nome() {
        let wlan = Iface { device: "wlan0".into(), kind: "wifi".into(), state: "connected".into(), connection: "Casa".into() };
        let mut r = Rede::default();
        r.aplicar(FotoRede { ifaces: Some(vec![wlan.clone()]), wifi: Some((Some(true), vec![wifi("Casa"), wifi("Vizinho")])), infos: vec![] });
        r.sel_net = Some(1);
        // The networks come back in another order: the same one stays chosen.
        r.aplicar(FotoRede { ifaces: Some(vec![wlan.clone()]), wifi: Some((Some(true), vec![wifi("Vizinho"), wifi("Café"), wifi("Casa")])), infos: vec![] });
        assert_eq!(r.sel_net, Some(0));
        assert_eq!(r.nets.len(), 3);
        // It is gone: nothing chosen.
        r.aplicar(FotoRede { ifaces: Some(vec![wlan.clone()]), wifi: Some((Some(true), vec![wifi("Café")])), infos: vec![] });
        assert_eq!(r.sel_net, None);
        // A reading without Wi-Fi (no Wi-Fi interface) keeps the last list.
        r.aplicar(FotoRede { ifaces: Some(vec![]), wifi: None, infos: vec![] });
        assert_eq!(r.nets, [wifi("Café")]);
        assert_eq!(r.wifi_on, Some(true));
    }

    #[test]
    fn a_leitura_nao_sobrescreve_o_formulario_sendo_editado() {
        let eth0 = iface("eth0", "connected");
        let foto = |a: &str| FotoRede { ifaces: Some(vec![eth0.clone()]), wifi: None, infos: vec![("eth0".into(), info(a))] };
        let mut r = Rede { show: 1, ..Default::default() };
        r.aplicar(foto("10.0.0.2/24"));
        assert_eq!(r.form[0], "10.0.0.2");
        assert_eq!(r.form[1], "255.255.255.0");
        // The user types a new address: a reading does not undo it.
        r.form[0] = "10.0.0.50".into();
        r.form_dirty = true;
        r.aplicar(foto("10.0.0.3/24"));
        assert_eq!(r.form[0], "10.0.0.50");
        assert!(r.form_dirty);
        // But what is shown about the interface is the new reading.
        assert_eq!(r.ip.as_ref().map(|(_, i)| i.address.as_str()), Some("10.0.0.3/24"));
        assert_eq!(r.addrs, [("eth0".to_string(), "10.0.0.3/24".to_string())]);
        // Not being edited: the form follows the reading.
        r.form_dirty = false;
        r.aplicar(foto("10.0.0.4/24"));
        assert_eq!(r.form[0], "10.0.0.4");
    }

    /// Waits for the reading under way to arrive and takes it.
    fn chegou(r: &mut Rede) -> bool {
        let t = std::time::Instant::now();
        while r.lendo() && t.elapsed() < Duration::from_secs(5) {
            if r.receber() {
                return true;
            }
            std::thread::yield_now();
        }
        false
    }

    #[test]
    fn a_leitura_vem_da_thread_e_a_antiga_e_descartada() {
        let eth0 = iface("eth0", "connected");
        let foto = move |a: &str| FotoRede { ifaces: Some(vec![eth0.clone()]), wifi: None, infos: vec![("eth0".into(), info(a))] };
        let mut r = Rede::default();
        assert!(!r.lido);
        let (a, b) = (foto("10.0.0.1/24"), foto("10.0.0.2/24"));
        // A slow reading, and then a newer one asked for (a job ended): only the newer counts.
        let (go, wait) = std::sync::mpsc::channel::<()>();
        r.pedir_com(true, move || {
            let _ = wait.recv_timeout(Duration::from_secs(5));
            a
        });
        let old = r.lendo.take().unwrap();
        r.pedir_com(true, move || b);
        let g = r.geracao;
        assert!(chegou(&mut r), "a leitura nova muda o painel");
        assert_eq!(r.addrs, [("eth0".to_string(), "10.0.0.2/24".to_string())]);
        // The old one arrives late: dropped (its generation is not the last one).
        go.send(()).unwrap();
        r.lendo = Some(old);
        let t = std::time::Instant::now();
        while r.lendo() && t.elapsed() < Duration::from_secs(5) {
            assert!(!r.receber());
        }
        assert_eq!(r.addrs, [("eth0".to_string(), "10.0.0.2/24".to_string())]);
        assert_eq!(r.geracao, g);
        // The beat does not ask while one is under way; the same reading again changes nothing.
        let same = foto("10.0.0.2/24");
        r.pedir_com(false, move || same);
        r.pedir_com(false, || unreachable!("uma leitura de cada vez"));
        assert!(!chegou(&mut r), "nada mudou: sem redesenho");
    }

    #[test]
    fn frases_de_status() {
        let i = glove_config::rede::Iface { device: "wlp1s0".into(), kind: "wifi".into(), state: "connected".into(), connection: "Casa".into() };
        let (_, t, s) = super::status_line(&i, "192.168.0.5/24");
        assert_eq!(t, "Wi-Fi");
        assert_eq!(s, glove_config::tr!("{} está conectado à rede “{}” e tem o endereço IP {}.", "Wi-Fi", "Casa", "192.168.0.5"));
        let e = glove_config::rede::Iface { device: "eth0".into(), kind: "ethernet".into(), state: "unavailable".into(), connection: String::new() };
        assert_eq!(super::status_line(&e, "").2, glove_config::tr!("O cabo não está conectado."));
    }
}
