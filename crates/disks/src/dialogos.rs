//! Os diálogos das operações do Discos: criar partição, formatar (volume e disco),
//! editar (tipo, nome, marcas, UUID), redimensionar, colar e a saúde. Cada um é uma
//! janela própria, presa à do Discos (regra do Glove: confirmar algo nunca fica dentro
//! da janela do app), e devolve o que fazer quando o usuário confirma; quem faz é a
//! janela do Discos (numa linha à parte).

use crate::formatos;
use glove_config::tr;
use glove_ui::{paint::draw::*, Rect, Ui, WindowOptions};

/// Número da janela dos diálogos (a do Discos é a 0).
pub const DIALOG_WIN: u32 = 10;

/// Tipos de partição para editar: (GPT, MBR, nome). "" = não existe naquela tabela.
pub const TYPES: [(&str, &str, &str); 19] = [
    ("0fc63daf-8483-4772-8e79-3d69d8477de4", "0x83", "Linux"),
    ("4f68bce3-e8cd-4db1-96e7-fbcaf984b709", "", "Linux (raiz, /)"),
    ("933ac7e1-2eb4-4f13-b844-0e14e2aef915", "", "Linux (pessoal, /home)"),
    ("0657fd6d-a4ab-43c4-84e5-0933c84b4f4f", "0x82", "Linux (troca)"),
    ("e6d6d379-f507-44c2-a23c-238f2a3df928", "0x8e", "Linux LVM"),
    ("a19d880f-05fc-4d3b-a006-743f0f84911e", "0xfd", "Linux RAID"),
    ("c12a7328-f81f-11d2-ba4b-00a0c93ec93b", "0xef", "Sistema EFI"),
    ("21686148-6449-6e6f-744e-656564454649", "", "Inicialização da BIOS (GPT)"),
    ("ebd0a0a2-b9e5-4433-87c0-68b6b72699c7", "0x07", "Windows / exFAT / NTFS"),
    ("", "0x0c", "FAT32"),
    ("", "0x0e", "FAT16"),
    ("e3c9e316-0b5c-4db8-817d-f92df00215ae", "", "Reservada do Windows"),
    ("de94bba4-06d1-4d40-a16a-bfd50179d6ac", "0x27", "Recuperação do Windows"),
    ("48465300-0000-11aa-aa11-00306543ecac", "0xaf", "Mac (HFS+)"),
    ("7c3457ef-0000-11aa-aa11-00306543ecac", "", "Mac (APFS)"),
    ("516e7cb6-6ecf-11d6-8ff8-00022d09712b", "0xa5", "FreeBSD (UFS)"),
    ("516e7cba-6ecf-11d6-8ff8-00022d09712b", "", "FreeBSD (ZFS)"),
    ("516e7cb5-6ecf-11d6-8ff8-00022d09712b", "", "FreeBSD (troca)"),
    ("83bd6b9d-7f41-11dc-be0b-001560b84f0f", "", "Inicialização do FreeBSD"),
];

/// Os tipos que a tabela aceita (índices em `TYPES`).
pub fn types_for(gpt: bool) -> Vec<usize> {
    (0..TYPES.len()).filter(|&i| !if gpt { TYPES[i].0 } else { TYPES[i].1 }.is_empty()).collect()
}

/// O tipo atual na lista da tabela (um GUID ou byte que não está nela: `None`).
pub fn type_index(gpt: bool, ptype: &str) -> Option<usize> {
    let t = ptype.to_ascii_lowercase();
    types_for(gpt).into_iter().position(|i| if gpt { TYPES[i].0 == t } else { TYPES[i].1 == t || (t == "0x0b" && TYPES[i].1 == "0x0c") || (t == "0x06" && TYPES[i].1 == "0x0e") })
}

