//! Grade de apps ("Todos os Apps"): todos os apps instalados em tela cheia, em
//! páginas, sobre o papel de parede desfocado (o Dock continua na frente; a barra
//! de menu, as janelas e os ícones da mesa somem). Abre pelo Dock, pela tecla (F4
//! por padrão) ou por um canto ativo.
//!
//! - Digitar já filtra; as setas escolhem, Enter abre, Esc fecha (ou sai da pasta).
//! - A roda do mouse e Page Up/Down trocam de página. Clicar fora dos ícones fecha.
//! - Pastas: clicar abre uma faixa de tecido escuro embaixo da linha da pasta (a
//!   grade se abre em duas, com um bico apontando para a pasta); o nome, no canto
//!   da faixa, muda com um clique.
//! - Modo de edição: segurar um ícone (ou arrastá-lo) faz todos balançarem.
//!   Arrastar muda a ordem e, na borda, passa de página; soltar um app sobre outro
//!   (parando um instante em cima) cria uma pasta, e sobre uma pasta põe o app nela;
//!   arrastar para fora da faixa tira o app da pasta (a pasta vazia some). Esc ou
//!   um clique no vazio sai do modo. A arrumação fica em `~/.config/glove/all-apps.json`.
//!
//! Desenho: o campo e a grade são duas texturas (a do campo é pequena, para o
//! cursor piscar sem redesenhar os ícones). Cada ícone com o nome vira uma imagem
//! guardada; a grade só as compõe (girando um pouco no modo de edição), então o
//! balanço custa pouco.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use glove_config::tr;
use glove_paint::tiny_skia::{self, FilterQuality, PathBuilder, Pixmap, PixmapPaint, Transform};
use glove_paint::{draw::*, font::Fonts, icons};
use smithay::{
    reexports::calloop::timer::{TimeoutAction, Timer},
    utils::{Logical, Point, Rectangle},
};

use crate::{
    search::{normalize, score, App},
    shell::{to_tex, Tex},
    state::Glove,
};

const FADE: f32 = 0.18;
/// Troca de página: as duas páginas deslizam de lado (segundos).
/// Duração do deslize entre páginas (segundos; quase nada com "Reduzir efeitos").
fn slide() -> f32 {
    glove_config::anim(std::time::Duration::from_millis(320)).as_secs_f32()
}
const FIELD_W: f32 = 240.0;
const FIELD_H: f32 = 26.0;
const DOTS_H: f32 = 34.0;
/// The grid of a page: at most 7 columns by 5 rows (as the Launchpad); more items make
/// another page.
pub const COLS: usize = 7;
pub const ROWS: usize = 5;
/// An open folder shows at most 3 rows of 7 per page; more apps make pages of the folder.
pub const FOLDER_ROWS: usize = 3;
pub const FOLDER_PER: usize = COLS * FOLDER_ROWS;
/// The row of dots of a folder with pages, at the bottom of its band.
const FOLDER_DOTS_H: f32 = 22.0;
/// Dragging the page: past this share of the width (or this speed, points per ms), the
/// grid goes to the next page when let go.
const SWIPE_SHARE: f32 = 0.15;
const SWIPE_SPEED: f32 = 0.6;
/// Dragging past the first or the last page, the page gives only this much.
const SWIPE_EDGE: f32 = 0.3;
/// Time (ms) for drawing tiles: per frame while the grid is open, and per step (every
/// `PREWARM_EVERY`) while it is closed and gets them ready after login.
const OPEN_BUDGET_MS: f32 = 6.0;
/// Time a frame gives to readying the textures of the pages beside the one shown.
const EXTRA_BUDGET_MS: f32 = 1.0;
const PREWARM_BUDGET_MS: f32 = 4.0;
const PREWARM_EVERY: Duration = Duration::from_millis(8);
/// Quantos ícones pequenos aparecem no quadro de uma pasta.
const FOLDER_PEEK: usize = 9;
/// Closed, the grid keeps its pictures (the tiles, the blurred background) this long:
/// opening it again soon does not draw everything again on the CPU (up to ~165 ms in one
/// frame). After it, the memory is let go.
const KEEP_CLOSED: Duration = Duration::from_secs(60);
/// Segurar o ícone este tempo: modo de edição.
const HOLD: Duration = Duration::from_millis(500);
/// Andar isto (pontos) com o botão apertado: começa a arrastar.
const DRAG_START: f32 = 6.0;
/// Parado sobre um lugar: abre espaço; sobre um ícone: vai virar pasta; na borda: vira a página.
const DWELL_MOVE: Duration = Duration::from_millis(160);
const DWELL_MERGE: Duration = Duration::from_millis(450);
const DWELL_EDGE: Duration = Duration::from_millis(650);
/// Faixa da pasta: altura do título e a margem de baixo.
const BAND_TITLE: f32 = 36.0;
const BAND_PAD: f32 = 12.0;
/// A faixa abre ou fecha neste tempo (s).
const FOLD: f32 = 0.22;
/// Quadros por segundo no modo de edição e nas animações (~30).
const TICK: Duration = Duration::from_millis(33);
/// The file with the arrangement, in the configuration folder of Glove.
const FILE: &str = "all-apps.json";
/// Its name up to Glove 0.15.1.
const OLD_FILE: &str = "grade.json";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GradeKey {
    Char(char),
    Backspace,
    Enter,
    Escape,
    /// Setas: (colunas, linhas).
    Move(i32, i32),
    Page(i32),
}

/// Uma pasta: nome (None = o padrão), se é a dos utilitários (que recebe os
/// utilitários novos) e os apps, na ordem.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Folder {
    id: u64,
    name: Option<String>,
    utilities: bool,
    apps: Vec<usize>,
}

impl Folder {
    fn label(&self) -> String {
        match &self.name {
            Some(n) => n.clone(),
            None if self.utilities => tr!("Utilitários").to_string(),
            None => tr!("Nova Pasta").to_string(),
        }
    }
}

/// Um lugar da grade: um app ou uma pasta.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Entry {
    App(usize),
    Folder(Folder),
}

impl Entry {
    fn item(&self) -> Item {
        match self {
            Entry::App(a) => Item::App(*a),
            Entry::Folder(f) => Item::Folder(f.id),
        }
    }
}

/// O que um ladrilho mostra (a pasta pelo número dela, que não muda ao arrumar).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Item {
    App(usize),
    Folder(u64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    /// Índice na lista da grade.
    Main(usize),
    /// Índice na pasta aberta.
    Band(usize),
    /// O nome da pasta aberta.
    Title,
    /// A faixa, fora dos ícones.
    BandEmpty,
    /// The background (no item): let go without moving, it closes; dragged, the page moves.
    Empty,
}

/// The page dragged by the mouse: where the button went down, the last place and time,
/// the speed (points per ms) and whether it is the open folder's pages.
struct Swipe {
    x0: f32,
    last: (f32, Instant),
    speed: f32,
    folder: bool,
}

struct Press {
    at: (f32, f32),
    hit: Hit,
    serial: u64,
    moved: bool,
    /// Virou modo de edição por segurar: soltar não abre nada.
    held: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Origin {
    Main(usize),
    Folder(u64, usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Cand {
    /// Abrir espaço neste lugar (índice da lista com o espaço).
    Move(usize),
    /// Juntar com o item deste índice (da lista sem o arrastado).
    Merge(usize),
}

struct Drag {
    entry: Entry,
    origin: Origin,
    /// Dentro da faixa da pasta aberta.
    in_folder: bool,
    pos: (f32, f32),
    /// Onde o ladrilho foi pego (relativo ao canto dele).
    grab: (f32, f32),
    /// Onde ele entra (índice na lista sem ele).
    gap: usize,
    cand: Option<(Cand, Instant)>,
    merge: Option<usize>,
    edge: Option<(i32, Instant)>,
}

#[derive(Default)]
pub struct Grade {
    /// The Trash at the top while an app that can be uninstalled is dragged: its texture
    /// (with the key: under the pointer, scale) and whether the pointer is over it.
    pub trash_tex: Option<((bool, u32), Tex)>,
    trash_hot: bool,
    pub open: bool,
    pub alpha: f32,
    anim: Option<(f32, f32, Instant)>,
    pub query: String,
    pub page: usize,
    /// Escolhido pelo teclado ou pelo mouse: índice na pasta aberta ou na grade.
    pub selected: Option<usize>,
    apps: Vec<App>,
    top: Vec<Entry>,
    next_id: u64,
    /// Pasta aberta, quanto a faixa abriu (0 a 1) e a animação; fechando.
    folder: Option<u64>,
    fold: f32,
    fold_anim: Option<(f32, f32, Instant)>,
    closing: bool,
    edit: bool,
    edit_since: Option<Instant>,
    press: Option<Press>,
    press_gen: u64,
    drag: Option<Drag>,
    /// Renomeando a pasta aberta: o texto e se o próximo caractere troca tudo.
    rename: Option<(String, bool)>,
    opened: Option<Instant>,
    /// When it finished closing (its pictures go after `KEEP_CLOSED`).
    closed_at: Option<Instant>,
    /// The installed apps read last (in a thread: see `grade_preload`), for the next opening.
    apps_ready: Option<Vec<App>>,
    /// A reading of the apps under way.
    apps_loading: Option<std::sync::mpsc::Receiver<Vec<App>>>,
    timer_gen: u64,
    ticking: bool,
    /// Rolagem acumulada e quando chegou a última; quando virou a página.
    scroll: (f64, Option<Instant>),
    flipped: Option<Instant>,
    /// Ícone + nome de cada item, prontos para compor (com a chave do conteúdo).
    /// Each tile's key and, painted on the CPU, its picture: only when the grid is drawn
    /// on the CPU (renaming, an empty search, the folder without the GPU) or the pieces are
    /// not recorded for the GPU; else the GPU tile is recorded straight (`tile_gpu`).
    tiles: HashMap<Item, (u64, Option<Canvas>)>,
    tiles_base: u64,
    /// Posição desenhada de cada item (desliza até o lugar no modo de edição).
    pos: HashMap<Item, (f32, f32)>,
    easing: bool,
    last_frame: Option<Instant>,
    /// Muda a cada arrumação (para refazer a grade).
    ver: u64,
    pub bg: Option<((i32, i32, u64), Tex)>,
    /// The background waited one round for the wallpaper to be on the GPU.
    pub bg_waited: bool,
    pub field_tex: Option<(u64, Tex)>,
    /// The message of a search with nothing found (over the grid).
    pub grid_tex: Option<(u64, Tex)>,
    /// The field of the folder being renamed (a piece of its own, over the band's layers).
    pub rename_tex: Option<(u64, Tex)>,
    /// Bolinhas das páginas (paradas enquanto as páginas deslizam).
    pub dots_tex: Option<(u64, Tex)>,
    /// The dots of the pages of the open folder, at the bottom of its band.
    pub fdots_tex: Option<(u64, Tex)>,
    /// Where the page is (points; positive = moved to the right): it follows the mouse
    /// while the page is dragged, and goes back to 0 after a change of page (`view_anim`:
    /// from where, since when). The page beside shows at ± the width.
    view: f32,
    view_anim: Option<(f32, Instant)>,
    /// The page of the open folder and where it is (the same, inside the band).
    pub fpage: usize,
    fview: f32,
    fview_anim: Option<(f32, Instant)>,
    /// The page being dragged by the mouse.
    swipe: Option<Swipe>,
    /// Getting the tiles ready while closed (after login): the timer is running.
    prewarming: bool,
    /// The prewarming has page 1 and the background ready (the session's splash waits for
    /// it: see `grade_preload_ready`).
    page1_ready: bool,
    /// The selection highlight (a rounded light square), and where it goes this frame.
    highlight_tex: Option<(u64, Tex)>,
    highlight_at: Option<(f32, f32)>,
    /// The apps of the open folder's page, on the GPU: the tile, its texture's corner, the
    /// part of its height shown (start, height; None = whole) and the opacity.
    band_parts: Vec<(Item, (f32, f32), Option<(f32, f32)>, f32)>,
    /// The tiles of the page under the band (dimmed, moved up and down), drawn behind it.
    back_parts: Vec<(Item, (f32, f32), Option<(f32, f32)>, f32)>,
    /// Pasta abrindo ou fechando: as camadas prontas, que a GPU só move, recorta e
    /// esmaece a cada quadro (sem redesenhar a grade inteira).
    pub fold_gpu: Option<FoldGpu>,
    /// O quadro de agora usa as camadas (e não os ladrilhos soltos).
    pub fold_gpu_on: bool,
    /// Edit mode on the GPU: each tile is a texture of its own (with a transparent margin,
    /// so it can turn without being cut), sent once; the GPU turns them every frame. The
    /// whole grid used to be drawn again on the CPU for each frame, which an older laptop
    /// processor (i5-4200U) could not do in time.
    tile_gpu: HashMap<Item, (u64, Tex)>,
    /// The frame now uses `jiggle` (the tiles of the page as textures of their own).
    pub jiggle_on: bool,
    /// What to draw, front first: the tile, the top-left corner of its texture (logical
    /// points on the screen), the angle in degrees, the zoom and the opacity.
    jiggle: Vec<(Item, (f32, f32), f32, f32, f32)>,
    /// The glass frame under an app that is about to become a folder, and its position.
    merge_tex: Option<(u64, Tex)>,
    merge_at_pos: Option<(f32, f32)>,
}

/// The transparent margin around a tile texture of the edit mode (logical points): room
/// for the turn (±1.8°) and for the 12% growth of the dragged tile.
fn tile_margin(l: &Layout) -> f32 {
    (l.tile_w.max(l.tile_h) * 0.1).ceil()
}

/// As camadas da animação da pasta (posições na tela, em pontos lógicos).
pub struct FoldGpu {
    key: u64,
    /// A página sem a pasta aberta, no lugar de sempre (cobre `Layout::tex`). None: the
    /// page's tiles go as tiles of their own (see `grade_build_band_parts`).
    pub rest: Option<Tex>,
    /// A pasta aberta (fica acesa) e onde ela está, antes de subir.
    pub tile: Option<(Tex, (f32, f32))>,
    /// A faixa aberta de todo: o tecido com o bico (11 pontos acima do topo), o nome e os
    /// apps. Aparece de cima para baixo, recortada na altura do quadro.
    pub body: Tex,
    /// A sombra e a linha da borda de baixo da faixa (acompanham a borda).
    pub bottom: Tex,
    /// O brilho (o mesmo da faixa), esticado a cada quadro.
    pub glow: Tex,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FoldPart {
    Rest,
    Tile,
    Body,
    Bottom,
    Glow,
    /// The field of a folder being renamed (in front of all).
    Title,
}

/// Altura do bico da faixa (acima do topo dela).
pub const NOTCH: f32 = 11.0;

/// Tamanhos e posições, a partir da área livre (sem o Dock), em pontos lógicos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub cols: usize,
    pub rows: usize,
    pub tile_w: f32,
    pub tile_h: f32,
    pub icon: f32,
    /// Canto da grade (na tela).
    pub x: f32,
    pub y: f32,
    pub field_x: f32,
    pub field_y: f32,
    /// A textura da grade (na tela): x, y, largura, altura.
    pub tex: (f32, f32, f32, f32),
}

impl Layout {
    pub fn new(area: Rectangle<i32, Logical>) -> Self {
        let (ax, ay, aw, ah) = (area.loc.x as f32, area.loc.y as f32, area.size.w as f32, area.size.h as f32);
        let field_y = ay + 22.0;
        let tex_y = (field_y + FIELD_H + 8.0).round();
        let top = field_y + FIELD_H + 34.0;
        let bottom = ay + ah;
        // Always 7 by 5: the tiles share the free space, and the icons grow with them.
        let (cols, rows) = (COLS, ROWS);
        let margin = (aw * 0.06).max(40.0);
        let tile_w = ((aw - 2.0 * margin) / cols as f32).floor().max(80.0);
        let tile_h = ((bottom - top - DOTS_H - 20.0) / rows as f32).floor().max(94.0);
        let icon = ((tile_w * 0.62).min(tile_h - 46.0).clamp(48.0, 128.0) / 2.0).floor() * 2.0;
        let x = (ax + (aw - cols as f32 * tile_w) / 2.0).round();
        // A grade fica no meio do espaço que sobra embaixo do campo.
        let free = bottom - top - DOTS_H - 10.0 - rows as f32 * tile_h;
        let y = (top + (free / 2.0).max(0.0)).round();
        Self { cols, rows, tile_w, tile_h, icon, x, y, field_x: (ax + (aw - FIELD_W) / 2.0).round(), field_y, tex: (ax, tex_y, aw, (bottom - tex_y).max(1.0)) }
    }

    pub fn per_page(&self) -> usize {
        self.cols * self.rows
    }

    fn slot_pos(&self, s: usize) -> (f32, f32) {
        (self.x + (s % self.cols) as f32 * self.tile_w, self.y + (s / self.cols) as f32 * self.tile_h)
    }

    /// Centro do ícone de um ladrilho que começa em (x, y).
    fn icon_center(&self, x: f32, y: f32) -> (f32, f32) {
        (x + self.tile_w / 2.0, y + 10.0 + self.icon / 2.0)
    }

    /// Ladrilho da página sob o ponto (coordenadas da tela).
    pub fn tile_at(&self, px: f32, py: f32) -> Option<usize> {
        let (x, y) = (px - self.x, py - self.y);
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let (c, r) = ((x / self.tile_w) as usize, (y / self.tile_h) as usize);
        (c < self.cols && r < self.rows).then_some(r * self.cols + c)
    }

    fn dots_y(&self) -> f32 {
        self.y + self.rows as f32 * self.tile_h + DOTS_H / 2.0
    }

    /// Bolinha de página sob o ponto.
    pub fn dot_at(&self, px: f32, py: f32, pages: usize) -> Option<usize> {
        if pages < 2 || (py - self.dots_y()).abs() > 9.0 {
            return None;
        }
        let x0 = self.x + self.cols as f32 * self.tile_w / 2.0 - (pages as f32 - 1.0) * 9.0;
        (0..pages).find(|&i| (px - (x0 + i as f32 * 18.0)).abs() <= 8.0)
    }
}

/// A faixa da pasta aberta (na tela, já com o quanto abriu).
#[derive(Clone, Copy, Debug)]
struct Band {
    top: f32,
    h: f32,
    full_h: f32,
    /// Quanto a parte de cima sobe (quando a faixa não cabe embaixo).
    up: f32,
    /// Onde a grade se abre (antes de subir).
    split: f32,
    notch_x: f32,
    /// Rows of apps shown (at most `FOLDER_ROWS`) and pages of the folder.
    rows: usize,
    pages: usize,
}

impl Band {
    fn shift(&self, y: f32) -> f32 {
        if y < self.split { y - self.up } else { y + self.h - self.up }
    }
}

/// O que está na tela: os lugares da página (None = o espaço do arrastado) e os da faixa.
struct Slots {
    main: Vec<(Option<Item>, f32, f32)>,
    band: Vec<(Option<usize>, f32, f32)>,
    band_geo: Option<Band>,
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Fast at first, braking at the end (the pages, as on the Launchpad).
fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

fn in_tile(l: &Layout, x: f32, y: f32, tx: f32, ty: f32) -> bool {
    x >= tx && x < tx + l.tile_w && y >= ty && y < ty + l.tile_h
}

fn app_key(a: &App) -> String {
    a.glove_id.clone().unwrap_or_else(|| format!("exec:{}", a.exec))
}

/// A arrumação: a guardada (sem os apps que saíram) mais os apps novos; sem nada
/// guardado, a pasta Utilitários e os outros apps em ordem alfabética. Utilitário
/// novo vai para a pasta dos utilitários.
fn arrange(apps: &[App], saved: Option<&serde_json::Value>, next_id: &mut u64) -> Vec<Entry> {
    let mut id = || {
        *next_id += 1;
        *next_id
    };
    let index: HashMap<String, usize> = apps.iter().enumerate().map(|(i, a)| (app_key(a), i)).collect();
    let mut used = vec![false; apps.len()];
    let mut take = |k: &str| index.get(k).copied().filter(|&i| !std::mem::replace(&mut used[i], true));
    let mut out = Vec::new();
    match saved.and_then(|v| v.get("items")).and_then(|v| v.as_array()) {
        Some(list) => {
            for it in list {
                if let Some(i) = it.as_str().and_then(&mut take) {
                    out.push(Entry::App(i));
                } else if let Some(keys) = it.get("apps").and_then(|v| v.as_array()) {
                    let name = it.get("name").and_then(|v| v.as_str()).map(String::from);
                    let utilities = it.get("utilities").and_then(|v| v.as_bool()).unwrap_or(false);
                    let apps = keys.iter().filter_map(|k| k.as_str()).filter_map(&mut take).collect();
                    out.push(Entry::Folder(Folder { id: id(), name, utilities, apps }));
                }
            }
        }
        None if apps.iter().any(|a| a.utility) => out.push(Entry::Folder(Folder { id: id(), name: None, utilities: true, apps: Vec::new() })),
        None => {}
    }
    for (i, a) in apps.iter().enumerate() {
        if take(&app_key(a)).is_none() {
            continue;
        }
        let home = if a.utility {
            out.iter_mut().find_map(|e| match e {
                Entry::Folder(f) if f.utilities => Some(f),
                _ => None,
            })
        } else {
            None
        };
        match home {
            Some(f) => f.apps.push(i),
            None => out.push(Entry::App(i)),
        }
    }
    out.retain(|e| !matches!(e, Entry::Folder(f) if f.apps.is_empty()));
    out
}

fn to_json(top: &[Entry], apps: &[App]) -> serde_json::Value {
    let items: Vec<serde_json::Value> = top
        .iter()
        .map(|e| match e {
            Entry::App(i) => serde_json::Value::String(app_key(&apps[*i])),
            Entry::Folder(f) => serde_json::json!({
                "name": f.name,
                "utilities": f.utilities,
                "apps": f.apps.iter().map(|i| app_key(&apps[*i])).collect::<Vec<_>>(),
            }),
        })
        .collect();
    serde_json::json!({ "items": items })
}

/// Today's key of an app that an older version stored under another one: the window id of
/// a Glove app ("glove.Agenda" is "glove.Calendar"), or the program that opens any other
/// app, which is the first word of the command, maybe with a folder in front
/// ("exec:glove-instalador --x" is "exec:glove-installer --x"). `None` when the key is today's.
fn current_app_key(key: &str) -> Option<String> {
    let Some(command) = key.strip_prefix("exec:") else {
        return glove_config::current_window_id(key).map(String::from);
    };
    let (program, rest) = command.split_at(command.find(' ').unwrap_or(command.len()));
    let (folder, name) = program.split_at(program.rfind('/').map_or(0, |i| i + 1));
    Some(format!("exec:{folder}{}{rest}", glove_config::current_program(name)?))
}

/// What an older version saved, in today's format: the keys `itens`, `nome` and
/// `utilitarios` are `items`, `name` and `utilities`, and the apps have today's keys.
/// `None` when there is nothing to change, or when the text is not a saved arrangement.
fn convert_old(text: &str) -> Option<String> {
    /// Gives the value under `old` the key `new` (the one in use wins if both are there).
    fn rename(map: &mut serde_json::Map<String, serde_json::Value>, old: &str, new: &str) -> bool {
        let Some(v) = map.remove(old) else { return false };
        map.entry(new).or_insert(v);
        true
    }
    /// Gives an app (a text) today's key.
    fn update_app(v: &mut serde_json::Value) -> bool {
        let Some(new) = v.as_str().and_then(current_app_key) else { return false };
        *v = serde_json::Value::String(new);
        true
    }
    let mut all: serde_json::Value = serde_json::from_str(text).ok()?;
    let root = all.as_object_mut()?;
    let mut changed = rename(root, "itens", "items");
    for it in root.get_mut("items").and_then(|v| v.as_array_mut()).into_iter().flatten() {
        changed |= update_app(it);
        if let Some(folder) = it.as_object_mut() {
            changed |= rename(folder, "nome", "name");
            changed |= rename(folder, "utilitarios", "utilities");
            for a in folder.get_mut("apps").and_then(|v| v.as_array_mut()).into_iter().flatten() {
                changed |= update_app(a);
            }
        }
    }
    changed.then(|| all.to_string())
}

/// The arrangement saved in `dir`. What an older version left there takes today's name and
/// format first; it happens once: after that there is nothing left to move or to change.
fn load_saved(dir: &std::path::Path) -> Option<serde_json::Value> {
    let file = dir.join(FILE);
    glove_config::move_stored(&dir.join(OLD_FILE), &file);
    let mut text = std::fs::read_to_string(&file).ok()?;
    if let Some(new) = convert_old(&text) {
        let _ = std::fs::write(&file, &new);
        text = new;
    }
    serde_json::from_str(&text).ok()
}

/// Os apps de uma busca, do mais parecido para o menos.
fn search(apps: &[App], query: &str) -> Vec<usize> {
    let q = normalize(query.trim());
    let mut v: Vec<(u32, usize)> = apps.iter().enumerate().map(|(i, a)| (score(&normalize(&a.name), &q).max(score(&a.keywords, &q) / 2), i)).filter(|(s, _)| *s > 0).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(apps[a.1].name.len().cmp(&apps[b.1].name.len())));
    v.into_iter().map(|(_, i)| i).collect()
}

/// Lista ordenada pelo nome, sem acentos (e sem o próprio item da grade).
fn sorted_apps(mut apps: Vec<App>) -> Vec<App> {
    apps.retain(|a| a.glove_id.as_deref() != Some(glove_config::ALL_APPS_ID));
    apps.sort_by_key(|a| normalize(&a.name));
    apps
}

/// Reads the apps in a thread (`read`: every `.desktop` of the system, read and parsed);
/// the list comes sorted, as the grid shows it.
fn read_apps_in_thread(read: impl FnOnce() -> Vec<App> + Send + 'static) -> std::sync::mpsc::Receiver<Vec<App>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(sorted_apps(read()));
    });
    rx
}

impl Glove {
    pub fn toggle_grade(&mut self) {
        if self.grade.open {
            self.close_grade();
        } else {
            self.open_grade();
        }
    }

