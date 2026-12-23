//! Editor de texto do Glove.

mod abnt;
mod bar;
mod docx;
mod fontbook;
mod layout;
mod lists;
mod md;
pub mod note_area;
mod notes;
mod odt;
mod office;
mod pages;
mod para;
mod preserve;
mod rich;
mod rtf;
mod styles;
mod table;
mod view;

use glove_config::{tr, tr_dyn};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use glove_ui::paint::draw::*;
use glove_ui::{run, AlertKind, App, Choice, ColorPanel, FileBrowser, FontPanel, Menu, MenuItem, Rect, Ui, WindowOptions};

use fontbook::FontBook;
use rich::{Align, CharStyle, Doc, ParaStyle};
use view::DocView;

/// Altura da régua e da barra de Localizar.
const RULER_H: f32 = 22.0;
const FIND_H: f32 = 34.0;

/// Barra de Localizar/Substituir.
struct Find {
    query: String,
    replace: String,
    case: bool,
    /// Põe o cursor no campo Localizar no próximo quadro.
    focus: bool,
    message: String,
}

/// Entry points for the office-conformance tool (`examples/office_conformance`), which measures
/// ODT and DOCX compatibility; not an API for anything else.
#[doc(hidden)]
pub mod conformance {
    /// Open an RTF document in the Editor's model and write it back, as "Save" would.
    pub fn rtf_roundtrip(src: &[u8]) -> Result<Vec<u8>, String> {
        let d = crate::rtf::read_doc(src)?;
        Ok(crate::rtf::write(&d).into_bytes())
    }

    /// The fonts the PDF export needs; made once and reused for many documents.
    pub struct Fonts(crate::fontbook::FontBook);

    impl Fonts {
        pub fn new() -> Self {
            Fonts(crate::fontbook::FontBook::new())
        }
    }

    impl Default for Fonts {
        fn default() -> Self {
            Self::new()
        }
    }

    /// Open an ODT in the Editor's model and save it back as ODT, as "Save" would; with the
    /// time each took (milliseconds).
    pub fn odt_open_save(src: &[u8]) -> Result<(Vec<u8>, f64, f64), String> {
        let t = std::time::Instant::now();
        let d = crate::odt::read(src).map_err(|e| format!("{e:?}"))?;
        let open = t.elapsed().as_secs_f64() * 1000.0;
        let t = std::time::Instant::now();
        let out = crate::odt::write(&d)?;
        Ok((out, open, t.elapsed().as_secs_f64() * 1000.0))
    }

    /// Open a document in one format and save it in the other (`odt` → DOCX, `docx` → ODT),
    /// as Save As does (task 7.2).
    pub fn cross_save(src: &[u8], from: &str) -> Result<Vec<u8>, String> {
        if from == "docx" {
            let d = crate::docx::read(src).map_err(|e| format!("{e:?}"))?;
            crate::odt::write(&d).map_err(|e| e.to_string())
        } else {
            let d = crate::odt::read(src).map_err(|e| format!("{e:?}"))?;
            crate::docx::write(&d, "docx")
        }
    }

    /// The Editor's own PDF (its page layout) of an ODT document.
    pub fn odt_to_pdf(src: &[u8], fonts: &Fonts, title: &str) -> Result<Vec<u8>, String> {
        let d = crate::odt::read(src).map_err(|e| format!("{e:?}"))?;
        Ok(crate::view::export_pdf(&d, &fonts.0, title))
    }

    /// Open a Word document in the Editor's model and save it back as Word; with the time each
    /// took (milliseconds). The writer comes with group 6: until then, only the opening.
    pub fn docx_open_save(src: &[u8]) -> Result<(Vec<u8>, f64, f64), String> {
        let t = std::time::Instant::now();
        let d = crate::docx::read(src).map_err(|e| format!("{e:?}"))?;
        let open = t.elapsed().as_secs_f64() * 1000.0;
        let t = std::time::Instant::now();
        let out = crate::docx::write(&d, "docx")?;
        Ok((out, open, t.elapsed().as_secs_f64() * 1000.0))
    }

    /// The Editor's own PDF (its page layout) of a Word document.
    pub fn docx_to_pdf(src: &[u8], fonts: &Fonts, title: &str) -> Result<Vec<u8>, String> {
        let d = crate::docx::read(src).map_err(|e| format!("{e:?}"))?;
        Ok(crate::view::export_pdf(&d, &fonts.0, title))
    }

    /// The Editor's own PDF (its page layout) of an RTF document.
    pub fn rtf_to_pdf(src: &[u8], fonts: &Fonts, title: &str) -> Result<Vec<u8>, String> {
        let d = crate::rtf::read_doc(src)?;
        Ok(crate::view::export_pdf(&d, &fonts.0, title))
    }
}

/// Começos (bytes) de todas as ocorrências de `q` em `text`, sem ou com
/// diferença de maiúsculas.
pub fn find_all(text: &str, q: &str, case: bool) -> Vec<(usize, usize)> {
    if q.is_empty() {
        return Vec::new();
    }
    let qc: Vec<char> = q.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let mut end = i;
        let mut ok = true;
        let mut it = text[i..].char_indices();
        for want in &qc {
            match it.next() {
                Some((j, ch)) if (if case { ch == *want } else { ch.to_lowercase().eq(want.to_lowercase()) }) => end = i + j + ch.len_utf8(),
                _ => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            out.push((i, end));
            i = end;
        } else {
            i += text[i..].chars().next().map_or(1, char::len_utf8);
        }
    }
    out
}

/// Folha (diálogo que desce da barra de título).
enum Sheet {
    None,
    Open(FileBrowser),
    /// Inserir > Imagem.
    Image(FileBrowser),
    SaveAs { fb: FileBrowser, then_close: bool },
    /// Erro ao abrir ou salvar (alerta com OK).
    Error(String),
    /// A note with OK (the list of preserved items).
    Info(String, String),
    /// Save in another format: what will not go to it, with Cancel and Save (task 7.1).
    Lose { path: PathBuf, then_close: bool, format: String, lines: String },
    /// Imprimir (Ctrl+P).
    Print(glove_ui::print::PrintSheet),
    AskSave,
    /// Formatar > Texto > Espaçamento.
    Spacing(para::SpacingSheet),
    /// Arquivo > Configurar Página.
    Page(pages::PageSheet),
    /// Inserir > Nota de Rodapé (ou editar uma).
    Note(notes::NoteSheet),
    /// Inserir > Cabeçalho ou Rodapé (ou duplo clique no alto ou embaixo da folha).
    HeaderFooter(notes::HfSheet),
    /// Inserir > Número de Página (ou duplo clique no número).
    PageNum(notes::PageNumSheet),
    /// Inserir > Sumário (ou duplo clique nele).
    Toc(notes::TocSheet),
    /// Inserir > Tabela.
    Table(notes::TableSheet),
    /// Arquivo > Exportar como PDF / Word / OpenDocument.
    Export { fb: FileBrowser, kind: &'static str },
}

/// O que o painel de Cores muda: a cor do texto ou o marca-texto.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum ColorTarget {
    Text,
    Highlight,
}

struct Editor {
    doc: Doc,
    view: DocView,
    fb: Rc<FontBook>,
    path: Option<PathBuf>,
    sheet: Sheet,
    last_title: String,
    ruler: bool,
    find: Option<Find>,
    fonts: FontPanel,
    colors: ColorPanel,
    color_target: ColorTarget,
    /// Seleção da última vez que os painéis foram acertados com ela.
    panel_sync: Option<(rich::Pos, rich::Pos, u64)>,
    /// Onde a barra de formatação termina.
    bar_end: f32,
    /// Palavras do documento (versão em que foram contadas, quantas).
    words: (u64, usize),
    /// Words and kept elements by paragraph (id → version, words, elements): when the
    /// document changes only the paragraphs that changed are counted again (counting every
    /// word of a long document at each key was most of the frame).
    counts: std::collections::HashMap<u64, (u64, usize, Vec<(crate::preserve::ForeignKind, usize)>), glove_ui::paint::gpu::FxBuild>,
    /// The preserved items (kinds and counts) at a document version, for the notice in the
    /// status bar.
    kept: (u64, Vec<(preserve::ForeignKind, usize)>),
    /// Marcador da régua sendo arrastado.
    ruler_drag: Option<para::RulerDrag>,
    /// Texto simples (.txt): sem barra de formatação nem régua; grava sem estilos.
    plain: bool,
    /// Sumário a inserir (false) ou atualizar (true) quando a paginação estiver pronta.
    pending_toc: Option<bool>,
    /// Onde o documento começa (abaixo da faixa de abas).
    tab_top: f32,
    /// Arquivo aberto pelo Abrir…: vai para uma aba nova.
    open_in_tab: Option<PathBuf>,
    /// The Markdown mode (the source here, the preview at its side).
    md: Option<MdMode>,
    /// Opened without a file: the grid to choose the kind of the new document.
    start: bool,
    /// The extension a new rich document is first saved with ("rtf", or "odt" when made as
    /// OpenDocument from the start grid).
    new_ext: &'static str,
}

/// The Markdown mode: what the window shows, and the preview (a rich document made from
/// the source, again when it changes).
struct MdMode {
    layout: md::Layout,
    preview: DocView,
    pdoc: Doc,
    /// The version of the source the preview was made from.
    built: u64,
    /// Writing in the preview (it has the keyboard), as in Notion; otherwise in the source.
    visual: bool,
    /// The version of the preview when it was made or last written back to the source.
    pver: u64,
    /// The document of the PDF and the printer (made from the source).
    export: Doc,
}

impl MdMode {
    fn new() -> Self {
        let mut preview = DocView::new();
        preview.page_mode = false;
        preview.layer = 0xd0d;
        Self { layout: md::Layout::Split, preview, pdoc: Doc::new(), built: u64::MAX, visual: false, pver: 0, export: Doc::new() }
    }
}

