//! Correio (como o Mail do Tiger): caixas à esquerda, mensagens em cima e a
//! mensagem aberta embaixo; Nova Mensagem, Responder e Encaminhar abrem
//! janelas de escrever. IMAP para ler e SMTP para enviar, com TLS.

use glove_config::tr;
mod imap;
mod mime;
mod net;
mod smtp;
mod store;
mod web;
mod worker;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use glove_ui::{
    paint::{draw::*, icons, icons::Icon, Color},
    run, AlertKind, App, Choice, Column, FileBrowser, Menu, MenuItem, Rect, TableRow, TableState, TableStyle, TextBuffer, Ui, WindowOptions, SEARCH_H,
};
use glove_ui::ui::{Cursor, Key};
use net::Security;
use store::{Account, Row};
use worker::{Cmd, Shared};

const TOOL_H: f32 = 58.0;
const SIDE_W: f32 = 180.0;
const FOOT_H: f32 = 22.0;
const ACCOUNTS_WIN: u32 = 1000;
/// The windows that show one message each start here.
const READER_WIN: u32 = 2000;

/// A message being read: how far down it is and its lines for the width.
#[derive(Default)]
struct ReadState {
    scroll: f32,
    cache: Option<(u32, i32, Vec<String>)>,
    /// The HTML of the message ready for the engine (the `cid:` images inside) and
    /// whether it asks for things from outside.
    html: Option<(u32, std::rc::Rc<String>, bool)>,
    /// The person let the images from outside come (this message only).
    remote: Option<u32>,
}
/// Busca automática de mensagens novas.
const AUTO_CHECK: Duration = Duration::from_secs(300);

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn downloads() -> PathBuf {
    let out = std::process::Command::new("xdg-user-dir").arg("DOWNLOAD").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let p = PathBuf::from(out);
    if p.is_dir() && p != home { p } else { home.join("Downloads") }
}

fn size_text(n: usize) -> String {
    if n < 1024 {
        tr!("{} B", n)
    } else if n < 1024 * 1024 {
        tr!("{} KB", n / 1024)
    } else {
        format!("{:.1} MB", n as f64 / 1048576.0).replace('.', glove_config::virgula())
    }
}

/// Quebra em linhas que caibam (palavras longas demais são cortadas).
fn wrap(ui: &Ui, text: &str, px: f32, max: f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let try_line = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if ui.text_width(&try_line, px, false) <= max {
                line = try_line;
                continue;
            }
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            // A palavra sozinha não cabe: corta por caracteres.
            let mut cur = String::new();
            for c in word.chars() {
                cur.push(c);
                if ui.text_width(&cur, px, false) > max && cur.chars().count() > 1 {
                    let last = cur.pop().unwrap();
                    out.push(std::mem::take(&mut cur));
                    cur.push(last);
                }
            }
            line = cur;
        }
        out.push(line);
    }
    out
}

/// Segurança pela porta (o que os servidores usam de fato).
fn sec_for(host: &str, port: u16, smtp: bool) -> Security {
    let local = host == "localhost" || host == "127.0.0.1" || host == "::1";
    match (smtp, port) {
        (false, 993) | (true, 465) => Security::Tls,
        (true, 587) | (true, 25) if !local => Security::StartTls,
        _ if local => Security::Plain,
        (false, _) => Security::Tls,
        (true, _) => Security::StartTls,
    }
}

struct Compose {
    acct: usize,
    to: String,
    cc: String,
    subject: String,
    body: TextBuffer,
    attachments: Vec<(String, Vec<u8>)>,
    reply: Option<(String, u32)>,
    in_reply_to: String,
    references: String,
    sending: bool,
    error: Option<String>,
    fb: Option<FileBrowser>,
    confirm_close: bool,
    first: bool,
}

impl Compose {
    fn blank(acct: usize) -> Self {
        Compose {
            acct,
            to: String::new(),
            cc: String::new(),
            subject: String::new(),
            body: TextBuffer::new(""),
            attachments: Vec::new(),
            reply: None,
            in_reply_to: String::new(),
            references: String::new(),
            sending: false,
            error: None,
            fb: None,
            confirm_close: false,
            first: true,
        }
    }

    fn has_content(&self) -> bool {
        !self.to.trim().is_empty() || !self.subject.trim().is_empty() || !self.body.text().trim().is_empty() || !self.attachments.is_empty()
    }
}

struct AccountForm {
    /// Conta sendo editada (None = nova).
    index: Option<usize>,
    a: Account,
    imap_port: String,
    smtp_port: String,
    /// O usuário mexeu nos servidores (não preencher mais sozinho).
    touched: bool,
    testing: bool,
    error: Option<String>,
    test_id: u32,
    /// Põe o cursor no e-mail ao abrir (uma vez só).
    focus: bool,
}

impl AccountForm {
    fn new(index: Option<usize>, a: Account) -> Self {
        let touched = index.is_some();
        AccountForm { index, imap_port: a.imap_port.to_string(), smtp_port: a.smtp_port.to_string(), a, touched, testing: false, error: None, test_id: 0, focus: index.is_none() }
    }

    fn finished(&self) -> Account {
        let mut a = self.a.clone();
        a.imap_port = self.imap_port.trim().parse().unwrap_or(993);
        a.smtp_port = self.smtp_port.trim().parse().unwrap_or(587);
        a.imap_sec = sec_for(&a.imap_host, a.imap_port, false);
        a.smtp_sec = sec_for(&a.smtp_host, a.smtp_port, true);
        if a.user.trim().is_empty() {
            a.user = a.email.clone();
        }
        if a.name.trim().is_empty() {
            a.name = a.email.split('@').next().unwrap_or("").to_string();
        }
        a
    }
}

struct Correio {
    /// Imprimir (Ctrl+P) a mensagem aberta.
    print: Option<glove_ui::print::PrintSheet>,
    shared: Arc<Mutex<Shared>>,
    tx: Sender<Cmd>,
    accounts: Vec<Account>,
    selected: Option<u32>,
    table: TableState,
    search: String,
    composes: HashMap<u32, Compose>,
    next_win: u32,
    form: Option<AccountForm>,
    /// Janela de contas aberta.
    accounts_open: bool,
    /// The message under (or beside) the list.
    main_read: ReadState,
    /// Where the message shows and the share of the list.
    view: store::View,
    /// Messages open in windows of their own: the window, the message and its scroll.
    readers: HashMap<u32, (Row, ReadState)>,
    /// What those windows show (kept: the worker holds only the last one opened).
    opened: HashMap<u32, mime::Parsed>,
    next_reader: u32,
    /// The engine of the Jangada, for the HTML messages.
    web: web::Web,
    /// The divider is being dragged (saved when it is let go).
    split_moved: bool,
    last_check: Instant,
    message: Option<String>,
    message_at: Instant,
    confirm_remove: bool,
}

impl Correio {
    fn open_compose(&mut self, ui: &mut Ui, c: Compose) {
        let id = self.next_win;
        self.next_win += 1;
        let title = if c.subject.is_empty() { tr!("Nova Mensagem").to_string() } else { c.subject.clone() };
        self.composes.insert(id, c);
        ui.open_window(id, WindowOptions { title, app_id: "glove.Mail".into(), size: (620, 480), fixed: false, min_size: None });
    }

    /// Opens `row` in a window of its own (only once: an open one stays as it is).
    fn open_reader(&mut self, ui: &mut Ui, row: Row) {
        if self.readers.values().any(|(r, _)| r.uid == row.uid) {
            return;
        }
        if self.with_message(row.uid, |_| ()).is_none() {
            let _ = self.tx.send(Cmd::Read(row.uid));
        }
        let id = self.next_reader;
        self.next_reader += 1;
        let title = if row.subject.trim().is_empty() { tr!("(sem assunto)").to_string() } else { row.subject.clone() };
        self.readers.insert(id, (row, ReadState::default()));
        ui.open_window(id, WindowOptions { title, app_id: "glove.Mail".into(), size: (680, 560), fixed: false, min_size: Some((360, 240)) });
    }

    /// A window with one message.
    fn reader_window(&mut self, ui: &mut Ui, id: u32) {
        if ui.keys().iter().any(|k| k.combo == "Ctrl+W") || ui.menu_actions().iter().any(|a| a == "close") {
            ui.close = true;
        }
        let Some((row, mut st)) = self.readers.remove(&id) else { return };
        let (w, h) = (ui.c.w, ui.c.h);
        self.preview(ui, Rect::new(0.0, 0.0, w, h), Some(row.clone()), &mut st);
        self.readers.insert(id, (row, st));
    }