    pub fn open_grade(&mut self) {
        if self.grade.open || self.greeter || self.lock.is_some() {
            return;
        }
        self.close_menu();
        self.close_search();
        self.close_dashboard();
        self.close_volume_slider();
        self.close_control();
        // O Dock volta ao tamanho normal (o mouse agora é da grade).
        if self.chrome.dock_hover_x.take().is_some() {
            self.chrome.dock_hover = None;
            self.chrome.animate_dock_zoom(0.0);
        }
        // The apps read in a thread (at login or at the last opening): reading every
        // `.desktop` here held the compositor in the first opening. Only when none is ready
        // (opened right after login) it waits for the reading under way, or reads here.
        self.grade_take_loaded();
        let apps = match (self.grade.apps_ready.clone(), self.grade.apps_loading.take()) {
            (Some(a), _) => a,
            (None, Some(rx)) => rx.recv().unwrap_or_else(|_| sorted_apps(crate::search::installed_apps(&self.config.dock_apps))),
            (None, None) => sorted_apps(crate::search::installed_apps(&self.config.dock_apps)),
        };
        self.grade.apps_ready = Some(apps.clone());
        let g = &mut self.grade;
        g.open = true;
        g.query.clear();
        g.page = 0;
        g.selected = None;
        g.folder = None;
        g.fold = 0.0;
        g.fold_anim = None;
        g.closing = false;
        g.edit = false;
        g.press = None;
        g.drag = None;
        g.rename = None;
        g.pos.clear();
        g.view = 0.0;
        g.view_anim = None;
        g.fpage = 0;
        g.fview = 0.0;
        g.fview_anim = None;
        g.swipe = None;
        // The tiles kept from the last time go with the apps they were drawn for (a tile is
        // known by the app's place in the list): another list, drawn again.
        // The same list as arranged before (at the prewarming after login, or the last
        // opening): the same entries (a new arrangement gave the folders new ids, and their
        // tiles were drawn again at every opening).
        if apps != g.apps || g.top.is_empty() {
            let saved = load_saved(&glove_config::dir());
            g.tiles.clear();
            g.tile_gpu.clear();
            g.apps = apps;
            g.top = arrange(&g.apps, saved.as_ref(), &mut g.next_id);
            g.ver += 1;
        }
        g.opened = Some(Instant::now());
        g.anim = Some((g.alpha, 1.0, Instant::now()));
        // Read again (an app installed or removed since): shown when it arrives.
        self.grade_preload();
        let g = &mut self.grade;
        // Pisca o cursor do campo enquanto aberta.
        g.timer_gen += 1;
        let generation = g.timer_gen;
        let _ = self.loop_handle.insert_source(Timer::from_duration(Duration::from_millis(530)), move |_, _, data| {
            let st = &mut data.state;
            if !st.grade.open || st.grade.timer_gen != generation {
                return TimeoutAction::Drop;
            }
            st.dirty = true;
            TimeoutAction::ToDuration(Duration::from_millis(530))
        });
        self.dirty = true;
    }

    /// Starts reading the installed apps in a thread, if no reading is under way (at login,
    /// so the first opening finds them ready, and at each opening).
    pub fn grade_preload(&mut self) {
        if self.greeter || self.grade.apps_loading.is_some() {
            return;
        }
        let dock = self.config.dock_apps.clone();
        self.grade.apps_loading = Some(read_apps_in_thread(move || crate::search::installed_apps(&dock)));
    }

    /// A reading of the apps finished: kept for the next opening. With the grid open and
    /// still (nothing being dragged, edited or renamed, no folder open) and the list
    /// changed, shown now.
    fn grade_take_loaded(&mut self) {
        let Some(rx) = &self.grade.apps_loading else { return };
        let apps = match rx.try_recv() {
            Ok(a) => a,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.grade.apps_loading = None;
                return;
            }
        };
        self.grade.apps_loading = None;
        let g = &self.grade;
        let still = g.drag.is_none() && g.press.is_none() && g.rename.is_none() && !g.edit && g.folder.is_none();
        if g.open && still && apps != g.apps {
            let saved = load_saved(&glove_config::dir());
            let g = &mut self.grade;
            g.tiles.clear();
            g.tile_gpu.clear();
            g.apps = apps.clone();
            g.top = arrange(&g.apps, saved.as_ref(), &mut g.next_id);
            g.selected = None;
            g.page = 0;
            g.ver += 1;
            self.dirty = true;
        }
        self.grade.apps_ready = Some(apps);
        if !self.grade.open {
            self.grade_start_prewarm();
        }
    }

    /// What the tiles depend on besides their content: the theme, the scale, the icon size.
    fn grade_tiles_base(&self, l: &Layout, sc: f32) -> u64 {
        self.theme_gen ^ (sc.to_bits() as u64) ^ ((l.icon as u64) << 40)
    }

    /// With the apps read (after login, or after a change), the grid's tiles get ready while
    /// it is closed: a little at a time (`PREWARM_BUDGET_MS` every `PREWARM_EVERY`), page 1
    /// first, then the apps in folders, so the opening finds them drawn.
    fn grade_start_prewarm(&mut self) {
        if self.greeter || self.grade.prewarming {
            return;
        }
        let Some(apps) = self.grade.apps_ready.clone() else { return };
        if apps != self.grade.apps || self.grade.top.is_empty() {
            let saved = load_saved(&glove_config::dir());
            let g = &mut self.grade;
            if apps != g.apps {
                g.tiles.clear();
                g.tile_gpu.clear();
            }
            g.apps = apps;
            g.top = arrange(&g.apps, saved.as_ref(), &mut g.next_id);
            g.ver += 1;
        }
        self.grade.prewarming = true;
        self.grade.page1_ready = false;
        let _ = self.loop_handle.insert_source(Timer::from_duration(PREWARM_EVERY), |_, _, data| {
            if data.state.grade_prewarm_step() {
                TimeoutAction::ToDuration(PREWARM_EVERY)
            } else {
                data.state.grade.prewarming = false;
                TimeoutAction::Drop
            }
        });
    }

    /// One step of getting the tiles ready: true while some are left.
    fn grade_prewarm_step(&mut self) -> bool {
        // Open, the grid draws what it needs itself.
        if self.grade.open {
            return false;
        }
        let l = self.grade_layout();
        let sc = self.scale() as f32;
        let base = self.grade_tiles_base(&l, sc);
        if self.grade.tiles_base != base {
            self.grade.tiles.clear();
            self.grade.tile_gpu.clear();
            self.grade.tiles_base = base;
        }
        let mut order: Vec<Item> = self.grade.top.iter().map(Entry::item).collect();
        for e in &self.grade.top {
            if let Entry::Folder(f) = e {
                order.extend(f.apps.iter().map(|a| Item::App(*a)));
            }
        }
        let t0 = Instant::now();
        let over = |t0: Instant| t0.elapsed().as_secs_f32() * 1000.0 >= PREWARM_BUDGET_MS;
        // Page 1 first, then the blurred background (the first opening shows both), then the
        // rest. The background waits for the wallpaper's picture (opened on a thread of its
        // own at the session start) instead of opening it here.
        let per = l.per_page().min(order.len());
        for it in &order[..per] {
            if over(t0) {
                return true;
            }
            self.grade_ensure_tile(*it, &l, sc, true);
        }
        let (sw, sh) = self.output_size();
        let bg_key = (sw, sh, self.theme_gen);
        if self.grade.bg.as_ref().map(|b| b.0) != Some(bg_key) {
            if glove_paint::wallpaper::pending(&self.config.wallpaper) || over(t0) {
                return true;
            }
            // With the GPU pieces: blurred by the GPU from the wallpaper's texture, once it
            // is there (the next round; at the opening, the CPU's if it still is not).
            if glove_paint::chrome::chrome_gpu() && self.grade_bg_gpu(sw, sh).is_none() && !self.grade.bg_waited {
                self.grade.bg_waited = true;
                return true;
            }
            self.grade.bg = self.grade_bg_gpu(sw, sh).or_else(|| blurred_wallpaper(&self.theme, &self.config.wallpaper, sw, sh)).map(|t| (bg_key, t));
            return true;
        }
        // Page 1's textures too (kept while closed: see `KEEP_CLOSED`), so the first opening
        // only moves them; the session's splash sends them to the GPU.
        if !self.grade.page1_ready {
            let page1: Vec<Item> = order[..per].to_vec();
            self.grade_upload_tiles(&page1, &[], &l, sc);
        }
        self.grade.page1_ready = true;
        for it in &order[per..] {
            if over(t0) {
                return true;
            }
            self.grade_ensure_tile(*it, &l, sc, true);
        }
        false
    }

    /// The pictures the first opening shows (to send them to the GPU ahead).
    pub fn grade_warm_textures(&self) -> Vec<&Tex> {
        let mut v: Vec<&Tex> = self.grade.bg.iter().map(|b| &b.1).collect();
        v.extend(self.grade.tile_gpu.values().map(|t| &t.1));
        v
    }

    /// The Launchpad's first opening is ready: the apps read, page 1 and the background
    /// drawn (what the session's splash waits for).
    pub fn grade_preload_ready(&self) -> bool {
        self.greeter || self.grade.page1_ready
    }

    pub fn close_grade(&mut self) {
        if !self.grade.open {
            return;
        }
        self.grade_cancel_drag();
        self.grade_commit_rename();
        self.grade.edit = false;
        self.grade.press = None;
        self.grade.swipe = None;
        self.grade.open = false;
        self.grade.anim = Some((self.grade.alpha, 0.0, Instant::now()));
        self.dirty = true;
        // A frame after the time the pictures are kept, to let them go even with nothing
        // else on the screen changing (the check is in `prepare_grade`).
        let _ = self.loop_handle.insert_source(Timer::from_duration(KEEP_CLOSED + Duration::from_secs(1)), |_, _, data| {
            data.state.dirty = true;
            TimeoutAction::Drop
        });
    }

    /// A grade cobre a tela (para o mouse e o teclado).
    pub fn grade_active(&self) -> bool {
        self.grade.open
    }

    /// Botão apertado ou arrastando na grade (o mouse não vai para o Dock no meio).
    pub fn grade_busy(&self) -> bool {
        self.grade.press.is_some() || self.grade.drag.is_some()
    }

    fn searching(&self) -> bool {
        !self.grade.query.trim().is_empty()
    }

    /// A grade agora: a busca ou a arrumação.
    fn main_list(&self) -> Vec<Item> {
        if self.searching() {
            return search(&self.grade.apps, &self.grade.query).into_iter().map(Item::App).collect();
        }
        self.grade.top.iter().map(Entry::item).collect()
    }

    fn folder_ref(&self) -> Option<&Folder> {
        let id = self.grade.folder?;
        self.grade.top.iter().find_map(|e| match e {
            Entry::Folder(f) if f.id == id => Some(f),
            _ => None,
        })
    }

