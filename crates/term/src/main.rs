//! Terminal do Glove: o núcleo de terminal do Alacritty (sequências de escape,
//! grade, histórico) desenhado com o toolkit do Glove.

use glove_config::tr;
mod blocks;

use std::cell::RefCell;
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::rc::Rc;

use alacritty_terminal::{
    event::{Event, EventListener},
    grid::{Dimensions, Scroll},
    index::{Column, Line, Point, Side},
    selection::{Selection, SelectionType},
    term::{cell::Flags, Config, Term, TermMode},
    vte::ansi::{Color as AColor, CursorShape, NamedColor, Processor, Rgb},
};
use glove_ui::{
    paint::{draw::*, Color, Fonts},
    run,
    ui::Key,
    App, Menu, MenuItem, Rect, Ui, WindowOptions,
};

const PAD: f32 = 4.0;
const DEFAULT_PX: f32 = 12.0;

#[derive(Clone)]
struct Listener(Rc<RefCell<Vec<Event>>>);

impl EventListener for Listener {
    fn send_event(&self, e: Event) {
        self.0.borrow_mut().push(e);
    }
}

struct Size {
    cols: usize,
    lines: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }
    fn screen_lines(&self) -> usize {
        self.lines
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

/// Cores 16 a 255 (cubo 6×6×6 e cinzas); as 16 primeiras vêm do tema.
fn indexed(pal: &[(u8, u8, u8); 16], i: u8) -> (u8, u8, u8) {
    match i {
        0..=15 => pal[i as usize],
        16..=231 => {
            let i = i - 16;
            let c = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            (c(i / 36), c((i / 6) % 6), c(i % 6))
        }
        _ => {
            let v = 8 + (i - 232) * 10;
            (v, v, v)
        }
    }
}

/// One shell in a terminal grid. The Terminal shows one per tab; the Glove Code embeds them
/// in its panel ([`Session::embedded`], [`Session::ui_in`]).
pub struct Session {
    /// Embedded in another app: no window title, no Terminal shortcuts of the window.
    embedded: bool,
    /// Tema de cores (Preferências ▸ Terminal), trocado na hora.
    theme: glove_config::TermTheme,
    /// Opacidade do fundo (1 = opaco) e se o Glove desfoca o que fica atrás.
    opacity: f32,
    blur: bool,
    term: Term<Listener>,
    parser: Processor,
    events: Rc<RefCell<Vec<Event>>>,
    pty: OwnedFd,
    child: std::process::Child,
    exited: bool,
    mono: Fonts,
    px: f32,
    cols: usize,
    lines: usize,
    title: String,
    last_title: String,
    selecting: bool,
    /// Célula do último evento de mouse enviado ao programa (botão esquerdo pressionado).
    mouse_down: Option<(usize, usize)>,
    /// Texto que o programa pediu para copiar (OSC 52).
    pending_copy: Option<String>,
    /// Embedded: the line Ctrl+clicked where there is no web address, and the byte offset of
    /// the click in it (the app around reads a place in the code there).
    clicked: Option<(String, usize)>,
}

/// Abre um pseudoterminal e inicia o shell nele.
fn spawn_shell(cols: u16, rows: u16, first: bool, dir: Option<&std::path::Path>) -> std::io::Result<(OwnedFd, std::process::Child)> {
    use std::os::unix::process::CommandExt;
    let (mut master, mut slave) = (0, 0);
    let mut ws = libc::winsize { ws_row: rows, ws_col: cols, ws_xpixel: 0, ws_ypixel: 0 };
    // Mutable pointers: Linux takes them as const, the BSDs as mut (both accept these).
    if unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), &mut ws) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let master = unsafe { OwnedFd::from_raw_fd(master) };
    let slave = unsafe { OwnedFd::from_raw_fd(slave) };
    unsafe {
        let fl = libc::fcntl(master.as_raw_fd(), libc::F_GETFL);
        libc::fcntl(master.as_raw_fd(), libc::F_SETFL, fl | libc::O_NONBLOCK);
        libc::fcntl(master.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC);
    }
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into());
    let mut cmd = std::process::Command::new(&shell);
    // "glove-term -e COMANDO": roda o comando e depois fica no shell (para ver o resultado).
    let args: Vec<String> = std::env::args().collect();
    if let Some(c) = args.iter().position(|a| a == "-e").and_then(|i| args.get(i + 1)).filter(|_| first) {
        cmd.arg("-c").arg(format!("{c}; printf '\\n[Terminou. Pode fechar esta janela.]\\n'; exec \"{shell}\""));
    }
    cmd.env("TERM", "xterm-256color")
        .env("COLORTERM", "truecolor")
        .env_remove("GLOVE_MENU_SOCKET")
        .current_dir(dir.map(|d| d.as_os_str().to_owned()).or_else(|| std::env::var_os("HOME")).unwrap_or_else(|| "/".into()))
        .stdin(slave.try_clone()?)
        .stdout(slave.try_clone()?)
        .stderr(slave);
    unsafe {
        cmd.pre_exec(|| {
            // Nova sessão com o terminal como controlador (Ctrl+C etc. funcionam).
            if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            // The shell starts with the signals as a terminal gives them: what started the app
            // may have left SIGINT ignored (a program in the background of a script), and then
            // Ctrl+C would not stop what runs in the shell. The mask of the threads goes too.
            for sig in [libc::SIGINT, libc::SIGQUIT, libc::SIGTERM, libc::SIGHUP, libc::SIGPIPE, libc::SIGCHLD, libc::SIGTSTP, libc::SIGTTIN, libc::SIGTTOU] {
                libc::signal(sig, libc::SIG_DFL);
            }
            let mut none: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut none);
            libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut());
            Ok(())
        });
    }
    let child = cmd.spawn()?;
    Ok((master, child))
}

