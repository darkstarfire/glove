//! Arquivos: navegador de pastas do Glove (colunas, lista e ícones).

use glove_config::tr;
mod appimage;
mod abas;
mod apps;
mod info;
mod installer;
mod morph;
mod places;
mod nearby;
mod new_folder;
mod mesa;
mod ops;
mod preferencias;
mod quicklook;
mod rede;
mod smart;
mod thumb;
mod trust;
mod uninstall;

use std::rc::Rc;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use glove_ui::{
    paint::{draw::*, icons::{self, Icon}, textpage, Color, Theme, Variant},
    run,
    ui::Key,
    App, Column, Glyph, Menu, MenuItem, Rect, TableRow, TableState, TableStyle, Transition, Ui, WindowOptions, SCROLLBAR_W, SEARCH_H, SEGMENT_H, SEGMENT_W,
};

/// Barra de ferramentas em metal, emendada no título (como no Tiger).
const TOOLBAR_H: f32 = 40.0;
/// Pastas lidas guardadas: passando disto, ficam só as que estão na tela (as outras são
/// lidas de novo se voltarem). Navegar por uma árvore grande sem copiar nem mover nada
/// guardava a lista de cada pasta visitada até fechar a janela.
const LIST_CACHE_MAX: usize = 128;
/// Menu da engrenagem: logo abaixo do botão.
const GEAR_MENU_X: f32 = 12.0 + 5.0 * SEGMENT_W + 24.0;
/// Faixa de baixo em metal, com o status.
const BOTTOM_H: f32 = 22.0;
/// Barra lateral com discos e lugares.
const SIDEBAR_MIN: f32 = 120.0;
const SIDEBAR_MAX: f32 = 400.0;
/// Linhas da barra lateral (ícones de 24, como no Tiger).
const SIDE_ROW: f32 = 30.0;
/// Margem de metal em volta dos painéis (lateral e conteúdo) e entre eles.
const PANE_M: f32 = 6.0;
const PANE_GAP: f32 = 6.0;
const ROW_H: f32 = 18.0;
/// Pasta com mola: quanto tempo segurar em cima até ela abrir.
const SPRING_MS: u64 = 900;
/// The folder under what is being dragged is marked after this long (the drop goes in it
/// at once all the same).
const MARK_MS: u64 = 180;
const COL_MIN: f32 = 140.0;
const COL_MAX: f32 = 600.0;
/// Transições (ver `Transition`): trocar de visão, navegar, o triângulo da Lista e a
/// rolagem da visão em Colunas.
const CASCADE_MS: u64 = 200;
const COL_SCROLL_MS: u64 = 220;

#[derive(Clone, Copy, PartialEq)]
enum View {
    Icons,
    List,
    Columns,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Folder,
    Text,
    Code,
    Picture,
    Audio,
    Video,
    Archive,
    Pdf,
    /// App da pasta Aplicativos.
    App,
    /// Computador ou compartilhamento da pasta Rede.
    Server,
    /// A program (ELF) with no extension of a known type.
    Program,
    Other,
}

#[derive(Clone)]
struct Entry {
    name: String,
    path: PathBuf,
    kind: Kind,
    size: u64,
    modified: Option<SystemTime>,
    /// Atalho (link simbólico): ganha a setinha no ícone.
    link: bool,
    /// Ícone próprio (apps da pasta Aplicativos).
    app_icon: Option<Icon>,
    /// Rótulo de cor (0 = nenhum, 1 a 7).
    label: u8,
}

impl Entry {
    fn icon(&self) -> Icon {
        match self.kind {
            Kind::Folder => special_folder(&self.path).map(Icon::SpecialFolder).unwrap_or(Icon::Folder),
            Kind::Text => Icon::Document,
            Kind::Code => Icon::CodeFile,
            Kind::Picture => Icon::Picture,
            Kind::Audio => Icon::AudioFile,
            Kind::Video => Icon::VideoFile,
            Kind::Archive => Icon::ArchiveFile,
            Kind::Pdf => Icon::PdfFile,
            Kind::App => self.app_icon.unwrap_or(Icon::Window),
            Kind::Server => Icon::Server,
            Kind::Program => Icon::Terminal,
            Kind::Other => Icon::File,
        }
    }
    fn type_name(&self) -> &'static str {
        match self.kind {
            Kind::Folder => tr!("Pasta"),
            Kind::Text => tr!("Documento de texto"),
            Kind::Code => tr!("Código-fonte"),
            Kind::Picture => tr!("Imagem"),
            Kind::Audio => tr!("Áudio"),
            Kind::Video => tr!("Vídeo"),
            Kind::Archive => tr!("Arquivo compactado"),
            Kind::Pdf => tr!("Documento PDF"),
            Kind::App => tr!("Aplicativo"),
            Kind::Server => tr!("Servidor"),
            Kind::Program => tr!("Programa"),
            Kind::Other => tr!("Documento"),
        }
    }
    /// Desenha o ícone (com a marca de atalho, se for um link).
    fn draw_icon(&self, c: &mut glove_ui::paint::draw::Canvas, fonts: &glove_ui::paint::Fonts, x: f32, y: f32, s: f32) {
        // Texto e código, a partir de 32 pontos: a folha com o começo do arquivo e a
        // extensão (feita numa thread; até ficar pronta, o ícone de sempre).
        let page = matches!(self.kind, Kind::Text | Kind::Code | Kind::Other)
            && s >= textpage::MIN_SIZE
            && textpage::draw_cached(c, &self.path, textpage::stamp(self.modified, self.size), x, y, s);
        if !page {
            icons::draw(c, fonts, self.icon(), x, y, s, None);
        }
        if self.link {
            icons::alias_badge(c, x, y, s);
        }
    }
}

/// The icon view as drawn (see `icon_geom`).
struct IconGeom {
    dir: PathBuf,
    cell: (f32, f32),
    cells: Vec<(PathBuf, places::Place)>,
}

/// The icon sizes the zoom goes through (Ctrl+plus / Ctrl+minus) and its limits.
const ICON_MIN: u32 = 16;
const ICON_MAX: u32 = 256;
const ICON_STEPS: [u32; 10] = [16, 24, 32, 48, 64, 80, 96, 128, 192, 256];

/// The next size of the zoom up (`dir` > 0) or down from `s`.
fn zoom_step(s: u32, dir: i32) -> u32 {
    if dir > 0 {
        ICON_STEPS.iter().copied().find(|&v| v > s).unwrap_or(ICON_MAX)
    } else {
        ICON_STEPS.iter().rev().copied().find(|&v| v < s).unwrap_or(ICON_MIN)
    }
}

fn kind_of(path: &Path, is_dir: bool) -> Kind {
    if is_dir {
        return Kind::Folder;
    }
    let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "txt" | "md" | "log" | "conf" | "ini" | "csv" | "desktop" | "rtf" => Kind::Text,
        "rs" | "toml" | "json" | "c" | "h" | "cpp" | "hpp" | "py" | "sh" | "xml" | "html" | "css" | "js" | "ts" | "yaml" | "yml" | "go" | "java" | "rb" | "lua" => Kind::Code,
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "tif" | "tiff" => Kind::Picture,
        "mp3" | "ogg" | "oga" | "flac" | "wav" | "m4a" | "opus" | "aac" => Kind::Audio,
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "m4v" | "ogv" => Kind::Video,
        "zip" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "7z" | "rar" | "zst" | "deb" | "rpm" => Kind::Archive,
        "pdf" => Kind::Pdf,
        // A program has no extension (or .bin, .run, .x86_64): its first bytes say.
        "" | "bin" | "run" | "x86_64" | "x86" | "elf" if elf(path) => Kind::Program,
        _ => Kind::Other,
    }
}

fn elf(p: &Path) -> bool {
    let mut head = [0u8; 4];
    std::fs::File::open(p).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head)).is_ok() && &head == b"\x7fELF"
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/".into()))
}


/// Pasta especial (Mesa, Documentos…) desta pasta, se for uma delas.
/// As pastas do usuário são lidas uma vez só.
fn special_folder(p: &Path) -> Option<icons::FolderKind> {
    use icons::FolderKind as F;
    static MAP: std::sync::OnceLock<Vec<(PathBuf, F)>> = std::sync::OnceLock::new();
    let map = MAP.get_or_init(|| {
        let mut v = vec![(home(), F::Home), (apps::apps_dir(), F::Applications), (apps::utils_dir(), F::Applications)];
        for (key, k) in [("DESKTOP", F::Desktop), ("DOCUMENTS", F::Documents), ("DOWNLOAD", F::Downloads), ("PICTURES", F::Pictures), ("MUSIC", F::Music), ("VIDEOS", F::Videos), ("PUBLICSHARE", F::Public), ("TEMPLATES", F::Templates)] {
            if let Some(d) = user_dir(key) {
                v.push((d, k));
            }
        }
        v
    });
    map.iter().find(|(d, _)| d == p).map(|(_, k)| *k)
}

/// Pasta do usuário pelo ~/.config/user-dirs.dirs (ex.: "MUSIC" → ~/Músicas).
/// None se não estiver definida ou for a própria pasta pessoal.
fn user_dir(key: &str) -> Option<PathBuf> {
    let h = home();
    let text = std::fs::read_to_string(h.join(".config/user-dirs.dirs")).ok()?;
    let line = text.lines().find(|l| l.starts_with(&format!("XDG_{key}_DIR=")))?;
    let v = line.split_once('=')?.1.trim().trim_matches('"');
    let p = match v.strip_prefix("$HOME") {
        Some(rest) => h.join(rest.trim_start_matches('/')),
        None => PathBuf::from(v),
    };
    (p != h && p.is_dir()).then_some(p)
}

fn trash_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share"));
    base.join("Trash")
}

fn display_name(p: &Path) -> String {
    if let Some(n) = apps::display_name(p) {
        return n.into();
    }
    if smart::is_smart(p) {
        let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        return if p.starts_with("/:Busca/") { tr!("Busca: {}", n) } else { n };
    }
    if p == Path::new("/") {
        return tr!("Computador").into();
    }
    if p == home() {
        return tr!("Início").into();
    }
    if p == trash_dir().join("files") {
        return tr!("Lixeira").into();
    }
    if p == Path::new(rede::ROOT) {
        return tr!("Rede").into();
    }
    // Servidor conectado (pasta do gvfs): "fotos em casa.local".
    if p.parent() == Some(glove_config::discos::gvfs_dir().as_path()) {
        if let Some(n) = p.file_name() {
            return glove_config::discos::server_name(&n.to_string_lossy());
        }
    }
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

/// Ordem da vista de ícones: "nome" (pastas primeiro, como a lista), "data" e
/// "tamanho" (maiores e mais novos primeiro) ou "tipo" (pela extensão).
fn sort_entries(v: &mut [Entry], by: &str) {
    match by {
        "date" => v.sort_by(|a, b| b.modified.cmp(&a.modified)),
        "size" => v.sort_by(|a, b| (b.kind == Kind::Folder).cmp(&(a.kind == Kind::Folder)).then(b.size.cmp(&a.size))),
        "kind" => v.sort_by(|a, b| {
            let ext = |e: &Entry| if e.kind == Kind::Folder { String::new() } else { e.path.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_else(|| "~".into()) };
            ext(a).cmp(&ext(b)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }),
        _ => {}
    }
}

/// Símbolo ⏏ (triângulo sobre uma barra) com centro em (cx, cy).
fn draw_eject(c: &mut glove_ui::paint::draw::Canvas, cx: f32, cy: f32, r: f32, col: Color) {
    let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
    pb.move_to(cx, cy - r);
    pb.line_to(cx + r, cy + r * 0.25);
    pb.line_to(cx - r, cy + r * 0.25);
    pb.close();
    c.fill(pb.finish(), &solid(col));
    c.fill_rect(cx - r, cy + r * 0.55, 2.0 * r, r * 0.45, &solid(col));
}

/// Cor do rótulo `n` (1 a 7); 0 = sem rótulo.
fn label_color(n: u8) -> Option<Color> {
    let (r, g, b) = *glove_config::arquivos::LABEL_COLORS.get((n as usize).checked_sub(1)?)?;
    Some(rgba(r, g, b, 255))
}

fn human_size(n: u64) -> String {
    let f = n as f64;
    let s = if n < 1024 {
        tr!("{} bytes", n)
    } else if f < 1024.0 * 1024.0 {
        format!("{:.0} KB", f / 1024.0)
    } else if f < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB", f / 1024.0 / 1024.0)
    } else {
        format!("{:.1} GB", f / 1024.0 / 1024.0 / 1024.0)
    };
    s.replace('.', glove_config::virgula())
}

fn human_date(t: Option<SystemTime>) -> String {
    let Some(t) = t else { return "—".into() };
    let secs = t.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs() as libc::time_t).unwrap_or(0);
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs() as libc::time_t).unwrap_or(0);
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&secs, &mut tm);
        let mut today: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut today);
        let mut yest: libc::tm = std::mem::zeroed();
        libc::localtime_r(&(now - 86_400), &mut yest);
        let same = |a: &libc::tm| a.tm_year == tm.tm_year && a.tm_yday == tm.tm_yday;
        let hm = format!("{:02}:{:02}", tm.tm_hour, tm.tm_min);
        if same(&today) {
            tr!("Hoje, {}", hm)
        } else if same(&yest) {
            tr!("Ontem, {}", hm)
        } else {
            format!("{:02}/{:02}/{}, {hm}", tm.tm_mday, tm.tm_mon + 1, tm.tm_year + 1900)
        }
    }
}

/// Dá para criar e apagar itens nesta pasta?
fn writable(p: &Path) -> bool {
    let Ok(c) = std::ffi::CString::new(p.as_os_str().as_encoded_bytes()) else { return false };
    unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 }
}

fn free_space(p: &Path) -> Option<u64> {
    let c = std::ffi::CString::new(p.as_os_str().as_encoded_bytes()).ok()?;
    unsafe {
        let mut st: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(c.as_ptr(), &mut st) == 0).then(|| st.f_bavail as u64 * st.f_frsize as u64)
    }
}

fn read_dir(dir: &Path, hidden: bool) -> Result<Vec<Entry>, String> {
    let rd = std::fs::read_dir(dir).map_err(|e| tr!("Não foi possível abrir: {}", e))?;
    let mut v: Vec<Entry> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if !hidden && name.starts_with('.') {
                return None;
            }
            let path = e.path();
            let link = e.file_type().is_ok_and(|t| t.is_symlink());
            let meta = std::fs::metadata(&path).ok();
            let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
            Some(Entry {
                kind: kind_of(&path, is_dir),
                size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                modified: meta.as_ref().and_then(|m| m.modified().ok()),
                name,
                label: glove_config::arquivos::label_of(&path),
                path,
                link,
                app_icon: None,
            })
        })
        .collect();
    v.sort_by(|a, b| (b.kind == Kind::Folder).cmp(&(a.kind == Kind::Folder)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(v)
}

/// Move para a Lixeira no padrão freedesktop (outros apps Linux enxergam).
fn move_to_trash(p: &Path) -> Result<(), String> {
    let t = trash_dir();
    let (files, info) = (t.join("files"), t.join("info"));
    std::fs::create_dir_all(&files).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&info).map_err(|e| e.to_string())?;
    let base = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "item".into());
    let mut name = base.clone();
    let mut n = 2;
    while files.join(&name).exists() || info.join(format!("{name}.trashinfo")).exists() {
        name = format!("{base} {n}");
        n += 1;
    }
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs() as libc::time_t).unwrap_or(0);
    let date = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        format!("{}-{:02}-{:02}T{:02}:{:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec)
    };
    let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    std::fs::write(info.join(format!("{name}.trashinfo")), format!("[Trash Info]\nPath={}\nDeletionDate={date}\n", abs.display())).map_err(|e| e.to_string())?;
    let dest = files.join(&name);
    if std::fs::rename(p, &dest).is_err() {
        // Outro disco: arquivos comuns são copiados e apagados.
        if p.is_file() {
            std::fs::copy(p, &dest).map_err(|e| e.to_string())?;
            std::fs::remove_file(p).map_err(|e| e.to_string())?;
        } else {
            let _ = std::fs::remove_file(info.join(format!("{name}.trashinfo")));
            return Err(tr!("Esta pasta está em outro disco e não pode ir para a Lixeira.").into());
        }
    }
    Ok(())
}

/// "%C3%A9" → "é" (o Path do .trashinfo pode vir codificado como URL).
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// "~/Doc" → /home/x/Doc.
fn expand_tilde(s: &str) -> PathBuf {
    match s.strip_prefix('~') {
        Some(rest) => home().join(rest.trim_start_matches('/')),
        None => PathBuf::from(s),
    }
}

/// Completa o caminho com Tab: o nome único que começa com o fim digitado, ou o
/// pedaço em comum entre os candidatos (só pastas).
fn complete_path(text: &str) -> String {
    let full = expand_tilde(text);
    let (dir, prefix) = if text.ends_with('/') {
        (full.clone(), String::new())
    } else {
        (full.parent().map(Path::to_path_buf).unwrap_or_else(|| "/".into()), full.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
    };
    let Ok(rd) = std::fs::read_dir(&dir) else { return text.to_string() };
    let mut names: Vec<String> = rd
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(&prefix) && (prefix.starts_with('.') || !n.starts_with('.')))
        .collect();
    names.sort();
    let Some(first) = names.first().cloned() else { return text.to_string() };
    let common: String = if names.len() == 1 {
        format!("{first}/")
    } else {
        let mut c = first.clone();
        for n in &names[1..] {
            while !n.starts_with(&c) {
                c.pop();
            }
        }
        c
    };
    // Mantém o jeito que foi escrito (com ~ ou não).
    let base = &text[..text.len() - prefix.len()];
    format!("{base}{common}")
}

/// Caminho de um file:// (com %XX).
/// Devolver: põe um item da Lixeira de volta onde estava. Devolve o destino.
fn put_back(item: &Path) -> Result<PathBuf, String> {
    put_back_in(&trash_dir(), item)
}

fn put_back_in(t: &Path, item: &Path) -> Result<PathBuf, String> {
    let name = item.file_name().ok_or(tr!("item inválido"))?.to_string_lossy().into_owned();
    let info = t.join("info").join(format!("{name}.trashinfo"));
    let text = std::fs::read_to_string(&info).map_err(|_| "Não se sabe de onde este item veio.".to_string())?;
    let orig = text.lines().find_map(|l| l.strip_prefix("Path=")).ok_or(tr!("Não se sabe de onde este item veio."))?;
    let dest = PathBuf::from(percent_decode(orig));
    if dest.exists() {
        return Err(tr!("Já existe um item chamado “{}” no lugar de origem.", dest.file_name().unwrap_or_default().to_string_lossy()));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::rename(item, &dest).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(info);
    Ok(dest)
}

/// Esvazia a Lixeira: apaga os itens e os registros de origem.
fn empty_trash() -> Result<(), String> {
    empty_trash_in(&trash_dir())
}

fn empty_trash_in(t: &Path) -> Result<(), String> {
    for sub in ["files", "info"] {
        let Ok(rd) = std::fs::read_dir(t.join(sub)) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let r = if e.file_type().is_ok_and(|ft| ft.is_dir()) { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
            r.map_err(|err| format!("{}: {err}", p.display()))?;
        }
    }
    Ok(())
}

/// Janela de confirmação de "Esvaziar Lixeira…" (glove-files --empty-trash).
struct EmptyTrash {
    count: usize,
    error: Option<String>,
}

impl App for EmptyTrash {
    fn ui(&mut self, ui: &mut Ui) {
        use glove_ui::AlertKind;
        if let Some(e) = self.error.clone() {
            if ui.alert_window(AlertKind::Stop, tr!("Não foi possível esvaziar a Lixeira."), &e, &["OK"]).is_some() {
                ui.close = true;
            }
            return;
        }
        let text = tr!("{} {} na Lixeira. Esta ação não pode ser desfeita.", self.count, if self.count == 1 { tr!("item") } else { tr!("itens") });
        match ui.alert_window(AlertKind::Caution, tr!("Tem certeza de que deseja apagar para sempre os itens da Lixeira?"), &text, &[tr!("Cancelar"), tr!("Esvaziar Lixeira")]) {
            Some(1) => match empty_trash() {
                Ok(()) => ui.close = true,
                Err(e) => self.error = Some(e),
            },
            Some(_) => ui.close = true,
            None => {}
        }
    }
}

/// Apagar Imediatamente (da pilha de Downloads do Dock): pergunta antes, como no Mac.
struct DeleteNow {
    paths: Vec<PathBuf>,
    error: Option<String>,
}

impl App for DeleteNow {
    fn ui(&mut self, ui: &mut Ui) {
        use glove_ui::AlertKind;
        if let Some(e) = self.error.clone() {
            if ui.alert_window(AlertKind::Stop, tr!("Não foi possível apagar."), &e, &["OK"]).is_some() {
                ui.close = true;
            }
            return;
        }
        let title = match self.paths.as_slice() {
            [p] => tr!("Tem certeza de que deseja apagar “{}” para sempre?", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            _ => tr!("Tem certeza de que deseja apagar estes {} itens para sempre?", self.paths.len()),
        };
        match ui.alert_window(AlertKind::Caution, &title, tr!("Esta ação não pode ser desfeita."), &[tr!("Cancelar"), tr!("Apagar")]) {
            Some(1) => {
                for p in &self.paths {
                    let r = if p.is_dir() && !p.is_symlink() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
                    if let Err(e) = r {
                        self.error = Some(format!("{}: {e}", p.display()));
                        return;
                    }
                }
                ui.close = true;
            }
            Some(_) => ui.close = true,
            None => {}
        }
    }
}

/// Abre um programa sem ficar esperando por ele; uma thread recolhe o
/// processo quando ele termina (sem zumbis).
fn launch(cmd: &mut std::process::Command) -> std::io::Result<()> {
    let mut child = cmd.spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

fn sibling(name: &str) -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(name))).filter(|p| p.is_file()).unwrap_or_else(|| name.into())
}