    fn open_accounts(&mut self, ui: &mut Ui) {
        if self.form.is_none() {
            self.form = Some(match self.accounts.first() {
                Some(a) => AccountForm::new(Some(0), a.clone()),
                None => AccountForm::new(None, Account { imap_port: 993, smtp_port: 587, ..Default::default() }),
            });
        }
        if !self.accounts_open {
            self.accounts_open = true;
            ui.open_window(ACCOUNTS_WIN, WindowOptions { title: tr!("Contas de Correio").into(), app_id: "glove.Mail".into(), size: (560, 400), fixed: true, min_size: None });
        }
    }

    fn current(&self) -> Option<(usize, String)> {
        self.shared.lock().unwrap().current.clone()
    }

    fn selected_row(&self) -> Option<Row> {
        let s = self.shared.lock().unwrap();
        self.selected.and_then(|u| s.rows.iter().find(|r| r.uid == u).cloned())
    }

    /// Responder / Responder a Todos / Encaminhar a partir da mensagem aberta.
    fn respond(&mut self, ui: &mut Ui, kind: &str) {
        let Some((acct, folder)) = self.current() else { return };
        let Some(row) = self.selected_row() else { return };
        let (text, atts) = {
            let s = self.shared.lock().unwrap();
            match &s.open {
                Some(m) if m.uid == row.uid => (m.parsed.text.clone(), m.parsed.attachments.iter().map(|a| (a.name.clone(), a.data.clone())).collect::<Vec<_>>()),
                _ => (String::new(), Vec::new()),
            }
        };
        let me = mime::address(&self.accounts[acct].email).to_lowercase();
        let mut c = Compose::blank(acct);
        let subj = row.subject.clone();
        let low = subj.to_lowercase();
        if kind == "forward" {
            c.subject = if low.starts_with("enc:") || low.starts_with("fwd:") || low.starts_with("fw:") { subj } else { tr!("Enc: {}", subj) };
            c.body = TextBuffer::new(tr!("\n\n---------- Mensagem encaminhada ----------\nDe: {}\nData: {}\nAssunto: {}\nPara: {}\n\n{}", row.from, store::long_date(row.date), row.subject, row.to, text));
            c.attachments = atts;
        } else {
            c.subject = if low.starts_with("re:") { subj } else { format!("Re: {subj}") };
            c.to = row.from.clone();
            if kind == "reply-all" {
                let others: Vec<String> = mime::split_addresses(&row.to).into_iter().chain(mime::split_addresses(&row.cc)).filter(|a| mime::address(a).to_lowercase() != me && mime::address(a).to_lowercase() != mime::address(&row.from).to_lowercase()).collect();
                c.cc = others.join(", ");
            }
            c.body = TextBuffer::new(tr!("\n\nEm {}, {} escreveu:\n{}", store::long_date(row.date), mime::display_name(&row.from), mime::quote(&text)));
            c.reply = Some((folder, row.uid));
            c.in_reply_to = row.message_id.clone();
            c.references = row.references.clone();
        }
        self.open_compose(ui, c);
    }

    fn toolbar(&mut self, ui: &mut Ui) -> Option<&'static str> {
        let w = ui.c.w;
        ui.c.brushed_metal(0.0, 0.0, w, TOOL_H, rgba(226, 226, 228, 255), rgba(190, 190, 194, 255));
        ui.c.hline(0.0, TOOL_H - 1.0, w, rgba(120, 120, 126, 255));
        let has = self.selected.is_some();
        let items: [(&str, &'static str, bool); 6] = [(tr!("Apagar"), "delete", has), (tr!("Responder"), "reply", has), (tr!("Resp. a Todos"), "reply-all", has), (tr!("Encaminhar"), "forward", has), (tr!("Nova Mensagem"), "new", !self.accounts.is_empty()), (tr!("Receber"), "get", !self.accounts.is_empty())];
        let mut act = None;
        let mut x = 12.0;
        for (label, id, on) in items {
            let bw = 76.0;
            let r = Rect::new(x, 4.0, bw, TOOL_H - 8.0);
            let hit = ui.hit(r);
            let ink = if on { rgba(40, 40, 46, 255) } else { rgba(150, 150, 156, 255) };
            if on && hit.down {
                ui.c.fill(rrect(r.x + 8.0, r.y, r.w - 16.0, 32.0, 6.0), &solid(rgba(0, 0, 0, 40)));
            }
            let (cx, cy) = (x + bw / 2.0, 20.0);
            tool_glyph(ui, id, cx, cy, ink);
            let tw = ui.text_width(label, 10.0, false);
            ui.fonts.draw(ui.c, label, cx - tw / 2.0, TOOL_H - 9.0, 10.0, false, ink);
            if on && hit.clicked {
                act = Some(id);
            }
            x += bw + 4.0;
        }
        ui.search_field_in(Rect::new(w - 200.0, (TOOL_H - SEARCH_H) / 2.0, 186.0, SEARCH_H), &mut self.search, tr!("Buscar"));
        act
    }

    fn sidebar(&mut self, ui: &mut Ui, r: Rect) {
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(rgba(231, 237, 246, 255)));
        ui.c.vline(r.x + r.w - 1.0, r.y, r.h, rgba(160, 160, 166, 255));
        let folders = self.shared.lock().unwrap().folders.clone();
        let current = self.current();
        let mut y = r.y + 8.0;
        for (ai, a) in self.accounts.iter().enumerate() {
            let head = a.name.to_uppercase();
            let head = ui.fonts.ellipsize(&head, 10.0, true, r.w - 20.0);
            ui.fonts.draw(ui.c, &head, r.x + 10.0, y + 12.0, 10.0, true, rgba(110, 120, 135, 255));
            y += 20.0;
            let list = folders.get(ai).cloned().unwrap_or_default();
            let list = if list.is_empty() { vec![imap::Folder { raw: "INBOX".into(), name: "INBOX".into(), role: "inbox".into() }] } else { list };
            for f in list {
                let row = Rect::new(r.x, y, r.w - 1.0, 20.0);
                let sel = current.as_ref() == Some(&(ai, f.raw.clone()));
                if sel {
                    ui.c.fill_rect(row.x, row.y, row.w, row.h, &vgrad(row.y, row.y + row.h, &[(0.0, rgba(110, 150, 215, 255)), (1.0, rgba(60, 105, 190, 255))]));
                }
                let icon = match f.role.as_str() {
                    "\\trash" => Icon::Trash,
                    "\\sent" | "\\drafts" => Icon::Document,
                    _ => Icon::Folder,
                };
                icons::draw_bare(ui.c, ui.fonts, icon, r.x + 14.0, y + 2.0, 16.0, None);
                let label = ui.fonts.ellipsize(&worker::folder_label(&f), 12.0, false, r.w - 50.0);
                ui.fonts.draw(ui.c, &label, r.x + 36.0, y + 15.0, 12.0, sel, if sel { Color::WHITE } else { rgba(30, 30, 34, 255) });
                if ui.hit(row).clicked && !sel {
                    self.selected = None;
                    self.table.scroll = 0.0;
                    let _ = self.tx.send(Cmd::Open(ai, f.raw.clone()));
                }
                y += 20.0;
            }
            y += 8.0;
        }
    }

    /// The parts of a message that is open: in the worker (the last one read) or kept for
    /// a window.
    fn with_message<T>(&self, uid: u32, f: impl FnOnce(&mime::Parsed) -> T) -> Option<T> {
        let s = self.shared.lock().unwrap();
        match &s.open {
            Some(m) if m.uid == uid => Some(f(&m.parsed)),
            _ => self.opened.get(&uid).map(f),
        }
    }