impl Session {
    fn new(first: bool) -> std::io::Result<Self> {
        Self::start(first, None)
    }

    /// A shell in `dir`, for a panel inside another app (the Glove Code).
    pub fn embedded(dir: Option<&std::path::Path>, px: f32) -> std::io::Result<Self> {
        let mut s = Self::start(false, dir)?;
        s.embedded = true;
        if px >= 6.0 {
            s.px = px;
        }
        Ok(s)
    }

    fn start(first: bool, dir: Option<&std::path::Path>) -> std::io::Result<Self> {
        let (cols, lines) = (80, 24);
        let (pty, child) = spawn_shell(cols as u16, lines as u16, first, dir)?;
        let events = Rc::new(RefCell::new(Vec::new()));
        let config = Config { scrolling_history: 5000, ..Default::default() };
        let term = Term::new(config, &Size { cols, lines }, Listener(events.clone()));
        let cfg = glove_config::Config::load();
        let mono = Fonts::load_family(&cfg.terminal_font).ok_or_else(|| std::io::Error::other(tr!("sem fonte monoespaçada")))?;
        let px = if cfg.terminal_font_size >= 6.0 { cfg.terminal_font_size } else { DEFAULT_PX };
        Ok(Self {
            embedded: false,
            theme: glove_config::term_theme(&cfg.terminal_theme),
            opacity: cfg.terminal_opacity.clamp(0.5, 1.0),
            blur: cfg.terminal_blur,
            term,
            parser: Processor::new(),
            events,
            pty,
            child,
            exited: false,
            mono,
            px,
            cols,
            lines,
            title: tr!("Terminal").into(),
            last_title: String::new(),
            selecting: false,
            mouse_down: None,
            pending_copy: None,
            clicked: None,
        })
    }

    fn cell(&self) -> (f32, f32) {
        let (w, _) = self.mono.mono_metrics(self.px);
        (w, (self.px * 1.3).round())
    }

    fn write(&mut self, bytes: &[u8]) {
        if self.exited {
            return;
        }
        let mut f = unsafe { std::fs::File::from_raw_fd(self.pty.as_raw_fd()) };
        let _ = f.write_all(bytes);
        std::mem::forget(f); // o descritor continua sendo do OwnedFd
    }

    /// Ajusta a grade ao tamanho da janela (e avisa o shell).
    fn resize(&mut self, w: f32, h: f32) {
        let (cw, ch) = self.cell();
        let cols = (((w - 2.0 * PAD - 15.0) / cw).floor() as usize).max(10);
        let lines = (((h - 2.0 * PAD) / ch).floor() as usize).max(3);
        if cols != self.cols || lines != self.lines {
            self.cols = cols;
            self.lines = lines;
            self.term.resize(Size { cols, lines });
            let ws = libc::winsize { ws_row: lines as u16, ws_col: cols as u16, ws_xpixel: 0, ws_ypixel: 0 };
            unsafe { libc::ioctl(self.pty.as_raw_fd(), libc::TIOCSWINSZ, &ws) };
        }
    }

    fn handle_events(&mut self) {
        let evs: Vec<Event> = self.events.borrow_mut().drain(..).collect();
        for e in evs {
            match e {
                Event::PtyWrite(s) => self.write(s.as_bytes()),
                Event::Title(t) => self.title = t,
                Event::ResetTitle => self.title = tr!("Terminal").into(),
                Event::ClipboardStore(_, text) => self.pending_copy = Some(text),
                Event::ColorRequest(i, f) => {
                    let (r, g, b) = if i == 256 + 0 { self.theme.fg } else if i < 256 { indexed(&self.theme.palette, i as u8) } else { self.theme.bg };
                    let reply = f(Rgb { r, g, b });
                    self.write(reply.as_bytes());
                }
                _ => {}
            }
        }
    }

    fn color(&self, c: AColor, fg: bool, bold: bool) -> (u8, u8, u8) {
        let colors = self.term.colors();
        match c {
            AColor::Spec(rgb) => (rgb.r, rgb.g, rgb.b),
            AColor::Indexed(i) => colors[i as usize].map(|c| (c.r, c.g, c.b)).unwrap_or_else(|| indexed(&self.theme.palette, i)),
            AColor::Named(n) => {
                let idx = n as usize;
                if let Some(c) = colors[idx] {
                    return (c.r, c.g, c.b);
                }
                match n {
                    NamedColor::Foreground | NamedColor::BrightForeground => self.theme.fg,
                    NamedColor::Background => self.theme.bg,
                    NamedColor::Cursor => self.theme.cursor,
                    NamedColor::DimForeground => {
                        let (f, b) = (self.theme.fg, self.theme.bg);
                        (((f.0 as u16 + b.0 as u16) / 2) as u8, ((f.1 as u16 + b.1 as u16) / 2) as u8, ((f.2 as u16 + b.2 as u16) / 2) as u8)
                    }
                    _ if idx < 8 && bold && fg => self.theme.palette[idx + 8],
                    _ if idx < 16 => self.theme.palette[idx],
                    _ => {
                        if fg {
                            self.theme.fg
                        } else {
                            self.theme.bg
                        }
                    }
                }
            }
        }
    }

    /// Pixel (relativo à área do texto) → ponto na grade.
    fn point_at(&self, x: f32, y: f32) -> (Point, Side) {
        let (cw, ch) = self.cell();
        let col = ((x - PAD) / cw).max(0.0);
        let row = ((y - PAD) / ch).floor().clamp(0.0, (self.lines - 1) as f32) as i32;
        let side = if col.fract() < 0.5 { Side::Left } else { Side::Right };
        let col = (col as usize).min(self.cols - 1);
        let offset = self.term.grid().display_offset() as i32;
        (Point::new(Line(row - offset), Column(col)), side)
    }

