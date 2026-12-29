//! Busca Rápida (como a do 10.4): lupa no canto da barra ou Super+Espaço.
//! Acha apps instalados (`.desktop` do XDG e os do Glove), painéis das
//! Preferências e arquivos da pasta pessoal (índice leve feito numa thread).
//! Enter abre o primeiro resultado.

pub mod calc;
pub mod emoji;
pub mod system;

pub use system::Sys;

use glove_config::tr;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use glove_paint::{
    chrome::{self, QsCell, QsGrid, QsPanel, QsRow},
    icons::Icon,
};
use smithay::{
    reexports::calloop::{
        channel::{channel, Event as ChannelEvent},
        timer::{TimeoutAction, Timer},
    },
    utils::{Logical, Point},
};

use crate::{
    shell::{to_tex, Tex},
    state::Glove,
};

/// Índice de arquivos: no máximo isso de itens, até essa profundidade.
const MAX_FILES: usize = 30_000;
const MAX_DEPTH: usize = 6;
/// Índice mais velho que isso é refeito ao abrir a busca.
const REINDEX: Duration = Duration::from_secs(300);
const PER_SECTION: usize = 5;
/// Linhas no painel, no máximo.
const MAX_ROWS: usize = 18;
/// "Search Files": how many of the latest changed with nothing typed, and how many found.
const RECENT_FILES: usize = 20;
const MAX_FILE_RESULTS: usize = 200;
/// "Clipboard History": how many copies are listed.
const MAX_CLIP_RESULTS: usize = 300;

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub name: String,
    /// Palavras extras para achar (nome genérico, palavras-chave), já normalizadas.
    pub keywords: String,
    pub exec: String,
    pub icon: Icon,
    /// app_id do Glove (abre pelo Dock, trazendo para frente se já estiver aberto).
    pub glove_id: Option<String>,
    /// Utilitário (categorias System/Utility/Settings/Monitor, ou um dos do Glove):
    /// na grade de apps, fica na pasta Utilitários.
    pub utility: bool,
    /// The launcher it came from (None for Glove's own apps): what uninstalling removes.
    pub desktop: Option<PathBuf>,
}

/// Apps do Glove que são utilitários (a mesma lista do Arquivos).
pub fn glove_utility(app_id: &str) -> bool {
    matches!(app_id, "glove.Monitor" | "glove.Disks" | "glove.Terminal" | "glove.Chars" | "glove.Shot" | "glove.Find" | "glove.Console" | "glove.Info" | "glove.Keychain" | "glove.NetUtil" | "glove.Backup")
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    App(App),
    Prefs(&'static str),
    Path(PathBuf),
    /// The answer of a sum or of a conversion.
    Calc(String),
    System(Sys),
    /// A web shortcut, with what was typed already in the address.
    Link { name: String, url: String },
    /// A command of the user, with what was typed already in the line.
    Command { name: String, line: String },
    /// The "Search Files" screen.
    Files,
    /// The "Clipboard History" screen.
    Clipboard,
    /// A copy of the clipboard history (its id).
    Clip(u64),
    /// The "Emoji and Symbols" screen, and one character of it.
    Emoji,
    Glyph(String),
    /// The "Search Snippets" screen, one snippet (its place in the file) and the command
    /// that makes one out of what the clipboard holds.
    Snippets,
    Snippet(usize),
    NewSnippet,
    /// A row of the list of actions of a result.
    Act(Act),
}

/// What can be done with a result. The first of `actions_of` is Enter's, the second is
/// Ctrl+Enter's, and Ctrl+K lists them all.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Open,
    Reveal,
    QuickLook,
    Copy(String),
    Trash,
    /// Add to (true) or remove from the favourites.
    Favorite(bool),
    Alias,
    /// A copy of the history: paste it where one was typing, make it the clipboard, paste
    /// only its text, pin it (true) or let it go, delete it, delete them all.
    Paste,
    CopyAgain,
    PastePlain,
    Pin(bool),
    Delete,
    DeleteAll,
    /// Paste an emoji in a skin tone (the emoji in that tone).
    Tone(String),
}

/// The screens of the panel, one over the other; Esc goes back one.
#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    Root,
    Files,
    Clipboard,
    Emoji,
    Snippets,
    /// Asking for the name of a new snippet.
    NewSnippet,
    /// The actions of a result.
    Actions(Target),
    /// Typing the nickname of a result (its id).
    Alias(String),
}

/// Kinds the "Search Files" screen filters by (Ctrl+P goes to the next): how many.
const FILTERS: usize = 7;

/// Kinds the "Clipboard History" screen filters by: how many, and each one.
const CLIP_FILTERS: usize = 6;

fn clip_filter(i: usize) -> (Option<crate::clipboard::ClipKind>, &'static str) {
    use crate::clipboard::ClipKind as K;
    match i {
        1 => (Some(K::Text), tr!("Texto")),
        2 => (Some(K::Image), tr!("Imagens")),
        3 => (Some(K::Files), tr!("Arquivos")),
        4 => (Some(K::Link), tr!("Links")),
        5 => (Some(K::Color), tr!("Cores")),
        _ => (None, tr!("Todos os Tipos")),
    }
}

fn filter_name(i: usize) -> &'static str {
    match i {
        1 => tr!("Pastas"),
        2 => tr!("Documentos"),
        3 => tr!("Imagens"),
        4 => tr!("Áudio"),
        5 => tr!("Vídeos"),
        6 => tr!("Compactados"),
        _ => tr!("Todos os Tipos"),
    }
}

struct FileEntry {
    norm: String,
    path: PathBuf,
    dir: bool,
    /// Seconds since 1970 of the last change.
    changed: u64,
}

#[derive(Default)]
pub struct Search {
    pub open: bool,
    pub query: String,
    pub selected: Option<usize>,
    pub results: Vec<(QsRow, Target)>,
    /// The screen in use and, under it, the ones to go back to (with their text and row).
    pub screen: Option<Screen>,
    stack: Vec<(Screen, String, Option<usize>)>,
    /// The kind chosen in "Search Files" (index of `FILTERS`).
    filter: usize,
    /// "Emoji and Symbols": the font and the most used.
    emoji: emoji::State,
    /// The snippets, read when their screen opens.
    snippets: Vec<glove_config::snippets::Snippet>,
    /// "Create Snippet": the text the new one will hold.
    new_snippet: String,
    /// First row shown (long lists roll with the selection).
    pub first: usize,
    /// The look to go back to from the dark one (Toggle Light and Dark).
    pub light_look: Option<glove_paint::theme::Variant>,
    apps: Vec<App>,
    files: Vec<FileEntry>,
    indexed: Option<Instant>,
    pub indexing: bool,
    opened: Option<Instant>,
    key: Option<(String, Option<usize>, usize, usize, bool, bool, u64, usize)>,
    pub tex: Option<Tex>,
    pub size: (i32, i32),
    /// Aberta pela barra de um monitor extra: o monitor (senão, o principal).
    pub tela: Option<smithay::utils::Rectangle<i32, Logical>>,
}

impl Search {
    fn screen(&self) -> &Screen {
        self.screen.as_ref().unwrap_or(&Screen::Root)
    }

    /// The screen is a grid of cells (the emoji), not rows.
    pub fn grid(&self) -> bool {
        *self.screen() == Screen::Emoji
    }

    /// Rows (or cells of the grid) shown at once.
    fn page(&self) -> usize {
        if self.grid() { chrome::qs_grid_cols() * chrome::QS_GRID_ROWS } else { MAX_ROWS }
    }

    /// Rows shown at once.
    fn shown(&self) -> std::ops::Range<usize> {
        self.first.min(self.results.len())..(self.first + self.page()).min(self.results.len())
    }
}

/// Minúsculas e sem acentos, para comparar ("Preferências" acha com "preferencias").
pub fn normalize(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Nota do nome para a busca (0 = não serve): começo do nome > começo de palavra > meio.
pub fn score(name_norm: &str, q: &str) -> u32 {
    if q.is_empty() {
        return 0;
    }
    // Most names have nothing of what was typed: out at once.
    if !name_norm.contains(q) {
        return 0;
    }
    if name_norm == q {
        return 100;
    }
    if name_norm.starts_with(q) {
        return 80;
    }
    if name_norm.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(q)) {
        return 60;
    }
    30
}