/// A text broken into lines that fit `max_w` (by words).
fn wrap(ui: &Ui, text: &str, px: f32, max_w: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let tryit = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if ui.fonts.measure(&tryit, px, false) <= max_w || cur.is_empty() {
            cur = tryit;
        } else {
            lines.push(std::mem::replace(&mut cur, word.to_string()));
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

fn documents_dir() -> PathBuf {
    let h = home();
    ["Documentos", "Documents"].iter().map(|d| h.join(d)).find(|p| p.is_dir()).unwrap_or(h)
}

/// Grava de forma segura: arquivo temporário ao lado + renomear.
fn save_file(path: &Path, text: &str) -> std::io::Result<()> {
    save_bytes(path, text.as_bytes())
}

impl Editor {
    /// A janela do cabeçalho (ou do rodapé), com as famílias de letra do documento.
    fn open_hf(&mut self, footer: bool) {
        let mut fams: Vec<String> = Vec::new();
        for p in self.doc.paras.iter().take(400) {
            for r in &p.runs {
                if !fams.contains(&r.style.family) && fams.len() < 8 {
                    fams.push(r.style.family.clone());
                }
            }
        }
        let mut hf = if footer { self.doc.footer.clone() } else { self.doc.header.clone() };
        // A header read from a file (a story): the screen shows its text, split at the tabs
        // into left, center and right, and saving puts the simple one in its place.
        let story = if footer { &self.doc.section.footer.default } else { &self.doc.section.header.default };
        let existed = !hf.is_empty() || story.is_some();
        if hf.is_empty() {
            if let Some(st) = story {
                let text = st.plain_text().replace('\n', " ");
                let mut parts = text.split('\t').map(|t| t.trim().to_string());
                let (a, b, c) = (parts.next().unwrap_or_default(), parts.next(), parts.next());
                match (b, c) {
                    (Some(b), Some(c)) => (hf.left, hf.center, hf.right) = (a, b, c),
                    (Some(b), None) => (hf.left, hf.right) = (a, b),
                    _ => hf.left = a,
                }
            }
        }
        self.view.page_mode = true;
        self.sheet = Sheet::HeaderFooter(notes::HfSheet::new(footer, &hf, self.doc.title_page, existed, &fams));
    }

    fn new(path: Option<PathBuf>, fb: Rc<FontBook>) -> Self {
        let mut ed = Self { doc: Doc::new(), view: DocView::new(), fb, path: None, sheet: Sheet::None, last_title: String::new(), ruler: true, find: None, fonts: FontPanel::new(rich::DEFAULT_FAMILY, rich::DEFAULT_SIZE), colors: ColorPanel::new((0, 0, 0)), color_target: ColorTarget::Text, panel_sync: None, bar_end: 0.0, words: (u64::MAX, 0), counts: Default::default(), kept: (u64::MAX, Vec::new()), ruler_drag: None, plain: false, pending_toc: None, tab_top: 0.0, open_in_tab: None, md: None, start: path.is_none(), new_ext: "rtf" };
        if let Some(p) = path {
            match load(&p) {
                Ok((doc, plain)) => {
                    let template = is_template(&p, &doc);
                    ed.doc = doc;
                    ed.plain = plain;
                    if md::is_md_path(&p) {
                        ed.become_md();
                    }
                    if template {
                        // Saved as a document of the template's format, under a new name.
                        ed.new_ext = if is_odt_path(&p) { "odt" } else { "docx" };
                    }
                    ed.path = (!template).then_some(p);
                }

                // Arquivo novo: começa vazio e salva nesse caminho.
                Err(_) if !p.exists() => {
                    ed.plain = is_plain_path(&p);
                    if md::is_md_path(&p) {
                        ed.become_md();
                    }
                    ed.path = Some(p);
                }
                Err(e) => ed.sheet = Sheet::Error(tr!("Não consegui abrir “{}”: {}", p.display(), e)),
            }
        }
        // Documento rico em folhas; texto simples ajustado à janela.
        ed.view.page_mode = !ed.plain;
        ed
    }

    /// The document is Markdown: the source in the monospace letter, the preview at its side.
    fn become_md(&mut self) {
        let text = self.doc.plain_text();
        let modified = self.doc.modified;
        self.doc = md::source_doc(&text);
        self.doc.modified = modified;
        self.plain = true;
        self.view = DocView::new();
        self.view.page_mode = false;
        self.md = Some(MdMode::new());
    }

    /// The preview, made again if the source changed.
    fn md_preview(&mut self) {
        let base = self.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf));
        if let Some(m) = self.md.as_mut()
            && m.built != self.doc.version
        {
            m.pdoc = md::to_doc(&self.doc.plain_text(), base.as_deref());
            m.built = self.doc.version;
            m.pver = m.pdoc.version;
        }
    }

    /// The rich document that goes to the PDF and the printer: the preview in the Markdown mode.
    fn doc_for_pdf(&mut self) -> &Doc {
        if self.md.is_some() {
            // Made from the source (the preview may have a line raw, being written).
            let base = self.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf));
            let d = md::to_doc(&self.doc.plain_text(), base.as_deref());
            if let Some(m) = self.md.as_mut() {
                m.export = d;
                return &m.export;
            }
        }
        &self.doc
    }

    /// Insert (menu or right click) in the Markdown mode: the syntax around the selection,
    /// or with a placeholder, selected so that typing replaces it.
    fn md_insert(&mut self, id: &str) {
        if self.md.as_ref().is_some_and(|m| m.visual) && self.md_insert_visual(id) {
            return;
        }
        md::insert_snippet(&mut self.doc, id);
    }

    /// The rows and columns of a table in the preview (the menu of the right click).
    fn md_table_action(&mut self, id: &str) -> bool {
        let Some(m) = self.md.as_mut() else { return false };
        let d = &mut m.pdoc;
        if d.paras.get(d.cursor.p).is_none_or(|p| p.style.cell.is_none()) {
            return false;
        }
        match id {
            "md-row-above" => table::add_row(d, false),
            "md-row-below" => table::add_row(d, true),
            "md-col-left" => table::add_col(d, false),
            "md-col-right" => table::add_col(d, true),
            "md-row-del" => table::del_row(d),
            "md-col-del" => table::del_col(d),
            _ => return false,
        }
        true
    }

    /// The + buttons of the table under the mouse in the preview: at the left and the right of
    /// the column under it (above the head of the table), and under the last row.
    fn table_buttons(ui: &mut Ui, view: &mut DocView, doc: &mut Doc, r: Rect) {
        let pt = ui.pointer();
        if !r.contains(pt) {
            return;
        }
        enum Act {
            Col(usize, usize, bool),
            Row(usize),
        }
        let mut act = None;
        for t in view.tables_on_screen() {
            let (x0, x1) = (t.xs[0], t.xs[t.xs.len() - 1]);
            let (top, bottom) = (t.rows[0].0, t.rows[t.rows.len() - 1].1);
            if pt.0 < x0 - 16.0 || pt.0 > x1 + 16.0 || pt.1 < top - 28.0 || pt.1 > bottom + 26.0 {
                continue;
            }
            let cols = t.xs.len() - 1;
            let col = (0..cols).find(|&c| pt.0 >= t.xs[c] && pt.0 < t.xs[c + 1]).unwrap_or(if pt.0 < x0 { 0 } else { cols - 1 });
            let button = |ui: &mut Ui, cx: f32, cy: f32| -> bool {
                let b = Rect::new(cx - 8.0, cy - 8.0, 16.0, 16.0);
                let hot = b.contains(pt);
                let fill = if hot { ui.theme.accent } else if ui.theme.dark { rgba(90, 90, 98, 255) } else { rgba(170, 170, 178, 255) };
                ui.c.fill(rrect(b.x, b.y, b.w, b.h, 8.0), &solid(fill));
                ui.c.fill_rect(cx - 4.0, cy - 0.75, 8.0, 1.5, &solid(rgba(255, 255, 255, 255)));
                ui.c.fill_rect(cx - 0.75, cy - 4.0, 1.5, 8.0, &solid(rgba(255, 255, 255, 255)));
                if hot {
                    ui.tooltip(b, tr!("Adicionar"));
                }
                hot && ui.mouse_pressed()
            };
            // A column at the left or at the right of the one under the mouse.
            for (right, x) in [(false, t.xs[col]), (true, t.xs[col + 1])] {
                if button(ui, x, top - 12.0) {
                    act = Some(Act::Col(t.first, col, right));
                }
            }
            // A row at the end.
            if button(ui, (x0 + x1) / 2.0, bottom + 12.0) {
                act = Some(Act::Row(t.end));
            }
        }
        match act {
            Some(Act::Col(first, col, right)) => {
                let end = table::block(doc, first).map_or(first + 1, |b| b.2);
                if let Some(q) = (first..end).find(|&q| doc.paras[q].style.cell.is_some_and(|c| c.col as usize <= col && col < (c.col + c.span.max(1)) as usize)) {
                    doc.set_cursor(rich::Pos::new(q, 0), false);
                    table::add_col(doc, right);
                }
            }
            Some(Act::Row(end)) => {
                doc.set_cursor(rich::Pos::new(end - 1, 0), false);
                table::add_row(doc, true);
                // The cursor in the first cell of the new row.
                if let Some((_, a, b)) = table::block(doc, doc.cursor.p) {
                    let row = doc.paras[b - 1].style.cell.map_or(0, |c| c.row);
                    if let Some(q) = (a..b).find(|&q| doc.paras[q].style.cell.is_some_and(|c| c.row == row)) {
                        doc.set_cursor(rich::Pos::new(q, 0), false);
                    }
                }
            }
            None => {}
        }
        if act.is_some() {
            view.reveal = true;
        }
    }

    /// Insert while writing in the preview: the style straight in it (a title, a list, bold…),
    /// as the shortcuts do. False for what it does not make there (written in the source).
    fn md_insert_visual(&mut self, id: &str) -> bool {
        // Blocks of several lines go in the source (the preview is made again from it).
        let Some(m) = self.md.as_mut() else { return false };
        // Blocks of several lines: after the line of the cursor, in the preview.
        if matches!(id, "md-table" | "md-codeblock" | "md-rule" | "md-callout" | "md-mathblock") {
            md::insert_block(&mut m.pdoc, id);
            return true;
        }
        // The line of the cursor is raw: the Markdown goes in it, as in the source.
        md::insert_snippet(&mut m.pdoc, id);
        true
    }

    /// What Insert offers in the Markdown mode (the menu and the right click).
    /// The editing items every right click begins with (the same ids as the Edit menu: its
    /// shortcuts do the work, on the side that has the keyboard).
    fn edit_items(sel: bool) -> Vec<MenuItem> {
        vec![
            MenuItem::new("cut", tr!("Recortar"), "Ctrl+X").enabled(sel),
            MenuItem::new("copy", tr!("Copiar"), "Ctrl+C").enabled(sel),
            MenuItem::new("paste", tr!("Colar"), "Ctrl+V"),
            MenuItem::Separator,
            MenuItem::new("select-all", tr!("Selecionar tudo"), "Ctrl+A"),
        ]
    }

    /// Right click on the text of `doc`: the cursor goes there, unless it was on the selection.
    fn click_keeps_selection(doc: &mut rich::Doc, pos: rich::Pos) {
        let (a, b) = doc.selection();
        let on_sel = doc.has_selection() && doc.offset_of(a) <= doc.offset_of(pos) && doc.offset_of(pos) <= doc.offset_of(b);
        if !on_sel {
            doc.set_cursor(pos, false);
        }
    }

    fn md_items() -> Vec<MenuItem> {
        vec![
            MenuItem::new("md-h1", tr!("Título 1"), ""),
            MenuItem::new("md-h2", tr!("Título 2"), ""),
            MenuItem::new("md-h3", tr!("Título 3"), ""),
            MenuItem::Separator,
            MenuItem::new("md-bold", tr!("Negrito"), ""),
            MenuItem::new("md-italic", tr!("Itálico"), ""),
            MenuItem::new("md-strike", tr!("Riscado"), ""),
            MenuItem::new("md-underline", tr!("Sublinhado"), "Ctrl+U"),
            MenuItem::new("md-mark", tr!("Marca-texto"), ""),
            MenuItem::new("md-code", tr!("Código"), ""),
            MenuItem::new("md-math", tr!("Equação"), ""),
            MenuItem::new("md-link", tr!("Link"), ""),
            MenuItem::new("md-image", tr!("Imagem"), ""),
            MenuItem::Separator,
            MenuItem::new("md-list", tr!("Lista"), ""),
            MenuItem::new("md-numbered", tr!("Lista Numerada"), ""),
            MenuItem::new("md-task", tr!("Lista de Tarefas"), ""),
            MenuItem::new("md-quote", tr!("Citação"), ""),
            MenuItem::new("md-callout", tr!("Destaque"), ""),
            MenuItem::new("md-mathblock", tr!("Bloco de Equação"), ""),
            MenuItem::new("md-codeblock", tr!("Bloco de Código"), ""),
            MenuItem::new("md-table", tr!("Tabela"), ""),
            MenuItem::new("md-rule", tr!("Linha Divisória"), ""),
        ]
    }

    /// The kinds of document of the start grid: (id, mark, name, what it is, ready).
    fn start_kinds() -> [(&'static str, &'static str, &'static str, &'static str, bool); 4] {
        [
            ("kind-rich", "Aa", tr!("Texto Rico"), tr!("Folhas, estilos e imagens (RTF)"), true),
            ("kind-md", "M↓", "Markdown", tr!("Código e visualização lado a lado"), true),
            ("kind-odt", "ODT", "OpenDocument", tr!("Documento do LibreOffice e do Word"), true),
            ("kind-docx", "DOCX", "Word", tr!("Documento do Word e do LibreOffice"), true),
        ]
    }

    /// The start grid (a window without a file): the kinds of document, and Open.
    fn draw_start(&mut self, ui: &mut Ui) -> Option<&'static str> {
        let (w, h) = (ui.c.w, ui.c.h);
        let top = self.tab_top;
        let dark = ui.theme.dark;
        let ink = if dark { rgba(236, 236, 240, 255) } else { rgba(28, 28, 32, 255) };
        let gray = if dark { rgba(160, 160, 168, 255) } else { rgba(110, 110, 118, 255) };
        ui.c.fill_rect(0.0, top, w, h - top, &solid(if dark { rgba(40, 40, 44, 255) } else { rgba(244, 244, 246, 255) }));
        let title = tr!("Novo Documento");
        let tw = ui.fonts.measure(title, 20.0, true);
        let kinds = Self::start_kinds();
        // Four in a row when they fit; two by two otherwise.
        let (card_w, card_h, gap) = (150.0, 168.0, 16.0);
        let per_row = if w >= 4.0 * card_w + 5.0 * gap { 4 } else { 2 };
        let rows = kinds.len().div_ceil(per_row);
        let grid_w = per_row as f32 * card_w + (per_row as f32 - 1.0) * gap;
        let grid_h = rows as f32 * card_h + (rows as f32 - 1.0) * gap;
        let block = 34.0 + grid_h + 54.0;
        let y0 = (top + ((h - top) - block) / 2.0).max(top + 16.0);
        ui.fonts.draw(ui.c, title, ((w - tw) / 2.0).round(), y0 + 20.0, 20.0, true, ink);
        let gx = ((w - grid_w) / 2.0).round();
        let gy = y0 + 40.0;
        let mut chosen = None;
        for (i, (id, mark, name, about, ready)) in kinds.iter().enumerate() {
            let (cx, cy) = ((i % per_row) as f32, (i / per_row) as f32);
            let r = Rect::new(gx + cx * (card_w + gap), gy + cy * (card_h + gap), card_w, card_h);
            let (hover, clicked) = if *ready {
                let h = ui.hit(r);
                (h.hover, h.clicked)
            } else {
                (false, false)
            };
            let card = if dark { rgba(56, 56, 62, 255) } else { rgba(255, 255, 255, 255) };
            ui.c.fill(rrect(r.x, r.y, r.w, r.h, 10.0), &solid(card));
            let border = if hover { ui.theme.accent } else if dark { rgba(80, 80, 88, 255) } else { rgba(206, 206, 212, 255) };
            ui.c.stroke(rrect(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, 10.0), &solid(border), if hover { 2.0 } else { 1.0 });
            // The mark of the kind, on a tile.
            let tile = Rect::new(r.x + (r.w - 72.0) / 2.0, r.y + 18.0, 72.0, 72.0);
            let tint = if *ready { ui.theme.accent } else { gray };
            ui.c.fill(rrect(tile.x, tile.y, tile.w, tile.h, 14.0), &solid(with_alpha(tint, if *ready { 0.16 } else { 0.12 })));
            let size = if mark.chars().count() > 2 { 20.0 } else { 30.0 };
            let mw = ui.fonts.measure(mark, size, true);
            ui.fonts.draw(ui.c, mark, tile.x + (tile.w - mw) / 2.0, tile.y + tile.h / 2.0 + size * 0.36, size, true, tint);
            let nw = ui.fonts.measure(name, 13.0, true);
            ui.fonts.draw(ui.c, name, r.x + (r.w - nw) / 2.0, r.y + 112.0, 13.0, true, if *ready { ink } else { gray });
            // What it is, in up to two lines.
            let lines = wrap(ui, about, 11.0, r.w - 20.0);
            for (k, l) in lines.iter().take(2).enumerate() {
                let lw = ui.fonts.measure(l, 11.0, false);
                ui.fonts.draw(ui.c, l, r.x + (r.w - lw) / 2.0, r.y + 132.0 + k as f32 * 14.0, 11.0, false, gray);
            }
            if clicked {
                chosen = Some(*id);
            }
        }
        let by = gy + grid_h + 22.0;
        let mut open = false;
        ui.area(Rect::new(((w - 170.0) / 2.0).round(), by, 170.0, 24.0), |ui| open = ui.button(tr!("Abrir Documento…")));
        if open {
            chosen = Some("open");
        }
        chosen
    }

    /// A kind chosen in the start grid: this window (or tab) becomes the document; a new tab
    /// (Ctrl+Shift+T or the + of the tab strip) shows the grid again, to start another.
    fn choose_kind(&mut self, k: &str, ui: &mut Ui) {
        match k {
            "open" => self.run_action(Some("open"), ui),
            _ => self.become_kind(k),
        }
        ui.redraw = true;
    }

    /// Turns the start grid into a new document of the kind (`kind-rich`, `kind-md`,
    /// `kind-odt`, `kind-docx`).
    fn become_kind(&mut self, k: &str) {
        self.start = false;
        if k == "kind-md" {
            self.doc = md::source_doc("");
            self.become_md();
            return;
        }
        self.doc = Doc::new();
        self.plain = false;
        self.new_ext = match k {
            "kind-odt" => "odt",
            "kind-docx" => "docx",
            _ => "rtf",
        };
        self.view = DocView::new();
        self.view.page_mode = true;
    }

    /// The bar of the Markdown mode: what the window shows (source, both, preview).
    fn draw_md_bar(&mut self, ui: &mut Ui, top: f32) {
        let w = ui.c.w;
        let dark = ui.theme.dark;
        ui.c.fill_rect(0.0, top, w, bar::BAR_H, &solid(if dark { rgba(48, 48, 52, 255) } else { rgba(236, 236, 238, 255) }));
        ui.c.fill_rect(0.0, top + bar::BAR_H - 1.0, w, 1.0, &solid(if dark { rgba(30, 30, 34, 255) } else { rgba(190, 190, 196, 255) }));
        let Some(cur) = self.md.as_ref().map(|m| m.layout) else { return };
        let labels = [tr!("Código"), tr!("Dividido"), tr!("Visualização")];
        let sel = match cur {
            md::Layout::Source => 0,
            md::Layout::Split => 1,
            md::Layout::Preview => 2,
        };
        let seg_h = 22.0;
        let mut picked = None;
        ui.area(Rect::new(0.0, top + ((bar::BAR_H - seg_h) / 2.0).round(), w, seg_h), |ui| picked = ui.segmented_text(&labels, Some(sel)));
        let label = "Markdown";
        let ink = if dark { rgba(170, 170, 176, 255) } else { rgba(110, 110, 116, 255) };
        ui.fonts.draw(ui.c, label, 12.0, top + bar::BAR_H / 2.0 + 4.0, 11.0, true, ink);
        if let (Some(i), Some(m)) = (picked, self.md.as_mut()) {
            m.layout = [md::Layout::Source, md::Layout::Split, md::Layout::Preview][i];
        }
    }

    fn name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| tr!("Sem título").into())
    }

    fn save(&mut self, then_close: bool, ui: &mut Ui) {
        let t = std::time::Instant::now();
        self.save_file(then_close, ui);
        if prof() {
            eprintln!("glove-edit: saved in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
        }
    }

    fn save_file(&mut self, then_close: bool, ui: &mut Ui) {
        // OpenDocument: the package written again (what the Editor kept goes back in it).
        if let Some(p) = self.path.clone().filter(|p| is_odt_path(p)) {
            let res = odt::write(&self.doc).map_err(|e| e.to_string()).and_then(|b| save_bytes(&p, &b).map_err(|e| e.to_string()));
            match res {
                Ok(()) => {
                    self.doc.modified = false;
                    if then_close {
                        ui.close = true;
                    }
                }
                Err(e) => self.sheet = Sheet::Error(tr!("Não consegui salvar “{}”: {}", p.display(), e)),
            }
            return;
        }
        // Word: the package written again (what the Editor kept goes back in it). The old
        // binary .doc is not written: it is saved as a .docx next to it.
        if let Some(p) = self.path.clone().filter(|p| is_package_path(p)) {
            if ext_of(&p).as_deref() == Some("doc") {
                let dir = p.parent().map(Path::to_path_buf).or_else(|| Some(documents_dir()));
                self.sheet = Sheet::SaveAs { fb: self.save_sheet(dir, &docx_name(&p)), then_close };
                return;
            }
            let ext = ext_of(&p).unwrap_or_else(|| "docx".into());
            let res = docx::write(&self.doc, &ext).and_then(|b| save_bytes(&p, &b).map_err(|e| e.to_string()));
            match res {
                Ok(()) => {
                    self.doc.modified = false;
                    if then_close {
                        ui.close = true;
                    }
                }
                Err(e) => self.sheet = Sheet::Error(tr!("Não consegui salvar “{}”: {}", p.display(), e)),
            }
            return;
        }
        match self.path.clone() {
            Some(p) => match save_file(&p, &self.contents(&p)) {
                Ok(()) => {
                    self.doc.modified = false;
                    if then_close {
                        ui.close = true;
                    }
                }
                Err(e) => self.sheet = Sheet::Error(tr!("Não consegui salvar “{}”: {}", p.display(), e)),
            },
            None => {
                let name = if self.md.is_some() { tr!("Sem título.md").to_string() } else if self.plain { tr!("Sem título.txt").to_string() } else { format!("{}.{}", tr!("Sem título"), self.new_ext) };
                self.sheet = Sheet::SaveAs { fb: self.save_sheet(Some(documents_dir()), &name), then_close };
            }
        }
    }

    /// The Save sheet; a rich document gets the menu of formats it can be saved in.
    fn save_sheet(&self, dir: Option<PathBuf>, name: &str) -> FileBrowser {
        let fb = FileBrowser::save(dir, name);
        if self.plain || self.md.is_some() {
            return fb;
        }
        fb.with_formats(&[(tr!("Texto Rico (RTF)"), "rtf"), (tr!("OpenDocument (ODT)"), "odt"), (tr!("Word (DOCX)"), "docx"), (tr!("Texto Simples"), "txt"), ("PDF", "pdf")])
    }

    /// Saving to `p` in another format than the document came from: the format's name and
    /// the lines of what will not go to it; `None` when everything goes.
    fn lost_in(&self, p: &Path) -> Option<(String, String)> {
        use crate::preserve::Format;
        let (target, name) = match ext_of(p).as_deref() {
            Some("odt" | "ott") => (Some(Format::Odt), "OpenDocument".to_string()),
            Some("docx" | "dotx" | "docm" | "dotm") => (Some(Format::Docx), "Word".to_string()),
            Some("rtf") => (None, "RTF".to_string()),
            _ if self.md.is_some() => (None, "Markdown".to_string()),
            _ => (None, tr!("Texto Simples").to_string()),
        };
        let lost = crate::preserve::lost_in(&self.doc, target);
        if lost.is_empty() {
            return None;
        }
        let lines: Vec<String> = lost.iter().map(|(k, n)| crate::preserve::census_line(k, *n)).collect();
        Some((name, lines.join("\n")))
    }

    /// O que vai para o arquivo: texto simples (.txt ou modo simples) ou RTF.
    fn contents(&self, p: &Path) -> String {
        if self.plain || is_plain_path(p) { self.doc.plain_text() } else { rtf::write(&self.doc) }
    }

    fn open(&mut self, p: PathBuf) -> Result<(), String> {
        let (doc, plain) = load(&p)?;
        // Documento atual vazio e intocado: abre aqui; senão, numa janela nova.
        if self.start || (self.doc.is_empty() && !self.doc.modified && self.path.is_none()) {
            self.start = false;
            self.doc = doc;
            self.plain = plain;
            self.md = None;
            self.view = DocView::new();
            self.view.page_mode = !plain;
            if md::is_md_path(&p) {
                self.become_md();
            }
            if is_template(&p, &self.doc) {
                self.new_ext = if is_odt_path(&p) { "odt" } else { "docx" };
                self.path = None;
            } else {
                self.path = Some(p);
            }
        } else {
            self.open_in_tab = Some(p);
        }
        Ok(())
    }

    /// Tamanho da fonte no cursor (ou da seleção, se for um só).
    fn font_size(&self) -> f32 {
        view::common(&self.doc, |s| s.size.to_bits()).map(f32::from_bits).unwrap_or(rich::DEFAULT_SIZE)
    }

    fn set_align(&mut self, a: Align) {
        self.doc.set_para_style(&|s| s.align = a);
    }

    /// Liga ou desliga um atributo na seleção (todo ligado → desliga; senão, liga).
    fn toggle(&mut self, get: fn(&CharStyle) -> bool, set: fn(&mut CharStyle, bool)) {
        let on = view::common(&self.doc, get) == Some(true);
        self.doc.set_char_style(&move |s| set(s, !on));
    }

    /// Abre o painel de Cores para o texto ou o marca-texto (o mesmo de novo fecha).
    pub(crate) fn open_colors(&mut self, t: ColorTarget) {
        if self.colors.open && self.color_target == t {
            self.colors.open = false;
            return;
        }
        self.color_target = t;
        self.colors.open = true;
        self.panel_sync = None;
    }

    /// Acerta os painéis de Fontes e Cores com a seleção (quando ela muda).
    fn sync_panels(&mut self) {
        let key = (self.doc.cursor, self.doc.anchor, self.doc.version);
        if self.panel_sync == Some(key) {
            return;
        }
        self.panel_sync = Some(key);
        if let Some(f) = view::common(&self.doc, |s| s.family.clone()) {
            self.fonts.family = f;
        }
        self.fonts.size = self.font_size();
        let c = match self.color_target {
            ColorTarget::Text => view::common(&self.doc, |s| s.color).unwrap_or([0, 0, 0, 255]),
            ColorTarget::Highlight => view::common(&self.doc, |s| s.highlight).flatten().unwrap_or(bar::HIGHLIGHTS[0].1),
        };
        self.colors.set((c[0], c[1], c[2]));
    }

    /// Põe as imagens no cursor, cabendo na coluna e na folha.
    fn insert_images(&mut self, paths: &[PathBuf]) -> Result<(), String> {
        let mut imgs = Vec::new();
        for p in paths {
            let bytes = std::fs::read(p).map_err(|e| tr!("Não consegui abrir “{}”: {}", p.display(), e))?;
            imgs.push(rich::Image::from_bytes(bytes).ok_or_else(|| tr!("“{}” não é uma imagem PNG, JPEG ou WebP.", p.display()))?);
        }
        let max_w = self.view.width_at(self.doc.cursor.p);
        let pg = &self.doc.page;
        let max_h = pg.height - pg.margin_top - pg.margin_bottom - 24.0;
        self.doc.group(|d| {
            for img in imgs {
                let (w, h) = img.fit(max_w, max_h);
                d.insert_image(rich::Image { w: w.round().max(1.0), h: h.round().max(1.0), ..img });
            }
        });
        self.view.reveal = true;
        Ok(())
    }

    fn run_action(&mut self, action: Option<&str>, ui: &mut Ui) {
        // The Markdown mode: Bold and Italic write the Markdown around the selection.
        if self.md.is_some() {
            match action {
                // Writing in the preview: the style itself (written back as Markdown).
                Some("bold") if self.md.as_ref().is_some_and(|m| m.visual) => {
                    self.md_insert_visual("md-bold");
                    return;
                }
                Some("italic") if self.md.as_ref().is_some_and(|m| m.visual) => {
                    self.md_insert_visual("md-italic");
                    return;
                }
                Some("underline") if self.md.as_ref().is_some_and(|m| m.visual) => {
                    self.md_insert_visual("md-underline");
                    return;
                }
                Some("underline") => return self.md_insert("md-underline"),
                Some("bold") => return self.md_insert("md-bold"),
                Some("italic") => return self.md_insert("md-italic"),
                Some("strike") => return self.md_insert("md-strike"),
                _ => {}
            }
        }
        match action {
            Some("layout-source" | "layout-split" | "layout-preview") => {
                if let Some(m) = self.md.as_mut() {
                    m.layout = match action {
                        Some("layout-source") => md::Layout::Source,
                        Some("layout-split") => md::Layout::Split,
                        _ => md::Layout::Preview,
                    };
                }
            }
            Some(a @ ("export-html" | "export-odt" | "export-docx")) => {
                let kind: &'static str = match a {
                    "export-odt" => "odt",
                    "export-docx" => "docx",
                    _ => "html",
                };
                let dir = self.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).or_else(|| Some(documents_dir()));
                let stem = self.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| tr!("Sem título").into());
                self.sheet = Sheet::Export { fb: FileBrowser::save(dir, &format!("{stem}.{kind}")), kind };
            }
            Some("new") => spawn_self(None),
            Some("open") => {
                let dir = self.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(documents_dir);
                self.sheet = Sheet::Open(FileBrowser::open(Some(dir), &[]));
            }
            Some("save") => self.save(false, ui),
            Some("close") => {
                if self.doc.modified {
                    self.sheet = Sheet::AskSave;
                } else {
                    ui.close = true;
                }
            }
            Some("minimize") => ui.minimize(),
            Some("find") => {
                let q = if self.doc.has_selection() && !self.doc.selected_text().contains('\n') { self.doc.selected_text() } else { self.find.as_ref().map(|f| f.query.clone()).unwrap_or_default() };
                let (replace, case) = self.find.as_ref().map(|f| (f.replace.clone(), f.case)).unwrap_or_default();
                self.find = Some(Find { query: q, replace, case, focus: true, message: String::new() });
            }
            Some("find-next") => self.find_step(true),
            Some("find-prev") => self.find_step(false),
            Some("use-selection") => {
                if self.doc.has_selection() {
                    let q = self.doc.selected_text();
                    match &mut self.find {
                        Some(f) => f.query = q,
                        None => self.find = Some(Find { query: q, replace: String::new(), case: false, focus: false, message: String::new() }),
                    }
                }
            }
            Some("ruler") => self.ruler = !self.ruler,
            Some("fonts") => {
                self.fonts.size = self.font_size();
                self.fonts.open = !self.fonts.open;
            }
            Some("align-left") => self.set_align(Align::Left),
            Some("align-center") => self.set_align(Align::Center),
            Some("align-right") => self.set_align(Align::Right),
            Some("align-justify") => self.set_align(Align::Justify),
            Some("bigger") => self.doc.set_char_style(&|s| s.size = (s.size + 1.0).min(288.0)),
            Some("smaller") => self.doc.set_char_style(&|s| s.size = (s.size - 1.0).max(4.0)),
            Some("bold") => self.toggle(|s| s.bold, |s, v| s.bold = v),
            Some("italic") => self.toggle(|s| s.italic, |s, v| s.italic = v),
            Some("underline") => self.toggle(|s| s.underline, |s, v| s.underline = v),
            Some("strike") => self.toggle(|s| s.strike, |s, v| s.strike = v),
            Some("baseline") => self.doc.set_char_style(&|s| s.script = 0),
            Some("superscript") => self.doc.set_char_style(&|s| s.script = 1),
            Some("subscript") => self.doc.set_char_style(&|s| s.script = -1),
            Some("colors") => self.open_colors(ColorTarget::Text),
            Some("to-plain") => {
                // Tira os estilos (um passo do Desfazer) e passa a gravar texto simples.
                let text = self.doc.plain_text();
                let mut d = plain_doc(&text);
                d.modified = true;
                d.page = self.doc.page.clone();
                self.doc = d;
                self.view = DocView::new();
                self.plain = true;
                self.view.page_mode = false;
                if let Some(p) = &self.path {
                    if !is_plain_path(p) {
                        self.path = Some(p.with_extension("txt"));
                    }
                }
            }
            Some("to-rich") => {
                self.plain = false;
                self.view.page_mode = true;
                self.doc.modified = true;
                if let Some(p) = &self.path {
                    if is_plain_path(p) {
                        self.path = Some(p.with_extension("rtf"));
                    }
                }
            }
            Some("print") => {
                // Documento rico: o PDF com as folhas, cabeçalho, rodapé e notas.
                let content = if self.plain && self.md.is_none() {
                    glove_ui::print::PrintContent::Text(self.doc.plain_text())
                } else {
                    let (name, fb) = (self.name(), self.fb.clone());
                    let pdf = view::export_pdf(self.doc_for_pdf(), &fb, &name);
                    let path = std::env::temp_dir().join(format!("glove-print-{}.pdf", std::process::id()));
                    match std::fs::write(&path, pdf) {
                        Ok(()) => glove_ui::print::PrintContent::Pdf(path),
                        Err(e) => {
                            self.sheet = Sheet::Error(tr!("Não consegui preparar a impressão: {}", e));
                            return;
                        }
                    }
                };
                self.sheet = Sheet::Print(glove_ui::print::PrintSheet::new(&self.name(), content));
            }
            Some("export-pdf") => {
                let ext = "pdf";
                let dir = self.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).or_else(|| Some(documents_dir()));
                let stem = self.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| tr!("Sem título").into());
                let kind: &'static str = "pdf";
                self.sheet = Sheet::Export { fb: FileBrowser::save(dir, &format!("{stem}.{ext}")), kind };
            }
            Some("image") => {
                let dir = self.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(documents_dir);
                self.sheet = Sheet::Image(FileBrowser::open(Some(dir), &glove_ui::image::EXTENSIONS).labeled(tr!("Inserir Imagem"), tr!("Inserir")));
            }
            Some("table") => self.sheet = Sheet::Table(notes::TableSheet { rows: "3".into(), cols: "3".into() }),
            Some("row-above") => table::add_row(&mut self.doc, false),
            Some("row-below") => table::add_row(&mut self.doc, true),
            Some("col-left") => table::add_col(&mut self.doc, false),
            Some("col-right") => table::add_col(&mut self.doc, true),
            Some("row-del") => table::del_row(&mut self.doc),
            Some("col-del") => table::del_col(&mut self.doc),
            Some("cells-merge") => table::merge(&mut self.doc),
            Some("cells-split") => table::split(&mut self.doc),
            Some("table-borders") => table::toggle_borders(&mut self.doc),
            Some("table-equal") => table::equal_widths(&mut self.doc),
            Some("list-none") => self.doc.set_list(None),
            Some("list-bullet") => self.doc.set_list(Some(false)),
            Some("list-number") => self.doc.set_list(Some(true)),
            Some(a) if a.starts_with("role-") => {
                if let Some(r) = a[5..].parse::<usize>().ok().and_then(|i| rich::Role::MENU.get(i)) {
                    self.doc.apply_role(*r);
                }
            }
            Some("toc") | Some("toc-update") => {
                // O sumário precisa das páginas: liga o modo página e monta no próximo quadro.
                self.view.page_mode = true;
                self.pending_toc = Some(action == Some("toc-update"));
                ui.redraw = true;
            }
            Some("abnt") => abnt::apply(&mut self.doc),
            Some("new-abnt") => spawn_abnt(),
            Some("footnote") => self.sheet = Sheet::Note(notes::NoteSheet { buf: glove_ui::TextBuffer::new(""), id: None }),
            Some("header-footer") | Some("header") => self.open_hf(false),
            Some("footer") => self.open_hf(true),
            Some("page-number") => {
                self.view.page_mode = true;
                self.sheet = Sheet::PageNum(notes::PageNumSheet::new(&self.doc.page_num));
            }
            Some("toc-options") => self.sheet = Sheet::Toc(notes::TocSheet { toc: self.doc.toc.clone(), existed: abnt::has_toc(&self.doc) }),
            Some("page-setup") => self.sheet = Sheet::Page(pages::PageSheet::from(&self.doc.page)),
            Some("page-mode") => {
                self.view.page_mode = !self.view.page_mode;
                self.view.scroll = 0.0;
                self.view.reveal = true;
            }
            Some("zoom-fit") => self.view.fit_width = true,
            Some("zoom-in") | Some("zoom-out") => {
                let z = self.view.zoom;
                let next = if action == Some("zoom-in") {
                    view::ZOOM_STEPS.iter().copied().find(|v| *v > z + 0.005).unwrap_or(view::ZOOM_MAX)
                } else {
                    view::ZOOM_STEPS.iter().rev().copied().find(|v| *v < z - 0.005).unwrap_or(view::ZOOM_MIN)
                };
                self.view.fit_width = false;
                self.view.zoom = next;
                self.view.reveal = true;
            }
            Some(a) if a.starts_with("zoom-") => {
                if let Ok(v) = a[5..].parse::<f32>() {
                    self.view.fit_width = false;
                    self.view.zoom = v / 100.0;
                    self.view.reveal = true;
                }
            }
            Some("page-break") => {
                // Parágrafo novo começando numa folha nova (um passo do Desfazer).
                self.doc.group(|d| {
                    d.insert_text("\n");
                    let p = d.cursor.p;
                    let mut st = d.paras[p].style.clone();
                    st.page_break_before = true;
                    d.set_para_styles(p, p, vec![st]);
                });
                self.view.reveal = true;
            }
            Some("spacing") => self.sheet = Sheet::Spacing(para::SpacingSheet::from(view::para_style(&self.doc))),
            Some(a) if a.starts_with("line-") => {
                if let Some(v) = a[5..].parse::<f32>().ok() {
                    self.doc.set_para_style(&move |s| s.line_spacing = v);
                }
            }
            Some("hl-none") => self.doc.set_char_style(&|s| s.highlight = None),
            Some(a) if a.starts_with("hl-") => {
                if let Some(&(_, c)) = a[3..].parse::<usize>().ok().and_then(|i| bar::HIGHLIGHTS.get(i)) {
                    self.doc.set_char_style(&move |s| s.highlight = Some(c));
                }
            }
            _ => {}
        }
    }

    /// Vai para a próxima (ou anterior) ocorrência e a seleciona.
    fn find_step(&mut self, forward: bool) {
        let Some(f) = &mut self.find else { return };
        let text = self.doc.plain_text();
        let hits = find_all(&text, &f.query, f.case);
        if hits.is_empty() {
            f.message = if f.query.is_empty() { String::new() } else { tr!("Não encontrado").into() };
            return;
        }
        let (a, b) = self.doc.selection();
        let (a, b) = (self.doc.offset_of(a), self.doc.offset_of(b));
        let pick = if forward {
            // A próxima depois da seleção atual (ou do cursor); no fim, volta ao começo.
            hits.iter().find(|h| h.0 >= b && (h.0, h.1) != (a, b)).or(hits.first())
        } else {
            hits.iter().rev().find(|h| h.1 <= a).or(hits.last())
        };
        if let Some(&(s, e)) = pick {
            let (ps, pe) = (self.doc.pos_of_offset(s), self.doc.pos_of_offset(e));
            self.doc.set_cursor(ps, false);
            self.doc.set_cursor(pe, true);
            self.view.reveal = true;
            let n = hits.iter().position(|h| h.0 == s).map(|i| i + 1).unwrap_or(0);
            f.message = tr!("{} de {}", n, hits.len());
        }
    }

    /// Troca a seleção (se for a ocorrência) e vai para a próxima.
    fn replace_one(&mut self) {
        let Some(f) = &self.find else { return };
        let sel = self.doc.selected_text();
        let same = if f.case { sel == f.query } else { sel.to_lowercase() == f.query.to_lowercase() };
        if same && !f.query.is_empty() {
            let r = f.replace.clone();
            self.doc.insert_text(&r);
            self.doc.break_undo();
        }
        self.find_step(true);
    }

    /// Troca todas as ocorrências de uma vez (um passo só no Desfazer).
    fn replace_all(&mut self) {
        let Some(f) = &mut self.find else { return };
        let text = self.doc.plain_text();
        let hits = find_all(&text, &f.query, f.case);
        if hits.is_empty() {
            f.message = tr!("Não encontrado").into();
            return;
        }
        f.message = tr!("{} substituídas", hits.len());
        let replace = f.replace.clone();
        // De trás para a frente: as posições das outras não mudam. Cada troca fica no
        // estilo do texto que estava ali; tudo num passo só do Desfazer.
        self.doc.group(|d| {
            for &(a, b) in hits.iter().rev() {
                let (pa, pb) = (d.pos_of_offset(a), d.pos_of_offset(b));
                d.set_cursor(pa, false);
                d.set_cursor(pb, true);
                d.insert_text(&replace);
                d.break_undo();
            }
        });
        self.doc.set_cursor(rich::Pos::default(), false);
    }

    /// Barra de Localizar/Substituir. Devolve verdadeiro se usou o Enter (o
    /// documento não pode receber a mesma tecla).
    fn draw_find(&mut self, ui: &mut Ui, y: f32) -> bool {
        let w = ui.c.w;
        ui.c.fill_rect(0.0, y, w, FIND_H, &vgrad(y, y + FIND_H, &[(0.0, rgba(236, 236, 240, 255)), (1.0, rgba(214, 214, 220, 255))]));
        ui.c.hline(0.0, y + FIND_H - 1.0, w, rgba(150, 150, 156, 255));
        let Some(f) = &mut self.find else { return false };
        let fw = ((w - 420.0) / 2.0).clamp(90.0, 200.0);
        let row = y + 7.0;
        let mut x = 8.0;
        let label = |ui: &mut Ui, t: &str, x: f32| {
            ui.fonts.draw(ui.c, t, x, row + 14.0, 12.0, false, rgba(30, 30, 34, 255));
            ui.text_width(t, 12.0, false)
        };
        x += label(ui, tr!("Localizar:"), x) + 6.0;
        let focus = std::mem::take(&mut f.focus);
        let (changed, enter) = ui.text_field_in(Rect::new(x, row, fw, 20.0), &mut f.query, focus);
        // "2 de 3" dentro do campo, à direita (como na busca do Safari da era).
        if !f.message.is_empty() {
            let mw = ui.text_width(&f.message, 10.0, false);
            ui.fonts.draw(ui.c, &f.message, x + fw - mw - 5.0, row + 14.0, 10.0, false, rgba(130, 130, 136, 255));
        }
        x += fw + 10.0;
        x += label(ui, tr!("Substituir:"), x) + 6.0;
        let (_, enter_r) = ui.text_field_in(Rect::new(x, row, fw, 20.0), &mut f.replace, false);
        x += fw + 8.0;
        let msg = f.message.clone();
        let mut act = None;
        if changed {
            f.message.clear();
        }
        ui.area(Rect::new(x, row - 2.0, w - x - 4.0, 24.0), |ui| {
            ui.horizontal(|ui| {
                ui.spacing(4.0);
                if ui.small_button("◀") {
                    act = Some("prev");
                }
                if ui.small_button("▶") {
                    act = Some("next");
                }
                if ui.small_button(tr!("Substituir")) {
                    act = Some("one");
                }
                if ui.small_button(tr!("Tudo")) {
                    act = Some("all");
                }
                let _ = &msg;
            });
        });
        if enter {
            act = Some("next");
        }
        if enter_r {
            act = Some("one");
        }
        // O Enter tira o foco do campo: devolve no próximo quadro.
        if enter {
            f.focus = true;
        }
        if ui.keys().iter().any(|k| k.key == glove_ui::ui::Key::Escape) {
            self.find = None;
            return true;
        }
        match act {
            Some("next") => self.find_step(true),
            Some("prev") => self.find_step(false),
            Some("one") => self.replace_one(),
            Some("all") => self.replace_all(),
            _ => {}
        }
        enter || enter_r
    }

    /// Folha centralizada no topo, com o fundo da janela escurecido.
    fn sheet(&mut self, ui: &mut Ui) {
        if matches!(self.sheet, Sheet::None) {
            return;
        }
        if matches!(self.sheet, Sheet::AskSave) {
            let title = tr!("Deseja salvar as alterações feitas no documento “{}”?", self.name());
            match ui.alert(AlertKind::Caution, &title, tr!("Se você não salvar, as alterações serão perdidas."), &[tr!("Não salvar"), tr!("Cancelar"), tr!("Salvar")]) {
                Some(0) => ui.close = true,
                Some(1) => {
                    self.sheet = Sheet::None;
                    ui.redraw = true;
                }
                Some(_) => {
                    self.sheet = Sheet::None;
                    self.save(true, ui);
                    ui.redraw = true;
                }
                None => {}
            }
            return;
        }
        if let Sheet::Lose { format, lines, .. } = &self.sheet {
            let title = tr!("Alguns itens do documento não vão para o formato {}.", format);
            let text = format!("{lines}\n\n{}", tr!("Os outros itens e o texto são salvos normalmente."));
            match ui.alert(AlertKind::Caution, &title, &text, &[tr!("Cancelar"), tr!("Salvar")]) {
                Some(1) => {
                    if let Sheet::Lose { path, then_close, .. } = std::mem::replace(&mut self.sheet, Sheet::None) {
                        self.path = Some(path);
                        self.save(then_close, ui);
                    }
                    ui.redraw = true;
                }
                Some(_) => {
                    self.sheet = Sheet::None;
                    ui.redraw = true;
                }
                None => {}
            }
            return;
        }
        if let Sheet::Info(title, text) = &self.sheet {
            let (title, text) = (title.clone(), text.clone());
            if ui.alert(AlertKind::Note, &title, &text, &["OK"]).is_some() {
                self.sheet = Sheet::None;
                ui.redraw = true;
            }
            return;
        }
        if let Sheet::Error(msg) = &self.sheet {
            let msg = msg.clone();
            if ui.alert(AlertKind::Stop, &msg, "", &["OK"]).is_some() {
                self.sheet = Sheet::None;
                ui.redraw = true;
            }
            return;
        }
        if let Sheet::Note(f) = &mut self.sheet {
            if let Some(r) = notes::note_sheet(ui, f) {
                if let Some(text) = r {
                    match f.id {
                        Some(id) => self.doc.set_note_text(id, &text),
                        None => {
                            self.doc.insert_note(&text);
                            self.view.reveal = true;
                        }
                    }
                }
                self.sheet = Sheet::None;
                ui.redraw = true;
            }
            return;
        }
        if let Sheet::Table(f) = &mut self.sheet {
            if let Some(r) = notes::table_sheet(ui, f) {
                if let Some((rows, cols)) = r {
                    table::insert(&mut self.doc, rows, cols);
                    self.view.reveal = true;
                }
                self.sheet = Sheet::None;
                ui.redraw = true;
            }
            return;
        }
        if let Sheet::HeaderFooter(f) = &mut self.sheet {
            if let Some(done) = notes::hf_sheet(ui, f) {
                let new = match done {
                    notes::Done::Ok => Some(f.hf.clone()),
                    notes::Done::Remove => Some(rich::HeaderFooter::default()),
                    notes::Done::Cancel => None,
                };
                if let Some(h) = new {
                    let (footer, tp) = (f.footer, f.title_page);
                    let story = if footer { &mut self.doc.section.footer.default } else { &mut self.doc.section.header.default };
                    let had_story = story.take().is_some();
                    let slot = if footer { &mut self.doc.footer } else { &mut self.doc.header };
                    if *slot != h || tp != self.doc.title_page || had_story {
                        *slot = h;
                        self.doc.title_page = tp;
                        self.doc.modified = true;
                        self.doc.version = self.doc.version.wrapping_add(1);
                    }
                }
                self.sheet = Sheet::None;
                ui.redraw = true;
            }
            return;
        }
        if let Sheet::PageNum(f) = &mut self.sheet {
            if let Some(done) = notes::page_num_sheet(ui, f) {
                let new = match done {
                    notes::Done::Ok => Some(f.pn.clone()),
                    notes::Done::Remove => Some(rich::PageNumber { on: false, ..f.pn.clone() }),
                    notes::Done::Cancel => None,
                };
                if let Some(pn) = new.filter(|pn| *pn != self.doc.page_num) {
                    self.doc.page_num = pn;
                    self.doc.modified = true;
                    self.doc.version = self.doc.version.wrapping_add(1);
                }
                self.sheet = Sheet::None;
                ui.redraw = true;
            }
            return;
        }
        if let Sheet::Toc(f) = &mut self.sheet {
            if let Some(done) = notes::toc_sheet(ui, f) {
                match done {
                    notes::Done::Ok => {
                        if f.toc != self.doc.toc {
                            self.doc.toc = f.toc.clone();
                            self.doc.modified = true;
                        }
                        // Monta (ou refaz) com as páginas: no próximo quadro, em modo página.
                        self.view.page_mode = true;
                        self.pending_toc = Some(f.existed);
                    }
                    notes::Done::Remove => {
                        abnt::remove_toc(&mut self.doc);
                    }
                    notes::Done::Cancel => {}
                }
                self.sheet = Sheet::None;
                ui.redraw = true;
            }
            return;
        }
        if let Sheet::Page(f) = &mut self.sheet {
            match pages::page_sheet(ui, f) {
                Some(ok) => {
                    if ok {
                        let pg = f.apply(&self.doc.page);
                        if pg != self.doc.page {
                            self.doc.page = pg;
                            self.doc.modified = true;
                            self.doc.version = self.doc.version.wrapping_add(1);
                        }
                    }
                    self.sheet = Sheet::None;
                    ui.redraw = true;
                }
                None => {}
            }
            return;
        }
        if let Sheet::Spacing(f) = &mut self.sheet {
            match Editor::spacing_sheet(ui, f) {
                Some(true) => {
                    let n = |s: &str| para::parse_num(s);
                    let (line, before, after) = (n(&f.line), n(&f.before), n(&f.after));
                    let (first, left, right) = (n(&f.first), n(&f.left), n(&f.right));
                    self.doc.set_para_style(&|s| {
                        if let Some(v) = line {
                            s.line_spacing = v.clamp(0.5, 5.0);
                        }
                        if let Some(v) = before {
                            s.space_before = v.clamp(0.0, 500.0);
                        }
                        if let Some(v) = after {
                            s.space_after = v.clamp(0.0, 500.0);
                        }
                        if let Some(v) = first {
                            s.first_indent = v * para::CM;
                        }
                        if let Some(v) = left {
                            s.left_indent = (v * para::CM).max(0.0);
                        }
                        if let Some(v) = right {
                            s.right_indent = (v * para::CM).max(0.0);
                        }
                    });
                    self.sheet = Sheet::None;
                    ui.redraw = true;
                }
                Some(false) => {
                    self.sheet = Sheet::None;
                    ui.redraw = true;
                }
                None => {}
            }
            return;
        }
        // Imprimir: a folha do kit (impressora, cópias, PDF).
        if let Sheet::Print(p) = &mut self.sheet {
            if ui.print_sheet(p) {
                self.sheet = Sheet::None;
                ui.redraw = true;
            }
            return;
        }
        // Abrir e Salvar como: o diálogo em colunas do kit.
        let choice = match &mut self.sheet {
            Sheet::Open(fb) | Sheet::Image(fb) | Sheet::SaveAs { fb, .. } | Sheet::Export { fb, .. } => ui.file_sheet(fb),
            _ => None,
        };
        let Some(choice) = choice else { return };
        let sheet = std::mem::replace(&mut self.sheet, Sheet::None);
        ui.redraw = true;
        match (sheet, choice) {
            (_, Choice::Cancelled) => {}
            (Sheet::Open(_), Choice::Picked(p)) => {
                if let Err(e) = self.open(p) {
                    self.sheet = Sheet::Error(e);
                }
            }
            (Sheet::Image(_), Choice::Picked(p)) => {
                if let Err(e) = self.insert_images(&[p]) {
                    self.sheet = Sheet::Error(e);
                }
            }
            (Sheet::SaveAs { then_close, .. }, Choice::Picked(p)) => {
                // PDF from Save As is an export: the document stays what it was.
                if ext_of(&p).as_deref() == Some("pdf") {
                    let (name, fb) = (self.name(), self.fb.clone());
                    let pdf = view::export_pdf(self.doc_for_pdf(), &fb, &name);
                    if let Err(e) = save_bytes(&p, &pdf) {
                        self.sheet = Sheet::Error(tr!("Não consegui exportar “{}”: {}", p.display(), e));
                    }
                    return;
                }
                if let Some((format, lines)) = self.lost_in(&p) {
                    self.sheet = Sheet::Lose { path: p, then_close, format, lines };
                    return;
                }
                self.path = Some(p);
                self.save(then_close, ui);
            }
            (Sheet::Export { kind: "pdf", .. }, Choice::Picked(p)) => {
                let (name, fb) = (self.name(), self.fb.clone());
                let pdf = view::export_pdf(self.doc_for_pdf(), &fb, &name);
                if let Err(e) = save_bytes(&p, &pdf) {
                    self.sheet = Sheet::Error(tr!("Não consegui exportar “{}”: {}", p.display(), e));
                }
            }
            (Sheet::Export { kind: k @ ("odt" | "docx"), .. }, Choice::Picked(p)) => {
                // Markdown as a word processor's document: the preview's paragraphs.
                let doc = self.doc_for_pdf();
                let res = if k == "odt" { odt::write(&doc).map_err(|e| e.to_string()) } else { docx::write(&doc, "docx") };
                if let Err(e) = res.and_then(|b| save_bytes(&p, &b).map_err(|e| e.to_string())) {
                    self.sheet = Sheet::Error(tr!("Não consegui exportar “{}”: {}", p.display(), e));
                }
            }
            (Sheet::Export { kind: "html", .. }, Choice::Picked(p)) => {
                let title = self.path.as_ref().and_then(|q| q.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| self.name());
                // Rich text goes through Markdown (headings, emphasis, lists, tables, links).
                let src = if self.md.is_some() { self.doc.plain_text() } else { md::to_markdown(&self.doc) };
                let html = md::to_html(&src, &title);
                if let Err(e) = save_bytes(&p, html.as_bytes()) {
                    self.sheet = Sheet::Error(tr!("Não consegui exportar “{}”: {}", p.display(), e));
                }
            }
            _ => {}
        }
    }
}

