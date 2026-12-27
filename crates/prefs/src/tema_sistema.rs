//! "Usar a aparência em todo o sistema" (Aparência): a abertura e o desligamento do
//! sistema (o tema do Plymouth) e a tela de login (/etc/glove/login) passam a usar a
//! aparência escolhida. A sessão (abertura, bloqueio e saída) o Glove já segue sozinho
//! pela configuração; estas duas são do sistema e pedem a senha de administrador.
//!
//! O trabalho de administrador é o próprio glove-prefs: `glove-prefs --system-theme LOGIN
//! ABERTURA` (rodado pelo sudo) grava o tema da tela de login e troca o tema do Plymouth.
//! O glove-prefs é um atalho para o glove-apps (um programa só para todos os apps): o
//! comando tem de usar o nome do atalho, senão o glove-apps não sabe quem é.

use glove_config::tr;
use glove_ui::Ui;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// A configuração da tela de login (a do `glove --greeter`).
const LOGIN: &str = "/etc/glove/login/config.toml";
/// Os temas do Plymouth do Glove.
const PLYMOUTH: &str = "/usr/share/plymouth/themes";
/// Instala o tema do menu do GRUB de uma aparência (glove, glove-modern, glove-modern-dark).
const GRUB_THEME: &str = "/usr/share/glove-os/grub-theme";

/// O tema do Plymouth de cada aparência (os clássicos usam o "glove").
pub fn plymouth_de(tema: &str) -> &'static str {
    match tema {
        "modern" => "glove-modern",
        "modern-dark" => "glove-modern-dark",
        _ => "glove",
    }
}

