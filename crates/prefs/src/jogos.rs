//! Painel Jogos: o que está instalado para jogar (Steam, GameMode, MangoHud) e o botão que
//! instala o resto (a tela Jogos do Bem-vindo, numa janela própria). Os jogos são uma
//! escolha: o Glove OS não os traz de fábrica.

use glove_config::tr;
use std::path::Path;
use std::process::Command;

use glove_ui::Ui;

fn sibling(name: &str) -> std::path::PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(name))).filter(|p| p.is_file()).unwrap_or_else(|| name.into())
}

/// (nome, para que serve, um dos arquivos que ele instala).
fn items() -> [(&'static str, &'static str, &'static [&'static str]); 3] {
    [
        ("Steam", tr!("A loja e o app de jogos da Valve, com o Proton para os jogos do Windows."), &["/usr/games/steam", "/usr/bin/steam"]),
        ("GameMode", tr!("O processador no máximo enquanto um jogo está na frente."), &["/usr/bin/gamemoded"]),
        (tr!("MangoHud e vkcube"), tr!("O ritmo dos quadros por cima do jogo e o cubo de teste do Vulkan."), &["/usr/bin/mangohud"]),
    ]
}

pub fn ui(ui: &mut Ui) {
    const LW: f32 = 150.0;
    ui.paragraph(tr!("Os apps para jogar não vêm de fábrica: instale só o que vai usar. O modo jogo do Glove (sem animações e sem balões de aviso por cima de um jogo em tela cheia) vale sempre."));
    ui.space(10.0);
    let apt = Path::new("/usr/bin/apt-get").exists();
    let mut missing = 0;
    for (name, about, files) in items() {
        let done = files.iter().any(|f| Path::new(f).exists());
        if !done {
            missing += 1;
        }
        ui.form_row(name, LW, |ui| {
            ui.label(if done { tr!("Instalado") } else { tr!("Não instalado") });
        });
        ui.form_note(LW, about);
        ui.space(4.0);
    }
    ui.space(8.0);
    if !apt {
        ui.form_note(LW, tr!("Neste sistema, os jogos vêm pela loja de apps dele."));
        return;
    }
    let label = if missing > 0 { tr!("Instalar Apps de Jogos…") } else { tr!("Ver Apps de Jogos…") };
    ui.form_row("", LW, |ui| {
        if ui.button(label) {
            let _ = Command::new(sibling("glove-welcome")).arg("--games").spawn();
        }
    });
    ui.form_note(LW, tr!("Pede a senha de administrador. A taxa de atualização variável fica em Monitores."));
}