/// Arquivo que é texto simples (não RTF): .txt, código, configurações…
fn is_plain_path(p: &Path) -> bool {
    !matches!(ext_of(p).as_deref(), Some("rtf" | "odt" | "ott" | "docx" | "dotx" | "docm" | "dotm" | "doc"))
}

/// A Word file (the old binary .doc is opened elsewhere and saved as .docx).
fn is_package_path(p: &Path) -> bool {
    matches!(ext_of(p).as_deref(), Some("docx" | "dotx" | "docm" | "dotm" | "doc"))
}

/// A Word template: it opens as a new document, saved under a new name.
fn is_template(p: &Path, doc: &Doc) -> bool {
    docx::kind_of(doc).map_or(matches!(ext_of(p).as_deref(), Some("dotx" | "dotm")), |k| k.template)
}

/// An OpenDocument text or template.
fn is_odt_path(p: &Path) -> bool {
    matches!(ext_of(p).as_deref(), Some("odt" | "ott"))
}

/// The file's name with `.docx` in place of its extension.
fn docx_name(p: &Path) -> String {
    p.with_extension("docx").file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn ext_of(p: &Path) -> Option<String> {
    p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase())
}

/// Grava bytes de forma segura: um temporário ao lado, gravado no disco, e renomear. Um
/// atalho (link) continua atalho: grava no arquivo para onde ele aponta. O arquivo guarda as
/// permissões que tinha (um script continua executável, um arquivo privado continua privado).
fn save_bytes(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let path = if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) { std::fs::canonicalize(path)? } else { path.to_path_buf() };
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.glove-tmp"));
    let r = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        if let Ok(m) = std::fs::metadata(&path) {
            f.set_permissions(m.permissions())?;
        }
        f.sync_all()?;
        std::fs::rename(&tmp, &path)
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

