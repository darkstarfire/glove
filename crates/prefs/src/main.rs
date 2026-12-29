//! Preferências do Glove. Cada mudança é salva no config.toml e o
//! compositor aplica na hora.

use glove_config::tr;
use std::time::{Duration, Instant};

use glove_config::KEYBOARD_LAYOUTS as LAYOUTS;

use glove_ui::admin;
mod novo_monitor;
mod atualizar;
mod bluetooth;
mod compart;
mod contas;
mod digital;
mod datahora;
mod inicio;
mod internacional;
mod jogos;
mod keyboards;
mod nearby;
mod outros;
mod padrao;
mod rede;
mod servicos;
mod som;
mod superuser;
mod tema_sistema;

use glove_config::{Config, OutputsInfo};
use glove_ui::{
    paint::{
        draw::*,
        icons::{Icon, PrefKind},
        Color, Variant,
    },
    run, App, Column, Glyph, Menu, MenuItem, Rect, TableRow, TableState, TableStyle, Ticks, Ui, WindowOptions, SEGMENT_H, SEGMENT_W,
};

const W: u32 = 660;
const H: u32 = 480;
/// A janela "Adicionar Teclado" (o catálogo de layouts do sistema).
const JANELA_TECLADO: u32 = 1;
/// The editor of custom keyboards.
const KEYBOARD_WIN: u32 = 2;
/// The writing of the firmware of one.
const FIRMWARE_WIN: u32 = 3;
const TOOLBAR_H: f32 = 78.0;
/// Intervalo mínimo entre gravações da configuração enquanto se arrasta um slider.
const SAVE_EVERY: Duration = Duration::from_millis(150);
/// The beat of the panes that follow the system (monitors, sound, network, Bluetooth).
const BATIDA: Duration = Duration::from_secs(2);
/// With a reading of the Network or Bluetooth pane under way (in a thread), how soon the
/// window looks whether it arrived.
const LEITURA: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Pane {
    /// A grade com todos os painéis ("Mostrar Todos").
    Todos,
    Aparencia,
    Mesa,
    Monitor,
    Som,
    Energia,
    Rede,
    DataHora,
    Inicio,
    Acesso,
    Contas,
    Internacional,
    Compart,
    Midia,
    Padrao,
    Bluetooth,
    Perto,
    Atualizacao,
    Inicializacao,
    Fala,
    Impressao,
    Dock,
    Teclado,
    Mouse,
    Trackpad,
    Terminal,
    Seguranca,
    Busca,
    Expose,
    Telas,
    Jogos,
}

/// Categorias da grade (como no 10.4). As vazias não aparecem.
const CATEGORIES: [&str; 4] = ["Pessoal", "Hardware", "Internet e Rede", "Sistema"];

struct PaneInfo {
    pane: Pane,
    /// Argumento do glove-prefs (e nome nos favoritos).
    id: &'static str,
    icon: Icon,
    name: &'static str,
    category: usize,
    /// Palavras que a busca também encontra.
    keywords: &'static str,
}

const PANES: [PaneInfo; 30] = [
    PaneInfo { pane: Pane::Mesa, id: "desktop", icon: Icon::Pref(PrefKind::Desktop), name: "Mesa e Protetor de Tela", category: 0, keywords: "papel de parede fundo imagem cor sólida foto protetor de tela cantos ativos aurora estrelas bolhas" },
    PaneInfo { pane: Pane::Telas, id: "system-screens", icon: Icon::Pref(PrefKind::LoginScreen), name: "Telas do Sistema", category: 3, keywords: "login entrar bloqueio bloquear tela saída sair abertura splash plymouth boot desligar tema moderno clássico" },
    PaneInfo { pane: Pane::Aparencia, id: "appearance", icon: Icon::Pref(PrefKind::Appearance), name: "Aparência", category: 0, keywords: "cor destaque tema seleção barra de rolagem grafite azul itens recentes minimizar clique duplo título efeitos placa de vídeo processador desenho" },
    PaneInfo { pane: Pane::Dock, id: "dock", icon: Icon::Pref(PrefKind::Dock), name: "Dock", category: 0, keywords: "tamanho ampliação ocultar automaticamente posição esquerda direita minimizar efeito" },
    PaneInfo { pane: Pane::Monitor, id: "displays", icon: Icon::Display, name: "Monitores", category: 1, keywords: "tela resolução escala tamanho hz frequência monitores" },
    PaneInfo { pane: Pane::Som, id: "sound", icon: Icon::Pref(PrefKind::Sound), name: "Som", category: 1, keywords: "volume mudo alto-falante fone saída entrada microfone alerta efeitos sonoros" },
    PaneInfo { pane: Pane::Energia, id: "energy", icon: Icon::Pref(PrefKind::Energy), name: "Economizador de Energia", category: 1, keywords: "repouso dormir suspender tela apagar bateria tomada adaptador brilho senha energia" },
    PaneInfo { pane: Pane::Teclado, id: "keyboard", icon: Icon::Pref(PrefKind::Keyboard), name: "Teclado", category: 1, keywords: "layout idioma repetição de teclas abnt2 digitação atalhos de teclado combinação exposé captura bloquear" },
    PaneInfo { pane: Pane::Mouse, id: "mouse", icon: Icon::Mouse, name: "Mouse", category: 1, keywords: "velocidade rastreamento ponteiro rolagem clique duplo botão principal canhoto" },
    PaneInfo { pane: Pane::Trackpad, id: "trackpad", icon: Icon::Trackpad, name: "Trackpad", category: 1, keywords: "toque tocar para clicar rolagem natural dois dedos touchpad" },
    PaneInfo { pane: Pane::Rede, id: "network", icon: Icon::Pref(PrefKind::Network), name: "Rede", category: 2, keywords: "wi-fi wifi internet sem fio ethernet cabo ip dhcp dns roteador senha conectar" },
    PaneInfo { pane: Pane::DataHora, id: "date-time", icon: Icon::Pref(PrefKind::DateTime), name: "Data e Hora", category: 3, keywords: "relógio hora fuso horário calendário ntp automático segundos 24 horas barra de menu" },
    PaneInfo { pane: Pane::Contas, id: "accounts", icon: Icon::Pref(PrefKind::Accounts), name: "Contas", category: 3, keywords: "usuário conta senha nome imagem retrato foto itens de início abrir ao entrar autostart serviços systemd memória desempenho" },
    PaneInfo { pane: Pane::Inicio, id: "login-items", icon: Icon::Pref(PrefKind::LoginItems), name: "Itens de Início", category: 3, keywords: "abrir ao entrar inicialização iniciar junto autostart programas aplicativos serviços systemd memória desempenho" },
    PaneInfo { pane: Pane::Internacional, id: "international", icon: Icon::Pref(PrefKind::International), name: "Internacional", category: 0, keywords: "idioma língua formatos data número moeda região menu de entrada layout teclado" },
    PaneInfo { pane: Pane::Acesso, id: "accessibility", icon: Icon::Pref(PrefKind::Access), name: "Acesso Universal", category: 3, keywords: "zoom ampliar lupa inverter cores branco no preto cinza contraste cursor grande visão acessibilidade" },
    PaneInfo { pane: Pane::Midia, id: "removable-media", icon: Icon::Pref(PrefKind::Removable), name: "Mídia Removível", category: 1, keywords: "pendrive usb disco externo cartão cd dvd abrir automaticamente" },
    PaneInfo { pane: Pane::Bluetooth, id: "bluetooth", icon: Icon::Pref(PrefKind::Wireless), name: "Bluetooth", category: 2, keywords: "fone teclado mouse sem fio parear conectar aparelho" },
    PaneInfo { pane: Pane::Perto, id: "nearby", icon: Icon::Pref(PrefKind::Nearby), name: "Aparelhos por Perto", category: 2, keywords: "computadores perto encontrar parear glove rede código visível outro computador teclado mouse compartilhar lado seta" },
    PaneInfo { pane: Pane::Compart, id: "sharing", icon: Icon::Pref(PrefKind::Sharing), name: "Compartilhamento", category: 2, keywords: "nome do computador ssh sessão remota samba arquivos impressoras rede" },
    PaneInfo { pane: Pane::Padrao, id: "default-apps", icon: Icon::Pref(PrefKind::DefaultApps), name: "Aplicativos Padrão", category: 3, keywords: "navegador e-mail abrir com texto imagens pdf música vídeo padrão" },
    PaneInfo { pane: Pane::Impressao, id: "printing", icon: Icon::Pref(PrefKind::Printer), name: "Impressão", category: 1, keywords: "impressora imprimir cups fila padrão" },
    PaneInfo { pane: Pane::Atualizacao, id: "software-update", icon: Icon::Pref(PrefKind::Update), name: "Atualização de Software", category: 3, keywords: "atualizar pacotes apt sistema versão upgrade" },
    PaneInfo { pane: Pane::Inicializacao, id: "startup-disk", icon: Icon::Pref(PrefKind::StartupDisk), name: "Disco de Inicialização", category: 3, keywords: "boot iniciar sistema operacional uefi reiniciar disco" },
    PaneInfo { pane: Pane::Fala, id: "speech", icon: Icon::Pref(PrefKind::Speech), name: "Fala", category: 3, keywords: "voz ler em voz alta falar sintetizador" },
    PaneInfo { pane: Pane::Terminal, id: "terminal", icon: Icon::Terminal, name: "Terminal", category: 3, keywords: "fonte shell linha de comando" },
    PaneInfo { pane: Pane::Seguranca, id: "security", icon: Icon::Pref(PrefKind::Security), name: "Segurança", category: 0, keywords: "senha bloquear repouso protetor sair encerrar sessão inatividade firewall ufw proteção impressão digital biometria dedo leitor mudar criar trocar" },
    PaneInfo { pane: Pane::Busca, id: "search", icon: Icon::Search, name: "Busca Rápida", category: 0, keywords: "spotlight buscar procurar categorias privacidade pastas excluir resultados" },
    PaneInfo { pane: Pane::Jogos, id: "games", icon: Icon::Chess, name: "Jogos", category: 3, keywords: "jogos jogar steam proton gamemode mangohud vkcube vulkan games" },
    PaneInfo { pane: Pane::Expose, id: "expose", icon: Icon::Pref(PrefKind::Expose), name: "Exposé e Painel", category: 0, keywords: "exposé expose cantos ativos janelas mesa painel de widgets dashboard f9 f10 f11 f12 mesas virtuais desktops workspaces" },
];

fn info(p: Pane) -> Option<&'static PaneInfo> {
    PANES.iter().find(|i| i.pane == p)
}

/// Minúsculas e sem acentos (a busca acha "aparencia" e "Aparência").
fn norm(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Painéis que combinam com a busca (todas as palavras, no nome ou nas palavras-chave).
fn matches(query: &str) -> Vec<Pane> {
    let words: Vec<String> = norm(query).split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return Vec::new();
    }
    PANES
        .iter()
        .filter(|i| {
            // Busca nos dois idiomas: o nome e as palavras em português e traduzidos.
            let hay = norm(&format!("{} {} {} {}", i.name, i.keywords, tr(i.name), tr(i.keywords)));
            words.iter().all(|w| hay.split_whitespace().any(|h| h.starts_with(w.as_str())))
        })
        .map(|i| i.pane)
        .collect()
}

/// Grade: largura de cada célula e altura de cada faixa de categoria.
const CELL_W: f32 = 80.0;
const CELL_H: f32 = 78.0;
const BAND_LABEL: f32 = 22.0;

const SCALES: [f64; 8] = [0.0, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];
/// Tempo para confirmar uma resolução nova antes de voltar à anterior.
const CONFIRM_SECS: u64 = 15;

fn scale_label(v: f64) -> String {
    format!("{}×", format!("{v}").replace('.', glove_config::virgula()))
}

/// "2256x1504@60" -> "2256 × 1504, 60 Hz".
fn mode_label(m: &str) -> String {
    match glove_config::parse_mode(m) {
        Some((w, h, hz)) if hz > 0 => format!("{w} × {h}, {hz} Hz"),
        Some((w, h, _)) => format!("{w} × {h}"),
        None => m.to_string(),
    }
}


const WALLPAPERS: [(&str, &str); 3] = [("waves", "Ondas"), ("aurora", "Aurora"), ("plain", "Liso")];

/// Cores sólidas para a mesa (como a coleção do 10.4, em tons próprios).
const SOLID_COLORS: [(u8, u8, u8); 10] = [
    (38, 84, 160),
    (60, 120, 200),
    (110, 160, 210),
    (40, 110, 90),
    (110, 140, 70),
    (150, 60, 50),
    (200, 140, 60),
    (100, 80, 140),
    (90, 94, 102),
    (170, 172, 178),
];

/// Nome do papel de parede para mostrar ("Ondas", "Cor sólida", "foto.png").
/// As Favoritas têm uma casa a mais (o "+").
fn favorites_source(s: DeskSource) -> bool {
    s == DeskSource::Favorites
}

fn wallpaper_name(style: &str) -> String {
    if glove_config::glove_os_wallpaper().is_some_and(|p| p == style) {
        return "Glove OS".into();
    }
    if let Some((_, n)) = WALLPAPERS.iter().find(|(i, _)| *i == style || (style.is_empty() && *i == "waves")) {
        return tr(n).to_string();
    }
    if style.starts_with("color:") {
        return tr!("Cor sólida").into();
    }
    std::path::Path::new(style).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| style.to_string())
}

thread_local! {
    /// Altura que sobra na janela além do tamanho do painel, e se o painel a usou.
    /// (the room, taken by the pane, how much of it was taken when not all).
    static GROW: std::cell::Cell<(f32, bool, Option<f32>)> = const { std::cell::Cell::new((0.0, false, None)) };
}

/// Altura a mais para o componente principal do painel (a lista, a caixa de abas),
/// quando a janela foi aumentada: ele soma isto à própria altura e o painel ocupa a
/// janela toda. Em cada painel, só uma coisa por nível soma (a caixa e a lista dentro
/// dela, nunca duas listas uma embaixo da outra): o painel tem de crescer exatamente isto.
pub(crate) fn grow() -> f32 {
    GROW.with(|g| {
        let (v, _, part) = g.get();
        g.set((v, true, part));
        v
    })
}

/// A box of tabs that takes the room to spare: its own height is `height`, and the window
/// gives back what the content does not need (see `Ui::tab_box_grow`). When the content
/// itself takes the room (a list inside the tab), the box only fits it.
pub(crate) fn grown_tab_box(ui: &mut Ui, tab: &mut usize, labels: &[&str], height: f32, f: impl FnOnce(&mut Ui)) -> bool {
    let (spare, _, _) = GROW.with(|g| g.get());
    GROW.with(|g| g.set((spare, false, None)));
    let (changed, taken) = ui.tab_box_grow(tab, labels, height, spare, f);
    let inner = GROW.with(|g| g.get().1);
    GROW.with(|g| g.set((spare, true, Some(if inner { spare } else { taken }))));
    changed
}

/// O ffmpeg existe? (Para avisar na coleção de vídeos.)
static FFMPEG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// Duas linhas cruzadas em volta de (cx, cy): um "×" (`diagonal`) ou um "+".
fn cross_path(cx: f32, cy: f32, r: f32, diagonal: bool) -> Option<glove_ui::paint::tiny_skia::Path> {
    let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
    if diagonal {
        pb.move_to(cx - r, cy - r);
        pb.line_to(cx + r, cy + r);
        pb.move_to(cx + r, cy - r);
        pb.line_to(cx - r, cy + r);
    } else {
        pb.move_to(cx - r, cy);
        pb.line_to(cx + r, cy);
        pb.move_to(cx, cy - r);
        pb.line_to(cx, cy + r);
    }
    pb.finish()
}

/// Margens dos painéis dentro da área que rola: (lados, em cima, embaixo).
const PANE_PAD: (f32, f32, f32) = (28.0, 20.0, 20.0);

/// As coleções do painel Mesa, na ordem da lista.
#[derive(Clone, Copy, PartialEq)]
enum DeskSource {
    Favorites,
    Glove,
    Colors,
    Pictures,
    Videos,
}
const DESK_SOURCES: [(DeskSource, &str); 5] = [
    (DeskSource::Favorites, "Favoritas"),
    (DeskSource::Glove, "Imagens do Glove"),
    (DeskSource::Colors, "Cores Sólidas"),
    (DeskSource::Pictures, "Pasta Imagens"),
    (DeskSource::Videos, "Vídeos e Animações"),
];

/// Altura máxima da janela (cabe numa tela de 768 linhas com a barra e o Dock);
/// painel maior ganha rolagem.
const MAX_H: f32 = 640.0;
/// Os layouts escolhíveis: os de sempre, depois os acrescentados ("Adicionar Layout…").
/// (layout, variante, nome, sigla da barra).
fn todos_layouts(k: &glove_config::Keyboard) -> Vec<(String, String, String, String)> {
    let mut v: Vec<(String, String, String, String)> = LAYOUTS.iter().map(|l| (l.0.to_string(), l.1.to_string(), tr(l.2).to_string(), l.3.to_string())).collect();
    for id in &k.extra_layouts {
        let (l, var) = glove_config::split_layout(id);
        if v.iter().any(|x| x.0 == l && x.1 == var) {
            continue;
        }
        let badge = if var.is_empty() { l.to_uppercase() } else { format!("{}+", l.to_uppercase()) };
        v.push((l.to_string(), var.to_string(), glove_config::nome_layout(id), badge));
    }
    v
}

/// A grade inteira cabe sem rolagem numa tela de 768 de altura.
const MAX_TODOS_H: f32 = 680.0;

struct Prefs {
    config: Config,
    pane: Pane,
    /// Rolagem do painel (quando ele não cabe na janela), a altura dele no quadro
    /// anterior e o painel em que estava a rolagem.
    pane_scroll: f32,
    pane_h: f32,
    /// Altura do painel sem o que ele cresceu para ocupar a janela (o mínimo da janela).
    pane_natural: f32,
    /// Frames in a row whose size was not sent (the pane was measured again).
    remeasured: u8,
    pane_scrolled: Option<Pane>,
    /// Imagens PNG encontradas em ~/Imagens (para usar de papel de parede).
    images: Vec<std::path::PathBuf>,
    /// Vídeos e GIF (Vídeos e Imagens), para papel de parede animado.
    videos: Vec<std::path::PathBuf>,
    /// Modo "um por monitor": o monitor cujo papel se está escolhendo.
    desk_monitor: usize,
    /// Monitores conectados (escritos pelo compositor).
    outputs: Option<OutputsInfo>,
    /// Resolução nova esperando confirmação: (monitor e resolução anteriores, prazo).
    confirm: Option<(String, String, Instant)>,
    /// Organização dos monitores antes da mudança (volta junto com a resolução).
    confirm_arrangement: Option<String>,
    /// Ajustes dos outros monitores antes da mudança.
    confirm_others: Option<std::collections::BTreeMap<String, glove_config::OtherMonitor>>,
    /// Monitor escolhido em "Ajustar o monitor" (vazio = o principal).
    mon_target: String,
    /// Fontes de largura fixa instaladas (lidas ao abrir o painel Terminal).
    mono_fonts: Option<Vec<String>>,
    /// Temas de ícones instalados: (pasta, nome).
    icon_themes: Option<Vec<(String, String)>>,
    /// Aba aberta no painel Teclado.
    kbd_tab: usize,
    /// Custom keyboards: what is inside the keyboard (the fourth tab, with one connected).
    keyboards: keyboards::Keyboards,
    /// "Adicionar Layout…": aberto, e a busca no catálogo do sistema.
    layout_add: bool,
    layout_busca: String,
    /// Prévia das telas do sistema: 0 bloqueio, 1 saída, 2 início.
    telas_previa: usize,
    /// Grupos abertos no painel Atalhos.
    open_groups: [bool; 6],
    /// Aba do painel Som e os dispositivos (None = sem PipeWire).
    sound_tab: usize,
    /// The last 2 s beat (the short beats between, of a reading under way, only take it).
    beat: Option<Instant>,
    /// A reading of the Network or Bluetooth pane changed it at this beat.
    mudou: bool,
    /// Leitura dos dispositivos de som em andamento (numa thread).
    audio_rx: Option<std::sync::mpsc::Receiver<Option<som::Snapshot>>>,
    /// An output or input being switched (the profile of the card may change): the
    /// readings wait for it, so the list does not jump back.
    audio_switch: Option<std::sync::mpsc::Receiver<bool>>,
    /// The list of outputs or inputs (scroll).
    sound_table: TableState,
    /// Gravação da configuração adiada (arrastando um slider) e a hora da última.
    save_pending: std::cell::Cell<bool>,
    last_save: std::cell::Cell<Instant>,
    /// Painel de energia: aba e "configurações para" (0 tomada, 1 bateria).
    energy_tab: usize,
    energy_source: usize,
    rede: rede::Rede,
    datahora: datahora::DataHora,
    inicio: inicio::Inicio,
    /// Firewall: a folha da senha, o comando rodando e o erro, se houve.
    fw_ask: Option<(Vec<String>, admin::Prompt)>,
    fw_job: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    fw_message: Option<String>,
    contas: contas::Contas,
    digitais: digital::Digitais,
    internacional: internacional::Internacional,
    compart: compart::Compart,
    padrao: padrao::Padrao,
    bluetooth: bluetooth::Bluetooth,
    nearby: nearby::Nearby,
    atualizacao: outros::Atualizacao,
    /// "Usar a aparência em todo o sistema": a senha e o trabalho de administrador.
    tema_sistema: tema_sistema::TemaSistema,
    inicializacao: outros::Inicializacao,
    fala: outros::Fala,
    impressao: outros::Impressao,
    audio: Option<som::Snapshot>,
    /// Aba do Acesso Universal.
    access_tab: usize,
    /// Aba do painel Mesa e Protetor de Tela.
    desk_tab: usize,
    /// Hora de abrir (para animar a prévia do protetor).
    started: Instant,
    /// Coleção escolhida no painel Mesa (`DESK_SOURCES`, pela posição na lista).
    desk_source: usize,
    /// Rolagem das miniaturas e a coleção a que ela se refere.
    desk_scroll: f32,
    desk_scroll_source: usize,
    /// Escolhendo uma imagem para as Favoritas (a folha Abrir).
    desk_file: Option<glove_ui::FileBrowser>,
    /// Miniaturas de papel de parede já desenhadas.
    thumbs: std::collections::HashMap<String, Option<glove_ui::paint::draw::Canvas>>,
    /// Histórico das setas da barra.
    back: Vec<Pane>,
    forward: Vec<Pane>,
    /// Texto da busca da barra.
    search: String,
    /// Busca Rápida: pasta escolhida na lista da privacidade e a que vai entrar.
    busca_sel: Option<usize>,
    busca_nova: String,
    clip_sel: Option<usize>,
    snip_list: Option<Vec<glove_config::snippets::Snippet>>,
    snip_sel: Option<usize>,
    snip_name: String,
    snip_keyword: String,
    snip_text: glove_ui::TextBuffer,
    clip_new: String,
    /// Quick Search pane: the tab, and for web shortcuts and commands the chosen row and
    /// the name and value being typed.
    busca_tab: usize,
    busca_entry: [(Option<usize>, String, String); 2],
    /// Menu de contexto de um painel da grade: (posição, painel).
    ctx: Option<((f32, f32), Pane)>,
}