    fn folder_mut(&mut self) -> Option<&mut Folder> {
        let id = self.grade.folder?;
        self.grade.top.iter_mut().find_map(|e| match e {
            Entry::Folder(f) if f.id == id => Some(f),
            _ => None,
        })
    }

    /// A pasta está aberta (e não fechando)?
    fn folder_open(&self) -> bool {
        self.grade.folder.is_some() && !self.grade.closing && !self.searching()
    }

    fn grade_layout(&self) -> Layout {
        // The Dock shows over All Apps even when it hides: the apps keep clear of it, as
        // when it stays on the screen.
        Layout::new(self.work_area_with(true))
    }

    fn grade_pages(&self) -> usize {
        let extra = usize::from(self.grade.drag.as_ref().is_some_and(|d| !d.in_folder));
        (self.main_list().len() + extra).div_ceil(self.grade_layout().per_page()).max(1)
    }

    fn grade_set_page(&mut self, page: usize) {
        let page = page.min(self.grade_pages() - 1);
        if page != self.grade.page {
            if self.grade.folder.is_some() {
                self.grade_close_folder_now();
            }
            // The page that leaves slides to one side and the new one comes in from the
            // other: the new page starts a width away (from where the page is now) and goes
            // to its place; the old one, beside it, goes along.
            let dir = if page > self.grade.page { 1.0 } else { -1.0 };
            let from = self.grade_view_now() + dir * self.grade_page_w();
            self.grade.page = page;
            self.grade_slide_from(from);
            self.grade.selected = None;
            self.grade.pos.clear();
            self.dirty = true;
        }
    }

    /// The width a page moves (the width of the free area).
    fn grade_page_w(&self) -> f32 {
        self.grade_layout().tex.2
    }

    /// Where the page is now (mid-slide or under the mouse).
    fn grade_view_now(&self) -> f32 {
        let g = &self.grade;
        match g.view_anim {
            Some((from, start)) => from * (1.0 - ease_out(start.elapsed().as_secs_f32() / slide())),
            None => g.view,
        }
    }

    /// The page goes from `from` (points) to its place.
    fn grade_slide_from(&mut self, from: f32) {
        self.grade.view = from;
        self.grade.view_anim = (from.abs() > 0.5).then(Instant::now).map(|t| (from, t));
        self.dirty = true;
    }

    /// The same for the open folder's pages.
    fn grade_fview_now(&self) -> f32 {
        let g = &self.grade;
        match g.fview_anim {
            Some((from, start)) => from * (1.0 - ease_out(start.elapsed().as_secs_f32() / slide())),
            None => g.fview,
        }
    }

    fn grade_fslide_from(&mut self, from: f32) {
        self.grade.fview = from;
        self.grade.fview_anim = (from.abs() > 0.5).then(Instant::now).map(|t| (from, t));
        self.dirty = true;
    }

    /// Apps in the open folder (with the place of one being dragged in it).
    fn folder_len(&self) -> usize {
        let dragging_in = usize::from(self.grade.drag.as_ref().is_some_and(|d| d.in_folder));
        self.folder_ref().map_or(0, |f| f.apps.len()) + dragging_in
    }

    fn folder_pages(&self) -> usize {
        self.folder_len().max(1).div_ceil(FOLDER_PER)
    }

    /// The apps of page `p` of the open folder (None = the place of the one dragged).
    fn folder_page_apps(&self, p: usize) -> Vec<Option<usize>> {
        let mut apps: Vec<Option<usize>> = self.folder_ref().map(|f| f.apps.iter().map(|a| Some(*a)).collect()).unwrap_or_default();
        if let Some(d) = self.grade.drag.as_ref().filter(|d| d.in_folder) {
            apps.insert(d.gap.min(apps.len()), None);
        }
        apps.into_iter().skip(p * FOLDER_PER).take(FOLDER_PER).collect()
    }

    /// The open folder goes to page `p`, sliding.
    fn grade_set_fpage(&mut self, p: usize) {
        let p = p.min(self.folder_pages() - 1);
        if p != self.grade.fpage {
            let dir = if p > self.grade.fpage { 1.0 } else { -1.0 };
            let from = self.grade_fview_now() + dir * self.grade_page_w();
            self.grade.fpage = p;
            self.grade_fslide_from(from);
            self.grade.selected = None;
        }
    }

    fn grade_save(&mut self) {
        self.grade.ver += 1;
        let json = to_json(&self.grade.top, &self.grade.apps);
        let dir = glove_config::dir();
        let _ = std::fs::create_dir_all(&dir);
        let tmp = dir.join(format!("{FILE}.tmp"));
        if std::fs::write(&tmp, json.to_string()).is_ok() {
            let _ = std::fs::rename(&tmp, dir.join(FILE));
        }
        self.dirty = true;
    }

    /// Keeps the animation going when no frame goes out (each frame already asks for the
    /// next one in `prepare_grade`).
    fn grade_tick(&mut self) {
        if self.grade.ticking {
            return;
        }
        self.grade.ticking = true;
        let _ = self.loop_handle.insert_source(Timer::from_duration(TICK), |_, _, data| {
            let st = &mut data.state;
            let g = &st.grade;
            if g.alpha <= 0.0 || !(g.edit || g.drag.is_some() || g.fold_anim.is_some() || g.easing || g.view_anim.is_some() || g.fview_anim.is_some()) {
                st.grade.ticking = false;
                return TimeoutAction::Drop;
            }
            st.dirty = true;
            TimeoutAction::ToDuration(TICK)
        });
    }

    fn grade_enter_edit(&mut self) {
        if !self.grade.edit {
            self.grade.edit = true;
            self.grade.edit_since = Some(Instant::now());
            self.grade.selected = None;
            self.grade_tick();
            self.dirty = true;
        }
    }

    fn grade_exit_edit(&mut self) {
        self.grade_cancel_drag();
        self.grade_commit_rename();
        self.grade.edit = false;
        self.grade.pos.clear();
        self.dirty = true;
    }

    fn grade_open_folder(&mut self, id: u64) {
        self.grade_commit_rename();
        if self.grade.folder != Some(id) {
            self.grade.fpage = 0;
            self.grade.fview = 0.0;
            self.grade.fview_anim = None;
        }
        self.grade.folder = Some(id);
        self.grade.closing = false;
        self.grade.fold_anim = Some((self.grade.fold, 1.0, Instant::now()));
        self.grade.selected = None;
        self.grade_tick();
        self.dirty = true;
    }

    fn grade_close_folder(&mut self) {
        self.grade_commit_rename();
        if self.grade.folder.is_some() {
            self.grade.closing = true;
            self.grade.fold_anim = Some((self.grade.fold, 0.0, Instant::now()));
            self.grade.selected = None;
            self.grade_tick();
            self.dirty = true;
        }
    }

    fn grade_close_folder_now(&mut self) {
        self.grade_commit_rename();
        self.grade.folder = None;
        self.grade.fpage = 0;
        self.grade.fview = 0.0;
        self.grade.fview_anim = None;
        self.grade.closing = false;
        self.grade.fold = 0.0;
        self.grade.fold_anim = None;
        self.grade.selected = None;
        self.dirty = true;
    }

    fn grade_commit_rename(&mut self) {
        let Some((t, _)) = self.grade.rename.take() else { return };
        let t = t.trim().to_string();
        let changed = match self.folder_mut() {
            Some(f) if !t.is_empty() && f.label() != t => {
                f.name = Some(t);
                true
            }
            _ => false,
        };
        if changed {
            self.grade_save();
        }
        self.dirty = true;
    }

    pub fn grade_dragging(&self) -> bool {
        self.grade.drag.is_some()
    }

    /// An app that can leave the computer: one that came from a launcher, not Glove's own.
    fn uninstallable(app: &App) -> bool {
        app.glove_id.is_none() && app.desktop.is_some()
    }

    /// The app being dragged, when it can be uninstalled.
    fn grade_drag_uninstallable(&self) -> Option<&App> {
        match self.grade.drag.as_ref()?.entry {
            Entry::App(a) => self.grade.apps.get(a).filter(|x| Self::uninstallable(x)),
            Entry::Folder(_) => None,
        }
    }

    /// Where the Trash is (logical points), while it shows.
    pub fn grade_trash_rect(&self) -> Option<Rectangle<f32, Logical>> {
        self.grade_drag_uninstallable()?;
        let (sw, _) = self.output_size();
        Some(Rectangle::new((((sw as f32 - TRASH_W) / 2.0).round(), 6.0).into(), (TRASH_W, TRASH_H).into()))
    }

    /// Asks to uninstall an app (the window of the Files app: the question, the password,
    /// the progress). All Apps closes: the window would be under it.
    pub fn grade_uninstall(&mut self, desktop: &std::path::Path) {
        self.close_grade();
        self.spawn(&format!("glove-files --uninstall {}", crate::desk::quote(desktop)));
    }

    /// The right click on an app: Abrir and Excluir (not for Glove's own apps).
    pub fn grade_menu(&mut self, pos: Point<f64, Logical>) {
        let l = self.grade_layout();
        let a = match self.grade_hit(&l, pos.x as f32, pos.y as f32) {
            Some(Hit::Main(i)) => match self.main_list().get(i).copied() {
                Some(Item::App(a)) => Some(a),
                _ => None,
            },
            Some(Hit::Band(j)) => self.folder_ref().and_then(|f| f.apps.get(j).copied()),
            _ => None,
        };
        let Some(a) = a else { return };
        let Some(app) = self.grade.apps.get(a).cloned() else { return };
        use crate::shell::{MenuAction, MenuNode};
        use glove_paint::chrome::MenuItem;
        let remove = MenuItem::item(tr!("Excluir “{}”…", app.name));
        let remove = match &app.desktop {
            Some(d) if Self::uninstallable(&app) => MenuNode::new(remove, Some(MenuAction::Uninstall(d.clone()))),
            _ => MenuNode::new(remove.disabled(), None),
        };
        let nodes = vec![MenuNode::new(MenuItem::item(tr!("Abrir")), Some(MenuAction::GradeLaunch(a))), MenuNode::sep(), remove];
        self.show_context_menu(nodes, pos);
    }

    pub fn grade_launch(&mut self, a: usize) {
        let Some(app) = self.grade.apps.get(a).cloned() else { return };
        self.close_grade();
        match app.glove_id.as_deref().and_then(|id| self.config.dock_apps.iter().position(|d| d.app_id == id)) {
            Some(idx) => self.run_dock_action(crate::shell::DockAction::App(idx)),
            None => self.spawn(&app.exec),
        }
    }

    /// Clique (ou Enter) num item da grade: a pasta abre ou fecha; o app abre.
    fn grade_open_main(&mut self, i: usize) {
        match self.main_list().get(i).copied() {
            Some(Item::Folder(id)) => {
                if self.grade.folder == Some(id) && !self.grade.closing {
                    self.grade_close_folder();
                } else {
                    // In edit mode it stays in it: the folder's apps jiggle (on the GPU) and can
                    // be dragged out.
                    self.grade_open_folder(id);
                }
            }
            Some(Item::App(a)) if !self.grade.edit => self.grade_launch(a),
            _ => {}
        }
    }

    fn grade_open_band(&mut self, j: usize) {
        if self.grade.edit {
            return;
        }
        if let Some(a) = self.folder_ref().and_then(|f| f.apps.get(j).copied()) {
            self.grade_launch(a);
        }
    }

    pub fn grade_key(&mut self, k: GradeKey) {
        // Renomeando a pasta: o teclado é do nome.
        if let Some((t, fresh)) = &mut self.grade.rename {
            match k {
                GradeKey::Char(c) if !c.is_control() => {
                    if std::mem::take(fresh) {
                        t.clear();
                    }
                    if t.chars().count() < 40 {
                        t.push(c);
                    }
                }
                GradeKey::Backspace => {
                    if std::mem::take(fresh) {
                        t.clear();
                    } else {
                        t.pop();
                    }
                }
                GradeKey::Enter => self.grade_commit_rename(),
                GradeKey::Escape => self.grade.rename = None,
                _ => {}
            }
            self.dirty = true;
            return;
        }
        if k == GradeKey::Escape && self.grade.drag.is_some() {
            self.grade_cancel_drag();
            self.dirty = true;
            return;
        }
        let in_folder = self.folder_open();
        let l = self.grade_layout();
        let per = l.per_page();
        let cols = l.cols as i32;
        let n = if in_folder { self.folder_ref().map_or(0, |f| f.apps.len()) } else { self.main_list().len() };
        match k {
            GradeKey::Char(c) if !c.is_control() && self.grade.query.len() < 100 => {
                if self.grade.edit {
                    self.grade_exit_edit();
                }
                if self.grade.folder.is_some() {
                    self.grade_close_folder_now();
                }
                self.grade.query.push(c);
                self.grade.page = 0;
                self.grade.selected = (!self.main_list().is_empty()).then_some(0);
            }
            GradeKey::Backspace => {
                self.grade.query.pop();
                self.grade.page = 0;
                self.grade.selected = (self.searching() && !self.main_list().is_empty()).then_some(0);
            }
            GradeKey::Escape => {
                // Esc apaga a busca, depois fecha a pasta, sai do modo de edição e fecha.
                if !self.grade.query.is_empty() {
                    self.grade.query.clear();
                    self.grade.selected = None;
                    self.grade.page = 0;
                } else if self.grade.folder.is_some() && !self.grade.closing {
                    self.grade_close_folder();
                } else if self.grade.edit {
                    self.grade_exit_edit();
                } else {
                    self.close_grade();
                }
            }
            GradeKey::Enter if !self.grade.edit => {
                let i = self.grade.selected.or(self.searching().then_some(0));
                match i {
                    Some(i) if in_folder => self.grade_open_band(i),
                    Some(i) => self.grade_open_main(i),
                    None => {}
                }
            }
            GradeKey::Move(dx, dy) if n > 0 && !self.grade.edit => {
                let cur = self.grade.selected.map(|s| s as i32).unwrap_or(-1);
                let first = if in_folder { (self.grade.fpage * FOLDER_PER) as i32 } else { (self.grade.page * per) as i32 };
                let next = if cur < 0 { first } else { cur + dx + dy * cols };
                if (0..n as i32).contains(&next) {
                    let next = next as usize;
                    // Another page: it slides in (the selection goes with it).
                    if in_folder {
                        self.grade_set_fpage(next / FOLDER_PER);
                    } else {
                        self.grade_set_page(next / per);
                    }
                    self.grade.selected = Some(next);
                }
            }
            GradeKey::Page(d) if in_folder => {
                let p = (self.grade.fpage as i32 + d).max(0) as usize;
                self.grade_set_fpage(p);
            }
            GradeKey::Page(d) => {
                let p = (self.grade.page as i32 + d).max(0) as usize;
                self.grade_set_page(p);
            }
            _ => {}
        }
        self.dirty = true;
    }

    /// Roda do mouse (ou dois dedos no touchpad): uma página por "clique".
    pub fn grade_scroll(&mut self, v: f64) {
        // With a folder open, the wheel turns the folder's pages (when it has more than one).
        let in_folder = self.folder_open();
        if in_folder && self.folder_pages() < 2 {
            return;
        }
        // Soma os movimentos (o touchpad manda muitos pequenos) e vira uma página
        // por gesto: depois de virar, espera um pouco antes da próxima.
        let now = Instant::now();
        let g = &mut self.grade;
        if g.scroll.1.is_some_and(|t| now.duration_since(t) > Duration::from_millis(350)) {
            g.scroll.0 = 0.0;
        }
        g.scroll.0 += v;
        let recent = g.flipped.is_some_and(|t| now.duration_since(t) < Duration::from_millis(400));
        g.scroll.1 = Some(now);
        if g.scroll.0.abs() >= 12.0 && !recent {
            let d = if g.scroll.0 > 0.0 { 1 } else { -1 };
            g.scroll.0 = 0.0;
            g.flipped = Some(now);
            if in_folder {
                let p = (self.grade.fpage as i32 + d).max(0) as usize;
                self.grade_set_fpage(p);
            } else {
                self.grade_key(GradeKey::Page(d));
            }
        }
    }

    // -------------------------------------------------------------------
    // Onde está cada coisa
    // -------------------------------------------------------------------

    fn grade_band(&self, l: &Layout) -> Option<Band> {
        if self.grade.fold <= 0.0 {
            return None;
        }
        self.grade_band_at(l, smooth(self.grade.fold))
    }

    /// A faixa da pasta aberta com `t` (0 a 1) do caminho já andado.
    fn grade_band_at(&self, l: &Layout, t: f32) -> Option<Band> {
        let id = self.grade.folder?;
        if self.searching() {
            return None;
        }
        let per = l.per_page();
        let k = self.main_list().iter().position(|it| *it == Item::Folder(id))?;
        if k / per != self.grade.page {
            return None;
        }
        let (sx, sy) = l.slot_pos(k % per);
        let split = sy + l.tile_h;
        let n = self.folder_len();
        // At most 3 rows of 7; more apps, more pages (the band keeps its height on each).
        let rows = n.max(1).div_ceil(l.cols).min(FOLDER_ROWS);
        let pages = n.max(1).div_ceil(FOLDER_PER);
        let dots = if pages > 1 { FOLDER_DOTS_H } else { 0.0 };
        let full_h = BAND_TITLE + rows as f32 * l.tile_h + BAND_PAD + dots;
        let limit = l.tex.1 + l.tex.3 - 6.0;
        let up = (split + full_h - limit).max(0.0).min((split - l.tex.1).max(0.0));
        Some(Band { top: split - up * t, h: full_h * t, full_h, up: up * t, split, notch_x: sx + l.tile_w / 2.0, rows, pages })
    }

    fn grade_slots(&self, l: &Layout) -> Slots {
        let g = &self.grade;
        let mut list: Vec<Option<Item>> = self.main_list().into_iter().map(Some).collect();
        if let Some(d) = g.drag.as_ref().filter(|d| !d.in_folder) {
            list.insert(d.gap.min(list.len()), None);
        }
        let per = l.per_page();
        let band = self.grade_band(l);
        let main = list
            .iter()
            .enumerate()
            .skip(g.page * per)
            .take(per)
            .map(|(k, it)| {
                let (x, y) = l.slot_pos(k % per);
                (*it, x, band.map_or(y, |b| b.shift(y)))
            })
            .collect();
        let mut out = Slots { main, band: Vec::new(), band_geo: band };
        if let Some(b) = band {
            // Only the folder's page in view (the indexes of clicks stay those of the folder).
            out.band = self.folder_page_apps(g.fpage).into_iter().enumerate().map(|(k, a)| (a, l.x + (k % l.cols) as f32 * l.tile_w, b.top + BAND_TITLE + (k / l.cols) as f32 * l.tile_h)).collect();
        }
        out
    }