/// Tira os códigos de campo do Exec (%f, %U…).
fn clean_exec(exec: &str) -> String {
    let mut out = String::new();
    let mut it = exec.chars().peekable();
    while let Some(c) = it.next() {
        if c == '%' {
            match it.next() {
                Some('%') => out.push('%'),
                _ => {}
            }
        } else {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Lê um `.desktop` (só o grupo [Desktop Entry]). None se não deve aparecer.
pub fn parse_desktop(text: &str) -> Option<App> {
    let mut in_entry = false;
    let mut get = std::collections::HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            get.entry(k.trim().to_string()).or_insert_with(|| v.trim().to_string());
        }
    }
    let val = |k: &str| get.get(k).map(String::as_str);
    // O texto no idioma em uso (Name[pt_BR], Name[en]…), senão o padrão.
    let lang = glove_config::idioma();
    let region = std::env::var("LANG").ok().and_then(|l| l.split('.').next().map(String::from)).unwrap_or_default();
    // Sem a região certa (ex.: GLOVE_LANG=pt com LANG=en_GB), vale qualquer variante do idioma (Name[pt_BR]).
    let variant = |k: &str| get.iter().find(|(key, _)| key.strip_prefix(k).and_then(|r| r.strip_prefix('[')).is_some_and(|r| r.starts_with(&format!("{lang}_")))).map(|(_, v)| v.as_str());
    let localized = |k: &str| val(&format!("{k}[{region}]")).or(val(&format!("{k}[{lang}]"))).or(variant(k)).or(val(k));
    if val("Type") != Some("Application") || val("NoDisplay") == Some("true") || val("Hidden") == Some("true") || val("Terminal") == Some("true") {
        return None;
    }
    // Painéis feitos só para outro desktop (ex.: configurações do GNOME) ficam de fora.
    if let Some(only) = val("OnlyShowIn") {
        if !only.split(';').any(|d| d.eq_ignore_ascii_case("glove")) {
            return None;
        }
    }
    let name = localized("Name")?.to_string();
    let exec = clean_exec(val("Exec")?);
    if exec.is_empty() {
        return None;
    }
    let keywords = normalize(&format!("{} {}", localized("GenericName").unwrap_or(""), localized("Keywords").unwrap_or("").replace(';', " ")));
    // O ícone do app no tema do sistema (o Icon= do .desktop).
    let icon = val("Icon").map(Icon::from_name).unwrap_or(Icon::Window);
    let utility = val("Categories").unwrap_or("").split(';').any(|c| matches!(c, "System" | "Utility" | "Settings" | "Monitor"));
    Some(App { name, keywords, exec, icon, glove_id: None, utility, desktop: None })
}

/// Pastas de apps do XDG, na ordem de prioridade.
fn app_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    let data_home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    if let Some(d) = data_home {
        v.push(d.join("applications"));
    }
    let dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    for d in dirs.split(':').filter(|d| !d.is_empty()) {
        v.push(PathBuf::from(d).join("applications"));
    }
    v
}

pub(crate) fn installed_apps(glove_apps: &[glove_config::DockApp]) -> Vec<App> {
    let mut seen = std::collections::HashSet::new();
    let extras: Vec<glove_config::DockApp> = glove_config::extra_apps().into_iter().filter(|e| !glove_apps.iter().any(|a| a.app_id == e.app_id)).collect();
    let mut out: Vec<App> = glove_apps
        .iter()
        .chain(extras.iter())
        .map(|a| App { name: glove_config::tr_dyn(&a.name), keywords: normalize(&a.app_id), exec: a.command.clone(), icon: Icon::from_name(&a.icon), glove_id: Some(a.app_id.clone()), utility: glove_utility(&a.app_id), desktop: None })
        .collect();
    for dir in app_dirs() {
        let mut files = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if let Ok(sub) = std::fs::read_dir(&p) {
                        files.extend(sub.flatten().map(|e| e.path()));
                    }
                } else {
                    files.push(p);
                }
            }
        }
        for p in files {
            if p.extension().is_none_or(|x| x != "desktop") {
                continue;
            }
            // Mesmo id em pastas diferentes: vale o primeiro (a do usuário).
            let id = p.strip_prefix(&dir).map(|r| r.to_string_lossy().replace('/', "-")).unwrap_or_default();
            if !seen.insert(id) {
                continue;
            }
            if let Some(mut app) = std::fs::read_to_string(&p).ok().and_then(|t| parse_desktop(&t)) {
                app.desktop = Some(p.clone());
                // Os apps do Glove já estão na lista com o nome em português.
                if !out.iter().any(|a| a.name.eq_ignore_ascii_case(&app.name)) {
                    out.push(app);
                }
            }
        }
    }
    out
}

/// Painéis das Preferências: (nome, argumento do glove-prefs).
const PREFS: [(&str, &str); 31] = [
    ("Atualização de Software", "software-update"),
    ("Disco de Inicialização", "startup-disk"),
    ("Fala (voz)", "speech"),
    ("Impressão (impressoras)", "printing"),
    ("Mídia Removível (pendrive)", "removable-media"),
    ("Bluetooth", "bluetooth"),
    ("Compartilhamento (nome do computador)", "sharing"),
    ("Aplicativos Padrão (abrir com)", "default-apps"),
    ("Contas (usuário, senha, imagem)", "accounts"),
    ("Internacional (idioma, formatos)", "international"),
    ("Protetor de Tela", "screensaver"),
    ("Acesso Universal (zoom, cores)", "accessibility"),
    ("Itens de Início", "login-items"),
    ("Menu de Entrada (layouts de teclado)", "input-menu"),
    ("Data e Hora (relógio, fuso)", "date-time"),
    ("Rede (Wi-Fi)", "network"),
    ("Aparelhos por Perto (parear computadores)", "nearby"),
    ("Economizador de Energia", "energy"),
    ("Som (volume)", "sound"),
    ("Aparência", "appearance"),
    ("Mesa (papel de parede)", "desktop"),
    ("Monitores", "displays"),
    ("Dock", "dock"),
    ("Teclado", "keyboard"),
    ("Mouse", "mouse"),
    ("Trackpad", "trackpad"),
    ("Atalhos de teclado", "shortcuts"),
    ("Terminal", "terminal"),
    ("Segurança (senha, firewall)", "security"),
    ("Busca Rápida (categorias, privacidade)", "search"),
    ("Exposé e Painel (cantos ativos)", "expose"),
];

/// Pasta pessoal sem itens ocultos nem pastas pesadas de código, até MAX_FILES.
fn index_home() -> Vec<FileEntry> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return Vec::new() };
    let mut out = Vec::new();
    let mut stack = vec![(home, 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || matches!(name.as_str(), "node_modules" | "target" | "__pycache__" | "snap") {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let dir_entry = ft.is_dir();
            if dir_entry && depth + 1 < MAX_DEPTH {
                stack.push((e.path(), depth + 1));
            }
            let changed = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            out.push(FileEntry { norm: normalize(&name), path: e.path(), dir: dir_entry, changed });
            if out.len() >= MAX_FILES {
                return out;
            }
        }
    }
    out
}

fn file_kind(p: &Path, dir: bool) -> (&'static str, Icon) {
    if dir {
        return (tr!("Pastas"), Icon::Folder);
    }
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" => (tr!("Imagens"), Icon::Picture),
        "txt" | "md" | "pdf" | "odt" | "doc" | "docx" | "rtf" | "csv" | "ods" | "xls" | "xlsx" => (tr!("Documentos"), Icon::Document),
        _ => (tr!("Outros"), Icon::File),
    }
}

/// The kind of `FILTERS` a file is of (0 = none of them).
fn filter_of(p: &Path, dir: bool) -> usize {
    if dir {
        return 1;
    }
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "txt" | "md" | "pdf" | "odt" | "doc" | "docx" | "rtf" | "csv" | "ods" | "xls" | "xlsx" | "odp" | "ppt" | "pptx" | "epub" => 2,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "tif" | "tiff" | "heic" | "avif" => 3,
        "mp3" | "flac" | "ogg" | "oga" | "wav" | "m4a" | "opus" | "aac" => 4,
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "mpg" | "mpeg" | "ogv" => 5,
        "zip" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "zst" | "7z" | "rar" => 6,
        _ => 0,
    }
}

/// Note of a file name for the words typed (0 = some word is not in the name): every word
/// has to be there, in any order; a word that starts the name or one of its words is worth
/// more.
pub fn words_score(name_norm: &str, words: &[&str]) -> u32 {
    let mut total = 0;
    for w in words {
        match score(name_norm, w) {
            0 => return 0,
            s => total += s,
        }
    }
    total
}