    /// The web address under the pointer (Ctrl+click opens it). A long address the line
    /// wrapped is read whole, from the line it starts on to the one it ends on.
    fn link_at(&self, x: f32, y: f32) -> Option<String> {
        let (text, at) = self.line_at(x, y);
        glove_ui::links::url_at(&text, at)
    }

    /// The text of the line under the pointer (a line the terminal wrapped, whole) and the
    /// offset of the pointer in it.
    fn line_at(&self, x: f32, y: f32) -> (String, usize) {
        let (pt, _) = self.point_at(x, y);
        let grid = self.term.grid();
        let (top, bottom) = (-(grid.history_size() as i32), self.lines as i32 - 1);
        let last = Column(self.cols - 1);
        let wraps = |l: i32| grid[Line(l)][last].flags.contains(Flags::WRAPLINE);
        let mut first = pt.line.0;
        while first > top && wraps(first - 1) {
            first -= 1;
        }
        let mut end = pt.line.0;
        while end < bottom && wraps(end) {
            end += 1;
        }
        let mut text = String::new();
        let mut at = 0;
        for l in first..=end {
            for c in 0..self.cols {
                if l == pt.line.0 && c == pt.column.0 {
                    at = text.len();
                }
                let cell = &grid[Line(l)][Column(c)];
                if !cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                    text.push(cell.c);
                }
            }
        }
        (text, at)
    }

    /// The text of the last `count` lines (the history included), one per line, the wrapped
    /// ones joined.
    pub fn recent_text(&self, count: usize) -> String {
        let grid = self.term.grid();
        let (top, bottom) = (-(grid.history_size() as i32), self.lines as i32 - 1);
        let first = (bottom - count as i32 + 1).max(top);
        let last = Column(self.cols - 1);
        let mut text = String::new();
        for l in first..=bottom {
            let row = &grid[Line(l)];
            let mut s = String::new();
            for c in 0..self.cols {
                let cell = &row[Column(c)];
                if !cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                    s.push(cell.c);
                }
            }
            text.push_str(s.trim_end());
            if !row[last].flags.contains(Flags::WRAPLINE) {
                text.push('\n');
            }
        }
        text
    }

    /// A program runs in the shell (it is not waiting at the prompt).
    pub fn busy(&self) -> bool {
        if self.exited {
            return false;
        }
        let pg = unsafe { libc::tcgetpgrp(self.pty.as_raw_fd()) };
        pg > 0 && pg != self.child.id() as i32
    }

    /// The line Ctrl+clicked (embedded), once.
    pub fn take_clicked(&mut self) -> Option<(String, usize)> {
        self.clicked.take()
    }

    /// Teclas especiais → bytes para o shell (padrão xterm, com modificadores).
    fn key_bytes(&self, key: Key, combo: &str) -> Option<Vec<u8>> {
        let parts: Vec<&str> = combo.split('+').collect();
        let last = *parts.last().unwrap_or(&"");
        let (shift, alt, ctrl) = (parts.contains(&"Shift"), parts.contains(&"Alt"), parts.contains(&"Ctrl"));
        // Código de modificador do xterm: 1 + Shift(1) + Alt(2) + Ctrl(4).
        let m = 1 + shift as u8 + 2 * alt as u8 + 4 * ctrl as u8;
        let app_cursor = self.term.mode().contains(TermMode::APP_CURSOR);
        let csi_letter = |c: char| -> Vec<u8> {
            if m > 1 {
                format!("\x1b[1;{m}{c}").into_bytes()
            } else if app_cursor {
                format!("\x1bO{c}").into_bytes()
            } else {
                format!("\x1b[{c}").into_bytes()
            }
        };
        let tilde = |n: u8| -> Vec<u8> { if m > 1 { format!("\x1b[{n};{m}~").into_bytes() } else { format!("\x1b[{n}~").into_bytes() } };
        let esc_prefix = |mut v: Vec<u8>| -> Vec<u8> {
            if alt {
                v.insert(0, 0x1b);
            }
            v
        };
        Some(match key {
            Key::Enter => esc_prefix(vec![b'\r']),
            Key::Backspace => esc_prefix(vec![if ctrl { 0x08 } else { 0x7f }]),
            Key::Tab if shift => b"\x1b[Z".to_vec(),
            Key::Tab => vec![b'\t'],
            Key::Escape => vec![0x1b],
            Key::Up => csi_letter('A'),
            Key::Down => csi_letter('B'),
            Key::Right => csi_letter('C'),
            Key::Left => csi_letter('D'),
            Key::Home => csi_letter('H'),
            Key::End => csi_letter('F'),
            Key::Delete => tilde(3),
            Key::PageUp => tilde(5),
            Key::PageDown => tilde(6),
            Key::Other => {
                // Ctrl+letra → caractere de controle (Ctrl+C = 0x03 …)
                if ctrl && !shift && last.len() == 1 {
                    let c = last.as_bytes()[0].to_ascii_uppercase();
                    if c.is_ascii_uppercase() || b"[\\]^_@".contains(&c) {
                        return Some(esc_prefix(vec![c & 0x1f]));
                    }
                }
                if ctrl && last == "space" {
                    return Some(vec![0]);
                }
                let f14 = |c: char| -> Vec<u8> { if m > 1 { format!("\x1b[1;{m}{c}").into_bytes() } else { format!("\x1bO{c}").into_bytes() } };
                match last {
                    "F1" => f14('P'),
                    "F2" => f14('Q'),
                    "F3" => f14('R'),
                    "F4" => f14('S'),
                    "F5" => tilde(15),
                    "F6" => tilde(17),
                    "F7" => tilde(18),
                    "F8" => tilde(19),
                    "F9" => tilde(20),
                    "F10" => tilde(21),
                    "F11" => tilde(23),
                    "F12" => tilde(24),
                    "Insert" => tilde(2),
                    _ => return None,
                }
            }
        })
    }

    /// Envia um evento de mouse ao programa (modo SGR ou o antigo X10).
    fn mouse_report(&mut self, button: u8, col: usize, row: usize, press: bool) {
        let mode = *self.term.mode();
        if mode.contains(TermMode::SGR_MOUSE) {
            let s = format!("\x1b[<{button};{};{}{}", col + 1, row + 1, if press { 'M' } else { 'm' });
            self.write(s.as_bytes());
        } else {
            let b = if press { button } else { 3 };
            let (x, y) = ((col + 33).min(255) as u8, (row + 33).min(255) as u8);
            self.write(&[0x1b, b'[', b'M', 32 + b, x, y]);
        }
    }

    /// Célula (coluna, linha visível) sob o ponteiro.
    fn cell_at(&self, x: f32, y: f32) -> (usize, usize) {
        let (cw, ch) = self.cell();
        let col = (((x - PAD) / cw).max(0.0) as usize).min(self.cols - 1);
        let row = (((y - PAD) / ch).max(0.0) as usize).min(self.lines - 1);
        (col, row)
    }

    fn paste(&mut self, text: &str) {
        let text = text.replace("\r\n", "\r").replace('\n', "\r");
        if self.term.mode().contains(TermMode::BRACKETED_PASTE) {
            self.write(b"\x1b[200~");
            self.write(text.as_bytes());
            self.write(b"\x1b[201~");
        } else {
            self.write(text.as_bytes());
        }
        self.term.scroll_display(Scroll::Bottom);
    }

    /// The alpha of the background (and of the scroll bar's track).
    fn bg_alpha(&self) -> u8 {
        // Embedded (the Glove Code): always opaque, with nothing to blur behind it.
        if self.embedded {
            return 255;
        }
        (self.opacity.clamp(0.5, 1.0) * 255.0).round() as u8
    }

    fn draw(&self, c: &mut Canvas, fonts_ui: &Fonts, area: Rect, accent: Color) {
        let (cw, ch) = self.cell();
        let (_, ascent) = self.mono.mono_metrics(self.px);
        let (tb, tf, tc) = (self.theme.bg, self.theme.fg, self.theme.cursor);
        // The background, translucent if asked (what is behind blurred by the compositor:
        // `Ui::blur_behind`); the programs' own cell colors and the text stay solid.
        c.fill_rect(area.x, area.y, area.w, area.h, &solid(rgba(tb.0, tb.1, tb.2, self.bg_alpha())));
        let content = self.term.renderable_content();
        let offset = content.display_offset as i32;
        let sel = content.selection;
        let cursor = content.cursor.point;
        let shape = content.cursor.shape;
        let show_cursor = content.mode.contains(TermMode::SHOW_CURSOR) && offset == 0 && shape != CursorShape::Hidden;
        let mut cursor_rect: Option<(f32, f32, f32, (u8, u8, u8))> = None;
        let mut buf = [0u8; 4];
        // Primeiro todos os fundos, depois as letras: o fundo da célula seguinte não
        // corta o pedaço de letra que passa da célula (itálico, ícones, blocos).
        let mut glyphs: Vec<(f32, f32, f32, (u8, u8, u8), char, Flags, Option<(u8, u8, u8)>)> = Vec::new();
        for cell in content.display_iter {
            let row = cell.point.line.0 + offset;
            if row < 0 || row as usize >= self.lines {
                continue;
            }
            let x = area.x + PAD + cell.point.column.0 as f32 * cw;
            let y = area.y + PAD + row as f32 * ch;
            let flags = cell.flags;
            if flags.contains(Flags::WIDE_CHAR_SPACER) {
                continue;
            }
            let bold = flags.contains(Flags::BOLD);
            let mut fg = self.color(cell.fg, true, bold);
            let mut bg = self.color(cell.bg, false, false);
            if flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut fg, &mut bg);
            }
            let selected = sel.as_ref().is_some_and(|s| s.contains(cell.point));
            let is_cursor = show_cursor && cell.point == cursor;
            let width = if flags.contains(Flags::WIDE_CHAR) { 2.0 * cw } else { cw };
            if selected {
                bg = { let l = lighten(accent, 0.6); ((l.red() * 255.0) as u8, (l.green() * 255.0) as u8, (l.blue() * 255.0) as u8) };
            }
            if is_cursor {
                if shape == CursorShape::Block {
                    std::mem::swap(&mut fg, &mut bg);
                    if bg == tb {
                        bg = tc;
                        fg = tb;
                    }
                    let _ = tf;
                } else {
                    // Barra, sublinhado ou bloco vazado: desenhado por cima depois.
                    cursor_rect = Some((x, y, width, fg));
                }
            }
            if bg != tb {
                c.fill_cell(x, y, width, ch, rgba(bg.0, bg.1, bg.2, 255));
            }
            let uc = cell.underline_color().map(|u| self.color(u, true, false));
            glyphs.push((x, y, width, fg, cell.c, flags, uc));
        }
        for (x, y, width, fg, chr, flags, uc) in glyphs {
            let bold = flags.contains(Flags::BOLD);
            if chr != ' ' && chr != '\t' && !flags.contains(Flags::HIDDEN) {
                let alpha = if flags.contains(Flags::DIM) { 150 } else { 255 };
                let col = rgba(fg.0, fg.1, fg.2, alpha);
                if !crate::blocks::draw(c, chr, x, y, width, ch, col) {
                    let s: &str = chr.encode_utf8(&mut buf);
                    self.mono.draw(c, s, x, y + ((ch - self.px * 1.17) / 2.0).max(0.0) + ascent, self.px, bold, col);
                }
            }
            if flags.intersects(Flags::ALL_UNDERLINES) {
                let uc = uc.unwrap_or(fg);
                let ink = solid(rgba(uc.0, uc.1, uc.2, 255));
                let uy = y + ch - 2.0;
                if flags.contains(Flags::UNDERCURL) {
                    // Sublinhado ondulado (erros do LSP etc.).
                    let mut pb = glove_ui::paint::tiny_skia::PathBuilder::new();
                    pb.move_to(x, uy);
                    let mut xx = x;
                    let step = (cw / 2.0).max(2.0);
                    let mut up = true;
                    while xx < x + width {
                        pb.quad_to(xx + step / 2.0, if up { uy - 2.0 } else { uy + 2.0 }, xx + step, uy);
                        xx += step;
                        up = !up;
                    }
                    c.stroke(pb.finish(), &ink, 1.0);
                } else if flags.contains(Flags::DOUBLE_UNDERLINE) {
                    c.fill_rect(x, uy - 2.0, width, 1.0, &ink);
                    c.fill_rect(x, uy, width, 1.0, &ink);
                } else if flags.contains(Flags::DOTTED_UNDERLINE) || flags.contains(Flags::DASHED_UNDERLINE) {
                    let dash = if flags.contains(Flags::DOTTED_UNDERLINE) { 1.0 } else { 3.0 };
                    let mut xx = x;
                    while xx < x + width {
                        c.fill_rect(xx, uy, dash, 1.0, &ink);
                        xx += dash * 2.0;
                    }
                } else {
                    c.fill_rect(x, uy, width, 1.0, &ink);
                }
            }
            if flags.contains(Flags::STRIKEOUT) {
                c.fill_rect(x, y + ch / 2.0, width, 1.0, &solid(rgba(fg.0, fg.1, fg.2, 255)));
            }
        }
        if let Some((x, y, width, col)) = cursor_rect {
            let ink = solid(rgba(col.0, col.1, col.2, 255));
            match shape {
                CursorShape::Beam => c.fill_rect(x, y, 2.0, ch, &ink),
                CursorShape::Underline => c.fill_rect(x, y + ch - 2.0, width, 2.0, &ink),
                _ => c.stroke(rrect(x + 0.5, y + 0.5, width - 1.0, ch - 1.0, 0.0), &ink, 1.0),
            }
        }
        if self.exited {
            let msg = tr!("[Processo concluído]");
            let tw = fonts_ui.measure(msg, 12.0, true);
            c.fill(rrect(area.x + area.w - tw - 30.0, area.y + area.h - 30.0, tw + 20.0, 22.0, 11.0), &solid(rgba(0, 0, 0, 150)));
            fonts_ui.draw(c, msg, area.x + area.w - tw - 20.0, area.y + area.h - 14.0, 12.0, true, Color::WHITE);
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Encerra o shell junto com a janela.
        unsafe { libc::kill(self.child.id() as i32, libc::SIGHUP) };
        let _ = self.child.try_wait();
    }
}