fn open_file(e: &Entry) {
    use std::process::Command;
    let out = |args: &[&str]| Command::new("xdg-mime").args(args).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let ext = e.path.extension().and_then(|x| x.to_str()).map(|x| x.to_ascii_lowercase()).unwrap_or_default();
    if e.kind == Kind::Archive && expandable(&e.path) {
        let _ = launch(Command::new(sibling("glove-archive")).arg("expand").arg(&e.path));
        return;
    }
    // AppImage, .deb, .rpm: the install window (dropping on Applications).
    if appimage::is_appimage(&e.path) || installer::package_kind(&e.path).is_some() {
        let _ = launch(Command::new(sibling("glove-files")).arg("--install").arg(&e.path));
        return;
    }
    // A program or an app launcher: the question (when it came from outside) is a window
    // of its own, in a process of its own.
    if trust::program_kind(&e.path).is_some() {
        let _ = launch(Command::new(sibling("glove-files")).arg("--open").arg(&e.path));
        return;
    }
    // A screen of Glove Forms (its own package): the designer. Its type is XML or plain text
    // for xdg-mime, whose default app (the browser, the text editor) would take it.
    if ext == "gform" && info::app_installed("glove-forms.desktop") {
        let _ = launch(Command::new("gforms").arg(&e.path));
        return;
    }
    // The default app of this file's type (Get Info ▸ Open With ▸ Use for all), read from
    // the lists themselves: `xdg-mime query default` and `xdg-open` can pick another app.
    let mime = out(&["query", "filetype", &e.path.to_string_lossy()]);
    let def = if mime.is_empty() { None } else { glove_config::arquivos::default_app(&mime) }.unwrap_or_default();
    let mut cmd = if let Some(bin) = def.strip_suffix(".desktop").filter(|b| b.starts_with("glove-")) {
        Command::new(sibling(bin))
    } else if !def.is_empty() {
        let _ = launch(Command::new("sh").arg("-c").arg(glove_config::arquivos::open_with_command(&def, std::slice::from_ref(&e.path))));
        return;
    } else {
        // Sem padrão: os apps do Glove para o que eles abrem.
        match e.kind {
            Kind::Text => Command::new(sibling("glove-edit")),
            Kind::Picture if glove_ui::image::format_of(&e.path).is_some() => Command::new(sibling("glove-view")),
            _ if ext == "pdf" => Command::new(sibling("glove-view")),
            _ if ["ttf", "otf", "ttc"].contains(&ext.as_str()) => Command::new(sibling("glove-fonts")),
            _ if ["mp4", "mkv", "webm", "mov", "avi", "m4v", "mpg", "mpeg", "ogv"].contains(&ext.as_str()) => Command::new(sibling("glove-video")),
            _ => {
                // An app that says it opens exactly this type (its .desktop) before xdg-open,
                // which falls back to the parent type (an .gform is XML: the browser).
                if let Some((id, _)) = info::apps_for(&mime).into_iter().next() {
                    let _ = launch(Command::new("sh").arg("-c").arg(glove_config::arquivos::open_with_command(&id, std::slice::from_ref(&e.path))));
                    return;
                }
                Command::new("xdg-open")
            }
        }
    };
    let _ = launch(cmd.arg(&e.path));
}

/// Nome encurtado no meio ("Captura de tela…07.55.png") para caber em menus.
fn short_name(name: &str, max: usize) -> String {
    let n = name.chars().count();
    if n <= max {
        return name.to_string();
    }
    let head: String = name.chars().take(max * 2 / 3).collect();
    let tail: String = name.chars().skip(n - (max - max * 2 / 3 - 1)).collect();
    format!("{head}…{tail}")
}

/// Arquivos que o Utilitário de Arquivo sabe expandir.
fn expandable(p: &Path) -> bool {
    let low = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    [".zip", ".tar", ".tgz", ".txz", ".tbz2", ".tzst", ".gz", ".xz", ".bz2", ".zst"].iter().any(|e| low.ends_with(e))
}

struct Files {
    /// Prévia: arquivo, zoom (1 = ajustar), deslocamento e o último ponto do arrasto.
    pv: (PathBuf, f32, (f32, f32), Option<(f32, f32)>),
    /// Pasta Aplicativos já montada (e quando).
    apps_cache: HashMap<PathBuf, (std::time::Instant, Rc<Vec<Entry>>)>,
    /// Prévia da imagem selecionada (coluna de detalhes).
    thumbs: thumb::Thumbs,
    view: View,
    /// Pasta da janela (raiz das colunas).
    base: PathBuf,
    /// Colunas abertas (a primeira é `base`).
    columns: Vec<PathBuf>,
    /// Item selecionado (na última coluna, ou na pasta atual).
    selected: Option<PathBuf>,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    /// Texto do campo de busca da barra.
    search: String,
    hidden: bool,
    cache: HashMap<PathBuf, (Option<SystemTime>, bool, Result<Rc<Vec<Entry>>, String>)>,
    scroll: HashMap<PathBuf, f32>,
    message: Option<String>,
    last_title: String,
    /// A seleção mudou pelo teclado: rolar a lista até ela.
    reveal: bool,
    /// Menu da engrenagem (ações) aberto.
    gear_open: bool,
    /// Copiar/Recortar: os itens e se é para mover ao colar.
    clip: Option<(Vec<PathBuf>, bool)>,
    /// Esperando o texto da área de transferência (colar vindo de outro app).
    /// The folder where one pasted, until what was copied in another app (or computer) comes.
    paste_wait: Option<PathBuf>,
    /// Nomes repetidos: a pergunta antes de copiar (itens, nomes, mover).
    ask: Option<(Vec<ops::Item>, Vec<String>, bool)>,
    /// Renaming changed the extension: the item, the name typed, the old and new
    /// extension (asked, as in the Finder).
    ext_ask: Option<(PathBuf, String, String, String)>,
    /// Cópia em andamento: progresso, verbo ("Copiando"/"Movendo") e quantos itens.
    job: Option<(Arc<ops::Progress>, &'static str, usize)>,
    /// Arrastar: item, onde começou e se já virou arraste.
    drag: Option<(PathBuf, (f32, f32), bool)>,
    /// Pasta sob o mouse durante o arraste (neste quadro).
    drop_target: Option<PathBuf>,
    /// Arquivos sendo arrastados por cima desta janela (daqui ou de outro app).
    dnd_hover: bool,
    /// Clique num dos vários escolhidos: só vira seleção única ao soltar sem arrastar.
    defer_select: Option<(usize, Entry)>,
    /// Menu de contexto: posição e o item (None = clique no vazio).
    ctx: Option<((f32, f32), Option<PathBuf>)>,
    /// Renomeando no lugar: item, texto e se o campo acabou de abrir.
    rename: Option<(PathBuf, String, bool)>,
    /// O campo de renomear apareceu neste quadro.
    rename_shown: bool,
    /// Pastas visitadas por último.
    recent: Vec<PathBuf>,
    /// "Ir para a pasta…": o texto e se a folha acabou de abrir.
    goto: Option<(String, bool)>,
    /// Lista: coluna e direção da ordenação (Nome crescente no começo).
    list_sort: (usize, bool),
    /// Lista: pastas abertas no lugar (triângulo).
    expanded: std::collections::HashSet<PathBuf>,
    /// The rows of the list view, ready (sorting 600 items and writing their dates on every
    /// frame took most of the time of a frame): made again only when what decides them
    /// changes (the listings, the order, the open folders, the options).
    list_rows_cache: Option<(u64, Rc<(Vec<Entry>, Vec<TableRow>)>)>,
    /// Outros itens escolhidos (Ctrl/Shift e retângulo), além de `selected`.
    extra: Vec<PathBuf>,
    /// Retângulo elástico (ícones): onde começou.
    band: Option<(f32, f32)>,
    /// inotify: atualiza sozinho quando as pastas à vista mudam.
    notify_fd: i32,
    watched: HashMap<i32, PathBuf>,
    /// Onde a busca da barra procura (a pasta em que se estava).
    search_scope: PathBuf,
    /// Preferências do Arquivos e Opções de Visualização (config.toml, [files]).
    cfg: glove_config::arquivos::Files,
    /// Submenu aberto no menu de contexto: (qual, topo da linha que o abriu).
    ctx_sub: Option<(String, f32)>,
    /// Barra de ferramentas e lateral escondidas (pílula do título, Ctrl+Alt+T).
    bare: bool,
    /// Pasta com mola: a pasta sob o que está sendo arrastado e desde quando.
    spring: Option<(PathBuf, std::time::Instant)>,
    /// The folder under what is being dragged, and since when (marked after `MARK_MS`).
    drop_since: Option<(PathBuf, std::time::Instant)>,
    /// Pasta Rede: quando foi lida e o que achou (nome, endereço); a busca roda numa thread.
    network: Arc<std::sync::Mutex<(Option<std::time::Instant>, bool, Vec<(String, String)>)>>,
    /// Pendrives montados (relidos a cada 2 s para a barra lateral).
    mounts: (Option<std::time::Instant>, Vec<glove_config::discos::Mount>),
    /// The disks nobody mounted (read with the mounts): the sidebar lists them, a click mounts.
    unmounted: Vec<glove_config::discos::Unmounted>,
    /// A disk being mounted (udisks may be asking the admin password): its device and the answer.
    mounting: Option<(String, std::sync::mpsc::Receiver<Result<PathBuf, String>>)>,
    /// Olhada Rápida (Espaço).
    ql: quicklook::QuickLook,
    /// A janela da Nova Pasta, aberta.
    new_folder: Option<new_folder::NewFolder>,
    /// A tabela da Lista (guarda o arraste das divisórias entre os quadros).
    list_table: TableState,
    /// Arrastando a divisória da barra lateral (largura no começo, x no começo).
    side_drag: Option<(f32, f32)>,
    /// Larguras das colunas da visão em Colunas (por pasta) e o arraste de uma borda.
    col_widths: HashMap<PathBuf, f32>,
    col_drag: Option<(PathBuf, f32, f32)>,
    /// Rolagem mostrada da visão em Colunas: de onde, para onde e o andamento.
    col_scroll: (f32, f32, Transition),
    /// Transição do conteúdo: onde cada item estava (`morph_from`), onde está neste
    /// quadro (`spots`, anotado por cada visão) e o andamento.
    morph: Transition,
    morph_from: HashMap<PathBuf, morph::Spot>,
    spots: Vec<morph::Spot>,
    /// The pictures of the moving items (made once per transition).
    sprites: morph::Sprites,
    /// A transition ran since the last one ended (its pictures count as one turn).
    morph_turn: bool,
    /// Where the user left each item in the icon view (by folder).
    places: places::Places,
    /// The icon view as last drawn: folder, cell size and each item's cell. For dropping items where they fall.
    icon_geom: Option<IconGeom>,
    /// The drag that started in the icon view: where the mouse was and the cells of the
    /// dragged items (a drop in the same folder moves them by as much as the mouse went).
    drag_origin: Option<((f32, f32), Vec<(String, places::Place)>)>,
    /// The icon size changed by the zoom and not saved yet (saved once the mouse is up).
    zoom_unsaved: bool,
    /// The next frame moves the items to their new places (zoom, Clean Up).
    morph_req: bool,
    /// Os itens estão se movendo: as visões não desenham os ícones e os nomes (quem os
    /// desenha é a transição, no lugar do momento).
    morphing: bool,
    last_view: View,
    last_base: PathBuf,
    /// O triângulo da Lista: a pasta que abre (true) ou fecha e o andamento.
    cascade: Option<(PathBuf, bool, Transition)>,
    /// Abas guardadas (vazio = uma aba só) e qual está na frente.
    abas: Vec<abas::Aba>,
    aba: usize,
}

impl Files {
    fn new(start: PathBuf) -> Self {
        Self {
            view: View::List,
            columns: vec![start.clone()],
            base: start,
            selected: None,
            back: Vec::new(),
            forward: Vec::new(),
            search: String::new(),
            thumbs: thumb::Thumbs::default(),
            pv: (PathBuf::new(), 1.0, (0.0, 0.0), None),
            apps_cache: HashMap::new(),
            hidden: false,
            cache: HashMap::new(),
            scroll: HashMap::new(),
            message: None,
            last_title: String::new(),
            reveal: false,
            gear_open: false,
            clip: None,
            paste_wait: None,
            ask: None,
            job: None,
            drag: None,
            drop_target: None,
            dnd_hover: false,
            defer_select: None,
            ctx: None,
            rename: None,
            rename_shown: false,
            ext_ask: None,
            recent: Vec::new(),
            goto: None,
            list_sort: (0, true),
            expanded: std::collections::HashSet::new(),
            list_rows_cache: None,
            extra: Vec::new(),
            band: None,
            notify_fd: notify_init(),
            watched: HashMap::new(),
            search_scope: home(),
            cfg: glove_config::Config::load().files,
            ctx_sub: None,
            mounts: (None, Vec::new()),
            unmounted: Vec::new(),
            mounting: None,
            ql: Default::default(),
            new_folder: None,
            list_table: TableState::default(),
            side_drag: None,
            col_widths: HashMap::new(),
            col_drag: None,
            col_scroll: (0.0, 0.0, Transition::default()),
            morph: Transition::default(),
            morph_from: HashMap::new(),
            sprites: morph::Sprites::default(),
            morph_turn: false,
            places: places::Places::default(),
            icon_geom: None,
            drag_origin: None,
            zoom_unsaved: false,
            morph_req: false,
            spots: Vec::new(),
            morphing: false,
            last_view: View::List,
            last_base: PathBuf::new(),
            cascade: None,
            abas: Vec::new(),
            aba: 0,
            spring: None,
            drop_since: None,
            bare: false,
            network: Arc::new(std::sync::Mutex::new((None, false, Vec::new()))),
        }
    }

    /// Pendrives montados (lista guardada por 2 s).
    fn removable(&mut self) -> Vec<glove_config::discos::Mount> {
        if self.mounts.0.is_none_or(|t| t.elapsed().as_secs() >= 2) {
            let mut v = glove_config::discos::removable_mounts();
            v.extend(glove_config::discos::server_mounts());
            self.mounts = (Some(std::time::Instant::now()), v);
            self.unmounted = glove_config::discos::unmounted_volumes();
        }
        self.mounts.1.clone()
    }

    /// A click on a disk nobody mounted: mounts it apart (an internal disk asks the admin
    /// password) and opens it when it is there (`mount_done`).
    fn mount(&mut self, dev: String) {
        if self.mounting.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let d = dev.clone();
        std::thread::spawn(move || {
            let _ = tx.send(glove_config::discos::mount_volume(&d));
        });
        self.mounting = Some((dev, rx));
    }

    /// The answer of the mount, when it came: the disk opens, or the reason shows.
    fn mount_done(&mut self) {
        let Some((_, rx)) = &self.mounting else { return };
        let Ok(r) = rx.try_recv() else { return };
        self.mounting = None;
        self.mounts.0 = None;
        match r {
            Ok(p) => self.go(p),
            Err(e) => self.message = Some(tr!("Não foi possível abrir o disco: {}", e)),
        }
    }

    /// O disco removível em que está a pasta à vista ou o item escolhido.
    fn ejectable(&mut self) -> Option<PathBuf> {
        let here = self.selected.clone().unwrap_or_else(|| self.current());
        self.removable().into_iter().map(|m| m.path).find(|m| here.starts_with(m))
    }

    fn eject(&mut self, mount: PathBuf) {
        // Sair da pasta do disco antes (senão ele fica "em uso" por esta janela).
        if self.base.starts_with(&mount) {
            self.go(home());
        }
        self.mounts.0 = None;
        let _ = launch(std::process::Command::new(sibling("glove-files")).arg("--eject").arg(mount));
    }

    /// Colar/soltar `srcs` em `dir`: pergunta antes se algum nome já existe lá.
    fn transfer(&mut self, srcs: Vec<PathBuf>, dir: PathBuf, mv: bool) {
        if srcs.is_empty() || self.job.is_some() {
            return;
        }
        // Soltar na mesma pasta não faz nada.
        if mv && srcs.iter().all(|s| s.parent() == Some(dir.as_path())) {
            return;
        }
        let (items, clashes) = ops::plan(&srcs, &dir);
        if clashes.is_empty() {
            self.start_job(items, mv);
        } else {
            self.ask = Some((items, clashes, mv));
        }
    }

    fn start_job(&mut self, items: Vec<ops::Item>, mv: bool) {
        let n = items.len();
        self.job = Some((ops::start(items, mv), if mv { tr!("Movendo") } else { tr!("Copiando") }, n));
        if mv {
            self.clip = None;
        }
    }

    /// Alerta de nome repetido (folha da janela).
    fn ask_sheet(&mut self, ui: &mut Ui) {
        let Some((_, names, _)) = &self.ask else { return };
        let title = if names.len() == 1 {
            tr!("Já existe um item chamado “{}” nesta pasta.", names[0])
        } else {
            tr!("Já existem {} itens com esses nomes nesta pasta.", names.len())
        };
        let text = tr!("Deseja substituir pelo que está sendo copiado? Substituir apaga o que está lá agora.");
        match ui.alert(glove_ui::AlertKind::Caution, &title, text, &[tr!("Parar"), tr!("Manter os dois"), tr!("Substituir")]) {
            Some(0) => self.ask = None,
            Some(c) => {
                let (mut items, _, mv) = self.ask.take().unwrap();
                ops::resolve(&mut items, if c == 1 { ops::Conflict::KeepBoth } else { ops::Conflict::Replace });
                self.start_job(items, mv);
            }
            None => {}
        }
    }

    /// Faixa das pastas de busca. Devolve a área que sobra para os itens.
    fn search_bar(&mut self, ui: &mut Ui, area: Rect) -> Rect {
        let bh = 30.0;
        ui.c.fill_rect(area.x, area.y, area.w, bh, &vgrad(area.y, area.y + bh, &[(0.0, rgba(236, 238, 242, 255)), (1.0, rgba(222, 225, 230, 255))]));
        ui.c.hline(area.x, area.y + bh - 1.0, area.w, rgba(170, 172, 178, 255));
        let base = self.base.clone();
        let Some((q, scope)) = smart::query_of(&base, &self.search_scope) else { return area };
        let temp = base.starts_with("/:Busca/");
        let text = tr!("Buscando “{}” em {}", q, display_name(&scope));
        let t = ui.fonts.ellipsize(&text, 12.0, false, area.w - 150.0);
        ui.fonts.draw(ui.c, &t, area.x + 12.0, area.y + 19.5, 12.0, false, rgba(40, 40, 40, 255));
        let mut clicked = false;
        let label = if temp { tr!("Salvar") } else { tr!("Apagar Busca") };
        ui.area(Rect::new(area.x + area.w - 126.0, area.y + 4.0, 116.0, 22.0), |ui| clicked = ui.small_button(label));
        if clicked {
            if temp {
                match smart::save(&q, &q, &scope) {
                    Ok(p) => {
                        self.set_base(p);
                        self.message = Some(tr!("Busca salva: ela aparece na barra lateral.").into());
                    }
                    Err(e) => self.message = Some(tr!("Não foi possível salvar: {}", e)),
                }
            } else {
                smart::delete(&base);
                self.go(home());
            }
        }
        Rect::new(area.x, area.y + bh, area.w, area.h - bh)
    }

    /// Folha "Ir para a pasta": campo com o caminho (Tab completa), Ir e Cancelar.
    fn goto_sheet(&mut self, ui: &mut Ui) {
        let Some((mut text, first)) = self.goto.clone() else { return };
        // Tab: completa com o nome que começa com o que foi digitado (ou o pedaço comum).
        if ui.keys().iter().any(|k| k.key == Key::Tab) {
            text = complete_path(&text);
        }
        let w = ui.c.w;
        let (pw, ph) = (420.0, 112.0);
        let x = (w - pw) / 2.0;
        let y = 0.0;
        ui.c.fill(rrect(x + 3.0, y + 4.0, pw, ph, 6.0), &solid(rgba(0, 0, 0, 60)));
        ui.c.fill(rrect4(x, y, pw, ph, [0.0, 0.0, 6.0, 6.0]), &solid(ui.theme.body_b));
        ui.c.pinstripes(x, y, pw, ph - 6.0, ui.theme.body_a, ui.theme.body_b);
        ui.c.stroke(rrect4(x + 0.5, y, pw - 1.0, ph - 0.5, [0.0, 0.0, 6.0, 6.0]), &solid(rgba(0, 0, 0, 90)), 1.0);
        ui.fonts.draw(ui.c, tr!("Ir para a pasta:"), x + 18.0, y + 24.0, 13.0, true, rgba(20, 20, 20, 255));
        let (_, enter) = ui.text_field_in(Rect::new(x + 18.0, y + 34.0, pw - 36.0, 22.0), &mut text, first || ui.keys().iter().any(|k| k.key == Key::Tab));
        let mut go = enter;
        let mut cancel = ui.keys().iter().any(|k| k.key == Key::Escape);
        ui.area(Rect::new(x + pw - 210.0, y + 72.0, 90.0, 24.0), |ui| cancel |= ui.button(tr!("Cancelar")));
        ui.area(Rect::new(x + pw - 110.0, y + 72.0, 90.0, 24.0), |ui| go |= ui.default_button(tr!("Ir")));
        if cancel {
            self.goto = None;
            return;
        }
        if go {
            let p = expand_tilde(text.trim());
            if p.is_dir() {
                self.goto = None;
                self.go(p);
                return;
            }
            self.message = Some(tr!("A pasta “{}” não existe.", text.trim()));
        }
        self.goto = Some((text, false));
    }

    /// Painel de progresso da cópia, embaixo da janela, com Cancelar.
    fn job_panel(&mut self, ui: &mut Ui) {
        let Some((p, verb, n)) = &self.job else { return };
        if p.finished.load(Ordering::Relaxed) {
            if let Some(e) = p.error.lock().unwrap().clone() {
                self.message = Some(e);
            }
            self.job = None;
            self.cache.clear();
            ui.redraw = true;
            return;
        }
        ui.wake_after(std::time::Duration::from_millis(100));
        let (w, h) = (ui.c.w, ui.c.h);
        let (pw, ph) = (380.0, 92.0);
        let (x, y) = ((w - pw) / 2.0, h - BOTTOM_H - ph - 12.0);
        ui.c.fill(rrect(x + 2.0, y + 4.0, pw, ph, 8.0), &solid(rgba(0, 0, 0, 60)));
        ui.c.fill(rrect(x, y, pw, ph, 8.0), &solid(ui.theme.body_b));
        ui.c.pinstripes(x, y + 8.0, pw, ph - 16.0, ui.theme.body_a, ui.theme.body_b);
        ui.c.stroke(rrect(x + 0.5, y + 0.5, pw - 1.0, ph - 1.0, 8.0), &solid(rgba(0, 0, 0, 90)), 1.0);
        let label = format!("{verb} {n} {}…", if *n == 1 { "item" } else { "itens" });
        ui.fonts.draw(ui.c, &label, x + 16.0, y + 22.0, 13.0, true, rgba(20, 20, 20, 255));
        let cur = p.current.lock().unwrap().clone();
        let cur = ui.fonts.ellipsize(&cur, 11.0, false, pw - 32.0);
        ui.fonts.draw(ui.c, &cur, x + 16.0, y + 40.0, 11.0, false, rgba(70, 70, 70, 255));
        let total = p.total.load(Ordering::Relaxed);
        let frac = if total == 0 { None } else { Some((p.done.load(Ordering::Relaxed) as f32 / total as f32).min(1.0)) };
        ui.progress_in(Rect::new(x + 16.0, y + 54.0, pw - 130.0, 12.0), frac);
        let p2 = p.clone();
        ui.area(Rect::new(x + pw - 104.0, y + 50.0, 90.0, 22.0), |ui| {
            if ui.button(tr!("Cancelar")) {
                p2.cancel.store(true, Ordering::Relaxed);
            }
        });
    }