    /// O nome da pasta, no canto da faixa: (x, y, largura, altura) na tela.
    fn grade_title_rect(&self, l: &Layout, b: &Band) -> (f32, f32, f32, f32) {
        let label = match &self.grade.rename {
            Some((t, _)) => t.clone(),
            None => self.folder_ref().map(|f| f.label()).unwrap_or_default(),
        };
        let w = (self.fonts.measure(&label, 13.0, true) + 24.0).max(150.0);
        (l.x + 4.0, b.top + 7.0, w, 24.0)
    }

    fn grade_hit(&self, l: &Layout, x: f32, y: f32) -> Option<Hit> {
        let s = self.grade_slots(l);
        if self.grade.folder.is_some() && !self.searching() {
            let b = s.band_geo.filter(|_| !self.grade.closing)?;
            if y < b.top || y >= b.top + b.h {
                // Com a pasta aberta, o resto da grade não responde (o clique fecha a pasta).
                return None;
            }
            let (tx, ty, tw, th) = self.grade_title_rect(l, &b);
            if x >= tx && x < tx + tw && y >= ty && y < ty + th {
                return Some(Hit::Title);
            }
            let first = self.grade.fpage * FOLDER_PER;
            return Some(s.band.iter().position(|(a, sx, sy)| a.is_some() && in_tile(l, x, y, *sx, *sy)).map_or(Hit::BandEmpty, |k| Hit::Band(first + k)));
        }
        let per = l.per_page();
        s.main.iter().position(|(it, sx, sy)| it.is_some() && in_tile(l, x, y, *sx, *sy)).map(|k| Hit::Main(self.grade.page * per + k))
    }

    // -------------------------------------------------------------------
    // Mouse
    // -------------------------------------------------------------------

    pub fn grade_press(&mut self, pos: Point<f64, Logical>) {
        let l = self.grade_layout();
        let (x, y) = (pos.x as f32, pos.y as f32);
        let hit = self.grade_hit(&l, x, y);
        if self.grade.rename.is_some() && hit != Some(Hit::Title) {
            self.grade_commit_rename();
        }
        match hit {
            Some(h @ (Hit::Main(_) | Hit::Band(_))) => {
                self.grade.press_gen += 1;
                let serial = self.grade.press_gen;
                self.grade.press = Some(Press { at: (x, y), hit: h, serial, moved: false, held: false });
                if !self.grade.edit && !self.searching() {
                    // Segurar: modo de edição.
                    let _ = self.loop_handle.insert_source(Timer::from_duration(HOLD), move |_, _, data| {
                        let st = &mut data.state;
                        let still = st.grade.press.as_ref().is_some_and(|p| p.serial == serial && !p.moved);
                        if still && st.grade.open && st.grade.drag.is_none() {
                            st.grade_enter_edit();
                            if let Some(p) = &mut st.grade.press {
                                p.held = true;
                            }
                        }
                        TimeoutAction::Drop
                    });
                }
            }
            Some(Hit::Title) => {
                if self.grade.rename.is_none() {
                    let label = self.folder_ref().map(|f| f.label()).unwrap_or_default();
                    self.grade.rename = Some((label, true));
                }
            }
            Some(Hit::BandEmpty) => {
                // On the band: a drag turns the folder's pages; a dot goes to its page.
                if let Some(p) = self.grade_fdot_at(&l, x, y) {
                    self.grade_set_fpage(p);
                } else {
                    self.grade.press_gen += 1;
                    self.grade.press = Some(Press { at: (x, y), hit: Hit::BandEmpty, serial: self.grade.press_gen, moved: false, held: false });
                }
            }
            Some(Hit::Empty) => {}
            None => {
                let field = Rectangle::<f32, Logical>::new((l.field_x, l.field_y).into(), (FIELD_W, FIELD_H).into());
                if let Some(p) = l.dot_at(x, y, self.grade_pages()).filter(|_| self.grade.folder.is_none()) {
                    self.grade_set_page(p);
                } else if field.contains((x, y)) {
                    // O campo de busca não fecha.
                } else {
                    // The background: let go without moving, it closes (the folder, the edit
                    // mode or the grid); dragged, the page moves with the mouse.
                    self.grade.press_gen += 1;
                    self.grade.press = Some(Press { at: (x, y), hit: Hit::Empty, serial: self.grade.press_gen, moved: false, held: false });
                }
            }
        }
        self.dirty = true;
    }

    pub fn grade_release(&mut self, _pos: Point<f64, Logical>) {
        if self.grade.drag.is_some() {
            self.grade_drop();
            return;
        }
        if let Some(sw) = self.grade.swipe.take() {
            self.grade.press = None;
            self.grade_swipe_end(sw);
            return;
        }
        let Some(p) = self.grade.press.take() else { return };
        if p.moved || p.held {
            return;
        }
        match p.hit {
            Hit::Main(i) => self.grade_open_main(i),
            Hit::Band(j) => self.grade_open_band(j),
            Hit::Empty => {
                if self.grade.folder.is_some() && !self.grade.closing {
                    self.grade_close_folder();
                } else if self.grade.edit {
                    self.grade_exit_edit();
                } else {
                    self.close_grade();
                }
            }
            _ => {}
        }
        self.dirty = true;
    }

    /// The page dragged by the mouse follows it (giving only a little past the first and
    /// the last page).
    fn grade_swipe_to(&mut self, x: f32) {
        let now = Instant::now();
        let pages = if self.grade.swipe.as_ref().is_some_and(|s| s.folder) { self.folder_pages() } else { self.grade_pages() };
        let Some(sw) = self.grade.swipe.as_mut() else { return };
        let dt = now.duration_since(sw.last.1).as_secs_f32() * 1000.0;
        if dt > 0.5 {
            let v = (x - sw.last.0) / dt;
            sw.speed = sw.speed * 0.4 + v * 0.6;
            sw.last = (x, now);
        }
        let folder = sw.folder;
        let mut dx = x - sw.x0;
        let page = if folder { self.grade.fpage } else { self.grade.page };
        if (page == 0 && dx > 0.0) || (page + 1 >= pages && dx < 0.0) {
            dx *= SWIPE_EDGE;
        }
        if folder {
            self.grade.fview = dx;
            self.grade.fview_anim = None;
        } else {
            self.grade.view = dx;
            self.grade.view_anim = None;
        }
        self.dirty = true;
    }

    /// The page let go: to the next (or the one before) when dragged far or fast enough,
    /// else back; it goes on from where it is, without a jump.
    fn grade_swipe_end(&mut self, sw: Swipe) {
        let w = self.grade_page_w();
        let (page, pages, at) = if sw.folder { (self.grade.fpage, self.folder_pages(), self.grade.fview) } else { (self.grade.page, self.grade_pages(), self.grade.view) };
        let next = (at < -w * SWIPE_SHARE || sw.speed < -SWIPE_SPEED) && page + 1 < pages && at < 0.0;
        let prev = (at > w * SWIPE_SHARE || sw.speed > SWIPE_SPEED) && page > 0 && at > 0.0;
        let (p, from) = if next {
            (page + 1, at + w)
        } else if prev {
            (page - 1, at - w)
        } else {
            (page, at)
        };
        if sw.folder {
            self.grade.fpage = p;
            self.grade_fslide_from(from);
        } else {
            if p != page {
                self.grade.pos.clear();
            }
            self.grade.page = p;
            self.grade_slide_from(from);
        }
        self.grade.selected = None;
    }

    /// The dot of the open folder's pages under the point.
    fn grade_fdot_at(&self, l: &Layout, x: f32, y: f32) -> Option<usize> {
        let b = self.grade_band(l)?;
        if b.pages < 2 {
            return None;
        }
        let (x0, cy) = self.grade_fdots_center(l, &b);
        if (y - cy).abs() > 9.0 {
            return None;
        }
        (0..b.pages).find(|&i| (x - (x0 + i as f32 * 18.0)).abs() <= 8.0)
    }

    /// The first dot of the folder's pages (center) and the line they are on.
    fn grade_fdots_center(&self, l: &Layout, b: &Band) -> (f32, f32) {
        let x0 = l.x + l.cols as f32 * l.tile_w / 2.0 - (b.pages as f32 - 1.0) * 9.0;
        (x0, b.top + BAND_TITLE + b.rows as f32 * l.tile_h + FOLDER_DOTS_H / 2.0)
    }

    pub fn grade_motion(&mut self, pos: Point<f64, Logical>) {
        let (x, y) = (pos.x as f32, pos.y as f32);
        if self.grade.drag.is_some() {
            self.grade_drag_to(x, y);
            return;
        }
        if self.grade.swipe.is_some() {
            self.grade_swipe_to(x);
            return;
        }
        if let Some(p) = &mut self.grade.press {
            if !p.moved && (x - p.at.0).hypot(y - p.at.1) > DRAG_START {
                p.moved = true;
                let (hit, at) = (p.hit, p.at);
                let sideways = (x - at.0).abs() >= (y - at.1).abs();
                let in_folder = matches!(hit, Hit::Band(_) | Hit::BandEmpty);
                // Sideways outside the edit mode (or on the background): the page follows the
                // mouse. Else an icon is dragged (into the edit mode).
                let swipe = match hit {
                    Hit::Empty => self.grade.folder.is_none(),
                    Hit::BandEmpty => self.folder_pages() > 1,
                    Hit::Main(_) | Hit::Band(_) => sideways && !self.grade.edit && (!in_folder || self.folder_pages() > 1),
                    _ => false,
                };
                if swipe {
                    let base = if in_folder { self.grade_fview_now() } else { self.grade_view_now() };
                    self.grade.swipe = Some(Swipe { x0: at.0 - base, last: (x, Instant::now()), speed: 0.0, folder: in_folder });
                    self.grade_swipe_to(x);
                } else if !self.searching() && matches!(hit, Hit::Main(_) | Hit::Band(_)) {
                    self.grade_start_drag(hit, at, (x, y));
                }
            }
            return;
        }
        if self.grade.edit {
            return;
        }
        let l = self.grade_layout();
        let sel = match self.grade_hit(&l, x, y) {
            Some(Hit::Main(i)) | Some(Hit::Band(i)) => Some(i),
            _ => None,
        };
        if sel.is_some() && sel != self.grade.selected {
            self.grade.selected = sel;
            self.dirty = true;
        }
    }

    fn grade_start_drag(&mut self, hit: Hit, at: (f32, f32), now: (f32, f32)) {
        let l = self.grade_layout();
        let s = self.grade_slots(&l);
        let per = l.per_page();
        let (entry, origin, in_folder, slot) = match hit {
            Hit::Main(i) if self.grade.folder.is_none() && i < self.grade.top.len() => {
                let Some(&(_, sx, sy)) = s.main.get(i - self.grade.page * per) else { return };
                (self.grade.top.remove(i), Origin::Main(i), false, (sx, sy))
            }
            Hit::Band(j) => {
                let Some(&(_, sx, sy)) = s.band.get(j.wrapping_sub(self.grade.fpage * FOLDER_PER)) else { return };
                let Some(f) = self.folder_mut() else { return };
                if j >= f.apps.len() {
                    return;
                }
                let id = f.id;
                (Entry::App(f.apps.remove(j)), Origin::Folder(id, j), true, (sx, sy))
            }
            _ => return,
        };
        self.grade_enter_edit();
        let gap = match origin {
            Origin::Main(i) => i,
            Origin::Folder(_, j) => j,
        };
        self.grade.pos.insert(entry.item(), slot);
        self.grade.drag = Some(Drag { entry, origin, in_folder, pos: now, grab: (at.0 - slot.0, at.1 - slot.1), gap, cand: None, merge: None, edge: None });
        self.grade.selected = None;
        self.grade_tick();
        self.dirty = true;
    }

    /// O arrastado anda: abre espaço, marca a pasta a formar, vira a página na
    /// borda ou sai da pasta. Chamado também a cada quadro (o tempo parado conta).
    fn grade_drag_to(&mut self, x: f32, y: f32) {
        let hot = self.grade_trash_rect().is_some_and(|r| r.contains((x, y)));
        if hot != self.grade.trash_hot {
            self.grade.trash_hot = hot;
            self.dirty = true;
        }
        let l = self.grade_layout();
        let now = Instant::now();
        let Some(d) = self.grade.drag.as_mut() else { return };
        d.pos = (x, y);
        if d.in_folder {
            let band = self.grade_band(&l);
            let inside = band.is_some_and(|b| y >= b.top - 16.0 && y < b.top + b.h + 16.0);
            let Some(b) = band.filter(|_| inside) else {
                // Saiu da faixa: a pasta fecha e o app vai para a grade, logo depois dela.
                let id = self.grade.folder;
                let fi = self.grade.top.iter().position(|e| matches!(e, Entry::Folder(f) if Some(f.id) == id)).unwrap_or(self.grade.top.len());
                self.grade_close_folder_now();
                let mut gap = fi + 1;
                if matches!(self.grade.top.get(fi), Some(Entry::Folder(f)) if f.apps.is_empty()) {
                    self.grade.top.remove(fi);
                    gap = fi;
                }
                if let Some(d) = self.grade.drag.as_mut() {
                    d.in_folder = false;
                    d.gap = gap.min(self.grade.top.len());
                    d.cand = None;
                    d.merge = None;
                }
                self.grade.ver += 1;
                self.dirty = true;
                return;
            };
            let n = self.folder_ref().map_or(0, |f| f.apps.len());
            // At the sides of the band, the folder's page turns (after a moment).
            let gw = l.cols as f32 * l.tile_w;
            let edge = if x < l.x - 10.0 { -1 } else if x > l.x + gw + 10.0 { 1 } else { 0 };
            let fpage = self.grade.fpage;
            let pages = (n + 1).div_ceil(FOLDER_PER);
            let d = self.grade.drag.as_mut().unwrap();
            if edge != 0 {
                let flip = match d.edge {
                    Some((e, t)) if e == edge => now.duration_since(t) >= DWELL_EDGE,
                    _ => {
                        d.edge = Some((edge, now));
                        false
                    }
                };
                d.cand = None;
                if flip {
                    d.edge = Some((edge, now));
                    let p = (fpage as i32 + edge).clamp(0, pages as i32 - 1) as usize;
                    self.grade_set_fpage(p);
                }
                self.dirty = true;
                return;
            }
            d.edge = None;
            let col = ((x - l.x) / l.tile_w).floor().clamp(0.0, l.cols as f32 - 1.0) as usize;
            let row = (((y - b.top - BAND_TITLE) / l.tile_h).floor().max(0.0) as usize).min(FOLDER_ROWS - 1);
            let g = (fpage * FOLDER_PER + row * l.cols + col).min(n);
            set_cand(d, (g != d.gap).then_some(Cand::Move(g)), now);
            self.dirty = true;
            return;
        }
        // Na grade: na borda, vira a página.
        let gw = l.cols as f32 * l.tile_w;
        let edge = if x < l.x - 10.0 {
            -1
        } else if x > l.x + gw + 10.0 {
            1
        } else {
            0
        };
        if edge != 0 {
            let flip = match d.edge {
                Some((e, t)) if e == edge => now.duration_since(t) >= DWELL_EDGE,
                _ => {
                    d.edge = Some((edge, now));
                    false
                }
            };
            d.cand = None;
            d.merge = None;
            if flip {
                d.edge = Some((edge, now));
                let p = (self.grade.page as i32 + edge).max(0) as usize;
                self.grade_set_page(p);
            }
            self.dirty = true;
            return;
        }
        d.edge = None;
        let len = self.grade.top.len();
        let per = l.per_page();
        let Some(s) = l.tile_at(x, y) else {
            set_cand(d, None, now);
            return;
        };
        let g = self.grade.page * per + s;
        let gap = d.gap;
        let cand = if g == gap {
            None
        } else if g > len {
            Some(Cand::Move(len))
        } else {
            let li = if g < gap { g } else { g - 1 };
            let (sx, sy) = l.slot_pos(s);
            let (cx, cy) = l.icon_center(sx, sy);
            let near = (x - cx).hypot(y - cy) < l.icon * 0.34;
            if near && matches!(d.entry, Entry::App(_)) && li < len { Some(Cand::Merge(li)) } else { Some(Cand::Move(g.min(len))) }
        };
        set_cand(d, cand, now);
        self.dirty = true;
    }

    fn grade_drop(&mut self) {
        // On the Trash: the app goes back to its place and the uninstall asks.
        if std::mem::take(&mut self.grade.trash_hot) {
            if let Some(d) = self.grade_drag_uninstallable().and_then(|a| a.desktop.clone()) {
                self.grade_cancel_drag();
                self.grade.trash_tex = None;
                self.grade_uninstall(&d);
                return;
            }
        }
        self.grade.trash_tex = None;
        let Some(d) = self.grade.drag.take() else { return };
        self.grade.press = None;
        let item = d.entry.item();
        self.grade.pos.insert(item, (d.pos.0 - d.grab.0, d.pos.1 - d.grab.1));
        match (d.in_folder, d.merge, d.entry) {
            (true, _, Entry::App(a)) if self.folder_ref().is_some() => {
                let f = self.folder_mut().unwrap();
                let g = d.gap.min(f.apps.len());
                f.apps.insert(g, a);
            }
            (false, Some(t), Entry::App(a)) if t < self.grade.top.len() => match &mut self.grade.top[t] {
                Entry::Folder(f) => f.apps.push(a),
                Entry::App(b) => {
                    // Um app sobre outro: nasce uma pasta, já aberta e com o nome para escrever.
                    let b = *b;
                    self.grade.next_id += 1;
                    let id = self.grade.next_id;
                    let both_util = self.grade.apps.get(a).is_some_and(|x| x.utility) && self.grade.apps.get(b).is_some_and(|x| x.utility);
                    let name = both_util.then(|| tr!("Utilitários").to_string());
                    self.grade.top[t] = Entry::Folder(Folder { id, name, utilities: false, apps: vec![b, a] });
                    self.grade_save();
                    self.grade_open_folder(id);
                    let label = self.folder_ref().map(|f| f.label()).unwrap_or_default();
                    self.grade.rename = Some((label, true));
                    return;
                }
            },
            (_, _, entry) => {
                let g = d.gap.min(self.grade.top.len());
                self.grade.top.insert(g, entry);
            }
        }
        self.grade_save();
    }