#[cfg(test)]
mod save_tests {
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn saving_keeps_the_permissions_and_the_link() {
        let d = std::env::temp_dir().join(format!("glove-edit-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let script = d.join("rodar.sh");
        std::fs::write(&script, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o750)).unwrap();
        super::save_file(&script, "#!/bin/sh\necho oi\n").unwrap();
        assert_eq!(std::fs::metadata(&script).unwrap().permissions().mode() & 0o777, 0o750);
        assert_eq!(std::fs::read_to_string(&script).unwrap(), "#!/bin/sh\necho oi\n");
        let link = d.join("atalho.sh");
        std::os::unix::fs::symlink(&script, &link).unwrap();
        super::save_file(&link, "novo\n").unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&script).unwrap(), "novo\n");
        // Nothing is left beside it.
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }
}

thread_local! {
    /// When the document being opened started loading (`GLOVE_PROF`): its first frame logs
    /// how long it took to appear.
    static OPENING: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
}

/// `GLOVE_PROF` is set: opening and saving log their times.
fn prof() -> bool {
    std::env::var_os("GLOVE_PROF").is_some()
}

/// Lê um arquivo: RTF vira documento rico; o resto, texto simples. Devolve se é simples.
fn load(p: &Path) -> Result<(Doc, bool), String> {
    let t = std::time::Instant::now();
    let r = load_file(p);
    if prof() {
        eprintln!("glove-edit: {} read in {:.0} ms", p.display(), t.elapsed().as_secs_f64() * 1000.0);
        OPENING.with(|o| o.set(Some(t)));
    }
    r
}