    /// The body of an HTML message as the engine of the Jangada draws it: the image of the
    /// whole message, scrolled here, with its links. False when it cannot (no HTML, or the
    /// engine failed): then the text shows.
    fn html_body(&mut self, ui: &mut Ui, r: Rect, row: &Row, st: &mut ReadState) -> bool {
        if st.html.as_ref().map(|h| h.0) != Some(row.uid) {
            let made = self.with_message(row.uid, |p| {
                p.html.as_ref().map(|h| {
                    let parts: Vec<(String, String, Vec<u8>)> = p.attachments.iter().filter(|a| !a.cid.is_empty()).map(|a| (a.cid.clone(), a.mime.clone(), a.data.clone())).collect();
                    let html = web::inline_cids(h, &parts);
                    let remote = web::has_remote(&html);
                    (html, remote)
                })
            });
            let Some(Some((html, remote))) = made else { return false };
            st.html = Some((row.uid, std::rc::Rc::new(html), remote));
            st.scroll = 0.0;
        }
        let Some((_, html, has_remote)) = st.html.clone() else { return false };
        let remote = st.remote == Some(row.uid);
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(Color::WHITE));
        let mut r = r;
        // Images from outside: blocked until asked for (they tell the sender you read it).
        if has_remote && !remote {
            let bar = Rect::new(r.x, r.y, r.w, 30.0);
            ui.c.fill_rect(bar.x, bar.y, bar.w, bar.h, &solid(rgba(255, 248, 214, 255)));
            ui.c.hline(bar.x, bar.y + bar.h - 1.0, bar.w, rgba(220, 205, 150, 255));
            let label = tr!("Carregar Imagens");
            // The button's own width (text + its rounded ends), kept inside the bar.
            let bw = (ui.fonts.measure(label, 13.0, false) + 32.0).ceil();
            let t = ui.fonts.ellipsize(tr!("As imagens de fora estão bloqueadas, para o remetente não saber que você abriu."), 11.0, false, bar.w - bw - 40.0);
            ui.fonts.draw(ui.c, &t, bar.x + 14.0, bar.y + 19.0, 11.0, false, rgba(90, 70, 20, 255));
            let mut load = false;
            ui.area(Rect::new(bar.x + bar.w - bw - 10.0, bar.y + 4.0, bw, 22.0), |ui| load = ui.small_button(label));
            if load {
                st.remote = Some(row.uid);
            }
            r = Rect::new(r.x, r.y + bar.h, r.w, r.h - bar.h);
        }
        let key = web::Key { uid: row.uid, width: ((r.w - 4.0) / 4.0).round() as i32 * 4, scale_x100: (ui.c.scale * 100.0).round() as i32, remote };
        let shown = match self.web.get(&key) {
            Some(x) => Some(x),
            None => {
                if self.web.failed(&key) {
                    return false;
                }
                self.web.request(key, &html);
                if !self.web.usable() {
                    return false;
                }
                // Meanwhile, the one of another width (stretched), if there is one.
                self.web.any_of(row.uid, remote)
            }
        };
        let Some(img) = shown else {
            ui.fonts.draw(ui.c, tr!("Carregando…"), r.x + 20.0, r.y + 24.0, 12.0, false, rgba(110, 110, 116, 255));
            return true;
        };
        // Points per CSS point: wider than the room, the message shrinks to fit (as on a phone).
        let fit = (r.w / img.css_w).min(1.0);
        let content_h = img.css_h * fit;
        st.scroll = (st.scroll - ui.scroll_in(r)).clamp(0.0, (content_h - r.h).max(0.0));
        let scroll = st.scroll;
        let s = ui.c.scale;
        // Image pixels per CSS point, and image pixels to screen pixels.
        let ppc = img.px_w as f32 / img.css_w;
        let k = fit * s / ppc;
        let sh = web::Rendered::strip_h() as f32;
        let (first, last) = (((scroll * ppc / fit) / sh).floor() as usize, (((scroll + r.h) * ppc / fit) / sh).ceil() as usize);
        let img2 = img.clone();
        ui.clipped(0x6d61696c, r, move |c, _| {
            c.clear(Color::WHITE);
            let paint = glove_ui::paint::tiny_skia::PixmapPaint { quality: glove_ui::paint::tiny_skia::FilterQuality::Bilinear, ..Default::default() };
            for (i, strip) in img2.strips.iter().enumerate().take(last + 1).skip(first) {
                let y = i as f32 * sh * k - scroll * s;
                c.draw_pixmap_t(strip.as_ref(), &paint, glove_ui::paint::tiny_skia::Transform::from_row(k, 0.0, 0.0, k, 0.0, y.round()));
            }
        });
        // The links: the hand over them, the address in a tip, and a click opens it.
        let resp = ui.hit(r);
        if resp.hover {
            let (px, py) = ui.pointer();
            let (cx, cy) = ((px - r.x) / fit, (py - r.y + scroll) / fit);
            if let Some((b, url)) = img.links.iter().find(|(b, _)| cx >= b[0] && cx < b[0] + b[2] && cy >= b[1] && cy < b[1] + b[3]) {
                ui.set_cursor(Cursor::Hand);
                let on = Rect::new(r.x + b[0] * fit, r.y + b[1] * fit - scroll, b[2] * fit, b[3] * fit);
                ui.tooltip(on, url);
                if resp.clicked {
                    glove_ui::links::open_url(url);
                }
            }
        }
        true
    }

    fn preview(&mut self, ui: &mut Ui, r: Rect, row: Option<Row>, st: &mut ReadState) {
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(Color::WHITE));
        let Some(row) = row else {
            let t = tr!("Nenhuma mensagem selecionada");
            let tw = ui.text_width(t, 12.0, false);
            ui.fonts.draw(ui.c, t, r.x + (r.w - tw) / 2.0, r.y + r.h / 2.0, 12.0, false, rgba(150, 150, 156, 255));
            return;
        };
        let html_shown = self.web.usable();
        let (open_ok, attachments) = match self.with_message(row.uid, |p| {
            // The images inside the HTML (`cid:`) are not attachments to save when the
            // HTML is drawn.
            let inline = |a: &mime::Attachment| html_shown && !a.cid.is_empty() && p.html.as_ref().is_some_and(|h| h.contains(&format!("cid:{}", a.cid)));
            p.attachments.iter().enumerate().filter(|(_, a)| !inline(a)).map(|(i, a)| (i, a.name.clone(), a.data.len())).collect::<Vec<_>>()
        }) {
            Some(a) => (true, a),
            None => (false, Vec::new()),
        };
        // Cabeçalho da mensagem.
        let grey = rgba(110, 110, 116, 255);
        let ink = rgba(25, 25, 30, 255);
        let mut fields = vec![(tr!("De:"), row.from.clone()), (tr!("Data:"), store::long_date(row.date)), (tr!("Para:"), row.to.clone())];
        if !row.cc.is_empty() {
            fields.push((tr!("Cc:"), row.cc.clone()));
        }
        fields.insert(1, ("Assunto:", row.subject.clone()));
        let mut y = r.y + 18.0;
        for (k, v) in &fields {
            let tw = ui.text_width(k, 11.0, true);
            ui.fonts.draw(ui.c, k, r.x + 70.0 - tw, y, 11.0, true, grey);
            let v = ui.fonts.ellipsize(v, 11.0, *k == "Assunto:", r.w - 90.0);
            ui.fonts.draw(ui.c, &v, r.x + 76.0, y, 11.0, *k == "Assunto:", ink);
            y += 16.0;
        }
        // Anexos: nome, tamanho e Salvar.
        for &(i, ref name, size) in &attachments {
            let label = format!("{name} ({})", size_text(size));
            let label = ui.fonts.ellipsize(&label, 11.0, false, r.w - 190.0);
            icons::draw_bare(ui.c, ui.fonts, Icon::Clip, r.x + 74.0, y - 11.0, 16.0, None);
            ui.fonts.draw(ui.c, &label, r.x + 94.0, y + 2.0, 11.0, false, ink);
            let mut save = false;
            ui.area(Rect::new(r.x + r.w - 90.0, y - 12.0, 80.0, 20.0), |ui| save = ui.small_button(tr!("Salvar")));
            if save {
                let att = self.with_message(row.uid, |p| p.attachments.get(i).map(|a| (a.name.clone(), a.data.clone()))).flatten();
                if let Some((name, data)) = att {
                    let dir = downloads();
                    let _ = std::fs::create_dir_all(&dir);
                    let safe: String = name.chars().map(|c| if c == '/' { '_' } else { c }).collect();
                    let mut p = dir.join(&safe);
                    let mut n = 2;
                    while p.exists() {
                        p = dir.join(format!("{n} {safe}"));
                        n += 1;
                    }
                    self.message_at = Instant::now();
                    self.message = Some(match std::fs::write(&p, data) {
                        Ok(()) => tr!("“{}” salvo em {}.", p.file_name().unwrap().to_string_lossy(), dir.display()),
                        Err(e) => tr!("Não deu para salvar: {}", e),
                    });
                }
            }
            y += 20.0;
        }
        ui.c.hline(r.x + 10.0, y - 6.0, r.w - 20.0, rgba(210, 210, 214, 255));
        let body = Rect::new(r.x, y, r.w, r.y + r.h - y);
        if !open_ok {
            ui.fonts.draw(ui.c, tr!("Carregando…"), body.x + 20.0, body.y + 24.0, 12.0, false, grey);
            return;
        }
        // HTML: drawn by the engine of the Jangada, when there is one.
        if self.web.usable() && self.html_body(ui, body, &row, st) {
            return;
        }
        let max = body.w - 36.0;
        let key = (row.uid, max as i32);
        if st.cache.as_ref().map(|c| (c.0, c.1)) != Some(key) {
            let text = self.with_message(row.uid, |p| p.text.clone()).unwrap_or_default();
            // A new message starts at the top; the same one, rewrapped, keeps its place.
            if st.cache.as_ref().map(|c| c.0) != Some(row.uid) {
                st.scroll = 0.0;
            }
            st.cache = Some((key.0, key.1, wrap(ui, &text, 12.0, max)));
        }
        let lines = &st.cache.as_ref().unwrap().2;
        let lh = 17.0;
        let total = lines.len() as f32 * lh + 30.0;
        st.scroll = (st.scroll - ui.scroll_in(body)).clamp(0.0, (total - body.h).max(0.0));
        let first = (st.scroll / lh) as usize;
        let count = (body.h / lh) as usize + 2;
        let off = st.scroll;
        let lines: Vec<String> = lines.iter().skip(first).take(count).cloned().collect();
        ui.clipped(9, body, |c, fonts| {
            c.clear(Color::WHITE);
            for (k, l) in lines.iter().enumerate() {
                let yy = 18.0 + (first + k) as f32 * lh - off;
                let quoted = l.starts_with('>');
                fonts.draw(c, l, 18.0, yy, 12.0, false, if quoted { rgba(40, 90, 170, 255) } else { rgba(25, 25, 30, 255) });
            }
        });
    }

    fn main_window(&mut self, ui: &mut Ui) {
        let (w, h) = (ui.c.w, ui.c.h);
        // Ações (menus e teclas).
        let mut acts: Vec<String> = ui.menu_actions().to_vec();
        let typing = ui.has_focus();
        for k in ui.keys() {
            match k.combo.as_str() {
                "Ctrl+N" => acts.push("new".into()),
                "Ctrl+O" => acts.push("open-window".into()),
                "Ctrl+R" => acts.push("reply".into()),
                "Ctrl+Shift+R" => acts.push("reply-all".into()),
                "Ctrl+Shift+F" => acts.push("forward".into()),
                "Ctrl+Shift+N" => acts.push("get".into()),
                "Ctrl+Shift+U" => acts.push("unread".into()),
                "Ctrl+Shift+L" => acts.push("flag".into()),
                "Ctrl+comma" | "Ctrl+," => acts.push("accounts".into()),
                "Ctrl+W" => acts.push("close".into()),
                "Ctrl+P" => acts.push("print".into()),
                _ if !typing && matches!(k.key, Key::Delete | Key::Backspace) => acts.push("delete".into()),
                _ if !typing && k.key == Key::Up => acts.push("up".into()),
                _ if !typing && k.key == Key::Down => acts.push("down".into()),
                _ if !typing && k.key == Key::Enter => acts.push("open-window".into()),
                _ => {}
            }
        }
        if let Some(a) = self.toolbar(ui) {
            acts.push(a.into());
        }
        let body_h = h - TOOL_H - FOOT_H;
        self.sidebar(ui, Rect::new(0.0, TOOL_H, SIDE_W, body_h));
        // Lista de mensagens (com a busca).
        let q = self.search.trim().to_lowercase();
        let rows: Vec<Row> = {
            let s = self.shared.lock().unwrap();
            s.rows.iter().filter(|r| q.is_empty() || r.subject.to_lowercase().contains(&q) || r.from.to_lowercase().contains(&q) || r.to.to_lowercase().contains(&q)).cloned().collect()
        };
        let lx = SIDE_W;
        let lw = w - lx;
        // List and message: one over the other, side by side, or the list alone (the
        // message in a window of its own). The divider between them moves.
        const BAR: f32 = 7.0;
        let below = self.view.reading == store::Reading::Below;
        let (list_r, bar_r, read_r) = match self.view.reading {
            store::Reading::Below => {
                let lh = (body_h * self.view.split).round().clamp(80.0, (body_h - 80.0).max(80.0));
                (Rect::new(lx, TOOL_H, lw, lh), Some(Rect::new(lx, TOOL_H + lh, lw, BAR)), Some(Rect::new(lx, TOOL_H + lh + BAR, lw, body_h - lh - BAR)))
            }
            store::Reading::Beside => {
                let lwid = (lw * self.view.split).round().clamp(240.0, (lw - 260.0).max(240.0));
                (Rect::new(lx, TOOL_H, lwid, body_h), Some(Rect::new(lx + lwid, TOOL_H, BAR, body_h)), Some(Rect::new(lx + lwid + BAR, TOOL_H, lw - lwid - BAR, body_h)))
            }
            store::Reading::Window => (Rect::new(lx, TOOL_H, lw, body_h), None, None),
        };
        let cols = [Column::new("", 0.065), Column::new(tr!("De"), 0.27), Column::new(tr!("Assunto"), 0.465), Column::new(tr!("Data"), 0.2)];
        let t = now();
        let trows: Vec<TableRow> = rows
            .iter()
            .map(|r| {
                let mark = if !r.seen { "●" } else if r.flagged { "⚑" } else if r.answered { "↩" } else { "" };
                TableRow { cells: vec![mark.into(), mime::display_name(&r.from), r.subject.clone(), store::short_date(r.date, t)], icon: r.attach.then_some(Icon::Clip), ..TableRow::default() }
            })
            .collect();
        let sel = self.selected.and_then(|u| rows.iter().position(|r| r.uid == u));
        let resp = ui.table(list_r, &cols, &trows, sel, &mut self.table, &TableStyle::default());
        let mut pick = resp.pressed.or(resp.double);
        // A double click (or Enter) opens the message in a window of its own.
        let mut open_window = resp.double.is_some();
        for a in &acts {
            let cur = sel.unwrap_or(0);
            match a.as_str() {
                "up" if !rows.is_empty() => pick = Some(cur.saturating_sub(1)),
                "down" if !rows.is_empty() => pick = Some(if sel.is_none() { 0 } else { (cur + 1).min(rows.len() - 1) }),
                "open-window" if sel.is_some() => open_window = true,
                _ => {}
            }
        }
        if let Some(i) = pick {
            if let Some(r) = rows.get(i) {
                if self.selected != Some(r.uid) {
                    self.selected = Some(r.uid);
                    let _ = self.tx.send(Cmd::Read(r.uid));
                }
            }
        }
        if open_window {
            if let Some(row) = self.selected_row() {
                self.open_reader(ui, row);
            }
        }
        // The divider: dragged, it gives more room to the list or to the message.
        if let Some(b) = bar_r {
            let grab = if below { Rect::new(b.x, b.y - 2.0, b.w, b.h + 4.0) } else { Rect::new(b.x - 2.0, b.y, b.w + 4.0, b.h) };
            let resp = ui.hit(grab);
            if resp.hover || resp.down {
                ui.set_cursor(if below { Cursor::RowResize } else { Cursor::ColResize });
            }
            if resp.down {
                let (px, py) = ui.pointer();
                let f = if below { (py - TOOL_H - BAR / 2.0) / body_h } else { (px - lx - BAR / 2.0) / lw };
                let f = f.clamp(0.15, 0.85);
                if (f - self.view.split).abs() > 0.0005 {
                    self.view.split = f;
                    self.split_moved = true;
                    ui.redraw = true;
                }
            } else if std::mem::take(&mut self.split_moved) {
                store::save_view(&self.view);
            }
            let (hi, lo, edge) = (rgba(236, 236, 238, 255), rgba(200, 200, 204, 255), rgba(150, 150, 156, 255));
            if below {
                ui.c.fill_rect(b.x, b.y, b.w, BAR - 1.0, &vgrad(b.y, b.y + BAR - 1.0, &[(0.0, hi), (1.0, lo)]));
                ui.c.hline(b.x, b.y + BAR - 1.0, b.w, edge);
            } else {
                ui.c.fill_rect(b.x, b.y, BAR, b.h, &solid(rgba(222, 222, 226, 255)));
                ui.c.fill_rect(b.x, b.y, 1.0, b.h, &solid(edge));
                ui.c.fill_rect(b.x + BAR - 1.0, b.y, 1.0, b.h, &solid(edge));
            }
            // The grip in the middle of the divider.
            let (cx, cy) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
            ui.c.fill(circle(cx, cy, 2.0), &solid(rgba(120, 120, 126, 255)));
        }
        if let Some(rr) = read_r {
            let mut st = std::mem::take(&mut self.main_read);
            let row = self.selected_row();
            self.preview(ui, rr, row, &mut st);
            self.main_read = st;
        }
        // Rodapé: contagem ou o que está acontecendo.
        let fy = h - FOOT_H;
        ui.c.fill_rect(0.0, fy, w, FOOT_H, &vgrad(fy, h, &[(0.0, rgba(236, 236, 238, 255)), (1.0, rgba(214, 214, 218, 255))]));
        ui.c.hline(0.0, fy, w, rgba(150, 150, 156, 255));
        let (busy, error, info) = {
            let mut s = self.shared.lock().unwrap();
            (s.busy.clone(), s.error.clone(), s.info.take())
        };
        if let Some(i) = info {
            self.message_at = Instant::now();
            self.message = Some(i);
        }
        if self.message.is_some() && self.message_at.elapsed() > Duration::from_secs(8) {
            self.message = None;
        }
        let unread = rows.iter().filter(|r| !r.seen).count();
        let status = if let Some(b) = &busy {
            b.clone()
        } else if let Some(e) = &error {
            e.clone()
        } else if let Some(m) = &self.message {
            m.clone()
        } else if self.accounts.is_empty() {
            tr!("Nenhuma conta. Use Correio ▸ Contas… para adicionar uma.").into()
        } else {
            format!("{} {}{}", rows.len(), if rows.len() == 1 { "mensagem" } else { "mensagens" }, if unread > 0 { format!(", {unread} não lidas") } else { String::new() })
        };
        let col = if busy.is_none() && error.is_some() { rgba(170, 40, 30, 255) } else { rgba(50, 50, 56, 255) };
        let status = ui.fonts.ellipsize(&status, 11.0, false, w - 40.0);
        let tw = ui.text_width(&status, 11.0, false);
        ui.fonts.draw(ui.c, &status, (w - tw) / 2.0, fy + 15.0, 11.0, false, col);
        if busy.is_some() {
            // Rodinha de "trabalhando".
            let ang = (Instant::now().elapsed().as_millis() as f32 + now() as f32 * 1000.0) / 120.0;
            for k in 0..8 {
                let a = (k as f32 + ang) * std::f32::consts::PI / 4.0;
                let alpha = 40 + 26 * k as u8;
                ui.c.fill(circle(SIDE_W / 2.0 - 70.0 + 9.0 + a.cos() * 5.0, fy + 11.0 + a.sin() * 5.0, 1.4), &solid(rgba(60, 60, 66, alpha)));
            }
            ui.wake_after(Duration::from_millis(120));
        }

        for a in acts {
            match a.as_str() {
                "new" if !self.accounts.is_empty() => {
                    let acct = self.current().map(|c| c.0).unwrap_or(0);
                    self.open_compose(ui, Compose::blank(acct));
                }
                "reply" | "reply-all" | "forward" => self.respond(ui, &a),
                "get" => {
                    self.message = None;
                    let _ = self.tx.send(Cmd::Refresh);
                    self.last_check = Instant::now();
                }
                "delete" => {
                    if let Some(uid) = self.selected {
                        // A próxima da lista fica selecionada.
                        let next = rows.iter().position(|r| r.uid == uid).and_then(|i| rows.get(i + 1).or_else(|| i.checked_sub(1).and_then(|j| rows.get(j)))).map(|r| r.uid);
                        let _ = self.tx.send(Cmd::Delete(uid));
                        self.selected = next;
                        if let Some(n) = next {
                            let _ = self.tx.send(Cmd::Read(n));
                        }
                    }
                }
                "unread" => {
                    if let Some(r) = self.selected_row() {
                        let _ = self.tx.send(Cmd::Flag(r.uid, "\\Seen", !r.seen));
                    }
                }
                "flag" => {
                    if let Some(r) = self.selected_row() {
                        let _ = self.tx.send(Cmd::Flag(r.uid, "\\Flagged", !r.flagged));
                    }
                }
                "accounts" => self.open_accounts(ui),
                "reading-below" | "reading-beside" | "reading-window" => {
                    self.view.reading = match a.as_str() {
                        "reading-below" => store::Reading::Below,
                        "reading-beside" => store::Reading::Beside,
                        _ => store::Reading::Window,
                    };
                    // Each layout has its own good share for the list.
                    self.view.split = if self.view.reading == store::Reading::Beside { 0.4 } else { 0.42 };
                    store::save_view(&self.view);
                    self.main_read = ReadState::default();
                }
                "help" => open_help("correio"),
                "help-accounts" => open_help("senha de app"),
                "print" => {
                    if let Some(row) = self.selected_row() {
                        let text = {
                            let s = self.shared.lock().unwrap();
                            s.open.as_ref().filter(|m| m.uid == row.uid).map(|m| m.parsed.text.clone()).unwrap_or_default()
                        };
                        let doc = tr!("De: {}\nPara: {}\nData: {}\nAssunto: {}\n\n{}", row.from, row.to, store::long_date(row.date), row.subject, text);
                        self.print = Some(glove_ui::print::PrintSheet::new(&row.subject, glove_ui::print::PrintContent::Text(doc)));
                    }
                }
                "close" => ui.close = true,
                _ => {}
            }
        }
        if self.accounts.is_empty() && !self.accounts_open {
            self.open_accounts(ui);
        }
    }

    fn compose_window(&mut self, ui: &mut Ui, id: u32) {
        let (w, h) = (ui.c.w, ui.c.h);
        // Resultado do envio.
        let result = {
            let mut s = self.shared.lock().unwrap();
            let i = s.sent.iter().position(|(win, _)| *win == id);
            i.map(|i| s.sent.remove(i).1)
        };
        let accounts = self.accounts.clone();
        let Some(c) = self.composes.get_mut(&id) else {
            ui.close = true;
            return;
        };
        match result {
            Some(Ok(())) => {
                ui.close = true;
                return;
            }
            Some(Err(e)) => {
                c.sending = false;
                c.error = Some(e);
            }
            None => {}
        }
        let mut acts: Vec<String> = ui.menu_actions().to_vec();
        if c.fb.is_none() {
            for k in ui.keys() {
                match k.combo.as_str() {
                    "Ctrl+Shift+D" | "Ctrl+Return" | "Ctrl+Enter" => acts.push("send".into()),
                    "Ctrl+Shift+A" => acts.push("attach".into()),
                    "Ctrl+W" => acts.push("close".into()),
                    _ => {}
                }
            }
        }
        // Barra: Enviar e Anexar.
        ui.c.brushed_metal(0.0, 0.0, w, TOOL_H, rgba(226, 226, 228, 255), rgba(190, 190, 194, 255));
        ui.c.hline(0.0, TOOL_H - 1.0, w, rgba(120, 120, 126, 255));
        let mut x = 12.0;
        for (label, act) in [(tr!("Enviar"), "send"), (tr!("Anexar"), "attach")] {
            let r = Rect::new(x, 4.0, 70.0, TOOL_H - 8.0);
            let on = !c.sending;
            let ink = if on { rgba(40, 40, 46, 255) } else { rgba(150, 150, 156, 255) };
            let hit = ui.hit(r);
            tool_glyph(ui, act, x + 35.0, 20.0, ink);
            let tw = ui.text_width(label, 10.0, false);
            ui.fonts.draw(ui.c, label, x + 35.0 - tw / 2.0, TOOL_H - 9.0, 10.0, false, ink);
            if on && hit.clicked {
                acts.push(act.into());
            }
            x += 76.0;
        }
        // Campos.
        let lx = 80.0;
        let fw = w - lx - 16.0;
        let mut y = TOOL_H + 12.0;
        let first = std::mem::take(&mut c.first);
        let label = |ui: &mut Ui, t: &str, y: f32| {
            let tw = ui.text_width(t, 11.0, false);
            ui.fonts.draw(ui.c, t, lx - 8.0 - tw, y + 15.0, 11.0, false, rgba(90, 90, 96, 255));
        };
        label(ui, tr!("Para:"), y);
        let focus_to = first && c.to.is_empty();
        ui.text_field_in(Rect::new(lx, y, fw, 22.0), &mut c.to, focus_to);
        y += 30.0;
        label(ui, tr!("Cc:"), y);
        ui.text_field_in(Rect::new(lx, y, fw, 22.0), &mut c.cc, false);
        y += 30.0;
        label(ui, "Assunto:", y);
        ui.text_field_in(Rect::new(lx, y, fw, 22.0), &mut c.subject, false);
        y += 30.0;
        if accounts.len() > 1 {
            label(ui, tr!("De:"), y);
            let from = accounts.get(c.acct).map(|a| format!("{} <{}>", a.name, a.email)).unwrap_or_default();
            let mut clicked = false;
            ui.area(Rect::new(lx, y, fw.min(360.0), 22.0), |ui| clicked = ui.small_button(&from));
            if clicked {
                c.acct = (c.acct + 1) % accounts.len();
            }
            y += 30.0;
        }
        // Anexos.
        let mut remove = None;
        for (i, (name, data)) in c.attachments.iter().enumerate() {
            let t = format!("{name} ({})", size_text(data.len()));
            icons::draw_bare(ui.c, ui.fonts, Icon::Clip, lx - 2.0, y, 16.0, None);
            ui.fonts.draw(ui.c, &t, lx + 18.0, y + 13.0, 11.0, false, rgba(40, 40, 46, 255));
            let tw = ui.text_width(&t, 11.0, false) + 18.0;
            let xr = Rect::new(lx + tw + 8.0, y + 2.0, 14.0, 14.0);
            ui.c.fill(circle(xr.x + 7.0, xr.y + 7.0, 6.0), &solid(rgba(150, 150, 156, 255)));
            ui.fonts.draw(ui.c, "×", xr.x + 3.5, xr.y + 11.0, 10.0, true, Color::WHITE);
            if ui.hit(xr).clicked {
                remove = Some(i);
            }
            y += 18.0;
        }
        if let Some(i) = remove {
            c.attachments.remove(i);
        }
        // Texto.
        let body = Rect::new(0.0, y + 4.0, w, h - y - 4.0 - if c.error.is_some() || c.sending { 20.0 } else { 0.0 });
        ui.c.hline(0.0, body.y - 1.0, w, rgba(170, 170, 176, 255));
        ui.text_area(&mut c.body, body);
        if first && !c.to.is_empty() {
            c.body.set_cursor(0, false);
        }
        if c.sending || c.error.is_some() {
            let (t, col) = if c.sending { (tr!("Enviando…").to_string(), rgba(50, 50, 56, 255)) } else { (c.error.clone().unwrap_or_default(), rgba(170, 40, 30, 255)) };
            let t = ui.fonts.ellipsize(&t, 11.0, false, w - 20.0);
            ui.fonts.draw(ui.c, &t, 10.0, h - 6.0, 11.0, false, col);
            if c.sending {
                ui.wake_after(Duration::from_millis(200));
            }
        }

        for a in acts {
            match a.as_str() {
                "send" if !c.sending => {
                    let to = mime::split_addresses(&c.to);
                    if to.is_empty() || !to.iter().all(|a| mime::address(a).contains('@')) {
                        c.error = Some(tr!("Confira os destinatários em “Para:”.").into());
                        continue;
                    }
                    let Some(acc) = accounts.get(c.acct) else { continue };
                    let from = if acc.name.is_empty() { acc.email.clone() } else { format!("{} <{}>", acc.name, acc.email) };
                    let out = mime::Outgoing {
                        from,
                        to,
                        cc: mime::split_addresses(&c.cc),
                        bcc: Vec::new(),
                        subject: c.subject.clone(),
                        body: c.body.text().to_string(),
                        in_reply_to: c.in_reply_to.clone(),
                        references: c.references.clone(),
                        attachments: c.attachments.clone(),
                    };
                    c.sending = true;
                    c.error = None;
                    let _ = self.tx.send(Cmd::Send(id, c.acct, Box::new(out), c.reply.clone()));
                }
                "attach" if !c.sending => c.fb = Some(FileBrowser::open(None, &[])),
                "close" => {
                    if c.has_content() && !c.sending {
                        c.confirm_close = true;
                    } else {
                        ui.close = true;
                    }
                }
                _ => {}
            }
        }
        if c.confirm_close {
            match ui.alert(AlertKind::Caution, tr!("Descartar esta mensagem?"), tr!("O que foi escrito será perdido."), &[tr!("Cancelar"), tr!("Descartar")]) {
                Some(1) => {
                    c.confirm_close = false;
                    ui.close = true;
                }
                Some(_) => c.confirm_close = false,
                None => {}
            }
        }
        if let Some(fb) = &mut c.fb {
            if let Some(ch) = ui.file_sheet(fb) {
                c.fb = None;
                if let Choice::Picked(p) = ch {
                    match std::fs::read(&p) {
                        Ok(d) if d.len() > 25 * 1024 * 1024 => c.error = Some(tr!("Arquivo grande demais para anexar (mais de 25 MB).").into()),
                        Ok(d) => c.attachments.push((p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), d)),
                        Err(e) => c.error = Some(tr!("Não deu para ler o arquivo: {}", e)),
                    }
                }
                ui.redraw = true;
            }
        }
    }

    fn accounts_window(&mut self, ui: &mut Ui) {
        let (w, h) = (ui.c.w, ui.c.h);
        // Resultado da verificação.
        let tested = {
            let mut s = self.shared.lock().unwrap();
            let id = self.form.as_ref().map(|f| f.test_id).unwrap_or(0);
            let i = s.tested.iter().position(|(t, _)| *t == id);
            i.map(|i| s.tested.remove(i).1)
        };
        if ui.keys().iter().any(|k| k.combo == "Ctrl+W") {
            ui.close = true;
        }
        // Lista de contas.
        let lw = 160.0;
        let mut names: Vec<String> = self.accounts.iter().map(|a| if a.name.is_empty() { a.email.clone() } else { a.name.clone() }).collect();
        names.push(tr!("Nova Conta…").into());
        let mut sel = self.form.as_ref().map(|f| f.index.unwrap_or(self.accounts.len()));
        let before = sel;
        ui.area(Rect::new(12.0, 12.0, lw, h - 64.0), |ui| {
            ui.list(&mut sel, &names, lw, h - 64.0);
        });
        if sel != before {
            if let Some(i) = sel {
                self.form = Some(match self.accounts.get(i) {
                    Some(a) => AccountForm::new(Some(i), a.clone()),
                    None => AccountForm::new(None, Account { imap_port: 993, smtp_port: 587, ..Default::default() }),
                });
            }
        }
        let Some(f) = self.form.as_mut() else { return };
        if let Some(r) = tested {
            f.testing = false;
            match r {
                Ok(()) => {
                    let a = f.finished();
                    match f.index {
                        Some(i) => self.accounts[i] = a,
                        None => self.accounts.push(a),
                    }
                    let idx = f.index.unwrap_or(self.accounts.len() - 1);
                    f.index = Some(idx);
                    f.error = None;
                    if let Err(e) = store::save_accounts(&self.accounts) {
                        f.error = Some(tr!("Não deu para salvar: {}", e));
                    }
                    let _ = self.tx.send(Cmd::SetAccounts(self.accounts.clone()));
                    if self.shared.lock().unwrap().current.as_ref().is_none_or(|c| c.0 == idx) {
                        let _ = self.tx.send(Cmd::Open(idx, "INBOX".into()));
                    }
                    self.message_at = Instant::now();
                    self.message = Some(tr!("Conta salva.").into());
                }
                Err(e) => f.error = Some(e),
            }
        }
        // Formulário.
        let fx = lw + 150.0;
        let fw = w - fx - 16.0;
        let mut y = 14.0;
        let label = |ui: &mut Ui, t: &str, y: f32| {
            let tw = ui.text_width(t, 11.0, false);
            ui.fonts.draw(ui.c, t, fx - 8.0 - tw, y + 15.0, 11.0, false, rgba(60, 60, 66, 255));
        };
        let old_email = f.a.email.clone();
        label(ui, tr!("Nome completo:"), y);
        ui.text_field_in(Rect::new(fx, y, fw, 22.0), &mut f.a.name, false);
        y += 30.0;
        label(ui, tr!("E-mail:"), y);
        let focus_email = std::mem::take(&mut f.focus);
        ui.text_field_in(Rect::new(fx, y, fw, 22.0), &mut f.a.email, focus_email);
        y += 30.0;
        if f.a.email != old_email && !f.touched {
            let g = store::guess(&f.a.email);
            f.a.imap_host = g.imap_host;
            f.a.smtp_host = g.smtp_host;
            f.imap_port = g.imap_port.to_string();
            f.smtp_port = g.smtp_port.to_string();
            f.a.user = g.user;
        }
        label(ui, tr!("Senha:"), y);
        ui.password_field_in(Rect::new(fx, y, fw, 22.0), &mut f.a.password, false);
        y += 38.0;
        let snapshot = (f.a.imap_host.clone(), f.imap_port.clone(), f.a.smtp_host.clone(), f.smtp_port.clone(), f.a.user.clone());
        label(ui, tr!("Entrada (IMAP):"), y);
        ui.text_field_in(Rect::new(fx, y, fw - 70.0, 22.0), &mut f.a.imap_host, false);
        ui.text_field_in(Rect::new(fx + fw - 60.0, y, 60.0, 22.0), &mut f.imap_port, false);
        y += 30.0;
        label(ui, tr!("Saída (SMTP):"), y);
        ui.text_field_in(Rect::new(fx, y, fw - 70.0, 22.0), &mut f.a.smtp_host, false);
        ui.text_field_in(Rect::new(fx + fw - 60.0, y, 60.0, 22.0), &mut f.smtp_port, false);
        y += 30.0;
        label(ui, tr!("Usuário:"), y);
        ui.text_field_in(Rect::new(fx, y, fw, 22.0), &mut f.a.user, false);
        y += 30.0;
        if snapshot != (f.a.imap_host.clone(), f.imap_port.clone(), f.a.smtp_host.clone(), f.smtp_port.clone(), f.a.user.clone()) {
            f.touched = true;
        }
        for (k, line) in [tr!("A senha fica guardada só para você,"), "em ~/.config/glove/mail.toml."].iter().enumerate() {
            ui.fonts.draw(ui.c, line, fx, y + 10.0 + k as f32 * 14.0, 10.0, false, rgba(120, 120, 126, 255));
        }
        let mut app_password = None;
        if let Some(e) = &f.error {
            // The message, in as many lines as it takes, ending just above the buttons.
            let max = w - lw - 40.0;
            let mut lines: Vec<String> = Vec::new();
            for word in e.split_whitespace() {
                match lines.last_mut() {
                    Some(l) if ui.fonts.measure(&format!("{l} {word}"), 11.0, false) <= max => {
                        l.push(' ');
                        l.push_str(word);
                    }
                    _ => lines.push(word.to_string()),
                }
            }
            let page = net::app_password_page(&f.a.imap_host).or_else(|| net::app_password_page(&f.a.smtp_host));
            let bottom = if page.is_some() { h - 82.0 } else { h - 50.0 };
            let n = lines.len() as f32;
            for (k, l) in lines.iter().enumerate() {
                ui.fonts.draw(ui.c, l, lw + 28.0, bottom - (n - 1.0 - k as f32) * 14.0, 11.0, false, rgba(170, 40, 30, 255));
            }
            app_password = page;
        }
        if let Some((_, url)) = app_password {
            let label = tr!("Criar Senha de App…");
            let bw = ui.text_width(label, 11.0, false) + 30.0;
            let mut open = false;
            ui.area(Rect::new(lw + 28.0, h - 72.0, bw, 26.0), |ui| open = ui.small_button(label));
            if open {
                glove_ui::links::open_url(url);
            }
        }
        // Botões.
        let ready = !f.a.email.contains(' ') && f.a.email.contains('@') && !f.a.imap_host.trim().is_empty() && !f.a.smtp_host.trim().is_empty() && !f.testing;
        let mut save = false;
        let mut remove = false;
        let mut save_anyway = false;
        let has_error = f.error.is_some();
        let editing = f.index.is_some();
        ui.area(Rect::new(w - 120.0, h - 36.0, 108.0, 26.0), |ui| {
            ui.set_enabled(ready);
            save = ui.button(if f.testing { tr!("Verificando…") } else { tr!("Salvar") });
            ui.set_enabled(true);
        });
        if has_error && !f.testing {
            ui.area(Rect::new(w - 290.0, h - 36.0, 160.0, 26.0), |ui| save_anyway = ui.small_button(tr!("Salvar Mesmo Assim")));
        }
        if editing {
            ui.area(Rect::new(12.0, h - 36.0, 90.0, 26.0), |ui| remove = ui.small_button(tr!("Remover")));
        }
        // The round help button: the Help page on accounts and app passwords.
        {
            let (hx, hy, hr) = (lw + 40.0, h - 23.0, 11.0);
            let resp = ui.hit(Rect::new(hx - hr, hy - hr, hr * 2.0, hr * 2.0));
            ui.c.fill(circle(hx, hy, hr), &solid(rgba(150, 150, 156, 255)));
            ui.c.fill(circle(hx, hy, hr - 1.0), &solid(if resp.down { rgba(205, 205, 210, 255) } else { rgba(250, 250, 252, 255) }));
            let qw = ui.text_width("?", 13.0, true);
            ui.fonts.draw(ui.c, "?", hx - qw / 2.0, hy + 4.5, 13.0, true, rgba(60, 60, 66, 255));
            if resp.clicked {
                open_help("senha de app");
            }
            ui.tooltip(Rect::new(hx - hr, hy - hr, hr * 2.0, hr * 2.0), tr!("Como configurar uma conta e criar uma senha de app"));
        }
        if save && ready {
            f.testing = true;
            f.error = None;
            f.test_id = f.test_id.wrapping_add(1).max(1);
            let _ = self.tx.send(Cmd::Test(f.test_id, f.finished()));
        }
        if f.testing {
            ui.wake_after(Duration::from_millis(200));
        }
        if save_anyway {
            self.shared.lock().unwrap().tested.push((f.test_id, Ok(())));
            ui.redraw = true;
        }
        if remove {
            self.confirm_remove = true;
        }
        if self.confirm_remove {
            match ui.alert(AlertKind::Caution, tr!("Remover esta conta?"), tr!("As mensagens continuam no servidor; só a cópia local e os ajustes saem deste computador."), &[tr!("Cancelar"), tr!("Remover")]) {
                Some(1) => {
                    self.confirm_remove = false;
                    if let Some(i) = self.form.as_ref().and_then(|f| f.index) {
                        let a = self.accounts.remove(i);
                        let _ = std::fs::remove_dir_all(store::cache_root().join(a.email.replace('/', "_")));
                        let _ = store::save_accounts(&self.accounts);
                        let _ = self.tx.send(Cmd::SetAccounts(self.accounts.clone()));
                        self.shared.lock().unwrap().current = None;
                        self.shared.lock().unwrap().rows.clear();
                        if !self.accounts.is_empty() {
                            let _ = self.tx.send(Cmd::Open(0, "INBOX".into()));
                        }
                        self.form = Some(match self.accounts.first() {
                            Some(a) => AccountForm::new(Some(0), a.clone()),
                            None => AccountForm::new(None, Account { imap_port: 993, smtp_port: 587, ..Default::default() }),
                        });
                    }
                }
                Some(_) => self.confirm_remove = false,
                None => {}
            }
        }
    }
}

