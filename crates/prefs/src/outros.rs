//! Painéis de prioridade baixa: Atualização de Software, Disco de
//! Inicialização, Fala e Impressão. O que precisa de administrador abre no
//! Terminal (com sudo), onde a senha é pedida.

use glove_config::tr;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use glove_ui::{Ticks, Ui};

fn sibling(name: &str) -> std::path::PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(name))).filter(|p| p.is_file()).unwrap_or_else(|| name.into())
}

fn has(prog: &str) -> bool {
    Command::new("sh").arg("-c").arg(format!("command -v {prog}")).output().is_ok_and(|o| o.status.success())
}

// ---------------------------------------------------------------------------
// Atualização de Software
// ---------------------------------------------------------------------------

/// (verificar, instalar) para o gerenciador de pacotes do sistema.
/// (Descoberto uma vez: cada consulta roda um shell, e o painel é desenhado a cada quadro.)
fn package_manager() -> Option<(&'static str, &'static str)> {
    static PM: std::sync::OnceLock<Option<(&'static str, &'static str)>> = std::sync::OnceLock::new();
    *PM.get_or_init(find_package_manager)
}

/// Atualizar o sistema inteiro sem perguntas (roda como administrador, pela janela de
/// senha): None no apt, que tem o comando próprio (com o andamento).
fn upgrade_all() -> Option<&'static str> {
    match package_manager()?.0 {
        // Glove OS BSD: the packages (the Glove's with them) and the base system; the
        // freebsd-update of the base runs only when there is a fix for it.
        c if c == crate::atualizar::PKG_CHECK => Some(PKG_UPGRADE),
        "checkupdates" => Some("pacman -Syu --noconfirm"),
        c if c.starts_with("dnf") => Some("dnf -y upgrade --refresh"),
        c if c.starts_with("zypper") => Some("zypper -n update"),
        _ => None,
    }
}

/// O que o apt tem para atualizar, com as listas buscadas agora (sem senha): o apt baixa
/// os índices dos repositórios numa pasta do usuário (~/.cache/glove/apt, começando pelas
/// listas do sistema, se forem mais novas) e confere as assinaturas com as chaves do
/// sistema. As listas do sistema não mudam; o Aplicar as atualiza como administrador.
const APT_CHECK: &str = r#"D="${XDG_CACHE_HOME:-$HOME/.cache}/glove/apt"
mkdir -p "$D/lists/partial" "$D/cache/archives/partial"
for f in /var/lib/apt/lists/*_*; do
  [ -f "$f" ] && [ "$f" -nt "$D/lists/${f##*/}" ] && cp -p "$f" "$D/lists/"
done
O="-o Dir::State::Lists=$D/lists -o Dir::Cache=$D/cache -o Debug::NoLocking=1 -o APT::Sandbox::User=$(id -un)"
timeout 120 apt-get update -qq $O >/dev/null 2>&1
apt list --upgradable $O 2>/dev/null"#;

/// Glove OS BSD: everything the check found, as administrator. The base system is fixed
/// with freebsd-update (from the release sets); its "install" asks nothing when run without
/// a terminal.
const PKG_UPGRADE: &str = "env ASSUME_ALWAYS_YES=yes pkg upgrade -y && \
if freebsd-update --not-running-from-cron fetch | grep -q 'updating to'; then freebsd-update --not-running-from-cron install; fi";

fn find_package_manager() -> Option<(&'static str, &'static str)> {
    if cfg!(target_os = "freebsd") {
        return has("pkg").then_some((crate::atualizar::PKG_CHECK, "sudo pkg upgrade && sudo freebsd-update fetch install"));
    }
    if has("apt") {
        Some((APT_CHECK, "sudo apt update && sudo apt full-upgrade"))
    } else if has("checkupdates") {
        Some(("checkupdates", "sudo pacman -Syu"))
    } else if has("dnf") {
        Some(("dnf -q check-update", "sudo dnf upgrade"))
    } else if has("zypper") {
        Some(("zypper -q list-updates", "sudo zypper update"))
    } else {
        None
    }
}

/// Pacotes com atualização: "nome/versão" do apt ou "nome versão → nova" dos outros.
pub fn parse_updates(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("Listing") && !l.starts_with("Listando") && !l.starts_with("WARNING"))
        .map(|l| {
            // apt: "pacote/origem 1.2-3 amd64 [upgradable from: 1.2-2]"
            match l.split_once('/') {
                Some((name, rest)) => format!("{name} {}", rest.split_whitespace().nth(1).unwrap_or("")),
                None => l.split_whitespace().take(2).collect::<Vec<_>>().join(" "),
            }
        })
        .collect()
}

/// O que o painel está fazendo como administrador.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// Aplicar Atualizações: everything in the list, the system's and the Glove's.
    Aplicar,
    /// Acrescentar o repositório do Glove (fora do Glove OS).
    Repositorio,
    /// Os canais (canais-de-atualizacao): passar ao Testes, voltar ao Estável esperando a
    /// próxima versão estável, ou voltar agora (a última estável, mesmo mais velha).
    CanalTestes,
    CanalEsperar,
    CanalVoltar,
    /// O Glove Init (só no canal Testes): ligar ou desligar a partir do próximo boot.
    InitAtivar,
    InitDesativar,
    /// As mensagens do boot no lugar da tela do Glove (o mostrar_log do /etc/glove/init.toml).
    InitLog(bool),
}

/// O `mostrar_log` do /etc/glove/init.toml.
pub fn init_mostra_log() -> bool {
    std::fs::read_to_string("/etc/glove/init.toml").unwrap_or_default().lines().any(|l| l.split('#').next().unwrap_or("").replace(' ', "") == "mostrar_log=true")
}

/// O programa do Glove Init (só os pacotes do canal Testes o trazem).
pub const GLOVE_INIT: &str = "/usr/lib/glove/glove-init";

