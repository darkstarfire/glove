//! glove-welcome: assistente de primeiro uso (abre na primeira entrada).
//! Passos: boas-vindas, teclado, data e hora, aparência, foto, drivers e codecs,
//! desenvolvimento, instalação e pronto. As escolhas valem na hora (o Glove relê a
//! configuração). `glove-welcome --extras` abre só drivers, desenvolvimento e
//! instalação (o botão de Preferências ▸ Atualização de Software). `glove-welcome --install
//! nvidia,codecs` instala só esses (o Informações do Sistema chama assim), numa janela própria.
//!
//! Com GLOVE_TEST=1 não mexe no sistema (fuso, foto da conta, pacotes): só na configuração.

pub mod extras;

use glove_config::tr;
use std::time::Duration;

use glove_config::Config;
use glove_ui::{
    paint::{
        chrome::avatar,
        draw::{rgba, rrect, solid, Canvas},
        Variant,
    },
    run, App, Rect, Ui, WindowOptions,
};

const W: f32 = 560.0;
const H: f32 = 500.0;

/// Teclados mais comuns (layout, variante, nome).
const LAYOUTS: [(&str, &str, &str); 6] = [
    ("br", "", "Português (Brasil, ABNT2)"),
    ("us", "intl", "Inglês (EUA, internacional)"),
    ("us", "", "Inglês (EUA)"),
    ("pt", "", "Português (Portugal)"),
    ("latam", "", "Espanhol (América Latina)"),
    ("es", "", "Espanhol (Espanha)"),
];

/// Fusos do Brasil (mais o "manter").
const ZONES: [(&str, &str); 7] = [
    ("", "Manter o fuso atual"),
    ("America/Sao_Paulo", "Brasília (São Paulo, Rio, Sul, Nordeste)"),
    ("America/Manaus", "Amazonas (Manaus)"),
    ("America/Cuiaba", "Mato Grosso (Cuiabá)"),
    ("America/Porto_Velho", "Rondônia (Porto Velho)"),
    ("America/Rio_Branco", "Acre (Rio Branco)"),
    ("America/Noronha", "Fernando de Noronha"),
];

/// The screens of the assistant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Hello,
    Keyboard,
    Clock,
    Look,
    Photo,
    Drivers,
    Games,
    Developer,
    Install,
    Ready,
}

const FIRST_USE: [Page; 10] = [Page::Hello, Page::Keyboard, Page::Clock, Page::Look, Page::Photo, Page::Drivers, Page::Games, Page::Developer, Page::Install, Page::Ready];
const EXTRAS_ONLY: [Page; 3] = [Page::Drivers, Page::Developer, Page::Install];
/// Preferências ▸ Jogos: só a tela Jogos e a instalação.
const GAMES_ONLY: [Page; 2] = [Page::Games, Page::Install];
/// Preferências ▸ Atualização de Software ▸ Ferramentas para Programar: só elas.
const DEVELOPER_ONLY: [Page; 2] = [Page::Developer, Page::Install];
/// Quantos avatares para escolher.
const AVATARS: usize = 12;

struct Welcome {
    pages: Vec<Page>,
    step: usize,
    extras: extras::Extras,
    /// Only the extras (`--extras`).
    extras_only: bool,
    config: Config,
    layout: usize,
    zone: usize,
    zone_now: String,
    theme: usize,
    /// None = manter a foto atual.
    avatar: Option<usize>,
    note: Option<String>,
    test: bool,
}

fn current_zone() -> String {
    std::fs::read_link("/etc/localtime")
        .ok()
        .and_then(|p| p.to_string_lossy().split("zoneinfo/").nth(1).map(str::to_string))
        .unwrap_or_else(|| "desconhecido".into())
}

/// Semente de cada avatar da grade (as 6 figuras em cores variadas).
fn seed(i: usize) -> u64 {
    // Figura = coluna; cor deslocada a cada linha (nenhum par se repete).
    let (shape, color) = (i % 6, (i % 6 + 1 + (i / 6) * 3) % 6);
    (shape * 6 + color) as u64
}

impl Welcome {
    fn save(&mut self) {
        let _ = self.config.save();
    }

    /// Ao sair de um passo: aplica o que foi escolhido nele.
    fn page(&self) -> Page {
        self.pages[self.step]
    }

