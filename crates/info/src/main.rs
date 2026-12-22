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
}

impl App for Info {
    fn ui(&mut self, ui: &mut Ui) {
        let (w, h) = (ui.c.w, ui.c.h);
        if ui.keys().iter().any(|k| k.combo == "Ctrl+W") || ui.menu_actions().iter().any(|a| a == "close") {
            ui.close = true;
        }
        if ui.keys().iter().any(|k| k.combo == "Ctrl+R") || ui.menu_actions().iter().any(|a| a == "refresh") {
            self.cache = vec![None; SECTIONS.len()];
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
        let content = 52.0 + rows.iter().map(|(k, _)| if k.is_empty() { 26.0 } else { 19.0 }).sum::<f32>() + 10.0;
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
    let en = ["hardware", "memory", "graphics", "displays", "storage", "network", "bluetooth", "usb", "audio", "input", "sensors", "power", "software"];
    SECTIONS.iter().position(|s| s.to_lowercase() == want).or_else(|| en.iter().position(|e| *e == want).and_then(|k| SECTIONS.iter().position(|s| *s == linux_name(k)))).unwrap_or(0)
}

/// The Portuguese name (the key in SECTIONS) of the k-th English one.
fn linux_name(k: usize) -> &'static str {
    ["Hardware", "Memória", "Gráficos", "Monitores", "Armazenamento", "Rede", "Bluetooth", "USB", "Áudio", "Entrada", "Sensores", "Energia", "Software"][k]
}

pub fn main() {
    let opts = WindowOptions { title: tr!("Informações do Sistema").into(), app_id: "glove.Info".into(), size: (760, 520), fixed: false, min_size: None };
    if let Err(e) = run(opts, Info { sel: Some(start_section()), cache: vec![None; SECTIONS.len()], scroll: 0.0, shown: usize::MAX }) {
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