    /// Pasta com mola (como no Tiger): segurar o arrastado sobre uma pasta por um
    /// instante abre a pasta, e dá para continuar descendo até soltar.
    fn spring_folder(&mut self, ui: &mut Ui, dropped: bool) {
        // The mark of the folder under the mouse, after a moment (in every view).
        let under = self.drop_target.clone().filter(|_| self.dnd_hover && !dropped);
        match (&self.drop_since, &under) {
            (Some((p, _)), Some(u)) if p == u => {}
            (_, Some(u)) => self.drop_since = Some((u.clone(), std::time::Instant::now())),
            (_, None) => self.drop_since = None,
        }
        // Until the mark shows: wake up when it is due (an earlier wake may come first).
        if let Some((_, t)) = &self.drop_since {
            let due = std::time::Duration::from_millis(MARK_MS);
            if t.elapsed() < due {
                ui.wake_after(due - t.elapsed() + std::time::Duration::from_millis(5));
            }
        }
        // Opening it while dragging over it only in the icons (in the list and the columns
        // the folder is marked and the drop goes in it).
        let target = under.filter(|_| self.view == View::Icons).filter(|t| t.is_dir() && *t != self.current());
        match (&self.spring, target) {
            (Some((p, t)), Some(tg)) if *p == tg => {
                if t.elapsed() >= std::time::Duration::from_millis(SPRING_MS) {
                    self.spring = None;
                    self.go(tg);
                    ui.redraw = true;
                } else {
                    ui.wake_after(std::time::Duration::from_millis(100));
                }
            }
            (_, Some(tg)) => {
                self.spring = Some((tg, std::time::Instant::now()));
                ui.wake_after(std::time::Duration::from_millis(100));
            }
            (_, None) => self.spring = None,
        }
    }

    /// The folder marked as the place of the drop (the one under the dragged thing, after
    /// `MARK_MS`).
    fn drop_mark(&self) -> Option<PathBuf> {
        self.drop_since.as_ref().filter(|(_, t)| self.dnd_hover && t.elapsed() >= std::time::Duration::from_millis(MARK_MS)).map(|(p, _)| p.clone())
    }

    /// The items being dragged as they are drawn in the window (icon and name, a little
    /// translucent), for the picture that follows the mouse; `grab` stays under the mouse.
    fn drag_image(&self, ui: &mut Ui, items: &[PathBuf], grab: (f32, f32)) -> Option<glove_ui::DragImage> {
        let spots: Vec<&morph::Spot> = self.spots.iter().filter(|sp| items.contains(&sp.entry.path)).take(24).collect();
        if spots.is_empty() {
            return None;
        }
        // The box around the icons and the names.
        let name_w = |sp: &morph::Spot| ui.fonts.measure(&sp.name, sp.px, false);
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for sp in &spots {
            x0 = x0.min(sp.x).min(sp.lx - 5.0);
            y0 = y0.min(sp.y);
            x1 = x1.max(sp.x + sp.s).max(sp.lx + name_w(sp) + 5.0);
            y1 = y1.max(sp.y + sp.s).max(sp.ly + 5.0);
        }
        let pad = 4.0;
        let (w, h) = ((x1 - x0 + pad * 2.0).min(900.0), (y1 - y0 + pad * 2.0).min(900.0));
        let k = ui.drag_scale();
        let mut c = glove_ui::paint::draw::Canvas::new(w, h, k)?;
        c.dark_remap = ui.c.dark_remap;
        let accent = ui.theme.accent;
        for sp in &spots {
            let (ox, oy) = (sp.x - x0 + pad, sp.y - y0 + pad);
            sp.entry.draw_icon(&mut c, ui.fonts, ox, oy, sp.s);
            // The name on the selection pill, as it is in the window.
            let (lx, ly) = (sp.lx - x0 + pad, sp.ly - y0 + pad);
            let tw = name_w(sp);
            c.fill(rrect(lx - 5.0, ly - sp.px, tw + 10.0, sp.px + 4.0, (sp.px + 4.0) / 2.0), &solid(accent));
            ui.fonts.draw(&mut c, &sp.name, lx, ly, sp.px, false, Color::WHITE);
        }
        // A little see-through, as the dragged icons of the Finder.
        for p in c.pm.data_mut().chunks_exact_mut(4) {
            for v in p.iter_mut() {
                *v = (*v as u32 * 190 / 255) as u8;
            }
        }
        Some(glove_ui::DragImage { pixmap: c.pm, scale: k, hot: (grab.0 - x0 + pad, grab.1 - y0 + pad) })
    }

    /// Arrastar: depois de 5 pontos vira um arrastar do sistema (o ícone segue o
    /// mouse e dá para soltar em outra janela do Arquivos, numa pasta desta ou em
    /// outro app). Soltar sem arrastar num dos vários escolhidos o deixa sozinho.
    fn drag_frame(&mut self, ui: &mut Ui) {
        let Some((path, start, _)) = self.drag.clone() else { return };
        let (px, py) = ui.pointer();
        if ui.mouse_down() && ((px - start.0).powi(2) + (py - start.1).powi(2)) > 25.0 {
            self.drag = None;
            self.defer_select = None;
            // Arrastar um dos escolhidos leva todos eles.
            let items = if self.is_chosen(&path) { self.all_selected() } else { vec![path] };
            if !items.iter().any(|p| apps::is_virtual(p)) {
                // In the icon view, a drop back in this folder leaves them where they fall.
                self.drag_origin = self.icon_geom.as_ref().filter(|_| self.view == View::Icons).map(|g| {
                    let cells = g.cells.iter().filter(|(p, _)| items.contains(p)).filter_map(|(p, c)| Some((p.file_name()?.to_string_lossy().into_owned(), *c))).collect();
                    (start, cells)
                });
                match self.drag_image(ui, &items, start) {
                    Some(img) => ui.start_drag_files_with(&items, img),
                    None => ui.start_drag_files(&items),
                }
            }
            return;
        }
        if ui.mouse_released() || !ui.mouse_down() {
            self.drag = None;
            if let Some((ci, e)) = self.defer_select.take() {
                self.extra.clear();
                if ci != usize::MAX && self.view == View::Columns {
                    self.select_in_column(ci, &e);
                } else {
                    self.selected = Some(e.path.clone());
                }
                ui.redraw = true;
            }
        }
    }

    /// Arquivos soltos nesta janela: na pasta sob o mouse ou na pasta à vista.
    /// No mesmo disco movem; de outro disco, copiam (como no Mac).
    /// Items dragged from this icon view and dropped back in it, on no folder: they stay
    /// where they fell (the others keep their cells). Returns whether it was such a drop.
    fn drop_in_place(&mut self, paths: &[PathBuf], at: (f32, f32)) -> bool {
        let Some((start, moved)) = self.drag_origin.take() else { return false };
        let cur = self.current();
        let Some(g) = self.icon_geom.as_ref().filter(|g| g.dir == cur && self.view == View::Icons) else { return false };
        if self.drop_target.is_some() || paths.is_empty() || !paths.iter().all(|p| p.parent() == Some(cur.as_path())) {
            return false;
        }
        let (dx, dy) = ((at.0 - start.0) / g.cell.0, (at.1 - start.1) / g.cell.1);
        // Every item keeps the cell it has now (the grid does not shuffle around the moved
        // ones), and the moved ones go by as much as the mouse went.
        let mut all: Vec<(String, places::Place)> = g.cells.iter().filter_map(|(p, c)| Some((p.file_name()?.to_string_lossy().into_owned(), *c))).collect();
        for (name, (x, y)) in &moved {
            if let Some(slot) = all.iter_mut().find(|(n, _)| n == name) {
                slot.1 = ((x + dx).max(0.0), (y + dy).max(0.0));
            }
        }
        self.places.set(&cur, all);
        true
    }

    /// Where Ctrl+V (and "Colar") puts things: inside the folder chosen, when it is the only
    /// one chosen (not one of those being pasted: a folder does not go into itself); else
    /// the folder in view.
    fn paste_dir(&self, srcs: &[PathBuf]) -> PathBuf {
        let cur = self.current();
        match self.selected.as_ref() {
            Some(p) if self.extra.is_empty() && *p != cur && p.starts_with(&cur) && p.is_dir() && !apps::is_virtual(p) && !smart::is_smart(p) && !srcs.iter().any(|s| p.starts_with(s)) => p.clone(),
            _ => cur,
        }
    }

    fn handle_drop(&mut self, paths: Vec<PathBuf>) {
        use std::os::unix::fs::MetadataExt;
        let target = self.drop_target.clone().unwrap_or_else(|| self.current());
        if apps::is_virtual(&target) || smart::is_smart(&target) || !target.is_dir() {
            return;
        }
        let items: Vec<PathBuf> = paths.into_iter().filter(|p| p.exists() && p.parent() != Some(target.as_path()) && !target.starts_with(p)).collect();
        if items.is_empty() {
            return;
        }
        let dev = |p: &Path| std::fs::metadata(p).map(|m| m.dev()).ok();
        let same = items.iter().all(|p| dev(p) == dev(&target));
        self.transfer(items, target, same);
    }

    /// "Compactar “Fotos”" ou "Compactar 3 itens".
    fn compress_label(&self) -> String {
        match self.all_selected().as_slice() {
            [] => tr!("Compactar").into(),
            [one] => tr!("Compactar “{}”", short_name(&one.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), 24)),
            v => tr!("Compactar {} itens", v.len()),
        }
    }

    /// Todos os itens escolhidos (o principal primeiro).
    fn all_selected(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = self.selected.iter().cloned().collect();
        for e in &self.extra {
            if !v.contains(e) {
                v.push(e.clone());
            }
        }
        v
    }

    fn is_chosen(&self, p: &Path) -> bool {
        self.selected.as_deref() == Some(p) || self.extra.iter().any(|e| e == p)
    }

    /// Clique com Ctrl (alterna o item) ou Shift (faixa a partir do principal),
    /// entre itens da mesma pasta. Devolve verdadeiro se tratou o clique.
    fn multi_click(&mut self, ui: &Ui, e: &Entry, entries: &[Entry]) -> bool {
        let m = ui.mods();
        let same_dir = self.selected.as_ref().is_some_and(|s| s.parent() == e.path.parent());
        if !(m.ctrl || m.shift) || !same_dir {
            self.extra.clear();
            return false;
        }
        if m.ctrl {
            if self.selected.as_deref() == Some(e.path.as_path()) {
                self.selected = if self.extra.is_empty() { None } else { Some(self.extra.remove(0)) };
            } else if let Some(i) = self.extra.iter().position(|x| *x == e.path) {
                self.extra.remove(i);
            } else {
                self.extra.push(e.path.clone());
            }
        } else if let Some(anchor) = self.selected.clone() {
            let a = entries.iter().position(|x| x.path == anchor);
            let b = entries.iter().position(|x| x.path == e.path);
            if let (Some(a), Some(b)) = (a, b) {
                let (lo, hi) = (a.min(b), a.max(b));
                self.extra = entries[lo..=hi].iter().map(|x| x.path.clone()).filter(|p| *p != anchor).collect();
            }
        }
        true
    }

    /// Mantém o inotify observando as pastas à vista (colunas e as abertas na lista).
    fn sync_watches(&mut self) {
        if self.notify_fd < 0 {
            return;
        }
        let mut want: Vec<PathBuf> = self.columns.clone();
        want.extend(self.expanded.iter().cloned());
        want.retain(|p| !apps::is_virtual(p) && !smart::is_smart(p));
        let stale: Vec<i32> = self.watched.iter().filter(|(_, p)| !want.contains(p)).map(|(wd, _)| *wd).collect();
        for wd in stale {
            notify_remove(self.notify_fd, wd);
            self.watched.remove(&wd);
        }
        for p in want {
            if self.watched.values().any(|w| *w == p) {
                continue;
            }
            let Ok(c) = std::ffi::CString::new(p.as_os_str().as_encoded_bytes()) else { continue };
            let wd = notify_add(self.notify_fd, &c);
            if wd >= 0 {
                self.watched.insert(wd, p);
            }
        }
    }

    /// O item escolhido está dentro da Lixeira?
    fn in_trash(&self) -> bool {
        let files = trash_dir().join("files");
        self.selected.as_ref().is_some_and(|p| p.parent() == Some(files.as_path()))
    }

    /// Pasta "atual": a última coluna aberta.
    fn current(&self) -> PathBuf {
        self.columns.last().cloned().unwrap_or_else(|| self.base.clone())
    }