/// The folder of a file as the rows show it ("~/Documentos").
fn short_dir(p: &Path) -> String {
    let dir = p.parent().unwrap_or(Path::new("/"));
    match std::env::var_os("HOME").map(PathBuf::from).and_then(|h| dir.strip_prefix(&h).ok().map(|r| r.to_path_buf())) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => dir.display().to_string(),
    }
}

/// The name a result is kept by in the preferences (favourites, nicknames).
pub fn target_id(t: &Target) -> Option<String> {
    Some(match t {
        Target::App(a) => format!("app:{}", a.glove_id.as_deref().unwrap_or(&a.name)),
        Target::Prefs(pane) => format!("prefs:{pane}"),
        Target::Path(p) => format!("path:{}", p.display()),
        Target::System(s) => format!("sys:{}", s.id()),
        Target::Link { name, .. } => format!("link:{name}"),
        Target::Command { name, .. } => format!("cmd:{name}"),
        Target::Files => "screen:files".into(),
        Target::Clipboard => "screen:clipboard".into(),
        Target::Emoji => "screen:emoji".into(),
        Target::Snippets => "screen:snippets".into(),
        Target::NewSnippet => "screen:new-snippet".into(),
        Target::Calc(_) | Target::Act(_) | Target::Clip(_) | Target::Glyph(_) | Target::Snippet(_) => return None,
    })
}

/// What can be done with a result, the main action first. `favorite`: the result is a
/// favourite (a copy of the clipboard: it is pinned).
pub fn actions_of(t: &Target, favorite: bool) -> Vec<(Act, String)> {
    let fav = (Act::Favorite(!favorite), if favorite { tr!("Tirar dos Favoritos") } else { tr!("Pôr nos Favoritos") }.to_string());
    let alias = (Act::Alias, tr!("Definir Apelido…").to_string());
    let s = |t: &str| t.to_string();
    match t {
        Target::App(_) => vec![(Act::Open, s(tr!("Abrir"))), (Act::Reveal, s(tr!("Mostrar no Arquivos"))), fav, alias],
        Target::Prefs(_) | Target::Files | Target::Clipboard | Target::Emoji | Target::Snippets | Target::NewSnippet => vec![(Act::Open, s(tr!("Abrir"))), fav, alias],
        Target::Glyph(g) => {
            let mut v = vec![(Act::Paste, s(tr!("Colar"))), (Act::CopyAgain, s(tr!("Copiar")))];
            v.extend(emoji::tones_of(g).iter().zip(emoji::tone_names()).map(|(t, name)| (Act::Tone(t.to_string()), tr!("Colar com tom de pele {}", name))));
            v
        }
        Target::Snippet(_) => vec![(Act::Paste, s(tr!("Colar"))), (Act::CopyAgain, s(tr!("Copiar"))), (Act::Delete, s(tr!("Apagar")))],
        Target::Clip(_) => vec![
            (Act::Paste, s(tr!("Colar"))),
            (Act::CopyAgain, s(tr!("Copiar"))),
            (Act::PastePlain, s(tr!("Colar como Texto Puro"))),
            (Act::Pin(!favorite), s(if favorite { tr!("Soltar") } else { tr!("Fixar") })),
            (Act::Delete, s(tr!("Apagar"))),
            (Act::DeleteAll, s(tr!("Apagar Tudo"))),
        ],
        Target::Path(p) => {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            vec![
                (Act::Open, s(tr!("Abrir"))),
                (Act::Reveal, s(tr!("Mostrar no Arquivos"))),
                (Act::QuickLook, s(tr!("Olhada Rápida"))),
                (Act::Copy(p.display().to_string()), s(tr!("Copiar Caminho"))),
                (Act::Copy(name), s(tr!("Copiar Nome"))),
                (Act::Trash, s(tr!("Mover para o Lixo"))),
                fav,
                alias,
            ]
        }
        Target::Calc(a) => vec![(Act::Copy(a.clone()), s(tr!("Copiar Resultado")))],
        Target::System(_) => vec![(Act::Open, s(tr!("Executar"))), fav, alias],
        Target::Link { url, .. } => vec![(Act::Open, s(tr!("Abrir no Navegador"))), (Act::Copy(url.clone()), s(tr!("Copiar Endereço"))), fav, alias],
        Target::Command { line, .. } => vec![(Act::Open, s(tr!("Executar"))), (Act::Copy(line.clone()), s(tr!("Copiar Comando"))), fav, alias],
        Target::Act(_) => vec![(Act::Open, s(tr!("Escolher")))],
    }
}

/// A named entry and what was typed after its name: "wiki tigre" with the entry "wiki"
/// gives "tigre"; the name alone, or the start of it, gives "".
fn entry_typed<'a>(name_norm: &str, q: &'a str) -> Option<&'a str> {
    if let Some(rest) = q.strip_prefix(name_norm) {
        if rest.is_empty() || rest.starts_with(' ') {
            return Some(rest.trim());
        }
    }
    (!q.contains(' ') && score(name_norm, q) > 0).then_some("")
}

impl Glove {
    pub fn toggle_search(&mut self) {
        if self.search.open { self.close_search() } else { self.open_search() }
    }

    pub fn open_search(&mut self) {
        self.close_menu();
        self.close_volume_slider();
        self.close_control();
        self.close_grade();
        // The emoji font is looked at now, in another thread, for its screen to open at once.
        emoji::warm();
        self.search.open = true;
        // No monitor do mouse (pelo atalho ou pela lupa da barra dele).
        self.search.tela = Some(self.pointer_area());
        self.search.query.clear();
        self.search.results.clear();
        self.search.selected = None;
        self.search.screen = None;
        self.search.stack.clear();
        self.search.filter = 0;
        self.search.first = 0;
        self.search.opened = Some(Instant::now());
        self.search.apps = installed_apps(&self.config.dock_apps);
        if !self.search.indexing && self.search.indexed.is_none_or(|t| t.elapsed() > REINDEX) {
            self.search.indexing = true;
            let (tx, rx) = channel::<Vec<FileEntry>>();
            std::thread::spawn(move || {
                let _ = tx.send(index_home());
            });
            self.loop_handle
                .insert_source(rx, |ev, _, data| {
                    if let ChannelEvent::Msg(files) = ev {
                        let s = &mut data.state.search;
                        tracing::info!("busca: {} itens na pasta pessoal", files.len());
                        s.files = files;
                        s.indexed = Some(Instant::now());
                        s.indexing = false;
                        data.state.run_search();
                    }
                })
                .ok();
        }
        // Pisca o cursor do campo enquanto aberta.
        self.loop_handle
            .insert_source(Timer::from_duration(Duration::from_millis(530)), |_, _, data| {
                if !data.state.search.open {
                    return TimeoutAction::Drop;
                }
                data.state.dirty = true;
                TimeoutAction::ToDuration(Duration::from_millis(530))
            })
            .ok();
        // Nothing typed: the favourites.
        self.run_search();
        self.dirty = true;
    }

    pub fn close_search(&mut self) {
        if self.search.open {
            self.search.open = false;
            self.search.tex = None;
            self.search.key = None;
            self.search.results.clear();
            self.dirty = true;
        }
    }

    /// Another screen over the one in use (Esc comes back to it, with its text and row).
    fn search_push(&mut self, screen: Screen) {
        let s = &mut self.search;
        let under = s.screen.take().unwrap_or(Screen::Root);
        s.stack.push((under, std::mem::take(&mut s.query), s.selected));
        s.screen = Some(screen);
        self.run_search();
    }

    /// Back to the screen under this one; false when this is the first.
    fn search_pop(&mut self) -> bool {
        let Some((screen, query, selected)) = self.search.stack.pop() else { return false };
        self.search.screen = Some(screen);
        self.search.query = query;
        self.run_search();
        let n = self.search.results.len();
        self.search.selected = selected.filter(|i| *i < n).or(self.search.selected);
        self.search_keep_shown();
        true
    }

    /// Whether the result is a favourite (a copy of the clipboard: whether it is pinned).
    fn search_favorite(&self, t: &Target) -> bool {
        if let Target::Clip(id) = t {
            return self.clip.history.iter().any(|e| e.id == *id && e.pinned);
        }
        target_id(t).is_some_and(|id| self.config.search.favorites.contains(&id))
    }

    /// The panel on the "Clipboard History" screen (Super+Shift+V).
    pub fn open_clipboard_search(&mut self) {
        self.open_search_on(Screen::Clipboard);
    }

    /// The panel on the "Emoji and Symbols" screen.
    pub fn open_emoji_search(&mut self) {
        self.open_search_on(Screen::Emoji);
    }