/// Grupos de atalhos (como no painel de atalhos do 10.4).
const SHORTCUT_GROUPS: [(&str, &[&str]); 6] = [
    ("Janelas", &["close", "minimize", "zoom", "fullscreen", "cycle", "expose_all", "expose_app", "expose_desktop", "dashboard", "apps", "cycle_windows"]),
    ("Arrumar janelas", &["tile_left_half", "tile_right_half", "tile_top_half", "tile_bottom_half", "tile_top_left", "tile_top_right", "tile_bottom_left", "tile_bottom_right", "tile_first_third", "tile_center_third", "tile_last_third", "tile_first_two_thirds", "tile_last_two_thirds"]),
    ("Tamanho e monitor da janela", &["tile_maximize", "tile_almost_maximize", "tile_center", "tile_maximize_height", "tile_maximize_width", "tile_larger", "tile_smaller", "tile_next_display", "tile_prev_display", "tile_restore"]),
    ("Mesas virtuais", &["desk_prev", "desk_next", "desk_move_prev", "desk_move_next"]),
    ("Aplicativos", &["terminal", "preferences", "search", "hide", "hide_others"]),
    ("Sistema", &["screenshot", "screenshot_area", "clipboard_history", "paste_sequence", "emoji_picker", "snippets", "record_screen", "record_area", "record_toggle", "force_quit", "lock", "input_next", "zoom_toggle", "zoom_in", "zoom_out", "invert_colors", "quit"]),
];

impl Prefs {
    fn new() -> Self {
        let mut p = Self::build();
        let pedido = std::env::args().nth(1).unwrap_or_default();
        if pedido == "screensaver" {
            p.desk_tab = 1;
        }
        if pedido == "services" {
            p.inicio.view = 1;
        }
        if p.pane == Pane::Contas {
            p.contas.refresh();
            p.inicio.refresh();
        }
        if p.pane == Pane::Seguranca {
            p.contas.refresh();
        }
        if p.pane == Pane::Rede {
            p.rede.pedir(true);
        }
        if p.pane == Pane::DataHora {
            p.datahora.refresh();
        }
        if p.pane == Pane::Inicio {
            p.inicio.refresh();
        }
        // "glove-prefs network --join REDE" (do menu Wi-Fi): já pede a senha dela.
        let args: Vec<String> = std::env::args().collect();
        if let Some(ssid) = args.iter().position(|a| a == "--join").and_then(|i| args.get(i + 1)) {
            p.rede.show = 1 + rede_wifi_index();
            p.rede.prompt = Some((ssid.clone(), String::new()));
        }
        p
    }

    fn build() -> Self {
        let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let mut images = Vec::new();
        let mut videos = Vec::new();
        let ext = |p: &std::path::Path| p.extension().and_then(|x| x.to_str()).map(|x| x.to_ascii_lowercase()).unwrap_or_default();
        for d in [tr!("Imagens"), "Pictures", tr!("Vídeos"), "Videos"] {
            if let Ok(rd) = std::fs::read_dir(home.join(d)) {
                for e in rd.flatten() {
                    let p = e.path();
                    let x = ext(&p);
                    if ["png", "jpg", "jpeg", "webp"].contains(&x.as_str()) {
                        images.push(p);
                    } else if glove_ui::paint::wallpaper::ANIMATED.contains(&x.as_str()) {
                        videos.push(p);
                    }
                }
            }
        }
        images.sort();
        images.dedup();
        videos.sort();
        videos.dedup();
        let arg = std::env::args().nth(1).unwrap_or_default();
        // "shortcuts" é a segunda aba do Teclado (como no 10.4).
        let (pane, kbd_tab) = match arg.as_str() {
            "shortcuts" => (Pane::Teclado, 1),
            "input-menu" => (Pane::Teclado, 2),
            "screensaver" => (Pane::Mesa, 0),
            "services" => (Pane::Inicio, 0),
            a => (PANES.iter().find(|i| i.id == a).map_or(Pane::Todos, |i| i.pane), 0),
        };
        Self {
            config: Config::load(),
            pane,
            pane_scroll: 0.0,
            pane_h: 0.0,
            pane_natural: f32::MAX,
            remeasured: 0,
            pane_scrolled: None,
            images,
            videos,
            desk_monitor: 0,
            outputs: OutputsInfo::load(),
            confirm: None,
            confirm_arrangement: None,
            confirm_others: None,
            mon_target: String::new(),
            mono_fonts: None,
            icon_themes: None,
            kbd_tab,
            keyboards: Default::default(),
            layout_add: false,
            layout_busca: String::new(),
            telas_previa: 0,
            open_groups: [true, false, false, false, false, false],
            desk_source: 0,
            desk_scroll: 0.0,
            desk_scroll_source: 0,
            desk_file: None,
            desk_tab: 0,
            started: Instant::now(),
            access_tab: 0,
            sound_tab: 0,
            beat: None,
            mudou: false,
            audio_rx: (pane == Pane::Som).then(som::status_async),
            save_pending: std::cell::Cell::new(false),
            last_save: std::cell::Cell::new(Instant::now() - Duration::from_secs(1)),
            energy_tab: 0,
            energy_source: usize::from(on_battery()),
            rede: rede::Rede::default(),
            datahora: datahora::DataHora::default(),
            inicio: inicio::Inicio::default(),
            fw_ask: None,
            fw_job: None,
            tema_sistema: Default::default(),
            fw_message: None,
            contas: contas::Contas::default(),
            digitais: digital::Digitais::default(),
            internacional: internacional::Internacional::default(),
            compart: compart::Compart::default(),
            padrao: padrao::Padrao::default(),
            bluetooth: bluetooth::Bluetooth::default(),
            nearby: nearby::Nearby::default(),
            atualizacao: Default::default(),
            inicializacao: Default::default(),
            fala: Default::default(),
            impressao: Default::default(),
            audio: None,
            audio_switch: None,
            sound_table: TableState::default(),
            thumbs: std::collections::HashMap::new(),
            back: Vec::new(),
            forward: Vec::new(),
            search: String::new(),
            busca_sel: None,
            busca_nova: String::new(),
            clip_sel: None,
            snip_list: None,
            snip_sel: None,
            snip_name: String::new(),
            snip_keyword: String::new(),
            snip_text: glove_ui::TextBuffer::new(String::new()),
            clip_new: String::new(),
            busca_tab: 0,
            busca_entry: Default::default(),
            ctx: None,
        }
    }

    /// Abre um painel, guardando o atual para a seta Voltar.
    fn go(&mut self, p: Pane) {
        if p != self.pane {
            self.back.push(self.pane);
            self.forward.clear();
            self.pane = p;
            self.ctx = None;
            if p == Pane::Som {
                self.audio_rx = Some(som::status_async());
            }
            if p == Pane::Rede {
                self.rede.pedir(true);
            }
            if p == Pane::DataHora {
                self.datahora.refresh();
            }
            if p == Pane::Inicio {
                self.inicio.refresh();
            }
            if p == Pane::Contas {
                self.contas.refresh();
                self.inicio.refresh();
            }
            if p == Pane::Seguranca {
                self.digitais.refresh();
                self.contas.refresh();
            }
            if p == Pane::Compart {
                self.compart.refresh();
            }
            if p == Pane::Padrao {
                self.padrao.refresh();
            }
            if p == Pane::Bluetooth {
                self.bluetooth.pedir(true);
            }
        }
    }

