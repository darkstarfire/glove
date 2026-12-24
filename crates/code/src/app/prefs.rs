//! The Settings of the Glove Code, in a window of their own (Ctrl+,): the categories at the
//! left with a search over all the options, the options of one at the right. The on/off
//! options come from one table (the name, the key of the `settings.json`, how to read and
//! write it), so the search, the window and the file agree. Each change is saved in the
//! `settings.json` at once and counts in the editor at once.

use crate::core::settings::{self, Autosave, Settings, ThemeMode};
use glove_config::tr;
use glove_ui::paint::draw::{rgba, rrect, solid};
use glove_ui::{Rect, Ui, WindowOptions};

pub const WIN: u32 = 2;

pub fn window() -> WindowOptions {
    WindowOptions { title: tr!("Configurações do Glove Code").into(), app_id: "glove.Code".into(), size: (880, 580), fixed: false, min_size: Some((680, 400)) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Editor,
    Editing,
    Completion,
    Languages,
    Look,
    Files,
    Terminal,
    Keys,
    Import,
}

const SECTIONS: [Section; 9] = [Section::Editor, Section::Editing, Section::Completion, Section::Languages, Section::Look, Section::Files, Section::Terminal, Section::Keys, Section::Import];

fn name(s: Section) -> &'static str {
    match s {
        Section::Editor => tr!("Editor"),
        Section::Editing => tr!("Edição"),
        Section::Completion => tr!("Completar"),
        Section::Languages => tr!("Linguagens"),
        Section::Look => tr!("Aparência"),
        Section::Files => tr!("Arquivos"),
        Section::Terminal => tr!("Terminal"),
        Section::Keys => tr!("Atalhos"),
        Section::Import => tr!("Importar"),
    }
}

/// An on/off option: its section, its name, the key in the `settings.json` (also searched),
/// and how to read and write it.
struct Toggle {
    sec: Section,
    label: fn() -> &'static str,
    key: &'static str,
    get: fn(&Settings) -> bool,
    set: fn(&mut Settings, bool),
}

macro_rules! toggle {
    ($sec:ident, $label:literal, $key:literal, $field:ident) => {
        Toggle { sec: Section::$sec, label: || tr!($label), key: $key, get: |s| s.$field, set: |s, v| s.$field = v }
    };
}

const TOGGLES: &[Toggle] = &[
    toggle!(Editor, "Números de linha", "gutter.line_numbers", line_numbers),
    toggle!(Editor, "Destacar a linha do cursor", "current_line_highlight", highlight_line),
    toggle!(Editor, "Mostrar espaços e tabulações", "show_whitespaces", show_whitespace),
    toggle!(Editor, "Cursor piscando", "cursor_blink", cursor_blink),
    toggle!(Editor, "Guias do recuo", "indent_guides", indent_guides),
    toggle!(Editor, "Minimapa", "minimap", minimap),
    toggle!(Editor, "Cabeçalho fixo do bloco (sticky scroll)", "sticky_scroll", sticky_scroll),
    toggle!(Editor, "Setas de dobrar na margem", "gutter.folds", folding),
    toggle!(Editor, "Destacar o par do parêntese", "match_brackets", match_brackets),
    toggle!(Editor, "Parênteses coloridos pela profundidade", "colorize_brackets", colorize_brackets),
    toggle!(Editor, "Caminho e símbolo acima do editor", "toolbar.breadcrumbs", breadcrumbs),
    toggle!(Editing, "Fechar parênteses e aspas", "use_autoclose", autoclose),
    toggle!(Editing, "Tab pula o fechamento (Tab Out)", "tab_out", tab_out),
    toggle!(Editing, "Recuar as linhas coladas", "auto_indent_on_paste", auto_indent_on_paste),
    toggle!(Editing, "Emmet no HTML e no CSS (Tab)", "emmet", emmet),
    toggle!(Editing, "Fechar as tags do HTML", "auto_close_tags", auto_close_tags),
    toggle!(Editing, "Renomear a tag de fechamento junto", "linked_edits", linked_edits),
    toggle!(Completion, "Abrir a lista ao digitar", "show_completions_on_input", suggest_on_type),
    toggle!(Completion, "Tab anda na lista (Shift+Tab volta)", "completion_tab", completion_tab_accepts),
    toggle!(Completion, "As palavras do arquivo", "word_completions", word_completions),
    toggle!(Completion, "Os trechos (snippets)", "snippet_completions", snippet_completions),
    toggle!(Languages, "Servidores das linguagens", "enable_language_server", lsp),
    toggle!(Languages, "Instalar sozinho o servidor que falta", "auto_install_language_servers", auto_install),
    toggle!(Languages, "Documentação sob o mouse", "hover_popover_enabled", hover),
    toggle!(Languages, "Code lens (referências, implementações, Executar)", "code_lens", code_lens),
    toggle!(Languages, "O problema da linha escrito no fim dela", "diagnostics.inline.enabled", inline_diagnostics),
    toggle!(Languages, "As cores do servidor (semantic tokens)", "semantic_tokens", semantic_tokens),
    toggle!(Files, "Terminar com uma quebra de linha", "ensure_final_newline_on_save", ensure_final_newline),
    toggle!(Files, "Tirar os espaços do fim das linhas", "remove_trailing_whitespace_on_save", trim_trailing_whitespace),
    toggle!(Files, "Formatar ao salvar (com o servidor da linguagem)", "format_on_save", format_on_save),
    toggle!(Files, "Formatar o que é colado (com o servidor da linguagem)", "format_on_paste", format_on_paste),
    toggle!(Files, "Reabrir a pasta e os arquivos da última vez", "restore_on_startup", restore_session),
];