/// Desenhos dos botões da barra.
fn tool_glyph(ui: &mut Ui, id: &str, cx: f32, cy: f32, ink: Color) {
    let c = &mut *ui.c;
    let arrow = |c: &mut Canvas, x: f32, y: f32, dir: f32, double: bool| {
        // Seta curva (responder) ou reta (encaminhar).
        let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
        pb.move_to(x + 8.0 * dir, y + 8.0);
        pb.quad_to(x + 8.0 * dir, y - 2.0, x - 2.0 * dir, y - 2.0);
        c.stroke(pb.finish(), &solid(ink), 2.6);
        let mut tip = glove_ui::paint::tiny_skia::PathBuilder::new();
        tip.move_to(x - 9.0 * dir, y - 2.0);
        tip.line_to(x - 1.0 * dir, y - 8.0);
        tip.line_to(x - 1.0 * dir, y + 4.0);
        tip.close();
        c.fill(tip.finish(), &solid(ink));
        if double {
            let mut t2 = glove_ui::paint::tiny_skia::PathBuilder::new();
            t2.move_to(x - 14.0 * dir, y - 2.0);
            t2.line_to(x - 6.0 * dir, y - 8.0);
            t2.line_to(x - 6.0 * dir, y + 4.0);
            t2.close();
            c.fill(t2.finish(), &solid(ink));
        }
    };
    let envelope = |c: &mut Canvas, x: f32, y: f32| {
        c.fill(rrect(x - 13.0, y - 8.0, 26.0, 17.0, 2.0), &vgrad(y - 8.0, y + 9.0, &[(0.0, rgba(255, 255, 255, 255)), (1.0, rgba(220, 220, 226, 255))]));
        c.stroke(rrect(x - 13.0, y - 8.0, 26.0, 17.0, 2.0), &solid(ink), 1.2);
        let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
        pb.move_to(x - 13.0, y - 8.0);
        pb.line_to(x, y + 2.0);
        pb.line_to(x + 13.0, y - 8.0);
        c.stroke(pb.finish(), &solid(ink), 1.2);
    };
    match id {
        "delete" => icons::draw_bare(c, ui.fonts, Icon::Trash, cx - 13.0, cy - 14.0, 26.0, None),
        "reply" => arrow(c, cx + 2.0, cy + 2.0, 1.0, false),
        "reply-all" => arrow(c, cx + 5.0, cy + 2.0, 1.0, true),
        "forward" => arrow(c, cx - 2.0, cy + 2.0, -1.0, false),
        "new" => icons::draw_bare(c, ui.fonts, Icon::TextEditor, cx - 13.0, cy - 14.0, 26.0, None),
        "get" | "send" => {
            envelope(c, cx, cy);
            if id == "send" {
                // Avião de papel por cima.
                let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
                pb.move_to(cx + 3.0, cy - 12.0);
                pb.line_to(cx + 16.0, cy - 15.0);
                pb.line_to(cx + 10.0, cy - 3.0);
                pb.close();
                c.fill(pb.finish(), &solid(rgba(60, 120, 210, 255)));
            } else {
                c.fill(circle(cx + 10.0, cy + 7.0, 6.0), &solid(rgba(60, 120, 210, 255)));
                c.fill_rect(cx + 9.0, cy + 3.0, 2.0, 5.0, &solid(Color::WHITE));
                let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
                pb.move_to(cx + 7.0, cy + 7.0);
                pb.line_to(cx + 13.0, cy + 7.0);
                pb.line_to(cx + 10.0, cy + 10.5);
                pb.close();
                c.fill(pb.finish(), &solid(Color::WHITE));
            }
        }
        "attach" => {
            // Clipe.
            let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
            pb.move_to(cx - 3.0, cy + 10.0);
            pb.line_to(cx - 3.0, cy - 8.0);
            pb.quad_to(cx - 3.0, cy - 13.0, cx + 1.0, cy - 13.0);
            pb.quad_to(cx + 5.0, cy - 13.0, cx + 5.0, cy - 8.0);
            pb.line_to(cx + 5.0, cy + 8.0);
            pb.quad_to(cx + 5.0, cy + 12.0, cx + 1.0, cy + 12.0);
            pb.quad_to(cx - 1.0, cy + 12.0, cx + 1.0, cy + 8.0);
            pb.line_to(cx + 1.0, cy - 6.0);
            c.stroke(pb.finish(), &solid(ink), 1.8);
        }
        _ => {}
    }
}