    fn favorites(&self) -> Vec<&'static PaneInfo> {
        self.config.prefs_favorites.iter().filter_map(|f| PANES.iter().find(|i| i.id == f)).collect()
    }

    fn toggle_favorite(&mut self, p: Pane) {
        let Some(i) = info(p) else { return };
        let favs = &mut self.config.prefs_favorites;
        if let Some(at) = favs.iter().position(|f| f == i.id) {
            favs.remove(at);
        } else {
            favs.push(i.id.to_string());
        }
        self.save();
    }

    /// Grava a configuração (os outros apps e o Glove aplicam na hora). Arrastando
    /// um slider, grava no máximo a cada 150 ms; o resto fica para `flush_save`.
    fn save(&self) {
        if self.last_save.get().elapsed() < SAVE_EVERY {
            self.save_pending.set(true);
            return;
        }
        self.save_now();
    }

    fn save_now(&self) {
        self.save_pending.set(false);
        self.last_save.set(Instant::now());
        if let Err(e) = self.config.save() {
            eprintln!("glove-prefs: não consegui salvar: {e}");
        }
    }

    /// Grava o que ficou adiado (ao soltar o mouse ou passado o intervalo).
    fn flush_save(&self, ui: &mut Ui) {
        if !self.save_pending.get() {
            return;
        }
        if !ui.mouse_down() || self.last_save.get().elapsed() >= SAVE_EVERY {
            self.save_now();
        } else {
            ui.wake_after(SAVE_EVERY);
        }
    }

    /// Barra: setas, "Mostrar Todos", os favoritos e a busca (10.2 + 10.4).
    fn toolbar(&mut self, ui: &mut Ui) {
        let w = ui.c.w;
        // Faixa clara com brilho, separada do conteúdo por uma linha.
        ui.c.fill_rect(0.0, 0.0, w, TOOLBAR_H, &vgrad(0.0, TOOLBAR_H, &[(0.0, rgba(250, 250, 250, 255)), (1.0, rgba(214, 214, 218, 255))]));
        ui.c.pinstripes(0.0, 0.0, w, TOOLBAR_H, rgba(255, 255, 255, 0), rgba(255, 255, 255, 70));
        ui.c.hline(0.0, TOOLBAR_H - 1.0, w, rgba(120, 120, 124, 255));
        let mid = 10.0 + 58.0 / 2.0;
        let nav = [!self.back.is_empty(), !self.forward.is_empty()];
        match ui.segmented_in(Rect::new(12.0, mid - SEGMENT_H / 2.0, 2.0 * SEGMENT_W, SEGMENT_H), &[Glyph::Back, Glyph::Forward], None, &nav) {
            Some(0) => {
                if let Some(p) = self.back.pop() {
                    self.forward.push(self.pane);
                    self.pane = p;
                }
            }
            Some(_) => {
                if let Some(p) = self.forward.pop() {
                    self.back.push(self.pane);
                    self.pane = p;
                }
            }
            None => {}
        }
        let favs = self.favorites();
        let mut chosen = None;
        ui.area(Rect::new(12.0 + 2.0 * SEGMENT_W + 10.0, 10.0, w - 340.0, TOOLBAR_H), |ui| {
            ui.spacing(4.0);
            ui.horizontal(|ui| {
                if ui.icon_tile(Icon::Pref(PrefKind::ShowAll), tr!("Mostrar Todos"), false) {
                    chosen = Some(Pane::Todos);
                }
                // Divisória entre "Mostrar Todos" e os favoritos.
                let r = ui.alloc(9.0, 58.0);
                ui.c.vline(r.x + 4.0, r.y + 8.0, 42.0, rgba(0, 0, 0, 40));
                ui.c.vline(r.x + 5.0, r.y + 8.0, 42.0, rgba(255, 255, 255, 160));
                for f in &favs {
                    // Os que não cabem antes da busca ficam de fora.
                    if ui.available_width() < (ui.text_width(tr(f.name), 11.0, false) + 12.0).max(64.0) {
                        break;
                    }
                    if ui.icon_tile(f.icon, tr(f.name), false) {
                        chosen = Some(f.pane);
                    }
                }
            });
        });
        if let Some(p) = chosen {
            self.search.clear();
            self.go(p);
            ui.redraw = true;
        }
        // Busca (como no 10.4): destaca os painéis que combinam.
        let before = self.search.clone();
        ui.search_field_in(Rect::new(w - 172.0, mid - glove_ui::SEARCH_H / 2.0, 160.0, glove_ui::SEARCH_H), &mut self.search, tr!("Buscar"));
        if self.search != before && !self.search.trim().is_empty() && self.pane != Pane::Todos {
            self.go(Pane::Todos);
        }
    }

    /// A grade "Mostrar Todos": uma faixa por categoria, alternando o fundo.
    /// Desenha a partir do ponto atual do layout (dentro da área com rolagem).
    fn show_all(&mut self, ui: &mut Ui) {
        let (ox, oy) = ui.cursor();
        let w = ui.available_width();
        let found = matches(&self.search);
        let searching = !self.search.trim().is_empty();
        let per_row = ((w - 40.0) / CELL_W).floor().max(1.0) as usize;
        let mut y = oy;
        let mut cells: Vec<(Rect, &'static PaneInfo)> = Vec::new();
        let mut band = 0;
        for (ci, cat) in CATEGORIES.iter().enumerate() {
            let cat: &str = tr(cat);
            let items: Vec<&'static PaneInfo> = PANES.iter().filter(|i| i.category == ci).collect();
            if items.is_empty() {
                continue;
            }
            let rows = items.len().div_ceil(per_row);
            let bh = BAND_LABEL + rows as f32 * CELL_H + 6.0;
            if band % 2 == 1 {
                ui.c.fill_rect(ox, y, w, bh, &solid(rgba(236, 236, 238, 255)));
            } else {
                ui.c.fill_rect(ox, y, w, bh, &solid(rgba(250, 250, 250, 255)));
            }
            ui.c.hline(ox, y + bh - 1.0, w, rgba(205, 205, 208, 255));
            ui.fonts.draw(ui.c, cat, ox + 14.0, y + 17.0, 12.0, true, rgba(60, 60, 64, 255));
            for (k, i) in items.into_iter().enumerate() {
                let (col, row) = ((k % per_row) as f32, (k / per_row) as f32);
                cells.push((Rect::new(ox + 20.0 + col * CELL_W, y + BAND_LABEL + row * CELL_H, CELL_W, CELL_H), i));
            }
            y += bh;
            band += 1;
        }
        let draw_cell = |ui: &mut Ui, r: &Rect, i: &PaneInfo, ink: Color| {
            glove_ui::paint::icons::draw(ui.c, ui.fonts, i.icon, r.x + (r.w - 32.0) / 2.0, r.y + 6.0, 32.0, None);
            // Nome em até duas linhas, centrado.
            for (n, l) in wrap2(ui, tr(i.name), r.w - 4.0).iter().enumerate() {
                // Palavra comprida demais ("Compartilhamento") encolhe um pouco para caber.
                let full = ui.text_width(l, 11.0, false);
                let px = if full > r.w - 4.0 { (11.0 * (r.w - 4.0) / full).max(8.5) } else { 11.0 };
                let tw = ui.text_width(l, px, false);
                ui.fonts.draw(ui.c, l, r.x + (r.w - tw) / 2.0, r.y + 52.0 + n as f32 * 13.0, px, false, ink);
            }
        };
        for (r, i) in &cells {
            draw_cell(ui, r, i, rgba(20, 20, 20, 255));
        }
        // Na busca, escurece tudo e acende os painéis encontrados.
        if searching {
            ui.c.fill_rect(ox, oy, w, y - oy, &solid(rgba(0, 0, 0, 120)));
            for (r, i) in cells.iter().filter(|(_, i)| found.contains(&i.pane)) {
                let (cx, cy) = (r.x + r.w / 2.0, r.y + 30.0);
                ui.c.fill(circle(cx, cy, 44.0), &radial(cx, cy, 44.0, &[(0.0, rgba(255, 255, 255, 255)), (0.6, rgba(255, 255, 255, 220)), (1.0, rgba(255, 255, 255, 0))]));
                draw_cell(ui, r, i, rgba(20, 20, 20, 255));
            }
        }
        let mut open = None;
        // Com o menu de contexto aberto, os cliques são dele.
        let menu_open = self.ctx.is_some();
        for (r, i) in cells.iter().filter(|_| !menu_open) {
            if ui.hit(*r).clicked {
                open = Some(i.pane);
            }
            if ui.right_clicked(*r) {
                self.ctx = Some((ui.pointer(), i.pane));
            }
        }
        if searching && ui.keys().iter().any(|k| k.key == glove_ui::ui::Key::Enter) {
            open = found.first().copied();
        }
        if let Some(p) = open {
            self.search.clear();
            self.go(p);
            ui.redraw = true;
        }
        self.pane_menu(ui);
        // A altura usada é a da grade inteira (a janela termina com a última faixa).
        ui.alloc(w, y - oy);
    }

    /// Menu de contexto da grade: pôr ou tirar o painel da barra.
    fn pane_menu(&mut self, ui: &mut Ui) {
        let Some(((x, y), p)) = self.ctx else { return };
        let Some(i) = info(p) else { return };
        let fav = self.config.prefs_favorites.iter().any(|f| f == i.id);
        let items = [tr!("Abrir “{}”", tr(i.name)), if fav { tr!("Tirar da Barra").to_string() } else { tr!("Pôr na Barra").to_string() }];
        let (mw, row) = (190.0, 20.0);
        let mh = row * items.len() as f32 + 8.0;
        let x = x.min(ui.c.w - mw - 4.0);
        ui.c.fill_rect(x + 3.0, y + 4.0, mw, mh, &solid(rgba(0, 0, 0, 50)));
        ui.c.fill_rect(x, y, mw, mh, &solid(rgba(246, 247, 249, 252)));
        ui.c.stroke(rrect(x + 0.5, y + 0.5, mw - 1.0, mh - 1.0, 0.0), &solid(rgba(0, 0, 0, 80)), 1.0);
        let mut chosen = None;
        for (n, label) in items.iter().enumerate() {
            let r = Rect::new(x, y + 4.0 + n as f32 * row, mw, row);
            let h = ui.hit(r);
            if h.hover {
                ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(ui.theme.menu_hot));
            }
            ui.fonts.draw(ui.c, label, x + 16.0, r.y + 14.5, 13.0, false, if h.hover { glove_ui::paint::Color::WHITE } else { rgba(20, 20, 20, 255) });
            if h.clicked {
                chosen = Some(n);
            }
        }
        match chosen {
            Some(0) => {
                self.ctx = None;
                self.go(p);
            }
            Some(_) => {
                self.ctx = None;
                self.toggle_favorite(p);
            }
            None if ui.mouse_pressed() || ui.keys().iter().any(|k| k.key == glove_ui::ui::Key::Escape) => {
                let (px, py) = ui.pointer();
                if !(px >= x && px < x + mw && py >= y && py < y + mh) {
                    self.ctx = None;
                }
            }
            None => {}
        }
    }

    /// Leva os temas da tela de login e da abertura do sistema (pede a senha).
    /// Os ícones da aparência escolhida (a regra de `icones_da_aparencia`), se o tema de
    /// ícones estiver instalado; senão ficam os que estão.
    fn icones_pela_aparencia(&mut self) {
        let id = glove_config::icones_da_aparencia(&self.config.theme);
        if id.is_empty() || glove_ui::paint::sysicons::has_theme(id) {
            self.config.appearance.icon_theme = id.to_string();
            glove_ui::paint::icons::set_theme(id);
        }
    }

    fn aplicar_telas(&mut self) {
        let login = self.config.screen_theme(glove_config::Screen::Login);
        let abertura = self.config.screen_theme(glove_config::Screen::Boot);
        self.tema_sistema.aplicar(&login, &abertura);
    }

    /// Depois de trocar a aparência: aplica de novo se a tela de login ou a abertura a seguem.
    fn aplicar_telas_se_seguem(&mut self) {
        let segue = |c: &str| c == "appearance" || (c.is_empty() && self.config.appearance.system_theme);
        if segue(self.config.screen_choice(glove_config::Screen::Login)) || segue(self.config.screen_choice(glove_config::Screen::Boot)) {
            self.aplicar_telas();
        }
    }

    /// Telas do Sistema: o tema da sessão (abertura, bloqueio, saída), da tela de login e
    /// da abertura do sistema, cada um à parte da aparência das janelas.
    fn telas(&mut self, ui: &mut Ui) {
        use glove_config::Screen;
        const LW: f32 = 210.0;
        ui.space(4.0);
        ui.paragraph(tr!("O tema das telas que aparecem fora das janelas. \"Como a aparência\" acompanha o que estiver escolhido em Aparência."));
        ui.space(8.0);
        let mut nomes = vec![tr!("Como a aparência").to_string()];
        nomes.extend(Variant::ALL.iter().map(|v| v.label().to_string()));
        let telas = [
            (Screen::Session, tr!("Sessão"), tr!("Abertura da sessão, bloqueio de tela e saída.")),
            (Screen::Login, tr!("Tela de login"), tr!("Antes de entrar (pede a senha de administrador).")),
            (Screen::Boot, tr!("Abertura do sistema"), tr!("Ao ligar e desligar o computador (pede a senha de administrador).")),
        ];
        let mut mudou_sistema = false;
        for (w, rotulo, dica) in telas {
            let escolha = self.config.screen_choice(w).to_string();
            let efetivo = self.config.screen_theme(w);
            let mut i = if escolha == "appearance" || (escolha.is_empty() && self.config.appearance.system_theme) {
                0
            } else {
                Variant::ALL.iter().position(|v| v.id() == efetivo).map_or(0, |p| p + 1)
            };
            ui.form_row(rotulo, LW, |ui| {
                if ui.popup(&mut i, &nomes, 190.0) {
                    let v = if i == 0 { "appearance".to_string() } else { Variant::ALL[i - 1].id().to_string() };
                    self.config.set_screen_choice(w, &v);
                    self.save();
                    mudou_sistema |= w != Screen::Session;
                }
                ui.small(dica);
            });
            ui.space(6.0);
        }
        if mudou_sistema {
            self.aplicar_telas();
        }
        ui.separator();
        ui.space(6.0);
        // Como está agora no sistema.
        let login = match tema_sistema::login_atual() {
            Some(t) if t != self.config.screen_theme(Screen::Login) => tr!("Tela de login agora: {} (ainda não é a escolhida: use Aplicar de Novo).", Variant::from_config(&t).label()),
            Some(t) => tr!("Tela de login agora: {}.", Variant::from_config(&t).label()),
            None => tr!("Este computador não usa a tela de login do Glove.").to_string(),
        };
        ui.paragraph(&login);
        // The lock key notice of the login screen (the desktop's is in Keyboard).
        if let Some(now) = tema_sistema::login_lock_notice() {
            let mut notice = now;
            if ui.checkbox(&mut notice, tr!("Avisar na tela de login ao ligar ou desligar Caps Lock, Num Lock e Scroll Lock")) && !self.tema_sistema.ocupado() {
                self.tema_sistema.login_lock_notice(notice);
            }
            ui.small(tr!("Na mesa, esse aviso se liga e desliga em Teclado."));
            ui.space(4.0);
        }
        let abertura = if tema_sistema::plymouth_do_glove() {
            let a = tema_sistema::plymouth_atual();
            if a.starts_with("glove") { tr!("Abertura do sistema agora: {}.", a) } else { tr!("Abertura do sistema agora: {} (de outro sistema; escolher um tema aqui passa para o do Glove).", a) }
        } else {
            tr!("Os temas de abertura do Glove vêm no pacote glove-os (o Glove OS): sem ele, a abertura do sistema fica como está.").to_string()
        };
        ui.paragraph(&abertura);
        ui.space(10.0);
        ui.separator();
        ui.space(8.0);
        // Prévia: como ficam as telas da sessão no tema escolhido (desenhadas com as
        // mesmas funções do compositor, sem bloquear nem sair de verdade).
        ui.label_ex(tr!("Prévia da sessão"), 12.0, true, Color::BLACK);
        ui.space(4.0);
        let mut quadro = self.telas_previa;
        if ui.tabs(&mut quadro, &[tr!("Bloqueio"), tr!("Saída"), tr!("Início")]) {
            self.telas_previa = quadro;
        }
        ui.space(6.0);
        let tema = glove_paint::theme::Theme::new(glove_paint::theme::Variant::from_config(&self.config.screen_theme(Screen::Session)));
        glove_paint::theme::set_system_screens(true);
        let escala = ui.c.scale;
        let fontes = ui.fonts;
        let (x, y) = ui.cursor();
        let img = match self.telas_previa {
            0 => glove_paint::chrome::lock_panel(fontes, &tema, &std::env::var("USER").unwrap_or_else(|_| "Usuário".into()), 0, None, false, false, false, 0.0, escala),
            1 => glove_paint::chrome::ending_screen(fontes, &tema, 380.0, 180.0, &tr!("Saindo do Glove…"), escala),
            _ => glove_paint::chrome::startup_panel(fontes, &tema, &tr!("Abrindo os itens de início…"), 0.6, escala),
        };
        let (w, h) = match self.telas_previa {
            0 => (glove_paint::chrome::LOCK_W + 48.0, glove_paint::chrome::LOCK_H + 48.0),
            1 => (380.0, 180.0),
            _ => (glove_paint::chrome::STARTUP_W + 48.0, glove_paint::chrome::STARTUP_H + 48.0),
        };
        ui.alloc(w.min(ui.available_width()), h);
        if let Some(c) = img {
            ui.c.draw_canvas(&c, x, y - 10.0);
        }
        ui.space(8.0);
        ui.horizontal(|ui| {
            // A tela de login de verdade, numa janela e em modo de teste (não entra nem
            // desliga), no tema escolhido para ela.
            if ui.button(tr!("Ver a Tela de Login…")) {
                let tema = self.config.screen_theme(Screen::Login);
                spawn_reaped(std::process::Command::new("glove-login").args(["--fake", "--theme", &tema]));
            }
            ui.small(tr!("Numa janela, sem entrar nem desligar."));
        });
        ui.space(8.0);
        if ui.button(tr!("Aplicar de Novo ao Sistema…")) {
            self.aplicar_telas();
        }
        self.tema_sistema.andamento(ui);
        if self.tema_sistema.ocupado() {
            ui.small(tr!("Aplicando ao sistema… (pode levar um minuto)"));
        } else if let Some(m) = self.tema_sistema.msg.clone() {
            ui.small(&m);
        }
    }

    fn aparencia(&mut self, ui: &mut Ui) {
        // Formulário da era: rótulos à direita, controles numa coluna comum.
        const LW: f32 = 210.0;
        ui.space(4.0);
        let names: Vec<String> = Variant::ALL.iter().map(|v| v.label().to_string()).collect();
        let mut v = Variant::ALL.iter().position(|v| v.id() == self.config.theme).unwrap_or(0);
        ui.form_row(tr!("Aparência"), LW, |ui| {
            ui.horizontal(|ui| {
                if ui.popup(&mut v, &names, 160.0) {
                    self.config.set_appearance(Variant::ALL[v].id());
                    // Em todo o sistema, os ícones acompanham (Mide nas modernas, Glove nas
                    // clássicas).
                    if self.config.appearance.system_theme {
                        self.icones_pela_aparencia();
                    }
                    self.save();
                    // As telas do sistema que seguem a aparência mudam junto.
                    self.aplicar_telas_se_seguem();
                }
                ui.small(tr!("Para botões, menus e janelas"));
            });
        });
        ui.space(2.0);
        let mut sistema = self.config.appearance.system_theme;
        ui.form_row("", LW, |ui| {
            if ui.checkbox(&mut sistema, tr!("Usar a aparência em todo o sistema")) {
                self.config.appearance.system_theme = sistema;
                // A opção vale para todas as telas (cada uma pode ter outro tema em
                // Telas do Sistema). Desligada, voltam ao clássico.
                for w in [glove_config::Screen::Session, glove_config::Screen::Login, glove_config::Screen::Boot] {
                    self.config.set_screen_choice(w, "");
                }
                if sistema {
                    self.icones_pela_aparencia();
                }
                self.save();
                self.aplicar_telas();
            }
            ui.small_wrapped(tr!("Abertura e desligamento, tela de login, bloqueio e saída. Cada uma pode ter outro tema em Telas do Sistema."));
            self.tema_sistema.andamento(ui);
            if self.tema_sistema.ocupado() {
                ui.small(tr!("Aplicando ao sistema… (pode levar um minuto)"));
            } else if let Some(m) = self.tema_sistema.msg.clone() {
                ui.small(&m);
            }
        });
        ui.space(2.0);
        let mut apps = self.config.appearance.app_theming;
        ui.form_row("", LW, |ui| {
            if ui.checkbox(&mut apps, tr!("Usar a aparência nos apps GTK e Qt")) {
                self.config.appearance.app_theming = apps;
                self.save();
            }
            ui.small_wrapped(tr!("GIMP, LibreOffice, Kate e outros apps de fora ficam com o visual escolhido. Desligada, eles voltam ao tema que tinham antes."));
        });
        ui.space(4.0);
        let names: Vec<String> = glove_config::HIGHLIGHTS.iter().map(|h| tr(h.1).to_string()).collect();
        let mut h = glove_config::HIGHLIGHTS.iter().position(|h| h.0 == self.config.appearance.highlight).unwrap_or(0);
        ui.form_row(tr!("Cor de destaque"), LW, |ui| {
            ui.horizontal(|ui| {
                if ui.popup(&mut h, &names, 130.0) {
                    self.config.appearance.highlight = glove_config::HIGHLIGHTS[h].0.into();
                    self.save();
                }
                ui.small(tr!("Para texto selecionado"));
            });
        });
        ui.space(4.0);
        // Ícones: um tema do sistema; o padrão é o "Glove" (em arquivos, gerado dos
        // desenhos do Glove). Os apps de fora usam sempre o ícone deles.
        if self.icon_themes.is_none() {
            let mut t = glove_ui::paint::sysicons::installed_themes();
            // Sem o tema instalado (rodando do código-fonte): "Glove" são os desenhos.
            if !t.iter().any(|(id, _)| id == glove_ui::paint::icons::DEFAULT_THEME) {
                t.insert(0, (String::new(), "Glove".into()));
            }
            self.icon_themes = Some(t);
        }
        let themes = self.icon_themes.clone().unwrap_or_default();
        let names: Vec<String> = themes.iter().map(|t| t.1.clone()).collect();
        let chosen = if self.config.appearance.icon_theme.is_empty() { glove_ui::paint::icons::DEFAULT_THEME } else { self.config.appearance.icon_theme.as_str() };
        let mut cur = themes.iter().position(|t| t.0 == chosen || (t.0.is_empty() && chosen == glove_ui::paint::icons::DEFAULT_THEME)).unwrap_or(0);
        ui.form_row(tr!("Ícones"), LW, |ui| {
            if ui.popup(&mut cur, &names, 200.0) {
                // O padrão fica gravado vazio (segue o tema padrão do Glove).
                let id = themes[cur].0.clone();
                self.config.appearance.icon_theme = if id == glove_ui::paint::icons::DEFAULT_THEME { String::new() } else { id };
                glove_ui::paint::icons::set_theme(&self.config.appearance.icon_theme);
                self.save();
            }
        });
        // Prévia com alguns ícones no tema escolhido.
        ui.form_row("", LW, |ui| {
            use glove_ui::paint::icons::{FolderKind, Icon};
            let sample = [Icon::Folder, Icon::SpecialFolder(FolderKind::Documents), Icon::Terminal, Icon::TextEditor, Icon::Calculator, Icon::Settings, Icon::Trash];
            let (x, y) = ui.cursor();
            ui.alloc(7.0 * 40.0, 36.0);
            for (k, ic) in sample.iter().enumerate() {
                glove_ui::paint::icons::draw_bare(ui.c, ui.fonts, *ic, x + k as f32 * 40.0, y, 32.0, None);
            }
        });
        ui.space(10.0);
        ui.separator();
        ui.space(8.0);
        let mut jump = usize::from(self.config.appearance.scroll_jump);
        ui.form_row(tr!("Clicar na barra de rolagem para"), LW, |ui| {
            if ui.radio_group(&mut jump, &[tr!("Ir para a página seguinte"), tr!("Ir para o ponto clicado")]) {
                self.config.appearance.scroll_jump = jump == 1;
                self.save();
            }
        });
        ui.space(4.0);
        let mut dbl = self.config.appearance.double_click_minimizes;
        ui.form_row("", LW, |ui| {
            if ui.checkbox(&mut dbl, tr!("Minimizar ao clicar duas vezes na barra de título")) {
                self.config.appearance.double_click_minimizes = dbl;
                self.save();
            }
        });
        ui.space(4.0);
        let mut reduce = self.config.appearance.reduce_effects;
        ui.form_row("", LW, |ui| {
            if ui.checkbox(&mut reduce, tr!("Reduzir efeitos (computadores mais simples)")) {
                self.config.appearance.reduce_effects = reduce;
                glove_config::set_reduce_effects(reduce);
                self.save();
            }
            ui.small(tr!("Sem animações, sem ampliação do Dock e sem sombras."));
        });
        ui.space(4.0);
        let mut anim = self.config.appearance.window_animations;
        ui.form_row("", LW, |ui| {
            if ui.checkbox(&mut anim, tr!("Animar transições nas janelas")) {
                self.config.appearance.window_animations = anim;
                glove_config::set_window_animations(anim);
                self.save();
            }
            ui.small(tr!("Trocar de visão e abrir pastas no Arquivos com movimento."));
            if reduce {
                ui.small(tr!("Desligado enquanto \"Reduzir efeitos\" estiver ligado."));
            }
        });
        ui.space(4.0);
        let mut cpu = self.config.appearance.cpu_drawing;
        ui.form_row("", LW, |ui| {
            if ui.checkbox(&mut cpu, tr!("Desenhar sem a placa de vídeo")) {
                self.config.appearance.cpu_drawing = cpu;
                self.save();
            }
            ui.small(tr!("Tudo pintado pelo processador, se a tela mostrar defeitos."));
            ui.small(tr!("Vale para os apps abertos depois."));
        });
        ui.space(10.0);
        ui.separator();
        ui.space(8.0);
        const COUNTS: [u32; 7] = [0, 5, 10, 15, 20, 30, 50];
        let names: Vec<String> = COUNTS.iter().map(|n| if *n == 0 { tr!("Nenhum").to_string() } else { n.to_string() }).collect();
        let mut apps = COUNTS.iter().position(|n| *n == self.config.appearance.recent_apps).unwrap_or(2);
        let mut docs = COUNTS.iter().position(|n| *n == self.config.appearance.recent_docs).unwrap_or(2);
        ui.form_row(tr!("Itens recentes"), LW, |ui| {
            ui.horizontal(|ui| {
                if ui.popup(&mut apps, &names, 90.0) {
                    self.config.appearance.recent_apps = COUNTS[apps];
                    self.save();
                }
                ui.small(tr!("Aplicativos"));
            });
            ui.horizontal(|ui| {
                if ui.popup(&mut docs, &names, 90.0) {
                    self.config.appearance.recent_docs = COUNTS[docs];
                    self.save();
                }
                ui.small(tr!("Documentos"));
            });
        });
    }

    /// Mesa: a imagem atual em destaque, as coleções à esquerda e as miniaturas à direita.
    fn mesa(&mut self, ui: &mut Ui) {
        let mut tab = self.desk_tab;
        let shown = tab;
        ui.space(4.0);
        let extra = if self.desk_monitors().len() > 1 { 70.0 } else { 0.0 } + if glove_ui::paint::wallpaper::is_animated(&self.desk_current()) { 64.0 } else { 0.0 };
        crate::grown_tab_box(ui, &mut tab, &[tr!("Mesa"), tr!("Protetor de Tela")], if shown == 0 { 460.0 + extra } else { 456.0 }, |ui| match shown {
            0 => self.mesa_tab(ui),
            _ => self.protetor_tab(ui),
        });
        self.desk_tab = tab;
    }

    /// Protetor de Tela: lista, prévia animada, tempo, Testar e cantos ativos.
    fn protetor_tab(&mut self, ui: &mut Ui) {
        use glove_ui::paint::saver::SAVERS;
        let (x0, y0) = ui.cursor();
        let w = ui.available_width();
        let rows: Vec<String> = SAVERS.iter().map(|(_, n)| n.to_string()).collect();
        let mut sel = SAVERS.iter().position(|(id, _)| *id == self.config.saver.kind).or(Some(0));
        let g = grow();
        ui.area(Rect::new(x0, y0, 150.0, 190.0 + g), |ui| {
            ui.label(tr!("Protetores de tela"));
            if ui.list(&mut sel, &rows, 150.0, 166.0 + g) {
                if let Some(i) = sel {
                    self.config.saver.kind = SAVERS[i].0.to_string();
                    self.save();
                }
            }
        });
        // Prévia (o mesmo desenho do compositor, pequeno).
        let (px, py) = (x0 + 170.0, y0 + 20.0);
        // Cresce com a janela (na menor, 300 × 180).
        let pw = (w - 170.0).min(((180.0 + g) / 0.6).floor());
        let ph = (pw * 0.6).round();
        ui.c.fill(rrect(px - 3.0, py - 3.0, pw + 6.0, ph + 6.0, 3.0), &solid(rgba(0, 0, 0, 60)));
        if let Some(mut c) = glove_ui::paint::draw::Canvas::new(pw, ph, ui.c.scale) {
            let (y, mo, d, _, h, m, _) = glove_ui::local_time();
            let time = format!("{h:02}:{m:02}");
            let date = format!("{d:02}/{mo:02}/{y}");
            glove_ui::paint::saver::draw(&mut c, ui.fonts, &self.config.saver.kind, pw, ph, self.started.elapsed().as_secs_f32(), (&time, &date));
            ui.c.draw_canvas(&c, px, py);
        }
        ui.fonts.draw(ui.c, tr!("Prévia"), px + pw / 2.0 - ui.text_width(tr!("Prévia"), 11.0, false) / 2.0, py + ph + 16.0, 11.0, false, rgba(90, 90, 96, 255));
        ui.area(Rect::new(px + pw - 80.0, py + ph + 6.0, 80.0, 30.0), |ui| {
            if ui.button(tr!("Testar")) {
                ui.request_screensaver(&self.config.saver.kind);
            }
        });
        ui.wake_after_in(Duration::from_millis(66), Rect::new(px, py, pw, ph));
        ui.alloc(w, 240.0 + g);
        if let Some(m) = Self::minutes_slider(ui, tr!("Iniciar o protetor de tela quando inativo por:"), self.config.saver.minutes) {
            self.config.saver.minutes = m;
            self.save();
        }
        ui.space(8.0);
        // Cantos ativos: no painel Exposé e Painel (como no Tiger, um botão leva até lá).
        if ui.button(tr!("Cantos Ativos…")) {
            self.go(Pane::Expose);
        }
    }

    /// Os quatro cantos da tela e o que cada um faz.
    fn hot_corners_ui(&mut self, ui: &mut Ui) {
        ui.label(tr!("Cantos ativos:"));
        let actions: [(&str, &str); 7] = [("", "—"), ("all", tr!("Todas as janelas")), ("app", tr!("Janelas do app")), ("desktop", tr!("Mesa")), ("dashboard", tr!("Painel de Widgets")), ("apps", tr!("Todos os Apps")), ("screensaver", tr!("Iniciar o protetor de tela"))];
        let names: Vec<String> = actions.iter().map(|a| a.1.to_string()).collect();
        let hc = self.config.hot_corners.clone();
        let mut corners = [hc.top_left, hc.top_right, hc.bottom_left, hc.bottom_right];
        let mut changed = false;
        for (row, pair) in [[0usize, 1], [2, 3]].iter().enumerate() {
            ui.horizontal(|ui| {
                ui.space(16.0);
                for &k in pair {
                    let mut cur = actions.iter().position(|a| a.0 == corners[k]).unwrap_or(0);
                    ui.push_id(&format!("canto{k}"), |ui| {
                        if ui.popup(&mut cur, &names, 200.0) {
                            corners[k] = actions[cur].0.to_string();
                            changed = true;
                        }
                    });
                    if k % 2 == 0 {
                        ui.space(40.0);
                    }
                }
            });
            if row == 0 {
                ui.space(4.0);
            }
        }
        if changed {
            let [a, b, c, d] = corners;
            self.config.hot_corners = glove_config::HotCorners { top_left: a, top_right: b, bottom_left: c, bottom_right: d };
            self.save();
        }
    }

    fn mesa_tab(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let monitors = self.desk_monitors();
        let multi = monitors.len() > 1;
        let mode = self.config.wallpaper_mode.clone();
        // Vários monitores: como o papel se reparte entre eles.
        if multi {
            let modes = [("same", tr!("A mesma imagem em todos")), ("per-display", tr!("Uma imagem para cada monitor")), ("panorama", tr!("Uma imagem cobrindo todos (panorama)"))];
            let names: Vec<String> = modes.iter().map(|m| m.1.to_string()).collect();
            let mut cur = modes.iter().position(|m| m.0 == mode).unwrap_or(0);
            ui.form_row(tr!("Monitores:"), 90.0, |ui| {
                if ui.popup(&mut cur, &names, 340.0) {
                    self.config.wallpaper_mode = modes[cur].0.to_string();
                    self.save();
                }
            });
            ui.space(6.0);
        }
        let (x0, y0) = ui.cursor();
        // Poço: a imagem atual; com vários monitores, a disposição deles (cada um com o
        // seu papel ou o seu pedaço do panorama; clicar escolhe o monitor).
        let (pw, ph) = (if multi { 220.0 } else { 128.0 }, 88.0);
        let cur = self.desk_current();
        ui.c.fill(rrect(x0 - 3.0, y0 - 3.0, pw + 6.0, ph + 6.0, 3.0), &solid(rgba(0, 0, 0, 30)));
        ui.c.stroke(rrect(x0 - 2.5, y0 - 2.5, pw + 5.0, ph + 5.0, 3.0), &solid(rgba(0, 0, 0, 70)), 1.0);
        if multi {
            self.draw_monitors(ui, &monitors, Rect::new(x0, y0, pw, ph));
        } else {
            self.draw_thumb(ui, &cur, Rect::new(x0, y0, pw, ph));
        }
        let tx = x0 + pw + 20.0;
        let title = if multi && self.config.wallpaper_mode == "per-display" {
            format!("{} — {}", monitors.get(self.desk_monitor).map(|m| m.1.as_str()).unwrap_or(""), wallpaper_name(&cur))
        } else {
            wallpaper_name(&cur)
        };
        let title = ui.fonts.ellipsize(&title, 13.0, true, w - pw - 24.0);
        ui.fonts.draw(ui.c, &title, tx, y0 + 30.0, 13.0, true, rgba(20, 20, 20, 255));
        let hint = if multi && self.config.wallpaper_mode == "per-display" { tr!("Clique num monitor e depois numa imagem.") } else { tr!("Clique numa imagem para usar na mesa.") };
        ui.fonts.draw(ui.c, hint, tx, y0 + 48.0, 11.0, false, rgba(90, 90, 96, 255));
        // Ajuste da imagem.
        let fits = glove_ui::paint::wallpaper::Fit::ALL;
        let fit_names: Vec<String> = fits.iter().map(|f| tr(f.2).to_string()).collect();
        let mut fi = fits.iter().position(|f| f.1 == self.config.wallpaper_fit).unwrap_or(0);
        ui.area(Rect::new(tx, y0 + 58.0, (w - pw - 24.0).min(220.0), 24.0), |ui| {
            if ui.popup(&mut fi, &fit_names, (w - pw - 24.0).min(220.0)) {
                self.config.wallpaper_fit = fits[fi].1.to_string();
                self.save();
            }
        });
        ui.alloc(w, ph + 16.0);
        // Papel animado: ritmo, leve e quando parar.
        if glove_ui::paint::wallpaper::is_animated(&cur) {
            self.anim_options(ui);
        }
        // Coleções (as Favoritas primeiro).
        let mut sel = Some(self.desk_source);
        let rows: Vec<String> = DESK_SOURCES.iter().map(|s| tr(s.1).to_string()).collect();
        let source = DESK_SOURCES.get(self.desk_source).map_or(DeskSource::Glove, |s| s.0);
        let (lx, ly) = ui.cursor();
        let list_h = 230.0 + grow();
        ui.area(Rect::new(lx, ly, 150.0, list_h), |ui| {
            if ui.list(&mut sel, &rows, 150.0, list_h) {
                if let Some(s) = sel {
                    self.desk_source = s;
                }
            }
        });
        // Miniaturas da coleção.
        let items: Vec<String> = match source {
            DeskSource::Favorites => self.config.wallpaper_favorites.clone(),
            DeskSource::Glove => glove_config::glove_os_wallpaper()
                .into_iter()
                .chain(WALLPAPERS.iter().map(|(i, _)| i.to_string()))
                .collect(),
            DeskSource::Colors => SOLID_COLORS.iter().map(|(r, g, b)| format!("color:{r},{g},{b}")).collect(),
            DeskSource::Pictures => self.images.iter().map(|p| p.to_string_lossy().into_owned()).collect(),
            DeskSource::Videos => self.videos.iter().map(|p| p.to_string_lossy().into_owned()).collect(),
        };
        let gx = lx + 166.0;
        let gw = w - 166.0;
        ui.c.fill_rect(gx, ly, gw, list_h, &solid(rgba(255, 255, 255, 255)));
        ui.c.stroke(rrect(gx + 0.5, ly + 0.5, gw - 1.0, list_h - 1.0, 0.0), &solid(rgba(130, 130, 135, 255)), 1.0);
        if items.is_empty() && source != DeskSource::Favorites {
            let t = if source == DeskSource::Videos { tr!("Ponha vídeos (MP4, WebM…) ou GIF na pasta Vídeos ou Imagens.") } else { tr!("Ponha imagens (PNG, JPEG, WebP) na sua pasta Imagens.") };
            ui.fonts.draw(ui.c, t, gx + 14.0, ly + 24.0, 11.0, false, rgba(110, 110, 116, 255));
        }
        if source == DeskSource::Videos && !*FFMPEG.get_or_init(glove_ui::paint::wallpaper::has_ffmpeg) {
            ui.fonts.draw(ui.c, tr!("Para papel animado, instale o ffmpeg (sudo apt install ffmpeg)."), gx + 14.0, ly + list_h - 12.0, 11.0, false, rgba(180, 60, 40, 255));
        }
        let (tw, th, gap) = (88.0, 62.0, 10.0);
        // Rola quando as miniaturas não cabem (a barra aparece só então).
        if self.desk_scroll_source != self.desk_source {
            self.desk_scroll_source = self.desk_source;
            self.desk_scroll = 0.0;
        }
        let slots = items.len() + usize::from(favorites_source(source));
        let rows_for = |w: f32| slots.div_ceil(((w - gap) / (tw + gap)).floor().max(1.0) as usize);
        let content = rows_for(gw) as f32 * (th + gap) + gap;
        let (gw, scroll) = if content > list_h {
            let body = ui.scroll_area(Rect::new(gx + 1.0, ly + 1.0, gw - 2.0, list_h - 2.0), &mut self.desk_scroll, rows_for(gw - glove_ui::SCROLLBAR_W) as f32 * (th + gap) + gap, th + gap);
            (body.w + 1.0, self.desk_scroll)
        } else {
            self.desk_scroll = 0.0;
            (gw, 0.0)
        };
        let view = Rect::new(gx, ly, gw, list_h);
        let s = ui.c.scale;
        let old_clip = ui.c.clip();
        ui.c.set_clip(Some([(gx * s).floor() as i32, ((ly + 1.0) * s).floor() as i32, ((gx + gw) * s).ceil() as i32, ((ly + list_h - 1.0) * s).ceil() as i32]));
        let in_view = view.contains(ui.pointer());
        let per_row = ((gw - gap) / (tw + gap)).floor().max(1.0) as usize;
        let cell = |i: usize| Rect::new(gx + gap + (i % per_row) as f32 * (tw + gap), ly + gap + (i / per_row) as f32 * (th + gap) - scroll, tw, th);
        let mut chosen = None;
        let mut remove = None;
        let favorites = source == DeskSource::Favorites;
        for (i, it) in items.iter().enumerate() {
            let r = cell(i);
            if r.y + r.h < ly || r.y > ly + list_h {
                continue;
            }
            if *it == cur {
                ui.c.fill(rrect(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0, 3.0), &solid(ui.theme.accent));
            }
            self.draw_thumb(ui, it, r);
            // Nas Favoritas, com o mouse em cima: o "×" no canto tira da coleção.
            let x_btn = Rect::new(r.x + r.w - 18.0, r.y + 2.0, 16.0, 16.0);
            if favorites && in_view && r.contains(ui.pointer()) {
                ui.c.fill(circle(x_btn.x + 8.0, x_btn.y + 8.0, 7.5), &solid(rgba(0, 0, 0, 150)));
                ui.c.stroke(cross_path(x_btn.x + 8.0, x_btn.y + 8.0, 3.0, true), &solid(Color::WHITE), 1.4);
                if ui.hit(x_btn).clicked && in_view {
                    remove = Some(i);
                    continue;
                }
            }
            if ui.hit(r).clicked && in_view {
                chosen = Some(it.clone());
            }
            // Nas outras coleções, o botão direito junta às Favoritas.
            if !favorites && in_view && ui.right_clicked(r) && !self.config.wallpaper_favorites.contains(it) {
                self.config.wallpaper_favorites.push(it.clone());
                self.save();
            }
        }
        // Nas Favoritas, a última casa: um "+" discreto para buscar uma imagem.
        if favorites {
            let r = cell(items.len());
            if r.y + r.h >= ly && r.y <= ly + list_h {
                let hot = in_view && r.contains(ui.pointer());
                let ink = if hot { ui.theme.accent } else { rgba(160, 160, 166, 255) };
                ui.c.stroke(rrect(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, 4.0), &solid(with_alpha(ink, if hot { 0.9 } else { 0.6 })), 1.0);
                ui.c.stroke(cross_path(r.x + r.w / 2.0, r.y + r.h / 2.0 - 7.0, 7.0, false), &solid(ink), 1.6);
                let t = tr!("Adicionar…");
                let w2 = ui.text_width(t, 10.0, false);
                ui.fonts.draw(ui.c, t, r.x + (r.w - w2) / 2.0, r.y + r.h - 10.0, 10.0, false, ink);
                if ui.hit(r).clicked && in_view {
                    self.desk_file = Some(glove_ui::FileBrowser::open(glove_config::arquivos::user_dir("PICTURES"), &["png", "jpg", "jpeg", "webp"]).labeled(tr!("Adicionar às Favoritas"), tr!("Adicionar")));
                }
            }
            if items.is_empty() {
                let t = tr!("Junte aqui as imagens de que você mais gosta. Nas outras coleções, clique numa imagem com o botão direito para juntar.");
                for (k, l) in glove_ui::paint::chrome::wrap_lines(ui.fonts, t, 11.0, false, gw - 2.0 * gap - tw - 20.0).into_iter().take(4).enumerate() {
                    ui.fonts.draw(ui.c, &l, gx + 2.0 * gap + tw + 6.0, ly + gap + 14.0 + k as f32 * 15.0, 11.0, false, rgba(110, 110, 116, 255));
                }
            }
        }
        ui.c.set_clip(old_clip);
        if let Some(i) = remove {
            self.config.wallpaper_favorites.remove(i);
            self.save();
            ui.redraw = true;
        }
        if let Some(c) = chosen {
            self.set_desk_wallpaper(c);
            self.save();
            ui.redraw = true;
        }
        ui.alloc(w, list_h);
        ui.space(6.0);
        let mut click = self.config.desk.click_shows_desktop;
        if ui.checkbox(&mut click, tr!("Clicar numa área livre da mesa mostra a mesa (afasta as janelas, como o F11)")) {
            self.config.desk.click_shows_desktop = click;
            self.save();
        }
    }

    /// A folha Abrir das Favoritas: a imagem escolhida entra na coleção e vira o papel.
    pub fn desk_file_sheet(&mut self, ui: &mut Ui) {
        let Some(mut fb) = self.desk_file.take() else { return };
        match ui.file_sheet(&mut fb) {
            Some(glove_ui::Choice::Picked(p)) => {
                let p = p.to_string_lossy().into_owned();
                if !self.config.wallpaper_favorites.contains(&p) {
                    self.config.wallpaper_favorites.push(p.clone());
                }
                self.set_desk_wallpaper(p);
                self.save();
            }
            Some(glove_ui::Choice::Cancelled) => {}
            None => self.desk_file = Some(fb),
        }
    }

    /// Os monitores ligados (nome do conector, nome para mostrar, retângulo na mesa),
    /// o principal primeiro. Dentro de outro desktop ou espelhando, um só.
    fn desk_monitors(&self) -> Vec<(String, String, (i32, i32, i32, i32))> {
        let Some(info) = &self.outputs else { return Vec::new() };
        if info.nested || self.config.monitor.arrangement != "extend" {
            return Vec::new();
        }
        let mut v: Vec<_> = info.outputs.iter().filter(|o| o.active && o.rect.2 > 0).map(|o| (o.primary, o.name.clone(), o.description.clone(), o.rect)).collect();
        v.sort_by_key(|o| (!o.0, o.3 .0, o.3 .1));
        v.into_iter().map(|o| (o.1, o.2, o.3)).collect()
    }

    /// O papel que o poço mostra (o do monitor escolhido no modo "um por monitor").
    fn desk_current(&self) -> String {
        let mons = self.desk_monitors();
        if self.config.wallpaper_mode == "per-display" {
            if let Some(m) = mons.get(self.desk_monitor.min(mons.len().saturating_sub(1))) {
                return self.config.wallpaper_for(&m.0).to_string();
            }
        }
        self.config.wallpaper.clone()
    }

    /// Escolheu um papel: o do monitor escolhido (um por monitor) ou o de todos.
    fn set_desk_wallpaper(&mut self, style: String) {
        let mons = self.desk_monitors();
        if self.config.wallpaper_mode == "per-display" && mons.len() > 1 {
            if let Some(m) = mons.get(self.desk_monitor.min(mons.len() - 1)) {
                self.config.wallpapers.insert(m.0.clone(), style);
                return;
            }
        }
        self.config.wallpaper = style;
    }

    /// Os monitores em miniatura, na posição deles, cada um com o seu papel (ou o seu
    /// pedaço do panorama). Clicar num escolhe o monitor (modo "um por monitor").
    fn draw_monitors(&mut self, ui: &mut Ui, mons: &[(String, String, (i32, i32, i32, i32))], r: Rect) {
        let bb = mons.iter().fold((i32::MAX, i32::MAX, i32::MIN, i32::MIN), |b, m| (b.0.min(m.2 .0), b.1.min(m.2 .1), b.2.max(m.2 .0 + m.2 .2), b.3.max(m.2 .1 + m.2 .3)));
        let (bw, bh) = ((bb.2 - bb.0).max(1) as f32, (bb.3 - bb.1).max(1) as f32);
        let k = ((r.w - 8.0) / bw).min((r.h - 8.0) / bh);
        let (ox, oy) = (r.x + (r.w - bw * k) / 2.0, r.y + (r.h - bh * k) / 2.0);
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(rgba(70, 72, 80, 255)));
        let mode = self.config.wallpaper_mode.clone();
        let fit = glove_ui::paint::wallpaper::Fit::from_id(&self.config.wallpaper_fit);
        for (i, m) in mons.iter().enumerate() {
            let mr = Rect::new((ox + (m.2 .0 - bb.0) as f32 * k).round() + 1.0, (oy + (m.2 .1 - bb.1) as f32 * k).round() + 1.0, (m.2 .2 as f32 * k).round() - 2.0, (m.2 .3 as f32 * k).round() - 2.0);
            let style = if mode == "panorama" { self.config.wallpaper.clone() } else { self.config.wallpaper_for(&m.0).to_string() };
            let span = (mode == "panorama").then(|| glove_ui::paint::wallpaper::Span { total_w: bw * k, total_h: bh * k, x: (m.2 .0 - bb.0) as f32 * k, y: (m.2 .1 - bb.1) as f32 * k });
            let key = format!("{style}@mon{i}:{}x{}:{:?}:{}", mr.w, mr.h, span.map(|s| (s.x as i32, s.y as i32, s.total_w as i32)), fit.id());
            if !self.thumbs.contains_key(&key) {
                let c = glove_ui::paint::wallpaper::render_part(ui.theme, &style, mr.w, mr.h, ui.c.scale, fit, span);
                self.thumbs.insert(key.clone(), c);
            }
            if let Some(Some(c)) = self.thumbs.get(&key) {
                ui.c.draw_canvas(c, mr.x, mr.y);
            }
            let sel = mode == "per-display" && i == self.desk_monitor;
            ui.c.stroke(rrect(mr.x - 0.5, mr.y - 0.5, mr.w + 1.0, mr.h + 1.0, 0.0), &solid(if sel { ui.theme.accent } else { rgba(20, 20, 24, 255) }), if sel { 2.0 } else { 1.0 });
            if mode == "per-display" && ui.hit(mr).clicked {
                self.desk_monitor = i;
                ui.redraw = true;
            }
        }
    }

    /// Papel animado: quadros por segundo, leve e quando parar.
    fn anim_options(&mut self, ui: &mut Ui) {
        let a = self.config.wallpaper_anim.clone();
        let mut changed = false;
        let rates = [12u32, 15, 24, 30, 60];
        let names: Vec<String> = rates.iter().map(|r| tr!("{} quadros por segundo", r).to_string()).collect();
        let mut ri = rates.iter().position(|r| *r == a.fps).unwrap_or(2);
        let mut light = a.light;
        let mut bat = a.pause_on_battery;
        let mut full = a.pause_fullscreen;
        ui.horizontal(|ui| {
            if ui.popup(&mut ri, &names, 200.0) {
                changed = true;
            }
            ui.space(12.0);
            changed |= ui.checkbox(&mut light, tr!("Leve (metade da resolução)"));
        });
        ui.horizontal(|ui| {
            changed |= ui.checkbox(&mut bat, tr!("Parar na bateria"));
            ui.space(12.0);
            changed |= ui.checkbox(&mut full, tr!("Parar com app em tela cheia"));
        });
        ui.space(6.0);
        if changed {
            self.config.wallpaper_anim = glove_config::WallpaperAnim { fps: rates[ri], light, pause_on_battery: bat, pause_fullscreen: full };
            self.save();
        }
    }

    /// Miniatura de um papel de parede (guardada; os PNG só são lidos uma vez).
    fn draw_thumb(&mut self, ui: &mut Ui, style: &str, r: Rect) {
        let key = format!("{style}@{}x{}", r.w, r.h);
        if !self.thumbs.contains_key(&key) {
            let c = glove_ui::paint::wallpaper::render_style(ui.theme, style, r.w, r.h, ui.c.scale);
            self.thumbs.insert(key.clone(), c);
        }
        if let Some(Some(c)) = self.thumbs.get(&key) {
            ui.c.draw_canvas(c, r.x, r.y);
        }
    }

    fn dock(&mut self, ui: &mut Ui) {
        // Formulário da era: rótulos à direita, controles numa coluna comum.
        const LW: f32 = 190.0;
        ui.space(8.0);
        let mut size = self.config.dock.size as f32;
        ui.form_row(tr!("Tamanho do Dock"), LW, |ui| {
            let t = Ticks { count: 2, labels: &[(0.0, tr!("Pequeno")), (1.0, tr!("Grande"))], snap: false };
            ui.horizontal(|ui| {
                if ui.slider_ticks(&mut size, 32.0, 72.0, 240.0, &t, true) {
                    self.config.dock.size = size.round() as u32;
                    self.config.dock.max_size = self.config.dock.max_size.max(self.config.dock.size);
                    self.save();
                }
                ui.spacing(6.0);
                ui.label(&tr!("{} px", self.config.dock.size));
            });
        });
        ui.space(6.0);
        let mut mag = self.config.dock.magnification;
        let mut max = self.config.dock.max_size as f32;
        let min = self.config.dock.size as f32;
        ui.form_row("", LW, |ui| {
            if ui.checkbox(&mut mag, tr!("Ampliação")) {
                self.config.dock.magnification = mag;
                self.save();
            }
            let t = Ticks { count: 2, labels: &[(0.0, tr!("Mínima")), (1.0, tr!("Máxima"))], snap: false };
            ui.horizontal(|ui| {
                if ui.slider_ticks(&mut max, min, 128.0, 240.0, &t, mag) {
                    self.config.dock.max_size = max.round() as u32;
                    self.save();
                }
                ui.spacing(6.0);
                if mag {
                    ui.label(&tr!("{} px", self.config.dock.max_size));
                }
            });
        });
        ui.space(8.0);
        let words = ["left", "bottom", "right"];
        let mut pos = words.iter().position(|w| *w == self.config.dock.position).unwrap_or(1);
        ui.form_row(tr!("Posição na tela"), LW, |ui| {
            ui.horizontal(|ui| {
                ui.spacing(14.0);
                if ui.radio_group(&mut pos, &[tr!("Esquerda"), tr!("Embaixo"), tr!("Direita")]) {
                    self.config.dock.position = words[pos].to_string();
                    self.save();
                }
            });
        });
        ui.space(6.0);
        let effects: [(&str, &str); 2] = [("scale", tr!("Efeito Escala")), ("genie", tr!("Efeito Lâmpada Mágica"))];
        let mut effect = effects.iter().position(|e| e.0 == self.config.dock.minimize_effect).unwrap_or(0);
        ui.form_row(tr!("Minimizar usando"), LW, |ui| {
            if ui.popup(&mut effect, &effects.iter().map(|e| e.1.to_string()).collect::<Vec<_>>(), 200.0) {
                self.config.dock.minimize_effect = effects[effect].0.into();
                self.save();
            }
        });
        ui.space(6.0);
        let mut anim = self.config.dock.animate_launch;
        ui.form_row("", LW, |ui| {
            if ui.checkbox(&mut anim, tr!("Animar a abertura de aplicativos")) {
                self.config.dock.animate_launch = anim;
                self.save();
            }
        });
        let mut hide = self.config.dock.autohide;
        ui.form_row("", LW, |ui| {
            if ui.checkbox(&mut hide, tr!("Ocultar e mostrar o Dock automaticamente")) {
                self.config.dock.autohide = hide;
                self.save();
            }
        });
        // Intellihide: only when a window takes the place of the Dock.
        let mut smart = self.config.dock.smart_hide;
        ui.form_row("", LW, |ui| {
            ui.set_enabled(hide);
            if ui.checkbox(&mut smart, tr!("Só quando uma janela ocupar o lugar do Dock")) {
                self.config.dock.smart_hide = smart;
                self.save();
            }
            ui.set_enabled(true);
        });
        // The Downloads stack next to the Trash.
        let mut stack = self.config.dock.downloads_stack;
        ui.form_row("", LW, |ui| {
            if ui.checkbox(&mut stack, tr!("Mostrar a pasta Downloads no Dock")) {
                self.config.dock.downloads_stack = stack;
                self.save();
            }
        });
    }

    fn teclado(&mut self, ui: &mut Ui) {
        let custom = self.keyboards.visible();
        if self.kbd_tab == 3 && !custom {
            self.kbd_tab = 0;
        }
        let mut tab = self.kbd_tab;
        let shown = tab;
        ui.space(4.0);
        // A aba de atalhos cresce com os grupos abertos.
        let open_rows: usize = SHORTCUT_GROUPS.iter().zip(self.open_groups).filter(|(_, o)| *o).map(|((_, a), _)| a.len()).sum();
        let height = match shown {
            1 => 120.0 + SHORTCUT_GROUPS.len() as f32 * 24.0 + open_rows as f32 * 30.0,
            2 => 410.0,
            3 => self.keyboards.tab_height(),
            _ => 314.0,
        };
        let mut labels = vec![tr!("Teclado"), tr!("Atalhos de Teclado"), tr!("Menu de Entrada")];
        if custom {
            labels.push(tr!("Teclados Customizados"));
        }
        crate::grown_tab_box(ui, &mut tab, &labels, height, |ui| match shown {
            0 => {
                const LW: f32 = 170.0;
                let mut delay = self.config.keyboard.repeat_delay as f32;
                let mut rate = self.config.keyboard.repeat_rate as f32;
                ui.form_row(tr!("Velocidade de repetição"), LW, |ui| {
                    let t = Ticks { count: 8, labels: &[(0.0, tr!("Lenta")), (1.0, tr!("Rápida"))], snap: false };
                    if ui.slider_ticks(&mut rate, 2.0, 60.0, 220.0, &t, true) {
                        self.config.keyboard.repeat_rate = rate.round() as u32;
                        self.save();
                    }
                });
                ui.space(6.0);
                ui.form_row(tr!("Atraso até repetir"), LW, |ui| {
                    // Invertido: à direita = atraso menor.
                    let mut inv = 1000.0 - delay;
                    let t = Ticks { count: 6, labels: &[(0.0, tr!("Longo")), (1.0, tr!("Curto"))], snap: false };
                    if ui.slider_ticks(&mut inv, 0.0, 850.0, 220.0, &t, true) {
                        delay = 1000.0 - inv;
                        self.config.keyboard.repeat_delay = delay.round() as u32;
                        self.save();
                    }
                });
                ui.space(8.0);
                ui.form_row(tr!("Teste aqui"), LW, |ui| {
                    let mut test = TEST.with(|t| t.borrow().clone());
                    if ui.text_field(&mut test, 220.0) {
                        TEST.with(|t| *t.borrow_mut() = test);
                    }
                });
                ui.space(8.0);
                let todos = todos_layouts(&self.config.keyboard);
                let names: Vec<String> = todos.iter().map(|l| l.2.clone()).collect();
                let mut cur = todos
                    .iter()
                    .position(|l| l.0 == self.config.keyboard.layout && l.1 == self.config.keyboard.variant)
                    .unwrap_or(0);
                ui.form_row(tr!("Layout do teclado"), LW, |ui| {
                    if ui.popup(&mut cur, &names, 240.0) {
                        self.config.keyboard.layout = todos[cur].0.clone();
                        self.config.keyboard.variant = todos[cur].1.clone();
                        self.save();
                    }
                });
                ui.form_note(LW, tr!("Vale na hora para todos os apps."));
                ui.space(8.0);
                let mut num = self.config.keyboard.num_lock;
                if ui.checkbox(&mut num, tr!("Ligar o Num Lock ao iniciar a sessão")) {
                    self.config.keyboard.num_lock = num;
                    self.save();
                }
                ui.space(4.0);
                let mut notice = self.config.keyboard.lock_notice;
                if ui.checkbox(&mut notice, tr!("Avisar na tela ao trocar de layout e ao ligar ou desligar Caps Lock, Num Lock e Scroll Lock; com o Caps Lock ligado, o sinal dele fica na barra de menus")) {
                    self.config.keyboard.lock_notice = notice;
                    self.save();
                }
                ui.space(6.0);
                ui.form_row("", LW, |ui| {
                    if ui.button(tr!("Adicionar Layout…")) {
                        self.layout_add = true;
                    }
                });
            }
            1 => self.atalhos(ui),
            3 => self.keyboards.tab(ui),
            _ => self.menu_entrada(ui),
        });
        self.kbd_tab = tab;
    }

    fn nested(&self) -> bool {
        self.outputs.as_ref().is_none_or(|o| o.nested)
    }

    fn monitor(&mut self, ui: &mut Ui) {
        const LW: f32 = 150.0;
        let nested = self.nested();
        let outputs = self.outputs.clone().unwrap_or_default();
        // O monitor sendo ajustado: o principal (barra de menu) ou, estendendo a
        // mesa, outro escolhido em "Ajustar".
        let primary = outputs.outputs.iter().find(|o| o.primary).or_else(|| outputs.outputs.iter().find(|o| o.active)).cloned().unwrap_or_default();
        let extend = outputs.outputs.len() > 1 && self.config.monitor.arrangement == "extend";
        let active = outputs.outputs.iter().find(|o| extend && o.name == self.mon_target && o.active).cloned().unwrap_or_else(|| primary.clone());
        let is_primary = active.name == primary.name;
        // The `mode`/`scale` of the configuration belong to the monitor named in `output`:
        // another one standing in for it (that one not connected) keeps its own settings.
        let own_main = is_primary && (self.config.monitor.output.is_empty() || self.config.monitor.output == active.name);
        let mut mode_cfg = if own_main { self.config.monitor.mode.clone() } else { self.config.monitor.others.get(&active.name).map(|o| o.mode.clone()).unwrap_or_default() };
        let mut mode_changed = false;
        if nested {
            ui.small(tr!("O Glove está numa janela dentro de outro desktop: a resolução é a da janela."));
            ui.small(tr!("O que for escolhido aqui vale quando você entrar na sessão Glove."));
            ui.space(10.0);
        } else {
            if extend {
                let names: Vec<String> = outputs.outputs.iter().filter(|o| o.active).map(|o| if o.name == primary.name { tr!("{} (principal)", o.description) } else { o.description.clone() }).collect();
                let ids: Vec<String> = outputs.outputs.iter().filter(|o| o.active).map(|o| o.name.clone()).collect();
                let mut cur = ids.iter().position(|i| *i == active.name).unwrap_or(0);
                ui.form_row(tr!("Ajustar o monitor"), LW, |ui| {
                    if ui.popup(&mut cur, &names, 260.0) {
                        self.mon_target = ids[cur].clone();
                    }
                });
                ui.space(6.0);
            }
            // Resoluções (sem repetir as frequências) à esquerda; o resto à direita.
            let mut sizes: Vec<(u32, u32)> = Vec::new();
            for m in &active.modes {
                if let Some((w, h, _)) = glove_config::parse_mode(m) {
                    if !sizes.contains(&(w, h)) {
                        sizes.push((w, h));
                    }
                }
            }
            let current = glove_config::parse_mode(if mode_cfg.is_empty() { &active.current } else { &mode_cfg });
            let mut rows = vec![tr!("Recomendada ({})", mode_label(&active.preferred).split(',').next().unwrap_or(""))];
            rows.extend(sizes.iter().map(|(w, h)| format!("{w} × {h}")));
            let mut sel = if mode_cfg.is_empty() { Some(0) } else { current.and_then(|(w, h, _)| sizes.iter().position(|s| *s == (w, h))).map(|i| i + 1) };
            ui.horizontal(|ui| {
                ui.spacing(18.0);
                ui.column(220.0, |ui| {
                    ui.label(tr!("Resoluções:"));
                    if ui.list(&mut sel, &rows, 220.0, 180.0 + grow()) {
                        self.ask_confirm();
                        mode_changed = true;
                        mode_cfg = match sel {
                            Some(i) if i > 0 => {
                                // A frequência mais alta da resolução escolhida.
                                let (w, h) = sizes[i - 1];
                                active.modes.iter().filter(|m| glove_config::parse_mode(m).is_some_and(|(a, b, _)| (a, b) == (w, h))).max_by_key(|m| glove_config::parse_mode(m).map(|x| x.2)).cloned().unwrap_or_default()
                            }
                            _ => String::new(),
                        };
                    }
                });
                ui.column(ui.available_width(), |ui| {
                    ui.space(20.0);
                    if outputs.outputs.len() > 1 && is_primary {
                        let mut names = vec![tr!("Automático").to_string()];
                        let mut ids = vec![String::new()];
                        for o in &outputs.outputs {
                            names.push(o.description.clone());
                            ids.push(o.name.clone());
                        }
                        let mut cur = ids.iter().position(|i| *i == self.config.monitor.output).unwrap_or(0);
                        ui.label(tr!("Monitor principal (barra de menu):"));
                        if ui.popup(&mut cur, &names, 220.0) {
                            self.ask_confirm();
                            self.config.monitor.output = ids[cur].clone();
                            self.config.monitor.mode.clear();
                            mode_cfg.clear();
                            self.mon_target.clear();
                            self.save();
                        }
                        ui.space(6.0);
                    }
                    // Frequências da resolução em uso.
                    if let (Some((w, h, _)), false) = (current, mode_cfg.is_empty()) {
                        let modes: Vec<&String> = active.modes.iter().filter(|m| glove_config::parse_mode(m).is_some_and(|(a, b, _)| (a, b) == (w, h))).collect();
                        let names: Vec<String> = modes.iter().map(|m| glove_config::parse_mode(m).map(|x| tr!("{} Hz", x.2)).unwrap_or_default()).collect();
                        let mut cur = modes.iter().position(|m| **m == mode_cfg).unwrap_or(0);
                        ui.label(tr!("Taxa de atualização:"));
                        if ui.popup(&mut cur, &names, 120.0) {
                            self.ask_confirm();
                            mode_cfg = modes[cur].clone();
                            mode_changed = true;
                        }
                        ui.space(6.0);
                    }
                    if !active.current.is_empty() {
                        let t = tr!("Em uso: {}", mode_label(&active.current));
                        ui.small(&t);
                    }
                });
            });
            if mode_changed {
                if own_main {
                    self.config.monitor.mode = mode_cfg.clone();
                } else {
                    self.config.monitor.others.entry(active.name.clone()).or_default().mode = mode_cfg.clone();
                }
                self.save();
            }
            ui.space(10.0);
            // Organização: mais de um monitor ligado ao computador.
            if outputs.outputs.len() > 1 {
                let arr: [(&str, &str); 3] = [("extend", tr!("Estender a mesa")), ("mirror", tr!("Espelhar (a mesma imagem)")), ("single", tr!("Usar só o principal"))];
                let sides: [(&str, &str); 4] = [("right", tr!("À direita do principal")), ("left", tr!("À esquerda do principal")), ("above", tr!("Acima do principal")), ("below", tr!("Abaixo do principal"))];
                let names: Vec<String> = arr.iter().map(|a| a.1.to_string()).collect();
                let mut cur = arr.iter().position(|a| a.0 == self.config.monitor.arrangement).unwrap_or(0);
                ui.form_row(tr!("Com mais monitores"), LW, |ui| {
                    if ui.popup(&mut cur, &names, 220.0) {
                        self.ask_confirm();
                        self.config.monitor.arrangement = arr[cur].0.into();
                        self.save();
                    }
                });
                if self.config.monitor.arrangement == "extend" {
                    // Where the monitor being set is (each has its own side), or that it is
                    // the main one; and to make it the main one.
                    if active.name == primary.name {
                        ui.form_row(tr!("Este monitor"), LW, |ui| {
                            ui.label(tr!("É o principal (barra de menu e Dock)"));
                        });
                    } else {
                        let names: Vec<String> = sides.iter().map(|a| a.1.to_string()).collect();
                        let mut cur = sides.iter().position(|a| a.0 == self.config.monitor.side_of(&active.name)).unwrap_or(0);
                        let mut make_main = false;
                        ui.form_row(tr!("Este monitor fica"), LW, |ui| {
                            ui.horizontal(|ui| {
                                if ui.popup(&mut cur, &names, 220.0) {
                                    self.config.monitor.others.entry(active.name.clone()).or_default().side = sides[cur].0.into();
                                    self.save();
                                }
                                ui.space(8.0);
                                make_main = ui.small_button(tr!("Usar como Principal"));
                            });
                        });
                        if make_main {
                            // The old main one goes to the opposite side, seen from the new.
                            let back = match self.config.monitor.side_of(&active.name) {
                                "left" => "right",
                                "above" => "below",
                                "below" => "above",
                                _ => "left",
                            };
                            self.config.monitor = novo_monitor::arrange(&self.config.monitor, &active.name, &primary.name, back, false, true);
                            self.mon_target = active.name.clone();
                            self.save();
                        }
                    }
                    // A barra de menu e o Dock em todos os monitores (ou só no principal), e a
                    // barra dos monitores sem o foco esmaecida.
                    let m = &mut self.config.monitor;
                    let (mut barra, mut dock, mut esmaecer) = (m.menubar_all, m.dock_all, m.dim_inactive);
                    let mut mudou = false;
                    ui.form_row("", LW, |ui| {
                        mudou |= ui.checkbox(&mut barra, tr!("Barra de menu em todos os monitores"));
                    });
                    ui.form_row("", LW, |ui| {
                        mudou |= ui.checkbox(&mut dock, tr!("Dock em todos os monitores"));
                    });
                    ui.set_enabled(barra);
                    ui.form_row("", LW, |ui| {
                        mudou |= ui.checkbox(&mut esmaecer, tr!("Esmaecer a barra dos monitores sem a janela ativa"));
                    });
                    ui.set_enabled(true);
                    if mudou {
                        let m = &mut self.config.monitor;
                        (m.menubar_all, m.dock_all, m.dim_inactive) = (barra, dock, esmaecer);
                        self.save();
                    }
                } else if self.config.monitor.arrangement == "mirror" {
                    ui.form_note(LW, tr!("Os monitores usam a maior resolução que todos aceitam."));
                }
                ui.space(10.0);
            }
        }
        let auto = active.auto_scale.max(1.0);
        let names: Vec<String> = SCALES.iter().map(|v| if *v == 0.0 { tr!("Automático ({})", scale_label(auto)) } else { scale_label(*v) }).collect();
        let scale_now = if own_main { self.config.monitor.scale } else { self.config.monitor.others.get(&active.name).map_or(0.0, |o| o.scale) };
        let mut cur = SCALES.iter().position(|v| *v == scale_now).unwrap_or(0);
        ui.form_row(tr!("Tamanho da interface"), LW, |ui| {
            if ui.popup(&mut cur, &names, 180.0) {
                if own_main {
                    self.config.monitor.scale = SCALES[cur];
                } else {
                    self.config.monitor.others.entry(active.name.clone()).or_default().scale = SCALES[cur];
                }
                self.save();
            }
        });
        ui.form_note(LW, tr!("Maior = textos e janelas maiores. Automático segue a densidade da tela."));
        ui.space(6.0);
        // Taxa de atualização variável: só nos jogos e vídeos em tela cheia (na mesa, as
        // animações tremeriam com a taxa variando).
        let names = vec![tr!("Desligada").to_string(), tr!("Em jogos e vídeos em tela cheia").to_string()];
        let mut cur = usize::from(self.config.monitor.vrr);
        let capable = active.vrr;
        ui.set_enabled(capable || self.config.monitor.vrr);
        ui.form_row(tr!("Taxa variável"), LW, |ui| {
            if ui.popup(&mut cur, &names, 260.0) {
                self.config.monitor.vrr = cur == 1;
                self.save();
            }
        });
        ui.set_enabled(true);
        if capable {
            ui.form_note(LW, tr!("FreeSync ou G-Sync Compatible: a tela acompanha o ritmo do jogo, sem tropeços."));
        } else {
            ui.form_note(LW, tr!("Este monitor (ou o cabo) não tem taxa de atualização variável."));
        }
        ui.space(6.0);
        let mut extra = self.config.monitor.menu_extra;
        ui.form_row("", LW, |ui| {
            if ui.checkbox(&mut extra, tr!("Mostrar monitores na barra de menu")) {
                self.config.monitor.menu_extra = extra;
                self.save();
            }
        });

        if let Some((_, _, until)) = &self.confirm {
            let left = until.saturating_duration_since(Instant::now()).as_secs() + 1;
            ui.space(10.0);
            ui.separator();
            ui.space(6.0);
            let t = tr!("Manter esta resolução? Volta à anterior em {} s.", left);
            ui.label(&t);
            let (mut keep, mut back) = (false, false);
            ui.horizontal(|ui| {
                keep = ui.default_button(tr!("Manter"));
                back = ui.button(tr!("Reverter"));
            });
            if keep {
                self.confirm = None;
                self.confirm_arrangement = None;
                self.confirm_others = None;
            } else if back {
                self.revert();
            }
        }
    }

    /// Guarda o monitor e a resolução atuais para poder voltar.
    fn ask_confirm(&mut self) {
        if self.confirm.is_none() {
            self.confirm_arrangement = Some(self.config.monitor.arrangement.clone());
            self.confirm_others = Some(self.config.monitor.others.clone());
            let m = &self.config.monitor;
            self.confirm = Some((m.output.clone(), m.mode.clone(), Instant::now() + Duration::from_secs(CONFIRM_SECS)));
        } else if let Some(c) = self.confirm.as_mut() {
            c.2 = Instant::now() + Duration::from_secs(CONFIRM_SECS);
        }
    }

    fn revert(&mut self) {
        if let Some((output, mode, _)) = self.confirm.take() {
            self.config.monitor.output = output;
            self.config.monitor.mode = mode;
            if let Some(a) = self.confirm_arrangement.take() {
                self.config.monitor.arrangement = a;
            }
            if let Some(o) = self.confirm_others.take() {
                self.config.monitor.others = o;
            }
            self.save();
        }
    }

    /// Velocidade do clique duplo: slider de 0 (muito lenta, 900 ms) a 1 (rápida, 200 ms).
    fn double_click_row(&mut self, ui: &mut Ui, lw: f32) {
        let mut v = (900.0 - self.config.pointer.double_click_ms as f32) / 700.0;
        ui.form_row(tr!("Velocidade do clique duplo"), lw, |ui| {
            let t = Ticks { count: 8, labels: &[(0.0, tr!("Muito lenta")), (1.0, tr!("Rápida"))], snap: false };
            if ui.slider_ticks(&mut v, 0.0, 1.0, 240.0, &t, true) {
                self.config.pointer.double_click_ms = (900.0 - v * 700.0).round() as u32;
                self.save();
            }
        });
        // Área de teste: o clique duplo troca o texto.
        ui.form_row("", lw, |ui| {
            let r = ui.alloc(240.0, 30.0);
            let ok = TEST_DBL.with(|t| t.get());
            ui.c.fill(rrect(r.x, r.y, r.w, r.h, 4.0), &solid(if ok { rgba(220, 238, 214, 255) } else { rgba(255, 255, 255, 200) }));
            ui.c.stroke(rrect(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, 4.0), &solid(rgba(0, 0, 0, 60)), 1.0);
            let t = if ok { tr!("Clique duplo reconhecido!") } else { tr!("Clique duas vezes aqui para testar") };
            let tw = ui.text_width(t, 11.0, false);
            ui.fonts.draw(ui.c, t, r.x + (r.w - tw) / 2.0, r.y + 19.0, 11.0, false, rgba(60, 60, 66, 255));
            let h = ui.hit(r);
            if h.double {
                TEST_DBL.with(|t| t.set(!t.get()));
            }
        });
    }

    fn mouse(&mut self, ui: &mut Ui) {
        const LW: f32 = 210.0;
        let p = self.config.pointer.clone();
        ui.space(6.0);
        let mut speed = p.speed as f32;
        ui.form_row(tr!("Velocidade de rastreamento"), LW, |ui| {
            let t = Ticks { count: 10, labels: &[(0.0, tr!("Lenta")), (1.0, tr!("Rápida"))], snap: false };
            if ui.slider_ticks(&mut speed, -1.0, 1.0, 240.0, &t, true) {
                self.config.pointer.speed = (speed as f64 * 20.0).round() / 20.0;
                self.save();
            }
        });
        ui.space(6.0);
        let mut scroll = p.scroll_speed.clamp(0.25, 3.0) as f32;
        ui.form_row(tr!("Velocidade de rolagem"), LW, |ui| {
            let t = Ticks { count: 8, labels: &[(0.0, tr!("Lenta")), (1.0, tr!("Rápida"))], snap: false };
            if ui.slider_ticks(&mut scroll, 0.25, 3.0, 240.0, &t, true) {
                self.config.pointer.scroll_speed = (scroll as f64 * 20.0).round() / 20.0;
                self.save();
            }
        });
        ui.space(6.0);
        self.double_click_row(ui, LW);
        ui.space(10.0);
        let mut primary = usize::from(p.left_handed);
        ui.form_row(tr!("Botão principal do mouse"), LW, |ui| {
            ui.horizontal(|ui| {
                ui.spacing(14.0);
                if ui.radio_group(&mut primary, &[tr!("Esquerdo"), tr!("Direito")]) {
                    self.config.pointer.left_handed = primary == 1;
                    self.save();
                }
            });
        });
        ui.space(4.0);
        let mut acc = p.acceleration;
        ui.form_row("", LW, |ui| {
            if ui.checkbox(&mut acc, tr!("Aceleração (anda mais quando o mouse se move rápido)")) {
                self.config.pointer.acceleration = acc;
                self.save();
            }
            let mut nat = p.natural_scroll;
            if ui.checkbox(&mut nat, tr!("Rolagem natural (o conteúdo acompanha a roda)")) {
                self.config.pointer.natural_scroll = nat;
                self.save();
            }
        });
        if self.nested() {
            ui.space(8.0);
            ui.separator();
            ui.space(4.0);
            ui.small(tr!("Dentro de outro desktop só a rolagem e o clique duplo valem agora; o resto vale na sessão Glove."));
        }
    }

    fn trackpad(&mut self, ui: &mut Ui) {
        const LW: f32 = 210.0;
        let t = self.config.touchpad.clone();
        ui.space(6.0);
        let mut speed = t.speed as f32;
        ui.form_row(tr!("Velocidade de rastreamento"), LW, |ui| {
            let ticks = Ticks { count: 10, labels: &[(0.0, tr!("Lenta")), (1.0, tr!("Rápida"))], snap: false };
            if ui.slider_ticks(&mut speed, -1.0, 1.0, 240.0, &ticks, true) {
                self.config.touchpad.speed = (speed as f64 * 20.0).round() / 20.0;
                self.save();
            }
        });
        ui.space(6.0);
        self.double_click_row(ui, LW);
        ui.space(10.0);
        ui.form_row(tr!("Gestos do trackpad"), LW, |ui| {
            let mut tap = t.tap_to_click;
            if ui.checkbox(&mut tap, tr!("Tocar para clicar")) {
                self.config.touchpad.tap_to_click = tap;
                self.save();
            }
            let mut drag = t.tap_drag;
            if ui.checkbox(&mut drag, tr!("Tocar duas vezes e arrastar")) {
                self.config.touchpad.tap_drag = drag;
                self.save();
            }
            let mut nat = t.natural_scroll;
            if ui.checkbox(&mut nat, tr!("Rolagem natural (o conteúdo acompanha os dedos)")) {
                self.config.touchpad.natural_scroll = nat;
                self.save();
            }
        });
        ui.space(6.0);
        ui.form_row(tr!("Vários dedos"), LW, |ui| {
            let mut g = t.gestures;
            if ui.checkbox(&mut g, tr!("Usar gestos com três e quatro dedos")) {
                self.config.touchpad.gestures = g;
                self.save();
            }
            ui.small(tr!("3 dedos para cima: Exposé · para baixo: janelas do app"));
            ui.small(tr!("3 dedos para os lados: trocar de mesa virtual"));
            ui.small(tr!("Pinçar com 4 dedos: Todos os Apps · abrir: mostrar a mesa"));
        });
        ui.space(6.0);
        let mut v = if t.two_finger_right_click { 0 } else { 1 };
        ui.form_row(tr!("Clique secundário"), LW, |ui| {
            if ui.radio_group(&mut v, &[tr!("Com dois dedos"), tr!("No canto inferior direito")]) {
                self.config.touchpad.two_finger_right_click = v == 0;
                self.save();
            }
        });
        ui.space(6.0);
        let mut dwt = t.disable_while_typing;
        ui.form_row("", LW, |ui| {
            if ui.checkbox(&mut dwt, tr!("Ignorar o trackpad enquanto digito")) {
                self.config.touchpad.disable_while_typing = dwt;
                self.save();
            }
        });
        if self.nested() {
            ui.space(8.0);
            ui.separator();
            ui.space(4.0);
            ui.small(tr!("Dentro de outro desktop o trackpad segue o desktop de lá; isto vale na sessão Glove."));
        }
    }

    /// A janela "Adicionar Teclado": uma busca no catálogo de layouts do sistema; clicar
    /// num teclado o acrescenta à lista e o escolhe.
    fn janela_teclado(&mut self, ui: &mut Ui) {
        let (w, h) = (ui.c.w, ui.c.h);
        ui.c.fill_rect(0.0, 0.0, w, h, &solid(ui.theme.body_a));
        let catalogo = glove_config::catalogo_teclado();
        ui.area(Rect::new(20.0, 16.0, w - 40.0, h - 30.0), |ui| {
            if catalogo.is_empty() {
                ui.paragraph(tr!("O catálogo de teclados do sistema não foi encontrado (pacote xkb-data)."));
                return;
            }
            ui.paragraph(tr!("Busque pelo idioma ou pelo nome do teclado (ex.: abnt, alemão, dvorak). Clique para acrescentar à lista."));
            ui.space(6.0);
            ui.search_field(&mut self.layout_busca, &tr!("Buscar teclado"), w - 60.0);
            ui.space(8.0);
            let busca = self.layout_busca.to_lowercase();
            let achados: Vec<&glove_config::Catalogo> = catalogo
                .iter()
                .filter(|c| busca.trim().is_empty() || format!("{} {} {}", c.0, c.1, c.2).to_lowercase().contains(busca.trim()))
                .take(40)
                .collect();
            if busca.trim().is_empty() {
                ui.small(tr!("Digite para ver os teclados."));
            }
            for c in achados {
                let id = glove_config::layout_id(&c.0, &c.1);
                let ja = todos_layouts(&self.config.keyboard).iter().any(|t| glove_config::layout_id(&t.0, &t.1) == id);
                let rotulo = if ja { format!("✓  {}", c.2) } else { format!("+  {}", c.2) };
                ui.push_id(&id, |ui| {
                    if ui.button(&rotulo) && !ja {
                        self.config.keyboard.extra_layouts.push(id.clone());
                        self.config.keyboard.layout = c.0.clone();
                        self.config.keyboard.variant = c.1.clone();
                        self.save();
                    }
                });
            }
        });
    }

    /// Menu de Entrada: os layouts que a barra e a tecla de troca oferecem.
    fn menu_entrada(&mut self, ui: &mut Ui) {
        ui.small(tr!("Marque os layouts que você usa. A barra de menu e Super+Alt+espaço passam por eles."));
        ui.space(6.0);
        for (l, v, name, badge) in todos_layouts(&self.config.keyboard).into_iter().map(|x| (x.0, x.1, x.2, x.3)) {
            let id = glove_config::layout_id(&l, &v);
            let mut on = self.config.keyboard.input_menu.contains(&id);
            let label = format!("{}  ({badge})", name);
            ui.push_id(&id, |ui| {
                if ui.checkbox(&mut on, &label) {
                    let ordem: Vec<String> = todos_layouts(&self.config.keyboard).iter().map(|t| glove_config::layout_id(&t.0, &t.1)).collect();
                    let list = &mut self.config.keyboard.input_menu;
                    if on {
                        // Mantém a ordem da tabela.
                        list.push(id.clone());
                        list.sort_by_key(|x| ordem.iter().position(|t| t == x).unwrap_or(999));
                    } else {
                        list.retain(|x| *x != id);
                    }
                    self.save();
                }
            });
        }
        ui.space(8.0);
        let mut show = self.config.keyboard.show_input_menu;
        if ui.checkbox(&mut show, tr!("Mostrar o Menu de Entrada na barra de menu")) {
            self.config.keyboard.show_input_menu = show;
            self.save();
        }
        // The clipboard history (Super+Shift+V also opens it where one is typing).
        let mut clip = self.config.clipboard_menu;
        if ui.checkbox(&mut clip, tr!("Mostrar o histórico da área de transferência na barra de menu")) {
            self.config.clipboard_menu = clip;
            self.save();
        }
    }

    fn atalhos(&mut self, ui: &mut Ui) {
        ui.small(tr!("Clique num atalho e pressione a nova combinação (Esc cancela)."));
        ui.space(4.0);
        // A coluna dos nomes cabe o maior nome (a mesma em todos os grupos); o campo fica com o resto.
        let avail = ui.available_width();
        let names_w = SHORTCUT_GROUPS.iter().flat_map(|(_, a)| a.iter()).map(|a| ui.label_width(glove_config::action_label(a))).fold(0.0_f32, f32::max) + 8.0;
        let field_w = (avail - names_w - 12.0).clamp(150.0, 220.0);
        let label_w = names_w.min(avail - field_w - 12.0).max(80.0);
        for (gi, (group, actions)) in SHORTCUT_GROUPS.iter().enumerate() {
            ui.push_id(group, |ui| {
                ui.disclosure(&mut self.open_groups[gi], tr(group));
            });
            if !self.open_groups[gi] {
                continue;
            }
            for action in actions.iter() {
                let label = glove_config::action_label(action);
                let mut keys = self.config.shortcut(action).unwrap_or("").to_string();
                let mut changed = false;
                ui.push_id(action, |ui| {
                    ui.horizontal(|ui| {
                        ui.label_right(label, label_w);
                        changed = ui.shortcut_field(&mut keys, field_w);
                    });
                });
                if changed {
                    match self.config.shortcuts.iter_mut().find(|s| s.action == *action) {
                        Some(s) => s.keys = keys,
                        None => self.config.shortcuts.push(glove_config::Shortcut { action: action.to_string(), keys }),
                    }
                    self.save();
                }
            }
            ui.space(2.0);
        }
        ui.space(6.0);
        if ui.button(tr!("Restaurar padrões")) {
            self.config.shortcuts = glove_config::default_shortcuts();
            self.save();
        }
    }
}