fn load_file(p: &Path) -> Result<(Doc, bool), String> {
    let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
    // OpenDocument: pelo conteúdo (o nome pode mentir) ou pela extensão.
    if odt::sniff(&bytes) || matches!(ext_of(p).as_deref(), Some("odt" | "ott")) {
        return odt::read(&bytes).map(|d| (d, false)).map_err(|e| match e {
            odt::OpenError::Damaged(_) => tr!("O documento está danificado e não pode ser aberto.").to_string(),
            odt::OpenError::Encrypted => tr!("O documento está protegido por senha. O Editor ainda não abre documentos protegidos.").to_string(),
            odt::OpenError::NotDocument => tr!("O arquivo não é um documento de texto OpenDocument.").to_string(),
        });
    }
    // Word: pelo conteúdo ou pela extensão.
    if docx::sniff(&bytes) || matches!(ext_of(p).as_deref(), Some("docx" | "dotx" | "docm" | "dotm")) {
        return docx::read(&bytes).map(|d| (d, false)).map_err(|e| match e {
            docx::OpenError::Damaged(_) => tr!("O documento está danificado e não pode ser aberto.").to_string(),
            docx::OpenError::Encrypted => tr!("O documento está protegido por senha. O Editor ainda não abre documentos protegidos.").to_string(),
            docx::OpenError::NotDocument => tr!("O arquivo não é um documento do Word.").to_string(),
        });
    }
    // O formato antigo do Word e o Pages, não.
    if matches!(ext_of(p).as_deref(), Some("doc" | "pages")) {
        return Err(tr!("O Editor abre documentos RTF e texto simples. Salve o arquivo como RTF no outro programa.").to_string());
    }
    if !is_plain_path(p) || bytes.starts_with(b"{\\rtf") {
        return rtf::read_doc(&bytes).map(|d| (d, false));
    }
    Ok((plain_doc(&String::from_utf8_lossy(&bytes)), true))
}