impl Session {
    /// Lê o que o shell escreveu. Falso quando ele terminou.
    fn read_pty(&mut self) -> bool {
        let mut buf = [0u8; 65536];
        loop {
            let n = unsafe { libc::read(self.pty.as_raw_fd(), buf.as_mut_ptr() as *mut _, buf.len()) };
            if n > 0 {
                self.parser.advance(&mut self.term, &buf[..n as usize]);
                continue;
            }
            let err = std::io::Error::last_os_error();
            if n < 0 && err.kind() == std::io::ErrorKind::WouldBlock {
                break;
            }
            if n < 0 && err.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            // Fim (shell saiu) ou erro.
            self.exited = true;
            let _ = self.child.try_wait();
            self.handle_events();
            return false;
        }
        self.handle_events();
        true
    }

    /// The descriptor of the shell's output (watch it; then call [`Session::read`]).
    pub fn fd(&self) -> RawFd {
        self.pty.as_raw_fd()
    }

    /// Reads what the shell wrote. False when it ended.
    pub fn read(&mut self) -> bool {
        self.read_pty()
    }

    /// The title the shell gave (the running program, the folder).
    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn exited(&self) -> bool {
        self.exited
    }

    pub fn set_font_size(&mut self, px: f32) {
        self.px = px.clamp(6.0, 48.0);
    }