/// O estado do Glove Init no grubenv: (ativado, o texto para a tela).
pub fn estado_init() -> (bool, String) {
    let env = std::fs::read_to_string("/boot/grub/grubenv").unwrap_or_default();
    let get = |k: &str| env.lines().find_map(|l| l.strip_prefix(&format!("{k}="))).unwrap_or("").to_string();
    let agora = std::path::Path::new("/run/glove/init").exists();
    let (on, t) = match get("glove_init").as_str() {
        "on" if agora => (true, tr!("Ativado: este boot foi pelo Glove Init.").to_string()),
        "on" => (true, tr!("Ativado: o próximo boot é pelo Glove Init ({} tentativas).", get("glove_init_tries"))),
        "voltou" => (false, tr!("O Glove Init não chegou à área de trabalho e o computador voltou sozinho ao init anterior.").to_string()),
        _ => (false, tr!("Desativado: o boot é pelo systemd, como sempre.").to_string()),
    };
    (on, t)
}

/// A janela da troca de canal (própria, presa às Preferências).
pub const CANAL_WIN: u32 = 4;

/// O pedido de troca de canal, enquanto a janela dele está aberta.
pub struct PedidoCanal {
    /// Para o Testes (senão, de volta ao Estável).
    pub testes: bool,
    /// Na volta: 0 esperar a próxima estável, 1 voltar agora.
    pub como: usize,
    /// A mesma janela para o Glove Init: Some(ligar) (e então o resto não conta).
    pub init: Option<bool>,
}

pub use glove_ui::admin::apt_progress;

/// A package of the Glove (it gets the Glove tag in the list).
pub fn is_glove_package(name: &str) -> bool {
    name == "glove" || name.starts_with("glove-") || name == "jangada"
}

/// The tags of the list: the Glove's in burgundy, the system's in dark green.
const GLOVE_TAG: (u8, u8, u8) = (128, 0, 32);
const SYSTEM_TAG: (u8, u8, u8) = (24, 104, 48);

/// One list of updates: the new Glove from its repository (when newer than the installed
/// one) and what the package manager has, each with its tag. The `glove` and `glove-os`
/// packages are the Glove row already and do not come twice. (glove?, text)
pub fn update_rows(glove: Option<&crate::atualizar::Nova>, packages: &[String]) -> Vec<(bool, String)> {
    let mut rows = Vec::new();
    if let Some(n) = glove {
        let what = n.notas.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
        let what = what.split_once(": ").map_or(what, |(_, w)| w);
        rows.push((true, format!("Glove OS {} — {}", n.versao, what)));
    }
    for p in packages {
        let name = p.split_whitespace().next().unwrap_or("");
        if glove.is_some() && (name == "glove" || name == "glove-os") {
            continue;
        }
        rows.push((is_glove_package(name), p.clone()));
    }
    rows
}

#[derive(Default)]
pub struct Atualizacao {
    result: Arc<Mutex<Option<Vec<String>>>>,
    list: Option<Vec<String>>,
    lendo: bool,
    /// O Glove: a versão nova publicada (buscada ao abrir o painel).
    nova: Arc<Mutex<Option<Result<crate::atualizar::Nova, String>>>>,
    glove: Option<Result<crate::atualizar::Nova, String>>,
    buscando: bool,
    /// O pedido de senha (a operação, o comando e a folha).
    pub prompt: Option<(Op, Vec<String>, crate::admin::Prompt)>,
    job: Option<(Op, std::sync::mpsc::Receiver<crate::admin::Step>)>,
    /// Barra de progresso: fração e o que está fazendo.
    progress: f32,
    fase: String,
    msg: Option<String>,
    /// O Glove mudou: oferece encerrar a sessão.
    atualizado: bool,
    /// A versão instalada e se o repositório do Glove está configurado: perguntados ao
    /// sistema ao abrir e depois de cada operação, não a cada quadro (rolar o painel
    /// rodava o dpkg dezenas de vezes por segundo e ficava lento).
    inst: Option<(String, bool)>,
    /// The row chosen in the list (the Glove row shows what is new in it).
    sel: Option<usize>,
    /// When the installed version was last asked.
    inst_lido: Option<std::time::Instant>,
    /// The channel (read with the installed version) and the request in its window.
    canal: Option<crate::atualizar::Canal>,
    pub pedido_canal: Option<PedidoCanal>,
    pub abrir_janela_canal: bool,
}

impl Atualizacao {
    fn buscar_glove(&mut self) {
        self.inst = None;
        self.buscando = true;
        let r = self.nova.clone();
        std::thread::spawn(move || *r.lock().unwrap() = Some(crate::atualizar::buscar()));
    }

    /// A lista do que o apt tem para atualizar (o que ele já sabe; sem senha).
    fn ler_lista(&mut self) {
        let Some((check, _)) = package_manager() else { return };
        self.lendo = true;
        let r = self.result.clone();
        std::thread::spawn(move || {
            let out = Command::new("sh").arg("-c").arg(check).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
            *r.lock().unwrap() = Some(parse_updates(&out));
        });
    }

    /// The new Glove, when the repository has one newer than the installed version. With
    /// pkg, only once its package is there too (the BSD packages come out a while after the
    /// news of the version).
    fn glove_nova(&self) -> Option<&crate::atualizar::Nova> {
        let inst = self.inst.as_ref().map(|i| i.0.as_str()).unwrap_or("");
        let pkg_ok = crate::atualizar::pacote() != crate::atualizar::Pacote::Pkg || self.list.as_ref().is_some_and(|l| l.iter().any(|p| p.split_whitespace().next() == Some("glove")));
        self.glove.as_ref().and_then(|r| r.as_ref().ok()).filter(|n| pkg_ok && crate::atualizar::mais_nova(&n.versao, inst))
    }