/// Documento de texto simples (arquivo .txt), na fonte padrão.
fn plain_doc(text: &str) -> Doc {
    Doc::from_plain(text, Rc::new(CharStyle::default()), ParaStyle::default())
}

/// Abre outra janela com um documento novo no modelo ABNT.
fn spawn_abnt() {
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("glove-edit"))).unwrap_or_else(|| "glove-edit".into());
    spawn_reaped(std::process::Command::new(exe).arg("--abnt"));
}

fn spawn_self(path: Option<&Path>) {
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("glove-edit"))).unwrap_or_else(|| "glove-edit".into());
    let mut cmd = std::process::Command::new(exe);
    if let Some(p) = path {
        cmd.arg(p);
    }
    spawn_reaped(&mut cmd);
}

impl Editor {
    fn ui(&mut self, ui: &mut Ui) {
        let sheet_open = !matches!(self.sheet, Sheet::None);
        // A área dos painéis flutuantes é deles: o que se desenha antes não pega o clique ali.
        if !sheet_open {
            let (w, h) = (ui.c.w, ui.c.h);
            for r in [self.fonts.rect(w, h), self.colors.rect(w, h)].into_iter().flatten() {
                ui.reserve(r);
            }
        }

        // Atalhos (e itens de menu, que chegam como os mesmos atalhos)
        if !sheet_open {
            let mut action = None;
            for k in ui.keys() {
                match k.combo.as_str() {
                    "Ctrl+N" => action = Some("new"),
                    "Ctrl+O" => action = Some("open"),
                    "Ctrl+S" => action = Some("save"),
                    "Ctrl+W" => action = Some("close"),
                    "Ctrl+P" => action = Some("print"),
                    "Ctrl+M" => action = Some("minimize"),
                    "Ctrl+equal" | "Ctrl+plus" => action = Some("bigger"),
                    "Ctrl+minus" => action = Some("smaller"),
                    "Ctrl+F" => action = Some("find"),
                    "Ctrl+G" => action = Some("find-next"),
                    "Ctrl+Shift+G" => action = Some("find-prev"),
                    "Ctrl+E" => action = Some("use-selection"),
                    "Ctrl+R" => action = Some("ruler"),
                    "Ctrl+T" => action = Some("fonts"),
                    "Ctrl+Shift+P" => action = Some("page-setup"),
                    "Ctrl+Alt+N" => action = Some("footnote"),
                    "Ctrl+Shift+W" => action = Some("page-mode"),
                    "Ctrl+Alt+1" => action = Some("layout-source"),
                    "Ctrl+Alt+2" => action = Some("layout-split"),
                    "Ctrl+Alt+3" => action = Some("layout-preview"),
                    "Ctrl+0" | "Ctrl+KP_0" => action = Some("zoom-100"),
                    "Ctrl+Shift+greater" | "Ctrl+Shift+period" | "Ctrl+greater" => action = Some("zoom-in"),
                    "Ctrl+Shift+less" | "Ctrl+Shift+comma" | "Ctrl+less" => action = Some("zoom-out"),
                    "Ctrl+Return" | "Ctrl+KP_Enter" => action = Some("page-break"),
                    "Ctrl+B" => action = Some("bold"),
                    "Ctrl+I" => action = Some("italic"),
                    "Ctrl+U" => action = Some("underline"),
                    "Ctrl+Shift+C" => action = Some("colors"),
                    "Ctrl+Shift+L" => action = Some("align-left"),
                    "Ctrl+Shift+E" => action = Some("align-center"),
                    "Ctrl+Shift+R" => action = Some("align-right"),
                    "Ctrl+Shift+J" => action = Some("align-justify"),
                    "Ctrl+Shift+S" => {
                        let dir = self.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).or_else(|| Some(documents_dir()));
                        let name = match &self.path {
                            Some(p) if ext_of(p).as_deref() == Some("doc") => docx_name(p),
                            _ => self.name(),
                        };
                        self.sheet = Sheet::SaveAs { fb: self.save_sheet(dir, &name), then_close: false };
                    }
                    _ => {}
                }
            }
            let mut menu_action = None;
            for a in ui.menu_actions() {
                match a.as_str() {
                    "delete" => self.doc.delete_selection(),
                    "font-reset" => self.doc.set_char_style(&|s| s.size = rich::DEFAULT_SIZE),
                    "align-left" => menu_action = Some("align-left"),
                    "align-center" => menu_action = Some("align-center"),
                    "align-right" => menu_action = Some("align-right"),
                    "align-justify" => menu_action = Some("align-justify"),
                    "spacing" => menu_action = Some("spacing"),
                    "zoom-fit" => menu_action = Some("zoom-fit"),
                    "list-none" => menu_action = Some("list-none"),
                    "table" => menu_action = Some("table"),
                    "image" => menu_action = Some("image"),
                    "export-pdf" => menu_action = Some("export-pdf"),
                    "row-above" => menu_action = Some("row-above"),
                    "row-below" => menu_action = Some("row-below"),
                    "col-left" => menu_action = Some("col-left"),
                    "col-right" => menu_action = Some("col-right"),
                    "row-del" => menu_action = Some("row-del"),
                    "col-del" => menu_action = Some("col-del"),
                    "cells-merge" => menu_action = Some("cells-merge"),
                    "cells-split" => menu_action = Some("cells-split"),
                    "table-borders" => menu_action = Some("table-borders"),
                    "table-equal" => menu_action = Some("table-equal"),
                    "list-bullet" => menu_action = Some("list-bullet"),
                    "list-number" => menu_action = Some("list-number"),
                    "toc" => menu_action = Some("toc"),
                    "toc-options" => menu_action = Some("toc-options"),
                    "header" => menu_action = Some("header"),
                    "footer" => menu_action = Some("footer"),
                    "toc-update" => menu_action = Some("toc-update"),
                    "abnt" => menu_action = Some("abnt"),
                    "new-abnt" => menu_action = Some("new-abnt"),
                    "role-0" => menu_action = Some("role-0"),
                    "role-1" => menu_action = Some("role-1"),
                    "role-2" => menu_action = Some("role-2"),
                    "role-3" => menu_action = Some("role-3"),
                    "role-4" => menu_action = Some("role-4"),
                    "role-5" => menu_action = Some("role-5"),
                    "header-footer" => menu_action = Some("header-footer"),
                    "page-number" => menu_action = Some("page-number"),
                    "zoom-50" => menu_action = Some("zoom-50"),
                    "zoom-in" => menu_action = Some("zoom-in"),
                    "zoom-out" => menu_action = Some("zoom-out"),
                    "zoom-75" => menu_action = Some("zoom-75"),
                    "zoom-100" => menu_action = Some("zoom-100"),
                    "zoom-125" => menu_action = Some("zoom-125"),
                    "zoom-150" => menu_action = Some("zoom-150"),
                    "zoom-200" => menu_action = Some("zoom-200"),
                    "to-plain" => menu_action = Some("to-plain"),
                    "to-rich" => menu_action = Some("to-rich"),
                    "strike" | "baseline" | "superscript" | "subscript" | "hl-none" | "hl-0" | "hl-1" | "hl-2" | "hl-3" | "hl-4" => {
                        let a: &'static str = match a.as_str() {
                            "strike" => "strike",
                            "baseline" => "baseline",
                            "superscript" => "superscript",
                            "subscript" => "subscript",
                            "hl-none" => "hl-none",
                            "hl-0" => "hl-0",
                            "hl-1" => "hl-1",
                            "hl-2" => "hl-2",
                            "hl-3" => "hl-3",
                            _ => "hl-4",
                        };
                        menu_action = Some(a);
                    }
                    "replace-all" => self.replace_all(),
                    a if a.starts_with("md-") && self.md.is_some() && self.md_table_action(a) => {}
                    a if a.starts_with("md-") && self.md.is_some() => self.md_insert(a),
                    "md-view-source" | "md-view-split" | "md-view-preview" => {}
                    "export-html" => menu_action = Some("export-html"),
                    "export-odt" => menu_action = Some("export-odt"),
                    "export-docx" => menu_action = Some("export-docx"),
                    "layout-source" => menu_action = Some("layout-source"),
                    "layout-split" => menu_action = Some("layout-split"),
                    "layout-preview" => menu_action = Some("layout-preview"),
                    _ => {}
                }
            }
            if menu_action.is_some() {
                self.run_action(menu_action, ui);
            }
            self.run_action(action, ui);
        }

        // Como no Tiger: o ponto no botão de fechar diz que há alterações; o ícone do arquivo vai no título.
        ui.set_edited(self.doc.modified);
        ui.set_document(self.path.as_deref());
        let title = self.name();
        if title != self.last_title {
            ui.set_title(&title);
            self.last_title = title;
        }

        // Without a file: the grid of the kinds of document (and Open).
        if self.start {
            ui.set_enabled(!sheet_open);
            if let Some(k) = self.draw_start(ui) {
                self.choose_kind(k, ui);
            }
            ui.set_enabled(true);
            self.sheet(ui);
            return;
        }

        // Régua e barra de Localizar no alto; o resto é o documento.
        ui.set_enabled(!sheet_open);
        let (w, h) = (ui.c.w, ui.c.h);
        let mut top = self.tab_top;
        if self.md.is_some() {
            self.draw_md_bar(ui, top);
            top += bar::BAR_H;
        }
        if self.ruler && !self.plain {
            self.draw_format_bar(ui, top);
            top += bar::BAR_H;
            self.draw_ruler(ui, top, RULER_H);
            top += RULER_H;
        }
        let mut used_key = false;
        if self.find.is_some() {
            used_key = self.draw_find(ui, top);
            if self.find.is_some() {
                top += FIND_H;
            }
        }
        if used_key {
            ui.set_enabled(false);
        }
        let enabled = !sheet_open && !used_key;
        self.view.title = self.name();
        // Imagens arrastadas para dentro do documento: entram onde caíram.
        if enabled && !self.plain {
            if let Some((paths, pt)) = ui.take_drop() {
                let imgs: Vec<PathBuf> = paths.into_iter().filter(|p| glove_ui::image::format_of(p).is_some()).collect();
                if !imgs.is_empty() {
                    let pos = self.view.pos_at_screen(&self.doc, &self.fb, pt);
                    self.doc.set_cursor(pos, false);
                    if let Err(e) = self.insert_images(&imgs) {
                        self.sheet = Sheet::Error(e);
                    }
                }
            }
        }
        let area = Rect::new(0.0, top, w, h - top - bar::STATUS_H);
        match self.md.as_ref().map(|m| m.layout) {
            None => {
                self.view.ui(ui, &mut self.doc, &self.fb, area, enabled);
                // Right click on the document: cut, copy, paste.
                if enabled && ui.right_clicked(area) {
                    let at = ui.pointer();
                    let pos = self.view.pos_at_screen(&self.doc, &self.fb, at);
                    Self::click_keeps_selection(&mut self.doc, pos);
                    ui.context_menu(at, &Self::edit_items(self.doc.has_selection()));
                }
            }
            Some(layout) => {
                // The source (left, or the whole window) and the preview (right, or whole).
                let half = (w / 2.0).round();
                let (src, pre) = match layout {
                    md::Layout::Source => (Some(area), None),
                    md::Layout::Split => (Some(Rect::new(0.0, top, half - 1.0, area.h)), Some(Rect::new(half, top, w - half, area.h))),
                    md::Layout::Preview => (None, Some(area)),
                };
                // Who has the keyboard: the side clicked (the only one shown, if one).
                if let Some(m) = self.md.as_mut() {
                    match (src, pre) {
                        (Some(_), None) => m.visual = false,
                        (None, Some(_)) => m.visual = true,
                        (Some(s), Some(p)) => {
                            if ui.mouse_pressed() || ui.right_clicked(p) || ui.right_clicked(s) {
                                let at = ui.pointer();
                                if p.contains(at) {
                                    m.visual = true;
                                } else if s.contains(at) {
                                    m.visual = false;
                                }
                            }
                        }
                        (None, None) => {}
                    }
                }
                let visual = self.md.as_ref().is_some_and(|m| m.visual);
                if let Some(r) = src {
                    self.view.ui(ui, &mut self.doc, &self.fb, r, enabled && !visual);
                    // Right click on the source: the elements to insert.
                    if enabled && !visual && ui.right_clicked(r) {
                        let at = ui.pointer();
                        // The cursor goes where it was clicked (unless on the selection: then
                        // the elements go around it).
                        let pos = self.view.pos_at_screen(&self.doc, &self.fb, at);
                        Self::click_keeps_selection(&mut self.doc, pos);
                        let mut items = Self::edit_items(self.doc.has_selection());
                        items.push(MenuItem::Separator);
                        items.extend(Self::md_items());
                        ui.context_menu(at, &items);
                    }
                }
                if let Some(r) = pre {
                    self.md_preview();
                    if src.is_some() {
                        let line = if ui.theme.dark { rgba(70, 70, 76, 255) } else { rgba(200, 200, 206, 255) };
                        ui.c.fill_rect(r.x - 1.0, r.y, 1.0, r.h, &solid(line));
                    }
                    let fb = self.fb.clone();
                    let zoom = self.view.zoom;
                    if let Some(m) = self.md.as_mut() {
                        // The zoom of the status bar is for both sides.
                        m.preview.zoom = zoom;
                        // Backspace at the start of a styled line: its mark comes back as text.
                        if enabled && visual && ui.keys().iter().any(|k| k.key == glove_ui::ui::Key::Backspace && !k.combo.contains("Ctrl") && !k.combo.contains("Alt")) {
                            md::backspace_mark(&mut m.pdoc);
                        }
                        // Written in as in Notion when it has the keyboard.
                        m.preview.enter_next_row = true;
                        m.preview.ui(ui, &mut m.pdoc, &fb, r, enabled && visual);
                        // Ctrl + wheel or the pinch zoomed the preview: the status bar follows.
                        if (m.preview.zoom - zoom).abs() > 1e-4 {
                            self.view.zoom = m.preview.zoom;
                        }
                        // A click on a checkbox marks it.
                        if enabled && visual && ui.mouse_pressed() && r.contains(ui.pointer()) {
                            let pos = m.preview.pos_at_screen(&m.pdoc, &fb, ui.pointer());
                            md::toggle_box(&mut m.pdoc, pos);
                        }
                        if enabled && visual && ui.right_clicked(r) {
                            let at = ui.pointer();
                            let pos = m.preview.pos_at_screen(&m.pdoc, &fb, at);
                            Self::click_keeps_selection(&mut m.pdoc, pos);
                            // Cut, copy and paste first; over a table, adding and taking out
                            // rows and columns next.
                            let mut items = Self::edit_items(m.pdoc.has_selection());
                            items.push(MenuItem::Separator);
                            if m.pdoc.paras.get(m.pdoc.cursor.p).is_some_and(|p| p.style.cell.is_some()) {
                                items.extend([
                                    MenuItem::new("md-row-above", tr!("Inserir Linha Acima"), ""),
                                    MenuItem::new("md-row-below", tr!("Inserir Linha Abaixo"), ""),
                                    MenuItem::new("md-col-left", tr!("Inserir Coluna à Esquerda"), ""),
                                    MenuItem::new("md-col-right", tr!("Inserir Coluna à Direita"), ""),
                                    MenuItem::Separator,
                                    MenuItem::new("md-row-del", tr!("Apagar Linha"), ""),
                                    MenuItem::new("md-col-del", tr!("Apagar Coluna"), ""),
                                    MenuItem::Separator,
                                ]);
                            }
                            items.extend(Self::md_items());
                            ui.context_menu(at, &items);
                        }
                        // The buttons of a table under the mouse: + at the sides of a column
                        // (above the head) and + under the last row.
                        if enabled && visual {
                            Self::table_buttons(ui, &mut m.preview, &mut m.pdoc, r);
                        }
                        // The line of the cursor raw, the others rendered (every frame: moving
                        // the cursor changes it too); what was written goes to the source.
                        md::live_preview(&mut m.pdoc, enabled && visual);
                        if m.pdoc.version != m.pver {
                            let text = md::to_markdown(&m.pdoc);
                            if text != self.doc.plain_text() {
                                self.doc = md::source_doc(&text);
                                self.doc.modified = true;
                            }
                            m.built = self.doc.version;
                            m.pver = m.pdoc.version;
                        }
                    }
                }
            }
        }
        self.draw_status_bar(ui, h - bar::STATUS_H);
        // Sumário pedido: agora a paginação está pronta.
        if let Some(update) = self.pending_toc.take() {
            abnt::toc(&mut self.doc, &self.view, update);
            self.view.reveal = true;
        }
        // Clique duplo no alto ou embaixo de uma folha: o número de página (se está ali, na
        // terça parte clicada), senão o cabeçalho ou o rodapé.
        if let Some((top, slot)) = self.view.edit_hf.take() {
            let pn = &self.doc.page_num;
            if pn.on && pn.top == top && pn.align as usize == slot {
                self.sheet = Sheet::PageNum(notes::PageNumSheet::new(pn));
            } else {
                self.open_hf(!top);
            }
        }
        if std::mem::take(&mut self.view.edit_toc) {
            self.sheet = Sheet::Toc(notes::TocSheet { toc: self.doc.toc.clone(), existed: true });
        }
        // Clique duplo numa marca de nota: abre a nota para editar.
        if let Some(id) = self.view.edit_note.take() {
            let text = self.doc.note_text(id).unwrap_or("").to_string();
            self.sheet = Sheet::Note(notes::NoteSheet { buf: glove_ui::TextBuffer::new(text), id: Some(id) });
        }
        ui.set_enabled(!sheet_open);
        // Painéis de Fontes e Cores: mostram o da seleção e mudam só o que se mexeu.
        if self.fonts.open || self.colors.open {
            self.sync_panels();
        }
        // Por cima de tudo: o clique dentro dos painéis não atravessa.
        ui.unreserved(|ui| self.panels(ui));
        self.sheet(ui);
    }

    /// O que aparece acima do documento (barra de formatação, régua, abas): se não
    /// mudou durante o quadro, o quadro já saiu certo e não precisa da segunda passada.
    /// None = não dá para garantir (Localizar aberto, folha aberta).
    fn chrome_sig(&self) -> Option<String> {
        if self.find.is_some() || !matches!(self.sheet, Sheet::None) || self.start || self.md.is_some() {
            return None;
        }
        let d = &self.doc;
        let st = (
            view::common(d, |s| s.family.clone()),
            view::common(d, |s| s.size.to_bits()),
            view::common(d, |s| (s.bold, s.italic, s.underline, s.strike)),
            view::common(d, |s| s.color),
            view::common(d, |s| s.highlight),
        );
        Some(format!("{st:?}|{:?}|{}{}{}{}|{}|{}", view::para_style(d), self.ruler, self.plain, self.fonts.open, self.colors.open, d.modified, self.name()))
    }

    /// Painéis de Fontes e Cores (aplicam na seleção na hora).
    fn panels(&mut self, ui: &mut Ui) {
        let (fam0, size0) = (self.fonts.family.clone(), self.fonts.size);
        if ui.font_panel(&mut self.fonts) {
            let (family, size) = (self.fonts.family.clone(), self.fonts.size);
            if family != fam0 && !family.is_empty() {
                self.doc.set_char_style(&|s| s.family = family.clone());
            }
            if (size - size0).abs() > 0.01 {
                self.doc.set_char_style(&|s| s.size = size);
            }
            self.panel_sync = Some((self.doc.cursor, self.doc.anchor, self.doc.version));
        }
        if ui.color_panel(&mut self.colors) {
            let (r, g, b) = self.colors.rgb;
            let c = [r, g, b, 255];
            match self.color_target {
                ColorTarget::Text => self.doc.set_char_style(&|s| s.color = c),
                ColorTarget::Highlight => self.doc.set_char_style(&|s| s.highlight = Some(c)),
            }
            self.panel_sync = Some((self.doc.cursor, self.doc.anchor, self.doc.version));
        }
    }

    fn menus(&self, tabs: usize) -> Vec<Menu> {
        let align = view::para_style(&self.doc).align;
        let role = view::para_style(&self.doc).role;
        let list = view::para_style(&self.doc).list;
        let in_table = table::in_table(&self.doc);
        let on = |f: fn(&CharStyle) -> bool| view::common(&self.doc, f) == Some(true);
        let script = view::common(&self.doc, |s| s.script);
        let hl = view::common(&self.doc, |s| s.highlight);
        let sel = self.doc.has_selection();
        let mut menus = vec![
            Menu::new(
                tr!("Arquivo"),
                vec![
                    MenuItem::new("new", tr!("Novo"), "Ctrl+N"),
                    MenuItem::new("new-tab", tr!("Nova aba"), "Ctrl+Shift+T"),
                    MenuItem::new("new-abnt", tr!("Novo com Modelo ABNT"), ""),
                    MenuItem::new("open", tr!("Abrir…"), "Ctrl+O"),
                    MenuItem::Separator,
                    MenuItem::new("next-tab", tr!("Próxima aba"), "Ctrl+Page_Down").enabled(tabs > 1),
                    MenuItem::new("prev-tab", tr!("Aba anterior"), "Ctrl+Page_Up").enabled(tabs > 1),
                    MenuItem::Separator,
                    MenuItem::new("close", if tabs > 1 { tr!("Fechar aba") } else { tr!("Fechar") }, "Ctrl+W"),
                    MenuItem::new("save", tr!("Salvar"), "Ctrl+S"),
                    MenuItem::new("save-as", tr!("Salvar como…"), "Ctrl+Shift+S"),
                    MenuItem::Separator,
                    MenuItem::new("page-setup", tr!("Configurar Página…"), "Ctrl+Shift+P").enabled(!self.plain),
                    MenuItem::Separator,
                    MenuItem::new("export-pdf", tr!("Exportar como PDF…"), "").enabled(!self.plain || self.md.is_some()),
                    MenuItem::new("export-html", tr!("Exportar como HTML…"), "").enabled(!self.plain || self.md.is_some()),
                    MenuItem::new("export-odt", tr!("Exportar como OpenDocument…"), "").enabled(self.md.is_some()),
                    MenuItem::new("export-docx", tr!("Exportar como Word…"), "").enabled(self.md.is_some()),
                    MenuItem::new("print", tr!("Imprimir…"), "Ctrl+P"),
                ],
            ),
            Menu::new(
                tr!("Editar"),
                vec![
                    MenuItem::new("undo", tr!("Desfazer"), "Ctrl+Z").enabled(self.doc.can_undo()),
                    MenuItem::new("redo", tr!("Refazer"), "Ctrl+Shift+Z").enabled(self.doc.can_redo()),
                    MenuItem::Separator,
                    MenuItem::new("cut", tr!("Recortar"), "Ctrl+X").enabled(sel),
                    MenuItem::new("copy", tr!("Copiar"), "Ctrl+C").enabled(sel),
                    MenuItem::new("paste", tr!("Colar"), "Ctrl+V"),
                    MenuItem::new("delete", tr!("Apagar"), "").enabled(sel),
                    MenuItem::Separator,
                    MenuItem::new("select-all", tr!("Selecionar tudo"), "Ctrl+A"),
                    MenuItem::Separator,
                    MenuItem::submenu(
                        tr!("Localizar"),
                        vec![
                            MenuItem::new("find", tr!("Localizar…"), "Ctrl+F"),
                            MenuItem::new("find-next", tr!("Localizar Próximo"), "Ctrl+G"),
                            MenuItem::new("find-prev", tr!("Localizar Anterior"), "Ctrl+Shift+G"),
                            MenuItem::new("use-selection", tr!("Usar Seleção para Localizar"), "Ctrl+E").enabled(sel),
                            MenuItem::Separator,
                            MenuItem::new("replace-all", tr!("Substituir Tudo"), "").enabled(self.find.is_some()),
                        ],
                    ),
                ],
            ),
            Menu::new(
                tr!("Formatar"),
                vec![
                    MenuItem::submenu(
                        tr!("Fonte"),
                        vec![
                            MenuItem::new("fonts", if self.fonts.open { tr!("Ocultar Fontes") } else { tr!("Mostrar Fontes") }, "Ctrl+T"),
                            MenuItem::Separator,
                            MenuItem::new("bold", tr!("Negrito"), "Ctrl+B").checked(on(|s| s.bold)),
                            MenuItem::new("italic", tr!("Itálico"), "Ctrl+I").checked(on(|s| s.italic)),
                            MenuItem::new("underline", tr!("Sublinhado"), "Ctrl+U").checked(on(|s| s.underline)),
                            MenuItem::new("strike", tr!("Tachado"), "").checked(on(|s| s.strike)),
                            MenuItem::Separator,
                            MenuItem::new("bigger", tr!("Maior"), "Ctrl+equal"),
                            MenuItem::new("smaller", tr!("Menor"), "Ctrl+minus"),
                            MenuItem::new("font-reset", tr!("Tamanho Normal"), ""),
                            MenuItem::Separator,
                            MenuItem::submenu(
                                tr!("Linha de Base"),
                                vec![
                                    MenuItem::new("baseline", tr!("Normal"), "").checked(script == Some(0)),
                                    MenuItem::new("superscript", tr!("Sobrescrito"), "").checked(script == Some(1)),
                                    MenuItem::new("subscript", tr!("Subscrito"), "").checked(script == Some(-1)),
                                ],
                            ),
                            MenuItem::Separator,
                            MenuItem::new("colors", if self.colors.open { tr!("Ocultar Cores") } else { tr!("Mostrar Cores") }, "Ctrl+Shift+C"),
                            MenuItem::submenu(tr!("Marca-texto"), {
                                let mut v: Vec<MenuItem> = bar::HIGHLIGHTS.iter().enumerate().map(|(i, (n, c))| MenuItem::new(&format!("hl-{i}"), &tr_dyn(n), "").checked(hl == Some(Some(*c)))).collect();
                                v.push(MenuItem::Separator);
                                v.push(MenuItem::new("hl-none", tr!("Sem Marca-texto"), "").checked(hl == Some(None)));
                                v
                            }),
                        ],
                    ),
                    MenuItem::submenu(
                        tr!("Texto"),
                        vec![
                            MenuItem::new("align-left", tr!("Alinhar à Esquerda"), "Ctrl+Shift+L").checked(align == Align::Left),
                            MenuItem::new("align-center", tr!("Centralizar"), "Ctrl+Shift+E").checked(align == Align::Center),
                            MenuItem::new("align-justify", tr!("Justificar"), "Ctrl+Shift+J").checked(align == Align::Justify),
                            MenuItem::new("align-right", tr!("Alinhar à Direita"), "Ctrl+Shift+R").checked(align == Align::Right),
                            MenuItem::Separator,
                            MenuItem::new("spacing", tr!("Espaçamento…"), ""),
                        ],
                    ),
                    MenuItem::submenu(tr!("Estilo"), rich::Role::MENU.iter().enumerate().map(|(i, r)| MenuItem::new(&format!("role-{i}"), &tr_dyn(r.name()), "").checked(role == *r)).collect()),
                    MenuItem::submenu(
                        tr!("Lista"),
                        vec![
                            MenuItem::new("list-none", tr!("Sem Lista"), "").checked(list.is_none()),
                            MenuItem::new("list-bullet", tr!("Marcadores"), "").checked(list.is_some_and(|l| !l.numbered)),
                            MenuItem::new("list-number", tr!("Numerada"), "").checked(list.is_some_and(|l| l.numbered)),
                        ],
                    ),
                    MenuItem::submenu(
                        tr!("Tabela"),
                        vec![
                            MenuItem::new("row-above", tr!("Inserir Linha Acima"), "").enabled(in_table),
                            MenuItem::new("row-below", tr!("Inserir Linha Abaixo"), "").enabled(in_table),
                            MenuItem::new("col-left", tr!("Inserir Coluna à Esquerda"), "").enabled(in_table),
                            MenuItem::new("col-right", tr!("Inserir Coluna à Direita"), "").enabled(in_table),
                            MenuItem::Separator,
                            MenuItem::new("row-del", tr!("Apagar Linha"), "").enabled(in_table),
                            MenuItem::new("col-del", tr!("Apagar Coluna"), "").enabled(in_table),
                            MenuItem::Separator,
                            MenuItem::new("cells-merge", tr!("Juntar Células"), "").enabled(in_table && sel),
                            MenuItem::new("cells-split", tr!("Separar Células"), "").enabled(in_table && self.doc.paras[self.doc.cursor.p].style.cell.is_some_and(|c| c.span > 1)),
                            MenuItem::Separator,
                            MenuItem::new("table-borders", tr!("Bordas"), "").checked(in_table && table::borders(&self.doc)).enabled(in_table),
                            MenuItem::new("table-equal", tr!("Colunas da Mesma Largura"), "").enabled(in_table),
                        ],
                    ),
                    MenuItem::new("abnt", tr!("Aplicar Formatação ABNT"), "").enabled(!self.plain),
                    MenuItem::Separator,
                    if self.plain { MenuItem::new("to-rich", tr!("Converter em Texto Rico"), "") } else { MenuItem::new("to-plain", tr!("Converter em Texto Simples"), "") },
                    MenuItem::new("ruler", if self.ruler { tr!("Ocultar Régua") } else { tr!("Mostrar Régua") }, "Ctrl+R").enabled(!self.plain),
                ],
            ),
            Menu::new(
                tr!("Inserir"),
                vec![
                    MenuItem::new("page-break", tr!("Quebra de Página"), "Ctrl+Return").enabled(!self.plain),
                    MenuItem::Separator,
                    // Elementos da folha: marcados quando existem; escolher abre a janela
                    // deles (de pôr, configurar ou tirar). Duplo clique neles também.
                    MenuItem::new("header", tr!("Cabeçalho…"), "").enabled(!self.plain).checked(!self.doc.header.is_empty()),
                    MenuItem::new("footer", tr!("Rodapé…"), "").enabled(!self.plain).checked(!self.doc.footer.is_empty()),
                    MenuItem::new("page-number", tr!("Número de Página…"), "").enabled(!self.plain).checked(self.doc.page_num.on),
                    MenuItem::new("toc-options", tr!("Sumário…"), "").enabled(!self.plain).checked(abnt::has_toc(&self.doc)),
                    MenuItem::Separator,
                    MenuItem::new("footnote", tr!("Nota de Rodapé…"), "Ctrl+Alt+N").enabled(!self.plain),
                    MenuItem::new("table", tr!("Tabela…"), "").enabled(!self.plain),
                    MenuItem::new("image", tr!("Imagem…"), "").enabled(!self.plain),
                    MenuItem::Separator,
                    MenuItem::new("toc-update", tr!("Atualizar Sumário"), "").enabled(!self.plain && abnt::has_toc(&self.doc)),
                ],
            ),
            Menu::new(
                tr!("Visualizar"),
                vec![
                    MenuItem::new("layout-source", tr!("Só o Código"), "Ctrl+Alt+1").checked(self.md.as_ref().is_some_and(|m| m.layout == md::Layout::Source)).enabled(self.md.is_some()),
                    MenuItem::new("layout-split", tr!("Código e Visualização"), "Ctrl+Alt+2").checked(self.md.as_ref().is_some_and(|m| m.layout == md::Layout::Split)).enabled(self.md.is_some()),
                    MenuItem::new("layout-preview", tr!("Só a Visualização"), "Ctrl+Alt+3").checked(self.md.as_ref().is_some_and(|m| m.layout == md::Layout::Preview)).enabled(self.md.is_some()),
                    MenuItem::Separator,
                    MenuItem::new("page-mode", tr!("Modo Página"), "Ctrl+Shift+W").checked(self.view.page_mode).enabled(self.md.is_none()),
                    MenuItem::submenu(
                        tr!("Zoom"),
                        vec![
                            MenuItem::new("zoom-in", tr!("Aumentar Zoom"), "Ctrl+Shift+period"),
                            MenuItem::new("zoom-out", tr!("Diminuir Zoom"), "Ctrl+Shift+comma"),
                            MenuItem::new("zoom-100", tr!("Tamanho Real"), "Ctrl+0"),
                            MenuItem::Separator,
                            MenuItem::new("zoom-50", "50%", "").checked(!self.view.fit_width && (self.view.zoom - 0.5).abs() < 0.01),
                            MenuItem::new("zoom-75", "75%", "").checked(!self.view.fit_width && (self.view.zoom - 0.75).abs() < 0.01),
                            MenuItem::new("zoom-100", "100%", "").checked(!self.view.fit_width && (self.view.zoom - 1.0).abs() < 0.01),
                            MenuItem::new("zoom-125", "125%", "").checked(!self.view.fit_width && (self.view.zoom - 1.25).abs() < 0.01),
                            MenuItem::new("zoom-150", "150%", "").checked(!self.view.fit_width && (self.view.zoom - 1.5).abs() < 0.01),
                            MenuItem::new("zoom-200", "200%", "").checked(!self.view.fit_width && (self.view.zoom - 2.0).abs() < 0.01),
                            MenuItem::Separator,
                            MenuItem::new("zoom-fit", tr!("Ajustar à Largura"), "").checked(self.view.fit_width).enabled(self.view.page_mode),
                        ],
                    ),
                ],
            ),
        ];
        // The Markdown mode: Insert puts the Markdown (the elements of the right click).
        if self.md.is_some() {
            if let Some(i) = menus.iter().position(|m| m.title == tr!("Inserir")) {
                menus[i] = Menu::new(tr!("Inserir"), Self::md_items());
            }
        }
        menus
    }

}