    /// The colors of the app it is in (the Glove Code: those of the editor), with the
    /// light or the dark colors of the programs.
    pub fn set_colors(&mut self, bg: (u8, u8, u8), fg: (u8, u8, u8), dark: bool) {
        if self.theme.bg == bg && self.theme.fg == fg {
            return;
        }
        let mut t = glove_config::term_theme(if dark { "pro" } else { "basic" });
        t.bg = bg;
        t.fg = fg;
        t.cursor = fg;
        self.theme = t;
    }

    /// Sends the bytes to the shell as keys (`\x03` is Ctrl+C, `\r` is Enter).
    pub fn send_keys(&mut self, bytes: &[u8]) {
        self.write(bytes);
        self.term.scroll_display(Scroll::Bottom);
    }

    /// Types `text` in the shell (as if pasted).
    pub fn send_text(&mut self, text: &str) {
        self.paste(text);
    }

    /// Desenha a sessão abaixo de `top` (a faixa de abas) e trata as teclas e o mouse.
    fn ui(&mut self, ui: &mut Ui, top: f32) {
        let r = Rect::new(0.0, top, ui.c.w, ui.c.h - top);
        self.ui_in(ui, r, true, &|_| false);
    }

    /// The session in `r` (the scroll bar included). With `keys`, the keyboard goes to the
    /// shell, except the combos `skip` takes (the shortcuts of the app around it).
    pub fn ui_in(&mut self, ui: &mut Ui, r: Rect, keys: bool, skip: &dyn Fn(&str) -> bool) {
        let (w, h) = (r.w, r.h);
        let top = r.y;
        self.resize(w, h);
        let area = Rect::new(r.x, top, w - 15.0, h);

        if keys {
            // Colar que chegou
            if let Some(t) = ui.take_paste() {
                self.paste(&t);
            }
            // Arquivos ou pastas soltos aqui: o caminho completo, entre aspas se preciso
            // (como no Terminal do Mac), seguido de um espaço.
            ui.drop_as_copy();
            if let Some((paths, _)) = ui.take_drop() {
                let text: Vec<String> = paths.iter().map(|p| shell_quote(&p.to_string_lossy())).collect();
                self.paste(&format!("{} ", text.join(" ")));
            }
        }
        // Teclado: atalhos do Terminal primeiro, o resto vai para o shell.
        if !self.embedded && ui.menu_actions().iter().any(|a| a == "prefs") {
            // Preferências do Terminal: o painel Terminal das Preferências do Glove.
            let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("glove-prefs"))).filter(|p| p.is_file());
            spawn_reaped(std::process::Command::new(exe.unwrap_or_else(|| "glove-prefs".into())).arg("terminal"));
        }
        let pressed: Vec<_> = if keys { ui.keys().to_vec() } else { Vec::new() };
        for k in &pressed {
            // Teclas das abas: são da janela, não do shell.
            if (!self.embedded && TAB_KEYS.contains(&k.combo.as_str())) || skip(&k.combo) {
                continue;
            }
            match k.combo.as_str() {
                "Ctrl+Shift+C" => {
                    if let Some(t) = self.term.selection_to_string() {
                        ui.copy(&t);
                    }
                    continue;
                }
                "Ctrl+Shift+V" => {
                    ui.request_paste();
                    continue;
                }
                "Ctrl+Shift+N" if !self.embedded => {
                    // By the name of the link: the running program is glove-apps, one binary for every app.
                    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("glove-term"))).filter(|p| p.is_file()).unwrap_or_else(|| "glove-term".into());
                    spawn_reaped(&mut std::process::Command::new(exe));
                    continue;
                }
                "Ctrl+Shift+equal" | "Ctrl+Shift+plus" | "Ctrl+equal" => {
                    self.px = (self.px + 1.0).min(32.0);
                    continue;
                }
                "Ctrl+minus" | "Ctrl+Shift+minus" => {
                    self.px = (self.px - 1.0).max(8.0);
                    continue;
                }
                "Ctrl+Shift+K" => {
                    // Limpa o histórico de rolagem.
                    self.term.grid_mut().clear_history();
                    continue;
                }
                "Shift+Page_Up" | "Shift+Prior" => {
                    self.term.scroll_display(Scroll::PageUp);
                    continue;
                }
                "Shift+Page_Down" | "Shift+Next" => {
                    self.term.scroll_display(Scroll::PageDown);
                    continue;
                }
                _ => {}
            }
            if let Some(bytes) = self.key_bytes(k.key, &k.combo) {
                self.term.scroll_display(Scroll::Bottom);
                self.write(&bytes);
            }
        }
        // Enter, Tab, Backspace etc. já foram enviados como teclas acima.
        let typed: String = if keys { ui.typed().chars().filter(|c| !c.is_control()).collect() } else { String::new() };
        if !typed.is_empty() {
            self.term.scroll_display(Scroll::Bottom);
            if ui.mods().alt {
                self.write(b"\x1b");
            }
            self.write(typed.as_bytes());
        }

        if let Some(t) = self.pending_copy.take() {
            ui.copy(&t);
        }

        let resp = ui.hit(area);
        let mode = *self.term.mode();
        let wheel = ui.scroll_in(area);
        // A posição só importa com botão ou roda (ler à toa faz todo movimento redesenhar).
        let (px, py) = if resp.pressed || resp.down || wheel != 0.0 { ui.pointer() } else { (-1.0, -1.0) };
        let (px, py) = (px - r.x, py - top);
        let to_program = mode.intersects(TermMode::MOUSE_MODE) && !ui.mods().shift;
        // Ctrl+click on a web address opens it (also over programs that take the mouse).
        let link = if resp.pressed && ui.mods().ctrl { self.link_at(px, py) } else { None };
        if let Some(url) = link {
            glove_ui::links::open_url(&url);
        } else if resp.pressed && ui.mods().ctrl && self.embedded {
            self.clicked = Some(self.line_at(px, py));
        } else if to_program {
            // O programa (vim, htop…) recebe cliques, arrasto e roda.
            let (col, row) = self.cell_at(px, py);
            if resp.pressed {
                self.mouse_report(0, col, row, true);
                self.mouse_down = Some((col, row));
            } else if resp.down {
                if ui.moved() && mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) && self.mouse_down != Some((col, row)) {
                    self.mouse_report(32, col, row, true);
                    self.mouse_down = Some((col, row));
                }
            } else if self.mouse_down.take().is_some() {
                self.mouse_report(0, col, row, false);
            }
            if wheel != 0.0 {
                let n = (wheel / 15.0 * 3.0).round() as i32;
                for _ in 0..n.unsigned_abs().max(1) {
                    self.mouse_report(if wheel < 0.0 { 64 } else { 65 }, col, row, true);
                }
            }
        } else {
            // Selecionar arrastando; clique duplo seleciona a palavra.
            if resp.pressed {
                let (pt, side) = self.point_at(px, py);
                let ty = if resp.double { SelectionType::Semantic } else { SelectionType::Simple };
                self.term.selection = Some(Selection::new(ty, pt, side));
                self.selecting = true;
            } else if resp.down && self.selecting {
                let (pt, side) = self.point_at(px, py);
                if let Some(s) = self.term.selection.as_mut() {
                    s.update(pt, side);
                }
            } else if !resp.down {
                if self.selecting && self.term.selection.as_ref().and_then(|s| s.to_range(&self.term)).is_none() {
                    self.term.selection = None;
                }
                self.selecting = false;
            }
            if wheel != 0.0 {
                let lines = (wheel / 15.0 * 3.0).round() as i32;
                if mode.contains(TermMode::ALT_SCREEN) {
                    // Tela cheia sem mouse (ex.: less): a roda vira setas.
                    let seq: &[u8] = if lines > 0 { b"\x1b[B" } else { b"\x1b[A" };
                    for _ in 0..lines.unsigned_abs() {
                        self.write(seq);
                    }
                } else {
                    self.term.scroll_display(Scroll::Delta(-lines));
                }
            }
        }

        // Título
        let title = format!("{} — {}×{}", self.title, self.cols, self.lines);
        if !self.embedded && title != self.last_title {
            ui.set_title(&title);
            self.last_title = title;
        }

        let accent = ui.theme.accent;
        let fonts = ui.fonts;
        self.draw(ui.c, fonts, area, accent);

        // Barra de rolagem (indica a posição no histórico), até o fim da janela: o canto de
        // baixo não fica sem nada (o fundo do Terminal é dele, transparente ali).
        let sb = Rect::new(r.x + w - 15.0, top, 15.0, h);
        let a = self.bg_alpha();
        let hist = self.term.grid().history_size();
        let thumb = (hist > 0).then(|| {
            let total = (hist + self.lines) as f32;
            let th = (sb.h * self.lines as f32 / total).max(28.0);
            let off = self.term.grid().display_offset() as f32;
            (sb.y + (sb.h - th) * (1.0 - off / hist as f32), th)
        });
        if self.embedded {
            // In the Glove Code: flat, only solid rectangles (the GPU draws them by itself;
            // the panel slides without painting anything on the CPU).
            // The colors of the terminal's own background, a little lighter (or darker).
            let (r0, g0, b0) = self.theme.bg;
            let dark = (r0 as u32 + g0 as u32 + b0 as u32) < 384;
            let shift = |v: u8, d: i32| (v as i32 + if dark { d } else { -d }).clamp(0, 255) as u8;
            let tone = |d: i32| rgba(shift(r0, d), shift(g0, d), shift(b0, d), 255);
            ui.c.fill_rect(sb.x, sb.y, sb.w, sb.h, &solid(tone(10)));
            ui.c.vline(sb.x, sb.y, sb.h, tone(28));
            if let Some((ty, th)) = thumb {
                ui.c.fill_rect(sb.x + 4.0, ty + 2.0, sb.w - 7.0, th - 4.0, &solid(tone(70)));
            }
        } else {
            ui.c.fill_rect(sb.x, sb.y, sb.w, sb.h, &linear(sb.x, 0.0, sb.x + sb.w, 0.0, &[(0.0, rgba(210, 210, 214, a)), (0.5, rgba(240, 240, 242, a)), (1.0, rgba(220, 220, 224, a))]));
            ui.c.vline(sb.x, sb.y, sb.h, rgba(150, 150, 156, a));
            if let Some((ty, th)) = thumb {
                gel_rect(ui.c, sb.x + 2.0, ty + 1.0, sb.w - 3.0, th - 2.0, (sb.w - 3.0) / 2.0, accent);
            }
        }
    }

}