/// Passos dos sliders de energia, em minutos (0 = nunca, no fim).
const ENERGY_STEPS: [u32; 14] = [1, 2, 3, 5, 10, 15, 20, 30, 45, 60, 90, 120, 180, 0];

fn minutes_label(m: u32) -> String {
    match m {
        0 => tr!("Nunca").into(),
        m if m < 60 => tr!("{} min", m),
        60 => tr!("1 hora").into(),
        m if m % 60 == 0 => tr!("{} horas", m / 60),
        m => tr!("{} h {} min", m / 60, m % 60),
    }
}

/// Tem bateria? (como o compositor: kernel, ou o EC do Chromebook.)
fn has_battery() -> bool {
    glove_power::read().is_some()
}

/// Está na bateria agora (há bateria e não está na tomada)?
fn on_battery() -> bool {
    glove_power::read().is_some_and(|b| !b.on_ac)
}

impl Prefs {
    /// Mídia Removível: o que fazer quando um pendrive ou disco é conectado.
    fn midia(&mut self, ui: &mut Ui) {
        const LW: f32 = 230.0;
        ui.space(8.0);
        let opts = [tr!("Abrir no Arquivos").to_string(), tr!("Não fazer nada").to_string()];
        let ids = ["open", "nothing"];
        let mut cur = ids.iter().position(|i| *i == self.config.removable_action).unwrap_or(0);
        ui.form_row(tr!("Ao conectar um pendrive ou disco"), LW, |ui| {
            if ui.popup(&mut cur, &opts, 200.0) {
                self.config.removable_action = ids[cur].to_string();
                self.save();
            }
        });
        ui.form_note(LW, tr!("Ele também aparece na mesa, ao lado do Disco."));
        ui.space(14.0);
        // CDs e DVDs (como o painel do Tiger).
        let data_opts = [tr!("Abrir no Arquivos").to_string(), tr!("Não fazer nada").to_string()];
        let data_ids = ["open", "nothing"];
        let mut cur = data_ids.iter().position(|i| *i == self.config.media.data_disc).unwrap_or(0);
        ui.form_row(tr!("Ao inserir um CD ou DVD de dados"), LW, |ui| {
            if ui.popup(&mut cur, &data_opts, 200.0) {
                self.config.media.data_disc = data_ids[cur].to_string();
                self.save();
            }
        });
        ui.space(6.0);
        let dvd_opts = [tr!("Abrir no Vídeo").to_string(), tr!("Abrir no Arquivos").to_string(), tr!("Não fazer nada").to_string()];
        let dvd_ids = ["video", "open", "nothing"];
        let mut cur = dvd_ids.iter().position(|i| *i == self.config.media.video_dvd).unwrap_or(0);
        ui.form_row(tr!("Ao inserir um DVD de vídeo"), LW, |ui| {
            if ui.popup(&mut cur, &dvd_opts, 200.0) {
                self.config.media.video_dvd = dvd_ids[cur].to_string();
                self.save();
            }
        });
    }