/// As marcas da partição que o Discos mostra: (bit, nome). GPT: atributos da entrada
/// (UEFI 2.10 §5.3.3; 60, 62 e 63 nos dados da Microsoft); MBR: 0x80, a ativa.
pub fn flags_for(gpt: bool) -> Vec<(u32, String)> {
    if gpt {
        vec![
            (0, tr!("Necessária ao sistema (o firmware precisa dela)").into()),
            (2, tr!("Inicializável pela BIOS antiga (legacy_boot)").into()),
            (60, tr!("Só leitura (Windows)").into()),
            (62, tr!("Oculta (Windows)").into()),
            (63, tr!("Não montar sozinha (Windows)").into()),
        ]
    } else {
        vec![(7, tr!("Ativa — inicializável pela BIOS (boot)").into())]
    }
}

/// Nome legível das marcas ligadas.
pub fn flags_text(gpt: bool, flags: u64) -> String {
    let names: Vec<String> = flags_for(gpt).into_iter().filter(|(b, _)| flags & (1u64 << b) != 0).map(|(_, n)| n.split(" (").next().unwrap_or(&n).split(" —").next().unwrap_or(&n).to_string()).collect();
    if names.is_empty() { tr!("Nenhuma").into() } else { names.join(", ") }
}

/// O tipo de partição que combina com o formato (pela chave de `formatos`).
pub fn ptype_for(key: &str, gpt: bool) -> String {
    let t = formatos::get(key).map(|f| f.ptype).unwrap_or(formatos::LINUX_DATA);
    if gpt { t.0.into() } else { t.1.into() }
}

/// Os tipos de partição "de dados" (que o Discos troca ao formatar). Os especiais
/// (EFI, BIOS, recuperação, LVM…) ficam como o usuário deixou.
pub fn generic_ptype(t: &str) -> bool {
    matches!(t.to_ascii_lowercase().as_str(), "0fc63daf-8483-4772-8e79-3d69d8477de4" | "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7" | "0657fd6d-a4ab-43c4-84e5-0933c84b4f4f" | "0x83" | "0x07" | "0x0b" | "0x0c" | "0x0e" | "0x06" | "0x82" | "")
}

/// Tamanho digitado em GB ("12", "12,5", "12.5") para bytes.
pub fn parse_gb(t: &str) -> Option<u64> {
    let v: f64 = t.trim().replace(',', ".").trim_end_matches(|c: char| c.is_alphabetic() || c == ' ').parse().ok()?;
    (v > 0.0).then(|| (v * 1e9) as u64)
}

/// MiB digitados ("0", "100") para bytes; vazio = 0.
pub fn parse_mib(t: &str) -> Option<u64> {
    if t.trim().is_empty() {
        return Some(0);
    }
    let t = t.trim().trim_end_matches(|c: char| c.is_alphabetic() || c == ' ');
    let v: f64 = t.replace(',', ".").parse().ok()?;
    (v >= 0.0).then(|| (v.round() as u64) * 1024 * 1024)
}

pub fn gb_text(n: u64) -> String {
    format!("{:.1}", n as f64 / 1e9).replace('.', glove_config::virgula())
}

/// Os jeitos de criar uma partição numa tabela MBR: ("primary"|"extended"|"logical").
pub fn kind_name(k: &str) -> String {
    match k {
        "primary" => tr!("Primária").into(),
        "extended" => tr!("Estendida (guarda partições lógicas)").into(),
        "logical" => tr!("Lógica").into(),
        o => o.into(),
    }
}