impl App for Correio {
    fn ui(&mut self, ui: &mut Ui) {
        let id = ui.window_id();
        // Algo mudou na rede: redesenha de vez em quando enquanto há trabalho.
        if self.shared.lock().unwrap().busy.is_some() {
            ui.wake_after(Duration::from_millis(250));
        }
        // A message the engine of the Jangada finished; while it works, look again soon.
        if self.web.poll() {
            ui.redraw = true;
        }
        if self.web.busy() {
            ui.wake_after(Duration::from_millis(40));
        }
        // The message the worker just opened, kept for the windows that show it.
        {
            let s = self.shared.lock().unwrap();
            if let Some(m) = &s.open {
                if !self.opened.contains_key(&m.uid) && self.readers.values().any(|(r, _)| r.uid == m.uid) {
                    self.opened.insert(m.uid, m.parsed.clone());
                }
            }
        }
        match id {
            0 => {
                self.main_window(ui);
                // Imprimir a mensagem aberta (folha por cima da janela).
                if let Some(p) = &mut self.print {
                    if ui.print_sheet(p) {
                        self.print = None;
                        ui.redraw = true;
                    }
                }
            }
            ACCOUNTS_WIN => self.accounts_window(ui),
            id if id >= READER_WIN => self.reader_window(ui, id),
            _ => self.compose_window(ui, id),
        }
    }