    /// Segurança: senha ao voltar, sair por inatividade e o firewall (ufw).
    fn seguranca(&mut self, ui: &mut Ui) {
        ui.space(8.0);
        // The password of the account, and its fingers.
        let has_password = self.contas.password_section(ui);
        self.digitais.ui(ui, has_password);
        ui.space(14.0);
        ui.separator();
        ui.space(8.0);
        ui.heading(tr!("Bloqueio"));
        ui.space(4.0);
        let mut pw = self.config.energy.require_password;
        if ui.checkbox(&mut pw, tr!("Pedir a senha ao sair do repouso ou do protetor de tela")) {
            self.config.energy.require_password = pw;
            self.save();
        }
        ui.space(10.0);
        let mut on = self.config.security.logout_minutes > 0;
        if ui.checkbox(&mut on, tr!("Encerrar a sessão depois de um tempo sem uso")) {
            self.config.security.logout_minutes = if on { 60 } else { 0 };
            self.save();
        }
        if on {
            ui.indent(20.0, |ui| {
                if let Some(m) = Self::minutes_slider(ui, tr!("Depois de:"), self.config.security.logout_minutes) {
                    self.config.security.logout_minutes = m;
                    self.save();
                }
                ui.small(tr!("Antes de sair, aparece o aviso com a contagem (mexer no mouse cancela)."));
            });
        }
        ui.space(14.0);
        ui.separator();
        ui.space(8.0);
        ui.heading("Firewall");
        ui.space(4.0);
        let bsd = cfg!(target_os = "freebsd");
        let installed = bsd || std::path::Path::new("/usr/sbin/ufw").exists() || std::path::Path::new("/sbin/ufw").exists();
        if !installed {
            ui.small(tr!("O firewall (ufw) não está instalado. Para instalar: sudo apt install ufw"));
            return;
        }
        // FreeBSD: o ipfw do sistema base, com as regras "workstation" do rc.firewall.
        let enabled = if bsd {
            std::process::Command::new("sysrc").args(["-n", "firewall_enable"]).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim().eq_ignore_ascii_case("yes"))
        } else {
            std::fs::read_to_string("/etc/ufw/ufw.conf").ok().is_some_and(|t| t.lines().any(|l| l.trim().eq_ignore_ascii_case("ENABLED=yes")))
        };
        ui.label(if enabled { tr!("Ligado: as conexões que chegam de fora são bloqueadas (as que você abre passam).") } else { tr!("Desligado: o computador aceita conexões de fora.") });
        ui.space(6.0);
        if ui.button(if enabled { tr!("Desligar o firewall") } else { tr!("Ligar o firewall") }) {
            let args: Vec<String> = if bsd { bsd_firewall(!enabled) } else { ["ufw", if enabled { "disable" } else { "enable" }].iter().map(|a| a.to_string()).collect() };
            self.fw_message = None;
            let sudo = admin::sudo_state();
            if sudo == admin::Sudo::Free {
                self.fw_job = Some(admin::run(args, None));
            } else if sudo == admin::Sudo::No {
                self.fw_message = Some(tr!("Só uma conta de administrador pode mudar o firewall.").to_string());
            } else {
                let what = if enabled { tr!("Desligar o firewall.") } else { tr!("Ligar o firewall.") };
                self.fw_ask = Some((args, admin::Prompt::new(what.to_string())));
            }
        }
        if let Some(rx) = &self.fw_job {
            match rx.try_recv() {
                Ok(r) => {
                    self.fw_message = r.err().map(|e| tr!("Não foi possível mudar o firewall: {}", e));
                    self.fw_job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ui.wake_after(Duration::from_millis(150)),
                Err(_) => self.fw_job = None,
            }
        }
        if let Some(m) = self.fw_message.clone() {
            ui.space(6.0);
            ui.small(&m);
        }
        ui.wake_after(Duration::from_secs(2));
    }