    /// Desfaz o arrasto: o item volta para onde estava.
    fn grade_cancel_drag(&mut self) {
        let Some(d) = self.grade.drag.take() else { return };
        self.grade.press = None;
        match d.origin {
            Origin::Folder(id, j) => {
                let home = self.grade.top.iter_mut().find_map(|e| match e {
                    Entry::Folder(f) if f.id == id => Some(f),
                    _ => None,
                });
                match (home, d.entry) {
                    (Some(f), Entry::App(a)) => f.apps.insert(j.min(f.apps.len()), a),
                    (_, entry) => self.grade.top.push(entry),
                }
            }
            Origin::Main(i) => {
                let i = i.min(self.grade.top.len());
                self.grade.top.insert(i, d.entry);
            }
        }
        self.grade_save();
    }

    /// Onde ficam o campo e a grade.
    pub fn grade_field_pos(&self) -> Point<i32, Logical> {
        let l = self.grade_layout();
        (l.field_x as i32, l.field_y as i32).into()
    }

    pub fn grade_grid_pos(&self) -> Point<i32, Logical> {
        let l = self.grade_layout();
        (l.tex.0 as i32, l.tex.1 as i32).into()
    }

    // -------------------------------------------------------------------
    // Desenho
    // -------------------------------------------------------------------

    pub fn prepare_grade(&mut self) {
        self.grade_take_loaded();
        if let Some((from, to, start)) = self.grade.anim {
            let t = (start.elapsed().as_secs_f32() / FADE).min(1.0);
            self.grade.alpha = from + (to - from) * smooth(t);
            if t >= 1.0 {
                self.grade.anim = None;
            } else {
                self.dirty = true;
            }
        }
        if let Some((from, to, start)) = self.grade.fold_anim {
            let t = (start.elapsed().as_secs_f32() / FOLD).min(1.0);
            self.grade.fold = from + (to - from) * t;
            if t >= 1.0 {
                self.grade.fold_anim = None;
                if self.grade.closing {
                    self.grade.folder = None;
                    self.grade.closing = false;
                }
            } else {
                self.dirty = true;
            }
        }
        if self.grade.alpha <= 0.0 {
            // Fechada: guarda as texturas e as listas por `KEEP_CLOSED`, depois solta a memória.
            if self.grade.open {
                return;
            }
            let closed = *self.grade.closed_at.get_or_insert_with(Instant::now);
            // The tiles (CPU) and the blurred background stay, ready for the next opening:
            // only the textures of the tiles and of the grid go.
            let g = &self.grade;
            let held = !g.tile_gpu.is_empty() || g.grid_tex.is_some() || g.fold_gpu.is_some();
            if closed.elapsed() >= KEEP_CLOSED && held {
                let g = &mut self.grade;
                g.grid_tex = None;
                // Page 1's textures stay (the next opening shows them at once).
                let per = self.grade_layout().per_page();
                let page1: std::collections::HashSet<Item> = self.grade.top.iter().take(per).map(Entry::item).collect();
                let g = &mut self.grade;
                g.tile_gpu.retain(|k, _| page1.contains(k));
                g.merge_tex = None;
                g.fold_gpu = None;
                g.pos.clear();
                g.folder = None;
                g.fold = 0.0;
                g.closed_at = None;
            }
            return;
        }
        self.grade.closed_at = None;
        // Parado com o arrastado: o tempo conta (abrir espaço, formar pasta, virar página).
        if let Some((x, y)) = self.grade.drag.as_ref().map(|d| d.pos) {
            self.grade_drag_to(x, y);
        }
        let sc = self.scale() as f32;
        let (sw, sh) = self.output_size();
        let l = self.grade_layout();
        use std::hash::{Hash, Hasher};
        let base = self.grade_tiles_base(&l, sc);

        // Fundo: o papel de parede desfocado e escurecido.
        let bg_key = (sw, sh, self.theme_gen);
        if self.grade.bg.as_ref().map(|b| b.0) != Some(bg_key) {
            self.grade.bg = self.grade_bg_gpu(sw, sh).or_else(|| blurred_wallpaper(&self.theme, &self.config.wallpaper, sw, sh)).map(|t| (bg_key, t));
        }

        // Campo de busca (o cursor pisca).
        // The Trash while an app that can be uninstalled is dragged.
        if self.grade_trash_rect().is_some() {
            let key = (self.grade.trash_hot, sc.to_bits());
            if self.grade.trash_tex.as_ref().map(|t| t.0) != Some(key) {
                self.grade.trash_tex = trash_canvas(&self.fonts, self.grade.trash_hot, sc).map(|c| (key, to_tex(c)));
            }
        } else {
            self.grade.trash_tex = None;
        }
        let caret = self.grade.opened.map(|t| (t.elapsed().as_millis() / 530) % 2 == 0).unwrap_or(true);
        let field_caret = caret && self.grade.rename.is_none();
        let mut k = std::collections::hash_map::DefaultHasher::new();
        (base, &self.grade.query, field_caret).hash(&mut k);
        let key = k.finish();
        if self.grade.field_tex.as_ref().map(|t| t.0) != Some(key) {
            self.grade.field_tex = draw_field(&self.fonts, &self.grade.query, field_caret, sc).map(|c| (key, to_tex(c)));
        }

        // Ícones prontos (refeitos quando muda a escala, o tema ou o conteúdo).
        if self.grade.tiles_base != base {
            self.grade.tiles.clear();
            self.grade.tile_gpu.clear();
            self.grade.tiles_base = base;
        }
        // The pages sliding to their place (or under the mouse): where they are now.
        if let Some((from, start)) = self.grade.view_anim {
            let t = start.elapsed().as_secs_f32() / slide();
            self.grade.view = from * (1.0 - ease_out(t));
            if t >= 1.0 {
                self.grade.view = 0.0;
                self.grade.view_anim = None;
            }
        }
        if let Some((from, start)) = self.grade.fview_anim {
            let t = start.elapsed().as_secs_f32() / slide();
            self.grade.fview = from * (1.0 - ease_out(t));
            if t >= 1.0 {
                self.grade.fview = 0.0;
                self.grade.fview_anim = None;
            }
        }
        let slots = self.grade_slots(&l);
        let side = self.grade_side_tiles(&l);
        let fside = self.grade_folder_side_tiles(&l, slots.band_geo.as_ref());
        let mut need: Vec<Item> = slots.main.iter().filter_map(|s| s.0).collect();
        need.extend(slots.band.iter().filter_map(|s| s.0.map(Item::App)));
        need.extend(side.iter().map(|s| s.0));
        need.extend(fside.iter().map(|s| s.0));
        if let Some(d) = &self.grade.drag {
            need.push(d.entry.item());
        }
        // The tiles not ready yet: only what fits in the frame's time; the others come in
        // the next frames (never one long frame with all of them).
        let t0 = Instant::now();
        let mut missing = false;
        for it in &need {
            let room = t0.elapsed().as_secs_f32() * 1000.0 < OPEN_BUDGET_MS;
            if !self.grade_ensure_tile(*it, &l, sc, room) {
                missing = true;
            }
        }
        if missing {
            self.dirty = true;
        }

        // Deslizar até o lugar (só no modo de edição).
        let now = Instant::now();
        let dt = self.grade.last_frame.map_or(0.0, |t| now.duration_since(t).as_secs_f32().min(0.1));
        self.grade.last_frame = Some(now);
        let dragged = self.grade.drag.as_ref().map(|d| d.entry.item());
        if self.grade.edit || self.grade.drag.is_some() {
            let kf = 1.0 - (-dt / 0.07).exp();
            let mut moving = false;
            let targets = slots.main.iter().filter_map(|s| s.0.map(|it| (it, s.1, s.2))).chain(slots.band.iter().filter_map(|s| s.0.map(|a| (Item::App(a), s.1, s.2))));
            for (it, tx, ty) in targets {
                if Some(it) == dragged {
                    continue;
                }
                let p = self.grade.pos.entry(it).or_insert((tx, ty));
                p.0 += (tx - p.0) * kf;
                p.1 += (ty - p.1) * kf;
                if (tx - p.0).abs() > 0.5 || (ty - p.1).abs() > 0.5 {
                    moving = true;
                } else {
                    *p = (tx, ty);
                }
            }
            self.grade.easing = moving;
        } else {
            self.grade.pos.clear();
            self.grade.easing = false;
        }

        // What draws this frame (all on the GPU but the rare cases):
        // - a folder open or opening, with nothing being edited: the ready layers
        //   (`fold_gpu`), and the apps of the folder's page as tiles of their own;
        // - no folder: each tile of the page (and of the one beside, while sliding) as a
        //   texture of its own, moved (and turned in the edit mode) by the GPU;
        // - a folder in the edit mode: the same layers, its apps jiggling (and the one
        //   dragged) as tiles turned by the GPU;
        // - a rename: the same layers, the band (with the field) recorded again;
        // - a search with nothing found: no tiles, only the message, recorded for the GPU.
        let g = &self.grade;
        let band_now = slots.band_geo.is_some() || g.fold_anim.is_some();
        let fold_gpu = band_now && !self.searching() && self.grade_band_at(&l, 1.0).is_some();
        let empty_search = self.searching() && slots.main.iter().all(|s| s.0.is_none());
        let tiles = !fold_gpu;
        self.grade.fold_gpu_on = fold_gpu;
        self.grade.jiggle_on = tiles;
        if fold_gpu {
            let mut k = std::collections::hash_map::DefaultHasher::new();
            (base, self.grade.folder, self.grade.page, self.grade.ver, sw, sh).hash(&mut k);
            self.grade.rename.is_some().hash(&mut k);
            let key = k.finish();
            if self.grade.fold_gpu.as_ref().map(|f| f.key) != Some(key) {
                self.grade.fold_gpu = self.build_fold_gpu(&l, key);
            }
            self.grade_build_band_parts(&l, &slots, &fside, sc);
            // Renaming: the field (it changes with each letter and the caret's blink).
            match (&self.grade.rename, slots.band_geo) {
                (Some(r), Some(b)) => {
                    let (_, _, tw, th) = self.grade_title_rect(&l, &b);
                    let mut k = std::collections::hash_map::DefaultHasher::new();
                    (base, r, caret, tw.to_bits()).hash(&mut k);
                    let key = k.finish();
                    if self.grade.rename_tex.as_ref().map(|t| t.0) != Some(key) {
                        self.grade.rename_tex = glove_paint::chrome::gpu_canvas(tw, th, sc).map(|mut c| {
                            draw_rename(&mut c, &self.fonts, &r.0, r.1, caret, (0.0, 0.0, tw, th));
                            (key, to_tex(c))
                        });
                    }
                }
                _ => self.grade.rename_tex = None,
            }
        } else {
            self.grade.fold_gpu = None;
            self.grade.rename_tex = None;
            self.grade.band_parts.clear();
            self.grade.back_parts.clear();
        }
        if tiles {
            self.grade_build_tiles(&l, &slots, &side, sc);
        } else if !fold_gpu {
            self.grade.jiggle.clear();
            self.grade.merge_at_pos = None;
        }
        if !fold_gpu && !tiles {
            self.grade.highlight_at = None;
        }
        // Moving: the next frame right after this one, at the screen's own pace (60 Hz,
        // 120 Hz…); the tick only keeps it going when no frame goes out.
        let g = &self.grade;
        let moving = g.edit || g.drag.is_some() || g.fold_anim.is_some() || g.easing || g.view_anim.is_some() || g.fview_anim.is_some();
        // A search with nothing found: the message, recorded for the GPU (no tiles under it).
        if empty_search {
            let mut k = std::collections::hash_map::DefaultHasher::new();
            (base, sw, sh).hash(&mut k);
            let key = k.finish();
            if self.grade.grid_tex.as_ref().map(|t| t.0) != Some(key) {
                self.grade.grid_tex = self.draw_empty_search(&l).map(|c| (key, to_tex(c)));
            }
        } else {
            self.grade.grid_tex = None;
        }
        if moving {
            self.dirty = true;
            self.grade_tick();
        }
        // Bolinhas das páginas, numa imagem à parte.
        let pages = self.grade_pages();
        let mut k = std::collections::hash_map::DefaultHasher::new();
        (pages, self.grade.page, self.grade.fold.to_bits(), l.dots_y().to_bits(), l.x.to_bits(), self.theme_gen).hash(&mut k);
        let key = k.finish();
        if pages < 2 {
            self.grade.dots_tex = None;
        } else if self.grade.dots_tex.as_ref().map(|t| t.0) != Some(key) {
            let fold = smooth(self.grade.fold);
            self.grade.dots_tex = dots_canvas(pages, self.grade.page, 1.0 - fold, sc).map(|c| (key, to_tex(c)));
        }
        // The dots of the open folder's pages.
        let fpages = slots.band_geo.map_or(0, |b| b.pages);
        if fpages < 2 {
            self.grade.fdots_tex = None;
        } else {
            let key = (fpages as u64) << 32 | self.grade.fpage as u64 ^ (sc.to_bits() as u64) << 40;
            if self.grade.fdots_tex.as_ref().map(|t| t.0) != Some(key) {
                self.grade.fdots_tex = dots_canvas(fpages, self.grade.fpage, 1.0, sc).map(|c| (key, to_tex(c)));
            }
        }
    }

    /// The tiles of the page beside the one in view while it slides or is dragged: the
    /// tile and where it is on the screen (with the page's offset).
    fn grade_side_tiles(&self, l: &Layout) -> Vec<(Item, f32, f32)> {
        let g = &self.grade;
        if g.view.abs() < 0.5 || g.folder.is_some() {
            return Vec::new();
        }
        let per = l.per_page();
        let w = l.tex.2;
        let (p, off) = if g.view > 0.0 {
            if g.page == 0 {
                return Vec::new();
            }
            (g.page - 1, g.view - w)
        } else {
            (g.page + 1, g.view + w)
        };
        self.main_list()
            .into_iter()
            .enumerate()
            .skip(p * per)
            .take(per)
            .map(|(k, it)| {
                let (x, y) = l.slot_pos(k % per);
                (it, x + off, y)
            })
            .collect()
    }

    /// The same for the open folder's pages (inside the band).
    fn grade_folder_side_tiles(&self, l: &Layout, band: Option<&Band>) -> Vec<(Item, f32, f32)> {
        let g = &self.grade;
        let Some(b) = band else { return Vec::new() };
        if g.fview.abs() < 0.5 {
            return Vec::new();
        }
        let w = l.tex.2;
        let (p, off) = if g.fview > 0.0 {
            if g.fpage == 0 {
                return Vec::new();
            }
            (g.fpage - 1, g.fview - w)
        } else {
            (g.fpage + 1, g.fview + w)
        };
        self.folder_page_apps(p)
            .into_iter()
            .enumerate()
            .filter_map(|(k, a)| Some((Item::App(a?), l.x + (k % l.cols) as f32 * l.tile_w + off, b.top + BAND_TITLE + (k / l.cols) as f32 * l.tile_h)))
            .collect()
    }

    /// The textures (with the margin) of these tiles, made from the ready tiles; the ones
    /// not in use go when there are many.
    /// Readies the textures of `wanted` (all of them now) and of `extra` (the pages beside,
    /// ahead of time: at most `EXTRA_BUDGET_MS` a frame). True: some of `extra` remain.
    fn grade_upload_tiles(&mut self, wanted: &[Item], extra: &[Item], l: &Layout, sc: f32) -> bool {
        let m = tile_margin(l);
        let t0 = Instant::now();
        let mut more = false;
        for (k, it) in wanted.iter().chain(extra).enumerate() {
            let Some((key, tile)) = self.grade.tiles.get(it) else { continue };
            if self.grade.tile_gpu.get(it).is_some_and(|t| t.0 == *key) {
                continue;
            }
            if k >= wanted.len() && t0.elapsed().as_secs_f32() * 1000.0 >= EXTRA_BUDGET_MS {
                more = true;
                break;
            }
            let key = *key;
            let Some(tile) = tile else {
                // Recorded for the GPU: the icon (kept by the GPU) and the name's letters.
                let folder = self.grade_folder_of(*it);
                if let Some(c) = draw_tile(&self.fonts, l, &self.grade.apps, *it, folder, sc, m, true) {
                    self.grade.tile_gpu.insert(*it, (key, to_tex(c)));
                }
                continue;
            };
            // The tile already has the margin: its pixels go as they are (a copy, no drawing).
            if let Some(mut c) = Canvas::new(l.tile_w + 2.0 * m, l.tile_h + 2.0 * m, sc) {
                if c.pm.width() == tile.pm.width() && c.pm.height() == tile.pm.height() {
                    c.pm = tile.pm.clone();
                } else {
                    c.draw_pixmap_t(tile.pm.as_ref(), &PixmapPaint { quality: FilterQuality::Nearest, ..Default::default() }, Transform::identity());
                }
                self.grade.tile_gpu.insert(*it, (key, to_tex(c)));
            }
        }
        if self.grade.tile_gpu.len() > 4 * l.per_page() {
            let keep: std::collections::HashSet<Item> = wanted.iter().chain(extra).copied().collect();
            self.grade.tile_gpu.retain(|k, _| keep.contains(k));
        }
        more
    }

    /// The highlight of the item under the mouse (or chosen by the keyboard).
    fn grade_ensure_highlight(&mut self, l: &Layout, sc: f32) {
        let key = (l.tile_w.to_bits() as u64) << 32 | l.tile_h.to_bits() as u64 ^ sc.to_bits() as u64;
        if self.grade.highlight_tex.as_ref().map(|t| t.0) != Some(key) {
            self.grade.highlight_tex = glove_paint::chrome::gpu_canvas(l.tile_w, l.tile_h, sc).map(|mut c| {
                c.fill(rrect(6.0, 2.0, l.tile_w - 12.0, l.tile_h - 4.0, 12.0), &solid(rgba(255, 255, 255, 46)));
                (key, to_tex(c))
            });
        }
    }