    fn tick(&self) -> Option<Duration> {
        Some(Duration::from_secs(2))
    }

    fn on_tick(&mut self) {
        // De tempos em tempos, procura mensagens novas.
        if !self.accounts.is_empty() && self.last_check.elapsed() >= AUTO_CHECK && self.shared.lock().unwrap().busy.is_none() {
            self.last_check = Instant::now();
            let _ = self.tx.send(Cmd::Refresh);
        }
    }

    fn close_window(&mut self, id: u32) -> bool {
        match self.composes.get_mut(&id) {
            Some(c) if c.has_content() && !c.sending => {
                c.confirm_close = true;
                false
            }
            _ => true,
        }
    }

    fn window_closed(&mut self, id: u32) {
        if id == ACCOUNTS_WIN {
            self.accounts_open = false;
        }
        self.composes.remove(&id);
        if self.readers.remove(&id).is_some() {
            let keep: Vec<u32> = self.readers.values().map(|(r, _)| r.uid).collect();
            self.opened.retain(|u, _| keep.contains(u));
        }
    }

    fn menus(&self) -> Vec<Menu> {
        let has = self.selected.is_some();
        vec![
            Menu::new(
                tr!("Arquivo"),
                vec![
                    MenuItem::new("new", tr!("Nova Mensagem"), "Ctrl+N"),
                    MenuItem::Separator,
                    MenuItem::new("attach", tr!("Anexar Arquivo…"), "Ctrl+Shift+A"),
                    MenuItem::new("send", tr!("Enviar"), "Ctrl+Shift+D"),
                    MenuItem::Separator,
                    MenuItem::new("accounts", tr!("Contas…"), "Ctrl+comma"),
                    MenuItem::Separator,
                    MenuItem::new("print", tr!("Imprimir…"), "Ctrl+P"),
                    MenuItem::Separator,
                    MenuItem::new("close", tr!("Fechar Janela"), "Ctrl+W"),
                ],
            ),
            Menu::new(
                tr!("Visualizar"),
                vec![
                    MenuItem::new("reading-below", tr!("Mensagem Embaixo da Lista"), "").checked(self.view.reading == store::Reading::Below),
                    MenuItem::new("reading-beside", tr!("Mensagem ao Lado da Lista"), "").checked(self.view.reading == store::Reading::Beside),
                    MenuItem::new("reading-window", tr!("Mensagem numa Janela Separada"), "").checked(self.view.reading == store::Reading::Window),
                    MenuItem::Separator,
                    MenuItem::new("open-window", tr!("Abrir numa Janela Separada"), "Ctrl+O").enabled(has),
                ],
            ),
            Menu::new(
                tr!("Mensagem"),
                vec![
                    MenuItem::new("get", tr!("Receber Mensagens"), "Ctrl+Shift+N"),
                    MenuItem::Separator,
                    MenuItem::new("reply", tr!("Responder"), "Ctrl+R").enabled(has),
                    MenuItem::new("reply-all", tr!("Responder a Todos"), "Ctrl+Shift+R").enabled(has),
                    MenuItem::new("forward", tr!("Encaminhar"), "Ctrl+Shift+F").enabled(has),
                    MenuItem::Separator,
                    MenuItem::new("unread", tr!("Marcar como Lida/Não Lida"), "Ctrl+Shift+U").enabled(has),
                    MenuItem::new("flag", tr!("Marcar com Bandeira"), "Ctrl+Shift+L").enabled(has),
                    MenuItem::Separator,
                    MenuItem::new("delete", tr!("Apagar"), "").enabled(has),
                ],
            ),
            Menu::new(
                tr!("Ajuda"),
                vec![
                    MenuItem::new("help", tr!("Ajuda do Correio"), ""),
                    MenuItem::new("help-accounts", tr!("Contas e Senha de App"), ""),
                ],
            ),
        ]
    }
}