pub enum Dialog {
    /// No espaço livre: tamanho, espaço antes, formato, nome e (MBR) o jeito.
    NewPart { offset: u64, max: u64, gpt: bool, table: String, size: String, before: String, fs: usize, name: String, kinds: Vec<&'static str>, kind: usize },
    /// Formatar um volume (apaga o conteúdo).
    Format { block: String, what: String, size: u64, fs: usize, name: String, zero: bool },
    /// Formatar o disco inteiro: tabela nova (GPT ou MBR), opção de zerar.
    /// Formatar o disco inteiro: tabela nova (GPT, MBR ou nenhuma) e um volume do disco
    /// todo no formato escolhido (como o Apagar do Utilitário de Disco), opção de zerar.
    FormatDisk { block: String, what: String, size: u64, scheme: usize, fs: usize, name: String, zero: bool },
    /// Tipo, nome, marcas e UUID da partição.
    Edit { block: String, gpt: bool, kind: usize, unknown: Option<String>, show_name: bool, name: String, flags: u64, fstype: String, new_uuid: bool },
    /// Novo tamanho, entre o mínimo e o máximo.
    Resize { block: String, fs: String, min: u64, max: u64, size: String },
    /// Colar a partição copiada num espaço livre.
    Paste { src: String, what: String, src_size: u64, table: String, offset: u64, max: u64, gpt: bool, ptype: String, size: String, kinds: Vec<&'static str>, kind: usize, grows: bool },
    /// A saúde do disco (SMART/NVMe), com o teste rápido.
    Health { drive: String, nvme: bool, title: String, rows: Vec<(String, String)> },
}

/// O que fazer depois de confirmar.
pub enum Do {
    NewPart { table: String, offset: u64, size: u64, ptype: String, kind: String, fs: String, name: String },
    Format { block: String, fs: String, name: String, zero: bool },
    /// `fs` vazio: só a tabela (ou o disco vazio, sem tabela).
    FormatDisk { block: String, scheme: String, zero: bool, fs: String, name: String },
    Edit { block: String, ptype: Option<String>, name: String, flags: u64, new_uuid: bool },
    Resize { block: String, fs: String, size: u64 },
    Paste { src: String, table: String, offset: u64, size: u64, ptype: String, kind: String },
    SelfTest { drive: String, nvme: bool },
}

pub enum Answer {
    Waiting,
    Cancel,
    Go(Do),
}

/// A lista dos formatos, com "falta instalar" nos que o computador não cria.
fn format_names() -> Vec<String> {
    formatos::ALL.iter().map(|f| if formatos::missing(f.key).is_some() { tr!("{} (falta instalar)", formatos::desc(f.key)) } else { formatos::desc(f.key) }).collect()
}

/// Corta o nome no tamanho que o formato aceita (enquanto se digita).
fn limit_label(key: &str, name: &mut String) {
    if let Some(f) = formatos::get(key).filter(|f| f.kind != "vfat" && name.chars().count() > f.label_max) {
        *name = name.chars().take(f.label_max).collect();
    }
}

/// O problema do formato escolhido para este tamanho (programa faltando, tamanho).
fn format_problem(key: &str, size: u64) -> Option<String> {
    formatos::missing(key).or_else(|| formatos::size_problem(key, size))
}

impl Dialog {
    /// A janela do diálogo: título e tamanho.
    pub fn window_options(&self) -> WindowOptions {
        let (title, size) = match self {
            Dialog::NewPart { gpt, .. } => (tr!("Nova Partição"), (550, if *gpt { 270 } else { 300 })),
            Dialog::Format { .. } => (tr!("Formatar Volume"), (550, 220)),
            Dialog::FormatDisk { .. } => (tr!("Formatar Disco"), (550, 260)),
            Dialog::Edit { gpt, .. } => (tr!("Editar Partição"), (560, if *gpt { 360 } else { 280 })),
            Dialog::Resize { .. } => (tr!("Redimensionar"), (480, 210)),
            Dialog::Paste { gpt, .. } => (tr!("Colar Partição"), (500, if *gpt { 210 } else { 240 })),
            Dialog::Health { rows, .. } => (tr!("Saúde do Disco"), (480, 110 + rows.len() as u32 * 19)),
        };
        WindowOptions { title: title.into(), app_id: "glove.Disks".into(), size, fixed: true, min_size: None }
    }
}

/// Desenha o diálogo na janela inteira e trata OK/Cancelar/Esc.
pub fn window(ui: &mut Ui, d: &mut Dialog) -> Answer {
    let (w, h) = (ui.c.w, ui.c.h);
    ui.c.fill_rect(0.0, 0.0, w, h, &solid(ui.theme.body_b));
    if !ui.theme.modern {
        ui.c.pinstripes(0.0, 0.0, w, h, ui.theme.body_a, ui.theme.body_b);
    }
    let ink = rgba(20, 20, 20, 255);
    let warn = rgba(170, 30, 30, 255);
    let lw = 130.0;
    let mut ok_label = tr!("OK").to_string();
    let mut valid = true;
    let mut go: Option<Do> = None;
    // O aviso em vermelho embaixo do formulário (o que impede confirmar, ou o que se perde).
    let mut problem: Option<String> = None;
    let mut loss: Option<String> = None;
    let (x, y) = (20.0, 0.0);
    ui.area(Rect::new(x, 14.0, w - 40.0, h - 60.0), |ui| match d {
        Dialog::NewPart { offset, max, gpt, table, size, before, fs, name, kinds, kind } => {
            ui.fonts.draw(ui.c, tr!("Nova partição no espaço livre"), x, y + 30.0, 13.0, true, ink);
            ui.space(28.0);
            ui.form_row(tr!("Tamanho (GB):"), lw, |ui| {
                ui.text_field(size, 110.0);
                ui.small(&tr!("até {}", gb_text(*max)));
            });
            ui.form_row(tr!("Livre antes (MiB):"), lw, |ui| {
                ui.text_field(before, 110.0);
            });
            let k = kinds.get(*kind).copied().unwrap_or("");
            if !*gpt && kinds.len() > 1 {
                let names: Vec<String> = kinds.iter().map(|k| kind_name(k)).collect();
                ui.form_row(tr!("Tipo:"), lw, |ui| {
                    ui.popup(kind, &names, 300.0);
                });
            }
            let extended = k == "extended";
            if !extended {
                ui.form_row(tr!("Formato:"), lw, |ui| {
                    ui.popup(fs, &format_names(), 360.0);
                });
                let key = formatos::ALL[*fs].key;
                limit_label(key, name);
                if formatos::ALL[*fs].label_max > 0 {
                    ui.form_row(tr!("Nome:"), lw, |ui| {
                        ui.text_field(name, 200.0);
                    });
                }
            }
            ok_label = tr!("Criar").into();
            let skip = parse_mib(before);
            if skip.is_none() {
                problem = Some(tr!("O espaço antes deve ser um número de MiB.").into());
            }
            let skip = skip.unwrap_or(0).min(*max);
            let room = max.saturating_sub(skip);
            let bytes = parse_gb(size).map(|b| b.min(room));
            if bytes.is_none() && problem.is_none() {
                problem = Some(tr!("Digite o tamanho em GB.").into());
            }
            if room < 1024 * 1024 {
                problem = Some(tr!("Não sobra espaço depois do espaço livre antes.").into());
            }
            if let Some(b) = bytes {
                // O tamanho sugerido (todo o espaço) ou quase tudo: o espaço inteiro.
                let b = if size.trim() == gb_text(*max) || room - b < 1_000_000 { room } else { b };
                let key = formatos::ALL[*fs].key;
                if !extended && problem.is_none() {
                    problem = format_problem(key, b);
                }
                let (fs, ptype) = if extended { (String::new(), "0x05".to_string()) } else { (key.to_string(), ptype_for(key, *gpt)) };
                go = Some(Do::NewPart { table: table.clone(), offset: *offset + skip, size: b, ptype, kind: if *gpt { String::new() } else { k.to_string() }, fs, name: name.clone() });
            }
            valid = problem.is_none() && go.is_some();
        }
        Dialog::Format { block, what, size, fs, name, zero } => {
            ui.fonts.draw(ui.c, &tr!("Formatar “{}”", what), x, y + 30.0, 13.0, true, ink);
            ui.space(28.0);
            ui.form_row(tr!("Formato:"), lw, |ui| {
                ui.popup(fs, &format_names(), 360.0);
            });
            let key = formatos::ALL[*fs].key;
            limit_label(key, name);
            if formatos::ALL[*fs].label_max > 0 {
                ui.form_row(tr!("Nome:"), lw, |ui| {
                    ui.text_field(name, 200.0);
                });
            }
            ui.form_row("", lw, |ui| {
                ui.checkbox(zero, tr!("Apagar com zeros (lento, sem volta)"));
            });
            problem = format_problem(key, *size);
            valid = problem.is_none();
            loss = Some(tr!("Tudo o que está neste volume será apagado.").into());
            ok_label = tr!("Formatar").into();
            go = Some(Do::Format { block: block.clone(), fs: key.into(), name: name.clone(), zero: *zero });
        }
        Dialog::FormatDisk { block, what, size, scheme, fs, name, zero } => {
            ui.fonts.draw(ui.c, &tr!("Formatar o disco “{}”", what), x, y + 30.0, 13.0, true, ink);
            ui.space(28.0);
            let schemes = vec![tr!("GPT — computadores com UEFI (recomendado)").to_string(), tr!("MBR — computadores antigos e aparelhos (TV, som)").to_string(), tr!("Nenhuma — o disco inteiro num volume, sem partições").to_string()];
            ui.form_row(tr!("Partições:"), lw, |ui| {
                ui.popup(scheme, &schemes, 360.0);
            });
            ui.form_row(tr!("Formato:"), lw, |ui| {
                ui.popup(fs, &format_names(), 360.0);
            });
            let key = formatos::ALL[*fs].key;
            limit_label(key, name);
            if formatos::ALL[*fs].label_max > 0 {
                ui.form_row(tr!("Nome:"), lw, |ui| {
                    ui.text_field(name, 200.0);
                });
            }
            ui.form_row("", lw, |ui| {
                ui.checkbox(zero, tr!("Apagar com zeros (lento, sem volta)"));
            });
            // O volume ocupa o disco menos o começo (1 MiB) e o fim da tabela.
            let room = if *scheme == 2 { *size } else { size.saturating_sub(2 * 1024 * 1024) };
            problem = if key == "empty" { None } else { format_problem(key, room) };
            valid = problem.is_none();
            loss = Some(tr!("Todas as partições e arquivos deste disco serão apagados.").into());
            ok_label = tr!("Formatar").into();
            let fs_key = if key == "empty" { String::new() } else { key.to_string() };
            go = Some(Do::FormatDisk { block: block.clone(), scheme: ["gpt", "dos", "empty"][*scheme].into(), zero: *zero, fs: fs_key, name: name.clone() });
        }
        Dialog::Edit { block, gpt, kind, unknown, show_name, name, flags, fstype, new_uuid } => {
            ui.fonts.draw(ui.c, tr!("Editar partição"), x, y + 30.0, 13.0, true, ink);
            ui.space(28.0);
            let list = types_for(*gpt);
            let mut names: Vec<String> = list.iter().map(|&i| glove_config::tr_dyn(TYPES[i].2)).collect();
            // Um tipo que não está na lista fica como primeira escolha (sem mudar).
            if let Some(u) = unknown {
                names.insert(0, tr!("{} (como está)", crate::udisks::ptype_name(u)));
            }
            ui.form_row(tr!("Tipo:"), lw, |ui| {
                ui.popup(kind, &names, 360.0);
            });
            if *show_name {
                ui.form_row(tr!("Nome:"), lw, |ui| {
                    ui.text_field(name, 200.0);
                });
            }
            let fl = flags_for(*gpt);
            ui.form_row(tr!("Marcas:"), lw, |ui| {
                for (bit, label) in &fl {
                    let mut on = *flags & (1u64 << bit) != 0;
                    if ui.checkbox(&mut on, label) {
                        *flags ^= 1u64 << bit;
                    }
                }
            });
            let can_uuid = formatos::new_uuid(fstype).is_some();
            if can_uuid {
                ui.form_row(tr!("UUID:"), lw, |ui| {
                    ui.checkbox(new_uuid, tr!("Gerar um UUID novo para o volume"));
                });
            }
            ui.paragraph(tr!("O tipo e as marcas só avisam os sistemas o que a partição guarda; os arquivos não mudam."));
            ok_label = tr!("Mudar").into();
            let off = usize::from(unknown.is_some());
            let ptype = if *kind < off { None } else { list.get(*kind - off).map(|&i| if *gpt { TYPES[i].0 } else { TYPES[i].1 }.to_string()) };
            go = Some(Do::Edit { block: block.clone(), ptype, name: name.clone(), flags: *flags, new_uuid: *new_uuid && can_uuid });
        }
        Dialog::Health { drive, nvme, title, rows } => {
            ui.fonts.draw(ui.c, &tr!("Saúde de “{}”", title), x, y + 30.0, 13.0, true, ink);
            let mut ry = y + 58.0;
            for (k, v) in rows.iter() {
                let t = format!("{k}:");
                let tw = ui.text_width(&t, 12.0, false);
                ui.fonts.draw(ui.c, &t, x + 130.0 - tw, ry, 12.0, false, rgba(80, 80, 86, 255));
                let v = ui.fonts.ellipsize(v, 12.0, false, w - 190.0);
                ui.fonts.draw(ui.c, &v, x + 140.0, ry, 12.0, false, ink);
                ry += 19.0;
            }
            ok_label = tr!("Teste Rápido").into();
            go = Some(Do::SelfTest { drive: drive.clone(), nvme: *nvme });
        }
        Dialog::Resize { block, fs, min, max, size } => {
            ui.fonts.draw(ui.c, tr!("Redimensionar"), x, y + 30.0, 13.0, true, ink);
            ui.space(28.0);
            ui.form_row(tr!("Tamanho (GB):"), lw, |ui| {
                ui.text_field(size, 110.0);
                ui.small(&tr!("de {} a {}", gb_text(*min), gb_text(*max)));
            });
            ui.paragraph(tr!("Os arquivos ficam. Para diminuir, o volume é desmontado e conferido antes; faça uma cópia do que for importante."));
            let b = if size.trim() == gb_text(*max) { Some(*max) } else { parse_gb(size).filter(|b| *b >= *min && *b <= *max + 50_000_000).map(|b| b.min(*max)) };
            valid = b.is_some();
            ok_label = tr!("Redimensionar").into();
            if let Some(b) = b {
                go = Some(Do::Resize { block: block.clone(), fs: fs.clone(), size: b });
            }
        }
        Dialog::Paste { src, what, src_size, table, offset, max, gpt, ptype, size, kinds, kind, grows } => {
            ui.fonts.draw(ui.c, &tr!("Colar a cópia de “{}”", what), x, y + 30.0, 13.0, true, ink);
            ui.space(28.0);
            ui.form_row(tr!("Tamanho (GB):"), lw, |ui| {
                ui.text_field(size, 110.0);
                ui.small(&tr!("de {} a {}", gb_text(*src_size), gb_text(*max)));
            });
            if !*gpt && kinds.len() > 1 {
                let names: Vec<String> = kinds.iter().map(|k| kind_name(k)).collect();
                ui.form_row(tr!("Tipo:"), lw, |ui| {
                    ui.popup(kind, &names, 300.0);
                });
            }
            ui.paragraph(if *grows { tr!("A cópia é feita bloco a bloco; se for maior que a original, o volume ocupa o espaço todo. Ela ganha um UUID novo.") } else { tr!("A cópia é feita bloco a bloco e ganha um UUID novo. Este formato não cresce: o espaço a mais fica sem uso.") });
            let b = if size.trim() == gb_text(*max) { Some(*max) } else { parse_gb(size).filter(|b| *b + 50_000_000 >= *src_size && *b <= *max + 50_000_000).map(|b| b.clamp(*src_size, *max)) };
            if b.is_none() {
                problem = Some(tr!("O tamanho vai de {} a {} GB.", gb_text(*src_size), gb_text(*max)));
            }
            valid = b.is_some();
            ok_label = tr!("Colar").into();
            if let Some(b) = b {
                let k = kinds.get(*kind).copied().unwrap_or("");
                go = Some(Do::Paste { src: src.clone(), table: table.clone(), offset: *offset, size: b, ptype: ptype.clone(), kind: if *gpt { String::new() } else { k.to_string() } });
            }
        }
    });
    // O aviso: o problema que impede confirmar, senão o que vai ser apagado.
    if let Some(t) = problem.as_ref().or(loss.as_ref()) {
        let t = ui.fonts.ellipsize(t, 11.5, true, w - 40.0);
        ui.fonts.draw(ui.c, &t, 20.0, h - 56.0, 11.5, true, warn);
    }
    let (mut cancel, mut ok) = (false, false);
    let close_label = if matches!(d, Dialog::Health { .. }) { tr!("Fechar") } else { tr!("Cancelar") };
    ui.area(Rect::new(w - 260.0, h - 40.0, 245.0, 30.0), |ui| {
        ui.horizontal(|ui| {
            cancel = ui.button(close_label);
            ui.set_active(valid);
            ok = ui.default_button(&ok_label);
            ui.set_active(true);
        });
    });
    if cancel || ui.keys().iter().any(|k| k.key == glove_ui::ui::Key::Escape) {
        return Answer::Cancel;
    }
    if let Some(g) = go.filter(|_| ok && valid) {
        return Answer::Go(g);
    }
    Answer::Waiting
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tamanho_digitado() {
        assert_eq!(parse_gb("12"), Some(12_000_000_000));
        assert_eq!(parse_gb("12,5"), Some(12_500_000_000));
        assert_eq!(parse_gb(" 0.5 GB"), Some(500_000_000));
        assert_eq!(parse_gb("0"), None);
        assert_eq!(parse_gb("abc"), None);
        assert_eq!(parse_mib(""), Some(0));
        assert_eq!(parse_mib("100"), Some(100 * 1024 * 1024));
        assert_eq!(parse_mib("x"), None);
    }

    #[cfg(not(target_os = "freebsd"))]
    #[test]
    fn tipos_e_marcas() {
        assert_eq!(ptype_for("fat32", false), "0x0c");
        assert_eq!(ptype_for("fat16", false), "0x0e");
        assert_eq!(ptype_for("ext4", true), "0fc63daf-8483-4772-8e79-3d69d8477de4");
        assert_eq!(ptype_for("swap", true), "0657fd6d-a4ab-43c4-84e5-0933c84b4f4f");
        // Na lista do MBR não entram os tipos só de GPT, e vice-versa.
        assert!(types_for(false).iter().all(|&i| !TYPES[i].1.is_empty()));
        assert!(types_for(true).iter().all(|&i| !TYPES[i].0.is_empty()));
        assert_eq!(type_index(false, "0x0b").map(|k| TYPES[types_for(false)[k]].2), Some("FAT32"));
        assert_eq!(type_index(true, "C12A7328-F81F-11D2-BA4B-00A0C93EC93B").map(|k| TYPES[types_for(true)[k]].2), Some("Sistema EFI"));
        assert_eq!(type_index(true, "00000000-0000-0000-0000-000000000001"), None);
        assert_eq!(flags_text(false, 0x80), "Ativa");
        assert_eq!(flags_text(true, 1 << 62 | 1 << 2), "Inicializável pela BIOS antiga, Oculta");
        assert!(generic_ptype("0x0C") && !generic_ptype("c12a7328-f81f-11d2-ba4b-00a0c93ec93b"));
    }
}