/// The options that are not on/off, by their names (for the search: it shows where they are).
fn others(sec: Section) -> Vec<(&'static str, &'static str)> {
    match sec {
        Section::Editor => vec![
            (tr!("Fonte"), "buffer_font_family"),
            (tr!("Tamanho da fonte"), "buffer_font_size"),
            (tr!("Altura da linha"), "buffer_line_height"),
            (tr!("Tamanho do recuo"), "tab_size"),
            (tr!("Recuar com espaços"), "hard_tabs"),
            (tr!("Réguas (colunas)"), "wrap_guides"),
            (tr!("Quebrar as linhas longas"), "soft_wrap"),
        ],
        Section::Look => vec![(tr!("Tema"), "theme.mode"), (tr!("Tema de cores"), "theme.light theme.dark"), (tr!("Tema de ícones"), "icon_theme")],
        Section::Files => vec![(tr!("Salvar sozinho"), "autosave"), (tr!("Esconder na árvore"), "file_scan_exclusions")],
        Section::Terminal => vec![(tr!("Tamanho da fonte"), "terminal.font_size")],
        Section::Keys => vec![(tr!("Atalhos do teclado"), "keymap.json bindings")],
        Section::Languages => vec![(tr!("Servidores das Linguagens…"), "lsp"), (tr!("Extensões…"), "extensions"), (tr!("Por linguagem"), "languages")],
        Section::Import => vec![(tr!("Importar do VS Code"), "vscode"), (tr!("Importar do Zed"), "zed"), ("settings.json", "settings.json"), ("keymap.json", "keymap.json")],
        _ => vec![],
    }
}