    /// The panel on the "Search Snippets" screen.
    pub fn open_snippets_search(&mut self) {
        self.open_search_on(Screen::Snippets);
    }

    /// The panel straight on a screen; the same shortcut again closes it.
    fn open_search_on(&mut self, screen: Screen) {
        if self.search.open && *self.search.screen() == screen {
            self.close_search();
            return;
        }
        if !self.search.open {
            self.open_search();
        }
        self.search_show(screen);
    }

    /// "Emoji and Symbols": what was typed in the names; with nothing typed, the most
    /// used and then the whole table.
    fn search_emoji(&mut self) -> Vec<(QsRow, Target)> {
        let q = normalize(self.search.query.trim());
        let words: Vec<&str> = q.split_whitespace().collect();
        let most = 2 * chrome::qs_grid_cols();
        self.search
            .emoji
            .list(&words, most)
            .into_iter()
            // The icon says how the cell is drawn: the colour picture or a glyph of text.
            .map(|e| (QsRow { section: None, icon: if e.emoji { Icon::Picture } else { Icon::File }, name: e.text.to_string(), detail: Some(e.name().to_string()) }, Target::Glyph(e.text.to_string())))
            .collect()
    }

    /// "Search Snippets": every word in the name, the keyword or the text.
    fn search_snippets(&mut self) -> Vec<(QsRow, Target)> {
        let q = normalize(self.search.query.trim());
        let words: Vec<&str> = q.split_whitespace().collect();
        self.search
            .snippets
            .iter()
            .enumerate()
            .filter(|(_, s)| glove_config::snippets::matches(s, &words, normalize))
            .map(|(i, s)| {
                let text: String = s.text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect();
                let detail = if s.keyword.is_empty() { text } else { format!("{} · {}", s.keyword, text) };
                (QsRow { section: None, icon: Icon::Clip, name: s.name.clone(), detail: Some(detail) }, Target::Snippet(i))
            })
            .collect()
    }

    /// Text made the clipboard and pasted where one was typing.
    fn search_paste_text(&mut self, text: String, paste: bool) {
        let bytes = text.into_bytes();
        self.clip_keep(["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING"].iter().map(|m| (m.to_string(), bytes.clone())).collect());
        if paste {
            self.clip_paste_now();
        }
    }

    /// A screen of the panel over the first one, whatever was showing.
    fn search_show(&mut self, screen: Screen) {
        self.search.stack.clear();
        self.search.screen = None;
        self.search.query.clear();
        self.search.filter = 0;
        if screen == Screen::Snippets {
            self.search.snippets = glove_config::snippets::load();
        }
        self.search_push(screen);
    }

    /// "Clipboard History": the pinned copies first, then the others, newest first; with
    /// every word typed, of the kind chosen.
    fn search_clipboard(&mut self) -> Vec<(QsRow, Target)> {
        use crate::clipboard::ClipKind as K;
        let q = normalize(self.search.query.trim());
        let words: Vec<&str> = q.split_whitespace().collect();
        let mut pin = 0;
        self.clip
            .listed(&words, clip_filter(self.search.filter).0)
            .into_iter()
            .take(MAX_CLIP_RESULTS)
            .map(|e| {
                let icon = match e.kind {
                    K::Image => Icon::Picture,
                    K::Files => Icon::File,
                    K::Link => Icon::Globe,
                    K::Text | K::Color => Icon::Clip,
                };
                let detail = e.pinned.then(|| {
                    pin += 1;
                    // Ctrl+1 … Ctrl+0 paste the first ten.
                    if pin <= 10 { tr!("Fixado · Ctrl+{}", pin % 10) } else { tr!("Fixado").to_string() }
                });
                (QsRow { section: None, icon, name: e.label.clone(), detail }, Target::Clip(e.id))
            })
            .collect()
    }

    /// The nickname of a result, if it has one.
    fn search_alias(&self, t: &Target) -> Option<String> {
        let id = target_id(t)?;
        self.config.search.aliases.iter().find(|a| a.value == id).map(|a| a.name.clone())
    }