    /// The last screen of choices (the installation comes next).
    fn choices_end(&self) -> bool {
        self.pages.get(self.step + 1) == Some(&Page::Install)
    }

    fn apply(&mut self) {
        match self.page() {
            Page::Keyboard => {
                let (l, v, _) = LAYOUTS[self.layout];
                self.config.keyboard.layout = l.into();
                self.config.keyboard.variant = v.into();
                self.save();
            }
            Page::Clock => {
                let (zone, _) = ZONES[self.zone];
                if !zone.is_empty() && !self.test {
                    let ok = std::process::Command::new("timedatectl").args(["set-timezone", zone]).status().map(|s| s.success()).unwrap_or(false);
                    if !ok {
                        self.note = Some(tr!("Não foi possível mudar o fuso (pode pedir senha de administrador). Dá para mudar depois.").into());
                    }
                }
            }
            Page::Look => {
                self.config.set_appearance(Variant::ALL[self.theme].id());
                self.save();
            }
            Page::Photo => {
                if let Some(i) = self.avatar {
                    if let Err(e) = self.set_photo(i) {
                        self.note = Some(tr!("Não foi possível guardar a foto: {}", e));
                    }
                }
            }
            _ => {}
        }
    }

    /// Grava o avatar em ~/.face (256 px) e avisa o AccountsService (tela de login).
    fn set_photo(&self, i: usize) -> Result<(), String> {
        let home = std::env::var_os("HOME").ok_or("sem HOME")?;
        let path = std::path::PathBuf::from(home).join(".face");
        let mut c = Canvas::new(128.0, 128.0, 2.0).ok_or("canvas")?;
        avatar(&mut c, 0.0, 0.0, 128.0, seed(i));
        c.pm.save_png(&path).map_err(|e| e.to_string())?;
        if !self.test {
            let uid = unsafe_uid();
            let _ = std::process::Command::new("busctl")
                .args(["call", "org.freedesktop.Accounts", &format!("/org/freedesktop/Accounts/User{uid}"), "org.freedesktop.Accounts.User", "SetIconFile", "s"])
                .arg(&path)
                .status();
        }
        Ok(())
    }
}

/// UID do usuário (pelo dono da pasta pessoal, sem libc).
fn unsafe_uid() -> u32 {
    use std::os::unix::fs::MetadataExt;
    std::env::var_os("HOME").and_then(|h| std::fs::metadata(h).ok()).map(|m| m.uid()).unwrap_or(1000)
}

fn title(ui: &mut Ui, t: &str, sub: &str) {
    ui.fonts.draw(ui.c, t, 40.0, 54.0, 20.0, true, rgba(20, 20, 20, 255));
    if !sub.is_empty() {
        let w = ui.c.w;
        let mut y = 76.0;
        // Quebra simples do subtítulo.
        let mut line = String::new();
        for word in sub.split_whitespace() {
            let t = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if ui.text_width(&t, 12.0, false) > w - 80.0 {
                ui.fonts.draw(ui.c, &line, 40.0, y, 12.0, false, rgba(60, 60, 60, 255));
                y += 17.0;
                line = word.to_string();
            } else {
                line = t;
            }
        }
        ui.fonts.draw(ui.c, &line, 40.0, y, 12.0, false, rgba(60, 60, 60, 255));
    }
}