pub struct Prefs {
    pub section: Section,
    rulers: String,
    exclude: String,
    delay: String,
    query: String,
    scroll: f32,
    content: f32,
    /// The language chosen in Linguagens ▸ Por linguagem.
    lang: usize,
    lang_rulers: String,
    lang_rulers_of: usize,
    /// Atalhos: the search, the command whose keys are being recorded, the keymap now (the
    /// defaults with the keymap.json), and the last message.
    keys_query: String,
    recording: Option<&'static str>,
    keymap: Option<(std::collections::HashMap<String, &'static str>, Vec<(String, String)>)>,
    keys_msg: String,
    /// The icon themes of the extensions (read when Aparência first shows).
    icon_themes: Option<Vec<String>>,
}

/// What the window asks of the app.
pub enum Ask {
    None,
    /// The settings changed (save and apply).
    Changed,
    OpenFile(&'static str),
    /// Open the window to choose the font.
    ChooseFont,
    /// Run a command of the editor (the Servers window, the Extensions, the color theme).
    Run(&'static str),
    /// The keymap.json changed (read the shortcuts again).
    Keymap,
    Import(bool),
}

impl Prefs {
    pub fn new(s: &Settings) -> Self {
        Self {
            section: Section::Editor,
            rulers: s.rulers.iter().map(|r| r.to_string()).collect::<Vec<_>>().join(", "),
            exclude: s.exclude.join(", "),
            delay: match s.autosave {
                Autosave::AfterDelay(ms) => ms.to_string(),
                _ => "1000".into(),
            },
            query: String::new(),
            scroll: 0.0,
            content: 0.0,
            lang: 0,
            lang_rulers: String::new(),
            lang_rulers_of: usize::MAX,
            keys_query: String::new(),
            recording: None,
            keymap: None,
            keys_msg: String::new(),
            icon_themes: None,
        }
    }

    pub fn ui(&mut self, ui: &mut Ui, s: &mut Settings) -> Ask {
        let (w, h) = (ui.c.w, ui.c.h);
        let side = 210.0;
        let dark = ui.theme.dark;
        let side_bg = if dark { rgba(37, 38, 41, 255) } else { rgba(238, 239, 242, 255) };
        let sel = if dark { rgba(38, 79, 120, 255) } else { rgba(204, 224, 250, 255) };
        ui.c.fill_rect(0.0, 0.0, side, h, &solid(side_bg));
        ui.c.vline(side, 0.0, h, if dark { rgba(18, 18, 20, 255) } else { rgba(210, 212, 216, 255) });
        let text = ui.theme.text;
        // The search over all the options.
        let before_q = self.query.clone();
        ui.search_field_in(Rect::new(10.0, 10.0, side - 20.0, glove_ui::SEARCH_H), &mut self.query, tr!("Buscar configuração"));
        if self.query != before_q {
            self.scroll = 0.0;
        }
        let q = self.query.trim().to_lowercase();
        let searching = !q.is_empty();
        let top = 18.0 + glove_ui::SEARCH_H;
        for (i, sec) in SECTIONS.iter().enumerate() {
            let r = Rect::new(8.0, top + i as f32 * 30.0, side - 16.0, 26.0);
            let hit = ui.hit(r);
            let hits = if searching { matches(*sec, &q) } else { 0 };
            if *sec == self.section && !searching {
                ui.c.fill(rrect(r.x, r.y, r.w, r.h, 5.0), &solid(sel));
            } else if hit.hover {
                ui.c.fill(rrect(r.x, r.y, r.w, r.h, 5.0), &solid(rgba(128, 128, 128, 30)));
            }
            let color = if searching && hits == 0 { rgba(150, 150, 156, 255) } else { text };
            let label = ui.fonts.ellipsize(name(*sec), 13.0, false, r.w - 40.0);
            ui.fonts.draw(ui.c, &label, r.x + 10.0, r.y + 17.5, 13.0, false, color);
            if hits > 0 {
                let n = hits.to_string();
                let nw = ui.fonts.measure(&n, 11.0, false);
                ui.fonts.draw(ui.c, &n, r.x + r.w - nw - 10.0, r.y + 17.0, 11.0, false, rgba(120, 120, 128, 255));
            }
            if hit.clicked {
                self.section = *sec;
                self.query.clear();
                self.scroll = 0.0;
            }
        }
        let mut ask = Ask::None;
        let before = format!("{:?}", s.to_json());
        let body = Rect::new(side + 20.0, 0.0, w - side - 22.0, h);
        let mut offset = self.scroll;
        let content = self.content;
        let section = self.section;
        let mut goto = None;
        let used = ui.scroll_view(body, &mut offset, content, |ui| {
            ui.space(16.0);
            if searching {
                self.results(ui, s, &q, &mut goto);
            } else {
                ui.heading(name(section));
                ui.space(6.0);
                self.section_ui(ui, s, section, &mut ask);
            }
            ui.space(16.0);
        });
        self.scroll = offset;
        self.content = used + 16.0;
        if let Some(sec) = goto {
            self.section = sec;
            self.query.clear();
            self.scroll = 0.0;
        }
        if matches!(ask, Ask::None) && format!("{:?}", s.to_json()) != before {
            ask = Ask::Changed;
        }
        ask
    }

    /// The options of all the sections that match the search.
    fn results(&mut self, ui: &mut Ui, s: &mut Settings, q: &str, goto: &mut Option<Section>) {
        let mut any = false;
        for sec in SECTIONS {
            if matches(sec, q) == 0 {
                continue;
            }
            any = true;
            ui.heading(name(sec));
            ui.space(2.0);
            for t in TOGGLES.iter().filter(|t| t.sec == sec && hit(t, q)) {
                self.toggle_row(ui, s, t);
            }
            for (o, _) in others(sec).into_iter().filter(|o| other_hit(o, q)) {
                ui.horizontal(|ui| {
                    ui.label(o);
                    if ui.small_button(&tr!("Abrir em {}", name(sec))) {
                        *goto = Some(sec);
                    }
                });
            }
            ui.space(10.0);
        }
        if !any {
            ui.label(tr!("Nenhuma configuração com esse nome."));
        }
    }

    fn toggle_row(&mut self, ui: &mut Ui, s: &mut Settings, t: &Toggle) {
        let mut v = (t.get)(s);
        ui.horizontal(|ui| {
            if ui.checkbox(&mut v, (t.label)()) {
                (t.set)(s, v);
            }
            ui.small(t.key);
        });
    }

    fn toggles(&mut self, ui: &mut Ui, s: &mut Settings, sec: Section) {
        for t in TOGGLES.iter().filter(|t| t.sec == sec) {
            self.toggle_row(ui, s, t);
        }
    }

    fn section_ui(&mut self, ui: &mut Ui, s: &mut Settings, section: Section, ask: &mut Ask) {
        let lw = 190.0;
        match section {
            Section::Editor => {
                ui.form_row(tr!("Fonte"), lw, |ui| {
                    if ui.button(&format!("{}…", s.font_family)) {
                        *ask = Ask::ChooseFont;
                    }
                });
                ui.form_row(tr!("Tamanho da fonte"), lw, |ui| {
                    ui.horizontal(|ui| {
                        ui.slider(&mut s.font_size, 8.0, 32.0, 200.0);
                        s.font_size = s.font_size.round();
                        ui.label(&format!("{} pt", s.font_size));
                    });
                });
                ui.form_row(tr!("Altura da linha"), lw, |ui| {
                    ui.horizontal(|ui| {
                        ui.slider(&mut s.line_height, 1.0, 2.2, 200.0);
                        s.line_height = (s.line_height * 20.0).round() / 20.0;
                        ui.label(&format!("{:.2}", s.line_height));
                    });
                });
                ui.form_row(tr!("Tamanho do recuo"), lw, |ui| {
                    let opts: Vec<String> = ["2", "4", "8"].iter().map(|x| x.to_string()).collect();
                    let mut i = match s.tab_size {
                        2 => 0,
                        8 => 2,
                        _ => 1,
                    };
                    if ui.popup(&mut i, &opts, 80.0) {
                        s.tab_size = [2, 4, 8][i];
                    }
                });
                ui.form_row("", lw, |ui| {
                    let mut spaces = !s.hard_tabs;
                    if ui.checkbox(&mut spaces, tr!("Recuar com espaços")) {
                        s.hard_tabs = !spaces;
                    }
                });
                ui.form_row(tr!("Quebrar as linhas longas"), lw, |ui| {
                    let opts = vec![tr!("Não").to_string(), tr!("Na largura do editor").to_string(), tr!("Na coluna da linha preferida").to_string()];
                    let mut i = match s.soft_wrap {
                        None => 0,
                        Some(0) => 1,
                        Some(_) => 2,
                    };
                    if ui.popup(&mut i, &opts, 240.0) {
                        s.soft_wrap = [None, Some(0), Some(s.preferred_line_length)][i];
                    }
                });
                ui.form_row(tr!("Réguas (colunas)"), lw, |ui| {
                    if ui.text_field(&mut self.rulers, 160.0) {
                        s.rulers = self.rulers.split([',', ' ']).filter_map(|x| x.trim().parse().ok()).filter(|c: &usize| *c > 0 && *c < 1000).collect();
                    }
                });
                ui.form_note(lw, tr!("Ex.: 80, 120"));
                ui.space(8.0);
                self.toggles(ui, s, section);
            }
            Section::Editing | Section::Completion => self.toggles(ui, s, section),
            Section::Languages => {
                self.toggles(ui, s, section);
                ui.space(10.0);
                ui.horizontal(|ui| {
                    if ui.button(tr!("Servidores das Linguagens…")) {
                        *ask = Ask::Run("lsp.servers");
                    }
                    if ui.button(tr!("Extensões…")) {
                        *ask = Ask::Run("extensions");
                    }
                });
                ui.space(16.0);
                self.per_language(ui, s, lw);
            }
            Section::Files => {
                ui.form_row(tr!("Salvar sozinho"), lw, |ui| {
                    let opts = vec![tr!("Nunca").to_string(), tr!("Depois de uma pausa").to_string(), tr!("Ao trocar de aba ou de janela").to_string()];
                    let mut i = match s.autosave {
                        Autosave::Off => 0,
                        Autosave::AfterDelay(_) => 1,
                        Autosave::OnFocusChange => 2,
                    };
                    if ui.popup(&mut i, &opts, 240.0) {
                        s.autosave = match i {
                            1 => Autosave::AfterDelay(self.delay.parse().unwrap_or(1000)),
                            2 => Autosave::OnFocusChange,
                            _ => Autosave::Off,
                        };
                    }
                });
                if matches!(s.autosave, Autosave::AfterDelay(_)) {
                    ui.form_row(tr!("Pausa (milissegundos)"), lw, |ui| {
                        if ui.text_field(&mut self.delay, 100.0) {
                            if let Ok(ms) = self.delay.trim().parse::<u64>() {
                                s.autosave = Autosave::AfterDelay(ms.clamp(100, 600_000));
                            }
                        }
                    });
                }
                ui.form_row(tr!("Esconder na árvore"), lw, |ui| {
                    if ui.text_field(&mut self.exclude, 300.0) {
                        s.exclude = self.exclude.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
                    }
                });
                ui.form_note(lw, tr!("Nomes separados por vírgula (também valem em Ir para Arquivo)."));
                ui.space(8.0);
                self.toggles(ui, s, section);
            }
            Section::Look => {
                ui.form_row(tr!("Tema"), lw, |ui| {
                    let opts = vec![tr!("O do Glove").to_string(), tr!("Claro").to_string(), tr!("Escuro").to_string()];
                    let mut i = match s.theme {
                        ThemeMode::System => 0,
                        ThemeMode::Light => 1,
                        ThemeMode::Dark => 2,
                    };
                    if ui.popup(&mut i, &opts, 180.0) {
                        s.theme = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark][i];
                    }
                });
                ui.form_row(tr!("Tema de cores"), lw, |ui| {
                    let light = if s.theme_light.is_empty() { "Glove" } else { s.theme_light.as_str() };
                    let dark = if s.theme_dark.is_empty() { "Glove" } else { s.theme_dark.as_str() };
                    if ui.button(&tr!("Claro: {} · Escuro: {}…", light, dark)) {
                        *ask = Ask::Run("theme.choose");
                    }
                });
                let names = self.icon_themes.get_or_insert_with(|| crate::core::icontheme::all().into_iter().map(|t| t.name).collect());
                ui.form_row(tr!("Tema de ícones"), lw, |ui| {
                    let mut opts = vec![tr!("Os do Glove").to_string()];
                    opts.extend(names.iter().cloned());
                    let mut i = names.iter().position(|n| *n == s.icon_theme).map_or(0, |i| i + 1);
                    if ui.popup(&mut i, &opts, 240.0) {
                        s.icon_theme = if i == 0 { String::new() } else { names[i - 1].clone() };
                    }
                });
                ui.form_note(lw, tr!("Os temas de cores e de ícones vêm das extensões (Ctrl+Shift+X)."));
            }
            Section::Terminal => {
                ui.form_row(tr!("Tamanho da fonte"), lw, |ui| {
                    ui.horizontal(|ui| {
                        ui.slider(&mut s.terminal_font_size, 8.0, 28.0, 200.0);
                        s.terminal_font_size = s.terminal_font_size.round();
                        ui.label(&format!("{} pt", s.terminal_font_size));
                    });
                });
                ui.form_note(lw, tr!("O terminal tem as cores do tema do editor."));
            }
            Section::Keys => self.keys_ui(ui, ask),
            Section::Import => {
                ui.label(tr!("Trazer as configurações do editor que você já usa (fonte, recuo, réguas, salvar sozinho, as opções de cada linguagem e os atalhos):"));
                ui.space(4.0);
                ui.horizontal(|ui| {
                    if ui.button(tr!("Importar do VS Code")) {
                        *ask = Ask::Import(true);
                    }
                    if ui.button(tr!("Importar do Zed")) {
                        *ask = Ask::Import(false);
                    }
                });
                ui.space(14.0);
                ui.label(tr!("Todas as opções ficam em arquivos de texto, no formato do Zed:"));
                ui.space(4.0);
                ui.horizontal(|ui| {
                    if ui.button(tr!("Abrir o settings.json")) {
                        *ask = Ask::OpenFile("settings.json");
                    }
                    if ui.button(tr!("Abrir o keymap.json")) {
                        *ask = Ask::OpenFile("keymap.json");
                    }
                });
                ui.space(4.0);
                ui.small(&settings::config_dir_display());
            }
        }
    }
}

impl Prefs {
    /// Starts Linguagens ▸ Por linguagem at this language (the one of the tab).
    pub fn select_lang(&mut self, name: &str) {
        let mut names: Vec<&'static str> = crate::core::lang::LANGUAGES.iter().chain(crate::core::lang::extension_languages()).filter(|l| l.id != "plaintext").map(|l| l.name).collect();
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup();
        if let Some(i) = names.iter().position(|n| *n == name) {
            self.lang = i;
        }
    }

