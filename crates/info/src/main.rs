//! Informações do Sistema (como o Perfil do Sistema da era): as seções à
//! esquerda e os detalhes de cada uma à direita, lidos de /proc, /sys e de
//! alguns comandos do sistema.

use glove_config::tr;
#[cfg(target_os = "freebsd")]
use std::process::Command;

use glove_ui::{paint::draw::*, run, App, Menu, MenuItem, Rect, Ui, WindowOptions};

#[cfg(not(target_os = "freebsd"))]
mod linux;
#[cfg(not(target_os = "freebsd"))]
use linux::{section, SECTIONS};

#[cfg(target_os = "freebsd")]
const SECTIONS: [&str; 8] = ["Hardware", "Memória", "Gráficos", "Armazenamento", "Rede", "USB", "Áudio", "Software"];

#[cfg(target_os = "freebsd")]
#[allow(dead_code)]
fn read(p: &str) -> String {
    std::fs::read_to_string(p).map(|s| s.trim().to_string()).unwrap_or_default()
}

#[cfg(target_os = "freebsd")]
fn cmd(c: &str, args: &[&str]) -> String {
    Command::new(c).args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

#[cfg(target_os = "freebsd")]
fn gb(kb: u64) -> String {
    format!("{:.1} GB", kb as f64 / 1024.0 / 1024.0).replace('.', glove_config::virgula())
}

/// (rótulo, valor) de cada seção; linhas com rótulo vazio são títulos. On the BSD base
/// the same facts come from sysctl, kenv and the system's tools (glove_config::sys).
#[cfg(target_os = "freebsd")]
pub fn section(i: usize) -> Vec<(String, String)> {
    use glove_config::sys;
    let kv = |k: &str, v: String| (k.to_string(), if v.is_empty() { "—".into() } else { v });
    let dmi = |f: &str| sys::dmi(f).unwrap_or_default();
    match i {
        0 => {
            let mhz = sys::cpu_max_khz().map(|k| format!("{:.2} GHz", k as f64 / 1e6).replace('.', glove_config::virgula())).unwrap_or_default();
            vec![
                kv(tr!("Modelo"), format!("{} {}", dmi("sys_vendor"), dmi("product_name")).trim().to_string()),
                kv(tr!("Processador"), sys::cpu_model().unwrap_or_default()),
                kv(tr!("Velocidade máxima"), mhz),
                kv(tr!("Núcleos"), sys::cpu_cores().map(|n| n.to_string()).unwrap_or_default()),
                kv(tr!("Processadores lógicos"), sys::cpu_logical().to_string()),
                kv("Firmware", format!("{} {}", dmi("bios_vendor"), dmi("bios_version")).trim().to_string()),
                kv(tr!("Número de série"), dmi("product_serial")),
            ]
        }
        1 => {
            let m = sys::memory();
            vec![kv("Total", gb(m.total)), kv(tr!("Disponível"), gb(m.available)), kv(tr!("Em cache"), gb(m.cached)), kv("Swap", tr!("{} ({} livres)", gb(m.swap_total), gb(m.swap_free)))]
        }
        2 => {
            let db = sys::pci_database();
            sys::displays()
                .into_iter()
                .map(|(v, d)| {
                    let (vn, dn) = sys::pci_name(&db, &v, &d);
                    kv("Placa", format!("{vn} {dn}").trim().to_string())
                })
                .collect()
        }
        3 => sys::disks().into_iter().map(|(name, bytes, descr)| kv(&name, format!("{:.0} GB {descr}", bytes as f64 / 1e9).trim().to_string())).collect(),
        4 => {
            let mut v = Vec::new();
            for n in sys::interfaces() {
                v.push((String::new(), n.name.clone()));
                v.push(kv("Estado", if n.up { "conectado".into() } else { "desconectado".into() }));
                v.push(kv(tr!("Endereço IP"), n.ipv4));
                v.push(kv(tr!("Endereço MAC"), n.mac));
            }
            v
        }
        5 => sys::usb_devices().into_iter().map(|n| kv(tr!("Aparelho"), n)).collect(),
        6 => sys::sound_cards().into_iter().map(|n| kv(tr!("Placa de som"), n)).collect(),
        _ => {
            // The BSD origin, said plainly (as Darwin under the Mac).
            let base = format!("{} {}", cmd("uname", &["-s"]).trim(), cmd("uname", &["-r"]).trim());
            let up = sys::uptime_secs();
            vec![
                kv(tr!("Sistema"), format!("Glove OS {}", env!("CARGO_PKG_VERSION"))),
                kv(tr!("Sistema base"), base),
                kv("Kernel", format!("{} ({})", cmd("uname", &["-r"]).trim(), cmd("uname", &["-i"]).trim())),
                kv(tr!("Nome do computador"), glove_config::host_name()),
                kv("Usuário", std::env::var("USER").unwrap_or_default()),
                kv("Ligado há", tr!("{} h {} min", up / 3600, up / 60 % 60)),
            ]
        }
    }
}

struct Info {
    sel: Option<usize>,
    cache: Vec<Option<Vec<(String, String)>>>,
    /// How far the details are scrolled (back to the top on another section).
    scroll: f32,
    shown: usize,
    /// What can be installed (the Welcome catalog), read when a section with actions opens.
    #[cfg(not(target_os = "freebsd"))]
    extras: Option<glove_welcome::extras::Extras>,
    /// The installation window that is open (`glove-welcome --install`).
    #[cfg(not(target_os = "freebsd"))]
    installing: Option<std::process::Child>,
    /// The actions of each section, read once (the Debian channel asks apt).
    #[cfg(not(target_os = "freebsd"))]
    acts: Vec<Option<Vec<Action>>>,
}

/// One thing to install (or undo) under a section.
#[cfg(not(target_os = "freebsd"))]
#[derive(Clone)]
struct Action {
    name: String,
    about: String,
    /// None: already installed. Some(label, arguments of glove-welcome).
    button: Option<(&'static str, Vec<String>)>,
}

/// What a section offers on this computer: the Welcome catalog's, and in Graphics the
/// newest driver from NVIDIA's repository (or the way back to Debian's).
#[cfg(not(target_os = "freebsd"))]
fn section_actions(ex: &glove_welcome::extras::Extras, section: &str) -> Vec<Action> {
    use glove_welcome::extras::{catalog::Id, nvidia};
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
    let rust = glove_welcome::extras::catalog::rust_ready(&home);
    let test = std::env::var_os("GLOVE_TEST").is_some();
    let mut v: Vec<Action> = Id::ALL
        .iter()
        .copied()
        .filter(|id| id.info_sections().contains(&section) && id.shown(&ex.sys))
        .map(|id| {
            let missing = (test && glove_welcome::extras::test_missing(id)) || !id.installed(&ex.sys, rust);
            Action { name: id.name().to_string(), about: id.about(ex.sys.family).to_string(), button: missing.then(|| (tr!("Instalar…"), vec!["--install".to_string(), id.key().to_string()])) }
        })
        .collect();
    if section == "Software" && ex.sys.family == glove_welcome::extras::system::Family::Debian && ex.sys.apt {
        use glove_welcome::extras::backports as bp;
        let (on, ours) = bp::state();
        let arg = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        if !on {
            v.push(Action { name: tr!("Backports do Debian").into(), about: tr!("Versões mais novas do kernel, do Mesa, dos firmwares e do PipeWire, feitas para a estável. Ligar não muda nada sozinho: depois você escolhe o que usar.").into(), button: Some((tr!("Ligar…"), arg(&["--backports", "on"]))) });
        } else {
            for g in bp::Group::ALL {
                let Some(st) = bp::standing(g) else { continue };
                let what = match g {
                    bp::Group::Kernel => tr!("Kernel Linux"),
                    bp::Group::Mesa => "Mesa",
                    bp::Group::Firmware => tr!("Firmwares"),
                    bp::Group::PipeWire => "PipeWire",
                };
                if st.from_backports() {
                    v.push(Action { name: format!("{what} {} ({})", bp::short(&st.installed), tr!("dos backports")), about: tr!("Em uso a versão dos backports. Voltar instala a da estável.").into(), button: Some((tr!("Voltar à Estável…"), arg(&["--backports", "stable", g.key()]))) });
                } else if !st.backports.is_empty() {
                    v.push(Action { name: format!("{what} {} ({})", bp::short(&st.backports), tr!("dos backports")), about: {
                        let now = tr!("Agora: {} (da estável).").replace("{}", &bp::short(&st.installed));
                        let nv = ["nvidia-kernel-dkms", "nvidia-kernel-open-dkms"].iter().any(|p| ex.sys.installed.contains(*p));
                        if g == bp::Group::Kernel && nv { format!("{now} {}", tr!("Com o driver da NVIDIA, o kernel novo só fica se o driver compilar para ele.")) } else { now }
                    }, button: Some((tr!("Usar…"), arg(&["--backports", "use", g.key()]))) });
                }
            }
            if ours {
                v.push(Action { name: tr!("Desligar os backports").into(), about: tr!("Tudo o que veio deles volta à versão da estável, e os backports saem das fontes.").into(), button: Some((tr!("Desligar…"), arg(&["--backports", "off"]))) });
            }
        }
    }
    if section == "Gráficos" {
        if let Some(b) = nvidia::branch(&ex.sys) {
            if nvidia::from_nvidia() {
                v.push(Action { name: tr!("Driver da NVIDIA do repositório dela").into(), about: tr!("Para voltar ao driver do Debian, o de antes (guardado, sem precisar de internet). Reinicie depois.").into(), button: Some((tr!("Voltar ao Debian…"), vec!["--nvidia".into(), "debian".into()])) });
            } else {
                let (name, about) = match b {
                    nvidia::Branch::Legacy580 => (tr!("Driver mais novo da NVIDIA (série 580)"), tr!("A última série para Maxwell e Pascal, do repositório da própria NVIDIA, com a sincronia explícita. Reinicie depois; se não carregar, o Glove volta ao driver do Debian.")),
                    nvidia::Branch::Newest => (tr!("Driver mais novo da NVIDIA"), tr!("A série mais nova, do repositório da própria NVIDIA, com o módulo aberto. Reinicie depois; se não carregar, o Glove volta ao driver do Debian.")),
                };
                v.push(Action { name: name.into(), about: about.into(), button: Some((tr!("Instalar…"), vec!["--nvidia".into(), "latest".into()])) });
            }
        }
    }
    v
}

/// The height of the actions block (0 without actions).
#[cfg(not(target_os = "freebsd"))]
const ACTION_H: f32 = 46.0;

#[cfg(not(target_os = "freebsd"))]
impl Info {
    /// The height the actions of section `i` take (reads the catalog the first time).
    fn actions_of(&mut self, i: usize) -> f32 {
        let name = SECTIONS[i];
        if !["Gráficos", "Áudio", "Rede", "Hardware", "Software"].contains(&name) {
            return 0.0;
        }
        let ex = self.extras.get_or_insert_with(|| glove_welcome::extras::Extras::new(false));
        if ex.notice().is_some() {
            return 0.0;
        }
        let n = self.acts[i].get_or_insert_with(|| section_actions(ex, name)).len();
        if n == 0 { 0.0 } else { 36.0 + n as f32 * ACTION_H }
    }

    /// Under the facts: what can be installed for this section, each with "Instalado" or
    /// "Instalar…" (the installation opens in a window of its own).
    #[allow(clippy::too_many_arguments)]
    fn actions_ui(&mut self, ui: &mut Ui, i: usize, x: f32, mut y: f32, w: f32, top: f32, bottom: f32) {
        // The installation window closed: read again what is installed.
        if let Some(c) = &mut self.installing {
            if c.try_wait().ok().flatten().is_some() {
                self.installing = None;
                self.extras = Some(glove_welcome::extras::Extras::new(false));
                self.cache = vec![None; SECTIONS.len()];
                self.acts = vec![None; SECTIONS.len()];
            } else {
                ui.wake_after(std::time::Duration::from_millis(500));
            }
        }
        let Some(ex) = &self.extras else { return };
        if ex.notice().is_some() {
            return;
        }
        let acts = self.acts[i].clone().unwrap_or_default();
        if acts.is_empty() {
            return;
        }
        let ink = rgba(20, 20, 24, 255);
        let dim = rgba(110, 110, 116, 255);
        if y > top && y < bottom {
            ui.c.hline(x, y, w, rgba(210, 210, 216, 255));
        }
        y += 22.0;
        if y - 13.0 >= top && y <= bottom {
            ui.fonts.draw(ui.c, tr!("Drivers, codecs e firmwares"), x, y, 12.0, true, rgba(40, 40, 46, 255));
        }
        y += 14.0;
        let busy = self.installing.is_some();
        let mut start: Option<Vec<String>> = None;
        // The column of the buttons as wide as the widest of them (as glove-ui measures a
        // button: its text at 13 points and 32 around), so none goes past the right edge.
        let bw = acts
            .iter()
            .filter_map(|a| a.button.as_ref().map(|(l, _)| *l))
            .chain([tr!("Aguarde…")])
            .map(|l| (ui.text_width(l, 13.0, false) + 32.0).ceil())
            .fold(130.0f32, f32::max)
            .min(w * 0.5);
        for act in acts {
            if y >= top && y + ACTION_H - 6.0 <= bottom {
                let name = ui.fonts.ellipsize(&act.name, 12.0, false, w - bw - 16.0);
                ui.fonts.draw(ui.c, &name, x, y + 14.0, 12.0, false, ink);
                let a = ui.fonts.ellipsize(&act.about, 10.5, false, w - bw - 16.0);
                ui.fonts.draw(ui.c, &a, x, y + 30.0, 10.5, false, dim);
                ui.tooltip_if_cut(Rect::new(x, y + 18.0, w - bw - 16.0, 16.0), &act.about, 10.5, false, w - bw - 16.0);
                let br = Rect::new(x + w - bw, y + 6.0, bw, 22.0);
                match act.button {
                    None => {
                        let t = tr!("Instalado");
                        let tw = ui.text_width(t, 11.0, false);
                        ui.fonts.draw(ui.c, t, br.x + br.w - tw, y + 21.0, 11.0, false, rgba(40, 140, 60, 255));
                    }
                    Some((label, args)) => {
                        ui.set_active(!busy);
                        let label = if busy { tr!("Aguarde…") } else { label };
                        let mut clicked = false;
                        ui.area(br, |ui| clicked = ui.button(label));
                        if clicked {
                            start = Some(args);
                        }
                        ui.set_active(true);
                    }
                }
            }
            y += ACTION_H;
        }
        if let Some(args) = start {
            let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("glove-welcome"))).filter(|p| p.exists()).unwrap_or_else(|| "glove-welcome".into());
            match std::process::Command::new(exe).args(args).spawn() {
                Ok(c) => self.installing = Some(c),
                Err(e) => eprintln!("glove-info: glove-welcome: {e}"),
            }
        }
    }
}