/// Teclas das abas (tratadas pela janela antes do shell).
const TAB_KEYS: &[&str] = &["Ctrl+Shift+T", "Ctrl+Shift+W", "Ctrl+Page_Down", "Ctrl+Next", "Ctrl+Page_Up", "Ctrl+Prior", "Ctrl+Tab", "Ctrl+Shift+ISO_Left_Tab", "Ctrl+Shift+Tab"];

/// A janela do Terminal: uma ou mais abas, cada uma com o seu shell.
struct Terminal {
    tabs: Vec<Session>,
    cur: usize,
}

impl Terminal {
    fn new_tab(&mut self, ui: &mut Ui) {
        match Session::new(false) {
            Ok(mut s) => {
                s.px = self.tabs[self.cur].px;
                ui.watch_fd(s.pty.as_raw_fd());
                self.tabs.push(s);
                self.cur = self.tabs.len() - 1;
            }
            Err(e) => eprintln!("glove-term: {e}"),
        }
    }

    fn close_tab(&mut self, i: usize, ui: &mut Ui) {
        if self.tabs.len() <= 1 {
            ui.close = true;
            return;
        }
        self.tabs.remove(i);
        if self.cur >= self.tabs.len() || self.cur > i {
            self.cur = self.cur.saturating_sub(1).min(self.tabs.len() - 1);
        }
    }
}