    /// Conteúdo de uma pasta, relido só se ela mudou (data de modificação).
    /// Os itens de uma pasta. A lista é compartilhada (Rc): é consultada várias
    /// vezes por quadro, e copiar centenas de itens a cada vez pesava.
    fn list(&mut self, dir: &Path) -> Result<Rc<Vec<Entry>>, String> {
        // Pasta inteligente: a busca roda uma vez e fica guardada até algo mudar.
        if smart::is_smart(dir) {
            if let Some((_, _, v)) = self.cache.get(dir) {
                return v.clone();
            }
            let Some((q, scope)) = smart::query_of(dir, &self.search_scope) else { return Err(tr!("Busca não encontrada.").into()) };
            let mut v: Vec<Entry> = smart::search(&q, &scope)
                .into_iter()
                .map(|path| {
                    let meta = std::fs::metadata(&path).ok();
                    let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
                    Entry {
                        name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                        kind: kind_of(&path, is_dir),
                        size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                        modified: meta.as_ref().and_then(|m| m.modified().ok()),
                        link: std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()),
                        app_icon: None,
                        label: glove_config::arquivos::label_of(&path),
                        path,
                    }
                })
                .collect();
            v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            let v = Rc::new(v);
            self.cache.insert(dir.to_path_buf(), (None, self.hidden, Ok(v.clone())));
            self.trim_cache();
            return Ok(v);
        }
        // Pasta Rede: o que o gvfs vê na rede (buscado numa thread, relido a cada 10 s).
        if rede::is_rede(dir) {
            let mut n = self.network.lock().unwrap();
            if !n.1 && n.0.is_none_or(|t| t.elapsed().as_secs() >= 10) {
                n.1 = true;
                let slot = self.network.clone();
                std::thread::spawn(move || {
                    let v = rede::scan();
                    *slot.lock().unwrap() = (Some(std::time::Instant::now()), false, v);
                });
            }
            let v: Vec<Entry> = n.2.iter().map(|(name, uri)| Entry { name: name.clone(), path: PathBuf::from(format!("{}/{uri}", rede::ROOT)), kind: Kind::Server, size: 0, modified: None, link: false, app_icon: None, label: 0 }).collect();
            return Ok(Rc::new(v));
        }
        // Pasta Aplicativos: montada com os apps instalados. Ler todos os .desktop
        // a cada consulta (várias por quadro) deixava a janela lenta: guarda por 5 s.
        if apps::is_virtual(dir) {
            if let Some((at, v)) = self.apps_cache.get(dir) {
                if at.elapsed() < std::time::Duration::from_secs(5) {
                    return Ok(v.clone());
                }
            }
            let utils = *dir == apps::utils_dir();
            let mut v: Vec<Entry> = Vec::new();
            if !utils {
                v.push(Entry { name: tr!("Utilitários").into(), path: apps::utils_dir(), kind: Kind::Folder, size: 0, modified: None, link: false, app_icon: None, label: 0 });
            }
            v.extend(apps::all().into_iter().filter(|a| a.utility == utils).map(|a| Entry { name: a.name, path: a.path, kind: Kind::App, size: 0, modified: None, link: false, app_icon: Some(a.icon), label: 0 }));
            let v = Rc::new(v);
            self.apps_cache.insert(dir.to_path_buf(), (std::time::Instant::now(), v.clone()));
            return Ok(v);
        }
        let mtime = std::fs::metadata(dir).and_then(|m| m.modified()).ok();
        if let Some((t, h, v)) = self.cache.get(dir) {
            if *t == mtime && *h == self.hidden {
                return v.clone();
            }
        }
        let v = read_dir(dir, self.hidden).map(Rc::new);
        self.cache.insert(dir.to_path_buf(), (mtime, self.hidden, v.clone()));
        self.trim_cache();
        v
    }

    /// Mantém o cache das pastas lidas no limite: ficam as da tela (a base, as colunas,
    /// as abertas na lista e a Lixeira, que acende o Esvaziar).
    fn trim_cache(&mut self) {
        if self.cache.len() <= LIST_CACHE_MAX {
            return;
        }
        let trash = trash_dir().join("files");
        let (base, columns, expanded) = (&self.base, &self.columns, &self.expanded);
        trim_listing(&mut self.cache, |p| p == base || p == trash || columns.iter().any(|c| c == p) || expanded.contains(p));
    }

    fn go(&mut self, p: PathBuf) {
        if p == self.base && self.columns.len() == 1 {
            return;
        }
        // Pastas recentes (Ir › Pastas Recentes).
        self.recent.retain(|r| *r != p);
        self.recent.insert(0, p.clone());
        self.recent.truncate(8);
        self.back.push(self.base.clone());
        self.forward.clear();
        self.set_base(p);
    }

    fn set_base(&mut self, p: PathBuf) {
        self.columns = vec![p.clone()];
        self.base = p;
        self.selected = None;
        self.message = None;
    }

    fn go_back(&mut self) {
        if let Some(p) = self.back.pop() {
            self.forward.push(self.base.clone());
            self.set_base(p);
        }
    }

    fn go_forward(&mut self) {
        if let Some(p) = self.forward.pop() {
            self.back.push(self.base.clone());
            self.set_base(p);
        }
    }

    fn go_up(&mut self) {
        if let Some(parent) = self.current().parent().map(Path::to_path_buf) {
            self.go(parent);
        }
    }

    /// Seleciona `e` dentro da coluna `col` (abre a pasta na coluna seguinte).
    fn select_in_column(&mut self, col: usize, e: &Entry) {
        self.columns.truncate(col + 1);
        self.selected = Some(e.path.clone());
        if e.kind == Kind::Folder {
            self.columns.push(e.path.clone());
        }
    }

    fn open(&mut self, e: &Entry) {
        if e.kind == Kind::Folder {
            if self.view != View::Columns {
                self.go(e.path.clone());
            }
        } else if e.kind == Kind::App {
            if let Err(m) = apps::open(&e.path) {
                self.message = Some(m);
            }
        } else if e.kind == Kind::Server {
            // Conectar (pede a senha, se o servidor quiser) e abrir numa janela.
            if let Some(uri) = rede::uri_of(&e.path) {
                let _ = launch(std::process::Command::new(sibling("glove-files")).args(["--connect", &uri, "--now"]));
            }
        } else {
            // Achar o app padrão chama o xdg-mime (lento): fora da janela.
            let e = e.clone();
            std::thread::spawn(move || open_file(&e));
        }
    }

    fn selected_entry(&mut self) -> Option<Entry> {
        let sel = self.selected.clone()?;
        let dir = sel.parent()?.to_path_buf();
        self.list(&dir).ok()?.iter().find(|e| e.path == sel).cloned()
    }

    fn new_folder(&mut self, ui: &mut Ui) {
        let dir = match (self.view, self.selected_entry()) {
            (View::Columns, Some(e)) if e.kind == Kind::Folder => e.path,
            _ => self.current(),
        };
        self.ask_new_folder(ui, dir);
    }

    /// Largura da barra lateral (Preferências, [files]).
    fn sidebar_w(&self) -> f32 {
        self.cfg.sidebar_width.clamp(SIDEBAR_MIN, SIDEBAR_MAX)
    }

    /// Largura da coluna de `dir` na visão em Colunas (a última escolhida vale para as novas).
    fn col_w(&self, dir: &Path) -> f32 {
        self.col_widths.get(dir).copied().unwrap_or(self.cfg.column_width).clamp(COL_MIN, COL_MAX)
    }

    /// Guarda as larguras (barra lateral, colunas) no config.toml.
    /// The items slide from where they are to their new places in the next frame.
    fn start_morph(&mut self) {
        self.morph_req = true;
    }

    /// Saves the icon size of the zoom (once the mouse and the fingers are up).
    fn save_zoom(&mut self, ui: &Ui) {
        if self.zoom_unsaved && !ui.mouse_down() {
            self.zoom_unsaved = false;
            let mut c = glove_config::Config::load();
            c.files.icon_size = self.cfg.icon_size;
            let _ = c.save();
        }
    }

    fn save_widths(&self) {
        let mut c = glove_config::Config::load();
        c.files.sidebar_width = self.cfg.sidebar_width;
        c.files.list_widths = self.cfg.list_widths.clone();
        c.files.column_width = self.cfg.column_width;
        let _ = c.save();
    }

    fn trash_selected(&mut self) {
        for sel in self.all_selected() {
            match move_to_trash(&sel) {
                Ok(()) => {
                    self.columns.retain(|c| !c.starts_with(&sel));
                    if self.columns.is_empty() {
                        self.columns.push(self.base.clone());
                    }
                    self.message = None;
                }
                Err(e) => {
                    self.message = Some(e);
                    break;
                }
            }
        }
        self.selected = None;
        self.extra.clear();
    }

    // -----------------------------------------------------------------------
    // Barra de ferramentas
    // -----------------------------------------------------------------------

    fn toolbar(&mut self, ui: &mut Ui) {
        let w = ui.c.w;
        // Continua o degradê do título em metal (o Glove desenha o título deste app em metal).
        if ui.theme.modern {
            // Moderno: a barra continua lisa, da cor do título (uma peça só com ele).
            let fill = if ui.theme.dark { rgba(54, 54, 58, 255) } else { rgba(232, 232, 235, 255) };
            ui.c.fill_rect(0.0, 0.0, w, TOOLBAR_H, &solid(fill));
            ui.c.hline(0.0, TOOLBAR_H - 1.0, w, ui.theme.separator);
        } else {
            let metal = Theme::new(Variant::Metal);
            ui.c.brushed_metal(0.0, 0.0, w, TOOLBAR_H, metal.metal_bottom, darken(metal.metal_bottom, 0.03));
            ui.c.metal_sheen(0.0, 0.0, w, TOOLBAR_H, w);
        }
        let cy = (TOOLBAR_H - SEGMENT_H) / 2.0;
        // Voltar / Avançar: segmentado momentâneo, apagado quando não há para onde ir.
        let nav = [!self.back.is_empty(), !self.forward.is_empty()];
        match ui.segmented_in(Rect::new(12.0, cy, 2.0 * SEGMENT_W, SEGMENT_H), &[Glyph::Back, Glyph::Forward], None, &nav) {
            Some(0) => self.go_back(),
            Some(_) => self.go_forward(),
            None => {}
        }
        // Modo de visualização
        let views = [View::Icons, View::List, View::Columns];
        let sel = views.iter().position(|v| *v == self.view);
        let vx = 12.0 + 2.0 * SEGMENT_W + 12.0;
        if let Some(i) = ui.segmented_in(Rect::new(vx, cy, 3.0 * SEGMENT_W, SEGMENT_H), &[Glyph::ViewIcons, Glyph::ViewList, Glyph::ViewColumns], sel, &[]) {
            self.view = views[i];
        }
        // Engrenagem: menu de ações.
        let gx = vx + 3.0 * SEGMENT_W + 12.0;
        if ui.segmented_in(Rect::new(gx, cy, SEGMENT_W + 8.0, SEGMENT_H), &[Glyph::Action], None, &[]).is_some() {
            self.gear_open = !self.gear_open;
        }
        // In the Trash: "Esvaziar" to the left of the search field.
        let trash = trash_dir().join("files");
        let mut right = w - 12.0;
        if self.current() == trash {
            let label = [tr!("Esvaziar")];
            let bw = ui.segmented_text_width(&label);
            let has_items = self.cache.get(&trash).is_some_and(|(_, _, v)| v.as_ref().is_ok_and(|v| !v.is_empty()));
            if right - bw - 100.0 > gx + SEGMENT_W + 20.0 {
                right -= bw;
                if ui.segmented_text_in(Rect::new(right, cy, bw, SEGMENT_H), &label, &[has_items]).is_some() {
                    self.action("empty-trash", ui);
                }
                right -= 10.0;
            }
        }
        // Busca em cápsula, à direita: abre a Busca já procurando nesta pasta.
        let sw = (right - gx - SEGMENT_W - 28.0).min(190.0);
        if sw >= 90.0 && ui.search_field_in(Rect::new(right - sw, (TOOLBAR_H - SEARCH_H) / 2.0, sw, SEARCH_H), &mut self.search, tr!("Buscar")) {
            // Busca: os resultados aparecem como uma pasta (que pode ser salva).
            let q = self.search.trim().to_string();
            if !q.is_empty() {
                let cur = self.current();
                if !apps::is_virtual(&cur) && !smart::is_smart(&cur) {
                    self.search_scope = cur;
                }
                self.cache.remove(&smart::temp_path(&q));
                self.go(smart::temp_path(&q));
            }
        }
    }

    /// Menu da engrenagem, por cima de tudo, logo abaixo do botão.
    fn gear_items(&self) -> Vec<(&'static str, String, bool)> {
        let sel = self.selected.is_some();
        vec![
            ("new-folder", tr!("Nova pasta").into(), true),
            ("open", tr!("Abrir").into(), sel),
            ("rename", tr!("Renomear").into(), sel),
            ("duplicate", tr!("Duplicar").into(), sel && !self.in_trash()),
            ("alias", tr!("Criar Atalho").into(), sel && !self.in_trash()),
            ("compress", self.compress_label(), sel && !self.in_trash()),
            if self.in_trash() { ("put-back", tr!("Devolver").into(), sel) } else { ("trash", tr!("Mover para a Lixeira").into(), sel) },
            ("", String::new(), false),
            ("hidden", if self.hidden { tr!("Esconder arquivos ocultos").into() } else { tr!("Mostrar arquivos ocultos").into() }, true),
        ]
    }

    fn gear_menu(&mut self, ui: &mut Ui) {
        if !self.gear_open {
            return;
        }
        let items = self.gear_items();
        if let Some(id) = ui.unreserved(|ui| Self::popup_menu(ui, GEAR_MENU_X, TOOLBAR_H - 4.0, &items)) {
            self.gear_open = false;
            self.action(&id, ui);
        } else if ui.keys().iter().any(|k| k.key == Key::Escape) {
            self.gear_open = false;
        }
    }

    /// Menu suspenso desenhado no app (engrenagem e menu de contexto). Itens:
    /// (ação, rótulo, ativo); ação vazia = divisória. Devolve a ação escolhida.
    /// Onde o menu suspenso fica (cabe na janela).
    fn menu_rect<S: AsRef<str>>(ui: &Ui, x: f32, y0: f32, items: &[(S, String, bool)]) -> Rect {
        let mw = 220.0;
        let mh = items.iter().map(|i| if i.0.as_ref().is_empty() { 9.0 } else { 20.0 }).sum::<f32>() + 8.0;
        let x = x.min(ui.c.w - mw - 4.0).max(0.0);
        // Sem espaço embaixo: sobe só o que falta (o submenu fica ao lado da opção).
        let y0 = y0.min(ui.c.h - mh - 4.0).max(0.0);
        Rect::new(x, y0, mw, mh)
    }

    /// Onde abre o submenu: à direita do menu; sem espaço na janela, à esquerda dele
    /// (como no sistema), em vez de por cima do próprio menu.
    fn sub_x(ui: &Ui, mr: Rect) -> f32 {
        sub_x_in(ui.c.w, mr)
    }

    /// Linha do menu sob `py`: (id, topo da linha).
    fn menu_row_at<S: AsRef<str>>(mr: Rect, items: &[(S, String, bool)], py: f32) -> Option<(String, f32)> {
        let mut y = mr.y + 4.0;
        for (id, _, on) in items {
            let id = id.as_ref();
            let h = if id.is_empty() { 9.0 } else { 20.0 };
            if py >= y && py < y + h {
                return (!id.is_empty() && *on).then(|| (id.to_string(), y));
            }
            y += h;
        }
        None
    }

    fn popup_menu<S: AsRef<str>>(ui: &mut Ui, x: f32, y0: f32, items: &[(S, String, bool)]) -> Option<String> {
        let row = 20.0;
        let mr = Self::menu_rect(ui, x, y0, items);
        let (x, y0, mw, mh) = (mr.x, mr.y, mr.w, mr.h);
        ui.c.fill_rect(x + 3.0, y0 + 4.0, mw, mh, &solid(rgba(0, 0, 0, 50)));
        ui.c.fill_rect(x, y0, mw, mh, &solid(rgba(246, 247, 249, 252)));
        ui.c.stroke(rrect(x + 0.5, y0 + 0.5, mw - 1.0, mh - 1.0, 0.0), &solid(rgba(0, 0, 0, 80)), 1.0);
        let mut y = y0 + 4.0;
        let mut chosen = None;
        for (id, label, on) in items {
            let id = id.as_ref();
            if id.is_empty() {
                ui.c.hline(x + 1.0, y + 4.0, mw - 2.0, rgba(214, 214, 218, 255));
                y += 9.0;
                continue;
            }
            let r = Rect::new(x, y, mw, row);
            let h = ui.hit(r);
            if h.hover && *on {
                ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(ui.theme.menu_hot));
            }
            let col = if !on { rgba(160, 160, 160, 255) } else if h.hover { Color::WHITE } else { rgba(20, 20, 20, 255) };
            // Rótulos: ✓ no atual e a bolinha da cor antes do nome.
            let mut tx = x + 16.0;
            let mut label = label.as_str();
            if let Some(rest) = label.strip_prefix("✓ ") {
                ui.fonts.draw(ui.c, "✓", x + 4.0, y + 14.5, 12.0, false, col);
                label = rest;
            }
            if let Some(lc) = id.strip_prefix("label:").and_then(|n| n.parse::<u8>().ok()).and_then(label_color) {
                ui.c.fill(circle(tx + 5.0, y + 10.0, 5.5), &solid(lc));
                ui.c.stroke(circle(tx + 5.0, y + 10.0, 5.5), &solid(rgba(0, 0, 0, 70)), 1.0);
                tx += 16.0;
            }
            // Nomes compridos não passam da borda do menu.
            let label = ui.fonts.ellipsize(label, 13.0, false, mw - 28.0);
            ui.fonts.draw(ui.c, &label, tx, y + 14.5, 13.0, false, col);
            // Submenu: o triângulo à direita (abre ao passar o mouse).
            if id.starts_with("sub:") {
                let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
                let (tx, ty) = (x + mw - 14.0, y + 10.0);
                pb.move_to(tx - 3.0, ty - 4.5);
                pb.line_to(tx + 3.0, ty);
                pb.line_to(tx - 3.0, ty + 4.5);
                pb.close();
                ui.c.fill(pb.finish(), &solid(col));
            }
            if h.clicked && *on && !id.starts_with("sub:") {
                chosen = Some(id.to_string());
            }
            y += row;
        }
        chosen
    }

    fn ctx_items(&self, item: &Option<PathBuf>) -> Vec<(&'static str, String, bool)> {
        match item {
            Some(_) => {
                // Vários escolhidos: o menu vale para todos (o que só faz sentido
                // para um fica apagado).
                let n = self.all_selected().len();
                let one = n <= 1;
                let many = |t: &str| if one { t.to_string() } else { tr!("{} {} itens", t, n) };
                let file = one && self.selected.as_ref().is_some_and(|p| !apps::is_virtual(p) && p.is_file());
                vec![
                    ("open", many(tr!("Abrir")), true),
                    ("open-tab", tr!("Abrir em Nova Aba").into(), one && self.selected.as_ref().is_some_and(|p| p.is_dir())),
                    ("sub:abrircom", tr!("Abrir com").into(), file && !self.in_trash()),
                    ("", String::new(), false),
                    ("info", tr!("Obter Informações").into(), one),
                    ("rename", tr!("Renomear").into(), one),
                    ("duplicate", tr!("Duplicar").into(), one && !self.in_trash()),
                    ("alias", tr!("Criar Atalho").into(), one && !self.in_trash()),
                    ("compress", self.compress_label(), !self.in_trash()),
                    ("sub:enviar", tr!("Enviar para").into(), !self.in_trash() && !nearby::near().is_empty()),
                    ("", String::new(), false),
                    ("copy", many(tr!("Copiar")), true),
                    ("cut", many(tr!("Recortar")), true),
                    ("", String::new(), false),
                    if self.in_trash() { ("put-back", many("Devolver"), true) } else { ("trash", if one { "Mover para a Lixeira".into() } else { tr!("Mover {} itens para a Lixeira", n) }, true) },
                    ("", String::new(), false),
                    ("sub:rotulo", tr!("Rótulo").into(), !self.in_trash()),
                ]
            }
            None => vec![
                ("new-folder", tr!("Nova pasta").into(), true),
                ("paste", tr!("Colar").into(), true),
                ("", String::new(), false),
                ("hidden", if self.hidden { tr!("Esconder arquivos ocultos").into() } else { tr!("Mostrar arquivos ocultos").into() }, true),
                ("view-options", tr!("Mostrar Opções de Visualização").into(), true),
            ],
        }
    }

    /// Itens dos submenus do menu de contexto ("Abrir com" e "Rótulo").
    fn sub_items(&mut self, key: &str) -> Vec<(String, String, bool)> {
        match key {
            "sub:abrircom" => {
                let Some(p) = self.selected.clone() else { return Vec::new() };
                let mime = glove_config::arquivos::mime_of(&p);
                let apps = glove_config::arquivos::apps_for_mime(&mime);
                let def = glove_config::arquivos::default_app(&mime);
                let mut v: Vec<(String, String, bool)> = Vec::new();
                if let Some((id, name)) = def.as_ref().and_then(|d| apps.iter().find(|a| &a.0 == d)) {
                    v.push((format!("openwith:{id}"), format!("{name} (padrão)"), true));
                    v.push((String::new(), String::new(), false));
                }
                v.extend(apps.iter().filter(|a| Some(&a.0) != def.as_ref()).map(|(id, name)| (format!("openwith:{id}"), name.clone(), true)));
                if v.is_empty() {
                    v.push(("nada".into(), tr!("Nenhum app encontrado").into(), false));
                }
                v
            }
            "sub:enviar" => nearby::near().into_iter().map(|(id, name)| (format!("send:{id}"), name, true)).collect(),
            "sub:rotulo" => {
                let all = self.all_selected();
                let labels: Vec<u8> = all.iter().map(|p| glove_config::arquivos::label_of(p)).collect();
                let cur = labels.first().copied().filter(|l| labels.iter().all(|x| x == l));
                let mark = |n: u8, t: String| if cur == Some(n) { format!("✓ {t}") } else { t };
                let mut v = vec![(String::from("label:0"), mark(0, tr!("Nenhum").into()), true), (String::new(), String::new(), false)];
                for n in 1..=7u8 {
                    v.push((format!("label:{n}"), mark(n, self.cfg.label_name(n)), true));
                }
                v
            }
            _ => Vec::new(),
        }
    }

    /// O menu de contexto como menu do Glove (com os submenus), para abrir solto.
    fn ctx_menu_tree(&mut self, item: &Option<PathBuf>) -> Vec<MenuItem> {
        let items = self.ctx_items(item);
        let mut out = Vec::new();
        for (id, label, on) in items {
            if id.is_empty() {
                out.push(MenuItem::Separator);
            } else if id.starts_with("sub:") {
                let sub = self
                    .sub_items(id)
                    .into_iter()
                    .map(|(sid, sl, son)| {
                        if sid.is_empty() {
                            return MenuItem::Separator;
                        }
                        let (checked, sl) = match sl.strip_prefix("✓ ") {
                            Some(rest) => (true, rest.to_string()),
                            None => (false, sl),
                        };
                        let it = MenuItem::new(&sid, &sl, "").enabled(son).checked(checked);
                        // Rótulos: a bolinha da cor antes do nome.
                        match sid.strip_prefix("label:").and_then(|n| n.parse::<usize>().ok()).filter(|n| *n >= 1) {
                            Some(n) => it.swatch(glove_config::arquivos::LABEL_COLORS[(n - 1).min(6)]),
                            None => it,
                        }
                    })
                    .collect();
                out.push(MenuItem::submenu(&label, sub).enabled(on));
            } else {
                out.push(MenuItem::new(id, &label, "").enabled(on));
            }
        }
        out
    }

    fn context_menu(&mut self, ui: &mut Ui) {
        let Some(((x, y), item)) = self.ctx.clone() else { return };
        // No Glove o menu é solto (por cima de tudo, fora da janela): o Glove o desenha e
        // devolve a escolha como ação de menu.
        if glove_ui::ui::native_menus() {
            let tree = self.ctx_menu_tree(&item);
            if ui.context_menu((x, y), &tree) {
                self.ctx = None;
                self.ctx_sub = None;
                return;
            }
        }
        let items = self.ctx_items(&item);
        let mr = Self::menu_rect(ui, x, y, &items);
        // Passar o mouse num item com submenu abre o submenu; noutro item, fecha.
        let p = ui.pointer();
        if mr.contains(p) {
            self.ctx_sub = Self::menu_row_at(mr, &items, p.1).filter(|(id, _)| id.starts_with("sub:"));
        }
        let mut chosen = ui.unreserved(|ui| Self::popup_menu(ui, x, y, &items));
        if let Some((key, top)) = self.ctx_sub.clone() {
            let sub = self.sub_items(&key);
            let sx = Self::sub_x(ui, mr);
            if let Some(a) = ui.unreserved(|ui| Self::popup_menu(ui, sx, top - 4.0, &sub)) {
                chosen = Some(a);
            }
        }
        if let Some(a) = chosen {
            self.ctx = None;
            self.ctx_sub = None;
            self.action(&a, ui);
        } else if ui.keys().iter().any(|k| k.key == Key::Escape) {
            self.ctx = None;
            self.ctx_sub = None;
        }
    }

    /// Menus suspensos abertos: o clique sobre eles não atravessa para a janela, e
    /// um clique fora só fecha o menu (como no sistema).
    fn guard_menus(&mut self, ui: &mut Ui) {
        let full = Rect::new(0.0, 0.0, ui.c.w, ui.c.h);
        // Só no clique (ler a posição à toa faz todo movimento redesenhar).
        let p = if ui.mouse_pressed() { ui.pointer() } else { (-1e9, -1e9) };
        if self.gear_open {
            let r = Self::menu_rect(ui, GEAR_MENU_X, TOOLBAR_H - 4.0, &self.gear_items());
            ui.reserve(r);
            // Na barra de ferramentas o clique vale (a própria engrenagem fecha o menu).
            if ui.mouse_pressed() && !r.contains(p) && p.1 > TOOLBAR_H {
                self.gear_open = false;
                ui.reserve(full);
            }
        }
        if let Some(((x, y), item)) = self.ctx.clone() {
            let items = self.ctx_items(&item);
            let r = Self::menu_rect(ui, x, y, &items);
            ui.reserve(r);
            let sub = self.ctx_sub.clone().map(|(k, top)| {
                let sub = self.sub_items(&k);
                Self::menu_rect(ui, Self::sub_x(ui, r), top - 4.0, &sub)
            });
            if let Some(sr) = sub {
                ui.reserve(sr);
            }
            if ui.mouse_pressed() && !r.contains(p) && !sub.is_some_and(|sr| sr.contains(p)) {
                self.ctx = None;
                self.ctx_sub = None;
                ui.reserve(full);
            }
        }
    }

    /// Campo de renomear sobre o nome do item, se ele estiver nesta área.
    fn rename_field(&mut self, ui: &mut Ui, path: &Path, r: Rect) {
        let Some((target, mut text, first)) = self.rename.clone() else { return };
        if target != path {
            return;
        }
        self.rename_shown = true;
        // The Return that started the rename must not reach the new field (it would take
        // it as "done" and close it at once): the field comes in the next pass.
        if first && ui.keys().iter().any(|k| k.key == Key::Enter) {
            ui.redraw = true;
            return;
        }
        // As in the Finder: the name comes selected without the extension (a real
        // selection: typing replaces it, Copy copies it, the arrows move the cursor).
        let sel = 0..name_without_extension(&text, path.is_dir());
        let (_, enter) = ui.text_field_in_selected(r, &mut text, first, sel);
        let esc = ui.keys().iter().any(|k| k.key == Key::Escape);
        if esc {
            self.rename = None;
        } else if enter || (!first && !ui.has_focus()) {
            self.rename = None;
            self.finish_rename(&target, text.trim());
        } else {
            self.rename = Some((target, text, false));
        }
    }

    fn finish_rename(&mut self, path: &Path, name: &str) {
        let old = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name.is_empty() || name == old {
            return;
        }
        // The extension changed: asked first (the file may open in another program).
        if !path.is_dir() {
            let ext = |n: &str| n[name_without_extension(n, false)..].to_string();
            let (a, b) = (ext(&old), ext(name));
            if !a.is_empty() && a != b {
                self.ext_ask = Some((path.to_path_buf(), name.to_string(), a, b));
                return;
            }
        }
        self.do_rename(path, name);
    }

    /// The sheet that asks about a changed extension.
    fn ext_sheet(&mut self, ui: &mut Ui) {
        let Some((path, name, old, new)) = self.ext_ask.clone() else { return };
        let novo = if new.is_empty() { tr!("nenhuma").to_string() } else { new.clone() };
        let title = tr!("Tem certeza de que deseja mudar a extensão de “{}” para “{}”?", old, novo);
        let text = tr!("Se fizer essa mudança, o documento pode abrir com outro programa.");
        let keep = tr!("Manter {}", old);
        let use_new = if new.is_empty() { tr!("Remover").to_string() } else { tr!("Usar {}", new) };
        match ui.alert(glove_ui::AlertKind::Caution, &title, text, &[&keep, &use_new]) {
            Some(0) => {
                self.ext_ask = None;
                let stem = &name[..name_without_extension(&name, false)];
                self.finish_rename(&path, &format!("{stem}{old}"));
            }
            Some(_) => {
                self.ext_ask = None;
                self.do_rename(&path, &name);
            }
            None => {}
        }
    }

    fn do_rename(&mut self, path: &Path, name: &str) {
        if name.contains('/') || name == "." || name == ".." {
            self.message = Some(tr!("O nome não pode ter “/”.").into());
            return;
        }
        let dest = path.with_file_name(name);
        if dest.exists() {
            self.message = Some(tr!("Já existe um item chamado “{}” nesta pasta.", name));
            return;
        }
        match std::fs::rename(path, &dest) {
            Ok(()) => {
                if self.selected.as_deref() == Some(path) {
                    self.selected = Some(dest.clone());
                }
                for c in &mut self.columns {
                    if c.starts_with(path) {
                        *c = dest.join(c.strip_prefix(path).unwrap());
                    }
                }
                self.cache.clear();
            }
            Err(e) => self.message = Some(tr!("Não foi possível renomear: {}", e)),
        }
    }

    /// Lugares da barra lateral: (nome, ícone, pasta); None = divisória.
    /// Lugares da barra lateral, sem os que as Preferências do Arquivos escondem.
    /// A disk nobody mounted is there by its device (/dev/…): a click mounts it.
    fn places(hidden: &[String], mounts: &[glove_config::discos::Mount], unmounted: &[glove_config::discos::Unmounted]) -> Vec<Option<(String, Icon, PathBuf)>> {
        let user = std::env::var("USER").unwrap_or_else(|_| "Início".into());
        let shown = |id: &str| !hidden.iter().any(|h| h == id);
        let mut v = vec![];
        if shown("disk") {
            v.push(Some((tr!("Disco").to_string(), Icon::Disk, PathBuf::from("/"))));
        }
        // Pendrives, discos externos e servidores conectados (com o ⏏), como no Tiger.
        for m in mounts {
            let icon = icons::mount_icon(&m.dev, &m.path);
            v.push(Some((m.name.clone(), icon, m.path.clone())));
        }
        for u in unmounted {
            v.push(Some((u.name.clone(), Icon::Disk, PathBuf::from(&u.dev))));
        }
        if shown("network") {
            v.push(Some((tr!("Rede").to_string(), Icon::Pref(icons::PrefKind::Network), PathBuf::from(rede::ROOT))));
        }
        if !v.is_empty() {
            v.push(None);
        }
        // Cada lugar com um desenho próprio (como na lateral do Tiger), não a pasta.
        let icon_of = |key: &str| match key {
            "DESKTOP" => Icon::Display,
            "DOCUMENTS" => Icon::Document,
            "PICTURES" => Icon::Picture,
            "MUSIC" => Icon::Music,
            "VIDEOS" => Icon::Video,
            _ => Icon::Folder,
        };
        let mut add = |name: &str, icon: Icon, p: PathBuf| {
            let id = match name {
                "Mesa" => "desktop",
                "Aplicativos" => "applications",
                "Documentos" => "documents",
                "Downloads" => "downloads",
                "Imagens" => "pictures",
                "Música" => "music",
                "Vídeos" => "videos",
                _ => "home",
            };
            if shown(id) && (p.is_dir() || apps::is_virtual(&p) || smart::is_smart(&p) || rede::is_rede(&p)) {
                v.push(Some((glove_config::tr_dyn(name), icon, p)));
            }
        };
        // Pastas do usuário como o sistema as define (nomes e caminhos variam por idioma).
        let add_user = |name: &str, key: &str, add: &mut dyn FnMut(&str, Icon, PathBuf)| {
            if let Some(p) = user_dir(key) {
                add(name, icon_of(key), p);
            }
        };
        add_user("Mesa", "DESKTOP", &mut add);
        add(&user, Icon::House, home());
        add("Aplicativos", Icon::AppsPlace, apps::apps_dir());
        add_user("Documentos", "DOCUMENTS", &mut add);
        add_user("Downloads", "DOWNLOAD", &mut add);
        add_user("Imagens", "PICTURES", &mut add);
        add_user("Música", "MUSIC", &mut add);
        add_user("Vídeos", "VIDEOS", &mut add);
        // Pastas inteligentes salvas.
        let saved = if shown("smart-folders") { smart::saved() } else { Vec::new() };
        if !saved.is_empty() {
            v.push(None);
            for n in saved {
                v.push(Some((n.clone(), Icon::SpecialFolder(icons::FolderKind::Smart), smart::saved_path(&n))));
            }
        }
        v
    }

    /// A faixa entre a barra lateral e o conteúdo: arrastada, muda a largura da lateral
    /// (120 a 400 pontos), guardada ao soltar.
    fn sidebar_divider(&mut self, ui: &mut Ui, grab: Rect) {
        let r = ui.hit(grab);
        if r.hover || r.down {
            ui.set_cursor(glove_ui::Cursor::ColResize);
        }
        if r.pressed {
            self.side_drag = Some((self.sidebar_w(), ui.pointer().0));
        }
        if r.down {
            if let Some((w0, x0)) = self.side_drag {
                let nw = (w0 + ui.pointer().0 - x0).clamp(SIDEBAR_MIN, SIDEBAR_MAX).round();
                if nw != self.cfg.sidebar_width {
                    self.cfg.sidebar_width = nw;
                    ui.redraw = true;
                }
            }
        } else if self.side_drag.take().is_some() {
            self.save_widths();
        }
    }

    fn sidebar(&mut self, ui: &mut Ui, r: Rect) {
        // Moderno: fundo cinza-claro, ícones de contorno na cor de destaque e a
        // escolhida numa pílula cinza (o texto não fica branco).
        let modern = ui.theme.modern;
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(if modern { rgba(240, 240, 242, 255) } else { Color::WHITE }));
        let mut y = r.y + 4.0;
        let mounts = self.removable();
        // Pendrive ou servidor à vista: confere de novo daqui a pouco (pode ter sido ejetado).
        if !mounts.is_empty() {
            ui.wake_after(std::time::Duration::from_secs(2));
        }
        self.mount_done();
        if self.mounting.is_some() {
            ui.wake_after(std::time::Duration::from_millis(200));
        }
        let unmounted = self.unmounted.clone();
        let mut eject: Option<PathBuf> = None;
        let mut mount: Option<String> = None;
        for place in Self::places(&self.cfg.sidebar_hidden, &mounts, &unmounted) {
            if y + SIDE_ROW > r.y + r.h {
                break;
            }
            let Some((name, icon, path)) = place else {
                ui.c.hline(r.x + 8.0, y + 4.0, r.w - 16.0, rgba(186, 188, 194, 255));
                y += 10.0;
                continue;
            };
            let row = Rect::new(r.x, y, r.w, SIDE_ROW);
            let here = self.base == path;
            let h = ui.hit(row);
            if h.hover && self.dnd_hover && !unmounted.iter().any(|u| Path::new(&u.dev) == path) {
                self.drop_target = Some(path.clone());
            }
            if self.drop_mark().as_ref() == Some(&path) {
                ui.c.stroke(rrect(row.x + 2.0, row.y + 1.0, row.w - 4.0, row.h - 2.0, 4.0), &solid(ui.theme.accent), 2.0);
            }
            if here && modern {
                ui.c.fill(rrect(row.x + 6.0, row.y + 1.0, row.w - 12.0, row.h - 2.0, 6.0), &solid(rgba(214, 214, 218, 255)));
            } else if here {
                // Destaque do Tiger: degradê azul com uma linha mais clara em cima.
                ui.c.fill_rect(row.x, row.y, row.w, row.h, &vgrad(row.y, row.y + row.h, &[(0.0, lighten(ui.theme.accent, 0.3)), (1.0, darken(ui.theme.accent, 0.08))]));
                ui.c.hline(row.x, row.y, row.w, lighten(ui.theme.accent, 0.15));
            }
            let icon = if icon == Icon::Folder { special_folder(&path).map(Icon::SpecialFolder).unwrap_or(icon) } else { icon };
            let here = here && !modern;
            icons::draw_sidebar(ui.c, ui.fonts, icon, r.x + 8.0, y + 3.0, 24.0, ui.theme.accent);
            // A disk nobody mounted: grey, with "…" while it is being mounted.
            let dev = unmounted.iter().find(|u| Path::new(&u.dev) == path).map(|u| u.dev.clone());
            let col = if here { Color::WHITE } else if dev.is_some() { rgba(110, 110, 118, 255) } else { rgba(20, 20, 24, 255) };
            if let Some(d) = &dev
                && self.mounting.as_ref().is_some_and(|m| m.0 == *d)
            {
                ui.fonts.draw(ui.c, "…", r.x + r.w - 20.0, y + 19.5, 12.0, false, col);
            }
            let removable = mounts.iter().any(|m| m.path == path);
            let name = ui.fonts.ellipsize(&name, 12.0, true, r.w - if removable { 62.0 } else { 42.0 });
            ui.fonts.draw(ui.c, &name, r.x + 36.0, y + 19.5, 12.0, here, col);
            if removable {
                // Botão ⏏ à direita da linha.
                let er = Rect::new(r.x + r.w - 24.0, y + 6.0, 18.0, 18.0);
                let eh = ui.hit(er);
                let ec = if here { Color::WHITE } else if eh.hover { rgba(40, 40, 46, 255) } else { rgba(110, 110, 118, 255) };
                draw_eject(ui.c, er.x + 9.0, er.y + 9.0, 6.0, ec);
                if eh.clicked {
                    eject = Some(path.clone());
                    y += SIDE_ROW;
                    continue;
                }
            }
            if h.clicked {
                match dev {
                    Some(d) => mount = Some(d),
                    None => self.go(path),
                }
            }
            y += SIDE_ROW;
        }
        if let Some(m) = eject {
            self.eject(m);
        }
        if let Some(d) = mount {
            self.mount(d);
        }
    }

    fn status(&mut self, ui: &mut Ui, y: f32) {
        let w = ui.c.w;
        if ui.theme.modern {
            ui.c.fill_rect(0.0, y, w, BOTTOM_H, &solid(ui.theme.body_a));
            ui.c.hline(0.0, y, w, ui.theme.separator);
        } else {
            let metal = Theme::new(Variant::Metal);
            ui.c.brushed_metal(0.0, y, w, BOTTOM_H, darken(metal.metal_bottom, 0.04), darken(metal.metal_bottom, 0.07));
            ui.c.metal_sheen(0.0, y, w, BOTTOM_H, w);
        }
        let cur = self.current();
        let n = self.list(&cur).map(|v| v.len()).unwrap_or(0);
        let chosen = self.all_selected().iter().filter(|s| s.parent() == Some(cur.as_path())).count();
        let mut text = if chosen > 1 {
            tr!("{} de {} selecionados", chosen, n)
        } else if chosen == 1 {
            tr!("1 de {} selecionado", n)
        } else {
            format!("{n} {}", if n == 1 { "item" } else { "itens" })
        };
        // Pasta em que não se pode escrever (como o cadeado do Mac).
        if !apps::is_virtual(&cur) && !smart::is_smart(&cur) && !writable(&cur) {
            text.push_str(tr!(" · somente leitura"));
        }
        // Servidores (gvfs) não dizem o espaço livre de verdade (mostrariam "0 bytes").
        if let Some(free) = free_space(&cur).filter(|_| !cur.starts_with(glove_config::discos::gvfs_dir())) {
            text.push_str(&tr!(", {} disponíveis", human_size(free)));
        }
        if let Some(m) = &self.message {
            text = m.clone();
        }
        let tw = ui.text_width(&text, 11.0, false);
        ui.fonts.draw(ui.c, &text, (w - tw) / 2.0, y + 15.0, 11.0, false, rgba(40, 40, 40, 255));
        // The zoom of the icons, at the right (as in the Finder), with a small and a large
        // square on its ends.
        if self.view == View::Icons && w > 360.0 {
            let (sw, sx) = (96.0, w - 96.0 - 30.0);
            // Light on the dark themes, gray on the light ones (the color as it is: no
            // second remapping, which made it black on dark).
            let ink = if ui.theme.dark { rgba(222, 222, 228, 255) } else { rgba(90, 90, 96, 255) };
            let remap = std::mem::replace(&mut ui.c.dark_remap, false);
            ui.c.stroke(rrect(sx - 10.0, y + BOTTOM_H / 2.0 - 3.0, 6.0, 6.0, 1.0), &solid(ink), 1.0);
            ui.c.stroke(rrect(sx + sw + 3.0, y + BOTTOM_H / 2.0 - 5.0, 10.0, 10.0, 1.5), &solid(ink), 1.0);
            ui.c.dark_remap = remap;
            let mut v = self.cfg.icon_size as f32;
            let mut changed = false;
            // An id of its own: the items above it change in number with the zoom, and the
            // slider would lose the drag.
            ui.push_id("icon-zoom", |ui| {
                ui.area(Rect::new(sx, y + (BOTTOM_H - 20.0) / 2.0, sw, 20.0), |ui| {
                    changed = ui.slider(&mut v, ICON_MIN as f32, ICON_MAX as f32, sw);
                });
            });
            if changed {
                let ns = ((v / 4.0).round() * 4.0).clamp(ICON_MIN as f32, ICON_MAX as f32) as u32;
                if ns != self.cfg.icon_size {
                    self.cfg.icon_size = ns;
                    self.zoom_unsaved = true;
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Colunas
    // -----------------------------------------------------------------------

    fn columns_view(&mut self, ui: &mut Ui, area: Rect) {
        ui.c.fill_rect(area.x, area.y, area.w, area.h, &solid(Color::WHITE));
        // As colunas lado a lado, cada uma com a sua largura; a visão rola (suave) para
        // mostrar as últimas que cabem (+ a de detalhes, se houver arquivo).
        let sel = self.selected_entry();
        let preview = sel.as_ref().is_some_and(|e| e.kind != Kind::Folder);
        let cols = self.columns.clone();
        self.spots.clear();
        let widths: Vec<f32> = cols.iter().map(|d| self.col_w(d)).collect();
        let total: f32 = widths.iter().sum::<f32>() + if preview { COL_MIN.max(self.cfg.column_width) } else { 0.0 };
        let target = (total - area.w).max(0.0);
        // Alvo novo: a rolagem corre até ele (sem animações, vai direto).
        let (from, to, mut t) = self.col_scroll;
        let shown_now = from + (to - from) * glove_ui::transition::ease_out(t.progress());
        if (target - to).abs() > 0.5 {
            t.begin(std::time::Duration::from_millis(COL_SCROLL_MS), 0.0);
            self.col_scroll = (shown_now, target, t);
        }
        let (from, to, mut t) = self.col_scroll;
        let k = t.tick(ui);
        self.col_scroll.2 = t;
        let off = (from + (to - from) * k).round();
        let old_clip = ui.c.clip();
        let sc = ui.c.scale;
        ui.c.set_clip(Some([(area.x * sc).floor() as i32, (area.y * sc).floor() as i32, ((area.x + area.w) * sc).ceil() as i32, ((area.y + area.h) * sc).ceil() as i32]));
        let mut x = area.x - off;
        let mut borders = Vec::new();
        for (ci, dir) in cols.iter().enumerate() {
            let cw = widths[ci];
            if x + cw > area.x && x < area.x + area.w {
                let r = Rect::new(x, area.y, cw, area.h);
                self.column(ui, ci, dir, r);
                ui.c.vline(x + cw - 1.0, area.y, area.h, rgba(190, 190, 196, 255));
                borders.push((dir.clone(), x + cw, cw));
            }
            x += cw;
        }
        if preview {
            if let Some(e) = sel {
                self.preview(ui, &e, Rect::new(x, area.y, (area.x + area.w - x).max(COL_MIN), area.h));
            }
        }
        ui.c.set_clip(old_clip);
        // A borda direita de cada coluna: arrastada, muda a largura dela (e a das novas).
        for (dir, bx, cw) in borders {
            if bx < area.x + 2.0 || bx > area.x + area.w {
                continue;
            }
            let r = ui.hit(Rect::new(bx - 4.0, area.y, 7.0, area.h));
            if r.hover || r.down {
                ui.set_cursor(glove_ui::Cursor::ColResize);
            }
            if r.pressed {
                self.col_drag = Some((dir.clone(), cw, ui.pointer().0));
            }
            if r.down {
                if let Some((d, w0, x0)) = self.col_drag.clone().filter(|d| d.0 == dir) {
                    let nw = (w0 + ui.pointer().0 - x0).clamp(COL_MIN, COL_MAX).round();
                    if nw != self.col_w(&d) {
                        self.col_widths.insert(d, nw);
                        self.cfg.column_width = nw;
                        ui.redraw = true;
                    }
                }
            } else if self.col_drag.as_ref().is_some_and(|d| d.0 == dir) {
                self.col_drag = None;
                self.save_widths();
            }
        }
    }

    fn column(&mut self, ui: &mut Ui, ci: usize, dir: &Path, r: Rect) {
        let entries = match self.list(dir) {
            Ok(v) => v,
            Err(e) => {
                ui.fonts.draw(ui.c, &e, r.x + 8.0, r.y + 20.0, 11.0, false, rgba(150, 40, 40, 255));
                return;
            }
        };
        let content = entries.len() as f32 * ROW_H;
        let mut off = *self.scroll.get(dir).unwrap_or(&0.0);
        let r = ui.scroll_area(r, &mut off, content, ROW_H);
        self.scroll.insert(dir.to_path_buf(), off);

        // Qual item desta coluna está "no caminho" (selecionado ou aberto à direita)?
        let chosen = self.columns.get(ci + 1).cloned().or_else(|| self.selected.clone().filter(|s| s.parent() == Some(dir)));
        let last = ci + 1 == self.columns.len() || (ci + 2 == self.columns.len() && chosen.as_ref() == self.columns.last());
        let first = (off / ROW_H).floor() as usize;
        let count = (r.h / ROW_H).ceil() as usize + 1;
        let mut action: Option<(Entry, bool)> = None;
        // A coluna da pasta à vista anota onde desenhou cada item (transição entre visões).
        let record = *dir == self.current();
        for (i, e) in entries.iter().enumerate().skip(first).take(count) {
            let y = r.y + i as f32 * ROW_H - off;
            let top = y.max(r.y);
            let bot = (y + ROW_H).min(r.y + r.h);
            if bot <= top {
                continue;
            }
            let resp = ui.hit(Rect::new(r.x, top, r.w - 1.0, bot - top));
            if record {
                let shown = glove_config::arquivos::shown_name(&e.name, e.kind == Kind::Folder, self.cfg.show_extensions);
                let name = ui.fonts.ellipsize(&shown, 12.0, false, r.w - 44.0);
                self.spots.push(morph::Spot { entry: e.clone(), x: r.x + 6.0, y: y + 1.5, s: 16.0, lx: r.x + 26.0, ly: y + 14.0, px: 12.0, name });
            }
            // O nome inteiro, quando não coube na coluna.
            let shown = glove_config::arquivos::shown_name(&e.name, e.kind == Kind::Folder, self.cfg.show_extensions);
            ui.tooltip_if_cut(Rect::new(r.x, top, r.w - 1.0, bot - top), &shown, 12.0, false, r.w - 44.0);
            if resp.pressed {
                // Apertar num dos vários escolhidos não desfaz a seleção (pode ser
                // o começo de arrastar todos); sem arrastar, vira seleção única ao soltar.
                let m = ui.mods();
                if !resp.double && !(m.ctrl || m.shift) && !self.extra.is_empty() && self.is_chosen(&e.path) {
                    self.defer_select = Some((ci, e.clone()));
                } else {
                    action = Some((e.clone(), resp.double));
                }
                self.drag = Some((e.path.clone(), ui.pointer(), false));
            }
            if resp.hover && e.kind == Kind::Folder && self.dnd_hover {
                self.drop_target = Some(e.path.clone());
            }
            if ui.right_clicked(Rect::new(r.x, top, r.w - 1.0, bot - top)) {
                // Botão direito num dos escolhidos: o menu vale para todos eles.
                if !self.is_chosen(&e.path) {
                    action = Some((e.clone(), false));
                }
                self.ctx = Some((ui.pointer(), Some(e.path.clone())));
            }
        }
        let accent = ui.theme.accent;
        let extra = self.extra.clone();
        let target = self.drop_mark();
        let show_ext = self.cfg.show_extensions;
        let hide = record && self.morphing;
        ui.clipped(ci as u64 * 7919 + 1, Rect::new(r.x, r.y, r.w - 1.0, r.h), |c, fonts| {
            c.clear(Color::WHITE);
            for (i, e) in entries.iter().enumerate().skip(first).take(count) {
                let y = i as f32 * ROW_H - off;
                let on = chosen.as_ref() == Some(&e.path) || extra.contains(&e.path);
                // Rótulo: a linha na cor dele (por baixo da seleção).
                if let (Some(lc), false) = (label_color(e.label), on) {
                    c.fill_rect(0.0, y, r.w, ROW_H, &vgrad(y, y + ROW_H, &[(0.0, lighten(lc, 0.45)), (1.0, lighten(lc, 0.2))]));
                }
                if on {
                    let col = if last { accent } else { rgba(200, 204, 212, 255) };
                    c.fill_rect(0.0, y, r.w, ROW_H, &vgrad(y, y + ROW_H, &[(0.0, lighten(col, 0.15)), (1.0, col)]));
                }
                // Pasta que vai receber o que está sendo arrastado.
                if target.as_ref() == Some(&e.path) {
                    c.stroke(rrect(1.5, y + 0.5, r.w - 4.0, ROW_H - 1.0, 4.0), &solid(accent), 2.0);
                }
                if !hide {
                    e.draw_icon(c, fonts, 6.0, y + 1.5, 16.0);
                    let ink = if on && last { Color::WHITE } else { rgba(20, 20, 20, 255) };
                    let name = fonts.ellipsize(&glove_config::arquivos::shown_name(&e.name, e.kind == Kind::Folder, show_ext), 12.0, false, r.w - 44.0);
                    fonts.draw(c, &name, 26.0, y + 14.0, 12.0, false, ink);
                }
                if e.kind == Kind::Folder {
                    let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
                    let (ax, ay) = (r.w - 14.0, y + ROW_H / 2.0);
                    pb.move_to(ax, ay - 4.0);
                    pb.line_to(ax + 5.0, ay);
                    pb.line_to(ax, ay + 4.0);
                    pb.close();
                    c.fill(pb.finish(), &solid(if on && last { Color::WHITE } else { rgba(90, 90, 96, 255) }));
                }
            }
        });
        // Renomeando um item desta coluna: o campo fica por cima do nome.
        if let Some(i) = self.rename.as_ref().and_then(|(p, _, _)| entries.iter().position(|e| &e.path == p)) {
            let y = r.y + i as f32 * ROW_H - off;
            if y >= r.y && y + ROW_H <= r.y + r.h {
                let path = entries[i].path.clone();
                self.rename_field(ui, &path, Rect::new(r.x + 24.0, y + 1.0, r.w - 44.0, ROW_H - 2.0));
            }
        }
        if let Some((e, double)) = action {
            if !double && self.multi_click(ui, &e, &entries) {
                ui.redraw = true;
                return;
            }
            self.select_in_column(ci, &e);
            if double {
                self.open(&e);
            }
            ui.redraw = true;
        }
    }

    fn preview(&mut self, ui: &mut Ui, e: &Entry, r: Rect) {
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(Color::WHITE));
        let cx = r.x + r.w / 2.0;
        let pic = e.kind == Kind::Picture && thumb::supported(&e.path);
        // Outro arquivo: o zoom volta a "ajustar".
        if self.pv.0 != e.path {
            self.pv = (e.path.clone(), 1.0, (0.0, 0.0), None);
        }
        let mut dims = None;
        let mut y;
        if pic {
            // Imagens: a foto no espaço todo que sobra (sem distorcer), com zoom.
            const INFO_H: f32 = 140.0;
            let bx = Rect::new(r.x + 14.0, r.y + 14.0, r.w - 28.0, (r.h - 14.0 - INFO_H - 34.0).max(100.0));
            y = bx.y + bx.h + 52.0;
            let s = ui.c.scale;
            let (img, busy) = self.thumbs.get(&e.path);
            match img {
                Some((src, orig)) => {
                    dims = Some(*orig);
                    let (ow, oh) = (orig.0 as f32 / s, orig.1 as f32 / s);
                    // Ajustar: enche a caixa (no máximo o dobro do tamanho real).
                    let fit = (bx.w / ow).min(bx.h / oh).min(2.0);
                    let zoom = self.pv.1;
                    let (dw, dh) = (ow * fit * zoom, oh * fit * zoom);
                    // Arrastar move a foto ampliada; a rodinha aproxima e afasta.
                    let h = ui.hit(bx);
                    if h.down && (dw > bx.w || dh > bx.h) {
                        let p = ui.pointer();
                        if let Some(last) = self.pv.3 {
                            self.pv.2 .0 += p.0 - last.0;
                            self.pv.2 .1 += p.1 - last.1;
                        }
                        self.pv.3 = Some(p);
                    } else {
                        self.pv.3 = None;
                    }
                    let wheel = ui.scroll_in(bx);
                    if wheel != 0.0 {
                        self.pv.1 = (zoom * if wheel < 0.0 { 1.25 } else { 0.8 }).clamp(1.0, 16.0);
                    }
                    let lim = |d: f32, a: f32| ((d - a) / 2.0).max(0.0);
                    self.pv.2 .0 = self.pv.2 .0.clamp(-lim(dw, bx.w), lim(dw, bx.w));
                    self.pv.2 .1 = self.pv.2 .1.clamp(-lim(dh, bx.h), lim(dh, bx.h));
                    let dx = (bx.x + (bx.w - dw) / 2.0 + self.pv.2 .0).round();
                    let dy = (bx.y + (bx.h - dh) / 2.0 + self.pv.2 .1).round();
                    // Só dentro da caixa.
                    let old = ui.c.clip();
                    let mut clip = [(bx.x * s).floor() as i32, (bx.y * s).floor() as i32, ((bx.x + bx.w) * s).ceil() as i32, ((bx.y + bx.h) * s).ceil() as i32];
                    if let Some(o) = old {
                        clip = [clip[0].max(o[0]), clip[1].max(o[1]), clip[2].min(o[2]), clip[3].min(o[3])];
                    }
                    ui.c.set_clip(Some(clip));
                    if dw <= bx.w && dh <= bx.h {
                        ui.c.fill_rect(dx + 1.0, dy + 2.0, dw, dh, &solid(rgba(0, 0, 0, 40)));
                    }
                    let k = dw * s / src.width() as f32;
                    let paint = glove_ui::paint::tiny_skia::PixmapPaint { quality: glove_ui::paint::tiny_skia::FilterQuality::Bilinear, ..Default::default() };
                    ui.c.draw_pixmap_t(src.as_ref(), &paint, glove_ui::paint::tiny_skia::Transform::from_row(k, 0.0, 0.0, k, (dx * s).round(), (dy * s).round()));
                    ui.c.set_clip(old);
                    if dw <= bx.w && dh <= bx.h {
                        ui.c.stroke(rrect(dx - 0.5, dy - 0.5, dw + 1.0, dh + 1.0, 0.0), &solid(rgba(0, 0, 0, 70)), 1.0 / s);
                    } else {
                        ui.c.stroke(rrect(bx.x - 0.5, bx.y - 0.5, bx.w + 1.0, bx.h + 1.0, 0.0), &solid(rgba(0, 0, 0, 50)), 1.0 / s);
                    }
                    // Zoom: −, +, ajustar (e a porcentagem do tamanho real).
                    let pct = format!("{:.0}%", fit * self.pv.1 * 100.0);
                    let (mut minus, mut plus, mut fitb) = (false, false, false);
                    ui.area(Rect::new(cx - 104.0, bx.y + bx.h + 8.0, 208.0, 22.0), |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing(4.0);
                            minus = ui.small_button("−");
                            plus = ui.small_button("+");
                            fitb = ui.small_button(tr!("Ajustar"));
                            ui.small(&pct);
                        });
                    });
                    if minus {
                        self.pv.1 = (self.pv.1 / 1.5).max(1.0);
                    }
                    if plus {
                        self.pv.1 = (self.pv.1 * 1.5).min(16.0);
                    }
                    if fitb {
                        self.pv.1 = 1.0;
                        self.pv.2 = (0.0, 0.0);
                    }
                }
                None => {
                    if busy {
                        ui.wake_after(std::time::Duration::from_millis(40));
                    }
                    e.draw_icon(ui.c, ui.fonts, cx - 48.0, bx.y + (bx.h - 96.0) / 2.0, 96.0);
                }
            }
        } else {
            e.draw_icon(ui.c, ui.fonts, cx - 48.0, r.y + 24.0, 96.0);
            y = r.y + 140.0;
        }
        let name = ui.fonts.ellipsize(&e.name, 13.0, true, r.w - 20.0);
        let tw = ui.text_width(&name, 13.0, true);
        ui.fonts.draw(ui.c, &name, cx - tw / 2.0, y, 13.0, true, rgba(20, 20, 20, 255));
        y += 26.0;
        let mut rows = vec![(tr!("Tipo:"), e.type_name().to_string()), (tr!("Tamanho:"), human_size(e.size)), (tr!("Modificado:"), human_date(e.modified))];
        if let Some((w, h)) = dims {
            rows.push(("Dimensões:", format!("{w} × {h}")));
        }
        for (k, v) in rows {
            let kw = ui.text_width(k, 11.0, false);
            ui.fonts.draw(ui.c, k, cx - 6.0 - kw, y, 11.0, false, rgba(110, 110, 110, 255));
            ui.fonts.draw(ui.c, &v, cx, y, 11.0, false, rgba(20, 20, 20, 255));
            y += 17.0;
        }
    }

    // -----------------------------------------------------------------------
    // Lista
    // -----------------------------------------------------------------------

    /// Itens da lista com as pastas abertas no lugar: (item, nível), na ordem escolhida.
    fn list_rows(&mut self, dir: &Path, depth: u16, out: &mut Vec<(Entry, u16)>) {
        let Ok(entries) = self.list(dir) else { return };
        let mut entries: Vec<Entry> = (*entries).clone();
        let (col, asc) = self.list_sort;
        entries.sort_by(|a, b| {
            let o = match col {
                1 => a.modified.cmp(&b.modified),
                2 => a.size.cmp(&b.size),
                3 => a.type_name().cmp(b.type_name()).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
                _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            };
            if asc { o } else { o.reverse() }
        });
        for e in entries {
            let open = e.kind == Kind::Folder && self.expanded.contains(&e.path);
            let path = e.path.clone();
            out.push((e, depth));
            if open && depth < 12 {
                self.list_rows(&path, depth + 1, out);
            }
        }
    }


    /// What decides the rows of the list view: the folder, the listings shown (each one is
    /// made again when its folder changes), the order, the open folders and the options.
    fn list_rows_key(&mut self, dir: &Path, searching: bool) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        // The day too: the dates say "Today" and "Yesterday".
        let today = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 3600).unwrap_or(0);
        (dir, self.list_sort, self.cfg.show_extensions, searching, today).hash(&mut h);
        if let Ok(v) = self.list(dir) {
            (Rc::as_ptr(&v) as usize).hash(&mut h);
        }
        let mut open: Vec<&PathBuf> = self.expanded.iter().collect();
        open.sort();
        for p in open {
            p.hash(&mut h);
            if let Some((_, _, Ok(v))) = self.cache.get(p) {
                (Rc::as_ptr(v) as usize).hash(&mut h);
            }
        }
        h.finish()
    }

    /// The entries and the rows of the list view (sorted, with the open folders inside).
    fn make_list_rows(&mut self, dir: &Path, searching: bool) -> (Vec<Entry>, Vec<TableRow>) {
        let mut flat = Vec::new();
        self.list_rows(dir, 0, &mut flat);
        let entries: Vec<Entry> = flat.iter().map(|(e, _)| e.clone()).collect();
        let rows: Vec<TableRow> = flat
            .iter()
            .map(|(e, depth)| TableRow {
                cells: vec![
                    glove_config::arquivos::shown_name(&e.name, e.kind == Kind::Folder, self.cfg.show_extensions),
                    human_date(e.modified),
                    if e.kind == Kind::Folder { "--".into() } else { human_size(e.size) },
                    if searching { e.path.parent().map(display_name).unwrap_or_default() } else { e.type_name().to_string() },
                ],
                icon: Some(e.icon()),
                depth: *depth,
                children: (e.kind == Kind::Folder && !apps::is_virtual(&e.path)).then(|| self.expanded.contains(&e.path)),
                tint: label_color(e.label),
            })
            .collect();
        (entries, rows)
    }

    /// Durante a cascata do triângulo: as linhas da Lista só com os itens da pasta que
    /// já entraram (ou que ainda não saíram). `None` = sem cascata (as linhas como estão).
    fn cascade_rows(&mut self, ui: &mut Ui, ready: &(Vec<Entry>, Vec<TableRow>)) -> Option<(Vec<Entry>, Vec<TableRow>)> {
        let (p, opening, mut t) = self.cascade.clone()?;
        let k = t.tick(ui);
        if !t.running() {
            self.cascade = None;
            if !opening {
                self.expanded.remove(&p);
                self.list_rows_cache = None;
                ui.redraw = true;
            }
            return None;
        }
        self.cascade = Some((p.clone(), opening, t));
        let Some(i) = ready.0.iter().position(|e| e.path == p) else { return None };
        let depth = ready.1[i].depth;
        let n = ready.1[i + 1..].iter().take_while(|r| r.depth > depth).count();
        let show = cascade_count(n, if opening { k } else { 1.0 - k });
        let keep = |j: usize| j <= i || j > i + n || j - i <= show;
        let entries = ready.0.iter().enumerate().filter(|(j, _)| keep(*j)).map(|(_, e)| e.clone()).collect();
        let rows = ready.1.iter().enumerate().filter(|(j, _)| keep(*j)).map(|(_, r)| r.clone()).collect();
        Some((entries, rows))
    }

    fn list_view(&mut self, ui: &mut Ui, area: Rect) {
        let dir = self.current();
        if let Err(e) = self.list(&dir) {
            ui.fonts.draw(ui.c, &e, area.x + 10.0, area.y + 24.0, 12.0, false, rgba(150, 40, 40, 255));
            return;
        }
        // Nas buscas, a última coluna diz onde cada item está (como no Tiger).
        let searching = smart::is_smart(&dir);
        let key = self.list_rows_key(&dir, searching);
        let ready = match &self.list_rows_cache {
            Some((k, v)) if *k == key => v.clone(),
            _ => {
                let v = Rc::new(self.make_list_rows(&dir, searching));
                self.list_rows_cache = Some((key, v.clone()));
                v
            }
        };
        // O triângulo: os itens da pasta entram (ou saem) em cascata.
        let cascaded;
        let (entries, rows) = match self.cascade_rows(ui, &ready) {
            Some(v) => {
                cascaded = v;
                (&cascaded.0, &cascaded.1)
            }
            None => (&ready.0, &ready.1),
        };
        let cols = [
            Column::new(tr!("Nome"), 0.45).min_w(120.0),
            Column::new(tr!("Data de modificação"), 0.25),
            Column::new(tr!("Tamanho"), 0.12).right(),
            Column::new(if searching { tr!("Onde") } else { tr!("Tipo") }, 0.18),
        ];
        let sel = self.selected.as_ref().and_then(|s| entries.iter().position(|e| &e.path == s));
        let mut state = std::mem::take(&mut self.list_table);
        state.sort = Some(self.list_sort);
        state.scroll = *self.scroll.get(&dir).unwrap_or(&0.0);
        state.widths = self.cfg.list_widths.clone();
        // O Arquivos não usa linhas alternadas (como o Finder).
        // As outras escolhidas (Ctrl/Shift + clique) também ficam destacadas.
        let also: Vec<usize> = self.extra.iter().filter_map(|p| entries.iter().position(|e| &e.path == p)).collect();
        // Durante a transição, as linhas sem o ícone e o nome (eles chegam se movendo).
        let bare_rows: Vec<TableRow>;
        let table_rows = if self.morphing {
            bare_rows = rows.iter().map(|r| {
                let mut r = r.clone();
                if let Some(c) = r.cells.first_mut() {
                    c.clear();
                }
                r.icon = None;
                r
            }).collect();
            &bare_rows
        } else {
            rows
        };
        let r = ui.table(area, &cols, table_rows, sel, &mut state, &TableStyle { row_h: ROW_H, px: 12.0, zebra: false, also });
        // Onde cada linha à vista desenhou o ícone e o nome (para a transição entre visões).
        let tree = rows.iter().any(|r| r.children.is_some() || r.depth > 0);
        self.spots.clear();
        let body_y = area.y + glove_ui::TABLE_HEADER_H;
        let first = (state.scroll / ROW_H).floor().max(0.0) as usize;
        let count = ((area.h - glove_ui::TABLE_HEADER_H) / ROW_H).ceil() as usize + 1;
        for (i, (e, row)) in entries.iter().zip(rows.iter()).enumerate().skip(first).take(count) {
            let y = body_y + i as f32 * ROW_H - state.scroll;
            let x0 = area.x + 6.0 + if tree { row.depth as f32 * glove_ui::ui::TABLE_INDENT + glove_ui::ui::TABLE_INDENT } else { 0.0 };
            let name = row.cells.first().cloned().unwrap_or_default();
            self.spots.push(morph::Spot { entry: e.clone(), x: x0, y: y + 1.0, s: 16.0, lx: x0 + 20.0, ly: y + 13.5, px: 12.0, name });
        }
        if let (Some(i), true) = (sel, std::mem::take(&mut self.reveal)) {
            state.reveal(i);
            ui.redraw = true;
        }
        self.scroll.insert(dir.clone(), state.scroll);
        // Divisórias do cabeçalho arrastadas: as larguras novas (guardadas ao soltar).
        if state.widths != self.cfg.list_widths {
            self.cfg.list_widths = state.widths.clone();
        }
        if r.resized {
            self.save_widths();
        }
        let state = {
            self.list_table = state.clone();
            state
        };
        // Linha sob o ponto (botão direito e campo de renomear).
        let row_top = |i: usize| area.y + glove_ui::TABLE_HEADER_H + i as f32 * ROW_H - state.scroll;
        if ui.right_clicked(area) {
            let py = ui.pointer().1;
            let i = ((py - area.y - glove_ui::TABLE_HEADER_H + state.scroll) / ROW_H).floor();
            if i >= 0.0 && (i as usize) < entries.len() && py > area.y + glove_ui::TABLE_HEADER_H {
                let e = &entries[i as usize];
                if !self.is_chosen(&e.path) {
                    self.selected = Some(e.path.clone());
                    self.extra.clear();
                }
                self.ctx = Some((ui.pointer(), Some(e.path.clone())));
            }
        }
        if let Some(i) = self.rename.as_ref().and_then(|(p, _, _)| entries.iter().position(|e| &e.path == p)) {
            let y = row_top(i);
            let path = entries[i].path.clone();
            if y >= area.y + glove_ui::TABLE_HEADER_H && y + ROW_H <= area.y + area.h {
                self.rename_field(ui, &path, Rect::new(area.x + 26.0, y + 1.0, area.w * 0.4, ROW_H - 2.0));
            } else {
                // Fora da vista: desiste (as teclas voltam para a janela).
                self.rename = None;
            }
        }
        // Cabeçalho clicado: guarda a nova ordenação (vale no próximo quadro).
        if r.sorted {
            if let Some(sort) = state.sort {
                self.list_sort = sort;
                ui.redraw = true;
            }
        }
        // Triângulo: abre ou fecha a pasta no lugar (os itens entram ou saem em cascata;
        // ao fechar, a pasta só sai das abertas quando a cascata termina).
        if let Some(i) = r.toggled {
            let p = entries[i].path.clone();
            if let Some((q, false, _)) = self.cascade.take() {
                self.expanded.remove(&q);
            }
            let opening = !self.expanded.contains(&p);
            self.expanded.insert(p.clone());
            let mut t = Transition::default();
            t.begin(std::time::Duration::from_millis(CASCADE_MS), 0.0);
            if t.running() {
                self.cascade = Some((p, opening, t));
            } else if !opening {
                self.expanded.remove(&p);
            }
            self.list_rows_cache = None;
            ui.redraw = true;
        }
        // Arrastando algo sobre a lista: a pasta sob o mouse é o destino (sem ela, a
        // pasta à vista), como nos ícones e nas colunas.
        if self.dnd_hover {
            let (px, py) = ui.pointer();
            let i = ((py - area.y - glove_ui::TABLE_HEADER_H + state.scroll) / ROW_H).floor();
            if area.contains((px, py)) && py > area.y + glove_ui::TABLE_HEADER_H && i >= 0.0 && (i as usize) < entries.len() && entries[i as usize].kind == Kind::Folder {
                self.drop_target = Some(entries[i as usize].path.clone());
            }
        }
        // The folder that will get what is being dragged: marked on its row.
        if let Some(i) = self.drop_mark().and_then(|m| entries.iter().position(|e| e.path == m)) {
            let y = row_top(i);
            if y >= area.y + glove_ui::TABLE_HEADER_H - 1.0 && y + ROW_H <= area.y + area.h + 1.0 {
                ui.c.stroke(rrect(area.x + 2.0, y + 0.5, area.w - 4.0 - glove_ui::SCROLLBAR_W, ROW_H - 1.0, 4.0), &solid(ui.theme.accent), 2.0);
            }
        }
        // Rubber band: a press in the empty part of the list (below the rows), dragged,
        // chooses the rows it touches (as in the icons).
        let body = Rect::new(area.x, area.y + glove_ui::TABLE_HEADER_H, area.w - glove_ui::SCROLLBAR_W, area.h - glove_ui::TABLE_HEADER_H);
        if ui.mouse_pressed() && r.pressed.is_none() && self.ctx.is_none() && self.rename.is_none() {
            let (px0, py0) = ui.pointer();
            let i = ((py0 - body.y + state.scroll) / ROW_H).floor();
            if body.contains((px0, py0)) && (i < 0.0 || i as usize >= entries.len()) {
                // Kept in the list's coordinates (the band holds while the list scrolls).
                self.band = Some((px0, py0 + state.scroll));
                self.selected = None;
                self.extra.clear();
            }
        }
        if let Some((bx, by)) = self.band {
            let (pxx, pyy) = ui.pointer();
            let pyy_l = pyy + state.scroll;
            let (y0, y1) = (by.min(pyy_l), by.max(pyy_l));
            let hits: Vec<PathBuf> = entries
                .iter()
                .enumerate()
                .filter(|(i, _)| {
                    let top = body.y + *i as f32 * ROW_H;
                    top < y1 && top + ROW_H > y0
                })
                .map(|(_, e)| e.path.clone())
                .collect();
            if self.selected.as_ref() != hits.first() || self.extra.len() + 1 != hits.len().max(1) {
                ui.redraw = true;
            }
            self.selected = hits.first().cloned();
            self.extra = hits.into_iter().skip(1).collect();
            // Past the top or the bottom: the list scrolls under the band.
            if pyy < body.y || pyy > body.y + body.h {
                let d = if pyy < body.y { pyy - body.y } else { pyy - body.y - body.h };
                let total = entries.len() as f32 * ROW_H;
                let sc = (state.scroll + d * 0.3).clamp(0.0, (total - body.h).max(0.0));
                self.scroll.insert(dir.clone(), sc);
                self.list_table.scroll = sc;
            }
            let (ya, yb) = ((y0 - state.scroll).max(body.y), (y1 - state.scroll).min(body.y + body.h));
            let rr = Rect::new(bx.min(pxx).max(body.x), ya, (pxx - bx).abs().min(body.w), (yb - ya).max(0.0));
            ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(with_alpha(ui.theme.accent, 0.18)));
            ui.c.stroke(rrect(rr.x + 0.5, rr.y + 0.5, rr.w, rr.h, 0.0), &solid(with_alpha(ui.theme.accent, 0.7)), 1.0);
            if ui.mouse_released() || !ui.mouse_down() {
                self.band = None;
            }
            ui.wake_after(std::time::Duration::from_millis(30));
        }
        let action = r.pressed.map(|i| (entries[i].clone(), r.double == Some(i)));
        if let Some((e, double)) = action {
            let m = ui.mods();
            if !double && !(m.ctrl || m.shift) && !self.extra.is_empty() && self.is_chosen(&e.path) {
                // Apertar num dos vários escolhidos não desfaz a seleção (pode ser o
                // começo de arrastar todos); sem arrastar, vira seleção única ao soltar.
                self.defer_select = Some((usize::MAX, e.clone()));
            } else if double || !self.multi_click(ui, &e, &entries) {
                // Ctrl alterna o item, Shift escolhe a faixa (como nas colunas e nos ícones).
                self.selected = Some(e.path.clone());
                self.extra.clear();
                if double {
                    self.open(&e);
                }
            }
            // O começo de um arrastar: depois de 5 pontos vira o arrastar do sistema,
            // para outra pasta, outra janela do Arquivos ou outro app (drag_frame).
            if !double {
                self.drag = Some((e.path.clone(), ui.pointer(), false));
            }
            ui.redraw = true;
        }
    }

    // -----------------------------------------------------------------------
    // Ícones
    // -----------------------------------------------------------------------

    fn icons_view(&mut self, ui: &mut Ui, area: Rect) {
        let dir = self.current();
        let entries = match self.list(&dir) {
            Ok(v) => v,
            Err(e) => {
                ui.fonts.draw(ui.c, &e, area.x + 10.0, area.y + 24.0, 12.0, false, rgba(150, 40, 40, 255));
                return;
            }
        };
        // Opções de Visualização (Ctrl+J): tamanho, nome embaixo ou ao lado, ordem e fundo.
        let cfg = self.cfg.clone();
        let mut entries: Vec<Entry> = (*entries).clone();
        sort_entries(&mut entries, &cfg.arrange);
        let s = cfg.icon_size.clamp(ICON_MIN, ICON_MAX) as f32;
        let px = cfg.text_size.clamp(10, 16) as f32;
        let right = cfg.label_right;
        let (cw, ch) = if right { (s + 170.0, s.max(2.0 * px + 8.0) + 10.0) } else { ((s + 54.0).max(96.0), s + px + 28.0) };
        let icon_at = |x: f32, y: f32| if right { (x + 4.0, y + (ch - s) / 2.0) } else { (x + cw / 2.0 - s / 2.0, y + 3.0) };
        let per_row = ((area.w - SCROLLBAR_W - 16.0) / cw).floor().max(1.0) as usize;
        // Each item in its cell: where the user left it, or the next free one of the grid.
        let placed = self.places.of(&dir);
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        let cells = places::layout(&names, &placed, per_row);
        let bottom = cells.iter().map(|c| c.1 + 1.0).fold(0.0f32, f32::max);
        let content = bottom * ch + 16.0;
        // A pinch on the touchpad zooms the icons (saved once the fingers leave).
        let mut pinch = ui.pinch_in(area);
        // Ctrl with the wheel: a step of the zoom per click of the wheel (up = bigger); with
        // two fingers on the touchpad, smoothly.
        if let Some((px, steps)) = ui.take_ctrl_scroll_in(area) {
            if steps != 0.0 {
                let dir = if steps < 0.0 { 1 } else { -1 };
                let mut ns = self.cfg.icon_size;
                for _ in 0..(steps.abs().round().max(1.0) as u32) {
                    ns = zoom_step(ns, dir);
                }
                pinch = ns as f32 / self.cfg.icon_size as f32;
            } else {
                pinch = (1.0 - px * 0.004).clamp(0.7, 1.4);
            }
        }
        if pinch != 1.0 {
            let ns = (self.cfg.icon_size as f32 * pinch).round().clamp(ICON_MIN as f32, ICON_MAX as f32) as u32;
            if ns != self.cfg.icon_size {
                self.cfg.icon_size = ns;
                self.zoom_unsaved = true;
            }
        }
        let mut off = *self.scroll.get(&dir).unwrap_or(&0.0);
        let area = ui.scroll_area(area, &mut off, content, ROW_H);
        self.scroll.insert(dir.clone(), off);
        self.icon_geom = Some(IconGeom { dir: dir.clone(), cell: (cw, ch), cells: entries.iter().zip(&cells).map(|(e, c)| (e.path.clone(), *c)).collect() });
        let mut action: Option<(Entry, bool)> = None;
        let cell = |i: usize| (8.0 + cells[i].0 * cw, 8.0 + cells[i].1 * ch - off);
        for (i, e) in entries.iter().enumerate() {
            let (x, y) = cell(i);
            if y + ch < 0.0 || y > area.h {
                continue;
            }
            let r = Rect::new(area.x + x, (area.y + y).max(area.y), cw, ch.min(area.y + area.h - (area.y + y).max(area.y)));
            if r.h > 0.0 {
                let resp = ui.hit(r);
                // O nome inteiro, quando não coube embaixo (ou ao lado) do ícone.
                let shown = glove_config::arquivos::shown_name(&e.name, e.kind == Kind::Folder, self.cfg.show_extensions);
                ui.tooltip(r, &shown);
                if resp.pressed {
                    let m = ui.mods();
                    if !resp.double && !(m.ctrl || m.shift) && !self.extra.is_empty() && self.is_chosen(&e.path) {
                        self.defer_select = Some((usize::MAX, e.clone()));
                    } else {
                        action = Some((e.clone(), resp.double));
                    }
                    self.drag = Some((e.path.clone(), ui.pointer(), false));
                    self.drag_origin = None;
                }
                if resp.hover && e.kind == Kind::Folder && self.dnd_hover {
                    self.drop_target = Some(e.path.clone());
                }
                if ui.right_clicked(r) {
                    if !self.is_chosen(&e.path) {
                        action = Some((e.clone(), false));
                    }
                    self.ctx = Some((ui.pointer(), Some(e.path.clone())));
                }
            }
        }
        // Retângulo elástico: arrastar no vazio escolhe os ícones que ele toca.
        let any_item = action.is_some() || self.defer_select.is_some();
        if ui.mouse_pressed() && !any_item {
            let (px0, py0) = ui.pointer();
            if px0 >= area.x && px0 < area.x + area.w && py0 >= area.y && py0 < area.y + area.h && self.ctx.is_none() {
                self.band = Some((px0, py0));
                self.selected = None;
                self.extra.clear();
            }
        }
        let mut band_rect = None;
        if let Some((bx, by)) = self.band {
            let (pxx, pyy) = ui.pointer();
            let r = Rect::new(bx.min(pxx), by.min(pyy), (pxx - bx).abs(), (pyy - by).abs());
            let hits: Vec<PathBuf> = entries
                .iter()
                .enumerate()
                .filter(|(i, _)| {
                    let (x, y) = cell(*i);
                    let (ix, iy) = icon_at(x, y);
                    let c = Rect::new(area.x + ix, area.y + iy, s, s);
                    c.x < r.x + r.w && c.x + c.w > r.x && c.y < r.y + r.h && c.y + c.h > r.y
                })
                .map(|(_, e)| e.path.clone())
                .collect();
            self.selected = hits.first().cloned();
            self.extra = hits.into_iter().skip(1).collect();
            band_rect = Some(r);
            if ui.mouse_released() || !ui.mouse_down() {
                self.band = None;
            }
            ui.wake_after(std::time::Duration::from_millis(30));
        }
        let sel = self.selected.clone();
        let extra = self.extra.clone();
        let accent = ui.theme.accent;
        let target = self.drop_mark();
        let bg = cfg.background_rgb().map(|(r, g, b)| rgba(r, g, b, 255)).unwrap_or(Color::WHITE);
        // Nome claro sobre fundo escuro.
        let dark_bg = cfg.background_rgb().is_some_and(|(r, g, b)| (r as u32 * 3 + g as u32 * 6 + b as u32) / 10 < 110);
        let mut spots = Vec::new();
        let morphing = self.morphing;
        ui.clipped(92, area, |c, fonts| {
            c.clear(bg);
            for (i, e) in entries.iter().enumerate() {
                let (x, y) = cell(i);
                if y + ch < 0.0 || y > area.h {
                    continue;
                }
                let (ix, iy) = icon_at(x, y);
                if target.as_ref() == Some(&e.path) {
                    c.stroke(rrect(ix - 5.0, iy - 4.0, s + 10.0, s + 8.0, 7.0), &solid(accent), 2.0);
                }
                let on = sel.as_ref() == Some(&e.path) || extra.contains(&e.path);
                let shown = glove_config::arquivos::shown_name(&e.name, e.kind == Kind::Folder, cfg.show_extensions);
                let maxw = if right { cw - s - 18.0 } else { cw - 8.0 };
                let name = fonts.ellipsize(&shown, px, false, maxw);
                let tw = fonts.measure(&name, px, false);
                let (lx, ly) = if right { (ix + s + 8.0, y + ch / 2.0 + px / 2.0 - 1.0) } else { (x + (cw - tw) / 2.0, iy + s + 9.0 + px) };
                if morphing {
                    spots.push(morph::Spot { entry: e.clone(), x: area.x + ix, y: area.y + iy, s, lx: area.x + lx, ly: area.y + ly, px, name });
                    continue;
                }
                if on {
                    c.fill(rrect(ix - 4.0, iy - 3.0, s + 8.0, s + 6.0, 6.0), &solid(rgba(0, 0, 0, 40)));
                }
                e.draw_icon(c, fonts, ix, iy, s);
                let pill = rrect(lx - 5.0, ly - px, tw + 10.0, px + 4.0, (px + 4.0) / 2.0);
                let ink = if on {
                    c.fill(pill, &solid(accent));
                    Color::WHITE
                } else if let Some(lc) = label_color(e.label) {
                    c.fill(pill, &solid(lighten(lc, 0.25)));
                    rgba(20, 20, 20, 255)
                } else if dark_bg {
                    Color::WHITE
                } else {
                    rgba(20, 20, 20, 255)
                };
                fonts.draw(c, &name, lx, ly, px, false, ink);
                spots.push(morph::Spot { entry: e.clone(), x: area.x + ix, y: area.y + iy, s, lx: area.x + lx, ly: area.y + ly, px, name });
            }
        });
        // Redesenho parcial fora da área: os itens não foram desenhados; ficam os lugares de antes.
        if !spots.is_empty() || entries.is_empty() {
            self.spots = spots;
        }
        if let Some(i) = self.rename.as_ref().and_then(|(p, _, _)| entries.iter().position(|e| &e.path == p)) {
            let (x, y) = cell(i);
            let (ix, iy) = icon_at(x, y);
            let path = entries[i].path.clone();
            let r = if right { Rect::new(area.x + ix + s + 4.0, area.y + y + ch / 2.0 - 9.0, cw - s - 12.0, 18.0) } else { Rect::new(area.x + x + 2.0, area.y + iy + s + 7.0, cw - 4.0, 18.0) };
            self.rename_field(ui, &path, r);
        }
        if let Some(r) = band_rect {
            ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(with_alpha(ui.theme.accent, 0.18)));
            ui.c.stroke(rrect(r.x + 0.5, r.y + 0.5, r.w, r.h, 0.0), &solid(with_alpha(ui.theme.accent, 0.7)), 1.0);
        }
        if let Some((e, double)) = action {
            if double || !self.multi_click(ui, &e, &entries) {
                self.selected = Some(e.path.clone());
            }
            if double {
                self.open(&e);
            }
            ui.redraw = true;
        }
    }

    // -----------------------------------------------------------------------
    // Teclado
    // -----------------------------------------------------------------------

    fn keyboard(&mut self, ui: &mut Ui) {
        // Renomeando ou no "Ir para a pasta": as teclas são do campo.
        if self.rename.is_some() || self.goto.is_some() {
            return;
        }
        let mut act: Vec<&str> = Vec::new();
        for k in ui.keys() {
            match k.combo.as_str() {
                "Ctrl+N" => act.push("new-window"),
                "Ctrl+Shift+N" => act.push("new-folder"),
                "Ctrl+O" => act.push("open"),
                "Ctrl+BackSpace" => act.push("trash"),
                "Ctrl+Shift+BackSpace" => act.push("empty-trash"),
                "F2" => act.push("rename"),
                "Ctrl+I" => act.push("info"),
                "Ctrl+D" => act.push("duplicate"),
                "Ctrl+L" => act.push("alias"),
                "Ctrl+C" => act.push("copy"),
                "Ctrl+X" => act.push("cut"),
                "Ctrl+V" => act.push("paste"),
                "Ctrl+W" => act.push("close"),
                "Ctrl+1" => act.push("view-icons"),
                "Ctrl+2" => act.push("view-list"),
                "Ctrl+3" => act.push("view-columns"),
                "Ctrl+plus" | "Ctrl+equal" | "Ctrl+Shift+plus" | "Ctrl+Shift+equal" | "Ctrl+KP_Add" => act.push("zoom-in"),
                "Ctrl+minus" | "Ctrl+KP_Subtract" => act.push("zoom-out"),
                "Ctrl+H" => act.push("hidden"),
                "Ctrl+J" => act.push("view-options"),
                "Ctrl+Alt+T" => act.push("toggle-toolbar"),
                "Ctrl+E" => act.push("eject"),
                "Ctrl+K" => act.push("connect"),
                "Ctrl+Shift+K" => act.push("go-network"),
                "Ctrl+comma" => act.push("prefs"),
                "Ctrl+bracketleft" => act.push("back"),
                "Ctrl+bracketright" => act.push("forward"),
                "Ctrl+Up" => act.push("up"),
                "Ctrl+Down" => act.push("open"),
                "Ctrl+Shift+C" => act.push("go-computer"),
                "Ctrl+Shift+H" => act.push("go-home"),
                "Ctrl+Shift+D" => act.push("go-desktop"),
                "Ctrl+Shift+A" => act.push("go-apps"),
                "Ctrl+Shift+U" => act.push("go-utils"),
                "Ctrl+Shift+O" => act.push("go-documents"),
                "Ctrl+Shift+L" => act.push("go-downloads"),
                "Ctrl+Shift+G" => act.push("go-folder"),
                "space" => act.push("quicklook"),
                "Ctrl+T" => act.push("new-tab"),
                "Ctrl+Page_Down" | "Ctrl+Next" => act.push("next-tab"),
                "Ctrl+Page_Up" | "Ctrl+Prior" => act.push("prev-tab"),
                _ => match k.key {
                    Key::Up => act.push("sel-up"),
                    Key::Down => act.push("sel-down"),
                    Key::Right => act.push("sel-right"),
                    Key::Left => act.push("sel-left"),
                    // Return renames, as in the Finder (open is Ctrl+O, Ctrl+Down or a
                    // double click).
                    Key::Enter => act.push("rename"),
                    _ => {}
                },
            }
        }
        let menu: Vec<String> = ui.menu_actions().to_vec();
        for a in act.into_iter().map(String::from).chain(menu) {
            self.action(&a, ui);
        }
    }

    fn action(&mut self, a: &str, ui: &mut Ui) {
        match a {
            // Janela nova: a pasta das Preferências do Arquivos (Geral).
            "new-window" => {
                let _ = launch(&mut std::process::Command::new(sibling("glove-files")).arg(self.cfg.new_window_dir()));
            }
            "new-folder" => self.new_folder(ui),
            "quicklook" => self.toggle_quicklook(ui),
            "open" => {
                let all = self.all_selected();
                if all.len() > 1 {
                    for p in all {
                        let dir = p.parent().map(Path::to_path_buf).unwrap_or_default();
                        if let Some(e) = self.list(&dir).ok().and_then(|v| v.iter().find(|e| e.path == p).cloned()) {
                            if e.kind != Kind::Folder {
                                self.open(&e);
                            }
                        }
                    }
                } else if let Some(e) = self.selected_entry() {
                    if e.kind == Kind::Folder {
                        self.go(e.path);
                    } else {
                        self.open(&e);
                    }
                }
            }
            "trash" => self.trash_selected(),
            "copy" | "cut" => {
                let all = self.all_selected();
                if !all.is_empty() {
                    // Os arquivos de verdade (lista de arquivos, formato dos gerenciadores e,
                    // para uma imagem, a imagem): colar em outro app cola o arquivo.
                    ui.copy_files(&all, a == "cut");
                    self.clip = Some((all, a == "cut"));
                    self.message = Some(if a == "cut" { tr!("Recortado: cole (Ctrl+V) na pasta de destino.").into() } else { tr!("Copiado.").into() });
                }
            }
            "rename" => {
                if let Some(p) = self.selected.clone() {
                    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    self.rename = Some((p, name, true));
                }
            }
            "duplicate" => {
                if let Some(p) = self.selected.clone() {
                    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
                    let mut dest = p.with_file_name(tr!("{} cópia{}", stem, ext));
                    if dest.exists() {
                        dest = ops::free_name(&dest);
                    }
                    self.start_job(vec![ops::Item { src: p, dest, replace: false }], false);
                }
            }
            "compress" => {
                let items = self.all_selected();
                if !items.is_empty() {
                    if let Err(e) = launch(std::process::Command::new(sibling("glove-archive")).arg("compress").args(&items)) {
                        self.message = Some(tr!("Não foi possível abrir o Utilitário de Arquivo: {}", e));
                    }
                }
            }
            "alias" => {
                if let Some(p) = self.selected.clone() {
                    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let mut link = p.with_file_name(tr!("{} atalho", name));
                    if link.exists() {
                        link = ops::free_name(&link);
                    }
                    match std::os::unix::fs::symlink(&p, &link) {
                        Ok(()) => {
                            self.cache.clear();
                            self.selected = Some(link);
                        }
                        Err(e) => self.message = Some(tr!("Não foi possível criar o atalho: {}", e)),
                    }
                }
            }
            // Uma janela de informações por item (como no Mac).
            "info" => {
                if let Some(p) = self.selected.clone().or_else(|| Some(self.current())) {
                    let _ = launch(&mut std::process::Command::new(sibling("glove-files")).arg("--info").arg(p));
                }
            }
            // Something copied after it, in another app or computer: that is what is pasted.
            // Into the folder chosen (alone), or into the folder in view.
            "paste" => match self.clip.clone().filter(|_| glove_ui::clipfiles::ours()) {
                Some((srcs, mv)) => {
                    let dir = self.paste_dir(&srcs);
                    self.transfer(srcs, dir, mv);
                }
                None => {
                    ui.request_paste_files();
                    self.paste_wait = Some(self.paste_dir(&[]));
                }
            },
            "put-back" => {
                if let Some(p) = self.selected.clone() {
                    match put_back(&p) {
                        Ok(dest) => {
                            self.message = Some(tr!("“{}” voltou para {}", display_name(&dest), dest.parent().map(display_name).unwrap_or_default()));
                            self.selected = None;
                            self.cache.clear();
                        }
                        Err(e) => self.message = Some(e),
                    }
                }
            }
            "empty-trash" => {
                // Sem o aviso (Preferências ▸ Avançado): esvazia direto.
                if self.cfg.warn_empty_trash {
                    let _ = launch(&mut std::process::Command::new(sibling("glove-files")).arg("--empty-trash"));
                } else if let Err(e) = empty_trash() {
                    self.message = Some(e);
                }
            }
            "close" => {
                // Com abas, fecha só a da frente.
                let i = self.aba;
                if !self.close_tab(i) {
                    ui.close = true;
                }
            }
            "new-tab" => self.new_tab(None),
            "open-tab" => {
                if let Some(p) = self.selected.clone().filter(|p| p.is_dir()) {
                    self.new_tab(Some(p));
                }
            }
            "next-tab" => self.step_tab(1),
            "prev-tab" => self.step_tab(-1),
            "connect" => {
                let _ = launch(std::process::Command::new(sibling("glove-files")).arg("--connect"));
            }
            "go-network" => self.go(PathBuf::from(rede::ROOT)),
            "toggle-toolbar" => {
                self.bare = !self.bare;
                ui.redraw = true;
            }
            "eject" => {
                if let Some(m) = self.ejectable() {
                    self.eject(m);
                }
            }
            "view-options" => {
                let _ = launch(std::process::Command::new(sibling("glove-files")).arg("--view-options"));
            }
            "prefs" => {
                let _ = launch(std::process::Command::new(sibling("glove-files")).arg("--preferences"));
            }
            a if a.starts_with("openwith:") => {
                let all = self.all_selected();
                let cmd = glove_config::arquivos::open_with_command(&a[9..], &all);
                // Apps do Glove: o binário ao lado deste.
                let first = cmd.split_whitespace().next().unwrap_or("").to_string();
                let cmd = if first.starts_with("glove-") { cmd.replacen(&first, &sibling(&first).to_string_lossy(), 1) } else { cmd };
                let _ = launch(std::process::Command::new("sh").arg("-c").arg(cmd));
            }
            a if a.starts_with("send:") => {
                if !nearby::send(&a[5..], &self.all_selected()) {
                    self.message = Some(tr!("Não foi possível falar com os aparelhos por perto").into());
                }
            }
            a if a.starts_with("label:") => {
                let n: u8 = a[6..].parse().unwrap_or(0);
                for p in self.all_selected() {
                    if let Err(e) = glove_config::arquivos::set_label(&p, n) {
                        self.message = Some(e);
                        break;
                    }
                }
                self.cache.clear();
            }
            "view-icons" => self.view = View::Icons,
            "zoom-in" | "zoom-out" => {
                let ns = zoom_step(self.cfg.icon_size, if a == "zoom-in" { 1 } else { -1 });
                if ns != self.cfg.icon_size && self.view == View::Icons {
                    self.start_morph();
                    self.cfg.icon_size = ns;
                    self.zoom_unsaved = true;
                }
            }
            "cleanup" => {
                let dir = self.current();
                if self.places.any(&dir) {
                    self.start_morph();
                    self.places.clear(&dir);
                }
            }
            "view-list" => self.view = View::List,
            "view-columns" => self.view = View::Columns,
            "hidden" => {
                self.hidden = !self.hidden;
                self.cache.clear();
            }
            "back" => self.go_back(),
            "forward" => self.go_forward(),
            "up" => self.go_up(),
            "go-computer" => self.go("/".into()),
            "go-home" => self.go(home()),
            "go-documents" => self.go(user_dir("DOCUMENTS").unwrap_or_else(home)),
            "go-pictures" => self.go(user_dir("PICTURES").unwrap_or_else(home)),
            "go-desktop" => self.go(user_dir("DESKTOP").unwrap_or_else(home)),
            "go-downloads" => self.go(user_dir("DOWNLOAD").unwrap_or_else(home)),
            "go-apps" => self.go(apps::apps_dir()),
            "go-utils" => self.go(apps::utils_dir()),
            "go-folder" => self.goto = Some((format!("{}/", self.current().display()).replace("//", "/"), true)),
            a if a.starts_with("recent:") => {
                if let Some(p) = a[7..].parse::<usize>().ok().and_then(|i| self.recent.get(i).cloned()) {
                    self.go(p);
                }
            }
            "go-trash" => self.go(trash_dir().join("files")),
            "sel-up" | "sel-down" => {
                let dir = match (self.view, &self.selected) {
                    (_, Some(s)) => s.parent().map(Path::to_path_buf).unwrap_or_else(|| self.current()),
                    _ => self.current(),
                };
                let Ok(list) = self.list(&dir) else { return };
                if list.is_empty() {
                    return;
                }
                let pos = self.selected.as_ref().and_then(|s| list.iter().position(|e| &e.path == s));
                let next = match (pos, a) {
                    (None, _) => 0,
                    (Some(p), "sel-up") => p.saturating_sub(1),
                    (Some(p), _) => (p + 1).min(list.len() - 1),
                };
                let e = list[next].clone();
                if self.view == View::Columns {
                    let ci = self.columns.iter().position(|c| *c == dir).unwrap_or(0);
                    self.select_in_column(ci, &e);
                } else {
                    self.selected = Some(e.path);
                }
                self.reveal = true;
            }
            "sel-right" if self.view == View::Columns => {
                if let Some(e) = self.selected_entry().filter(|e| e.kind == Kind::Folder) {
                    if let Ok(first) = self.list(&e.path).map(|v| v.first().cloned()) {
                        if let Some(f) = first {
                            let ci = self.columns.len() - 1;
                            self.select_in_column(ci, &f);
                        }
                    }
                }
            }
            "sel-left" if self.view == View::Columns => {
                // Volta a seleção para a pasta que contém o item (fecha a coluna à direita).
                if let Some(parent) = self.selected.as_ref().and_then(|s| s.parent()).map(Path::to_path_buf) {
                    if parent != self.base {
                        if let Some(k) = self.columns.iter().position(|c| *c == parent) {
                            self.columns.truncate(k + 1);
                            self.selected = Some(parent);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

impl App for Files {
    /// Preferências do Arquivos ou Opções de Visualização mudaram: vale na hora.
    fn config_changed(&mut self) {
        self.cfg = glove_config::Config::load().files;
        self.cache.clear();
    }

    fn window_closed(&mut self, id: u32) {
        if id == quicklook::QL_WIN {
            self.ql.open = false;
        }
        if id == new_folder::NEW_FOLDER_WIN {
            self.new_folder = None;
        }
    }

    fn ui(&mut self, ui: &mut Ui) {
        if ui.window_id() == quicklook::QL_WIN {
            self.quicklook_ui(ui);
            return;
        }
        if std::mem::take(&mut self.ql.start) && !self.ql.open {
            self.toggle_quicklook(ui);
        }
        if ui.window_id() == new_folder::NEW_FOLDER_WIN {
            self.new_folder_ui(ui);
            return;
        }
        self.keyboard(ui);
        // Folhas de texto sendo feitas: um quadro daqui a pouco para mostrá-las.
        if textpage::pending() {
            ui.wake_after(std::time::Duration::from_millis(80));
        }
        let title = display_name(&self.current());
        if title != self.last_title {
            ui.set_title(&title);
            self.last_title = title;
        }
        let (w, h) = (ui.c.w, ui.c.h);
        self.drop_target = None;
        // Pasta Rede: a busca roda numa thread; confere de novo daqui a pouco.
        if rede::is_rede(&self.current()) {
            ui.wake_after(std::time::Duration::from_millis(700));
        }
        // Item escolhido que saiu da pasta (movido por outro app ou pela mesa): some da escolha.
        if self.selected.as_ref().is_some_and(|p| !apps::is_virtual(p) && !smart::is_smart(p) && p.symlink_metadata().is_err()) {
            self.selected = None;
        }
        self.extra.retain(|p| apps::is_virtual(p) || p.symlink_metadata().is_ok());
        let dropped = ui.take_drop();
        self.dnd_hover = ui.drag_hovering() || dropped.is_some();
        self.sync_watches();
        // Colar vindo de outro app: o texto chega num quadro seguinte.
        if self.paste_wait.is_some()
            && let Some(t) = ui.take_paste()
            && let Some(dir) = self.paste_wait.take()
        {
            let srcs: Vec<PathBuf> = glove_ui::clipfiles::parse(&t).into_iter().filter(|p| p.symlink_metadata().is_ok()).collect();
            // What came from another computer only waits there: it moves.
            let mv = !srcs.is_empty() && srcs.iter().all(|p| p.starts_with(nearby::stage()));
            self.transfer(srcs, dir, mv);
        }
        self.guard_menus(ui);
        // O ícone da pasta no título (arrastável; Ctrl+clique mostra o caminho).
        let cur = self.current();
        ui.set_document((!apps::is_virtual(&cur) && !smart::is_smart(&cur) && !rede::is_rede(&cur)).then_some(cur.as_path()));
        // Sem barra de ferramentas (pílula do título): só o conteúdo, como no Tiger.
        let mut top = if self.bare { 0.0 } else { TOOLBAR_H };
        if !self.bare {
            self.toolbar(ui);
        }
        top += self.tab_bar(ui, top);
        let body_h = h - top - BOTTOM_H;
        // Metal em volta: a lateral e o conteúdo são painéis brancos encaixados (Tiger).
        // Só as faixas que aparecem (o metal é calculado pixel a pixel; o resto
        // fica embaixo dos painéis brancos).
        let metal = Theme::new(Variant::Metal);
        let (mt, mb) = (darken(metal.metal_bottom, 0.03), darken(metal.metal_bottom, 0.04));
        let sw = self.sidebar_w().min((w - 200.0).max(SIDEBAR_MIN));
        let side_w = if self.bare { 0.0 } else { sw };
        let x0 = if self.bare { PANE_M } else { sw + PANE_GAP / 2.0 };
        let strips: Vec<(f32, f32)> = if self.bare { vec![(0.0, PANE_M), (w - PANE_M, PANE_M)] } else { vec![(0.0, PANE_M), (sw - PANE_GAP / 2.0, PANE_GAP), (w - PANE_M, PANE_M)] };
        for (sx, sw) in strips {
            if ui.theme.modern {
                // Moderno: sem moldura; à esquerda o cinza da lateral, à direita o branco da lista.
                let c = if sx < x0 && !self.bare { rgba(240, 240, 242, 255) } else { Color::WHITE };
                ui.c.fill_rect(sx, top, sw, body_h, &solid(c));
            } else {
                ui.c.brushed_metal(sx, top, sw, body_h, mt, mb);
                ui.c.metal_sheen(sx, top, sw, body_h, w);
            }
        }
        if !ui.theme.modern {
            ui.c.brushed_metal(0.0, top + body_h - 1.0, w, 1.0, mb, mb);
        }
        let side_r = Rect::new(PANE_M, top, (side_w - PANE_M - PANE_GAP / 2.0).max(0.0), body_h - 1.0);
        if !self.bare {
            self.sidebar(ui, side_r);
        }
        let mut area = Rect::new(x0, top, w - x0 - PANE_M, body_h - 1.0);
        let pane_r = area;
        // Pasta de busca: faixa com o que se procura e Salvar (ou Apagar a busca salva).
        if smart::is_smart(&self.base) {
            area = self.search_bar(ui, area);
        }
        if !self.bare {
            self.sidebar_divider(ui, Rect::new(sw - PANE_GAP / 2.0 - 2.0, top, PANE_GAP + 4.0, body_h));
        }
        // Transições: em outra visão, cada item desliza de onde estava até o lugar novo;
        // em outra pasta, os itens novos crescem até o lugar deles.
        if self.view != self.last_view || std::mem::take(&mut self.morph_req) {
            self.last_view = self.view;
            self.last_base = self.base.clone();
            self.morph_from = self.spots.drain(..).map(|sp| (sp.entry.path.clone(), sp)).collect();
            self.morph_turn = true;
            self.morph.begin(std::time::Duration::from_millis(morph::MORPH_MS), 0.0);
        } else if self.base != self.last_base {
            let first = self.last_base.as_os_str().is_empty();
            self.last_base = self.base.clone();
            self.morph_from.clear();
            if !first {
                self.morph_turn = true;
                self.morph.begin(std::time::Duration::from_millis(morph::ENTER_MS), 0.0);
            }
        }
        self.morphing = self.morph.running();
        match self.view {
            View::Columns => self.columns_view(ui, area),
            View::List => self.list_view(ui, area),
            View::Icons => self.icons_view(ui, area),
        }
        if self.morph.running() {
            let k = self.morph.tick(ui);
            // Na Lista, o cabeçalho fica fora do movimento.
            let moving = if self.view == View::List { Rect::new(area.x, area.y + glove_ui::TABLE_HEADER_H, area.w, area.h - glove_ui::TABLE_HEADER_H) } else { area };
            morph::draw(ui, moving, &self.morph_from, &self.spots, k, &mut self.sprites);
        } else {
            if std::mem::take(&mut self.morph_turn) {
                self.sprites.transition_done();
            }
            self.morph.stop();
            self.morph_from.clear();
        }
        // Contorno dos painéis (no Moderno, só a linha entre a lateral e a lista).
        if ui.theme.modern {
            if !self.bare {
                ui.c.vline(x0 - 1.0, top, body_h, rgba(214, 214, 218, 255));
            }
        } else {
            for r in if self.bare { vec![pane_r] } else { vec![side_r, pane_r] } {
                ui.c.stroke(rrect(r.x - 0.5, r.y - 0.5, r.w + 1.0, r.h + 1.0, 0.0), &solid(rgba(120, 120, 126, 255)), 1.0);
            }
        }
        // Faixa de baixo em metal com o status (e o puxador de redimensionar).
        self.status(ui, h - BOTTOM_H);
        // O item sendo renomeado saiu da vista: desiste (as teclas voltam para a janela).
        if self.rename.is_some() && !std::mem::take(&mut self.rename_shown) {
            self.rename = None;
        }
        // Botão direito no vazio da área de itens: menu da pasta.
        if self.ctx.is_none() && ui.right_clicked(area) {
            self.ctx = Some((ui.pointer(), None));
            // The menu is the folder's: nothing chosen (its "Colar" goes into the folder in view).
            self.selected = None;
            self.extra.clear();
        }
        self.gear_menu(ui);
        self.context_menu(ui);
        self.job_panel(ui);
        self.goto_sheet(ui);
        self.drag_frame(ui);
        self.spring_folder(ui, dropped.is_some());
        if let Some((paths, at)) = dropped {
            if self.drop_in_place(&paths, at) {
                // Handled after the view was drawn: one more frame shows them in place.
                ui.redraw = true;
            } else {
                self.handle_drop(paths);
            }
        }
        self.save_zoom(ui);
        ui.set_enabled(self.ask.is_none() && self.ext_ask.is_none());
        self.ask_sheet(ui);
        self.ext_sheet(ui);
        self.quicklook_follow(ui);
        // Janela de metal do Tiger: cantos de baixo arredondados também.
        ui.c.clip_bottom_corners(6.0);
        // Teclado e menus são tratados no começo (em `keyboard`), antes de desenhar:
        // sem clique e sem nada que pegue teclas depois (renomear, menus, folhas), o
        // quadro já saiu certo e não precisa da segunda passada.
        let quiet = self.rename.is_none() && self.ctx.is_none() && !self.gear_open && self.goto.is_none() && self.ask.is_none() && self.drag.is_none() && self.message.is_none();
        if quiet && !ui.mouse_buttons_changed() {
            ui.settled();
        }
    }

    fn watch_fd(&self) -> Option<std::os::fd::RawFd> {
        (self.notify_fd >= 0).then_some(self.notify_fd)
    }

    /// Algo mudou numa pasta à vista: relê (o cache confere a data da pasta).
    fn fd_ready(&mut self) -> bool {
        let mut buf = [0u8; 4096];
        while unsafe { libc::read(self.notify_fd, buf.as_mut_ptr() as *mut _, buf.len()) } > 0 {}
        self.cache.clear();
        true
    }

    fn menus(&self) -> Vec<Menu> {
        let sel = self.selected.is_some();
        let labels: Vec<MenuItem> = std::iter::once(MenuItem::new("label:0", tr!("Nenhum"), "").enabled(sel))
            .chain((1..=7u8).map(|n| MenuItem::new(&format!("label:{n}"), &self.cfg.label_name(n), "").enabled(sel)))
            .collect();
        vec![
            Menu::app(vec![MenuItem::new("prefs", tr!("Preferências…"), "Ctrl+comma")]),
            Menu::new(
                tr!("Arquivo"),
                vec![
                    MenuItem::new("new-window", tr!("Nova janela"), "Ctrl+N"),
                    MenuItem::new("new-tab", tr!("Nova aba"), "Ctrl+T"),
                    MenuItem::new("new-folder", tr!("Nova pasta"), "Ctrl+Shift+N"),
                    MenuItem::new("open", tr!("Abrir"), "Ctrl+O").enabled(sel),
                    MenuItem::new("quicklook", tr!("Olhada Rápida"), "Ctrl+Y").enabled(sel),
                    MenuItem::Separator,
                    MenuItem::new("trash", tr!("Mover para a Lixeira"), "Ctrl+BackSpace").enabled(sel && !self.in_trash()),
                    MenuItem::new("put-back", tr!("Devolver"), "").enabled(sel && self.in_trash()),
                    MenuItem::Separator,
                    MenuItem::new("info", tr!("Obter Informações"), "Ctrl+I"),
                    MenuItem::new("rename", tr!("Renomear"), "F2").enabled(sel),
                    MenuItem::new("duplicate", tr!("Duplicar"), "Ctrl+D").enabled(sel && !self.in_trash()),
                    MenuItem::new("alias", tr!("Criar Atalho"), "Ctrl+L").enabled(sel && !self.in_trash()),
                    MenuItem::new("compress", &self.compress_label(), "").enabled(sel && !self.in_trash()),
                    MenuItem::submenu(tr!("Rótulo"), labels),
                    MenuItem::new("eject", tr!("Ejetar"), "Ctrl+E").enabled(self.mounts.1.iter().any(|m| self.selected.clone().unwrap_or_else(|| self.current()).starts_with(&m.path))),
                    MenuItem::new("empty-trash", tr!("Esvaziar Lixeira…"), "Ctrl+Shift+BackSpace"),
                    MenuItem::Separator,
                    MenuItem::new("next-tab", tr!("Próxima aba"), "Ctrl+Page_Down").enabled(self.tab_count() > 1),
                    MenuItem::new("prev-tab", tr!("Aba anterior"), "Ctrl+Page_Up").enabled(self.tab_count() > 1),
                    MenuItem::new("close", if self.tab_count() > 1 { tr!("Fechar aba") } else { tr!("Fechar janela") }, "Ctrl+W"),
                ],
            ),
            Menu::new(
                tr!("Editar"),
                vec![
                    MenuItem::new("cut", tr!("Recortar"), "Ctrl+X").enabled(sel),
                    MenuItem::new("copy", tr!("Copiar"), "Ctrl+C").enabled(sel),
                    MenuItem::new("paste", tr!("Colar"), "Ctrl+V"),
                ],
            ),
            Menu::new(
                tr!("Visualizar"),
                vec![
                    MenuItem::new("view-icons", tr!("como Ícones"), "Ctrl+1").checked(self.view == View::Icons),
                    MenuItem::new("view-list", tr!("como Lista"), "Ctrl+2").checked(self.view == View::List),
                    MenuItem::new("view-columns", tr!("como Colunas"), "Ctrl+3").checked(self.view == View::Columns),
                    MenuItem::Separator,
                    MenuItem::new("cleanup", tr!("Limpar"), "").enabled(self.view == View::Icons),
                    MenuItem::new("zoom-in", tr!("Aumentar Ícones"), "Ctrl+plus").enabled(self.view == View::Icons && self.cfg.icon_size < ICON_MAX),
                    MenuItem::new("zoom-out", tr!("Diminuir Ícones"), "Ctrl+minus").enabled(self.view == View::Icons && self.cfg.icon_size > ICON_MIN),
                    MenuItem::Separator,
                    MenuItem::new("hidden", tr!("Mostrar arquivos ocultos"), "Ctrl+H").checked(self.hidden),
                    MenuItem::new("toggle-toolbar", if self.bare { tr!("Mostrar Barra de Ferramentas") } else { tr!("Ocultar Barra de Ferramentas") }, "Ctrl+Alt+T"),
                    MenuItem::new("view-options", tr!("Mostrar Opções de Visualização"), "Ctrl+J"),
                ],
            ),
            Menu::new(
                tr!("Ir"),
                vec![
                    MenuItem::new("back", tr!("Voltar"), "Ctrl+bracketleft").enabled(!self.back.is_empty()),
                    MenuItem::new("forward", tr!("Avançar"), "Ctrl+bracketright").enabled(!self.forward.is_empty()),
                    MenuItem::new("up", tr!("Pasta acima"), "Ctrl+Up"),
                    MenuItem::Separator,
                    MenuItem::new("go-computer", tr!("Computador"), "Ctrl+Shift+C"),
                    MenuItem::new("go-home", tr!("Início"), "Ctrl+Shift+H"),
                    MenuItem::new("go-desktop", tr!("Mesa"), "Ctrl+Shift+D"),
                    MenuItem::new("go-apps", tr!("Aplicativos"), "Ctrl+Shift+A"),
                    MenuItem::new("go-utils", tr!("Utilitários"), "Ctrl+Shift+U"),
                    MenuItem::new("go-documents", tr!("Documentos"), "Ctrl+Shift+O"),
                    MenuItem::new("go-downloads", tr!("Downloads"), "Ctrl+Shift+L"),
                    MenuItem::new("go-pictures", tr!("Imagens"), ""),
                    MenuItem::new("go-trash", tr!("Lixeira"), ""),
                    MenuItem::new("go-network", tr!("Rede"), "Ctrl+Shift+K"),
                    MenuItem::Separator,
                    MenuItem::new("connect", tr!("Conectar ao Servidor…"), "Ctrl+K"),
                    MenuItem::Separator,
                    if self.recent.len() > 1 {
                        MenuItem::submenu(tr!("Pastas Recentes"), self.recent.iter().enumerate().skip(1).map(|(i, p)| MenuItem::new(&format!("recent:{i}"), &display_name(p), "")).collect())
                    } else {
                        MenuItem::submenu(tr!("Pastas Recentes"), Vec::new()).enabled(false)
                    },
                    MenuItem::Separator,
                    MenuItem::new("go-folder", tr!("Ir para a Pasta…"), "Ctrl+Shift+G"),
                ],
            ),
        ]
    }
}

pub fn main() {
    // "Open With" lists the Glove apps of this version (without waiting for a new session).
    glove_config::register_file_apps_here();
    let args: Vec<String> = std::env::args().collect();
    if let Some(p) = args.iter().position(|a| a == "--install" || a == "--appimage").and_then(|i| args.get(i + 1)) {
        installer::main(PathBuf::from(p));
        return;
    }
    if let Some(p) = args.iter().position(|a| a == "--uninstall").and_then(|i| args.get(i + 1)) {
        uninstall::main(PathBuf::from(p));
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--info") {
        let Some(p) = args.get(i + 1).map(PathBuf::from).filter(|p| std::fs::symlink_metadata(p).is_ok()) else { return };
        let opts = WindowOptions { title: tr!("Informações").into(), app_id: "glove.Files".into(), size: (300, 360), fixed: true, min_size: None };
        if let Err(e) = run(opts, info::Info::new(p)) {
            eprintln!("glove-files: {e}");
        }
        return;
    }
    // Pedidos da mesa (o compositor desenha a mesa e chama o Arquivos para o resto).
    match args.get(1).map(String::as_str) {
        Some("--open") => return mesa::open_paths(&args[2..].iter().map(PathBuf::from).collect::<Vec<_>>()),
        Some("--transfer") if args.len() > 4 => {
            return mesa::transfer(args[2] == "move", PathBuf::from(&args[3]), args[4..].iter().map(PathBuf::from).collect());
        }
        Some("--desktop-view-options") => return mesa::view_options(),
        Some("--view-options") => return preferencias::view_options(),
        Some("--preferences") => return preferencias::preferences(),
        Some("--connect") => return rede::connect_window(args.get(2).filter(|a| !a.starts_with("--")).cloned(), args.iter().any(|a| a == "--now")),
        Some("--eject") if args.len() > 2 => return mesa::eject(PathBuf::from(&args[2])),
        Some("--eject-warning") if args.len() > 2 => return mesa::eject_warning(args[2].clone()),
        Some("--duplicate") => return mesa::duplicate(args[2..].iter().map(PathBuf::from).collect()),
        Some("--trash") => {
            for p in &args[2..] {
                if let Err(e) = move_to_trash(Path::new(p)) {
                    eprintln!("glove-files: {p}: {e}");
                }
            }
            return;
        }
        Some("--delete") if args.len() > 2 => {
            let paths: Vec<PathBuf> = args[2..].iter().map(PathBuf::from).filter(|p| p.symlink_metadata().is_ok()).collect();
            if paths.is_empty() {
                return;
            }
            let opts = WindowOptions { title: tr!("Apagar Imediatamente").into(), app_id: "glove.Files".into(), size: (440, 130), fixed: true, min_size: None };
            if let Err(e) = run(opts, DeleteNow { paths, error: None }) {
                eprintln!("glove-files: {e}");
            }
            return;
        }
        _ => {}
    }
    if args.iter().any(|a| a == "--empty-trash") {
        let count = std::fs::read_dir(trash_dir().join("files")).map(|d| d.count()).unwrap_or(0);
        if count == 0 {
            return;
        }
        // Preferências ▸ Avançado sem o aviso: esvazia direto.
        if !glove_config::Config::load().files.warn_empty_trash {
            if let Err(e) = empty_trash() {
                eprintln!("glove-files: {e}");
            }
            return;
        }
        let opts = WindowOptions { title: tr!("Esvaziar Lixeira").into(), app_id: "glove.Files".into(), size: (440, 130), fixed: true, min_size: None };
        if let Err(e) = run(opts, EmptyTrash { count, error: None }) {
            eprintln!("glove-files: {e}");
        }
        return;
    }
    // "--show ARQUIVO" (Mostrar na pasta, do Firefox e outros, pelo FileManager1): a
    // pasta dele, com ele já escolhido.
    let show = args.iter().position(|a| a == "--show").and_then(|i| args.get(i + 1)).map(PathBuf::from).filter(|p| std::fs::symlink_metadata(p).is_ok());
    let start = match &show {
        Some(p) if !p.is_dir() => p.parent().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/")),
        Some(p) => p.clone(),
        None => std::env::args_os().nth(1).map(PathBuf::from).filter(|p| p.is_dir() || rede::is_rede(p)).unwrap_or_else(|| glove_config::Config::load().files.new_window_dir()),
    };
    let opts = WindowOptions { title: display_name(&start), app_id: "glove.Files".into(), size: (860, 480), fixed: false, min_size: None };
    let mut files = Files::new(start);
    if let Some(p) = show.filter(|p| !p.is_dir()) {
        files.selected = Some(p);
        // "--show FILE --quicklook": the Quick Look of the file, over its folder.
        files.ql.start = args.iter().any(|a| a == "--quicklook");
    }
    if let Err(e) = run(opts, files) {
        eprintln!("glove-files: {e}");
    }
}

/// Onde abre o submenu numa janela de largura `w`: à direita do menu, ou à esquerda
/// dele quando à direita não cabe (e à esquerda cabe).
fn sub_x_in(w: f32, mr: Rect) -> f32 {
    let mw = 220.0;
    if mr.x + mr.w - 4.0 + mw <= w - 4.0 || mr.x - mw + 4.0 < 0.0 { mr.x + mr.w - 4.0 } else { mr.x - mw + 4.0 }
}

/// Where the name ends and the extension starts (in bytes), for the rename selection:
/// "foto.final.png" → "foto.final"; folders, hidden files without another dot and names
/// without an extension are selected whole.
fn name_without_extension(name: &str, folder: bool) -> usize {
    if folder {
        return name.len();
    }
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => i,
        _ => name.len(),
    }
}

/// Tira do cache as pastas que não estão na tela (`keep`).
fn trim_listing<V>(cache: &mut HashMap<PathBuf, V>, keep: impl Fn(&Path) -> bool) {
    cache.retain(|p, _| keep(p));
}

/// Quantos dos `n` itens de uma pasta aparecem com a cascata em `k` (0 a 1).
fn cascade_count(n: usize, k: f32) -> usize {
    ((n as f32 * k.clamp(0.0, 1.0)).ceil() as usize).min(n)
}

#[cfg(test)]
mod cascade_tests {
    use super::cascade_count;

    #[test]
    fn grows_with_the_progress() {
        assert_eq!(cascade_count(10, 0.0), 0);
        assert_eq!(cascade_count(10, 0.05), 1);
        assert_eq!(cascade_count(10, 0.5), 5);
        assert_eq!(cascade_count(10, 1.0), 10);
        assert_eq!(cascade_count(0, 0.7), 0);
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    #[test]
    fn so_as_pastas_da_tela_ficam() {
        let mut cache: HashMap<PathBuf, u32> = (0..200).map(|i| (PathBuf::from(format!("/fotos/{i}")), i)).collect();
        let tela = [PathBuf::from("/fotos/3"), PathBuf::from("/fotos/150")];
        trim_listing(&mut cache, |p| tela.iter().any(|t| t == p));
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get(Path::new("/fotos/150")), Some(&150));
    }
}

#[cfg(test)]
mod rename_tests {
    #[test]
    fn selecao_sem_extensao() {
        use super::name_without_extension as n;
        assert_eq!(n("foto.final.png", false), 10);
        assert_eq!(n("LEIAME", false), 6);
        assert_eq!(n(".bashrc", false), 7);
        assert_eq!(n("ponto.", false), 6);
        assert_eq!(n("pasta.app", true), 9);
        assert_eq!(n("vídeo.mp4", false), "vídeo".len());
    }
}

#[cfg(test)]
mod submenu_tests {
    use glove_ui::Rect;

    #[test]
    fn submenu_vira_para_a_esquerda_na_borda() {
        // Espaço à direita: abre à direita, encostado no menu.
        assert_eq!(super::sub_x_in(1000.0, Rect::new(100.0, 50.0, 220.0, 300.0)), 316.0);
        // Perto da borda direita: abre à esquerda do menu, sem cobri-lo.
        let x = super::sub_x_in(700.0, Rect::new(450.0, 50.0, 220.0, 300.0));
        assert_eq!(x, 234.0);
        assert!(x + 220.0 <= 450.0 + 4.0);
        // Janela estreita demais para os dois lados: fica à direita (e o menu_rect ajusta).
        assert_eq!(super::sub_x_in(300.0, Rect::new(50.0, 50.0, 220.0, 300.0)), 266.0);
    }
}

#[cfg(test)]
mod lixeira_tests {
    use super::*;

    #[test]
    fn devolver_e_esvaziar() {
        let root = std::env::temp_dir().join(format!("glove-lixeira-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let t = root.join("Trash");
        std::fs::create_dir_all(t.join("files")).unwrap();
        std::fs::create_dir_all(t.join("info")).unwrap();
        // Um item que veio de "pasta com espaço/nota.txt" (Path codificado como URL).
        std::fs::write(t.join("files/nota.txt"), "oi").unwrap();
        let orig = root.join("pasta com espaço/nota.txt");
        let encoded = orig.to_string_lossy().replace(' ', "%20").replace('ç', "%C3%A7");
        std::fs::write(t.join("info/nota.txt.trashinfo"), format!("[Trash Info]\nPath={encoded}\nDeletionDate=2026-01-01T00:00:00\n")).unwrap();
        let dest = put_back_in(&t, &t.join("files/nota.txt")).unwrap();
        assert_eq!(dest, orig);
        assert!(orig.is_file() && !t.join("info/nota.txt.trashinfo").exists());
        // Destino ocupado: recusa.
        std::fs::write(t.join("files/nota.txt"), "de novo").unwrap();
        std::fs::write(t.join("info/nota.txt.trashinfo"), format!("[Trash Info]\nPath={}\n", orig.display())).unwrap();
        assert!(put_back_in(&t, &t.join("files/nota.txt")).is_err());
        // Esvaziar apaga itens e registros (pastas também).
        std::fs::create_dir_all(t.join("files/pasta/sub")).unwrap();
        empty_trash_in(&t).unwrap();
        assert_eq!(std::fs::read_dir(t.join("files")).unwrap().count(), 0);
        assert_eq!(std::fs::read_dir(t.join("info")).unwrap().count(), 0);
        std::fs::remove_dir_all(&root).unwrap();
    }
}

// The folders in view are watched with Linux's inotify; elsewhere there is no watch yet
// (-1: nothing is watched, the folders refresh as before the watch existed).
#[cfg(target_os = "linux")]
fn notify_init() -> i32 {
    unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) }
}

#[cfg(target_os = "linux")]
fn notify_add(fd: i32, path: &std::ffi::CStr) -> i32 {
    let mask = libc::IN_CREATE | libc::IN_DELETE | libc::IN_MOVED_FROM | libc::IN_MOVED_TO | libc::IN_CLOSE_WRITE | libc::IN_ATTRIB;
    unsafe { libc::inotify_add_watch(fd, path.as_ptr(), mask) }
}

#[cfg(target_os = "linux")]
fn notify_remove(fd: i32, wd: i32) {
    unsafe { libc::inotify_rm_watch(fd, wd) };
}

#[cfg(not(target_os = "linux"))]
fn notify_init() -> i32 {
    -1
}

#[cfg(not(target_os = "linux"))]
fn notify_add(_fd: i32, _path: &std::ffi::CStr) -> i32 {
    -1
}

#[cfg(not(target_os = "linux"))]
fn notify_remove(_fd: i32, _wd: i32) {}