/// A janela do Editor: um ou mais documentos em abas.
struct Tabs {
    docs: Vec<Editor>,
    cur: usize,
    fb: Rc<FontBook>,
}

impl Tabs {
    fn close_tab(&mut self, i: usize) {
        self.docs.remove(i);
        if self.cur >= self.docs.len() || self.cur > i {
            self.cur = self.cur.saturating_sub(1).min(self.docs.len() - 1);
        }
    }
}

impl App for Tabs {
    fn ui(&mut self, ui: &mut Ui) {
        self.frame(ui);
        // The first frame after opening a document: how long until it was on screen.
        if let Some(t) = OPENING.with(|o| o.take()) {
            eprintln!("glove-edit: on screen {:.0} ms after opening began", t.elapsed().as_secs_f64() * 1000.0);
        }
    }

    fn menus(&self) -> Vec<Menu> {
        self.docs[self.cur.min(self.docs.len() - 1)].menus(self.docs.len())
    }

    fn close_requested(&mut self) -> bool {
        // A primeira aba com alterações pergunta; as outras esperam a próxima vez.
        match self.docs.iter().position(|d| d.doc.modified) {
            Some(i) => {
                self.cur = i;
                self.docs[i].sheet = Sheet::AskSave;
                false
            }
            None => true,
        }
    }
}