    /// The row of a result (the folder of a file, the nickname… go at the end of it).
    fn search_row(&self, section: &str, t: &Target) -> QsRow {
        let (icon, name, detail) = match t {
            Target::App(a) => (a.icon, a.name.clone(), None),
            Target::Prefs(pane) => (Icon::Settings, PREFS.iter().find(|p| p.1 == *pane).map(|p| glove_config::tr_dyn(p.0)).unwrap_or_default(), None),
            Target::Path(p) => (file_kind(p, p.is_dir()).1, p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), Some(short_dir(p))),
            Target::Calc(a) => (Icon::Calculator, format!("= {a}"), None),
            Target::System(s) => (s.icon(), s.name(), None),
            Target::Link { name, url } => (Icon::Globe, name.clone(), Some(url.clone())),
            Target::Command { name, line } => (Icon::Terminal, name.clone(), Some(line.clone())),
            Target::Files => (Icon::Search, tr!("Buscar Arquivos").to_string(), None),
            Target::Clipboard => (Icon::Clip, tr!("Histórico da Área de Transferência").to_string(), None),
            Target::Emoji => (Icon::Generic, tr!("Emoji e Símbolos").to_string(), None),
            Target::Snippets => (Icon::Clip, tr!("Buscar Trechos").to_string(), None),
            Target::NewSnippet => (Icon::Clip, tr!("Criar Trecho").to_string(), Some(tr!("com o texto copiado").to_string())),
            Target::Glyph(g) => (Icon::Generic, g.clone(), None),
            Target::Snippet(i) => (Icon::Clip, self.search.snippets.get(*i).map(|s| s.name.clone()).unwrap_or_default(), None),
            Target::Clip(id) => (Icon::Clip, self.clip.history.iter().find(|e| e.id == *id).map(|e| e.label.clone()).unwrap_or_default(), None),
            Target::Act(_) => (Icon::Generic, String::new(), None),
        };
        let detail = self.search_alias(t).or(detail);
        QsRow { section: (!section.is_empty()).then(|| section.to_string()), icon, name, detail }
    }

    /// The result a kept id names (a favourite, a nickname), if it still exists.
    fn search_resolve(&self, id: &str) -> Option<Target> {
        let (kind, rest) = id.split_once(':')?;
        match kind {
            "app" => self.search.apps.iter().find(|a| a.glove_id.as_deref() == Some(rest) || (a.glove_id.is_none() && a.name == rest)).cloned().map(Target::App),
            "prefs" => PREFS.iter().find(|p| p.1 == rest).map(|p| Target::Prefs(p.1)),
            "path" => Some(PathBuf::from(rest)).filter(|p| p.symlink_metadata().is_ok()).map(Target::Path),
            "sys" => system::ALL.iter().find(|s| s.id() == rest).copied().map(Target::System),
            "link" => self.config.search.links.iter().find(|l| l.name == rest).map(|l| Target::Link { name: l.name.clone(), url: glove_config::fill_search_template(&l.value, "", glove_config::url_quote) }),
            "cmd" => self.config.search.commands.iter().find(|c| c.name == rest).map(|c| Target::Command { name: c.name.clone(), line: glove_config::fill_search_template(&c.value, "", glove_config::shell_quote) }),
            "screen" if rest == "files" => Some(Target::Files),
            "screen" if rest == "clipboard" => Some(Target::Clipboard),
            "screen" if rest == "emoji" => Some(Target::Emoji),
            "screen" if rest == "snippets" => Some(Target::Snippets),
            "screen" if rest == "new-snippet" => Some(Target::NewSnippet),
            _ => None,
        }
    }

    /// Refaz a lista de resultados para o texto atual.
    pub fn run_search(&mut self) {
        let started = Instant::now();
        let rows = match self.search.screen().clone() {
            Screen::Root => self.search_root(),
            Screen::Files => self.search_files(),
            Screen::Clipboard => self.search_clipboard(),
            Screen::Emoji => self.search_emoji(),
            Screen::Snippets => self.search_snippets(),
            Screen::NewSnippet => Vec::new(),
            Screen::Actions(t) => {
                let q = normalize(self.search.query.trim());
                let fav = self.search_favorite(&t);
                actions_of(&t, fav)
                    .into_iter()
                    .filter(|(_, name)| q.is_empty() || normalize(name).contains(&q))
                    .map(|(act, name)| (QsRow { section: None, icon: Icon::Generic, name, detail: None }, Target::Act(act)))
                    .collect()
            }
            Screen::Alias(_) => Vec::new(),
        };
        self.search.selected = (!rows.is_empty()).then_some(0);
        self.search.first = 0;
        self.search.results = rows;
        self.dirty = true;
        if std::env::var_os("GLOVE_PROF").is_some() {
            tracing::info!("search: {} results in {:.2} ms ({} files indexed)", self.search.results.len(), started.elapsed().as_secs_f64() * 1000.0, self.search.files.len());
        }
    }

    /// The first screen: favourites while nothing is typed, then every kind of result.
    fn search_root(&mut self) -> Vec<(QsRow, Target)> {
        let typed = self.search.query.trim().to_string();
        let q = normalize(&typed);
        let sp = self.config.search.clone();
        let mut rows: Vec<(QsRow, Target)> = Vec::new();
        if q.is_empty() {
            for t in sp.favorites.iter().filter_map(|id| self.search_resolve(id)).take(MAX_ROWS) {
                rows.push((self.search_row(tr!("Favoritos"), &t), t));
            }
        } else {
            // A sum or a conversion: the answer comes first.
            if sp.calculator {
                if let Some(a) = calc::answer(&typed, glove_config::idioma() == "pt") {
                    let t = Target::Calc(a);
                    rows.push((self.search_row(tr!("Calculadora"), &t), t));
                }
            }
            // A nickname typed in full: its result, before the rest.
            for t in sp.aliases.iter().filter(|a| normalize(&a.name) == q).filter_map(|a| self.search_resolve(&a.value)) {
                rows.push((self.search_row(tr!("Apelido"), &t), t));
            }
            // Apps: nome primeiro, palavras-chave valem menos.
            // Preferências ▸ Busca Rápida: as categorias ligadas e as pastas fora da busca.
            let excluded: Vec<std::path::PathBuf> = sp.excluded.iter().map(std::path::PathBuf::from).collect();
            let mut apps: Vec<(u32, &App)> = self
                .search
                .apps
                .iter()
                .filter(|_| sp.apps)
                .map(|a| (score(&normalize(&a.name), &q).max(score(&a.keywords, &q) / 2), a))
                .filter(|(s, _)| *s > 0)
                .collect();
            // Empate: os apps do Glove primeiro, depois o nome mais curto.
            apps.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.glove_id.is_some().cmp(&a.1.glove_id.is_some())).then(a.1.name.len().cmp(&b.1.name.len())));
            let apps: Vec<Target> = apps.iter().take(PER_SECTION).map(|(_, a)| Target::App((*a).clone())).collect();
            for t in apps {
                rows.push((self.search_row(tr!("Aplicativos"), &t), t));
            }
            // Commands: the ones of the user, the web shortcuts and the screens of the panel.
            let mut commands: Vec<(u32, Target)> = Vec::new();
            for c in &sp.commands {
                if let Some(rest) = entry_typed(&normalize(&c.name), &q) {
                    let arg = if rest.is_empty() { "" } else { typed.split_once(' ').map_or("", |x| x.1.trim()) };
                    commands.push((score(&normalize(&c.name), &q).max(90), Target::Command { name: c.name.clone(), line: glove_config::fill_search_template(&c.value, arg, glove_config::shell_quote) }));
                }
            }
            for l in &sp.links {
                if let Some(rest) = entry_typed(&normalize(&l.name), &q) {
                    let arg = if rest.is_empty() { "" } else { typed.split_once(' ').map_or("", |x| x.1.trim()) };
                    commands.push((score(&normalize(&l.name), &q).max(90), Target::Link { name: l.name.clone(), url: glove_config::fill_search_template(&l.value, arg, glove_config::url_quote) }));
                }
            }
            if sp.files {
                let s = score(&normalize(tr!("Buscar Arquivos")), &q).max(score("search files find", &q) / 2);
                if s > 0 {
                    commands.push((s, Target::Files));
                }
            }
            let s = score(&normalize(tr!("Histórico da Área de Transferência")), &q).max(score("clipboard history copiar colar", &q) / 2);
            if s > 0 {
                commands.push((s, Target::Clipboard));
            }
            for (name, words, t) in [
                (tr!("Emoji e Símbolos"), "emoji symbols simbolos caracteres smile", Target::Emoji),
                (tr!("Buscar Trechos"), "snippets search trechos textos", Target::Snippets),
                (tr!("Criar Trecho"), "snippet create new novo trecho", Target::NewSnippet),
            ] {
                let s = score(&normalize(name), &q).max(score(words, &q) / 2);
                if s > 0 {
                    commands.push((s, t));
                }
            }
            commands.sort_by(|a, b| b.0.cmp(&a.0));
            for (_, t) in commands.into_iter().take(4) {
                rows.push((self.search_row(tr!("Comandos"), &t), t));
            }
            if sp.system {
                let mut sys: Vec<(u32, Sys)> = system::ALL.iter().map(|s| (score(&normalize(&s.name()), &q).max(score(s.keywords(), &q) / 2), *s)).filter(|(s, _)| *s > 0).collect();
                sys.sort_by(|a, b| b.0.cmp(&a.0));
                // The system actions and the commands that arrange the window, each under
                // its name.
                let (tiles, sys): (Vec<_>, Vec<_>) = sys.into_iter().partition(|(_, s)| matches!(s, Sys::Tile(_)));
                for (_, s) in sys.into_iter().take(4) {
                    let t = Target::System(s);
                    rows.push((self.search_row(tr!("Sistema"), &t), t));
                }
                for (_, s) in tiles.into_iter().take(6) {
                    let t = Target::System(s);
                    rows.push((self.search_row(tr!("Janelas"), &t), t));
                }
            }
            let mut prefs: Vec<(u32, &(&str, &'static str))> = PREFS.iter().filter(|_| sp.prefs).map(|p| (score(&normalize(&glove_config::tr_dyn(p.0)), &q), p)).filter(|(s, _)| *s > 0).collect();
            prefs.sort_by(|a, b| b.0.cmp(&a.0));
            for (_, (_, pane)) in prefs.iter().take(3) {
                let t = Target::Prefs(pane);
                rows.push((self.search_row(tr!("Preferências"), &t), t));
            }
            // Arquivos: every word in the name, and one of them starting a word of it (less
            // noise than a piece of a word anywhere).
            let words: Vec<&str> = q.split_whitespace().collect();
            let mut files: Vec<(u32, &FileEntry)> = self
                .search
                .files
                .iter()
                .filter(|f| sp.files && !excluded.iter().any(|e| f.path.starts_with(e)))
                .map(|f| (words_score(&f.norm, &words), f))
                .filter(|(s, f)| *s > 0 && words.iter().any(|w| score(&f.norm, w) >= 60))
                .collect();
            files.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.path.as_os_str().len().cmp(&b.1.path.as_os_str().len())));
            let mut found: Vec<(&'static str, PathBuf)> = Vec::new();
            for sec in [tr!("Pastas"), tr!("Documentos"), tr!("Imagens"), tr!("Outros")] {
                found.extend(files.iter().filter(|(_, f)| file_kind(&f.path, f.dir).0 == sec).take(PER_SECTION).map(|(_, f)| (sec, f.path.clone())));
            }
            for (sec, p) in found {
                let t = Target::Path(p);
                rows.push((self.search_row(sec, &t), t));
            }
            // Cabe em telas pequenas (os arquivos, no fim, são os cortados).
            rows.truncate(MAX_ROWS);
        }
        // Nome da seção só na primeira linha de cada uma.
        let mut last = String::new();
        for (r, _) in &mut rows {
            let s = r.section.clone().unwrap_or_default();
            if s == last {
                r.section = None;
            } else {
                last = s;
            }
        }
        rows
    }

    /// "Search Files": the latest changed while nothing is typed; then every word typed
    /// in the name, in any order, of the kind chosen.
    fn search_files(&mut self) -> Vec<(QsRow, Target)> {
        let q = normalize(self.search.query.trim());
        let words: Vec<&str> = q.split_whitespace().collect();
        let filter = self.search.filter;
        let excluded: Vec<PathBuf> = self.config.search.excluded.iter().map(PathBuf::from).collect();
        let kept = self.search.files.iter().filter(|f| (filter == 0 || filter_of(&f.path, f.dir) == filter) && !excluded.iter().any(|e| f.path.starts_with(e)));
        let paths: Vec<PathBuf> = if words.is_empty() {
            let mut v: Vec<&FileEntry> = kept.filter(|f| !f.dir || filter == 1).collect();
            v.sort_by(|a, b| b.changed.cmp(&a.changed));
            v.into_iter().take(RECENT_FILES).map(|f| f.path.clone()).collect()
        } else {
            let mut v: Vec<(u32, &FileEntry)> = kept.map(|f| (words_score(&f.norm, &words), f)).filter(|(s, _)| *s > 0).collect();
            v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.path.as_os_str().len().cmp(&b.1.path.as_os_str().len())));
            v.into_iter().take(MAX_FILE_RESULTS).map(|(_, f)| f.path.clone()).collect()
        };
        paths
            .into_iter()
            .map(|p| {
                let t = Target::Path(p);
                (self.search_row("", &t), t)
            })
            .collect()
    }

    pub fn search_key(&mut self, k: crate::lock::LockKey) {
        use crate::lock::LockKey;
        match k {
            LockKey::Char(c) if !c.is_control() && self.search.query.len() < 200 => {
                self.search.query.push(c);
                self.run_search();
            }
            LockKey::Backspace => {
                // With nothing to erase, back one screen.
                if self.search.query.pop().is_none() {
                    self.search_pop();
                } else {
                    self.run_search();
                }
            }
            LockKey::Escape => {
                // Esc apaga o texto; com o campo vazio, volta uma tela; na primeira, fecha.
                if !self.search.query.is_empty() {
                    self.search.query.clear();
                    self.run_search();
                } else if !self.search_pop() {
                    self.close_search();
                }
            }
            LockKey::Enter => self.search_enter(0),
            _ => {}
        }
        self.dirty = true;
    }

    /// Ctrl+Enter, Ctrl+K, Ctrl+Y and Ctrl+P while the panel is open.
    pub fn search_cmd(&mut self, c: SearchCmd) {
        let chosen = self.search.selected.and_then(|i| self.search.results.get(i)).map(|r| r.1.clone());
        match c {
            SearchCmd::Second => self.search_enter(1),
            SearchCmd::Actions => {
                if let Some(t) = chosen.filter(|t| !matches!(t, Target::Act(_))) {
                    self.search_push(Screen::Actions(t));
                }
            }
            SearchCmd::QuickLook => {
                if let Some(t @ Target::Path(_)) = chosen {
                    self.search_act(&t, Act::QuickLook);
                }
            }
            SearchCmd::Filter => {
                let kinds = match self.search.screen() {
                    Screen::Files => FILTERS,
                    Screen::Clipboard => CLIP_FILTERS,
                    _ => 0,
                };
                if kinds > 0 {
                    self.search.filter = (self.search.filter + 1) % kinds;
                    self.run_search();
                }
            }
            // Tab: from the first screen to the clipboard history, and back.
            SearchCmd::Tab => match self.search.screen() {
                Screen::Root => self.search_show(Screen::Clipboard),
                Screen::Clipboard => {
                    self.search.query.clear();
                    self.search_pop();
                }
                _ => {}
            },
            SearchCmd::Side(by) => {
                if self.search.grid() {
                    self.search_step(by);
                }
            }
            SearchCmd::Pinned(n) => {
                if *self.search.screen() == Screen::Clipboard {
                    if let Some(id) = self.clip.pinned_nth(n) {
                        self.search_act(&Target::Clip(id), Act::Paste);
                    }
                }
            }
        }
        self.dirty = true;
    }

    /// Enter (0) or Ctrl+Enter (1) on the chosen row.
    fn search_enter(&mut self, which: usize) {
        if let Screen::Alias(id) = self.search.screen().clone() {
            let name = self.search.query.trim().to_string();
            self.config.search.aliases.retain(|a| a.value != id && normalize(&a.name) != normalize(&name));
            if !name.is_empty() {
                self.config.search.aliases.push(glove_config::SearchEntry { name, value: id });
            }
            let _ = self.config.save();
            self.close_search();
            return;
        }
        if *self.search.screen() == Screen::NewSnippet {
            let name = self.search.query.trim().to_string();
            if !name.is_empty() {
                let mut all = glove_config::snippets::load();
                all.retain(|s| s.name != name);
                all.push(glove_config::snippets::Snippet { name, keyword: String::new(), text: std::mem::take(&mut self.search.new_snippet) });
                if let Err(e) = glove_config::snippets::save(&all) {
                    tracing::warn!("snippets: not saved: {e}");
                }
                self.close_search();
            }
            return;
        }
        let Some(i) = self.search.selected else { return };
        let Some((_, target)) = self.search.results.get(i).cloned() else { return };
        // In the list of actions, the row is the action, of the result under it.
        if let (Target::Act(act), Screen::Actions(of)) = (&target, self.search.screen().clone()) {
            if which == 0 {
                self.search_act(&of, act.clone());
            }
            return;
        }
        let fav = self.search_favorite(&target);
        if let Some((act, _)) = actions_of(&target, fav).into_iter().nth(which) {
            self.search_act(&target, act);
        }
    }

    /// Does `act` with the result.
    fn search_act(&mut self, target: &Target, act: Act) {
        // The actions of a copy of the clipboard history.
        if let Target::Clip(id) = *target {
            match act {
                Act::Paste | Act::Open => {
                    self.close_search();
                    self.clip_paste(id);
                }
                Act::CopyAgain => {
                    self.close_search();
                    self.clip_use(id);
                }
                Act::PastePlain => {
                    self.close_search();
                    self.clip_paste_plain(id);
                }
                // These leave the history open, as it became.
                Act::Pin(_) | Act::Delete | Act::DeleteAll => {
                    match act {
                        Act::Pin(on) => self.clip_pin(id, on),
                        Act::Delete => self.clip_delete(id),
                        _ => self.clip_clear(),
                    }
                    let filter = self.search.filter;
                    self.search_show(Screen::Clipboard);
                    self.search.filter = filter;
                    self.run_search();
                }
                _ => {}
            }
            return;
        }
        // A character of "Emoji and Symbols".
        if let Target::Glyph(g) = target {
            let (text, paste) = match act {
                Act::Paste | Act::Open => (g.clone(), true),
                Act::CopyAgain => (g.clone(), false),
                Act::Tone(t) => (t, true),
                _ => return,
            };
            self.search.emoji.count(&text);
            self.close_search();
            self.search_paste_text(text, paste);
            return;
        }
        // A snippet: pasted or copied with its markers replaced, or deleted.
        if let Target::Snippet(i) = *target {
            let Some(snippet) = self.search.snippets.get(i).cloned() else { return };
            match act {
                Act::Paste | Act::Open | Act::CopyAgain => {
                    let text = glove_config::snippets::expand_now(&snippet.text, &self.clip_current_text().unwrap_or_default());
                    self.close_search();
                    self.search_paste_text(text, act != Act::CopyAgain);
                }
                Act::Delete => {
                    let mut all = glove_config::snippets::load();
                    all.retain(|s| *s != snippet);
                    let _ = glove_config::snippets::save(&all);
                    self.search_show(Screen::Snippets);
                }
                _ => {}
            }
            return;
        }
        match act {
            Act::Open => {
                if *target == Target::Emoji {
                    self.search_show(Screen::Emoji);
                    return;
                }
                if *target == Target::Snippets {
                    self.search_show(Screen::Snippets);
                    return;
                }
                if *target == Target::NewSnippet {
                    // The text is what the clipboard holds; the panel asks for the name.
                    match self.clip_current_text().filter(|t| !t.trim().is_empty()) {
                        Some(text) => {
                            self.search_show(Screen::NewSnippet);
                            self.search.new_snippet = text;
                        }
                        None => {
                            self.close_search();
                            self.show_text_notice(tr!("Copie antes o texto do trecho").to_string());
                        }
                    }
                    return;
                }
                // Over the first screen, whatever list of actions it came from.
                if *target == Target::Files {
                    self.search_show(Screen::Files);
                    return;
                }
                if *target == Target::Clipboard {
                    self.search_show(Screen::Clipboard);
                    return;
                }
                self.close_search();
                self.search_open(target);
            }
            Act::Reveal => {
                self.close_search();
                match target {
                    Target::Path(p) => self.search_files_cmd(&["--show".as_ref(), p.as_os_str()]),
                    Target::App(a) => self.show_in_files(&a.exec),
                    _ => {}
                }
            }
            Act::QuickLook => {
                self.close_search();
                if let Target::Path(p) = target {
                    self.search_files_cmd(&["--show".as_ref(), p.as_os_str(), "--quicklook".as_ref()]);
                }
            }
            Act::Copy(text) => {
                self.close_search();
                let bytes = text.into_bytes();
                self.clip_keep(["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING"].iter().map(|m| (m.to_string(), bytes.clone())).collect());
            }
            Act::Trash => {
                self.close_search();
                if let Target::Path(p) = target {
                    self.search_files_cmd(&["--trash".as_ref(), p.as_os_str()]);
                    self.search.files.retain(|f| !f.path.starts_with(p));
                }
            }
            Act::Favorite(add) => {
                if let Some(id) = target_id(target) {
                    self.config.search.favorites.retain(|f| *f != id);
                    if add {
                        self.config.search.favorites.push(id);
                    }
                    let _ = self.config.save();
                }
                self.close_search();
            }
            Act::Alias => {
                if let Some(id) = target_id(target) {
                    let now = self.search_alias(target).unwrap_or_default();
                    self.search_push(Screen::Alias(id));
                    self.search.query = now;
                }
            }
            Act::Paste | Act::CopyAgain | Act::PastePlain | Act::Pin(_) | Act::Delete | Act::DeleteAll | Act::Tone(_) => {}
        }
    }

    fn search_files_cmd(&self, args: &[&std::ffi::OsStr]) {
        let _ = std::process::Command::new(crate::shell::sibling_binary("glove-files")).args(args).env("WAYLAND_DISPLAY", &self.socket_name).spawn().map(|mut c| std::thread::spawn(move || c.wait()));
    }

    /// The main action of a result.
    fn search_open(&mut self, target: &Target) {
        match target.clone() {
            Target::App(a) => match a.glove_id.as_deref().and_then(|id| self.config.dock_apps.iter().position(|d| d.app_id == id)) {
                Some(idx) => self.run_dock_action(crate::shell::DockAction::App(idx)),
                None => self.spawn(&a.exec),
            },
            Target::Prefs(pane) => self.spawn(&format!("glove-prefs {pane}")),
            Target::Path(p) if p.is_dir() => self.search_files_cmd(&[p.as_os_str()]),
            Target::Path(p) => self.search_files_cmd(&["--open".as_ref(), p.as_os_str()]),
            Target::System(s) => self.run_sys(s),
            Target::Link { url, .. } => {
                let _ = std::process::Command::new("xdg-open").arg(&url).env("WAYLAND_DISPLAY", &self.socket_name).spawn().map(|mut c| std::thread::spawn(move || c.wait()));
            }
            // A command of the user: run as the user, only because it was chosen here.
            Target::Command { line, .. } => self.spawn(&line),
            Target::Calc(_) | Target::Files | Target::Clipboard | Target::Clip(_) | Target::Act(_) | Target::Emoji | Target::Glyph(_) | Target::Snippets | Target::Snippet(_) | Target::NewSnippet => {}
        }
    }

    pub fn search_move(&mut self, dir: i32) {
        let n = self.search.results.len() as i32;
        if n == 0 {
            return;
        }
        // In the grid, up and down go a line of cells.
        let dir = if self.search.grid() { dir * chrome::qs_grid_cols() as i32 } else { dir };
        self.search_step(dir);
    }

    /// The selection `by` rows (or cells) further.
    fn search_step(&mut self, by: i32) {
        let n = self.search.results.len() as i32;
        if n == 0 {
            return;
        }
        let cur = self.search.selected.map(|s| s as i32).unwrap_or(-1);
        let to = cur + by;
        // Past the last line of the grid: the last cell, not nowhere.
        self.search.selected = Some(to.clamp(0, n - 1) as usize);
        self.search_keep_shown();
        self.dirty = true;
    }

    /// Rolls a long list so the chosen row is among the ones shown.
    fn search_keep_shown(&mut self) {
        let s = &mut self.search;
        let page = s.page();
        if let Some(i) = s.selected {
            if s.grid() {
                // The grid rolls by whole lines.
                let cols = chrome::qs_grid_cols();
                if i < s.first {
                    s.first = i / cols * cols;
                } else if i >= s.first + page {
                    s.first = (i / cols + 1 - chrome::QS_GRID_ROWS) * cols;
                }
            } else if i < s.first {
                s.first = i;
            } else if i >= s.first + page {
                s.first = i + 1 - page;
            }
        }
    }

    /// A click on a row shown: the main action of it.
    pub fn search_open_result(&mut self, shown: usize) {
        let i = self.search.first + shown;
        if i < self.search.results.len() {
            self.search.selected = Some(i);
            self.search_enter(0);
        }
    }

    /// Canto do conteúdo do painel: encostado à direita, embaixo da lupa; no Moderno,
    /// no centro da tela, um pouco acima do meio.
    pub fn search_origin(&self) -> Point<i32, Logical> {
        let (base, (w, h)) = match self.search.tela {
            Some(r) => (r.loc, (r.size.w, r.size.h)),
            None => ((0, 0).into(), self.output_size()),
        };
        let o: Point<i32, Logical> = if self.theme.modern {
            (((w as f32 - chrome::qs_w()) / 2.0) as i32, (h as f32 * 0.22) as i32).into()
        } else {
            ((w as f32 - chrome::QS_W - 2.0) as i32, glove_paint::theme::MENUBAR_H).into()
        };
        o + base
    }

    /// Linha do painel sob o ponto (Some(None) = dentro do painel, fora das linhas).
    pub fn search_hit(&self, pos: Point<f64, Logical>) -> Option<Option<usize>> {
        if !self.search.open {
            return None;
        }
        let o = self.search_origin();
        let (x, y) = ((pos.x - o.x as f64) as f32, (pos.y - o.y as f64) as f32);
        if x < 0.0 || y < 0.0 || x >= self.search.size.0 as f32 || y >= self.search.size.1 as f32 {
            return None;
        }
        if self.search.grid() {
            return Some(chrome::quick_search_cell_at(self.search.shown().len(), x, y));
        }
        Some(chrome::quick_search_row_at(self.search.shown().len(), y))
    }

    /// The keys of the strip at the bottom, for the chosen row.
    fn search_footer(&self) -> Vec<(String, String)> {
        let s = &self.search;
        let k = |keys: &str, what: &str| (keys.to_string(), what.to_string());
        match s.screen() {
            Screen::Alias(_) => return vec![k("↩", tr!("Salvar Apelido")), k("Esc", tr!("Voltar"))],
            Screen::NewSnippet => return vec![k("↩", tr!("Salvar Trecho")), k("Esc", tr!("Voltar"))],
            Screen::Actions(_) => return vec![k("↩", tr!("Escolher")), k("Esc", tr!("Voltar"))],
            _ => {}
        }
        let mut out = Vec::new();
        if let Some((_, t)) = s.selected.and_then(|i| s.results.get(i)) {
            let acts = actions_of(t, self.search_favorite(t));
            if let Some((_, name)) = acts.first() {
                out.push(k("↩", name));
            }
            // "Search Files" shows the kind in the strip; Ctrl+Enter is in the list of actions.
            if let Some((_, name)) = acts.get(1).filter(|_| !matches!(s.screen(), Screen::Files | Screen::Clipboard)) {
                out.push(k("Ctrl+↩", name));
            }
            if acts.len() > 2 {
                out.push(k("Ctrl+K", tr!("Ações")));
            }
        }
        match s.screen() {
            Screen::Files => out.push(k("Ctrl+P", filter_name(s.filter))),
            Screen::Clipboard => out.push(k("Ctrl+P", clip_filter(s.filter).1)),
            _ => {}
        }
        out
    }

    pub fn prepare_search(&mut self) {
        if !self.search.open {
            return;
        }
        let sc = self.scale() as f32;
        let footer = self.search_footer();
        let s = &mut self.search;
        let caret = s.opened.map(|t| (t.elapsed().as_millis() / 530) % 2 == 0).unwrap_or(true);
        // The pins and the size of the history change the rows without changing their number.
        let screens = s.stack.len() * FILTERS + s.filter + self.clip.history.iter().filter(|e| e.pinned).count() * 64 + self.clip.history.first().map_or(0, |e| e.id as usize) * 4096;
        // Two screens with the same number of rows are not the same picture.
        let kind = match s.screen() {
            Screen::Root => 0,
            Screen::Files => 1,
            Screen::Clipboard => 2,
            Screen::Emoji => 3,
            Screen::Snippets => 4,
            Screen::NewSnippet => 5,
            Screen::Actions(_) => 6,
            Screen::Alias(_) => 7,
        };
        let screens = screens * 8 + kind;
        let key = (s.query.clone(), s.selected, s.results.len(), s.first, caret, s.indexing, self.theme_gen, screens);
        if s.key.as_ref() != Some(&key) {
            let started = Instant::now();
            let rows: Vec<QsRow> = s.results[s.shown()].iter().map(|(r, _)| r.clone()).collect();
            let (title, empty) = match s.screen() {
                Screen::Root => (tr!("Busca Rápida"), tr!("Nenhum resultado")),
                Screen::Files => (tr!("Buscar Arquivos"), tr!("Nenhum arquivo")),
                Screen::Clipboard => (tr!("Área de Transferência"), tr!("Nada copiado ainda")),
                Screen::Emoji => (tr!("Emoji e Símbolos"), tr!("Nenhum emoji ou símbolo com esse nome")),
                Screen::Snippets => (tr!("Trechos"), tr!("Nenhum trecho; crie em Preferências ▸ Busca Rápida ▸ Trechos")),
                Screen::NewSnippet => (tr!("Novo Trecho"), tr!("Escreva o nome do trecho; o texto é o que foi copiado")),
                Screen::Actions(_) => (tr!("Ações"), tr!("Nenhuma ação")),
                Screen::Alias(_) => (tr!("Apelido"), tr!("Escreva o apelido; vazio tira o apelido")),
            };
            // The first screen with nothing typed and no favourites is the bare field.
            let listed = !(matches!(s.screen(), Screen::Root) && s.query.is_empty() && rows.is_empty());
            let searching = s.indexing && (!s.query.is_empty() || *s.screen() == Screen::Files);
            // The grid of "Emoji and Symbols": the cells in sight and the name of the chosen one.
            let cells: Vec<QsCell> = if s.grid() { rows.iter().map(|r| QsCell { text: r.name.clone(), emoji: r.icon == Icon::Picture }).collect() } else { Vec::new() };
            let selected = s.selected.map(|i| i - s.first.min(i));
            let mut caption = selected.and_then(|i| rows.get(i)).and_then(|r| r.detail.clone()).unwrap_or_default();
            if s.grid() && !s.emoji.font {
                caption = if caption.is_empty() { tr!("Falta a fonte de emoji colorido: só os símbolos aparecem").to_string() } else { format!("{caption} — {}", tr!("Falta a fonte de emoji colorido: só os símbolos aparecem")) };
            }
            let grid = s.grid().then(|| QsGrid { cells: &cells, selected, caption: &caption });
            let h = match &grid {
                Some(g) => chrome::quick_search_grid_height(g.cells.len(), !footer.is_empty()),
                None => chrome::quick_search_height(rows.len(), listed, !footer.is_empty()),
            };
            s.size = (chrome::qs_w() as i32, h.ceil() as i32);
            let panel = QsPanel { query: &s.query, title, caret, rows: &rows, selected, searching, listed, empty, footer: &footer, grid };
            // New pictures (icons of installed apps read from disk, emoji) take a few
            // milliseconds of each painting, no more: the rest comes in the next ones.
            glove_paint::budget::start(std::time::Duration::from_millis(3));
            s.tex = chrome::quick_search(&self.fonts, &self.theme, &panel, sc).map(to_tex);
            let more = glove_paint::budget::end();
            s.key = (!more).then_some(key);
            if more {
                self.dirty = true;
            }
            if std::env::var_os("GLOVE_PROF").is_some() {
                tracing::info!("search: panel prepared in {:.2} ms ({} rows)", started.elapsed().as_secs_f64() * 1000.0, rows.len());
            }
        }
    }
}

