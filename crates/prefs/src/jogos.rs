//! Painel Jogos: o que está instalado para jogar (Steam, GameMode, MangoHud) e o botão que
//! instala o resto (a tela Jogos do Bem-vindo, numa janela própria). Os jogos são uma
//! escolha: o Glove OS não os traz de fábrica.

use glove_config::tr;
use std::path::Path;
use std::process::Command;

use glove_power::gamemode;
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
    pane(ui, Path::new("/usr/bin/apt-get").exists(), gamemode::state());
}

fn pane(ui: &mut Ui, apt: bool, game_mode: gamemode::State) {
    const LW: f32 = 150.0;
    ui.paragraph(tr!("Os apps para jogar não vêm de fábrica: instale só o que vai usar. O modo jogo do Glove (sem animações e sem balões de aviso por cima de um jogo em tela cheia) vale sempre."));
    ui.space(10.0);
    let mut missing = 0;
    for (name, about, files) in items() {
        let done = files.iter().any(|f| Path::new(f).exists());
        if !done {
            missing += 1;
        }
        // Installed without the permission, GameMode does nothing: say it and fix it here.
        let refused = apt && name == "GameMode" && game_mode == gamemode::State::Refused;
        ui.form_row(name, LW, |ui| {
            ui.label(match (done, refused) {
                (_, true) => tr!("Instalado, mas sem permissão para mudar o processador"),
                (true, _) => tr!("Instalado"),
                _ => tr!("Não instalado"),
            });
        });
        ui.form_note(LW, about);
        if refused {
            ui.form_row("", LW, |ui| {
                if ui.button(tr!("Corrigir…")) {
                    let _ = Command::new(sibling("glove-welcome")).args(["--install", "gamemode"]).spawn();
                }
            });
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use glove_ui::paint::gpu::{replay, GCmd};
    use glove_ui::paint::{tiny_skia::Pixmap, Variant};
    use glove_ui::ui::{headless_gpu_frame, Input, Memory};

    /// The pane with GameMode refused and working (GLOVE_SHOTS=FOLDER keeps the pictures).
    #[test]
    fn looks() {
        for (state, shot) in [(gamemode::State::Refused, "games-refused"), (gamemode::State::Ready, "games-ready")] {
            let Some(cmds) = headless_gpu_frame(Variant::Moderno, 700.0, 480.0, 1.5, &Input::default(), &mut Memory::default(), |ui| pane(ui, true, state)) else { return };
            assert!(!cmds.iter().any(|c| matches!(c, GCmd::Image { .. })), "{shot}: painted on the CPU");
            if let Some(dir) = std::env::var_os("GLOVE_SHOTS") {
                let mut pm = Pixmap::new(1050, 720).unwrap();
                replay(&cmds, &mut pm);
                pm.save_png(std::path::PathBuf::from(dir).join(format!("{shot}.png"))).unwrap();
            }
        }
    }
}