impl App for Welcome {
    fn ui(&mut self, ui: &mut Ui) {
        let w = ui.c.w;
        let accent = ui.theme.accent;
        let mut running = false;
        match self.page() {
            Page::Hello => {
                glove_ui::paint::icons::logo(ui.c, w / 2.0 - 56.0, 64.0, 112.0, accent);
                let t = tr!("Bem-vindo ao Glove");
                let tw = ui.text_width(t, 24.0, true);
                ui.fonts.draw(ui.c, t, (w - tw) / 2.0, 214.0, 24.0, true, rgba(20, 20, 20, 255));
                for (k, line) in [tr!("Em poucos passos você escolhe o teclado, o fuso,"), tr!("a aparência e a sua foto. Tudo pode ser mudado"), tr!("depois nas Preferências.")].iter().enumerate() {
                    let lw = ui.text_width(line, 13.0, false);
                    ui.fonts.draw(ui.c, line, (w - lw) / 2.0, 250.0 + k as f32 * 19.0, 13.0, false, rgba(50, 50, 50, 255));
                }
            }
            Page::Keyboard => {
                title(ui, tr!("Teclado"), tr!("Escolha o teclado que você usa. Ele vale na hora: experimente digitar acentos em qualquer app."));
                let names: Vec<&str> = LAYOUTS.iter().map(|l| tr(l.2)).collect();
                let mut cur = self.layout;
                ui.area(Rect::new(60.0, 120.0, w - 120.0, 240.0), |ui| {
                    ui.radio_group(&mut cur, &names);
                    ui.space(14.0);
                    // The number pad ready from the start, for who wants it.
                    let mut num = self.config.keyboard.num_lock;
                    if ui.checkbox(&mut num, tr!("Ligar o Num Lock ao iniciar a sessão")) {
                        self.config.keyboard.num_lock = num;
                    }
                });
                self.layout = cur;
            }
            Page::Clock => {
                let now = glove_ui::local_time();
                let sub = format!("Agora são {:02}:{:02} no fuso {}.", now.4, now.5, self.zone_now);
                title(ui, tr!("Data e hora"), &sub);
                ui.wake_after(Duration::from_secs(15));
                let names: Vec<&str> = ZONES.iter().map(|z| tr(z.1)).collect();
                let mut cur = self.zone;
                ui.area(Rect::new(60.0, 110.0, w - 120.0, 260.0), |ui| {
                    ui.radio_group(&mut cur, &names);
                });
                self.zone = cur;
            }
            Page::Look => {
                title(ui, tr!("Aparência"), tr!("Escolha o visual das janelas, menus e botões."));
                let names: Vec<&str> = Variant::ALL.iter().map(|v| v.label()).collect();
                let mut cur = self.theme;
                ui.area(Rect::new(60.0, 120.0, w - 120.0, 200.0), |ui| {
                    ui.radio_group(&mut cur, &names);
                });
                if cur != self.theme {
                    // Vale na hora, para ver como fica.
                    self.theme = cur;
                    self.config.set_appearance(Variant::ALL[cur].id());
                    self.save();
                }
            }
            Page::Photo => {
                title(ui, tr!("Sua foto"), tr!("Ela aparece na tela de login e no bloqueio de tela."));
                let (cols, s, gap) = (6, 64.0, 14.0);
                let x0 = (w - (cols as f32 * (s + gap) - gap)) / 2.0;
                for i in 0..AVATARS {
                    let (x, y) = (x0 + (i % cols) as f32 * (s + gap), 110.0 + (i / cols) as f32 * (s + gap));
                    let r = Rect::new(x - 4.0, y - 4.0, s + 8.0, s + 8.0);
                    if self.avatar == Some(i) {
                        ui.c.fill(rrect(r.x, r.y, r.w, r.h, 10.0), &solid(accent));
                    }
                    avatar(ui.c, x, y, s, seed(i));
                    if ui.hit(r).clicked {
                        self.avatar = Some(i);
                    }
                }
                let mut keep = self.avatar.is_none();
                ui.area(Rect::new(x0, 290.0, 300.0, 24.0), |ui| {
                    ui.checkbox(&mut keep, tr!("Manter a foto atual"));
                });
                if keep && self.avatar.is_some() {
                    self.avatar = None;
                }
            }
            Page::Drivers => {
                title(ui, tr!("Drivers e codecs"), tr!("Marque o que quer instalar. Tudo é instalado de uma vez, no fim, com a senha de administrador."));
                self.extras.options_ui(ui, extras::catalog::Screen::Drivers, 112.0, H - 76.0);
            }
            Page::Games => {
                title(ui, tr!("Jogos"), tr!("Para jogar no Glove. Marque só se for jogar: dá para voltar aqui depois em Preferências ▸ Jogos."));
                self.extras.options_ui(ui, extras::catalog::Screen::Games, 112.0, H - 76.0);
            }
            Page::Developer => {
                title(ui, tr!("Desenvolvimento"), tr!("Ferramentas para programar. Marque só o que vai usar: dá para voltar aqui depois em Preferências ▸ Atualização de Software."));
                self.extras.options_ui(ui, extras::catalog::Screen::Developer, 112.0, H - 76.0);
            }
            Page::Install => {
                title(ui, tr!("Instalando"), tr!("Pode continuar usando o computador enquanto isso."));
                running = self.extras.install_ui(ui, 120.0);
            }
            Page::Ready => {
                glove_ui::paint::icons::logo(ui.c, w / 2.0 - 48.0, 72.0, 96.0, accent);
                let t = tr!("Tudo pronto");
                let tw = ui.text_width(t, 24.0, true);
                ui.fonts.draw(ui.c, t, (w - tw) / 2.0, 204.0, 24.0, true, rgba(20, 20, 20, 255));
                let line = tr!("Bom uso! A Busca Rápida (Super+Espaço) acha apps e arquivos.");
                let lw = ui.text_width(line, 13.0, false);
                ui.fonts.draw(ui.c, line, (w - lw) / 2.0, 240.0, 13.0, false, rgba(50, 50, 50, 255));
            }
        }
        if let Some(n) = self.note.clone() {
            let nw = ui.text_width(&n, 11.0, false).min(w - 40.0);
            ui.fonts.draw(ui.c, &n, (w - nw) / 2.0, H - 64.0, 11.0, false, rgba(180, 40, 40, 255));
        }

        // Pontinhos do passo e os botões.
        for i in 0..self.pages.len() {
            let x = 40.0 + i as f32 * 14.0;
            let col = if i == self.step { accent } else { rgba(190, 190, 194, 255) };
            ui.c.fill(glove_ui::paint::draw::circle(x, H - 30.0, 4.0), &solid(col));
        }
        // The extras end the window when there is nothing (more) to install.
        let last = self.step == self.pages.len() - 1 || (self.extras_only && self.choices_end() && !self.extras.has_work());
        let (mut back, mut next, mut retry) = (false, false, false);
        if self.step > 0 && !(last && !self.extras_only) && !running {
            ui.area(Rect::new(w - 260.0, H - 44.0, 100.0, 24.0), |ui| back = ui.button(tr!("Voltar")));
        }
        if self.page() == Page::Install && self.extras.failed() {
            ui.area(Rect::new(w - 410.0, H - 44.0, 120.0, 24.0), |ui| retry = ui.button(tr!("Tentar de Novo")));
        }
        let label = if last && self.extras_only {
            tr!("Concluir")
        } else if last {
            tr!("Começar")
        } else if self.choices_end() && self.extras.has_work() {
            tr!("Instalar")
        } else {
            tr!("Continuar")
        };
        ui.set_active(!running);
        ui.area(Rect::new(w - 150.0, H - 44.0, 120.0, 24.0), |ui| next = ui.default_button(label));
        ui.set_active(true);
        if !running && ui.keys().iter().any(|k| k.key == glove_ui::ui::Key::Enter) {
            next = true;
        }
        if retry {
            self.extras.retry();
        } else if back {
            self.note = None;
            self.step -= 1;
            // The installation is not a place to come back to: it is skipped.
            if self.page() == Page::Install {
                self.extras.install = None;
                self.step -= 1;
            }
        } else if next && !running {
            self.note = None;
            self.apply();
            if last {
                if !self.extras_only {
                    self.config.welcome_done = true;
                    self.save();
                }
                ui.close = true;
            } else if self.choices_end() {
                if self.extras.has_work() {
                    self.extras.begin();
                    self.step += 1;
                } else {
                    // Nothing to install: past the installation.
                    self.extras.install = None;
                    self.step += 2;
                }
            } else {
                self.step += 1;
            }
        }
    }
}