/// Keys of the panel that go with Ctrl.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SearchCmd {
    /// Ctrl+Enter: the second action of the row.
    Second,
    /// Ctrl+K: the list of actions.
    Actions,
    /// Ctrl+Y: Quick Look of a file.
    QuickLook,
    /// Ctrl+P: the next kind in "Search Files" and in "Clipboard History".
    Filter,
    /// Tab: the clipboard history, and back.
    Tab,
    /// Ctrl+1 … Ctrl+0: paste a pinned copy (0 … 9).
    Pinned(usize),
    /// Left and right in the grid of "Emoji and Symbols".
    Side(i32),
}

impl Search {
    /// The clipboard history is the screen in use (Ctrl+digit pastes a pinned copy).
    pub fn on_clipboard(&self) -> bool {
        *self.screen() == Screen::Clipboard
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notas() {
        assert_eq!(normalize("Preferências Ç"), "preferencias c");
        assert!(score("calculadora", "calc") > score("minha calculadora", "calc"));
        assert!(score("minha calculadora", "calc") > score("xcalcx", "calc"));
        assert_eq!(score("firefox", "zz"), 0);
    }

    #[test]
    fn every_word_in_any_order() {
        let name = normalize("relatório vendas 2026.pdf");
        assert!(words_score(&name, &["2026", "relatorio"]) > 0);
        assert!(words_score(&name, &["vendas"]) > 0);
        assert_eq!(words_score(&name, &["2026", "compras"]), 0);
        // A word that starts the name is worth more than a piece in the middle.
        assert!(words_score(&name, &["relat"]) > words_score(&name, &["latorio"]));
    }

    #[test]
    fn what_comes_after_the_name_of_an_entry() {
        assert_eq!(entry_typed("wiki", "wiki tigre branco"), Some("tigre branco"));
        assert_eq!(entry_typed("wiki", "wiki"), Some(""));
        assert_eq!(entry_typed("wiki", "wi"), Some(""));
        assert_eq!(entry_typed("wiki", "wikipedia tigre"), None);
        assert_eq!(entry_typed("wiki", "tigre"), None);
    }

    #[test]
    fn enter_and_ctrl_enter_of_each_result() {
        let file = Target::Path(PathBuf::from("/home/u/Documentos/nota.txt"));
        let acts = actions_of(&file, false);
        assert_eq!((acts[0].0.clone(), acts[1].0.clone()), (Act::Open, Act::Reveal));
        assert!(acts.contains(&(Act::Copy("/home/u/Documentos/nota.txt".into()), tr!("Copiar Caminho").to_string())));
        assert!(acts.contains(&(Act::Copy("nota.txt".into()), tr!("Copiar Nome").to_string())));
        assert_eq!(actions_of(&Target::Calc("60".into()), false)[0].0, Act::Copy("60".into()));
        // A favourite offers to be taken out.
        assert!(actions_of(&file, true).iter().any(|(a, _)| *a == Act::Favorite(false)));
        assert_eq!(target_id(&file).as_deref(), Some("path:/home/u/Documentos/nota.txt"));
        assert_eq!(target_id(&Target::System(Sys::Lock)).as_deref(), Some("sys:lock"));
        assert_eq!(target_id(&Target::Calc("1".into())), None);
    }

    #[test]
    fn actions_of_a_copy_of_the_clipboard() {
        let acts = actions_of(&Target::Clip(3), false);
        assert_eq!((acts[0].0.clone(), acts[1].0.clone()), (Act::Paste, Act::CopyAgain));
        assert!(acts.iter().any(|(a, _)| *a == Act::Pin(true)) && acts.iter().any(|(a, _)| *a == Act::PastePlain));
        // A pinned copy offers to be let go.
        assert!(actions_of(&Target::Clip(3), true).iter().any(|(a, _)| *a == Act::Pin(false)));
        assert_eq!(target_id(&Target::Clip(3)), None);
        assert_eq!(target_id(&Target::Clipboard).as_deref(), Some("screen:clipboard"));
    }

    #[test]
    fn kinds_of_the_file_filter() {
        assert_eq!(filter_of(Path::new("/a/b"), true), 1);
        assert_eq!(filter_of(Path::new("/a/b.PDF"), false), 2);
        assert_eq!(filter_of(Path::new("/a/b.jpg"), false), 3);
        assert_eq!(filter_of(Path::new("/a/b.flac"), false), 4);
        assert_eq!(filter_of(Path::new("/a/b.mkv"), false), 5);
        assert_eq!(filter_of(Path::new("/a/b.tar"), false), 6);
        assert_eq!(filter_of(Path::new("/a/b.rs"), false), 0);
    }

    #[test]
    fn desktop() {
        let t = "[Desktop Entry]\nType=Application\nName=Text Editor\nName[pt_BR]=Editor de texto\nExec=gnome-text-editor %U\nKeywords=text;\n[Desktop Action new]\nName=Nova\n";
        let a = parse_desktop(t).unwrap();
        // O nome segue o idioma em uso (o dos testes é o do ambiente).
        let nome = if glove_config::idioma() == "pt" { "Editor de texto" } else { "Text Editor" };
        assert_eq!((a.name.as_str(), a.exec.as_str()), (nome, "gnome-text-editor"));
        assert!(parse_desktop("[Desktop Entry]\nType=Application\nName=X\nExec=x\nNoDisplay=true\n").is_none());
        assert!(parse_desktop("[Desktop Entry]\nType=Application\nName=X\nExec=x\nOnlyShowIn=GNOME;\n").is_none());
    }
}