    /// The apps of the open folder's page (and of the page beside it, sliding) as tiles of
    /// their own, cut to the band while it opens or closes.
    fn grade_build_band_parts(&mut self, l: &Layout, slots: &Slots, fside: &[(Item, f32, f32)], sc: f32) {
        let mut wanted: Vec<Item> = slots.band.iter().filter_map(|s| s.0.map(Item::App)).collect();
        wanted.extend(fside.iter().map(|s| s.0));
        if let Some(d) = &self.grade.drag {
            wanted.push(d.entry.item());
        }
        self.grade.merge_at_pos = None;
        wanted.extend(slots.main.iter().filter_map(|s| s.0));
        self.grade_upload_tiles(&wanted, &[], l, sc);
        let g = &self.grade;
        let m = tile_margin(l);
        let th = l.tile_h + 2.0 * m;
        // The page: each tile moved with the band (up above it, down below it), dimmed but
        // the open folder, and cut to the grid's area (nothing goes over the search field).
        let open = g.folder.map(Item::Folder);
        let dim = 1.0 - 0.78 * smooth(g.fold);
        let (gtop, gbot) = (l.tex.1, l.tex.1 + l.tex.3);
        let mut back = Vec::new();
        for (it, x, y) in slots.main.iter().filter_map(|s| s.0.map(|it| (it, s.1, s.2))) {
            let (tx, ty) = (x - m, y - m);
            let start = (gtop - ty).max(0.0);
            let end = (gbot - ty).min(th);
            if end - start < 1.0 {
                continue;
            }
            let crop = if start > 0.0 || end < th { Some((start, end - start)) } else { None };
            back.push((it, (tx, ty + start), crop, if Some(it) == open { 1.0 } else { dim }));
        }
        self.grade.back_parts = back;
        let g = &self.grade;
        let Some(b) = slots.band_geo else {
            self.grade.band_parts.clear();
            self.grade.jiggle.clear();
            self.grade.highlight_at = None;
            return;
        };
        let (top, bot) = (b.top, b.top + b.h);
        let mut parts = Vec::new();
        // Edit mode (the band open and still) or dragging: the apps as tiles turned by the
        // GPU (the jiggle), the dragged one in front, over everything.
        let turned = (g.edit || g.drag.is_some()) && g.fold_anim.is_none();
        let mut jig = Vec::new();
        if let Some(d) = &g.drag {
            jig.push((d.entry.item(), (d.pos.0 - d.grab.0 - m, d.pos.1 - d.grab.1 - m), 0.0, 1.12, 0.92));
        }
        let items = slots.band.iter().filter_map(|s| s.0.map(|a| (Item::App(a), s.1 + g.fview, s.2))).chain(fside.iter().copied());
        for (it, x, y) in items {
            let (tx, ty) = (x - m, y - m);
            if turned && fits_band(y, l.tile_h, top, bot) {
                jig.push((it, (tx, ty), jiggle_angle(g, it), 1.0, 1.0));
                continue;
            }
            let start = (top - ty).max(0.0);
            let end = (bot - ty).min(th);
            if end - start < 1.0 {
                continue;
            }
            let crop = if start > 0.0 || end < th { Some((start, end - start)) } else { None };
            parts.push((it, (tx, ty + start), crop, 1.0));
        }
        let first = g.fpage * FOLDER_PER;
        let hl = g.selected.filter(|_| !g.edit && g.drag.is_none() && g.fold_anim.is_none() && g.fview.abs() < 0.5).and_then(|s| s.checked_sub(first)).and_then(|k| slots.band.get(k)).map(|s| (s.1, s.2));
        self.grade.band_parts = parts;
        self.grade.jiggle = jig;
        self.grade.highlight_at = hl;
        if hl.is_some() {
            self.grade_ensure_highlight(l, sc);
        }
    }

    /// The open folder's band tiles for the renderer: the texture, the corner, the cut and
    /// the size to draw.
    pub fn grade_band_parts(&self, back: bool) -> Vec<(&Tex, (f32, f32), Option<(f32, f32)>, (f32, f32), f32)> {
        let l = self.grade_layout();
        let m = tile_margin(&l);
        let tw = l.tile_w + 2.0 * m;
        let th = l.tile_h + 2.0 * m;
        if back { &self.grade.back_parts } else { &self.grade.band_parts }
            .iter()
            .filter_map(|(it, at, crop, a)| {
                let t = &self.grade.tile_gpu.get(it)?.1;
                let h = crop.map_or(th, |c| c.1);
                Some((t, *at, *crop, (tw, h), *a))
            })
            .collect()
    }

    /// The highlight and where it goes this frame.
    pub fn grade_highlight(&self) -> Option<(&Tex, (f32, f32))> {
        Some((&self.grade.highlight_tex.as_ref()?.1, self.grade.highlight_at?))
    }

    /// Where the dots of the open folder's pages go.
    pub fn grade_fdots_pos(&self) -> Option<Point<i32, Logical>> {
        self.grade.fdots_tex.as_ref()?;
        let l = self.grade_layout();
        let b = self.grade_band(&l)?;
        if self.grade.fold_anim.is_some() {
            return None;
        }
        let (x0, cy) = self.grade_fdots_center(&l, &b);
        Some(((x0 - 8.0).round() as i32, (cy - 8.0).round() as i32).into())
    }

    /// Canto da imagem das bolinhas das páginas.
    pub fn grade_dots_pos(&self) -> Point<i32, Logical> {
        let l = self.grade_layout();
        let pages = self.grade_pages();
        let x0 = l.x + l.cols as f32 * l.tile_w / 2.0 - (pages as f32 - 1.0) * 9.0;
        ((x0 - 8.0).round() as i32, (l.dots_y() - 8.0).round() as i32).into()
    }

    /// The tile of `it` ready (drawn now when missing and `room` allows): false when it is
    /// still missing.
    fn grade_folder_of(&self, it: Item) -> Option<&Folder> {
        match it {
            Item::Folder(id) => self.grade.top.iter().find_map(|e| match e {
                Entry::Folder(f) if f.id == id => Some(f),
                _ => None,
            }),
            Item::App(_) => None,
        }
    }

    fn grade_ensure_tile(&mut self, it: Item, l: &Layout, sc: f32, room: bool) -> bool {
        use std::hash::{Hash, Hasher};
        let folder = self.grade_folder_of(it);
        let mut k = std::collections::hash_map::DefaultHasher::new();
        it.hash(&mut k);
        if let Some(f) = folder {
            (f.label(), f.apps.iter().take(FOLDER_PEEK).collect::<Vec<_>>()).hash(&mut k);
        }
        let key = k.finish();
        if self.grade.tiles.get(&it).is_some_and(|t| t.0 == key) {
            return true;
        }
        if !room {
            return false;
        }
        // Recorded for the GPU: no picture on the CPU now (the GPU tile is recorded when it is
        // sent; the CPU one only if the grid is drawn on the CPU).
        if glove_paint::chrome::chrome_gpu() {
            self.grade.tiles.insert(it, (key, None));
        } else if let Some(c) = draw_tile(&self.fonts, l, &self.grade.apps, it, folder, sc, tile_margin(l), false) {
            self.grade.tiles.insert(it, (key, Some(c)));
        }
        true
    }

    /// Desenha uma vez as camadas da animação da pasta (ver `FoldGpu`).
    fn build_fold_gpu(&self, l: &Layout, key: u64) -> Option<FoldGpu> {
        let b = self.grade_band_at(l, 1.0)?;
        let id = self.grade.folder?;
        let sc = self.scale() as f32;
        let f = &self.fonts;
        let (ox, _, w, _) = l.tex;
        let _ = id;
        // The page and the folder's tile are tiles of their own (only moved and dimmed).
        let folder = self.folder_ref();
        // A faixa aberta de todo, com o bico acima.
        let mut body = glove_paint::chrome::gpu_canvas(w, b.full_h + NOTCH, sc)?;
        // Renaming: no name (the field goes over it, a piece of its own).
        let label = if self.grade.rename.is_some() { String::new() } else { folder.map(|f| f.label()).unwrap_or_default() };
        let at = Band { top: NOTCH, h: b.full_h, full_h: b.full_h, up: 0.0, split: NOTCH, notch_x: b.notch_x - ox, rows: b.rows, pages: b.pages };
        let title = self.grade_title_rect(l, &b);
        let title = (title.0 - ox, title.1 - b.top + NOTCH, title.2, title.3);
        // The apps go on top as tiles of their own (they slide between the folder's pages).
        draw_band(&mut body, f, l, &at, (0.0, 0.0), &label, None, false, title, true);
        let mut bottom = glove_paint::chrome::gpu_canvas(w, 10.0, sc)?;
        draw_band_bottom(&mut bottom, w, 10.0, 10.0);
        // The blue glow: a radial shape, stretched by the GPU when it is drawn.
        let mut glow_c = glove_paint::chrome::gpu_canvas(64.0, 64.0, 1.0)?;
        draw_glow(&mut glow_c);
        Some(FoldGpu { key, rest: None, tile: None, body: to_tex(body), bottom: to_tex(bottom), glow: to_tex(glow_c) })
    }

    /// Onde vai cada camada da animação da pasta neste quadro: (camada, posição, recorte
    /// da altura em pontos (None = inteira), começo do recorte, tamanho, opacidade).
    pub fn fold_gpu_parts(&self) -> Vec<(FoldPart, (f32, f32), Option<(f32, f32)>, (f32, f32), f32)> {
        let mut out = Vec::new();
        let g = &self.grade;
        let Some(fg) = g.fold_gpu.as_ref().filter(|_| g.fold_gpu_on) else { return out };
        let l = self.grade_layout();
        let Some(b) = self.grade_band(&l) else {
            // Fechada de todo (o último quadro): só a página.
            out.push((FoldPart::Rest, (l.tex.0, l.tex.1), None, (l.tex.2, l.tex.3), 1.0));
            if let Some((_, p)) = &fg.tile {
                out.push((FoldPart::Tile, *p, None, (l.tile_w, l.tile_h), 1.0));
            }
            return out;
        };
        let (ox, oy, w, h) = l.tex;
        let open = (b.h / b.full_h).clamp(0.0, 1.0);
        let dim = 1.0 - 0.78 * smooth(g.fold);
        // Da frente para o fundo: campo de renomear, brilhos, borda de baixo, faixa, pasta, página.
        if let (Some((_, t)), true) = (&g.rename_tex, b.h >= BAND_TITLE) {
            let (tx, ty, _, _) = self.grade_title_rect(&l, &b);
            out.push((FoldPart::Title, (tx, ty), None, (t.size.w as f32, t.size.h as f32), 1.0));
        }
        let (gw, gh) = ((w * 0.6).min(820.0), 120.0 * open);
        if gh >= 1.0 {
            for (gx, gy) in [(b.notch_x, b.top), (ox + w / 2.0, b.top + b.h)] {
                out.push((FoldPart::Glow, (gx - gw / 2.0, gy - gh / 2.0), None, (gw, gh), open));
            }
        }
        let sh = 10.0_f32.min(b.h / 2.0);
        if sh >= 1.0 {
            out.push((FoldPart::Bottom, (ox, b.top + b.h - sh), Some((10.0 - sh, sh)), (w, sh), 1.0));
        }
        let vis = (NOTCH.min(b.h) + b.h).min(fg.body.size.h as f32);
        if vis >= 1.0 {
            out.push((FoldPart::Body, (ox, b.top - NOTCH.min(b.h)), Some((NOTCH - NOTCH.min(b.h), vis)), (w, vis), 1.0));
        }
        // Tudo cortado na área da grade, como no desenho de sempre (o que sobe não passa
        // por cima do campo de busca; o que desce não passa da borda de baixo).
        if let Some((_, (x, y))) = &fg.tile {
            let y = *y - b.up;
            let skip = (oy - y).clamp(0.0, l.tile_h);
            if l.tile_h - skip >= 1.0 {
                out.push((FoldPart::Tile, (*x, y + skip), Some((skip, l.tile_h - skip)), (l.tile_w, l.tile_h - skip), 1.0));
            }
        }
        let cut = (b.split - oy).clamp(0.0, h);
        if cut - b.up >= 1.0 {
            out.push((FoldPart::Rest, (ox, oy), Some((b.up, cut - b.up)), (w, cut - b.up), dim));
        }
        let low_y = b.split + b.h - b.up;
        let low_h = (h - cut).min(oy + h - low_y);
        if low_h >= 1.0 {
            out.push((FoldPart::Rest, (ox, low_y), Some((cut, low_h)), (w, low_h), dim));
        }
        out
    }

    /// The message of a search with nothing found, over the grid's area (recorded for the
    /// GPU of the compositor when it records its pieces).
    fn draw_empty_search(&self, l: &Layout) -> Option<Canvas> {
        let f = &self.fonts;
        let sc = self.scale() as f32;
        let (_, oy, w, h) = l.tex;
        let mut c = glove_paint::chrome::gpu_canvas(w, h, sc)?;
        let msg = tr!("Nenhum app encontrado");
        let tw = f.measure(msg, 16.0, true);
        shadowed(&mut c, f, msg, (w - tw) / 2.0, l.y - oy + l.rows as f32 * l.tile_h / 2.0, 16.0, true);
        Some(c)
    }
}

/// The dots of `pages` pages (the current one lit), with the opacity `a`.
/// The Trash of All Apps (dropping an app on it uninstalls it).
const TRASH_W: f32 = 150.0;
const TRASH_H: f32 = 100.0;

fn trash_canvas(fonts: &Fonts, hot: bool, sc: f32) -> Option<Canvas> {
    let mut c = glove_paint::chrome::gpu_canvas(TRASH_W, TRASH_H, sc)?;
    if hot {
        c.fill(rrect(0.0, 0.0, TRASH_W, TRASH_H, 14.0), &solid(rgba(255, 255, 255, 60)));
    }
    let s = 60.0;
    icons::draw(&mut c, fonts, if hot { icons::Icon::TrashFull(1) } else { icons::Icon::Trash }, (TRASH_W - s) / 2.0, 8.0, s, None);
    let t = tr!("Excluir");
    let tw = fonts.measure(t, 12.0, true);
    fonts.draw(&mut c, t, (TRASH_W - tw) / 2.0, 86.0, 12.0, true, rgba(255, 255, 255, 240));
    Some(c)
}

fn dots_canvas(pages: usize, page: usize, a: f32, sc: f32) -> Option<Canvas> {
    let mut c = glove_paint::chrome::gpu_canvas((pages as f32 - 1.0) * 18.0 + 16.0, 16.0, sc)?;
    for p in 0..pages {
        let al = if p == page { 240.0 } else { 90.0 } * a;
        c.fill(circle(8.0 + p as f32 * 18.0, 8.0, 3.5), &solid(rgba(255, 255, 255, al as u8)));
    }
    Some(c)
}

/// A tile of the open folder inside its band (the band still): the tile itself, not its
/// margin (the margin, 10% of the tile, can be taller than the band's padding on large
/// tiles, and the row would stay still in the edit mode).
fn fits_band(y: f32, tile_h: f32, top: f32, bot: f32) -> bool {
    y >= top - 1.0 && y + tile_h <= bot + 1.0
}

/// The turn of a tile in edit mode, in degrees (0 outside it): each tile with its own phase.
fn jiggle_angle(g: &Grade, it: Item) -> f32 {
    if !g.edit {
        return 0.0;
    }
    let t = g.edit_since.map_or(0.0, |t| t.elapsed().as_secs_f32());
    let seed = match it {
        Item::App(a) => a as u32,
        Item::Folder(id) => id as u32 ^ 0x9e37,
    };
    let phase = hash(seed) as f32 / u32::MAX as f32 * std::f32::consts::TAU;
    (t * std::f32::consts::TAU * 3.0 + phase).sin() * 1.8
}

impl Glove {
    /// The grid on the GPU: each tile a texture of its own (made once), and what to draw
    /// this frame, front first: the dragged tile, the tiles of the page (in their place, or
    /// sliding to it in the edit mode, turning there) and those of the page beside while
    /// the pages slide. The highlight of the item under the mouse is a piece of its own.
    fn grade_build_tiles(&mut self, l: &Layout, slots: &Slots, side: &[(Item, f32, f32)], sc: f32) {
        use std::hash::{Hash, Hasher};
        let m = tile_margin(l);
        let mut wanted: Vec<Item> = slots.main.iter().filter_map(|s| s.0).collect();
        wanted.extend(side.iter().map(|s| s.0));
        if let Some(d) = &self.grade.drag {
            wanted.push(d.entry.item());
        }
        // The pages beside, ready ahead of time (a page turn then only moves textures).
        let per = l.per_page();
        let page = self.grade.page;
        let extra: Vec<Item> = if self.grade.folder.is_none() {
            let list = self.main_list();
            let near = |p: usize| list.iter().skip(p * per).take(per).copied().collect::<Vec<_>>();
            let mut e = near(page + 1);
            if page > 0 {
                e.extend(near(page - 1));
            }
            e
        } else {
            Vec::new()
        };
        if self.grade_upload_tiles(&wanted, &extra, l, sc) {
            self.dirty = true;
        }
        let g = &self.grade;
        let per = l.per_page();
        let view = g.view;
        let dragged = g.drag.as_ref().map(|d| d.entry.item());
        let merge_at = g.drag.as_ref().and_then(|d| d.merge.map(|mi| if mi < d.gap { mi } else { mi + 1 }));
        let mut parts = Vec::with_capacity(wanted.len());
        // Front first: the dragged tile, then the others (a later one is drawn over an
        // earlier one, as on the CPU).
        if let (Some(d), Some(it)) = (&g.drag, dragged) {
            parts.push((it, (d.pos.0 - d.grab.0 - m, d.pos.1 - d.grab.1 - m), 0.0, 1.12, 0.92));
        }
        let mut merge_pos = None;
        for (k, (it, tx, ty)) in slots.main.iter().enumerate().rev() {
            let Some(it) = *it else { continue };
            let (x, y) = g.pos.get(&it).copied().unwrap_or((*tx, *ty));
            if merge_at == Some(g.page * per + k) {
                merge_pos = Some((x + (l.tile_w - l.icon) / 2.0 - 10.0, y + 10.0 - 10.0));
            }
            parts.push((it, (x + view - m, y - m), jiggle_angle(g, it), 1.0, 1.0));
        }
        for (it, x, y) in side.iter().rev() {
            parts.push((*it, (x - m, y - m), jiggle_angle(g, *it), 1.0, 1.0));
        }
        let first = g.page * per;
        let hl = g
            .selected
            .filter(|_| !g.edit && g.drag.is_none() && view.abs() < 0.5)
            .and_then(|s| s.checked_sub(first))
            .and_then(|k| slots.main.get(k))
            .filter(|s| s.0.is_some())
            .map(|s| (s.1, s.2));
        self.grade.jiggle = parts;
        self.grade.merge_at_pos = merge_pos;
        self.grade.highlight_at = hl;
        if hl.is_some() {
            self.grade_ensure_highlight(l, sc);
        }
        // The glass frame of "becomes a folder" (made again only when the icon size changes).
        let mut k = std::collections::hash_map::DefaultHasher::new();
        (l.icon.to_bits(), sc.to_bits()).hash(&mut k);
        let key = k.finish();
        if merge_pos.is_some() && self.grade.merge_tex.as_ref().map(|t| t.0) != Some(key) {
            let s = l.icon + 20.0;
            self.grade.merge_tex = glove_paint::chrome::gpu_canvas(s, s, sc).map(|mut c| {
                c.fill(rrect(0.0, 0.0, s, s, l.icon * 0.26), &solid(rgba(225, 232, 245, 90)));
                c.stroke(rrect(0.5, 0.5, s - 1.0, s - 1.0, l.icon * 0.26), &solid(rgba(255, 255, 255, 160)), 1.0);
                (key, to_tex(c))
            });
        }
    }