    /// O comando da operação. `versao`: a versão nova do Glove, quando há uma (fora do
    /// apt, o pacote é buscado por ela). None se não há o que rodar (versão inesperada).
    fn comando(op: Op, versao: Option<&str>) -> Option<Vec<String>> {
        use crate::atualizar as a;
        let apt = "DEBIAN_FRONTEND=noninteractive apt-get -o APT::Status-Fd=1 -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold -y";
        let sh = |c: String| vec!["sh".to_string(), "-c".to_string(), c];
        Some(match op {
            // apt: the lists again (the Glove's repository with the others) and everything.
            Op::Aplicar => match upgrade_all() {
                None => sh(format!("apt-get update && {apt} full-upgrade")),
                Some(c) => match versao.filter(|_| a::pacote() != a::Pacote::Apt && a::pacote() != a::Pacote::Nenhum) {
                    Some(v) => sh(format!("{c} && {}", a::script_atualizar(a::pacote(), v, &a::repo_url())?)),
                    None => sh(c.into()),
                },
            },
            Op::Repositorio => crate::atualizar::comando_repositorio(),
            Op::CanalTestes => sh(a::script_canal_testes(&a::repo_url())),
            Op::CanalEsperar => sh(a::script_canal_esperar()),
            Op::CanalVoltar => sh(a::script_canal_voltar_agora()),
            Op::InitAtivar => vec![GLOVE_INIT.to_string(), "ctl".into(), "ativar".into()],
            Op::InitDesativar => vec![GLOVE_INIT.to_string(), "ctl".into(), "desativar".into()],
            Op::InitLog(sim) => vec![GLOVE_INIT.to_string(), "ctl".into(), "config".into(), "mostrar_log".into(), sim.to_string()],
        })
    }

    /// Roda como administrador: direto se o sudo não pede senha, senão pela folha.
    fn como_admin(&mut self, op: Op) {
        self.msg = None;
        let versao = self.glove_nova().map(|n| n.versao.clone());
        let Some(args) = Self::comando(op, versao.as_deref()) else {
            self.msg = Some(tr!("Não deu certo: {}", tr!("A resposta do repositório veio num formato inesperado.")));
            return;
        };
        let what = match op {
            Op::Aplicar => tr!("Instalar as atualizações."),
            Op::Repositorio => tr!("Adicionar o repositório do Glove."),
            Op::CanalTestes => tr!("Receber as versões de teste do Glove."),
            Op::CanalEsperar => tr!("Voltar ao canal Estável do Glove."),
            Op::CanalVoltar => tr!("Voltar agora à última versão estável do Glove."),
            Op::InitAtivar => tr!("Ligar o Glove Init a partir do próximo boot."),
            Op::InitDesativar => tr!("Desligar o Glove Init."),
            Op::InitLog(_) => tr!("Mudar o que aparece na tela durante o boot."),
        };
        match crate::admin::sudo_state() {
            crate::admin::Sudo::Free => self.start(op, args, None),
            crate::admin::Sudo::No => self.msg = Some(tr!("Só uma conta de administrador pode atualizar o sistema.").into()),
            crate::admin::Sudo::Password => self.prompt = Some((op, args, crate::admin::Prompt::new(what.into()))),
        }
    }

    /// O comando informa o andamento (a barra)? Só o apt; os outros mostram o giratório.
    fn com_andamento(op: Op) -> bool {
        (op == Op::Aplicar && upgrade_all().is_none()) || op == Op::CanalVoltar
    }

    fn start(&mut self, op: Op, args: Vec<String>, password: Option<String>) {
        self.progress = 0.0;
        self.fase = match op {
            Op::Repositorio => tr!("Adicionando o repositório…").into(),
            Op::CanalTestes | Op::CanalEsperar => tr!("Trocando de canal…").into(),
            Op::CanalVoltar => tr!("Preparando…").into(),
            Op::InitAtivar | Op::InitDesativar => tr!("Atualizando o menu do GRUB…").into(),
            Op::InitLog(_) => tr!("Salvando…").into(),
            Op::Aplicar if !Self::com_andamento(op) => tr!("Baixando e instalando…").into(),
            Op::Aplicar => tr!("Preparando…").into(),
        };
        self.job = Some((op, crate::admin::run_stream(args, password)));
    }

    /// The window of the channel change (CANAL_WIN). True when it is done (close it).
    pub fn janela_canal(&mut self, ui: &mut Ui) -> bool {
        use glove_ui::{paint::draw::{rgba, solid}, Rect};
        let Some(p) = self.pedido_canal.as_mut() else { return true };
        let (w, h) = (ui.c.w, ui.c.h);
        ui.c.fill_rect(0.0, 0.0, w, h, &solid(ui.theme.body_b));
        if !ui.theme.modern {
            ui.c.pinstripes(0.0, 0.0, w, h, ui.theme.body_a, ui.theme.body_b);
        }
        let ink = rgba(20, 20, 20, 255);
        let testes = p.testes;
        let init = p.init;
        ui.area(Rect::new(20.0, 14.0, w - 40.0, h - 64.0), |ui| {
            if let Some(ligar) = init {
                ui.fonts.draw(ui.c, if ligar { tr!("Ligar o Glove Init?") } else { tr!("Desligar o Glove Init?") }, 20.0, 30.0, 13.0, true, ink);
                ui.space(28.0);
                ui.paragraph(if ligar {
                    tr!("A partir do próximo boot, o Glove Init fica no lugar do systemd. Ele é novo e pode falhar: se não chegar à área de trabalho, o computador reinicia e, em até 3 boots, volta sozinho ao systemd. A entrada de recuperação do menu do GRUB usa sempre o systemd.")
                } else {
                    tr!("O próximo boot volta a ser pelo systemd, como antes.")
                });
            } else if testes {
                ui.fonts.draw(ui.c, tr!("Receber as versões de teste?"), 20.0, 30.0, 13.0, true, ink);
                ui.space(28.0);
                ui.paragraph(tr!("As versões de teste trazem as novidades do Glove antes, mas podem ter defeitos. Você pode voltar ao canal Estável quando quiser."));
            } else {
                ui.fonts.draw(ui.c, tr!("Voltar ao canal Estável?"), 20.0, 30.0, 13.0, true, ink);
                ui.space(28.0);
                ui.radio_group(&mut p.como, &[tr!("Esperar a próxima versão estável (recomendado)"), tr!("Voltar agora à última versão estável")]);
                ui.space(4.0);
                let t = if p.como == 0 {
                    tr!("Nada muda agora. Quando sair a versão estável que passa a de teste, o computador a recebe como uma atualização normal.")
                } else {
                    tr!("Instala a última versão estável, mesmo sendo mais antiga. Antes, o que só existe no canal Testes é desligado (o Glove Init volta ao init anterior). Depois, é preciso encerrar a sessão.")
                };
                ui.paragraph(t);
            }
        });
        let ok_label = match init {
            Some(true) => tr!("Ligar"),
            Some(false) => tr!("Voltar ao systemd"),
            None if testes => tr!("Usar o Canal Testes"),
            None => tr!("Voltar ao Estável"),
        };
        let bw = (ui.fonts.measure(ok_label, 13.0, false) + 32.0).max(70.0).ceil();
        let cw = (ui.fonts.measure(tr!("Cancelar"), 13.0, false) + 32.0).max(70.0).ceil();
        let (mut cancel, mut ok) = (false, false);
        ui.area(Rect::new(w - 20.0 - bw - cw - 8.0, h - 42.0, bw + cw + 8.0, 30.0), |ui| {
            ui.horizontal(|ui| {
                cancel = ui.button(tr!("Cancelar"));
                ok = ui.default_button(ok_label);
            });
        });
        if cancel || ui.keys().iter().any(|k| k.key == glove_ui::ui::Key::Escape) {
            self.pedido_canal = None;
            return true;
        }
        if ok {
            let op = match (init, testes, p.como) {
                (Some(true), _, _) => Op::InitAtivar,
                (Some(false), _, _) => Op::InitDesativar,
                (None, true, _) => Op::CanalTestes,
                (None, false, 0) => Op::CanalEsperar,
                (None, false, _) => Op::CanalVoltar,
            };
            self.pedido_canal = None;
            self.canal = None;
            self.como_admin(op);
            return true;
        }
        false
    }