impl App for Terminal {
    /// The shell paints its own background, translucent if asked (no window stripes under it).
    fn paints_background(&self) -> bool {
        true
    }

    /// Preferências mudaram: o tema de cores vale na hora, em todas as abas.
    fn config_changed(&mut self) {
        let cfg = glove_config::Config::load();
        let theme = glove_config::term_theme(&cfg.terminal_theme);
        for t in &mut self.tabs {
            t.theme = theme.clone();
            t.opacity = cfg.terminal_opacity.clamp(0.5, 1.0);
            t.blur = cfg.terminal_blur;
        }
    }

    fn watch_fd(&self) -> Option<RawFd> {
        self.tabs.first().map(|t| t.pty.as_raw_fd())
    }

    fn fd_ready_on(&mut self, fd: RawFd) -> bool {
        match self.tabs.iter_mut().find(|t| t.pty.as_raw_fd() == fd) {
            Some(t) => t.read_pty(),
            // A aba já fechou.
            None => false,
        }
    }

    fn ui(&mut self, ui: &mut Ui) {
        let n = self.tabs.len();
        for k in ui.keys().to_vec() {
            match k.combo.as_str() {
                "Ctrl+Shift+T" => self.new_tab(ui),
                "Ctrl+Shift+W" => {
                    let c = self.cur;
                    self.close_tab(c, ui);
                }
                "Ctrl+Page_Down" | "Ctrl+Next" | "Ctrl+Tab" => self.cur = (self.cur + 1) % n.max(1),
                "Ctrl+Page_Up" | "Ctrl+Prior" | "Ctrl+Shift+ISO_Left_Tab" | "Ctrl+Shift+Tab" => self.cur = (self.cur + n.max(1) - 1) % n.max(1),
                _ => {}
            }
            if ui.close {
                return;
            }
        }
        self.cur = self.cur.min(self.tabs.len() - 1);
        let w = ui.c.w;
        let top = if self.tabs.len() > 1 { glove_ui::TAB_STRIP_H } else { 0.0 };
        if top > 0.0 {
            let titles: Vec<String> = self.tabs.iter().map(|t| t.title.clone()).collect();
            match ui.tab_strip(Rect::new(0.0, 0.0, w, top), &titles, self.cur) {
                Some(glove_ui::TabAction::Select(i)) => self.cur = i,
                Some(glove_ui::TabAction::Close(i)) => self.close_tab(i, ui),
                Some(glove_ui::TabAction::New) => self.new_tab(ui),
                None => {}
            }
            if ui.close {
                return;
            }
        }
        let cur = self.cur.min(self.tabs.len() - 1);
        // Translucent: what is behind the window blurred by the Glove (on the GPU).
        let t = &self.tabs[cur];
        ui.blur_behind(t.blur && t.opacity < 1.0);
        self.tabs[cur].ui(ui, top);
        // Tamanho da fonte vale para todas as abas.
        let px = self.tabs[cur].px;
        for t in &mut self.tabs {
            t.px = px;
        }
    }