    /// The edit mode on the GPU, for the renderer, front first: the texture, its top-left
    /// corner on the screen (logical points), the angle in degrees, the zoom, the opacity
    /// and the turning point inside the texture (pixels). Then the glass frame, if any.
    /// Tiles turned by the GPU this frame (the grid's, or the open folder's in edit mode).
    pub fn grade_has_jiggle(&self) -> bool {
        !self.grade.jiggle.is_empty()
    }

    pub fn grade_jiggle_parts(&self) -> (Vec<(&Tex, (f32, f32), f32, f32, f32, (f32, f32))>, Option<(&Tex, (f32, f32))>) {
        let g = &self.grade;
        let l = self.grade_layout();
        let sc = self.scale() as f32;
        let pad = (tile_margin(&l) * sc).round();
        let center = (pad + l.tile_w / 2.0 * sc, pad + (10.0 + l.icon / 2.0) * sc);
        let parts = g.jiggle.iter().filter_map(|(it, at, angle, zoom, alpha)| Some((&g.tile_gpu.get(it)?.1, *at, *angle, *zoom, *alpha, center))).collect();
        let merge = g.merge_at_pos.and_then(|p| Some((&g.merge_tex.as_ref()?.1, p)));
        (parts, merge)
    }
}

/// Guarda a nova possibilidade; se ela ficou o tempo pedido, vale.
fn set_cand(d: &mut Drag, c: Option<Cand>, now: Instant) {
    match (c, d.cand) {
        (None, _) => {
            d.cand = None;
            d.merge = None;
        }
        (Some(c), Some((old, t))) if old == c => {
            let dwell = match c {
                Cand::Move(_) => DWELL_MOVE,
                Cand::Merge(_) => DWELL_MERGE,
            };
            if now.duration_since(t) >= dwell {
                match c {
                    Cand::Move(g) => {
                        d.gap = g;
                        d.cand = None;
                        d.merge = None;
                    }
                    Cand::Merge(m) => d.merge = Some(m),
                }
            }
        }
        (Some(c), _) => {
            d.cand = Some((c, now));
            d.merge = None;
        }
    }
}

/// Compõe um ladrilho pronto, girando em volta do ícone (balanço) e aumentando.
fn shadowed(c: &mut Canvas, f: &Fonts, t: &str, x: f32, y: f32, px: f32, bold: bool) {
    f.draw(c, t, x, y + 1.0, px, bold, rgba(0, 0, 0, 170));
    f.draw(c, t, x, y, px, bold, rgba(255, 255, 255, 255));
}

/// Um ladrilho: o ícone (ou o quadro da pasta) e o nome embaixo.
/// `m`: a transparent margin around it (the GPU texture of the tile is this picture as it
/// is: the margin leaves room to turn it in the edit mode).
/// `gpu`: recorded for the GPU of the compositor (when it records its pieces).
#[allow(clippy::too_many_arguments)]
fn draw_tile(f: &Fonts, l: &Layout, apps: &[App], it: Item, folder: Option<&Folder>, sc: f32, m: f32, gpu: bool) -> Option<Canvas> {
    let (w, h) = (l.tile_w + 2.0 * m, l.tile_h + 2.0 * m);
    let mut c = if gpu { glove_paint::chrome::gpu_canvas(w, h, sc)? } else { Canvas::new(w, h, sc)? };
    let s = l.icon;
    let (ix, iy) = (m + (l.tile_w - s) / 2.0, m + 10.0);
    let name = match it {
        Item::App(a) => {
            let app = apps.get(a)?;
            icons::draw(&mut c, f, app.icon, ix, iy, s, app.name.chars().next());
            app.name.clone()
        }
        Item::Folder(_) => {
            let fo = folder?;
            draw_folder(&mut c, f, apps, &fo.apps, ix, iy, s);
            fo.label()
        }
    };
    let px = 12.5;
    let label = f.ellipsize(&name, px, false, l.tile_w - 10.0);
    let lw = f.measure(&label, px, false);
    shadowed(&mut c, f, &label, m + (l.tile_w - lw) / 2.0, iy + s + 18.0, px, false);
    Some(c)
}

/// O quadro de uma pasta: vidro arredondado com os ícones dela em miniatura.
fn draw_folder(c: &mut Canvas, f: &Fonts, apps: &[App], members: &[usize], x: f32, y: f32, s: f32) {
    c.fill(rrect(x + 2.0, y + 4.0, s - 4.0, s - 4.0, s * 0.2), &solid(rgba(0, 0, 0, 50)));
    c.fill(rrect(x + 2.0, y + 2.0, s - 4.0, s - 4.0, s * 0.2), &vgrad(y, y + s, &[(0.0, rgba(225, 230, 240, 120)), (1.0, rgba(170, 180, 200, 90))]));
    c.stroke(rrect(x + 2.5, y + 2.5, s - 5.0, s - 5.0, s * 0.2), &solid(rgba(255, 255, 255, 140)), 1.0);
    let m = s * 0.14;
    let cell = (s - 2.0 * m) / 3.0;
    for (k, a) in members.iter().filter_map(|i| apps.get(*i)).take(FOLDER_PEEK).enumerate() {
        let (cx, cy) = (x + m + (k % 3) as f32 * cell, y + m + (k / 3) as f32 * cell);
        icons::draw_bare(c, f, a.icon, cx + cell * 0.08, cy + cell * 0.08, cell * 0.84, a.name.chars().next());
    }
}

/// Tecido escuro (fios finos com um pouco de ruído), para a faixa da pasta.
/// Fills the device rows [y0, y1) of `pm` with the cloth, as copies of its rows (the
/// cloth is opaque, and the pattern in `draw_band` lies on the device pixels 1:1).
fn linen_rows(pm: &mut Pixmap, y0: f32, y1: f32) {
    let t = linen();
    let (tw, th) = (t.width() as usize, t.height() as usize);
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let (y0, y1) = (y0.max(0.0) as usize, (y1.max(0.0) as usize).min(h));
    let src = t.data();
    let dst = pm.data_mut();
    for y in y0..y1 {
        let srow = &src[(y % th) * tw * 4..(y % th + 1) * tw * 4];
        let drow = &mut dst[y * w * 4..(y + 1) * w * 4];
        for chunk in drow.chunks_mut(tw * 4) {
            chunk.copy_from_slice(&srow[..chunk.len()]);
        }
    }
}

/// The cloth from `top` to `bot` (points) across a recorded canvas: its tile, kept by the
/// GPU, repeated on the device pixels as `linen_rows` lays it.
fn linen_tiles(c: &mut Canvas, top: f32, bot: f32) {
    thread_local! {
        static PIC: (u64, glove_paint::gpu::Pic) = (glove_paint::gpu::new_picture_id(), glove_paint::gpu::Pic::Vec(std::rc::Rc::new(linen().data().to_vec())));
    }
    let s = c.scale;
    let t = linen();
    let (tw, th) = (t.width() as i32, t.height() as i32);
    let (y0, y1) = ((top * s).round().max(0.0) as i32, (bot * s).round().min(c.px_height() as f32) as i32);
    if y0 >= y1 {
        return;
    }
    let old = c.clip();
    let (w, h) = (c.px_width() as i32, c.px_height() as i32);
    let base = old.unwrap_or([0, 0, w, h]);
    c.set_clip(Some([base[0], base[1].max(y0), base[2], base[3].min(y1)]));
    PIC.with(|(id, pic)| {
        let mut y = (y0 / th) * th;
        while y < y1 {
            let mut x = 0;
            while x < w {
                c.draw_frozen(*id, pic, tw as u32, th as u32, x as f32 / s, y as f32 / s);
                x += tw;
            }
            y += th;
        }
    });
    c.set_clip(old);
}

/// The field of a folder being renamed: white, the text chosen (fresh) or with the caret.
fn draw_rename(c: &mut Canvas, f: &Fonts, text: &str, fresh: bool, caret: bool, (tx, ty, tw, th): (f32, f32, f32, f32)) {
    let px = 13.0;
    c.fill(rrect(tx, ty, tw, th, 4.0), &solid(rgba(250, 250, 252, 255)));
    c.stroke(rrect(tx + 0.5, ty + 0.5, tw - 1.0, th - 1.0, 4.0), &solid(rgba(80, 140, 230, 255)), 1.0);
    let tw2 = f.measure(text, px, true);
    if fresh && !text.is_empty() {
        c.fill_rect(tx + 9.0, ty + 4.0, tw2 + 2.0, th - 8.0, &solid(rgba(170, 205, 255, 255)));
    }
    f.draw(c, text, tx + 10.0, ty + 17.0, px, true, rgba(20, 20, 24, 255));
    if caret && !fresh {
        c.fill_rect((tx + 10.0 + tw2 + 1.0).round(), ty + 5.0, 1.0, th - 10.0, &solid(rgba(20, 20, 24, 255)));
    }
}

/// The cloth's mean color (what the beak is filled with on the GPU).
const LINEN_MEAN: (u8, u8, u8) = (55, 56, 59);

fn linen() -> &'static Pixmap {
    static P: OnceLock<Pixmap> = OnceLock::new();
    P.get_or_init(|| {
        let n = 96u32;
        let mut pm = Pixmap::new(n, n).expect("tecido");
        for (i, px) in pm.data_mut().chunks_exact_mut(4).enumerate() {
            let (x, y) = (i as u32 % n, i as u32 / n);
            let noise = (hash(x.wrapping_mul(7919) ^ y.wrapping_mul(104_729)) % 13) as i32 - 6;
            let warp = if y % 2 == 0 { 3 } else { -2 };
            let weft = if (x + (hash(y) % 3)) % 3 == 0 { 2 } else { 0 };
            let v = (54 + noise + warp + weft).clamp(0, 255) as u8;
            px.copy_from_slice(&[v, v.saturating_add(1), v.saturating_add(4), 255]);
        }
        pm
    })
}

/// O brilho azul das bordas da faixa (esticado ao desenhar), 64×64.
fn draw_glow(c: &mut Canvas) {
    c.fill(circle(32.0, 32.0, 32.0), &radial(32.0, 32.0, 32.0, &[(0.0, rgba(60, 200, 255, 230)), (0.4, rgba(0, 130, 235, 120)), (1.0, rgba(0, 60, 170, 0))]));
}

/// A faixa da pasta aberta: tecido escuro com o bico apontando para a pasta, os
/// brilhos azuis nas bordas e o nome (ou o campo de renomear) no canto.
#[allow(clippy::too_many_arguments)]
/// `gpu`: só o que se move junto com o topo (os brilhos e a borda de baixo vão à parte).
#[allow(clippy::too_many_arguments)]
fn draw_band(c: &mut Canvas, f: &Fonts, l: &Layout, b: &Band, (ox, oy): (f32, f32), label: &str, rename: Option<&(String, bool)>, caret: bool, title: (f32, f32, f32, f32), gpu: bool) {
    let s = c.scale;
    let w = c.w;
    let (top, bot) = (b.top - oy, b.top - oy + b.h);
    let nx = b.notch_x - ox;
    // O tecido, com o bico. On the GPU path (a fresh canvas of its own) the full-width body
    // goes as rows copied from the cloth (no sampling: the cloth is opaque and lies 1:1 on
    // the device pixels), and only the beak as a shape.
    let notch = 11.0_f32.min(b.h);
    let pattern = tiny_skia::Pattern::new(linen().as_ref(), tiny_skia::SpreadMode::Repeat, FilterQuality::Nearest, 1.0, Transform::from_scale(1.0 / s, 1.0 / s));
    let paint = tiny_skia::Paint { shader: pattern, anti_alias: true, ..Default::default() };
    let mut pb = PathBuilder::new();
    let on_gpu = gpu && c.gpu_on();
    if on_gpu {
        // Recorded for the GPU: the cloth's tile kept by the GPU and repeated (no pixels),
        // the beak a triangle of the cloth's own color filled by the GPU.
        linen_tiles(c, top, bot);
        let t = [(nx - notch, top + 0.5), (nx, top - notch), (nx + notch, top + 0.5)];
        let u = [(nx - notch, top + 0.5), (nx, top + 0.5), (nx + notch, top + 0.5)];
        c.fill_strip(&t, &u, None, &solid(rgba(LINEN_MEAN.0, LINEN_MEAN.1, LINEN_MEAN.2, 255)));
    } else if gpu {
        linen_rows(&mut c.pm, (top * s).round(), (bot * s).round());
        pb.move_to(nx - notch, top + 0.5);
        pb.line_to(nx, top - notch);
        pb.line_to(nx + notch, top + 0.5);
    } else {
        pb.move_to(0.0, top);
        pb.line_to(nx - notch, top);
        pb.line_to(nx, top - notch);
        pb.line_to(nx + notch, top);
        pb.line_to(w, top);
        pb.line_to(w, bot);
        pb.line_to(0.0, bot);
    }
    pb.close();
    if !on_gpu {
        c.fill(pb.finish(), &paint);
    }
    // Sombra de dentro, em cima e embaixo, e as linhas claras das bordas.
    let sh = 10.0_f32.min(b.h / 2.0);
    c.fill_rect(0.0, top, w, sh, &vgrad(top, top + sh, &[(0.0, rgba(0, 0, 0, 110)), (1.0, rgba(0, 0, 0, 0))]));
    if !gpu {
        draw_band_bottom(c, w, bot, sh);
    }
    let edge = rgba(255, 255, 255, 60);
    if on_gpu {
        // The light line along the top and up the beak: two lines and two thin strips.
        c.fill_rect(0.0, top, (nx - notch).max(0.0), 1.0, &solid(edge));
        c.fill_rect(nx + notch, top, (w - nx - notch).max(0.0), 1.0, &solid(edge));
        let d = std::f32::consts::SQRT_2 / 2.0;
        let up = [(nx - notch, top + 0.5 - d), (nx, top - notch + 0.5 - d)];
        let dn = [(nx - notch, top + 0.5 + d), (nx, top - notch + 0.5 + d)];
        c.fill_strip(&up, &dn, None, &solid(edge));
        let up = [(nx, top - notch + 0.5 - d), (nx + notch, top + 0.5 - d)];
        let dn = [(nx, top - notch + 0.5 + d), (nx + notch, top + 0.5 + d)];
        c.fill_strip(&up, &dn, None, &solid(edge));
    } else {
        let mut pb = PathBuilder::new();
        pb.move_to(0.0, top + 0.5);
        pb.line_to(nx - notch, top + 0.5);
        pb.line_to(nx, top - notch + 0.5);
        pb.line_to(nx + notch, top + 0.5);
        pb.line_to(w, top + 0.5);
        c.stroke(pb.finish(), &solid(edge), 1.0);
    }
    if b.h < BAND_TITLE {
        return;
    }
    // O nome: no canto; renomeando, num campo branco.
    let (tx, ty, tw, th) = (title.0 - ox, title.1 - oy, title.2, title.3);
    let px = 13.0;
    match rename {
        Some((text, fresh)) => draw_rename(c, f, text, *fresh, caret, (tx, ty, tw, th)),
        None => {
            let lw = f.measure(label, px, true);
            c.fill(rrect(tx, ty, lw + 20.0, th, th / 2.0), &solid(rgba(0, 0, 0, 60)));
            shadowed(c, f, label, tx + 10.0, ty + 17.0, px, true);
        }
    }
    let _ = l;
}

/// A borda de baixo da faixa: sombra de dentro e a linha clara, terminando em `bot`.
fn draw_band_bottom(c: &mut Canvas, w: f32, bot: f32, sh: f32) {
    c.fill_rect(0.0, bot - sh, w, sh, &vgrad(bot - sh, bot, &[(0.0, rgba(0, 0, 0, 0)), (1.0, rgba(0, 0, 0, 90))]));
    c.hline(0.0, bot - 1.0, w, rgba(255, 255, 255, 40));
}

fn draw_field(f: &Fonts, query: &str, caret: bool, sc: f32) -> Option<Canvas> {
    let (w, h) = (FIELD_W, FIELD_H);
    let mut c = glove_paint::chrome::gpu_canvas(w, h, sc)?;
    let r = h / 2.0;
    c.fill(rrect(0.5, 0.5, w - 1.0, h - 1.0, r), &vgrad(0.0, h, &[(0.0, rgba(255, 255, 255, 60)), (1.0, rgba(255, 255, 255, 34))]));
    c.stroke(rrect(0.5, 0.5, w - 1.0, h - 1.0, r), &solid(rgba(255, 255, 255, 120)), 1.0);
    // Lupa.
    let (cx, cy) = (16.0, h / 2.0 - 1.0);
    c.stroke(circle(cx, cy, 5.0), &solid(rgba(255, 255, 255, 220)), 1.6);
    // O cabo: bolinhas em diagonal (fica liso nesse tamanho).
    for k in 0..6 {
        let d = 3.8 + k as f32 * 0.75;
        c.fill(circle(cx + d, cy + d, 1.05), &solid(rgba(255, 255, 255, 220)));
    }
    let px = 13.0;
    let tx = 30.0;
    let base = h / 2.0 + 4.5;
    if query.is_empty() {
        f.draw(&mut c, tr!("Buscar"), tx, base, px, false, rgba(255, 255, 255, 150));
    }
    let shown = f.ellipsize(query, px, false, w - tx - 14.0);
    f.draw(&mut c, &shown, tx, base, px, false, rgba(255, 255, 255, 255));
    if caret {
        let cw = f.measure(&shown, px, false);
        c.fill_rect((tx + cw + 1.0).round(), 6.0, 1.0, h - 12.0, &solid(rgba(255, 255, 255, 230)));
    }
    Some(c)
}