    /// The options of one language over the general ones (`"languages"` in the settings.json).
    fn per_language(&mut self, ui: &mut Ui, s: &mut Settings, lw: f32) {
        ui.heading(tr!("Por linguagem"));
        ui.small(tr!("O que fica \"Como o geral\" segue as outras seções."));
        ui.space(6.0);
        let mut names: Vec<&'static str> = crate::core::lang::LANGUAGES.iter().chain(crate::core::lang::extension_languages()).filter(|l| l.id != "plaintext").map(|l| l.name).collect();
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup();
        if names.is_empty() {
            return;
        }
        self.lang = self.lang.min(names.len() - 1);
        ui.form_row(tr!("Linguagem"), lw, |ui| {
            let opts: Vec<String> = names.iter().map(|n| {
                if s.languages.keys().any(|k| k.eq_ignore_ascii_case(n)) { format!("{n} •") } else { n.to_string() }
            }).collect();
            ui.popup(&mut self.lang, &opts, 220.0);
        });
        let name = names[self.lang];
        let key = s.languages.keys().find(|k| k.eq_ignore_ascii_case(name)).cloned().unwrap_or_else(|| name.to_string());
        let mut o = s.languages.get(&key).and_then(|v| v.as_object()).cloned().unwrap_or_default();
        let general = tr!("Como o geral").to_string();
        ui.form_row(tr!("Tamanho do recuo"), lw, |ui| {
            let opts = vec![general.clone(), "2".into(), "4".into(), "8".into()];
            let mut i = match o.get("tab_size").and_then(|v| v.as_u64()) {
                Some(2) => 1,
                Some(4) => 2,
                Some(8) => 3,
                _ => 0,
            };
            if ui.popup(&mut i, &opts, 160.0) {
                set(&mut o, "tab_size", [None, Some(2), Some(4), Some(8)][i].map(|n| serde_json::json!(n)));
            }
        });
        ui.form_row(tr!("Recuar com"), lw, |ui| {
            let opts = vec![general.clone(), tr!("Espaços").to_string(), tr!("Tabulações").to_string()];
            let mut i = match o.get("hard_tabs").and_then(|v| v.as_bool()) {
                Some(false) => 1,
                Some(true) => 2,
                None => 0,
            };
            if ui.popup(&mut i, &opts, 160.0) {
                set(&mut o, "hard_tabs", [None, Some(false), Some(true)][i].map(|b| serde_json::json!(b)));
            }
        });
        ui.form_row(tr!("Formatar ao salvar"), lw, |ui| {
            let opts = vec![general.clone(), tr!("Sim").to_string(), tr!("Não").to_string()];
            let mut i = match o.get("format_on_save") {
                Some(v) if v == "on" || v == true => 1,
                Some(v) if v == "off" || v == false => 2,
                _ => 0,
            };
            if ui.popup(&mut i, &opts, 160.0) {
                set(&mut o, "format_on_save", [None, Some("on"), Some("off")][i].map(|b| serde_json::json!(b)));
            }
        });
        ui.form_row(tr!("Quebrar as linhas longas"), lw, |ui| {
            let opts = vec![general.clone(), tr!("Não").to_string(), tr!("Na largura do editor").to_string(), tr!("Na coluna da linha preferida").to_string()];
            let mut i = match o.get("soft_wrap").and_then(|v| v.as_str()) {
                Some("none") => 1,
                Some("editor_width") => 2,
                Some("preferred_line_length") | Some("bounded") => 3,
                _ => 0,
            };
            if ui.popup(&mut i, &opts, 240.0) {
                set(&mut o, "soft_wrap", [None, Some("none"), Some("editor_width"), Some("preferred_line_length")][i].map(|b| serde_json::json!(b)));
            }
        });
        if self.lang_rulers_of != self.lang {
            self.lang_rulers_of = self.lang;
            self.lang_rulers = o.get("wrap_guides").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64()).map(|n| n.to_string()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        }
        ui.form_row(tr!("Réguas (colunas)"), lw, |ui| {
            if ui.text_field(&mut self.lang_rulers, 160.0) {
                let cols: Vec<u64> = self.lang_rulers.split([',', ' ']).filter_map(|x| x.trim().parse().ok()).filter(|c| *c > 0 && *c < 1000).collect();
                set(&mut o, "wrap_guides", (!self.lang_rulers.trim().is_empty()).then(|| serde_json::json!(cols)));
            }
        });
        ui.form_note(lw, tr!("Vazio: as réguas gerais."));
        if o.is_empty() {
            s.languages.remove(&key);
        } else {
            s.languages.insert(key, serde_json::Value::Object(o));
        }
    }
}

impl Prefs {
    /// Atalhos: each command with its shortcuts; Mudar records the next keys pressed, Tirar
    /// takes them away, Padrão goes back to the default. Written in the keymap.json.
    fn keys_ui(&mut self, ui: &mut Ui, ask: &mut Ask) {
        use super::commands;
        let file = settings::keymap_path();
        if self.keymap.is_none() {
            let user = settings::load_keymap(&file);
            self.keymap = Some((commands::keymap(&user), user));
        }
        // Recording: the next key (not a modifier alone) is the new shortcut; Esc gives up.
        if let Some(id) = self.recording {
            ui.drop_focus();
            let key = ui.keys().iter().map(|k| k.combo.clone()).find(|c| !super::is_modifier(c));
            if let Some(combo) = key {
                self.recording = None;
                if combo != "Escape" {
                    let combo = commands::canonical(&combo);
                    let (map, _) = self.keymap.as_ref().unwrap();
                    let before = map.get(&combo).copied().filter(|c| *c != id);
                    let zed = commands::all().into_iter().find(|c| c.id == id).and_then(|c| c.zed.first().copied()).unwrap_or(id);
                    // The old shortcuts of the command go away (one per command, as in the VS Code).
                    let old: Vec<String> = map.iter().filter(|(_, v)| **v == id).map(|(k, _)| k.clone()).collect();
                    let mut res = Ok(());
                    for k in old.iter().filter(|k| **k != combo) {
                        res = res.and(settings::set_binding(&file, k, None));
                    }
                    res = res.and(settings::set_binding(&file, &combo, Some(zed)));
                    self.keys_msg = match (res, before) {
                        (Err(e), _) => e.to_string(),
                        (Ok(()), Some(other)) => tr!("{} era de \"{}\": agora é deste.", commands::pretty(&combo), title_of(other)),
                        (Ok(()), None) => String::new(),
                    };
                    self.keymap = None;
                    *ask = Ask::Keymap;
                }
                ui.redraw = true;
                return;
            }
        }
        let (map, user) = self.keymap.clone().unwrap();
        ui.search_field(&mut self.keys_query, tr!("Buscar comando ou atalho"), 280.0);
        ui.space(4.0);
        if !self.keys_msg.is_empty() {
            ui.small(&self.keys_msg.clone());
        }
        ui.small(tr!("Um atalho só por tecla; as combinações de duas (Ctrl+K Ctrl+D) ficam no keymap.json."));
        ui.space(6.0);
        let q = self.keys_query.trim().to_lowercase();
        let file_user: std::collections::HashSet<String> = user.iter().map(|(c, _)| commands::canonical(c)).collect();
        let mut write: Option<(Vec<(String, Option<String>)>, bool)> = None;
        for c in commands::all() {
            let mut keys: Vec<String> = map.iter().filter(|(_, v)| **v == c.id).map(|(k, _)| k.clone()).collect();
            keys.sort();
            let shown = keys.iter().map(|k| commands::pretty(k)).collect::<Vec<_>>().join(", ");
            if !q.is_empty() && !c.title.to_lowercase().contains(&q) && !c.id.contains(&q) && !shown.to_lowercase().contains(&q) {
                continue;
            }
            // Changed by the user: one of its shortcuts is in the file, or a default was taken away.
            let changed = keys.iter().any(|k| file_user.contains(k)) || c.keys.iter().any(|k| file_user.contains(&commands::canonical(k)));
            ui.horizontal(|ui| {
                ui.column(260.0, |ui| {
                    let t = ui.fonts.ellipsize(c.title, 12.5, false, 252.0);
                    ui.label(&t);
                });
                ui.column(140.0, |ui| {
                    if self.recording == Some(c.id) {
                        ui.label(tr!("Aperte as teclas…"));
                    } else if shown.is_empty() {
                        ui.small("—");
                    } else {
                        ui.label(&shown);
                    }
                });
                if self.recording == Some(c.id) {
                    if ui.small_button(tr!("Cancelar")) {
                        self.recording = None;
                    }
                } else {
                    if ui.small_button(tr!("Mudar")) {
                        self.recording = Some(c.id);
                        self.keys_msg = tr!("Aperte o novo atalho de \"{}\" (Esc desiste).", c.title);
                    }
                    if !keys.is_empty() && ui.small_button(tr!("Tirar")) {
                        write = Some((keys.iter().map(|k| (k.clone(), None)).collect(), false));
                    }
                    if changed && ui.small_button(tr!("Padrão")) {
                        // Out of the file: its shortcuts there and the defaults taken away.
                        let mut r: Vec<(String, Option<String>)> = keys.iter().filter(|k| file_user.contains(*k)).map(|k| (k.clone(), None)).collect();
                        r.extend(c.keys.iter().map(|k| (commands::canonical(k), None)));
                        write = Some((r, true));
                    }
                }
            });
        }
        if let Some((list, reset)) = write {
            let mut res = Ok(());
            for (k, _) in &list {
                res = res.and(if reset { settings::reset_binding(&file, k) } else { settings::set_binding(&file, k, None) });
            }
            self.keys_msg = res.err().map(|e| e.to_string()).unwrap_or_default();
            self.keymap = None;
            *ask = Ask::Keymap;
        }
    }
}

fn title_of(id: &str) -> &'static str {
    super::commands::all().into_iter().find(|c| c.id == id).map(|c| c.title).unwrap_or("")
}

/// Sets (or, with None, takes out) a key of a language's options.
fn set(o: &mut serde_json::Map<String, serde_json::Value>, k: &str, v: Option<serde_json::Value>) {
    match v {
        Some(v) => {
            o.insert(k.to_string(), v);
        }
        None => {
            o.remove(k);
        }
    }
}

fn hit(t: &Toggle, q: &str) -> bool {
    (t.label)().to_lowercase().contains(q) || t.key.contains(q)
}

fn other_hit(o: &(&str, &str), q: &str) -> bool {
    o.0.to_lowercase().contains(q) || o.1.contains(q)
}

/// How many options of a section match the search.
fn matches(sec: Section, q: &str) -> usize {
    TOGGLES.iter().filter(|t| t.sec == sec && hit(t, q)).count() + others(sec).iter().filter(|o| other_hit(o, q)).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_toggle_is_saved_and_read_back() {
        // Each on/off option goes to the settings.json and comes back (the key is real).
        for t in TOGGLES {
            let mut s = Settings::default();
            let v = !(t.get)(&s);
            (t.set)(&mut s, v);
            let back = Settings::from_json(&s.to_json());
            assert_eq!((t.get)(&back), v, "{}", t.key);
        }
    }

    #[test]
    fn the_search_finds_by_name_and_by_key() {
        assert!(matches(Section::Editor, "minimap") > 0);
        assert!(matches(Section::Languages, "semantic") > 0);
        assert_eq!(matches(Section::Terminal, "minimap"), 0);
        assert!(matches(Section::Editor, "tab_size") > 0);
    }
}