impl Tabs {
    fn frame(&mut self, ui: &mut Ui) {
        let n = self.docs.len();
        let sheet_open = !matches!(self.docs[self.cur].sheet, Sheet::None);
        if !sheet_open {
            for k in ui.keys().to_vec() {
                match k.combo.as_str() {
                    "Ctrl+Shift+T" => {
                        self.docs.push(Editor::new(None, self.fb.clone()));
                        self.cur = self.docs.len() - 1;
                    }
                    "Ctrl+Page_Down" | "Ctrl+Next" => self.cur = (self.cur + 1) % n,
                    "Ctrl+Page_Up" | "Ctrl+Prior" => self.cur = (self.cur + n - 1) % n,
                    _ => {}
                }
            }
        }
        self.cur = self.cur.min(self.docs.len() - 1);
        let w = ui.c.w;
        let top = if self.docs.len() > 1 { glove_ui::TAB_STRIP_H } else { 0.0 };
        if top > 0.0 {
            let titles: Vec<String> = self.docs.iter().map(|d| if d.doc.modified { format!("{} •", d.name()) } else { d.name() }).collect();
            ui.set_enabled(!sheet_open);
            match ui.tab_strip(Rect::new(0.0, 0.0, w, top), &titles, self.cur) {
                Some(glove_ui::TabAction::Select(i)) => self.cur = i,
                Some(glove_ui::TabAction::Close(i)) => {
                    // Com alterações: pergunta na aba dela antes de fechar.
                    if self.docs[i].doc.modified {
                        self.cur = i;
                        self.docs[i].sheet = Sheet::AskSave;
                    } else {
                        self.close_tab(i);
                    }
                }
                Some(glove_ui::TabAction::New) => {
                    self.docs.push(Editor::new(None, self.fb.clone()));
                    self.cur = self.docs.len() - 1;
                }
                None => {}
            }
            ui.set_enabled(true);
        }
        let cur = self.cur;
        self.docs[cur].tab_top = top;
        let before = (self.docs.len(), self.docs[cur].chrome_sig());
        self.docs[cur].ui(ui);
        // Digitar só muda o documento (desenhado depois da barra e da régua): se o que
        // fica acima dele não mudou, o quadro já está certo (sem a segunda passada).
        if self.cur == cur && before.1.is_some() && self.docs.get(cur).is_some_and(|d| (self.docs.len(), d.chrome_sig()) == before) {
            ui.settled();
        }
        // "Fechar" num documento com outras abas: fecha só a aba.
        if ui.close && self.docs.len() > 1 {
            ui.close = false;
            self.close_tab(cur);
            ui.redraw = true;
        }
        if let Some(p) = self.docs.get_mut(cur).and_then(|d| d.open_in_tab.take()) {
            self.docs.push(Editor::new(Some(p), self.fb.clone()));
            self.cur = self.docs.len() - 1;
            ui.redraw = true;
        }
    }
}

/// Starts a helper (another app, a tool) and waits for it in a thread: a helper nobody
/// waits for stays as a zombie process until this app closes.
fn spawn_reaped(cmd: &mut std::process::Command) {
    if let Ok(mut child) = cmd.spawn() {
        std::thread::spawn(move || child.wait());
    }
}

pub fn main() {
    // The Glove Writer in "Open With" for the types of this version.
    glove_config::register_file_apps_here();
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let flag = args.first().and_then(|a| a.to_str()).filter(|a| a.starts_with("--")).map(str::to_string);
    // `--new rich|md|odt|docx`: a new document of that kind (the start grid opens it so).
    let kind = (flag.as_deref() == Some("--new")).then(|| args.get(1).and_then(|a| a.to_str()).unwrap_or("rich").to_string());
    let path = args.first().filter(|_| flag.is_none()).map(PathBuf::from);
    let fb = Rc::new(FontBook::new());
    let mut ed = Editor::new(path, fb.clone());
    if flag.as_deref() == Some("--abnt") {
        ed.doc = abnt::new_doc();
        ed.view.page_mode = true;
        ed.start = false;
    }
    if let Some(k) = kind {
        ed.become_kind(&format!("kind-{k}"));
    }
    let title = ed.name();
    let opts = WindowOptions { title, app_id: "glove.TextEditor".into(), size: (760, 620), fixed: false, min_size: None };
    if let Err(e) = run(opts, Tabs { docs: vec![ed], cur: 0, fb }) {
        eprintln!("glove-edit: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::find_all;

    /// The menus reach the global bar through the `App` trait: an inherent `menus` beside it
    /// would leave the bar empty (as in 0.15.58).
    #[test]
    fn the_menus_go_through_the_app_trait() {
        use glove_ui::App;
        let fb = std::rc::Rc::new(super::FontBook::new());
        let tabs = super::Tabs { docs: vec![super::Editor::new(None, fb.clone())], cur: 0, fb };
        let menus = App::menus(&tabs);
        assert!(menus.len() >= 5, "{} menus", menus.len());
    }

    #[test]
    fn localizar() {
        assert_eq!(find_all("Ação ação AÇÃO", "ação", false), [(0, 6), (7, 13), (14, 20)]);
        assert_eq!(find_all("Ação ação AÇÃO", "ação", true), [(7, 13)]);
        assert_eq!(find_all("aaaa", "aa", false), [(0, 2), (2, 4)]);
        assert!(find_all("abc", "", false).is_empty());
    }
}