    /// Busca Rápida: o que aparece nos resultados e as pastas que ficam de fora.
    fn busca(&mut self, ui: &mut Ui) {
        ui.space(4.0);
        let mut tab = self.busca_tab;
        let shown = tab;
        crate::grown_tab_box(ui, &mut tab, &[tr!("Resultados"), tr!("Atalhos Web"), tr!("Comandos"), tr!("Área de Transferência"), tr!("Janelas"), tr!("Trechos")], 330.0, |ui| match shown {
            0 => self.busca_resultados(ui),
            1 => self.busca_entries(ui, 0),
            2 => self.busca_entries(ui, 1),
            3 => self.busca_clipboard(ui),
            4 => self.busca_windows(ui),
            _ => self.busca_snippets(ui),
        });
        self.busca_tab = tab;
    }

    /// Text snippets: the list, and the name, keyword and text of the chosen (or new) one.
    fn busca_snippets(&mut self, ui: &mut Ui) {
        let list = self.snip_list.get_or_insert_with(glove_config::snippets::load).clone();
        let rows: Vec<String> = list.iter().map(|s| if s.keyword.is_empty() { s.name.clone() } else { format!("{} — {}", s.name, s.keyword) }).collect();
        let lw = ui.available_width();
        let before = self.snip_sel;
        ui.list(&mut self.snip_sel, &rows, lw, 84.0 + grow());
        // Choosing one brings it to the fields, to be changed.
        if self.snip_sel != before {
            if let Some(sn) = self.snip_sel.and_then(|i| list.get(i)) {
                self.snip_name = sn.name.clone();
                self.snip_keyword = sn.keyword.clone();
                self.snip_text = glove_ui::TextBuffer::new(sn.text.clone());
            }
        }
        ui.space(6.0);
        const LW: f32 = 96.0;
        ui.form_row(tr!("Nome"), LW, |ui| {
            ui.horizontal(|ui| {
                ui.text_field(&mut self.snip_name, 170.0);
                ui.spacing(12.0);
                ui.label(tr!("Palavra-chave"));
                ui.spacing(6.0);
                ui.text_field(&mut self.snip_keyword, 110.0);
            });
        });
        ui.form_row(tr!("Texto"), LW, |ui| {
            let r = ui.alloc(lw - LW - 14.0, 84.0);
            ui.text_area(&mut self.snip_text, r);
        });
        ui.space(2.0);
        let mut changed = None;
        ui.form_row("", LW, |ui| ui.horizontal(|ui| {
            let name = self.snip_name.trim().to_string();
            ui.set_enabled(!name.is_empty() && !self.snip_text.text().trim().is_empty());
            if ui.button(tr!("Salvar")) {
                let new = glove_config::snippets::Snippet { name: name.clone(), keyword: self.snip_keyword.trim().to_string(), text: self.snip_text.text().to_string() };
                let mut all = list.clone();
                // The chosen one is changed; the same name again replaces that one.
                match self.snip_sel.filter(|i| *i < all.len()).or_else(|| all.iter().position(|s| s.name == name)) {
                    Some(i) => all[i] = new,
                    None => all.push(new),
                }
                changed = Some(all);
            }
            ui.spacing(8.0);
            ui.set_enabled(true);
            if ui.button(tr!("Novo")) {
                self.snip_sel = None;
                self.snip_name.clear();
                self.snip_keyword.clear();
                self.snip_text = glove_ui::TextBuffer::new(String::new());
            }
            ui.spacing(8.0);
            ui.set_enabled(self.snip_sel.is_some());
            if ui.button(tr!("Remover")) {
                if let Some(i) = self.snip_sel.take().filter(|i| *i < list.len()) {
                    let mut all = list.clone();
                    all.remove(i);
                    changed = Some(all);
                }
            }
            ui.set_enabled(true);
        }));
        ui.small_wrapped(tr!("No texto, {data}, {hora} e {area} viram a data, a hora e o que estiver copiado. Cole um trecho pela Busca Rápida: “Buscar Trechos”."));
        if let Some(all) = changed {
            if let Err(e) = glove_config::snippets::save(&all) {
                eprintln!("glove-prefs: snippets not saved: {e}");
            }
            self.snip_list = Some(all);
        }
    }

    /// Arranging windows: the room between them and what the half does when asked again.
    fn busca_windows(&mut self, ui: &mut Ui) {
        ui.paragraph(tr!("Os comandos de arrumar a janela em uso (Metade Esquerda, Primeiro Terço, Maximizar…) ficam na Busca Rápida; os atalhos, em Teclado ▸ Atalhos."));
        ui.space(10.0);
        let mut t = self.config.tiling.clone();
        let mut changed = false;
        let mut gap = t.gap.min(64) as f32;
        ui.form_row(tr!("Folga entre as janelas"), 170.0, |ui| {
            ui.horizontal(|ui| {
                if ui.slider(&mut gap, 0.0, 64.0, 220.0) {
                    // In steps of 2 points.
                    let g = ((gap / 2.0).round() * 2.0) as u32;
                    if g != t.gap {
                        t.gap = g;
                        changed = true;
                    }
                }
                ui.spacing(8.0);
                ui.label(&tr!("{} pt", t.gap));
            });
        });
        ui.space(8.0);
        changed |= ui.checkbox(&mut t.cycle, tr!("Repetir Metade Esquerda ou Direita alterna entre metade, um terço e dois terços"));
        if changed {
            self.config.tiling = t;
            self.save();
        }
    }

    /// Clipboard history: for how long it is kept and the apps whose copies stay out.
    fn busca_clipboard(&mut self, ui: &mut Ui) {
        let mut cp = self.config.clipboard.clone();
        let mut changed = false;
        let names = [tr!("Só nesta sessão"), tr!("1 dia"), tr!("1 semana"), tr!("1 mês"), tr!("3 meses"), tr!("Para sempre")].map(String::from);
        let mut keep = glove_config::CLIPBOARD_KEEP.iter().position(|k| *k == cp.keep).unwrap_or(0);
        ui.form_row(tr!("Guardar o histórico"), 150.0, |ui| {
            if ui.popup(&mut keep, &names, 170.0) {
                cp.keep = glove_config::CLIPBOARD_KEEP[keep].to_string();
                changed = true;
            }
        });
        ui.small_wrapped(tr!("Fora de “Só nesta sessão”, o que você copia fica guardado no disco, numa pasta que só você lê. Senhas copiadas de gerenciadores de senhas nunca entram no histórico."));
        ui.space(12.0);
        ui.label(tr!("Privacidade: o que for copiado nestes aplicativos não entra no histórico."));
        ui.space(4.0);
        let rows: Vec<String> = cp.excluded_apps.clone();
        ui.indent(16.0, |ui| {
            let lw = (ui.available_width() - 16.0).min(420.0 + (ui.available_width() - 588.0).max(0.0)).max(260.0);
            ui.list(&mut self.clip_sel, &rows, lw, 90.0 + grow());
            ui.space(6.0);
            ui.horizontal(|ui| {
                ui.text_field(&mut self.clip_new, 260.0);
                ui.spacing(8.0);
                if ui.button(tr!("Adicionar")) && !self.clip_new.trim().is_empty() {
                    let t = self.clip_new.trim().to_lowercase();
                    if !cp.excluded_apps.contains(&t) {
                        cp.excluded_apps.push(t);
                        changed = true;
                    }
                    self.clip_new.clear();
                }
                ui.spacing(8.0);
                ui.set_enabled(self.clip_sel.is_some());
                if ui.button(tr!("Remover")) {
                    if let Some(i) = self.clip_sel.take() {
                        if i < cp.excluded_apps.len() {
                            cp.excluded_apps.remove(i);
                            changed = true;
                        }
                    }
                }
                ui.set_enabled(true);
            });
            ui.small_wrapped(tr!("Escreva o nome do aplicativo, ou um pedaço dele (ex.: keepass), e clique em Adicionar."));
        });
        if changed {
            self.config.clipboard = cp;
            self.save();
        }
    }

    /// Web shortcuts (0) and commands of the user (1): a name and what it opens or runs.
    fn busca_entries(&mut self, ui: &mut Ui, which: usize) {
        let mut list = if which == 0 { self.config.search.links.clone() } else { self.config.search.commands.clone() };
        let mut changed = false;
        ui.paragraph(if which == 0 {
            tr!("Digite o nome do atalho na Busca Rápida para abrir o endereço. Com {texto} no endereço, o que vier depois do nome entra no lugar: “wiki tigre”.")
        } else {
            tr!("Digite o nome do comando na Busca Rápida para rodá-lo. Com {texto} na linha, o que vier depois do nome entra no lugar. O comando roda como você, nunca como administrador.")
        });
        ui.space(6.0);
        let rows: Vec<String> = list.iter().map(|e| format!("{} — {}", e.name, e.value)).collect();
        let lw = ui.available_width();
        let (sel, name, value) = &mut self.busca_entry[which];
        ui.list(sel, &rows, lw, 130.0 + grow());
        ui.space(6.0);
        const LW: f32 = 90.0;
        ui.form_row(tr!("Nome"), LW, |ui| {
            ui.text_field(name, 160.0);
        });
        ui.form_row(if which == 0 { tr!("Endereço") } else { tr!("Linha de comando") }, LW, |ui| {
            ui.text_field(value, lw - LW - 40.0);
        });
        ui.space(4.0);
        ui.form_row("", LW, |ui| ui.horizontal(|ui| {
            let ready = !name.trim().is_empty() && !value.trim().is_empty();
            ui.set_enabled(ready);
            if ui.button(tr!("Adicionar")) {
                // The same name again replaces the entry.
                list.retain(|e| e.name != name.trim());
                list.push(glove_config::SearchEntry { name: name.trim().to_string(), value: value.trim().to_string() });
                name.clear();
                value.clear();
                changed = true;
            }
            ui.spacing(8.0);
            ui.set_enabled(sel.is_some());
            if ui.button(tr!("Remover")) {
                if let Some(i) = sel.take() {
                    if i < list.len() {
                        list.remove(i);
                        changed = true;
                    }
                }
            }
            ui.set_enabled(true);
        }));
        if changed {
            if which == 0 {
                self.config.search.links = list;
            } else {
                self.config.search.commands = list;
            }
            self.save();
        }
    }

    fn busca_resultados(&mut self, ui: &mut Ui) {
        ui.label(tr!("Mostrar nos resultados:"));
        ui.space(4.0);
        let mut sp = self.config.search.clone();
        let mut changed = false;
        ui.indent(16.0, |ui| {
            changed |= ui.checkbox(&mut sp.apps, tr!("Aplicativos"));
            changed |= ui.checkbox(&mut sp.prefs, tr!("Preferências do Sistema"));
            changed |= ui.checkbox(&mut sp.files, tr!("Pastas e arquivos"));
            changed |= ui.checkbox(&mut sp.calculator, tr!("Contas e conversões de unidades"));
            changed |= ui.checkbox(&mut sp.system, tr!("Ações do sistema (bloquear, dormir, volume, Lixo…)"));
        });
        ui.space(12.0);
        ui.label(tr!("Privacidade: a busca não olha estas pastas."));
        ui.space(4.0);
        let rows: Vec<String> = sp.excluded.clone();
        ui.indent(16.0, |ui| {
            // Na janela mínima, 420 de largura; depois acompanha a janela.
            let lw = (ui.available_width() - 16.0).min(420.0 + (ui.available_width() - 588.0).max(0.0)).max(260.0);
            ui.list(&mut self.busca_sel, &rows, lw, 90.0 + grow());
            ui.space(6.0);
            ui.horizontal(|ui| {
                ui.text_field(&mut self.busca_nova, 260.0);
                ui.spacing(8.0);
                if ui.button(tr!("Adicionar")) && !self.busca_nova.trim().is_empty() {
                    let t = self.busca_nova.trim();
                    let p = match t.strip_prefix("~/") {
                        Some(rest) => std::env::var("HOME").map(|h| format!("{h}/{rest}")).unwrap_or_else(|_| t.to_string()),
                        None => t.to_string(),
                    };
                    if !sp.excluded.contains(&p) {
                        sp.excluded.push(p);
                        changed = true;
                    }
                    self.busca_nova.clear();
                }
                ui.spacing(8.0);
                ui.set_enabled(self.busca_sel.is_some());
                if ui.button(tr!("Remover")) {
                    if let Some(i) = self.busca_sel.take() {
                        if i < sp.excluded.len() {
                            sp.excluded.remove(i);
                            changed = true;
                        }
                    }
                }
                ui.set_enabled(true);
            });
            ui.small_wrapped(tr!("Escreva o caminho da pasta (ex.: ~/Particular) e clique em Adicionar."));
        });
        if changed {
            self.config.search = sp;
            self.save();
        }
    }

    /// Exposé e Painel: os cantos ativos e as teclas.
    fn expose(&mut self, ui: &mut Ui) {
        ui.space(8.0);
        self.hot_corners_ui(ui);
        ui.space(14.0);
        ui.separator();
        ui.space(8.0);
        // Mesas virtuais: quantas (1 desliga); no Exposé (F9) a faixa no alto mostra todas.
        let names: Vec<String> = (1..=glove_config::MAX_DESKTOPS).map(|n| n.to_string()).collect();
        let mut n = (self.config.desktops.clamp(1, glove_config::MAX_DESKTOPS) - 1) as usize;
        ui.horizontal(|ui| {
            ui.label_right(tr!("Mesas virtuais:"), 220.0);
            if ui.popup(&mut n, &names, 60.0) {
                self.config.desktops = n as u32 + 1;
                self.save();
            }
        });
        ui.paragraph(tr!("Ctrl+Super+setas trocam de mesa; com Shift, levam a janela junto. No Exposé, arraste uma janela até outra mesa."));
        ui.space(10.0);
        ui.separator();
        ui.space(8.0);
        ui.label(tr!("Atalhos de teclado:"));
        ui.space(4.0);
        for action in ["expose_all", "expose_app", "expose_desktop", "dashboard", "apps", "desk_prev", "desk_next"] {
            let label = glove_config::action_label(action);
            let mut keys = self.config.shortcut(action).unwrap_or("").to_string();
            let mut changed = false;
            ui.push_id(action, |ui| {
                ui.horizontal(|ui| {
                    ui.label_right(label, 220.0);
                    changed = ui.shortcut_field(&mut keys, 200.0);
                });
            });
            if changed {
                match self.config.shortcuts.iter_mut().find(|s| s.action == action) {
                    Some(s) => s.keys = keys,
                    None => self.config.shortcuts.push(glove_config::Shortcut { action: action.to_string(), keys }),
                }
                self.save();
            }
        }
    }