/// Troca a linha `theme = …` do começo de um config.toml (ou a põe no começo).
pub fn trocar_tema(texto: &str, tema: &str) -> String {
    let nova = format!("theme = \"{tema}\"");
    let mut feito = false;
    let mut out: Vec<String> = Vec::new();
    let mut secao = false;
    for l in texto.lines() {
        if l.trim_start().starts_with('[') {
            secao = true;
        }
        if !secao && !feito && l.trim_start().starts_with("theme") && l.contains('=') {
            out.push(nova.clone());
            feito = true;
        } else {
            out.push(l.to_string());
        }
    }
    if !feito {
        out.insert(0, nova);
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

/// Troca (ou põe) `icon_theme` na seção [appearance] de um config.toml. Vazio: os ícones
/// do Glove (o padrão).
pub fn trocar_icones(texto: &str, icones: &str) -> String {
    let nova = format!("icon_theme = \"{icones}\"");
    let mut out: Vec<String> = Vec::new();
    let (mut na_secao, mut achou_secao, mut feito) = (false, false, false);
    for l in texto.lines() {
        let t = l.trim_start();
        if t.starts_with('[') {
            // Saindo da [appearance] sem a linha: entra no fim dela.
            if na_secao && !feito {
                while out.last().is_some_and(|x| x.trim().is_empty()) {
                    out.pop();
                }
                out.push(nova.clone());
                out.push(String::new());
                feito = true;
            }
            na_secao = t.starts_with("[appearance]");
            achou_secao |= na_secao;
        }
        if na_secao && !feito && t.starts_with("icon_theme") && t.contains('=') {
            out.push(nova.clone());
            feito = true;
        } else {
            out.push(l.to_string());
        }
    }
    if na_secao && !feito {
        out.push(nova.clone());
        feito = true;
    }
    if !achou_secao && !feito {
        if out.last().is_some_and(|x| !x.trim().is_empty()) {
            out.push(String::new());
        }
        out.push("[appearance]".into());
        out.push(nova);
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

/// Sets `key = value` in `[section]` of a config.toml (the line, the section or both are
/// added when missing). `value` is written as given (a TOML literal).
pub fn set_in_section(text: &str, section: &str, key: &str, value: &str) -> String {
    let line = format!("{key} = {value}");
    let head = format!("[{section}]");
    let is_key = |t: &str| t.strip_prefix(key).is_some_and(|r| r.trim_start().starts_with('='));
    let mut out: Vec<String> = Vec::new();
    let (mut inside, mut found, mut done) = (false, false, false);
    for l in text.lines() {
        let t = l.trim_start();
        if t.starts_with('[') {
            // Leaving the section without the line: it goes at its end.
            if inside && !done {
                while out.last().is_some_and(|x| x.trim().is_empty()) {
                    out.pop();
                }
                out.push(line.clone());
                out.push(String::new());
                done = true;
            }
            inside = t.starts_with(&head);
            found |= inside;
        }
        if inside && !done && is_key(t) {
            out.push(line.clone());
            done = true;
        } else {
            out.push(l.to_string());
        }
    }
    if inside && !done {
        out.push(line.clone());
        done = true;
    }
    if !found && !done {
        if out.last().is_some_and(|x| !x.trim().is_empty()) {
            out.push(String::new());
        }
        out.push(head);
        out.push(line);
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

/// The lock key notice of a config.toml: on unless `[keyboard] lock_notice = false`.
pub fn lock_notice_in(text: &str) -> bool {
    let mut inside = false;
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            inside = t.starts_with("[keyboard]");
        } else if inside {
            if let Some(v) = t.strip_prefix("lock_notice").and_then(|r| r.trim_start().strip_prefix('=')) {
                return v.trim() != "false";
            }
        }
    }
    true
}

/// The lock key notice of the login screen as written now (None without Glove's login screen).
pub fn login_lock_notice() -> Option<bool> {
    std::fs::read_to_string(LOGIN).ok().map(|t| lock_notice_in(&t))
}

/// As administrator (`glove-prefs --login-lock-notice on|off`): the notice of Caps Lock,
/// Num Lock and Scroll Lock on the login screen.
pub fn lock_notice_as_admin(on: bool) -> Result<(), String> {
    let t = std::fs::read_to_string(LOGIN).map_err(|e| format!("{LOGIN}: {e}"))?;
    std::fs::write(LOGIN, set_in_section(&t, "keyboard", "lock_notice", if on { "true" } else { "false" })).map_err(|e| format!("{LOGIN}: {e}"))
}

/// Como administrador (`glove-prefs --system-theme LOGIN ABERTURA`): a tela de login e o
/// Plymouth (os temas do Glove, se instalados).
pub fn aplicar_como_admin(login: &str, abertura: &str) -> Result<(), String> {
    let mut feito = Vec::new();
    // Without a configuration of its own (the Glove OS installed up to 0.15.127 had none),
    // the login screen gets one: it is the only way it follows the appearance.
    // The folder too: a system installed without it (this one had no /etc/glove/login)
    // kept the classic login screen whatever was chosen.
    let login_dir = Path::new(LOGIN).parent().is_some_and(|d| d.is_dir() || std::fs::create_dir_all(d).is_ok());
    let atual = std::fs::read_to_string(LOGIN).ok().or_else(|| login_dir.then(String::new));
    if let Some(t) = atual {
        // O tema e os ícones dele (Mide nas modernas, Glove nas clássicas), se instalados.
        let mut novo = trocar_tema(&t, login);
        let icones = glove_config::icones_da_aparencia(login);
        if icones.is_empty() || glove_ui::paint::sysicons::has_theme(icones) {
            novo = trocar_icones(&novo, icones);
        }
        std::fs::write(LOGIN, novo).map_err(|e| format!("{LOGIN}: {e}"))?;
        feito.push("login");
    }
    let nome = plymouth_de(abertura);
    let arquivo = format!("{PLYMOUTH}/{nome}/{nome}.plymouth");
    if Path::new(&arquivo).exists() {
        let atual = plymouth_atual();
        if atual != nome {
            if Command::new("plymouth-set-default-theme").arg("--help").output().is_ok() {
                // Debian, Fedora e cia.: troca e refaz o initramfs (-R).
                let ok = Command::new("plymouth-set-default-theme").args(["-R", nome]).status().map_err(|e| e.to_string())?;
                if !ok.success() {
                    return Err(tr!("Não deu para trocar o tema de abertura do sistema.").into());
                }
            } else {
                let _ = Command::new("update-alternatives").args(["--set", "default.plymouth", &arquivo]).status();
                let _ = Command::new("update-initramfs").arg("-u").status();
            }
            feito.push("plymouth");
        }
    }
    // O menu do GRUB com a mesma aparência (o pacote glove-os; só refaz o que mudou).
    if Path::new(GRUB_THEME).exists() && Command::new(GRUB_THEME).arg(nome).status().is_ok_and(|s| s.success()) {
        feito.push("grub");
    }
    eprintln!("glove-prefs: login {login}, abertura {abertura}: {}", if feito.is_empty() { "nada a fazer".to_string() } else { feito.join(", ") });
    Ok(())
}

/// O tema da tela de login gravado agora (o `theme` de /etc/glove/login), ou None sem a
/// tela de login do Glove.
pub fn login_atual() -> Option<String> {
    let t = std::fs::read_to_string(LOGIN).ok()?;
    let l = t.lines().take_while(|l| !l.trim_start().starts_with('[')).find(|l| l.trim_start().starts_with("theme") && l.contains('='))?;
    Some(l.split_once('=')?.1.trim().trim_matches('"').to_string())
}

/// Os temas de abertura do Glove estão instalados (vêm no pacote glove-os)?
pub fn plymouth_do_glove() -> bool {
    Path::new(&format!("{PLYMOUTH}/glove/glove.plymouth")).exists()
}

/// O tema do Plymouth em uso (o nome da pasta), ou vazio.
pub fn plymouth_atual() -> String {
    if let Ok(o) = Command::new("plymouth-set-default-theme").output() {
        let t = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if !t.is_empty() {
            return t;
        }
    }
    std::fs::read_link(format!("{PLYMOUTH}/default.plymouth"))
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_default()
}

/// O que há para mudar no sistema (sem nada disso, nem pede a senha).
pub fn ha_o_que_mudar() -> bool {
    Path::new(LOGIN).exists() || Path::new(LOGIN).parent().is_some_and(|d| d.is_dir()) || login_e_do_glove() || plymouth_do_glove()
}

/// The login screen is Glove's (greetd runs `glove --greeter`), even without its folder yet.
fn login_e_do_glove() -> bool {
    ["/etc/greetd/config.toml", "/run/glove/greetd.toml"].iter().any(|f| std::fs::read_to_string(f).is_ok_and(|t| t.contains("--greeter")))
}

/// O pedido de senha e o trabalho em andamento.
#[derive(Default)]
pub struct TemaSistema {
    pub prompt: Option<(Vec<String>, crate::admin::Prompt)>,
    job: Option<Receiver<Result<(), String>>>,
    pub msg: Option<String>,
    /// O tema de login pedido (para conferir depois de gravar).
    esperado: Option<String>,
    /// The lock key notice asked for the login screen (checked after it is written).
    expected_notice: Option<bool>,
}

impl TemaSistema {
    /// Leva os temas para a tela de login e para a abertura do sistema.
    pub fn aplicar(&mut self, login: &str, abertura: &str) {
        self.msg = None;
        if !ha_o_que_mudar() {
            return;
        }
        // O atalho glove-prefs ao lado do programa (o caminho de verdade é o glove-apps).
        let exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("glove-prefs")))
            .filter(|p| p.exists())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "glove-prefs".into());
        let args = vec![exe, "--system-theme".into(), login.to_string(), abertura.to_string()];
        self.esperado = Some(login.to_string());
        match crate::admin::sudo_state() {
            crate::admin::Sudo::Free => self.job = Some(crate::admin::run(args, None)),
            crate::admin::Sudo::No => self.msg = Some(tr!("A tela de login e a abertura do sistema só mudam com uma conta de administrador.").into()),
            crate::admin::Sudo::Password => self.prompt = Some((args, crate::admin::Prompt::new(tr!("Usar a aparência na tela de login e na abertura do sistema.").into()))),
        }
    }

    /// Switches the lock key notice of the login screen (asks for the password if needed).
    pub fn login_lock_notice(&mut self, on: bool) {
        self.msg = None;
        let exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("glove-prefs")))
            .filter(|p| p.exists())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "glove-prefs".into());
        let args = vec![exe, "--login-lock-notice".into(), if on { "on" } else { "off" }.to_string()];
        self.expected_notice = Some(on);
        match crate::admin::sudo_state() {
            crate::admin::Sudo::Free => self.job = Some(crate::admin::run(args, None)),
            crate::admin::Sudo::No => self.msg = Some(tr!("A tela de login só muda com uma conta de administrador.").into()),
            crate::admin::Sudo::Password => self.prompt = Some((args, crate::admin::Prompt::new(tr!("Mudar o aviso das teclas de trava na tela de login.").into()))),
        }
    }

    pub fn ocupado(&self) -> bool {
        self.job.is_some()
    }

    /// A janela de senha (ou a folha) e o fim do trabalho.
    pub fn prompt_sheet(&mut self, ui: &mut Ui) {
        if let Some((args, mut p)) = self.prompt.take() {
            match p.sheet(ui) {
                crate::admin::Answer::Waiting => self.prompt = Some((args, p)),
                crate::admin::Answer::Cancel => {}
                crate::admin::Answer::Password(pw) => self.job = Some(crate::admin::run(args, Some(pw))),
            }
        }
    }

    /// Confere se o trabalho terminou (chamado pelo painel a cada quadro).
    pub fn andamento(&mut self, ui: &mut Ui) {
        let Some(rx) = &self.job else { return };
        match rx.try_recv() {
            Ok(Ok(())) => {
                if let Some(on) = self.expected_notice.take() {
                    self.msg = Some(if login_lock_notice() == Some(on) { tr!("Pronto: a tela de login foi atualizada.").into() } else { tr!("Não deu certo: a tela de login não mudou.").into() });
                    self.job = None;
                    return;
                }
                // Confere de verdade (antes, um erro no caminho do comando passava como pronto).
                let ok = self.esperado.take().is_none_or(|e| login_atual().as_deref() == Some(e.as_str()));
                self.msg = Some(if ok {
                    tr!("Pronto: a tela de login e a abertura do sistema foram atualizadas.").into()
                } else {
                    tr!("Não deu certo: a tela de login não mudou.").into()
                });
                self.job = None;
            }
            Ok(Err(e)) => {
                self.expected_notice = None;
                self.msg = Some(tr!("Não deu certo: {}", e));
                self.job = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => ui.wake_after(Duration::from_millis(250)),
            Err(_) => self.job = None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_notice_of_the_login_screen() {
        // On when nothing says otherwise.
        assert!(lock_notice_in("theme = \"modern\"\n"));
        assert!(lock_notice_in("[keyboard]\nlayout = \"br\"\n"));
        // A new section, a new line in the section, and the line replaced.
        let off = set_in_section("theme = \"modern\"\n", "keyboard", "lock_notice", "false");
        assert_eq!(off, "theme = \"modern\"\n\n[keyboard]\nlock_notice = false\n");
        assert!(!lock_notice_in(&off));
        let t = "theme = \"x\"\n\n[keyboard]\nlayout = \"br\"\n\n[dock]\nsize = 1\n";
        let off = set_in_section(t, "keyboard", "lock_notice", "false");
        assert_eq!(off, "theme = \"x\"\n\n[keyboard]\nlayout = \"br\"\nlock_notice = false\n\n[dock]\nsize = 1\n");
        assert!(!lock_notice_in(&off));
        let on = set_in_section(&off, "keyboard", "lock_notice", "true");
        assert_eq!(on, "theme = \"x\"\n\n[keyboard]\nlayout = \"br\"\nlock_notice = true\n\n[dock]\nsize = 1\n");
        assert!(lock_notice_in(&on));
        // Another section's key of the same name is not ours.
        assert!(lock_notice_in("[other]\nlock_notice = false\n"));
    }

    #[test]
    fn troca_o_tema_do_login() {
        let t = "theme = \"claro\"\nwallpaper = \"x\"\n\n[appearance]\ntheme_extra = 1\n";
        assert_eq!(trocar_tema(t, "modern"), "theme = \"modern\"\nwallpaper = \"x\"\n\n[appearance]\ntheme_extra = 1\n");
        assert_eq!(trocar_tema("wallpaper = \"x\"\n", "modern-dark"), "theme = \"modern-dark\"\nwallpaper = \"x\"\n");
        assert_eq!(plymouth_de("modern"), "glove-modern");
        assert_eq!(plymouth_de("metal"), "glove");
    }

    #[test]
    fn troca_os_icones_do_login() {
        // Na seção que já existe, no lugar da linha antiga.
        let t = "theme = \"moderno\"\n\n[appearance]\nicon_theme = \"\"\nhighlight = \"azul\"\n\n[keyboard]\nlayout = \"br\"\n";
        assert_eq!(trocar_icones(t, "mide"), "theme = \"moderno\"\n\n[appearance]\nicon_theme = \"mide\"\nhighlight = \"azul\"\n\n[keyboard]\nlayout = \"br\"\n");
        // Na seção sem a linha (e com outra seção depois).
        let t = "theme = \"claro\"\n\n[appearance]\nhighlight = \"azul\"\n\n[keyboard]\nlayout = \"br\"\n";
        assert_eq!(trocar_icones(t, "mide-dark"), "theme = \"claro\"\n\n[appearance]\nhighlight = \"azul\"\nicon_theme = \"mide-dark\"\n\n[keyboard]\nlayout = \"br\"\n");
        // Sem a seção.
        assert_eq!(trocar_icones("theme = \"metal\"\n", ""), "theme = \"metal\"\n\n[appearance]\nicon_theme = \"\"\n");
        assert_eq!(glove_config::icones_da_aparencia("modern-dark"), "mide-dark");
        assert_eq!(glove_config::icones_da_aparencia("graphite"), "");
    }
}