    pub fn prompt_sheet(&mut self, ui: &mut Ui) {
        if let Some((op, args, mut p)) = self.prompt.take() {
            match p.sheet(ui) {
                crate::admin::Answer::Waiting => self.prompt = Some((op, args, p)),
                crate::admin::Answer::Cancel => {}
                crate::admin::Answer::Password(pw) => self.start(op, args, Some(pw)),
            }
        }
    }

    /// O andamento do comando em curso; no fim, a mensagem e o que muda no painel.
    fn acompanhar(&mut self, ui: &mut Ui) {
        let Some((op, rx)) = self.job.take() else { return };
        let mut done = None;
        while let Ok(step) = rx.try_recv() {
            match step {
                crate::admin::Step::Line(l) => {
                    if let Some((f, t)) = apt_progress(&l) {
                        self.progress = self.progress.max(f.min(1.0));
                        if !t.is_empty() {
                            self.fase = t;
                        }
                    }
                }
                crate::admin::Step::Done(r) => done = Some(r),
            }
        }
        let Some(r) = done else {
            self.job = Some((op, rx));
            ui.wake_after(Duration::from_millis(150));
            return;
        };
        match (op, r) {
            (_, Err(e)) if e.contains("lock") || e.contains("Could not get lock") || e.contains("bloque") => {
                self.msg = Some(tr!("Outro programa está instalando agora (talvez a atualização automática do sistema). Tente de novo em alguns minutos.").into());
            }
            (_, Err(e)) => self.msg = Some(tr!("Não deu certo: {}", e)),
            (Op::Repositorio, Ok(())) => self.msg = Some(tr!("Repositório do Glove adicionado.").into()),
            (Op::InitAtivar, Ok(())) => self.msg = Some(tr!("O Glove Init liga no próximo boot. Se ele não chegar à área de trabalho em 3 tentativas, o computador volta sozinho ao init anterior.").into()),
            (Op::InitDesativar, Ok(())) => self.msg = Some(tr!("Glove Init desligado: o próximo boot é pelo systemd.").into()),
            (Op::InitLog(_), Ok(())) => self.msg = Some(tr!("Vale a partir do próximo boot.").into()),
            (Op::CanalTestes, Ok(())) => self.msg = Some(tr!("Canal Testes. As versões de teste aparecem em Buscar Atualizações.").into()),
            (Op::CanalEsperar, Ok(())) => self.msg = Some(tr!("Canal Estável. A próxima versão estável chega como uma atualização normal.").into()),
            (Op::CanalVoltar, Ok(())) => {
                self.atualizado = true;
                self.msg = Some(tr!("De volta à versão estável. Encerre a sessão e entre de novo para usá-la.").into());
            }
            (Op::Aplicar, Ok(())) => {
                let glove_mudou = self.glove_nova().is_some() || self.list.as_ref().is_some_and(|l| l.iter().any(|p| is_glove_package(p.split_whitespace().next().unwrap_or(""))));
                self.atualizado |= glove_mudou;
                self.msg = Some(if glove_mudou {
                    tr!("Atualizado. Encerre a sessão e entre de novo para usar o Glove novo.").into()
                } else {
                    tr!("Sistema atualizado.").into()
                });
            }
        }
        // Depois de qualquer coisa, relê o que há para atualizar.
        self.sel = None;
        self.glove = None;
        self.buscar_glove();
        self.ler_lista();
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        use crate::atualizar as a;
        // Ao abrir: o que já se sabe (o Glove pelo repositório dele; o sistema pelo apt).
        if self.glove.is_none() && !self.buscando {
            self.buscar_glove();
        }
        if self.list.is_none() && !self.lendo {
            self.ler_lista();
        }
        if let Some(l) = self.result.lock().unwrap().take() {
            self.list = Some(l);
            self.lendo = false;
        }
        if let Some(r) = self.nova.lock().unwrap().take() {
            self.glove = Some(r);
            self.buscando = false;
        }
        if self.buscando || self.lendo {
            ui.wake_after(Duration::from_millis(300));
        }
        self.acompanhar(ui);
        // Asked again now and then: the Glove may have been updated with the pane open (from
        // the Terminal, say), and the old number made the installed version look new.
        if self.job.is_none() && self.inst_lido.is_none_or(|t| t.elapsed() >= Duration::from_secs(5)) {
            self.inst = None;
            self.canal = None;
            self.inst_lido = Some(std::time::Instant::now());
        }
        let (inst, configurado) = self.inst.get_or_insert_with(|| (a::instalada(), a::configurado())).clone();
        let canal = self.canal.get_or_insert_with(a::canal).clone();
        let titulo = match &canal {
            a::Canal::Testes => tr!("Glove OS {} (Testes)", inst),
            _ => format!("Glove OS {inst}"),
        };
        ui.label_ex(&titulo, 13.0, true, glove_ui::paint::draw::rgba(20, 20, 24, 255));
        // The channel (only the apt has the Testes, and only with the Glove repository).
        if a::pacote() == a::Pacote::Apt && configurado {
            ui.space(6.0);
            let busy = self.job.is_some() || self.pedido_canal.is_some();
            let mut escolha = usize::from(canal == a::Canal::Testes);
            ui.horizontal(|ui| {
                ui.label(tr!("Canal:"));
                ui.set_active(!busy);
                if ui.popup(&mut escolha, &[tr!("Estável").to_string(), tr!("Testes").to_string()], 140.0) {
                    let testes = escolha == 1;
                    if testes != (canal == a::Canal::Testes) {
                        self.pedido_canal = Some(PedidoCanal { testes, como: 0, init: None });
                        self.abrir_janela_canal = true;
                    }
                }
                ui.set_active(true);
            });
            if let a::Canal::Esperando(v) = &canal {
                ui.small(&tr!("Esperando a versão estável {} (a instalada é de teste).", v));
            }
            // O Glove Init, para quem está no Testes e com o pacote que o traz.
            if canal == a::Canal::Testes && (std::path::Path::new(GLOVE_INIT).exists() || std::env::var_os("GLOVE_TEST_INIT").is_some()) {
                let (on, texto) = estado_init();
                ui.space(6.0);
                ui.horizontal(|ui| {
                    ui.label(tr!("Glove Init (teste):"));
                    ui.set_active(!busy);
                    if ui.button(if on { tr!("Desativar") } else { tr!("Ativar") }) {
                        self.pedido_canal = Some(PedidoCanal { testes: false, como: 0, init: Some(!on) });
                        self.abrir_janela_canal = true;
                    }
                    ui.set_active(true);
                });
                ui.small(&texto);
                if on {
                    let mut log = init_mostra_log();
                    ui.set_active(!busy);
                    if ui.checkbox(&mut log, tr!("Mostrar as mensagens do boot (no lugar da tela do Glove)")) {
                        self.como_admin(Op::InitLog(log));
                    }
                    ui.set_active(true);
                }
            }
        }
        if a::copia_local_sobrando() {
            ui.space(4.0);
            ui.paragraph(tr!("Atenção: há uma cópia antiga do Glove instalada pelo código em /usr/local, e a sessão a usa no lugar do pacote. Para removê-la, na pasta do código: ./glove-setup-tool.sh desinstalar (remove só a cópia de /usr/local) e reinicie o computador."));
        }
        ui.space(10.0);
        let Some(_) = package_manager() else {
            ui.small(tr!("Não achei o gerenciador de pacotes deste sistema (apt, pacman, dnf, zypper ou pkg)."));
            return;
        };
        let apt = package_manager().is_some_and(|p| p.0 == APT_CHECK);
        let busy = self.job.is_some();
        let glove = self.glove_nova().cloned();
        let packages = self.list.clone().unwrap_or_default();
        let rows = update_rows(glove.as_ref(), &packages);
        let searching = self.list.is_none() || self.glove.is_none();
        // The list: what there is to update, the Glove's and the system's together.
        match () {
            _ if searching && rows.is_empty() => ui.small(tr!("Procurando atualizações…")),
            _ if rows.is_empty() => ui.small(tr!("Tudo em dia.")),
            _ => {
                let t = if rows.len() == 1 { tr!("1 atualização disponível:").to_string() } else { tr!("{} atualizações disponíveis:", rows.len()) };
                ui.label(&t);
            }
        }
        ui.space(4.0);
        let tags: Vec<Option<(String, glove_ui::paint::Color)>> = rows.iter().map(|(g, _)| {
            let ((r, g_, b), name) = if *g { (GLOVE_TAG, "Glove".to_string()) } else { (SYSTEM_TAG, tr!("Sistema").to_string()) };
            Some((name, glove_ui::paint::draw::rgba(r, g_, b, 255)))
        }).collect();
        let texts: Vec<String> = rows.iter().map(|(_, t)| t.clone()).collect();
        ui.list_tagged(&mut self.sel, &texts, &tags, ui.available_width(), 200.0 + crate::grow() * 0.6);
        // The Glove row chosen: what is new in it.
        if let (Some(0), Some(n)) = (self.sel, glove.as_ref()) {
            ui.space(4.0);
            let t = tr!("Novidades da versão {} ({}):", n.versao, n.data);
            ui.small(&t);
            let notes: String = n.notas.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
            ui.paragraph(&notes);
        }
        if glove.is_some() && a::pacote() == a::Pacote::Nenhum {
            ui.space(4.0);
            ui.paragraph(tr!("O Glove foi instalado pelo código neste computador. Para atualizar, na pasta do código: git pull e ./glove-setup-tool.sh instalar"));
        } else if (glove.is_some() && apt || a::pacote() == a::Pacote::Pkg) && !configurado {
            ui.space(4.0);
            ui.small(tr!("Este sistema ainda não recebe as atualizações do Glove pelo gerenciador de pacotes."));
            ui.set_active(!busy);
            if ui.button(tr!("Adicionar o Repositório do Glove")) {
                self.como_admin(Op::Repositorio);
            }
            ui.set_active(true);
        }
        ui.space(8.0);
        // One button: Search, and once there is something, Apply (also after an update
        // that changed the Glove: the lists are read again and may bring more).
        let aplicar = !rows.is_empty();
        ui.set_active(!busy && !(searching && rows.is_empty()));
        let label = if aplicar { tr!("Aplicar Atualizações") } else { tr!("Buscar Atualizações") };
        if ui.default_button(label) {
            if aplicar {
                self.como_admin(Op::Aplicar);
            } else {
                // Buscar de novo (a busca também roda sozinha ao abrir o painel), sem senha.
                self.glove = None;
                self.list = None;
                self.buscar_glove();
                self.ler_lista();
            }
        }
        ui.set_active(true);
        // Em andamento: a barra e o que está sendo feito.
        if busy {
            ui.space(6.0);
            if self.job.as_ref().is_some_and(|j| !Self::com_andamento(j.0)) {
                ui.horizontal(|ui| {
                    ui.spinner(16.0);
                    ui.small(&self.fase);
                });
            } else {
                ui.progress(Some(self.progress), ui.available_width());
                let t = format!("{:.0}%  {}", self.progress * 100.0, self.fase);
                ui.small(&t);
            }
        }
        if let Some(m) = &self.msg {
            ui.space(4.0);
            ui.paragraph(m);
        }
        if self.atualizado && ui.button(tr!("Encerrar Sessão…")) {
            let _ = Command::new(sibling("glove-logout")).arg("logout").spawn();
        }
        // Drivers, codecs and developer tools: the screens of the first-use assistant.
        ui.space(14.0);
        ui.separator();
        ui.space(8.0);
        ui.small(tr!("Drivers de vídeo e de Wi-Fi, codecs de áudio e vídeo e ferramentas para programar."));
        ui.space(4.0);
        // Drivers and codecs live in System Information, beside the hardware they are for.
        #[cfg(not(target_os = "freebsd"))]
        {
            ui.horizontal(|ui| {
                if ui.button(tr!("Drivers e Codecs…")) {
                    let _ = Command::new(sibling("glove-info")).args(["--section", "graphics"]).spawn();
                }
                if ui.button(tr!("Ferramentas para Programar…")) {
                    let _ = Command::new(sibling("glove-welcome")).arg("--developer").spawn();
                }
            });
        }
        #[cfg(target_os = "freebsd")]
        if ui.button(tr!("Drivers, Codecs e Ferramentas…")) {
            let _ = Command::new(sibling("glove-welcome")).arg("--extras").spawn();
        }
    }
}