pub fn main() {
    let config = Config::load();
    let layout = LAYOUTS.iter().position(|(l, v, _)| *l == config.keyboard.layout && *v == config.keyboard.variant).unwrap_or(0);
    let theme = Variant::ALL.iter().position(|v| v.id() == config.theme).unwrap_or(0);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let games = args.iter().any(|a| a == "--games");
    // `--install KEY,KEY`: only the installation of those (System Information).
    let install: Option<Vec<extras::catalog::Id>> = args.iter().position(|a| a == "--install").map(|i| args.get(i + 1).map(|v| v.split(',').filter_map(extras::catalog::Id::from_key).collect()).unwrap_or_default());
    let developer = args.iter().any(|a| a == "--developer");
    // `--nvidia latest|debian`: NVIDIA's own driver, or back to Debian's (System Information).
    let nvidia = args.iter().position(|a| a == "--nvidia").and_then(|i| args.get(i + 1)).cloned();
    // `--backports on|off|use GROUP|stable GROUP`: the Debian channel (System Information).
    let backports: Option<(String, String)> = args.iter().position(|a| a == "--backports").and_then(|i| args.get(i + 1).map(|a| (a.clone(), args.get(i + 2).cloned().unwrap_or_default())));
    let extras_only = games || developer || nvidia.is_some() || backports.is_some() || install.is_some() || args.iter().any(|a| a == "--extras");
    let test = std::env::var_os("GLOVE_TEST").is_some();
    let pages = if install.is_some() || nvidia.is_some() || backports.is_some() {
        vec![Page::Install]
    } else if games {
        GAMES_ONLY.to_vec()
    } else if developer {
        DEVELOPER_ONLY.to_vec()
    } else if extras_only {
        EXTRAS_ONLY.to_vec()
    } else {
        FIRST_USE.to_vec()
    };
    let mut extras = extras::Extras::new(test);
    if let Some(which) = &nvidia {
        use extras::nvidia;
        extras.custom = match (which.as_str(), nvidia::branch(&extras.sys)) {
            ("debian", _) => Some(extras::Custom { plan: nvidia::debian_plan(), done: tr!("Pronto: o driver do Debian voltou. Reinicie o computador para usá-lo."), ask: tr!("Voltar ao driver da NVIDIA do Debian.") }),
            ("latest", Some(b)) => Some(extras::Custom { plan: nvidia::latest_plan(b, extras.sys.i386), done: tr!("Pronto: o driver novo da NVIDIA está instalado. Reinicie o computador para usá-lo. Se ele não carregar na partida, o Glove volta sozinho ao driver do Debian."), ask: tr!("Instalar o driver mais novo da NVIDIA, do repositório dela.") }),
            _ => None,
        };
        if extras.has_work() {
            extras.begin();
        }
    }
    if let Some((what, group)) = &backports {
        use extras::backports as bp;
        let code = bp::codename();
        let g = bp::Group::from_key(group);
        extras.custom = match (what.as_str(), g) {
            ("on", _) if !code.is_empty() => Some(extras::Custom { plan: bp::on_plan(&code), done: tr!("Pronto: os backports estão ligados. Nada mudou ainda: escolha o que usar em Software."), ask: tr!("Ligar os backports do Debian.") }),
            ("off", _) => Some(extras::Custom { plan: bp::off_plan(), done: tr!("Pronto: tudo voltou à estável e os backports estão desligados. Reinicie o computador se o kernel mudou."), ask: tr!("Desligar os backports do Debian.") }),
            ("use", Some(g)) if !code.is_empty() => Some(extras::Custom { plan: bp::use_plan(g, &code), done: tr!("Pronto: a versão dos backports está instalada. Reinicie o computador para usá-la."), ask: tr!("Instalar a versão nova, dos backports do Debian.") }),
            ("stable", Some(g)) => Some(extras::Custom { plan: bp::stable_plan(g), done: tr!("Pronto: voltou à versão da estável. Reinicie o computador para usá-la."), ask: tr!("Voltar à versão da estável.") }),
            _ => None,
        };
        if extras.has_work() {
            extras.begin();
        }
    }
    if let Some(ids) = &install {
        for id in ids {
            extras.choose(*id);
        }
        if extras.has_work() {
            extras.begin();
        }
    }
    let app = Welcome { pages, step: 0, extras, extras_only, config, layout, zone: 0, zone_now: current_zone(), theme, avatar: None, note: None, test };
    let title = if backports.is_some() {
        tr!("Canal do Debian")
    } else if nvidia.is_some() {
        tr!("Driver da NVIDIA")
    } else if install.is_some() {
        tr!("Instalar")
    } else if games {
        tr!("Jogos")
    } else if developer {
        tr!("Ferramentas para Programar")
    } else if extras_only {
        tr!("Drivers, Codecs e Ferramentas")
    } else {
        tr!("Bem-vindo")
    };
    let opts = WindowOptions { title: title.into(), app_id: "glove.Welcome".into(), size: (W as u32, H as u32), fixed: true, min_size: None };
    if let Err(e) = run(opts, app) {
        eprintln!("glove-welcome: {e}");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn avatares_diferentes() {
        let s: std::collections::HashSet<u64> = (0..super::AVATARS).map(super::seed).collect();
        assert_eq!(s.len(), super::AVATARS);
    }
}