    fn menus(&self) -> Vec<Menu> {
        let sel = self.tabs[self.cur.min(self.tabs.len() - 1)].term.selection.is_some();
        vec![
            Menu::app(vec![MenuItem::new("prefs", tr!("Preferências…"), "")]),
            Menu::new(
                "Shell",
                vec![
                    MenuItem::new("new", tr!("Nova janela"), "Ctrl+Shift+N"),
                    MenuItem::new("new-tab", tr!("Nova aba"), "Ctrl+Shift+T"),
                    MenuItem::Separator,
                    MenuItem::new("next-tab", tr!("Próxima aba"), "Ctrl+Page_Down").enabled(self.tabs.len() > 1),
                    MenuItem::new("prev-tab", tr!("Aba anterior"), "Ctrl+Page_Up").enabled(self.tabs.len() > 1),
                    MenuItem::Separator,
                    MenuItem::new("close", if self.tabs.len() > 1 { tr!("Fechar aba") } else { tr!("Fechar") }, "Ctrl+Shift+W"),
                ],
            ),
            Menu::new(
                tr!("Editar"),
                vec![
                    MenuItem::new("copy", tr!("Copiar"), "Ctrl+Shift+C").enabled(sel),
                    MenuItem::new("paste", tr!("Colar"), "Ctrl+Shift+V"),
                    MenuItem::Separator,
                    MenuItem::new("clear", tr!("Limpar histórico"), "Ctrl+Shift+K"),
                ],
            ),
            Menu::new(tr!("Fonte"), vec![MenuItem::new("bigger", tr!("Aumentar"), "Ctrl+equal"), MenuItem::new("smaller", tr!("Diminuir"), "Ctrl+minus")]),
        ]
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
    let term = match Session::new(true) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("glove-term: não consegui abrir o terminal: {e}");
            std::process::exit(1);
        }
    };
    let (cw, ch) = term.cell();
    let size = ((80.0 * cw + 2.0 * PAD + 15.0).ceil() as u32, (24.0 * ch + 2.0 * PAD).ceil() as u32);
    let opts = WindowOptions { title: tr!("Terminal").into(), app_id: "glove.Terminal".into(), size, fixed: false, min_size: None };
    if let Err(e) = run(opts, Terminal { tabs: vec![term], cur: 0 }) {
        eprintln!("glove-term: {e}");
    }
}

/// Caminho pronto para o shell: sem aspas se só tiver caracteres seguros; senão
/// entre aspas simples (com ' escapado como '\'').
fn shell_quote(s: &str) -> String {
    let safe = !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || "/._-+,:@%=".contains(c));
    if safe {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod drop_tests {
    #[test]
    fn caminhos_para_o_shell() {
        assert_eq!(super::shell_quote("/home/ana/notas.txt"), "/home/ana/notas.txt");
        assert_eq!(super::shell_quote("/home/ana/Área de trabalho"), "'/home/ana/Área de trabalho'");
        assert_eq!(super::shell_quote("/tmp/it's"), "'/tmp/it'\\''s'");
    }
}