#[cfg(test)]
mod list_tests {
    #[test]
    fn one_list_with_the_glove_first() {
        let n = crate::atualizar::Nova { versao: "0.15.62".into(), notas: "Glove OS 0.15.62: links que abrem\nmais".into(), data: "2026-12-05".into() };
        let pk = ["glove 0.15.62".to_string(), "glove-mide-icons 1.0".into(), "firefox-esr 140.1".into(), "jangada 0.3".into()];
        let rows = super::update_rows(Some(&n), &pk);
        assert_eq!(rows, [(true, "Glove OS 0.15.62 — links que abrem".to_string()), (true, "glove-mide-icons 1.0".into()), (false, "firefox-esr 140.1".into()), (true, "jangada 0.3".into())]);
        // Without a new Glove from its repository, its package from apt is a row.
        assert_eq!(super::update_rows(None, &pk[..1]), [(true, "glove 0.15.62".to_string())]);
    }
}

#[cfg(test)]
mod apt_tests {
    #[test]
    fn andamento_do_apt() {
        assert_eq!(super::apt_progress("dlstatus:3:40:Baixando firefox"), Some((0.2, "Baixando firefox".into())));
        let (f, t) = super::apt_progress("pmstatus:glove:50.0:Instalando glove").unwrap();
        assert!((f - 0.75).abs() < 1e-6 && t == "Instalando glove");
        assert_eq!(super::apt_progress("Lendo listas de pacotes..."), None);
    }
}