impl App for Info {
    fn ui(&mut self, ui: &mut Ui) {
        let (w, h) = (ui.c.w, ui.c.h);
        if ui.keys().iter().any(|k| k.combo == "Ctrl+W") || ui.menu_actions().iter().any(|a| a == "close") {
            ui.close = true;
        }
        if ui.keys().iter().any(|k| k.combo == "Ctrl+R") || ui.menu_actions().iter().any(|a| a == "refresh") {
            self.cache = vec![None; SECTIONS.len()];
            #[cfg(not(target_os = "freebsd"))]
            {
                self.acts = vec![None; SECTIONS.len()];
            }
        }
        let names: Vec<String> = SECTIONS.iter().map(|s| tr(s).to_string()).collect();
        ui.area(Rect::new(10.0, 10.0, 170.0, h - 20.0), |ui| {
            ui.list(&mut self.sel, &names, 170.0, h - 20.0);
        });
        let i = self.sel.unwrap_or(0);
        let rows = self.cache[i].get_or_insert_with(|| section(i)).clone();
        let r = Rect::new(190.0, 10.0, w - 200.0, h - 20.0);
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(rgba(255, 255, 255, 255)));
        ui.c.stroke(rrect(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, 0.0), &solid(rgba(150, 150, 156, 255)), 1.0);
        if i != self.shown {
            self.shown = i;
            self.scroll = 0.0;
        }
        let lw = 170.0;
        // The height of everything: the title rows take 26, the others 19.
        #[cfg(not(target_os = "freebsd"))]
        let actions = self.actions_of(i);
        #[cfg(target_os = "freebsd")]
        let actions = 0.0;
        let content = 52.0 + rows.iter().map(|(k, _)| if k.is_empty() { 26.0 } else { 19.0 }).sum::<f32>() + 10.0 + actions;
        let body = Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0);
        let mut off = self.scroll;
        let inner = ui.scroll_area(body, &mut off, content, 19.0);
        self.scroll = off.clamp(0.0, (content - body.h).max(0.0));
        let top = inner.y;
        let bottom = inner.y + inner.h;
        let mut y = r.y + 26.0 - self.scroll;
        // The title of the section scrolls with the rows.
        if y > top + 4.0 {
            ui.fonts.draw(ui.c, tr(SECTIONS[i]), r.x + 16.0, y, 15.0, true, rgba(20, 20, 24, 255));
        }
        y += 26.0;
        if rows.is_empty() {
            ui.fonts.draw(ui.c, tr!("Nada encontrado."), r.x + 16.0, y, 12.0, false, rgba(130, 130, 136, 255));
        }
        for (k, v) in rows {
            let step = if k.is_empty() { 26.0 } else { 19.0 };
            // Only the rows in view (a row half out at the top or bottom is left out).
            let visible = y - 13.0 >= top && y + 4.0 <= bottom;
            if k.is_empty() {
                y += 6.0;
                if visible {
                    let t = ui.fonts.ellipsize(&v, 12.0, true, inner.w - 32.0);
                    ui.fonts.draw(ui.c, &t, r.x + 16.0, y, 12.0, true, rgba(40, 40, 46, 255));
                }
                y += 20.0;
                continue;
            }
            if visible {
                let t = format!("{k}:");
                let tw = ui.text_width(&t, 11.0, false);
                ui.fonts.draw(ui.c, &t, r.x + lw - tw, y, 11.0, false, rgba(110, 110, 116, 255));
                let v = ui.fonts.ellipsize(&v, 12.0, false, inner.w - lw - 30.0);
                ui.fonts.draw(ui.c, &v, r.x + lw + 10.0, y, 12.0, false, rgba(20, 20, 24, 255));
            }
            y += step;
        }
        #[cfg(not(target_os = "freebsd"))]
        self.actions_ui(ui, i, r.x + 16.0, y + 8.0, inner.w - 32.0, top, bottom);
        #[cfg(target_os = "freebsd")]
        let _ = (top, bottom, actions);
    }

    fn menus(&self) -> Vec<Menu> {
        vec![Menu::new(tr!("Arquivo"), vec![MenuItem::new("refresh", tr!("Atualizar"), "Ctrl+R"), MenuItem::Separator, MenuItem::new("close", tr!("Fechar"), "Ctrl+W")])]
    }
}