impl Glove {
    /// The background blurred and darkened by the GPU, from the main screen's wallpaper
    /// texture (the same look as `blurred_wallpaper`: a twelfth of the size, shown stretched).
    fn grade_bg_gpu(&self, sw: i32, sh: i32) -> Option<Tex> {
        if !glove_paint::chrome::chrome_gpu() {
            return None;
        }
        let main = self.primary().map(|o| o.name());
        let wall = main.as_deref().and_then(|n| self.wallpaper_of(n)).or(self.chrome.wallpaper.as_ref())?;
        let src = wall.gl_texture()?;
        let out = (((sw as f32 / 12.0).ceil() as i32).max(8), ((sh as f32 / 12.0).ceil() as i32).max(8));
        // The CPU's: three boxes of radius 2 (sigma² = 6) and black at 105/255 over it.
        let job = crate::shell::BlurJob { src: crate::shell::BlurSrc::Gpu(src, wall.px), sigma: 2.45, dim: 105.0 / 255.0 };
        Some(Tex::blurred(job, out, (sw, sh).into()))
    }
}

/// O papel de parede pequeno, desfocado e escurecido, esticado para a tela.
fn blurred_wallpaper(theme: &glove_paint::theme::Theme, style: &str, sw: i32, sh: i32) -> Option<Tex> {
    let (w, h) = ((sw as f32 / 12.0).ceil().max(8.0), (sh as f32 / 12.0).ceil().max(8.0));
    let mut c = glove_paint::wallpaper::render_style(theme, style, w, h, 1.0)?;
    for _ in 0..3 {
        box_blur(&mut c.pm, 2);
    }
    c.fill_rect(0.0, 0.0, w, h, &solid(rgba(0, 0, 0, 105)));
    let mut t = to_tex(c);
    t.size = (sw, sh).into();
    Some(t)
}

/// Desfoque de caixa (horizontal e vertical) nos pixels pré-multiplicados.
fn box_blur(pm: &mut Pixmap, r: usize) {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let src = pm.data().to_vec();
    let mut tmp = vec![0u8; src.len()];
    let pass = |from: &[u8], to: &mut [u8], horizontal: bool| {
        let (n, m) = if horizontal { (h, w) } else { (w, h) };
        for line in 0..n {
            for i in 0..m {
                let mut acc = [0u32; 4];
                let mut cnt = 0u32;
                for k in i.saturating_sub(r)..(i + r + 1).min(m) {
                    let idx = if horizontal { (line * w + k) * 4 } else { (k * w + line) * 4 };
                    for ch in 0..4 {
                        acc[ch] += from[idx + ch] as u32;
                    }
                    cnt += 1;
                }
                let idx = if horizontal { (line * w + i) * 4 } else { (i * w + line) * 4 };
                for ch in 0..4 {
                    to[idx + ch] = (acc[ch] / cnt) as u8;
                }
            }
        }
    };
    pass(&src, &mut tmp, true);
    pass(&tmp, pm.data_mut(), false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use glove_paint::icons::Icon;

    fn app(name: &str, utility: bool) -> App {
        App { name: name.into(), keywords: String::new(), exec: name.to_lowercase(), icon: Icon::Window, glove_id: None, utility, desktop: None }
    }

    /// The Launchpad's pieces go to the GPU as shapes, meshes, letters and kept pictures:
    /// nothing painted on the CPU (the band with its name and with the rename field, its
    /// bottom edge and glow, the search field, the dots, a tile and the empty search).
    #[test]
    fn launchpad_pieces_are_gpu() {
        use glove_paint::gpu::GCmd;
        let Some(f) = Fonts::load_system() else { return };
        let l = Layout::new(Rectangle::new((0, 0).into(), (1280, 800).into()));
        let apps = vec![app("Alfa", false), app("Beta", false)];
        let folder = Folder { id: 1, name: Some("Utilitários".into()), apps: vec![0, 1], utilities: false };
        for sc in [1.0, 1.25, 2.0] {
            let (_, _, w, _) = l.tex;
            let b = Band { top: NOTCH, h: 300.0, full_h: 300.0, up: 0.0, split: NOTCH, notch_x: 200.0, rows: 1, pages: 1 };
            let title = (24.0, NOTCH + 8.0, 160.0, 24.0);
            glove_paint::chrome::set_chrome_gpu(true);
            let mut pieces: Vec<(&str, Canvas)> = Vec::new();
            for (name, rename) in [("band", None), ("band+rename", Some(("Nova".to_string(), false))), ("band+fresh", Some(("Nova".to_string(), true)))] {
                let mut c = glove_paint::chrome::gpu_canvas(w, 300.0 + NOTCH, sc).unwrap();
                draw_band(&mut c, &f, &l, &b, (0.0, 0.0), "Utilitários", rename.as_ref(), true, title, true);
                pieces.push((name, c));
            }
            let mut c = glove_paint::chrome::gpu_canvas(w, 10.0, sc).unwrap();
            draw_band_bottom(&mut c, w, 10.0, 10.0);
            pieces.push(("bottom", c));
            for (name, fresh) in [("rename", false), ("rename+fresh", true)] {
                let mut c = glove_paint::chrome::gpu_canvas(160.0, 24.0, sc).unwrap();
                draw_rename(&mut c, &f, "Nova", fresh, true, (0.0, 0.0, 160.0, 24.0));
                pieces.push((name, c));
            }
            let mut c = glove_paint::chrome::gpu_canvas(64.0, 64.0, 1.0).unwrap();
            draw_glow(&mut c);
            pieces.push(("glow", c));
            pieces.push(("field", draw_field(&f, "", true, sc).unwrap()));
            pieces.push(("field+query", draw_field(&f, "term", true, sc).unwrap()));
            pieces.push(("dots", dots_canvas(3, 1, 1.0, sc).unwrap()));
            pieces.push(("app", draw_tile(&f, &l, &apps, Item::App(0), None, sc, tile_margin(&l), true).unwrap()));
            pieces.push(("folder", draw_tile(&f, &l, &apps, Item::Folder(1), Some(&folder), sc, tile_margin(&l), true).unwrap()));
            glove_paint::chrome::set_chrome_gpu(false);
            for (name, mut c) in pieces {
                let cmds = c.take_gpu();
                let images: usize = cmds.iter().filter_map(|c| match c { GCmd::Image { w, h, .. } => Some((*w * *h) as usize), _ => None }).sum();
                assert!(!cmds.is_empty(), "{name} at {sc}: recorded");
                assert_eq!(images, 0, "{name} at {sc}: nothing painted on the CPU");
            }
        }
    }

    #[test]
    fn os_apps_lidos_numa_thread_chegam_como_a_grade_mostra() {
        let mut all = app("Todos os Apps", false);
        all.glove_id = Some(glove_config::ALL_APPS_ID.into());
        let rx = read_apps_in_thread(move || vec![app("Zebra", false), all, app("Ábaco", false), app("caderno", true)]);
        let apps = rx.recv_timeout(Duration::from_secs(5)).expect("a leitura chega");
        // Sorted as the grid shows them (no accents, no case), without the "all apps" item.
        let names: Vec<&str> = apps.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Ábaco", "caderno", "Zebra"]);
        // One reading, one list: the thread ends and the channel closes.
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_err());
    }

    #[test]
    fn arrumacao_padrao_e_guardada() {
        let apps = sorted_apps(vec![app("Zeta", false), app("Monitor", true), app("Alfa", false)]);
        assert_eq!(apps[0].name, "Alfa");
        let mut id = 0;
        // Sem nada guardado: a pasta dos utilitários e os outros em ordem alfabética.
        let top = arrange(&apps, None, &mut id);
        assert!(matches!(&top[0], Entry::Folder(f) if f.utilities && f.apps == vec![1]));
        assert_eq!(&top[1..], &[Entry::App(0), Entry::App(2)]);
        // Guarda e lê de volta igual.
        let json = to_json(&top, &apps);
        let again = arrange(&apps, Some(&json), &mut id);
        assert_eq!(again.iter().map(|e| e.item()).count(), 3);
        assert!(matches!(&again[0], Entry::Folder(f) if f.utilities && f.apps == vec![1]));
        // Uma pasta do usuário com nome, um app que saiu e um app novo (vai para o fim).
        let saved = serde_json::json!({"items": ["exec:zeta", {"name": "Jogos", "apps": ["exec:alfa", "exec:sumiu"]}]});
        let apps2 = sorted_apps(vec![app("Zeta", false), app("Monitor", true), app("Alfa", false), app("Beta", false)]);
        let top = arrange(&apps2, Some(&saved), &mut id);
        // Alfa, Beta, Monitor, Zeta: Zeta = 3, Alfa = 0, Beta = 1, Monitor = 2.
        assert_eq!(top[0], Entry::App(3));
        assert!(matches!(&top[1], Entry::Folder(f) if f.name.as_deref() == Some("Jogos") && f.apps == vec![0]));
        // Sem pasta de utilitários guardada: o utilitário fica solto, no fim, com o novo.
        assert_eq!(&top[2..], &[Entry::App(1), Entry::App(2)]);
        // Pasta que ficou vazia some.
        let saved = serde_json::json!({"items": [{"name": "Vazia", "apps": ["exec:sumiu"]}]});
        assert!(arrange(&apps2, Some(&saved), &mut id).iter().all(|e| matches!(e, Entry::App(_))));
    }

    #[test]
    fn busca() {
        let apps = sorted_apps(vec![app("Zeta", false), app("Monitor", true), app("Alfa", false)]);
        assert_eq!(search(&apps, "mon"), vec![1]);
        assert!(search(&apps, "xyz").is_empty());
    }

    #[test]
    fn possibilidades_do_arrasto() {
        let t0 = Instant::now();
        let mut d = Drag { entry: Entry::App(0), origin: Origin::Main(0), in_folder: false, pos: (0.0, 0.0), grab: (0.0, 0.0), gap: 0, cand: None, merge: None, edge: None };
        // Parado pouco tempo sobre um lugar: ainda não abre espaço.
        set_cand(&mut d, Some(Cand::Move(3)), t0);
        set_cand(&mut d, Some(Cand::Move(3)), t0 + Duration::from_millis(50));
        assert_eq!(d.gap, 0);
        set_cand(&mut d, Some(Cand::Move(3)), t0 + DWELL_MOVE);
        assert_eq!(d.gap, 3);
        // Sobre um ícone: vira pasta só depois de parar um pouco; mudar de ideia desfaz.
        set_cand(&mut d, Some(Cand::Merge(1)), t0);
        assert_eq!(d.merge, None);
        set_cand(&mut d, Some(Cand::Merge(1)), t0 + DWELL_MERGE);
        assert_eq!(d.merge, Some(1));
        set_cand(&mut d, None, t0 + DWELL_MERGE);
        assert_eq!(d.merge, None);
    }

    #[test]
    fn seven_by_five_with_bigger_icons() {
        // 1536 × 864 points (Full HD at 1.25): still 7 × 5, icons over 72 points.
        let l = Layout::new(Rectangle::new((0, 24).into(), (1536, 780).into()));
        assert_eq!((l.cols, l.rows), (7, 5));
        assert!(l.icon > 72.0 && l.icon <= 128.0, "icon {}", l.icon);
        assert!(l.y + 5.0 * l.tile_h <= 24.0 + 780.0);
        // A small screen: the icons shrink, never below 48.
        let s = Layout::new(Rectangle::new((0, 22).into(), (1024, 690).into()));
        assert_eq!((s.cols, s.rows), (7, 5));
        assert!(s.icon >= 48.0);
        // 80 items: 3 pages of 35, 35 and 10.
        assert_eq!(80usize.div_ceil(l.per_page()), 3);
        // A folder with 30 apps: 2 pages of 21 and 9.
        assert_eq!(30usize.div_ceil(FOLDER_PER), 2);
    }

    #[test]
    fn grade() {
        let l = Layout::new(Rectangle::new((0, 22).into(), (1280, 700).into()));
        assert_eq!((l.cols, l.rows, l.per_page()), (7, 5, 35));
        assert!(l.x >= 0.0 && l.x + l.cols as f32 * l.tile_w <= 1280.0);
        assert!(l.dots_y() <= 722.0);
        assert_eq!(l.tile_at(l.x + 1.0, l.y + 1.0), Some(0));
        assert_eq!(l.tile_at(l.x + l.tile_w + 1.0, l.y + l.tile_h + 1.0), Some(l.cols + 1));
        assert_eq!(l.tile_at(l.x - 1.0, l.y), None);
        let b = Band { top: 300.0, h: 100.0, full_h: 100.0, up: 0.0, split: 300.0, notch_x: 0.0, rows: 1, pages: 1 };
        assert_eq!((b.shift(200.0), b.shift(300.0)), (200.0, 400.0));
    }

    /// Large tiles (a 4K screen): the margin is taller than the band's padding, and the
    /// folder's apps still jiggle in the edit mode.
    #[test]
    fn large_tiles_jiggle_in_an_open_folder() {
        for tile_h in [110.0_f32, 130.0, 150.0, 190.0] {
            let top = 300.0;
            let bot = top + BAND_TITLE + tile_h + BAND_PAD;
            assert!(super::fits_band(top + BAND_TITLE, tile_h, top, bot), "tile_h {tile_h}");
        }
        assert!(!super::fits_band(250.0, 130.0, 300.0, 500.0));
    }

    /// An empty folder of its own for a test (never the real home).
    fn test_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("glove-all-apps-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// An arrangement as Glove 0.15.1 saved it, with apps under the ids of before 0.15.
    const OLD: &str = r#"{"itens":["glove.Agenda","exec:firefox-esr",{"apps":["glove.Registros","exec:/usr/bin/glove-instalador --now","glove.Terminal"],"nome":null,"utilitarios":true},{"apps":["exec:gimp"],"nome":"Arte","utilitarios":false}]}"#;

    #[test]
    fn todays_app_keys() {
        assert_eq!(current_app_key("glove.Agenda").as_deref(), Some("glove.Calendar"));
        assert_eq!(current_app_key("exec:glove-agenda").as_deref(), Some("exec:glove-calendar"));
        assert_eq!(current_app_key("exec:/opt/glove/glove-musica --play a b").as_deref(), Some("exec:/opt/glove/glove-music --play a b"));
        // Today's keys, other apps, and an old name that is not the program itself.
        for key in ["glove.Calendar", "glove.Files", "exec:glove-calendar", "exec:firefox-esr", "exec:env glove-agenda", "exec:", "glove-agenda", ""] {
            assert_eq!(current_app_key(key), None, "{key}");
        }
    }

    #[test]
    fn converts_old_keys_and_apps() {
        let new = convert_old(OLD).expect("the old arrangement is converted");
        let v: serde_json::Value = serde_json::from_str(&new).unwrap();
        let expected = serde_json::json!({"items": [
            "glove.Calendar",
            "exec:firefox-esr",
            {"name": null, "utilities": true, "apps": ["glove.Console", "exec:/usr/bin/glove-installer --now", "glove.Terminal"]},
            {"name": "Arte", "utilities": false, "apps": ["exec:gimp"]},
        ]});
        assert_eq!(v, expected);
        // Today's format has nothing to change; neither has what is not an arrangement.
        assert_eq!(convert_old(&new), None);
        assert_eq!(convert_old("[1, 2]"), None);
        assert_eq!(convert_old("isto não é json"), None);
        assert_eq!(convert_old(""), None);
        // Today's keys with an app of before: only the app changes.
        assert_eq!(convert_old(r#"{"items":["glove.Correio"]}"#).as_deref(), Some(r#"{"items":["glove.Mail"]}"#));
    }

    #[test]
    fn converted_arrangement_is_the_one_read() {
        // What `to_json` writes is what `convert_old` produces: the arrangement comes back whole.
        let mut glove = app("Agenda", false);
        glove.glove_id = Some("glove.Calendar".into());
        let apps = sorted_apps(vec![glove, app("Firefox-esr", false), app("Gimp", false)]);
        let saved: serde_json::Value = serde_json::from_str(&convert_old(OLD).unwrap()).unwrap();
        let mut id = 0;
        let top = arrange(&apps, Some(&saved), &mut id);
        // Agenda = 0, Firefox-esr = 1, Gimp = 2; the utilities that are gone leave no folder.
        assert_eq!(&top[..2], &[Entry::App(0), Entry::App(1)]);
        assert!(matches!(&top[2], Entry::Folder(f) if f.name.as_deref() == Some("Arte") && !f.utilities && f.apps == vec![2]));
        assert_eq!(top.len(), 3);
        assert_eq!(convert_old(&to_json(&top, &apps).to_string()), None);
    }

    #[test]
    fn moves_and_converts_the_old_file_once() {
        let d = test_dir("old");
        std::fs::write(d.join("grade.json"), OLD).unwrap();
        let v = load_saved(&d).expect("the old file is read");
        assert_eq!(v["items"][0], "glove.Calendar");
        assert_eq!(v["items"][2]["utilities"], true);
        assert!(v.get("itens").is_none());
        assert!(!d.join("grade.json").exists());
        let stored = std::fs::read_to_string(d.join("all-apps.json")).unwrap();
        assert!(!stored.contains("itens") && !stored.contains("nome") && !stored.contains("utilitarios") && !stored.contains("glove.Agenda"));
        // The second time there is nothing left to do.
        assert_eq!(load_saved(&d), Some(v));
        assert_eq!(std::fs::read_to_string(d.join("all-apps.json")).unwrap(), stored);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn leaves_todays_file_alone() {
        let d = test_dir("new");
        // Spaced by hand, to tell a rewrite apart; the old file beside it stays where it is.
        let text = "{ \"items\": [ \"glove.Calendar\", { \"name\": \"Arte\", \"utilities\": false, \"apps\": [ \"exec:gimp\" ] } ] }\n";
        std::fs::write(d.join("all-apps.json"), text).unwrap();
        std::fs::write(d.join("grade.json"), OLD).unwrap();
        let v = load_saved(&d).unwrap();
        assert_eq!(v["items"][1]["name"], "Arte");
        assert_eq!(std::fs::read_to_string(d.join("all-apps.json")).unwrap(), text);
        assert!(d.join("grade.json").exists());
        // Nothing saved yet: nothing is created (the first arrangement is the default one).
        let empty = test_dir("empty");
        assert!(load_saved(&empty).is_none());
        assert!(!empty.join("all-apps.json").exists());
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&empty);
    }
}