// ---------------------------------------------------------------------------
// Disco de Inicialização
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct BootEntry {
    pub num: String,
    pub name: String,
}

/// Saída do efibootmgr: (atual, entradas).
pub fn parse_efiboot(text: &str) -> (String, Vec<BootEntry>) {
    let current = text.lines().find_map(|l| l.strip_prefix("BootCurrent: ")).unwrap_or("").trim().to_string();
    let entries = text
        .lines()
        .filter_map(|l| {
            // FreeBSD: "+Boot0009* Glove OS" (o "+" marca a atual) e " Boot0001* …".
            let rest = l.trim_start().trim_start_matches('+').strip_prefix("Boot")?;
            let (num, after) = rest.split_at(rest.find(|c: char| !c.is_ascii_hexdigit())?);
            if num.len() != 4 {
                return None;
            }
            let name = after.trim_start_matches('*').trim().split('\t').next().unwrap_or("").trim().to_string();
            Some(BootEntry { num: num.to_string(), name })
        })
        // Só sistemas e discos (sem "Enter Setup", "UEFI Shell"…).
        .filter(|e| !e.name.contains("Setup") && !e.name.contains("Shell") && !e.name.is_empty())
        .collect();
    (current, entries)
}

/// FreeBSD: a saída do `efibootmgr` que o glove_login grava a cada partida.
pub const EFIBOOT_LIST: &str = "/var/run/glove-efiboot";

/// FreeBSD: o comando e, em seguida, a lista gravada de novo (o painel a relê).
fn bsd_efiboot(cmd: &str) -> Vec<String> {
    crate::superuser::sh(format!("{cmd} >/dev/null && efibootmgr > {EFIBOOT_LIST}"))
}

#[derive(Default)]
pub struct Inicializacao {
    loaded: bool,
    current: String,
    entries: Vec<BootEntry>,
    sel: Option<usize>,
    /// O pedido de senha aberto: o comando, se reinicia depois, e a janela de senha.
    pub prompt: Option<(Vec<String>, bool, crate::admin::Prompt)>,
    /// O efibootmgr rodando como administrador (reinicia depois?).
    job: Option<(bool, std::sync::mpsc::Receiver<Result<(), String>>)>,
    msg: Option<String>,
}