/// `glove-info --section graphics` (or any section, by its name in English or Portuguese)
/// opens on it; without it, on Hardware.
fn start_section() -> usize {
    let args: Vec<String> = std::env::args().collect();
    let Some(want) = args.iter().position(|a| a == "--section").and_then(|i| args.get(i + 1)) else { return 0 };
    let want = want.to_lowercase();
    let en = ["hardware", "memory", "graphics", "displays", "storage", "network", "bluetooth", "usb", "audio", "input", "sensors", "power", "games", "software"];
    SECTIONS.iter().position(|s| s.to_lowercase() == want).or_else(|| en.iter().position(|e| *e == want).and_then(|k| SECTIONS.iter().position(|s| *s == linux_name(k)))).unwrap_or(0)
}

/// The Portuguese name (the key in SECTIONS) of the k-th English one.
fn linux_name(k: usize) -> &'static str {
    ["Hardware", "Memória", "Gráficos", "Monitores", "Armazenamento", "Rede", "Bluetooth", "USB", "Áudio", "Entrada", "Sensores", "Energia", "Jogos", "Software"][k]
}

pub fn main() {
    let opts = WindowOptions { title: tr!("Informações do Sistema").into(), app_id: "glove.Info".into(), size: (760, 520), fixed: false, min_size: None };
    if let Err(e) = run(opts, Info { sel: Some(start_section()), cache: vec![None; SECTIONS.len()], scroll: 0.0, shown: usize::MAX, #[cfg(not(target_os = "freebsd"))] extras: None, #[cfg(not(target_os = "freebsd"))] installing: None, #[cfg(not(target_os = "freebsd"))] acts: vec![None; SECTIONS.len()] }) {
        eprintln!("glove-info: {e}");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn secoes_respondem() {
        // Toda seção devolve algo (ou nada) sem travar nem entrar em pânico.
        for i in 0..super::SECTIONS.len() {
            let _ = super::section(i);
        }
        assert!(!super::section(super::SECTIONS.len() - 1).is_empty());
    }
}