/// Opens the Glove Help at the topic whose title has `topic`.
fn open_help(topic: &str) {
    if let Ok(mut child) = std::process::Command::new("glove-help").arg(topic).spawn() {
        std::thread::spawn(move || child.wait());
    }
}

pub fn main() {
    store::migrate_old_names();
    let accounts = store::load_accounts();
    let shared: Arc<Mutex<Shared>> = Arc::default();
    let tx = worker::start(shared.clone(), accounts.clone());
    if !accounts.is_empty() {
        let _ = tx.send(Cmd::Open(0, "INBOX".into()));
    }
    let app = Correio {
        print: None,
        shared,
        tx,
        accounts,
        selected: None,
        table: TableState::default(),
        search: String::new(),
        composes: HashMap::new(),
        next_win: 1,
        form: None,
        accounts_open: false,
        main_read: ReadState::default(),
        view: store::load_view(),
        readers: HashMap::new(),
        opened: HashMap::new(),
        next_reader: READER_WIN,
        web: web::Web::new(),
        split_moved: false,
        last_check: Instant::now(),
        message: None,
        message_at: Instant::now(),
        confirm_remove: false,
    };
    let opts = WindowOptions { title: tr!("Correio").into(), app_id: "glove.Mail".into(), size: (900, 600), fixed: false, min_size: None };
    if let Err(e) = run(opts, app) {
        eprintln!("glove-mail: {e}");
    }
}