impl Inicializacao {
    pub fn ui(&mut self, ui: &mut Ui) {
        if !self.loaded {
            self.loaded = true;
            // FreeBSD: só o root lê o /dev/efi; o glove_login guarda a lista a cada partida
            // (e depois de cada mudança feita aqui).
            let text = if cfg!(target_os = "freebsd") {
                std::fs::read_to_string(EFIBOOT_LIST).ok()
            } else {
                Command::new("efibootmgr").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            };
            if let Some(text) = text {
                let (c, e) = parse_efiboot(&text);
                self.current = c;
                self.entries = e;
                self.sel = self.entries.iter().position(|e| e.num == self.current);
            }
        }
        if self.entries.is_empty() {
            ui.small(tr!("Não foi possível ler as opções de inicialização (precisa de UEFI e do efibootmgr)."));
            return;
        }
        ui.label(tr!("Escolha o sistema para iniciar o computador:"));
        ui.space(6.0);
        let rows: Vec<String> = self.entries.iter().map(|e| if e.num == self.current { tr!("{} (em uso agora)", e.name) } else { e.name.clone() }).collect();
        ui.list(&mut self.sel, &rows, ui.available_width(), 150.0 + crate::grow());
        ui.space(8.0);
        let chosen = self.sel.and_then(|i| self.entries.get(i)).cloned();
        let (mut once, mut always) = (false, false);
        ui.horizontal(|ui| {
            ui.set_active(chosen.is_some());
            always = ui.button(tr!("Usar Sempre…"));
            once = ui.default_button(tr!("Reiniciar Nele…"));
            ui.set_active(true);
        });
        if let (true, Some(e)) = (once, chosen.clone()) {
            let what = tr!("Reiniciar o computador em “{}”.", e.name);
            let args = if cfg!(target_os = "freebsd") { bsd_efiboot(&format!("efibootmgr -n -b {}", e.num)) } else { vec!["efibootmgr".into(), "-n".into(), e.num.clone()] };
            self.como_admin(args, true, what);
        }
        if let (true, Some(e)) = (always, chosen) {
            let rest: Vec<String> = self.entries.iter().filter(|x| x.num != e.num).map(|x| x.num.clone()).collect();
            let order = std::iter::once(e.num.clone()).chain(rest).collect::<Vec<_>>().join(",");
            let what = tr!("Iniciar sempre em “{}”.", e.name);
            let args = if cfg!(target_os = "freebsd") { bsd_efiboot(&format!("efibootmgr -o {order}")) } else { vec!["efibootmgr".into(), "-o".into(), order] };
            self.como_admin(args, false, what);
        }
        // O efibootmgr terminou: a mensagem e, no "Reiniciar Nele", reinicia.
        if let Some((reboot, rx)) = &self.job {
            match rx.try_recv() {
                Ok(Ok(())) => {
                    if *reboot {
                        self.msg = Some(tr!("Reiniciando…").into());
                        let _ = glove_config::power_command("reboot").spawn();
                    } else {
                        self.msg = Some(tr!("Pronto: o computador passa a iniciar nesse sistema.").into());
                        self.loaded = false;
                    }
                    self.job = None;
                }
                Ok(Err(e)) => {
                    self.msg = Some(tr!("Não deu certo: {}", e));
                    self.job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ui.wake_after(Duration::from_millis(200)),
                Err(_) => self.job = None,
            }
        }
        ui.space(4.0);
        match &self.msg {
            Some(m) => ui.small(m),
            None => ui.small(tr!("As mudanças pedem a senha de administrador.")),
        }
    }

    /// Roda o efibootmgr como administrador: direto se o sudo não pede senha, senão pela
    /// janela de senha do sistema.
    fn como_admin(&mut self, args: Vec<String>, reboot: bool, what: String) {
        self.msg = None;
        match crate::admin::sudo_state() {
            crate::admin::Sudo::Free => self.job = Some((reboot, crate::admin::run(args, None))),
            crate::admin::Sudo::No => self.msg = Some(tr!("Só uma conta de administrador pode mudar o disco de inicialização.").into()),
            crate::admin::Sudo::Password => self.prompt = Some((args, reboot, crate::admin::Prompt::new(what))),
        }
    }

    /// A janela de senha aberta (ou a folha, sem o glove-auth).
    pub fn prompt_sheet(&mut self, ui: &mut Ui) {
        if let Some((args, reboot, mut p)) = self.prompt.take() {
            match p.sheet(ui) {
                crate::admin::Answer::Waiting => self.prompt = Some((args, reboot, p)),
                crate::admin::Answer::Cancel => {}
                crate::admin::Answer::Password(pw) => self.job = Some((reboot, crate::admin::run(args, Some(pw)))),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Fala
// ---------------------------------------------------------------------------

/// Vozes do speech-dispatcher em português (e a padrão de cada língua).
fn voices() -> Vec<(String, String)> {
    let out = Command::new("spd-say").arg("-L").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let mut v: Vec<(String, String)> = out
        .lines()
        .skip(1)
        .filter_map(|l| {
            // Colunas alinhadas: nome (pode ter espaços), língua, variante.
            let parts: Vec<&str> = l.split_whitespace().collect();
            if parts.len() < 3 {
                return None;
            }
            let lang = parts[parts.len() - 2];
            let name = parts[..parts.len() - 2].join(" ");
            lang.starts_with("pt").then(|| (name, lang.to_string()))
        })
        .collect();
    v.dedup();
    v
}

#[derive(Default)]
pub struct Fala {
    voices: Option<Vec<(String, String)>>,
    sel: Option<usize>,
    rate: f32,
}

impl Fala {
    pub fn ui(&mut self, ui: &mut Ui) {
        if !has("spd-say") {
            ui.small(tr!("A fala precisa do speech-dispatcher (spd-say) instalado."));
            return;
        }
        let voices = self.voices.get_or_insert_with(voices).clone();
        ui.label(tr!("Voz:"));
        let rows: Vec<String> = voices.iter().map(|v| v.0.clone()).collect();
        if self.sel.is_none() && !rows.is_empty() {
            self.sel = Some(0);
        }
        ui.list(&mut self.sel, &rows, ui.available_width(), 150.0 + crate::grow());
        ui.space(8.0);
        ui.form_row(tr!("Velocidade"), 100.0, |ui| {
            let t = Ticks { count: 5, labels: &[(0.0, tr!("Devagar")), (1.0, tr!("Depressa"))], snap: false };
            ui.slider_ticks(&mut self.rate, -60.0, 60.0, 260.0, &t, true);
        });
        ui.space(8.0);
        if ui.default_button(tr!("Ouvir")) {
            let mut c = Command::new("spd-say");
            c.arg("-r").arg((self.rate.round() as i32).to_string());
            if let Some((name, lang)) = self.sel.and_then(|i| voices.get(i)) {
                c.arg("-l").arg(lang);
                if let Some(variant) = name.split('+').nth(1) {
                    c.arg("-y").arg(variant);
                }
            }
            c.arg("Olá! Esta é a voz do Glove. Que bom ter você por aqui.");
            if let Ok(mut ch) = c.spawn() {
                std::thread::spawn(move || ch.wait());
            }
        }
        ui.space(4.0);
        ui.small(tr!("As vozes vêm do speech-dispatcher; apps que leem texto em voz alta usam a mesma."));
    }
}

// ---------------------------------------------------------------------------
// Impressão
// ---------------------------------------------------------------------------

/// Impressoras do `lpstat -p` e a padrão do `lpstat -d`.
pub fn parse_printers(p: &str, d: &str) -> (Vec<(String, bool)>, Option<String>) {
    let list = p
        .lines()
        .filter_map(|l| {
            let rest = l.strip_prefix("printer ").or_else(|| l.strip_prefix("impressora "))?;
            let name = rest.split_whitespace().next()?.to_string();
            Some((name, rest.contains("idle") || rest.contains("ociosa")))
        })
        .collect();
    let def = d.lines().find_map(|l| l.split_once(": ").map(|(_, n)| n.trim().to_string())).filter(|n| !n.is_empty());
    (list, def)
}

#[derive(Default)]
pub struct Impressao {
    loaded: bool,
    printers: Vec<(String, bool)>,
    default: Option<String>,
    sel: Option<usize>,
    message: Option<String>,
}

impl Impressao {
    fn load(&mut self) {
        let run = |a: &str| Command::new("lpstat").arg(a).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        let (p, d) = parse_printers(&run("-p"), &run("-d"));
        self.printers = p;
        self.default = d;
        self.loaded = true;
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        if !has("lpstat") {
            ui.small(tr!("A impressão precisa do CUPS instalado."));
            return;
        }
        if !self.loaded {
            self.load();
        }
        ui.label(tr!("Impressoras:"));
        let rows: Vec<String> = self
            .printers
            .iter()
            .map(|(n, idle)| format!("{n}{}{}", if Some(n) == self.default.as_ref() { tr!(" (padrão)") } else { "" }, if *idle { "" } else { tr!(" — ocupada") }))
            .collect();
        ui.list(&mut self.sel, &rows, ui.available_width(), 150.0 + crate::grow());
        if rows.is_empty() {
            ui.small(tr!("Nenhuma impressora configurada."));
        }
        ui.space(8.0);
        let chosen = self.sel.and_then(|i| self.printers.get(i)).map(|p| p.0.clone());
        let (mut add, mut def, mut queue) = (false, false, false);
        ui.horizontal(|ui| {
            add = ui.button(tr!("Adicionar…"));
            ui.set_active(chosen.is_some());
            def = ui.button(tr!("Tornar Padrão"));
            queue = ui.button(tr!("Ver Fila…"));
            ui.set_active(true);
        });
        let open = |url: &str| {
            if let Ok(mut c) = Command::new("xdg-open").arg(url).spawn() {
                std::thread::spawn(move || c.wait());
            }
        };
        if add {
            open("http://localhost:631/admin");
        }
        if let (true, Some(p)) = (queue, chosen.clone()) {
            open(&format!("http://localhost:631/printers/{p}"));
        }
        if let (true, Some(p)) = (def, chosen) {
            // lpoptions -d sem root vale só para este usuário (~/.cups/lpoptions).
            self.message = Some(match Command::new("lpoptions").args(["-d", &p]).status() {
                Ok(s) if s.success() => tr!("“{}” é a impressora padrão.", p),
                _ => tr!("Não foi possível mudar a impressora padrão.").into(),
            });
            self.load();
        }
        ui.space(4.0);
        ui.small(tr!("Adicionar e a fila abrem a página do CUPS no navegador."));
        if let Some(m) = &self.message {
            let m = m.clone();
            ui.small(&m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atualizacoes() {
        let u = parse_updates("Listing... Done\nfirefox/resolute-updates 140.0-1 amd64 [upgradable from: 139.0-1]\nlibc6/resolute 2.42-2 amd64 [upgradable from: 2.42-1]\n");
        assert_eq!(u, ["firefox 140.0-1", "libc6 2.42-2"]);
        assert_eq!(parse_updates("linux 6.9.1 -> 6.9.2\n"), ["linux 6.9.1"]);
    }

    #[test]
    fn efiboot() {
        let (c, e) = parse_efiboot("Boot to FW : false\nBootCurrent: 0009\nTimeout    : 0 seconds\nBootOrder  : 0009, 0001\n+Boot0009* Glove OS\n Boot0001* UEFI QEMU DVD-ROM QM00003 \n Boot0000* UiApp\n");
        assert_eq!(c, "0009");
        assert_eq!(e, vec![BootEntry { num: "0009".into(), name: "Glove OS".into() }, BootEntry { num: "0001".into(), name: "UEFI QEMU DVD-ROM QM00003".into() }, BootEntry { num: "0000".into(), name: "UiApp".into() }]);
        let (c, e) = parse_efiboot("BootCurrent: 0003\nTimeout: 2 seconds\nBootOrder: 0003,0001\nBoot0000* Enter Setup\tFvVol\nBoot0001* Internal eMMC\tPciRoot\nBoot0003* Ubuntu\tHD(1)\n");
        assert_eq!(c, "0003");
        assert_eq!(e, [BootEntry { num: "0001".into(), name: "Internal eMMC".into() }, BootEntry { num: "0003".into(), name: "Ubuntu".into() }]);
    }

    #[test]
    fn impressoras() {
        let (l, d) = parse_printers("printer HP_Laser is idle.  enabled since x\nprinter Epson now printing Epson-1.\n", "system default destination: HP_Laser\n");
        assert_eq!(l, [("HP_Laser".to_string(), true), ("Epson".to_string(), false)]);
        assert_eq!(d.as_deref(), Some("HP_Laser"));
    }
}