    fn acesso(&mut self, ui: &mut Ui) {
        const LW: f32 = 150.0;
        let mut tab = self.access_tab;
        let shown = tab;
        ui.space(4.0);
        crate::grown_tab_box(ui, &mut tab, &[tr!("Visão"), tr!("Mouse")], 290.0, |ui| match shown {
            0 => {
                let mut a = self.config.access.clone();
                let mut zoom = usize::from(!a.zoom);
                ui.form_row(tr!("Zoom"), LW, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing(14.0);
                        if ui.radio_group(&mut zoom, &[tr!("Ligado"), tr!("Desligado")]) {
                            a.zoom = zoom == 0;
                        }
                    });
                });
                let mut lvl = a.zoom_level;
                ui.form_row(tr!("Ampliação"), LW, |ui| {
                    let t = Ticks { count: 8, labels: &[(0.0, tr!("1,5×")), (1.0, "8×")], snap: false };
                    if ui.slider_ticks(&mut lvl, 1.5, 8.0, 260.0, &t, a.zoom) {
                        a.zoom_level = (lvl * 4.0).round() / 4.0;
                    }
                });
                ui.form_note(LW, tr!("Super+Alt+8 liga e desliga; Super+Alt+= e Super+Alt+− aproximam e afastam."));
                ui.space(10.0);
                let mut inv = usize::from(a.invert);
                ui.form_row(tr!("Monitor|tela"), LW, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing(14.0);
                        if ui.radio_group(&mut inv, &[tr!("Preto no branco"), tr!("Branco no preto")]) {
                            a.invert = inv == 1;
                        }
                    });
                    ui.checkbox(&mut a.grayscale, tr!("Usar escala de cinza"));
                });
                let mut ct = a.contrast;
                ui.form_row(tr!("Melhorar o contraste"), LW, |ui| {
                    let t = Ticks { count: 5, labels: &[(0.0, "Normal"), (1.0, tr!("Máximo"))], snap: false };
                    if ui.slider_ticks(&mut ct, 0.0, 1.0, 260.0, &t, true) {
                        a.contrast = (ct * 20.0).round() / 20.0;
                    }
                });
                if a != self.config.access {
                    self.config.access = a;
                    self.save();
                }
            }
            _ => {
                let mut k = self.config.access.cursor_size;
                ui.form_row(tr!("Tamanho do cursor"), LW, |ui| {
                    let t = Ticks { count: 7, labels: &[(0.0, "Normal"), (1.0, tr!("Grande"))], snap: false };
                    if ui.slider_ticks(&mut k, 1.0, 4.0, 260.0, &t, true) {
                        self.config.access.cursor_size = (k * 4.0).round() / 4.0;
                        self.save();
                    }
                });
                // Prévia: a seta no tamanho escolhido.
                ui.form_row("", LW, |ui| {
                    let s = 24.0 * self.config.access.cursor_size;
                    let r = ui.alloc(s.max(24.0), s.max(24.0));
                    if let Some(c) = glove_ui::paint::chrome::cursor_arrow(ui.c.scale * self.config.access.cursor_size) {
                        ui.c.draw_canvas(&c, r.x, r.y);
                    }
                });
                if self.nested() {
                    ui.form_note(LW, tr!("Dentro de outro desktop a seta é a dele; isto vale na sessão Glove."));
                }
            }
        });
        self.access_tab = tab;
    }

    /// Slider de minutos (com "Nunca" no fim); devolve o novo valor se mudou.
    fn minutes_slider(ui: &mut Ui, label: &str, minutes: u32) -> Option<u32> {
        let mut idx = ENERGY_STEPS.iter().position(|m| *m == minutes).unwrap_or_else(|| ENERGY_STEPS.iter().position(|m| *m >= minutes).unwrap_or(ENERGY_STEPS.len() - 1)) as f32;
        let mut out = None;
        ui.label(label);
        ui.indent(16.0, |ui| {
            ui.horizontal(|ui| {
                let t = Ticks { count: ENERGY_STEPS.len(), labels: &[(0.0, "1 min"), (5.0 / 13.0, "15 min"), (9.0 / 13.0, "1 h"), (1.0, tr!("Nunca"))], snap: true };
                if ui.slider_ticks(&mut idx, 0.0, (ENERGY_STEPS.len() - 1) as f32, 380.0, &t, true) {
                    out = Some(ENERGY_STEPS[idx.round() as usize]);
                }
                let v = minutes_label(ENERGY_STEPS[idx.round() as usize]);
                ui.label(&v);
            });
        });
        out
    }

    fn energia(&mut self, ui: &mut Ui) {
        let battery = has_battery();
        if battery {
            ui.horizontal(|ui| {
                ui.label_right(tr!("Configurações para:"), 200.0);
                let names = vec![tr!("Adaptador de energia").to_string(), tr!("Bateria").to_string()];
                ui.popup(&mut self.energy_source, &names, 200.0);
            });
            ui.space(8.0);
        }
        let on_bat = battery && self.energy_source == 1;
        let mut tab = self.energy_tab;
        let shown = tab;
        crate::grown_tab_box(ui, &mut tab, &[tr!("Repouso"), tr!("Opções")], 200.0, |ui| match shown {
            0 => {
                let (screen, sleep) = self.config.energy.timeouts(on_bat);
                if let Some(m) = Self::minutes_slider(ui, tr!("Colocar o computador em repouso quando inativo por:"), sleep) {
                    if on_bat { self.config.energy.battery_sleep_minutes = m } else { self.config.energy.sleep_minutes = m }
                    self.save();
                }
                ui.space(10.0);
                if let Some(m) = Self::minutes_slider(ui, tr!("Apagar a tela quando inativo por:"), screen) {
                    if on_bat { self.config.energy.battery_screen_off_minutes = m } else { self.config.energy.screen_off_minutes = m }
                    self.save();
                }
                // Aviso da era: a tela não apaga depois do repouso.
                let (screen, sleep) = self.config.energy.timeouts(on_bat);
                if sleep > 0 && (screen == 0 || screen >= sleep) {
                    ui.space(6.0);
                    ui.small(tr!("A tela não vai apagar antes: o computador entra em repouso primeiro."));
                }
            }
            _ => {
                let e = self.config.energy.clone();
                let mut pw = e.require_password;
                if ui.checkbox(&mut pw, tr!("Pedir senha ao sair do repouso ou da tela apagada")) {
                    self.config.energy.require_password = pw;
                    self.save();
                }
                if battery {
                    let mut dim = e.dim_on_battery;
                    if ui.checkbox(&mut dim, tr!("Diminuir um pouco o brilho da tela ao usar a bateria")) {
                        self.config.energy.dim_on_battery = dim;
                        self.save();
                    }
                    let mut menu = e.battery_menu;
                    if ui.checkbox(&mut menu, tr!("Mostrar o estado da bateria na barra de menu")) {
                        self.config.energy.battery_menu = menu;
                        self.save();
                    }
                    let mut pct = self.config.battery_percent;
                    ui.indent(22.0, |ui| {
                        if ui.checkbox(&mut pct, tr!("Mostrar a porcentagem")) {
                            self.config.battery_percent = pct;
                            self.save();
                        }
                    });
                }
                ui.space(8.0);
                ui.small(if cfg!(target_os = "freebsd") { tr!("O botão de ligar e a tampa seguem o sistema (ACPI); fechar a tampa apaga a tela.") } else { tr!("O botão de ligar e a tampa seguem o sistema (logind); fechar a tampa apaga a tela.") });
            }
        });
        self.energy_tab = tab;
        ui.space(8.0);
        ui.horizontal(|ui| {
            ui.space(ui.available_width() - 160.0);
            if ui.button(tr!("Restaurar Padrões")) {
                let d = glove_config::Energy::default();
                if on_bat {
                    self.config.energy.battery_screen_off_minutes = d.battery_screen_off_minutes;
                    self.config.energy.battery_sleep_minutes = d.battery_sleep_minutes;
                } else {
                    self.config.energy.screen_off_minutes = d.screen_off_minutes;
                    self.config.energy.sleep_minutes = d.sleep_minutes;
                }
                self.save();
            }
        });
    }

    fn som(&mut self, ui: &mut Ui) {
        const SINK: &str = "@DEFAULT_AUDIO_SINK@";
        const SOURCE: &str = "@DEFAULT_AUDIO_SOURCE@";
        let mut tab = self.sound_tab;
        let shown = tab;
        ui.space(4.0);
        crate::grown_tab_box(ui, &mut tab, &[tr!("Efeitos Sonoros"), tr!("Saída"), tr!("Entrada")], 280.0, |ui| match shown {
            0 => {
                ui.label(tr!("Escolher um alerta sonoro:"));
                let rows: Vec<String> = glove_config::sons::ALERTS.iter().map(|a| glove_config::sons::alert_label(a).to_string()).collect();
                let mut sel = glove_config::sons::ALERTS.iter().position(|a| *a == self.config.sound.alert);
                let (lx, ly) = ui.cursor();
                let list_r = Rect::new(lx, ly, ui.available_width(), 118.0 + grow());
                let again = ui.mouse_pressed() && list_r.contains(ui.pointer());
                if ui.list(&mut sel, &rows, ui.available_width(), list_r.h) {
                    if let Some(i) = sel {
                        // What is stored is the id; the list shows the translated name.
                        self.config.sound.alert = glove_config::sons::ALERTS[i].to_string();
                        self.save();
                        glove_config::sons::play(&self.config.sound.alert, self.config.sound.alert_volume.max(0.3));
                    }
                } else if again {
                    // Clicar no alerta já escolhido toca de novo.
                    glove_config::sons::play(&self.config.sound.alert, self.config.sound.alert_volume.max(0.3));
                }
                ui.space(6.0);
                let mut v = self.config.sound.alert_volume;
                ui.form_row(tr!("Volume do alerta"), 150.0, |ui| {
                    let t = Ticks { count: 2, labels: &[(0.0, tr!("Baixo")), (1.0, "Alto")], snap: false };
                    if ui.slider_ticks(&mut v, 0.0, 1.0, 240.0, &t, true) {
                        self.config.sound.alert_volume = (v * 20.0).round() / 20.0;
                        self.save();
                    }
                });
                let mut fb = self.config.sound.volume_feedback;
                ui.form_row("", 150.0, |ui| {
                    if ui.checkbox(&mut fb, tr!("Tocar retorno ao mudar o volume")) {
                        self.config.sound.volume_feedback = fb;
                        self.save();
                    }
                });
            }
            n => {
                let Some(snap) = self.audio.clone() else {
                    ui.small(if cfg!(target_os = "freebsd") { tr!("O som do sistema não respondeu (o comando mixer não encontrou nenhuma placa de som).") } else { tr!("O PipeWire não respondeu (o comando pw-dump não está disponível).") });
                    return;
                };
                let dir = if n == 1 { som::Direction::Output } else { som::Direction::Input };
                let list = snap.ports(dir);
                let what = if n == 1 { tr!("a saída") } else { tr!("a entrada") };
                let t = tr!("Escolher um dispositivo para {} de som:", what);
                ui.label(&t);
                let rows: Vec<TableRow> = list.iter().map(|p| TableRow { cells: vec![p.name.clone(), p.kind.label().to_string()], ..TableRow::default() }).collect();
                let sel = list.iter().position(|p| p.default);
                let cols = [Column::new(tr!("Nome"), 0.7).fixed(), Column::new(tr!("Tipo"), 0.3).fixed()];
                let (lx, ly) = ui.cursor();
                let area = Rect::new(lx, ly, ui.available_width(), 120.0 + grow());
                let r = ui.table(area, &cols, &rows, sel, &mut self.sound_table, &TableStyle { row_h: 20.0, ..TableStyle::default() });
                ui.space(area.h);
                if let Some(i) = r.pressed.filter(|i| Some(*i) != sel) {
                    let port = list[i].clone();
                    if let Some(a) = self.audio.as_mut() {
                        let l = if n == 1 { &mut a.outputs } else { &mut a.inputs };
                        for (k, d) in l.iter_mut().enumerate() {
                            d.default = k == i;
                        }
                    }
                    self.audio_rx = None;
                    self.audio_switch = Some(som::select_async(port, dir));
                }
                if rows.is_empty() {
                    ui.small(tr!("Nenhum dispositivo encontrado."));
                }
                if n == 2 {
                    ui.space(8.0);
                    let mut v = snap.inputs.iter().find(|d| d.default).map_or(0.0, |d| d.volume);
                    let has = snap.inputs.iter().any(|d| d.default && d.node.is_some());
                    ui.form_row(tr!("Volume de entrada"), 150.0, |ui| {
                        let t = Ticks { count: 2, labels: &[(0.0, tr!("Baixo")), (1.0, "Alto")], snap: false };
                        if ui.slider_ticks(&mut v, 0.0, 1.0, 240.0, &t, has) {
                            som::set_volume(SOURCE, v);
                            if let Some(d) = self.audio.as_mut().and_then(|a| a.inputs.iter_mut().find(|d| d.default)) {
                                d.volume = v;
                            }
                        }
                    });
                }
            }
        });
        self.sound_tab = tab;
        ui.space(10.0);
        // Volume de saída e mudo, embaixo de todas as abas (como no 10.4).
        let out = self.audio.as_ref().and_then(|a| a.outputs.iter().find(|d| d.default && d.node.is_some()).cloned());
        let has = out.is_some();
        let (mut vol, mut muted) = out.map_or((0.0, false), |d| (d.volume, d.muted));
        ui.form_row(tr!("Volume de saída"), 150.0, |ui| {
            ui.horizontal(|ui| {
                ui.spacing(14.0);
                if ui.slider_ticks(&mut vol, 0.0, 1.0, 240.0, &Ticks { count: 0, labels: &[], snap: false }, has) {
                    som::set_volume(SINK, vol);
                    if muted && vol > 0.0 {
                        som::set_mute(SINK, false);
                        muted = false;
                    }
                    if let Some(d) = self.audio.as_mut().and_then(|a| a.outputs.iter_mut().find(|d| d.default)) {
                        d.volume = vol;
                        d.muted = muted;
                    }
                }
                if ui.checkbox(&mut muted, tr!("Mudo")) && has {
                    som::set_mute(SINK, muted);
                    if let Some(d) = self.audio.as_mut().and_then(|a| a.outputs.iter_mut().find(|d| d.default)) {
                        d.muted = muted;
                    }
                }
            });
        });
        let mut extra = self.config.sound.menu_extra;
        ui.form_row("", 150.0, |ui| {
            if ui.checkbox(&mut extra, tr!("Mostrar volume na barra de menu")) {
                self.config.sound.menu_extra = extra;
                self.save();
            }
        });
    }

    /// Programas que o próprio Glove abre: o Terminal do atalho, o navegador do
    /// app Navegador, onde a Lixeira abre e os apps X11.
    fn padrao_glove(&mut self, ui: &mut Ui) {
        const LW: f32 = 120.0;
        let in_path = |p: &str| std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|d| d.join(p).is_file()));
        ui.space(10.0);
        ui.separator();
        ui.space(6.0);
        ui.label(tr!("Programas que o Glove abre:"));
        ui.space(4.0);
        // Terminal (atalho Abrir Terminal e Super+Enter).
        let mut terms: Vec<(String, String)> = vec![("glove-term".into(), tr!("Terminal (Glove)").into())];
        for (cmd, name) in [("gnome-terminal", tr!("Terminal do GNOME")), ("kitty", "kitty"), ("alacritty", "Alacritty"), ("foot", "foot"), ("wezterm", "WezTerm"), ("konsole", "Konsole"), ("xfce4-terminal", tr!("Terminal do Xfce")), ("tilix", "Tilix"), ("xterm", "XTerm")] {
            if in_path(cmd) {
                terms.push((cmd.into(), name.into()));
            }
        }
        if !terms.iter().any(|t| t.0 == self.config.terminal) && !self.config.terminal.is_empty() {
            terms.push((self.config.terminal.clone(), self.config.terminal.clone()));
        }
        let names: Vec<String> = terms.iter().map(|t| t.1.clone()).collect();
        let mut cur = terms.iter().position(|t| t.0 == self.config.terminal).unwrap_or(0);
        ui.form_row(tr!("Terminal"), LW, |ui| {
            if ui.popup(&mut cur, &names, 260.0) {
                self.config.terminal = terms[cur].0.clone();
                self.save();
            }
        });
        // Navegador do app Navegador (Automático = pela memória do computador).
        let mut browsers: Vec<(String, String)> = vec![(String::new(), tr!("Automático (pela memória)").into())];
        for (cmd, name) in [("firefox", "Firefox"), ("jangada", "Jangada"), ("netsurf-gtk3", "NetSurf"), ("chromium", "Chromium"), ("chromium-browser", "Chromium"), ("google-chrome", "Google Chrome"), ("brave-browser", "Brave"), ("epiphany", tr!("Web (GNOME)")), ("falkon", "Falkon")] {
            if in_path(cmd) {
                browsers.push((cmd.into(), name.into()));
            }
        }
        let names: Vec<String> = browsers.iter().map(|t| t.1.clone()).collect();
        let mut cur = browsers.iter().position(|t| t.0 == self.config.browser).unwrap_or(0);
        ui.form_row(tr!("Navegador"), LW, |ui| {
            if ui.popup(&mut cur, &names, 260.0) {
                self.config.browser = browsers[cur].0.clone();
                self.save();
            }
        });
        // Lixeira do Dock: no Arquivos do Glove ou em outro gerenciador.
        let mut trash: Vec<(String, String)> = vec![("glove-files ~/.local/share/Trash/files".into(), tr!("Arquivos (Glove)").into())];
        for (cmd, name) in [("nautilus trash:///", "Nautilus"), ("thunar trash:///", "Thunar"), ("dolphin trash:/", "Dolphin"), ("nemo trash:///", "Nemo")] {
            if in_path(cmd.split_whitespace().next().unwrap_or("")) {
                trash.push((cmd.into(), name.into()));
            }
        }
        let names: Vec<String> = trash.iter().map(|t| t.1.clone()).collect();
        let mut cur = trash.iter().position(|t| t.0 == self.config.trash_command).unwrap_or(0);
        ui.form_row(tr!("Lixeira abre no"), LW, |ui| {
            if ui.popup(&mut cur, &names, 260.0) {
                self.config.trash_command = trash[cur].0.clone();
                self.save();
            }
        });
        let mut x11 = self.config.x11_apps;
        ui.form_row("", LW, |ui| {
            if ui.checkbox(&mut x11, tr!("Abrir apps X11 (Xwayland, uns 20 MB a mais)")) {
                self.config.x11_apps = x11;
                self.save();
            }
        });
        ui.form_note(LW, tr!("Os apps X11 ligam ou desligam na próxima sessão."));
        let mut native = self.config.x11_native;
        ui.set_enabled(x11);
        ui.form_row("", LW, |ui| {
            if ui.checkbox(&mut native, tr!("Apps X11 e jogos na resolução real da tela")) {
                self.config.x11_native = native;
                self.save();
            }
        });
        ui.set_enabled(true);
        ui.form_note(LW, tr!("Com a tela em escala (1,5× numa tela 4K), os jogos do Wine e do Proton oferecem a resolução de verdade do monitor, e o Steam acompanha a escala. Vale na próxima sessão."));
    }

    fn terminal(&mut self, ui: &mut Ui) {
        const LW: f32 = 120.0;
        // Temas: amostras clicáveis com o fundo, o texto e algumas cores do tema.
        ui.label(tr!("Tema de cores:"));
        ui.space(4.0);
        let themes = glove_config::term_themes();
        let (sw, sh, gap) = (112.0, 62.0, 10.0);
        let per_row = ((ui.available_width() + gap) / (sw + gap)).floor().max(1.0) as usize;
        let rows = themes.len().div_ceil(per_row);
        let (x0, y0) = ui.cursor();
        let r = ui.alloc(ui.available_width(), rows as f32 * (sh + 20.0 + gap));
        for (i, t) in themes.iter().enumerate() {
            let (col, row) = (i % per_row, i / per_row);
            let bx = Rect::new(x0 + col as f32 * (sw + gap), y0 + row as f32 * (sh + 20.0 + gap), sw, sh);
            let on = self.config.terminal_theme == t.id || (i == 0 && !themes.iter().any(|x| x.id == self.config.terminal_theme));
            let c = |v: (u8, u8, u8)| rgba(v.0, v.1, v.2, 255);
            ui.c.fill(rrect(bx.x, bx.y, bx.w, bx.h, 4.0), &solid(c(t.bg)));
            let ink = c(t.fg);
            ui.fonts.draw(ui.c, "$ ls -la", bx.x + 8.0, bx.y + 18.0, 11.0, false, ink);
            ui.fonts.draw(ui.c, "drwxr-x  glove", bx.x + 8.0, bx.y + 33.0, 11.0, false, c(t.palette[4]));
            for k in 0..6 {
                ui.c.fill_rect(bx.x + 8.0 + k as f32 * 15.0, bx.y + 42.0, 12.0, 10.0, &solid(c(t.palette[k + 1])));
            }
            ui.c.fill_rect(bx.x + 8.0 + 92.0, bx.y + 42.0, 7.0, 10.0, &solid(c(t.cursor)));
            let stroke = if on { ui.theme.accent } else { rgba(120, 120, 126, 255) };
            ui.c.stroke(rrect(bx.x + 0.5, bx.y + 0.5, bx.w - 1.0, bx.h - 1.0, 4.0), &solid(stroke), if on { 3.0 } else { 1.0 });
            let nw = ui.text_width(t.name, 11.0, on);
            let name = ui.fonts.ellipsize(t.name, 11.0, on, sw + 6.0);
            ui.fonts.draw(ui.c, &name, bx.x + (sw - nw.min(sw)) / 2.0, bx.y + sh + 15.0, 11.0, on, rgba(20, 20, 20, 255));
            if ui.hit(Rect::new(bx.x, bx.y, bx.w, bx.h + 20.0)).clicked {
                self.config.terminal_theme = t.id.to_string();
                self.save();
            }
        }
        let _ = r;
        ui.form_note(0.0, tr!("As janelas do Terminal abertas mudam na hora."));
        ui.space(10.0);
        // Fonte: as famílias de largura fixa instaladas.
        if self.mono_fonts.is_none() {
            let out = std::process::Command::new("fc-list").args([":spacing=mono", "family"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
            let mut v: Vec<String> = out.lines().filter_map(|l| l.split(',').next()).map(|f| f.trim().to_string()).filter(|f| !f.is_empty()).collect();
            v.sort_by_key(|f| f.to_lowercase());
            v.dedup();
            v.insert(0, tr!("Padrão (DejaVu Sans Mono)").into());
            self.mono_fonts = Some(v);
        }
        let fonts = self.mono_fonts.clone().unwrap_or_default();
        let mut cur = fonts.iter().position(|f| *f == self.config.terminal_font).unwrap_or(0);
        ui.form_row(tr!("Fonte"), LW, |ui| {
            if ui.popup(&mut cur, &fonts, 280.0) {
                self.config.terminal_font = if cur == 0 { String::new() } else { fonts[cur].clone() };
                self.save();
            }
        });
        ui.form_note(LW, tr!("Ícones de Nerd Font aparecem mesmo com outra fonte, se houver uma instalada."));
        let mut px = self.config.terminal_font_size.clamp(8.0, 24.0);
        ui.form_row(tr!("Tamanho"), LW, |ui| {
            ui.horizontal(|ui| {
                if ui.slider(&mut px, 8.0, 24.0, 220.0) {
                    self.config.terminal_font_size = px.round();
                    self.save();
                }
                let t = tr!("{} pt", self.config.terminal_font_size.round());
                ui.small(&t);
            });
        });
        ui.form_note(LW, tr!("Fonte e tamanho valem para as próximas janelas do Terminal."));
        ui.space(10.0);
        // Fundo translúcido, com o que está atrás desfocado (pelo Glove, na placa de vídeo).
        let mut op = self.config.terminal_opacity.clamp(0.5, 1.0);
        ui.form_row(tr!("Opacidade"), LW, |ui| {
            ui.horizontal(|ui| {
                if ui.slider(&mut op, 0.5, 1.0, 220.0) {
                    self.config.terminal_opacity = (op * 100.0).round() / 100.0;
                    self.save();
                }
                let t = format!("{}%", (self.config.terminal_opacity.clamp(0.5, 1.0) * 100.0).round());
                ui.small(&t);
            });
        });
        let mut blur = self.config.terminal_blur;
        ui.form_row("", LW, |ui| {
            if ui.checkbox(&mut blur, tr!("Desfocar o que fica atrás")) {
                self.config.terminal_blur = blur;
                self.save();
            }
        });
        ui.form_note(LW, tr!("As janelas do Terminal abertas mudam na hora."));
    }
}

thread_local! {
    static TEST: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    static TEST_DBL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl App for Prefs {
    fn ui(&mut self, ui: &mut Ui) {
        if self.pane == Pane::Teclado || ui.window_id() == KEYBOARD_WIN {
            self.keyboards.start(ui);
        }
        if ui.window_id() == KEYBOARD_WIN {
            self.keyboards.window(ui, &self.config.keyboard);
            return;
        }
        if ui.window_id() == FIRMWARE_WIN {
            self.keyboards.flash_window(ui);
            return;
        }
        if ui.window_id() == outros::CANAL_WIN {
            if self.atualizacao.janela_canal(ui) {
                ui.close = true;
                ui.redraw_all_windows();
            }
            return;
        }
        if ui.window_id() == nearby::PAIR_WIN {
            if self.nearby.pair_window(ui) {
                ui.close = true;
                ui.redraw_all_windows();
            }
            return;
        }
        self.nearby.open_pair_window(ui);
        if std::mem::take(&mut self.atualizacao.abrir_janela_canal) {
            let alto = if self.atualizacao.pedido_canal.as_ref().is_some_and(|p| p.testes) { 170 } else { 250 };
            ui.open_dialog_window(outros::CANAL_WIN, WindowOptions { title: tr!("Canal de Atualização").into(), app_id: "glove.Preferences".into(), size: (480, alto), fixed: true, min_size: None });
        }
        if self.keyboards.take_flash() {
            ui.open_window(FIRMWARE_WIN, WindowOptions { title: tr!("Gravar Firmware").into(), app_id: "glove.Preferences".into(), size: (740, 640), fixed: true, min_size: None });
        }
        if self.keyboards.take_open() {
            ui.open_window(KEYBOARD_WIN, WindowOptions { title: tr!("Teclados Customizados").into(), app_id: "glove.Preferences".into(), size: (1000, 720), fixed: false, min_size: Some((980, 640)) });
        }
        if ui.window_id() == JANELA_TECLADO {
            self.janela_teclado(ui);
            return;
        }
        // "Adicionar Layout…" abre a janela própria (a busca não cabe na tela de Teclado).
        if std::mem::take(&mut self.layout_add) {
            ui.open_window(JANELA_TECLADO, WindowOptions { title: tr!("Adicionar Teclado").into(), app_id: "glove.Preferences".into(), size: (460, 380), fixed: false, min_size: Some((360, 240)) });
        }
        // Dispositivos de som lidos na thread. Arrastando um slider, a leitura
        // (que pode ser de antes do arraste) espera, para o polegar não pular.
        if !ui.mouse_down() {
            if let Some(Ok(a)) = self.audio_rx.as_ref().map(|rx| rx.try_recv()) {
                self.audio = a;
                self.audio_rx = None;
            }
        }
        if let Some(Ok(_)) = self.audio_switch.as_ref().map(|rx| rx.try_recv()) {
            self.audio_switch = None;
            self.audio_rx = Some(som::status_async());
        }
        if self.audio_rx.is_some() || self.audio_switch.is_some() {
            ui.wake_after(Duration::from_millis(80));
        }
        if self.pane != Pane::Perto {
            self.nearby.close();
        }
        // Com a folha da senha aberta, só ela responde.
        let sheet = (self.pane == Pane::Rede && self.rede.sheet_open())
            || (self.pane == Pane::Perto && self.nearby.sheet_open())
            || (matches!(self.pane, Pane::Inicio | Pane::Contas) && self.inicio.sheet_open())
            || (self.pane == Pane::Contas && self.contas.sheet_open())
            || (self.pane == Pane::Mesa && self.desk_file.is_some())
            || (self.pane == Pane::Seguranca && (self.fw_ask.is_some() || self.digitais.sheet_open() || self.contas.password_open()))
            || (self.pane == Pane::Atualizacao && (self.atualizacao.prompt.is_some() || self.atualizacao.pedido_canal.is_some()))
            || (self.pane == Pane::Inicializacao && self.inicializacao.prompt.is_some())
            || (matches!(self.pane, Pane::Aparencia | Pane::Telas) && self.tema_sistema.prompt.is_some())
            || (self.pane == Pane::Internacional && self.internacional.prompt.is_some());
        if sheet {
            ui.set_enabled(false);
        } else {
            self.keyboard(ui);
        }
        self.toolbar(ui);
        let (w, h) = (ui.c.w, ui.c.h);
        ui.set_title(info(self.pane).map_or(tr!("Preferências"), |i| tr(i.name)));
        // Outro painel: a rolagem volta ao topo.
        if self.pane_scrolled != Some(self.pane) {
            self.pane_scrolled = Some(self.pane);
            self.pane_scroll = 0.0;
            self.pane_natural = f32::MAX;
        }
        // O painel com rolagem: a janela cresce até o máximo e, se ainda não couber,
        // aparece a barra (nada fica cortado sem jeito de ver).
        // "Mostrar Todos" ocupa a largura toda, sem margens (as faixas vão de borda a borda).
        let todos = self.pane == Pane::Todos;
        // A área que rola ocupa a janela toda abaixo da barra (a barra de rolagem fica
        // encostada na borda da janela, como nos apps de verdade); as margens dos painéis
        // vão por dentro do conteúdo.
        let view = Rect::new(0.0, TOOLBAR_H, w, h - TOOLBAR_H);
        let mut scroll = self.pane_scroll;
        let content = self.pane_h;
        // Janela maior que o painel: o que sobra vai para o componente principal dele.
        // (Os 4 pontos são a margem de baixo: no tamanho mínimo nada muda de lugar.)
        // (As margens estão nas duas medidas: a área e o tamanho natural do painel.)
        let spare = if todos { 0.0 } else { (view.h - 4.0 - self.pane_natural).floor().max(0.0) };
        GROW.with(|g| g.set((spare, false, None)));
        let redraw_before = std::mem::take(&mut ui.redraw);
        let used = ui.scroll_view(view, &mut scroll, content, |ui| {
            if todos {
                return self.show_all(ui);
            }
            ui.space(PANE_PAD.1);
            let (x, y) = ui.cursor();
            let iw = ui.available_width();
            let (_, ph) = ui.area_size(Rect::new(x + PANE_PAD.0, y, (iw - 2.0 * PANE_PAD.0).max(100.0), 0.0), |ui| match self.pane {
            Pane::Todos => self.show_all(ui),
            Pane::Aparencia => self.aparencia(ui),
            Pane::Telas => self.telas(ui),
            Pane::Mesa => self.mesa(ui),
            Pane::Som => self.som(ui),
            Pane::Energia => self.energia(ui),
            Pane::Rede => {
                let mut menu = self.config.wifi_menu;
                if self.rede.ui(ui, &mut menu) {
                    self.config.wifi_menu = menu;
                    self.save();
                }
            }
            Pane::Inicio => self.inicio.ui(ui),
            Pane::Contas => {
                self.contas.ui(ui, &mut self.inicio);
                if std::mem::take(&mut self.contas.to_security) {
                    self.go(Pane::Seguranca);
                    ui.redraw = true;
                }
                ui.space(8.0);
                let mut on = self.config.user_menu;
                if ui.checkbox(&mut on, tr!("Ativar a troca rápida de usuário (nome na barra de menu)")) {
                    self.config.user_menu = on;
                    self.save();
                }
            }
            Pane::Compart => self.compart.ui(ui),
            Pane::Padrao => {
                self.padrao.ui(ui);
                self.padrao_glove(ui);
            }
            Pane::Bluetooth => self.bluetooth.ui(ui),
            Pane::Perto => self.nearby.ui(ui),
            Pane::Midia => self.midia(ui),
            Pane::Atualizacao => self.atualizacao.ui(ui),
            Pane::Jogos => jogos::ui(ui),
            Pane::Inicializacao => self.inicializacao.ui(ui),
            Pane::Fala => self.fala.ui(ui),
            Pane::Impressao => self.impressao.ui(ui),
            Pane::Internacional => {
                let mut tab = self.internacional.tab;
                let shown = tab;
                ui.space(4.0);
                crate::grown_tab_box(ui, &mut tab, &[tr!("Idioma"), tr!("Formatos"), tr!("Menu de Entrada")], 380.0, |ui| match shown {
                    0 => self.internacional.idioma(ui),
                    1 => self.internacional.formatos(ui),
                    _ => self.menu_entrada(ui),
                });
                self.internacional.tab = tab;
            }
            Pane::Acesso => self.acesso(ui),
            Pane::DataHora => {
                let mut c = self.config.clock.clone();
                if self.datahora.ui(ui, &mut c) {
                    self.config.clock = c;
                    self.save();
                }
            }
            Pane::Monitor => self.monitor(ui),
            Pane::Trackpad => self.trackpad(ui),
            Pane::Dock => self.dock(ui),
            Pane::Teclado => self.teclado(ui),
            Pane::Mouse => self.mouse(ui),
            Pane::Terminal => self.terminal(ui),
            Pane::Seguranca => self.seguranca(ui),
            Pane::Busca => self.busca(ui),
            Pane::Expose => self.expose(ui),
            });
            ui.alloc(iw, ph + PANE_PAD.2);
        });
        if sheet {
            ui.set_enabled(true);
            if let Some((args, mut p)) = self.fw_ask.take() {
                match p.sheet(ui) {
                    admin::Answer::Waiting => self.fw_ask = Some((args, p)),
                    admin::Answer::Cancel => {}
                    admin::Answer::Password(pw) => self.fw_job = Some(admin::run(args, Some(pw))),
                }
            } else if self.pane == Pane::Perto {
                self.nearby.sheet(ui);
            } else if self.pane == Pane::Seguranca && self.digitais.sheet_open() {
                self.digitais.sheet(ui);
            } else if matches!(self.pane, Pane::Aparencia | Pane::Telas) {
                self.tema_sistema.prompt_sheet(ui);
            } else if self.pane == Pane::Internacional {
                self.internacional.prompt_sheet(ui);
            } else if self.pane == Pane::Inicializacao {
                self.inicializacao.prompt_sheet(ui);
            } else if self.pane == Pane::Atualizacao {
                self.atualizacao.prompt_sheet(ui);
            } else if self.pane == Pane::Rede {
                self.rede.prompt_sheet(ui);
            } else if self.desk_file.is_some() {
                self.desk_file_sheet(ui);
            } else if self.contas.sheet_open() {
                self.contas.sheets(ui);
            } else {
                self.inicio.picker_sheet(ui);
            }
        } else if self.pane == Pane::Rede && self.rede.prompt.is_some() {
            // The network's password in the system's window: its answer, and the line that
            // says so (the pane stays usable).
            self.rede.prompt_sheet(ui);
        }
        // Something in the pane did not fit and asks to be measured again.
        let remeasure = ui.redraw;
        ui.redraw |= redraw_before;
        self.pane_scroll = scroll;
        if (used - self.pane_h).abs() > 0.5 {
            self.pane_h = used;
            ui.redraw = true;
        }
        let natural = used - GROW.with(|g| g.get()).1.then(|| GROW.with(|g| g.get()).2.unwrap_or(spare)).unwrap_or(0.0);
        if (natural - self.pane_natural).abs() > 0.5 {
            self.pane_natural = natural;
            ui.redraw = true;
        }
        // A janela fica da altura do painel (cresce e encolhe suave, como na era).
        let win_h = if todos { (TOOLBAR_H + natural).clamp(240.0, MAX_TODOS_H) } else { (TOOLBAR_H + natural + 4.0).clamp(240.0, MAX_H) };
        // Esse é o tamanho mínimo: dá para aumentar a janela pelo canto, e o que foi
        // aumentado vale para os outros painéis.
        // A frame that will be drawn again at once (something did not fit and was measured
        // again) says nothing of the size: the window goes only where the pane settles
        // (asked so, it went short and then grew back, a jolt when the Keyboard opened).
        // (Never more than a few frames: a pane that always asks would leave it stuck.)
        if !remeasure || self.remeasured >= 3 {
            self.remeasured = 0;
            ui.set_window_min_size(W as f32, win_h, true);
        } else {
            self.remeasured += 1;
        }
        self.flush_save(ui);
    }

    fn menus(&self) -> Vec<Menu> {
        let mut items = vec![MenuItem::new("todos", tr!("Mostrar Todos"), "Ctrl+L"), MenuItem::Separator];
        let mut sorted: Vec<&PaneInfo> = PANES.iter().collect();
        sorted.sort_by_key(|i| norm(i.name));
        items.extend(sorted.into_iter().map(|i| MenuItem::new(&format!("pane:{}", i.id), i.name, "").checked(self.pane == i.pane)));
        vec![Menu::new(tr!("Visualizar"), items)]
    }

    fn window_closed(&mut self, id: u32) {
        if id == outros::CANAL_WIN {
            self.atualizacao.pedido_canal = None;
        }
        if id == nearby::PAIR_WIN {
            self.nearby.pair_closed();
        }
        if id == KEYBOARD_WIN {
            self.keyboards.closed();
        } else if id == FIRMWARE_WIN {
            self.keyboards.flash_closed();
        }
    }

    fn fd_ready_on(&mut self, fd: std::os::fd::RawFd) -> bool {
        if self.nearby.owns(fd) {
            return self.nearby.ready();
        }
        self.keyboards.ready(fd)
    }

    fn config_changed(&mut self) {
        // Com uma gravação adiada, a memória está mais nova que o arquivo.
        if self.save_pending.get() {
            return;
        }
        self.config = Config::load();
        self.outputs = OutputsInfo::load();
    }

    fn tick(&self) -> Option<Duration> {
        // Contagem da confirmação de resolução; e os monitores conectados (cabo).
        if self.confirm.is_some() {
            Some(Duration::from_millis(500))
        } else if (self.pane == Pane::Rede && self.rede.lendo()) || (self.pane == Pane::Bluetooth && self.bluetooth.lendo()) {
            // A reading of the pane under way (in a thread): taken soon after it arrives.
            Some(LEITURA)
        } else if matches!(self.pane, Pane::Monitor | Pane::Som | Pane::Rede | Pane::Bluetooth) {
            Some(BATIDA)
        } else {
            None
        }
    }

    /// The Network and Bluetooth panes only take here the reading done in a thread (the
    /// `nmcli` and `bluetoothctl` ran here, holding the window, every 2 s), and ask for the
    /// next one at the 2 s beat. The short beats (a reading under way) only take it.
    fn on_tick(&mut self) {
        if self.confirm.as_ref().is_some_and(|c| Instant::now() >= c.2) {
            self.revert();
        }
        if self.pane == Pane::Rede {
            self.mudou |= self.rede.receber();
        }
        if self.pane == Pane::Bluetooth {
            self.mudou |= self.bluetooth.receber();
        }
        let beat = self.confirm.is_some() || self.beat.is_none_or(|t| t.elapsed() >= BATIDA - LEITURA);
        if !beat {
            return;
        }
        self.beat = Some(Instant::now());
        self.outputs = OutputsInfo::load();
        if self.pane == Pane::Som && self.audio_rx.is_none() && self.audio_switch.is_none() {
            self.audio_rx = Some(som::status_async());
        }
        if self.pane == Pane::Rede {
            self.rede.pedir(false);
        }
        if self.pane == Pane::Bluetooth {
            self.bluetooth.pedir(false);
        }
    }

    fn tick_redraw(&mut self) -> bool {
        let mudou = std::mem::take(&mut self.mudou);
        redesenhar_na_batida(self.pane, self.confirm.is_some(), mudou)
    }

    fn close_requested(&mut self) -> bool {
        // Fechar sem confirmar = voltar à resolução anterior.
        self.revert();
        true
    }
}

impl Prefs {
    /// Atalhos e ações do menu Visualizar.
    fn keyboard(&mut self, ui: &mut Ui) {
        let mut acts: Vec<String> = ui.menu_actions().to_vec();
        if ui.keys().iter().any(|k| k.combo == "Ctrl+L") {
            acts.push("todos".into());
        }
        if ui.keys().iter().any(|k| k.combo == "Ctrl+bracketleft") && !self.back.is_empty() {
            let p = self.back.pop().unwrap();
            self.forward.push(self.pane);
            self.pane = p;
        }
        for a in acts {
            if a == "todos" {
                self.go(Pane::Todos);
            } else if let Some(i) = a.strip_prefix("pane:").and_then(|id| PANES.iter().find(|i| i.id == id)) {
                self.go(i.pane);
            }
            ui.redraw = true;
        }
    }
}

/// Whether a beat redraws the window. The Network and Bluetooth panes only when a reading
/// changed them (they were redrawn whole every 2 s, and now also take a reading in short
/// beats); the others as before (the countdown of the confirmation, monitors, sound).
fn redesenhar_na_batida(pane: Pane, confirm: bool, mudou: bool) -> bool {
    if matches!(pane, Pane::Rede | Pane::Bluetooth) && !confirm {
        mudou
    } else {
        true
    }
}

/// Posição da interface Wi-Fi na lista do painel Rede (0 se não houver).
fn rede_wifi_index() -> usize {
    glove_config::rede::devices().and_then(|l| l.iter().position(|i| i.kind == "wifi")).unwrap_or(0)
}

/// Quebra o nome em até duas linhas que caibam em `max`.
fn wrap2(ui: &Ui, t: &str, max: f32) -> Vec<String> {
    if ui.text_width(t, 11.0, false) <= max {
        return vec![t.to_string()];
    }
    let words: Vec<&str> = t.split(' ').collect();
    for cut in (1..words.len()).rev() {
        let a = words[..cut].join(" ");
        if ui.text_width(&a, 11.0, false) <= max {
            return vec![a, words[cut..].join(" ")];
        }
    }
    // Nem a primeira palavra cabe: quebra nela mesmo assim (quem desenha encolhe).
    if words.len() > 1 {
        return vec![words[0].to_string(), words[1..].join(" ")];
    }
    vec![t.to_string()]
}

/// Starts a helper (another app, a tool) and waits for it in a thread: a helper nobody
/// waits for stays as a zombie process until this app closes.
fn spawn_reaped(cmd: &mut std::process::Command) {
    if let Ok(mut child) = cmd.spawn() {
        std::thread::spawn(move || child.wait());
    }
}

pub fn main() {
    // O verificador de atualizações do Glove (a sessão o inicia; sem janela).
    if std::env::args().any(|a| a == "--check-updates") {
        atualizar::verificar_em_segundo_plano();
        return;
    }
    // Como administrador (pelo sudo): a aparência na tela de login e na abertura do sistema.
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--install-language") {
        if let Err(e) = internacional::instalar_como_admin(args.get(i + 1).map(String::as_str).unwrap_or("")) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--login-lock-notice") {
        if let Err(e) = tema_sistema::lock_notice_as_admin(args.get(i + 1).map(String::as_str) != Some("off")) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--system-theme") {
        let login = args.get(i + 1).cloned().unwrap_or_default();
        let abertura = args.get(i + 2).cloned().unwrap_or_else(|| login.clone());
        if let Err(e) = tema_sistema::aplicar_como_admin(&login, &abertura) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    // A monitor never seen was connected: where it goes (opened by the compositor).
    if let Some(i) = args.iter().position(|a| a == "--new-monitor") {
        novo_monitor::main(args.get(i + 1).map(String::as_str).unwrap_or(""));
        return;
    }
    // The windows of Preferências ▸ Segurança ▸ Impressão Digital.
    if args.iter().any(|a| a == "--fingerprint-enroll") {
        return digital::enroll_window();
    }
    // Somebody asks to pair (opened by glove-nearby).
    // Files from or to another computer (opened by glove-nearby).
    if let Some(i) = args.iter().position(|a| a == "--nearby-transfer") {
        return nearby::transfer_window(args.get(i + 1).and_then(|t| t.parse().ok()).unwrap_or(0));
    }
    if args.iter().any(|a| a == "--nearby-pair") {
        return nearby::request_window();
    }
    if args.iter().any(|a| a == "--fingerprint-test") {
        return digital::test_window();
    }
    let opts = WindowOptions { title: tr!("Preferências").into(), app_id: "glove.Preferences".into(), size: (W, H), fixed: false, min_size: Some((W, 240)) };
    if let Err(e) = run(opts, Prefs::new()) {
        eprintln!("glove-prefs: {e}");
    }
}

/// FreeBSD: liga o ipfw com as regras "workstation" (bloqueia o que chega de fora e
/// deixa passar o que este computador abre), abrindo o SSH e o Samba se estiverem
/// ligados no Compartilhamento; ou desliga.
fn bsd_firewall(on: bool) -> Vec<String> {
    let script = if on {
        "s=''; service sshd enabled && s=\"$s 22/tcp\"; service samba_server enabled 2>/dev/null && s=\"$s 139/tcp 445/tcp\"; \
         sysrc firewall_enable=YES firewall_type=workstation firewall_quiet=YES firewall_logdeny=NO firewall_myservices=\"$s\" firewall_allowservices=any >/dev/null && service ipfw restart >/dev/null"
    } else {
        "service ipfw onestop >/dev/null 2>&1; sysrc firewall_enable=NO >/dev/null"
    };
    superuser::sh(script.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn rede_e_bluetooth_so_redesenham_na_batida_quando_a_leitura_muda() {
        use super::{redesenhar_na_batida as r, Pane};
        for p in [Pane::Rede, Pane::Bluetooth] {
            assert!(!r(p, false, false), "{p:?} sem nada novo");
            assert!(r(p, false, true), "{p:?} com leitura nova");
        }
        // The others as before; and the confirmation countdown always.
        assert!(r(Pane::Monitor, false, false) && r(Pane::Som, false, false));
        assert!(r(Pane::Rede, true, false));
    }

    /// Todo atalho do Glove aparece em algum grupo do painel Atalhos.
    #[test]
    fn minutos() {
        use glove_config::tr;
        assert_eq!(super::minutes_label(0), tr!("Nunca"));
        assert_eq!(super::minutes_label(45), tr!("{} min", 45));
        assert_eq!(super::minutes_label(120), tr!("{} horas", 2));
        assert_eq!(super::minutes_label(90), tr!("{} h {} min", 1, 30));
    }

    #[test]
    fn busca_de_paineis() {
        use super::{matches, Pane};
        assert_eq!(matches("resolu"), vec![Pane::Monitor]);
        assert_eq!(matches("atalhos"), vec![Pane::Teclado]);
        assert_eq!(matches("papel parede"), vec![Pane::Mesa]);
        assert_eq!(matches("aparencia"), vec![Pane::Aparencia]);
        assert!(matches("rolagem").contains(&Pane::Mouse));
        assert!(matches("").is_empty());
    }

    #[test]
    fn grupos_cobrem_todos_os_atalhos() {
        for (action, _) in glove_config::ACTIONS {
            assert!(super::SHORTCUT_GROUPS.iter().any(|(_, a)| a.contains(action)), "{action} sem grupo");
        }
    }
}
