//! The assistant that writes a firmware: the file, the risks, the writing mode, one half at a
//! time. Nothing is written before the name of the keyboard is typed; the writing itself is
//! in `glove-keyboard`, which only goes on with a single new disk of the chip.

use glove_keyboard::boot::Failed;
use glove_keyboard::uf2::{Image, Refused};
use glove_keyboard::worker::{CopyError, Flash};

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Step {
    #[default]
    File,
    Risk,
    /// Asks for the writing mode.
    Mode,
    Writing,
    ComingBack,
    /// The first half is ready.
    Half,
    Done,
    NotBack,
    Failed,
}

/// The copy of the configuration made before.
#[derive(Default)]
pub(super) enum Copied {
    #[default]
    No,
    Asked,
    Yes(PathBuf),
    Failed(String),
}

#[derive(Default)]
pub(super) struct Flasher {
    want: bool,
    pub step: Step,
    /// Place, name and number of the keyboard; `None`: one in the writing mode already.
    pub board: Option<(String, String, u64)>,
    picker: Option<FileBrowser>,
    pub image: Option<(String, Arc<Image>)>,
    refused: Option<String>,
    pub split: bool,
    second: bool,
    pub copy: Copied,
    /// Goes on without the copy.
    pub without: bool,
    pub typed: String,
    /// Disks that were there before, and that came since.
    disks: (usize, usize),
    progress: (usize, usize),
    failed: String,
    /// The model that came back, and whether it lost something the copy has.
    back: Option<u64>,
    pub missing: bool,
    /// After a write that failed: the keyboard is not there to be chosen or copied again.
    recovering: bool,
}

fn refused_text(r: &Refused) -> String {
    match r {
        Refused::NotUf2 => tr!("Este arquivo não é um firmware no formato UF2.").into(),
        Refused::Incomplete => tr!("O arquivo está incompleto. Baixe-o de novo.").into(),
        Refused::OtherChip(_) => tr!("Este firmware é de outro chip. O Glove só grava teclados com o chip RP2040.").into(),
        Refused::Outside => tr!("Este arquivo escreve fora da memória do firmware: não é o firmware de um teclado.").into(),
        Refused::NoStart => tr!("Falta o começo do firmware neste arquivo: o teclado não ligaria com ele.").into(),
        Refused::Repeated | Refused::Damaged => tr!("O arquivo está danificado. Baixe-o de novo.").into(),
        Refused::TooBig => tr!("O arquivo é maior que a memória do chip.").into(),
        Refused::Io(why) => tr!("Não deu para ler o arquivo: {}", why),
    }
}

fn failed_text(f: &Failed) -> String {
    match f {
        Failed::Mount(why) => tr!("Não deu para abrir o disco de gravação, e nada foi escrito. {}", why),
        Failed::NotTheChip => tr!("O disco que apareceu não é o de um RP2040, e nada foi escrito nele.").into(),
        Failed::Cut(why) => tr!("A gravação parou no meio: o teclado não vai funcionar até ser gravado de novo. {}", why),
    }
}

/// Only letters and digits count, whatever the size.
fn plain(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

const LETTERS: [&str; 3] = ["1234567890", "qwertyuiop", "asdfghjkl"];
const LAST: &str = "zxcvbnm";

impl Flasher {
    /// Something is waiting or being written.
    pub fn busy(&self) -> bool {
        matches!(self.step, Step::Mode | Step::Writing | Step::ComingBack)
    }

    /// What has to be typed: the model, the last word of the name.
    pub fn word(&self) -> String {
        let name = self.board.as_ref().map_or("", |b| b.1.as_str());
        let ok = |w: &&str| plain(w).len() >= 3 && w.is_ascii();
        name.split_whitespace().next_back().filter(ok).unwrap_or("RP2040").to_string()
    }

    pub fn confirmed(&self) -> bool {
        let safe = matches!(self.copy, Copied::Yes(_)) || (self.without && !matches!(self.copy, Copied::No | Copied::Asked));
        safe && self.image.is_some() && plain(&self.typed) == plain(&self.word())
    }

    pub fn copied(&mut self, id: &str, r: Result<PathBuf, CopyError>) {
        if self.step == Step::Risk && matches!(self.copy, Copied::Asked) && self.board.as_ref().is_some_and(|b| b.0 == id) {
            self.copy = match r {
                Ok(p) => Copied::Yes(p),
                Err(CopyError::Keyboard(e)) => Copied::Failed(error_text(&e)),
                Err(CopyError::File(why)) => Copied::Failed(why),
            };
        }
    }

    pub fn load(&mut self, path: &std::path::Path) {
        (self.image, self.refused) = match Image::load(path) {
            Ok(i) => (Some((path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), Arc::new(i))), None),
            Err(r) => (None, Some(refused_text(&r))),
        };
    }
}

/// The two buttons at the bottom. 0: the left one; 1: the right one.
fn bar(ui: &mut Ui, left: &str, right: &str, on: bool) -> Option<usize> {
    let (w, h) = (ui.c.w, ui.c.h);
    let mut go = None;
    ui.area(Rect::new(0.0, h - 56.0, w, 4.0), |ui| ui.separator());
    if !left.is_empty() {
        ui.area(Rect::new(24.0, h - 40.0, 300.0, 28.0), |ui| {
            if ui.button(left) {
                go = Some(0);
            }
        });
    }
    if !right.is_empty() {
        let bw = (ui.text_width(right, 13.0, false) + 32.0).max(70.0).ceil();
        ui.area(Rect::new(w - 24.0 - bw, h - 40.0, bw, 28.0), |ui| {
            if ui.default_button_on(right, on) {
                go = Some(1);
            }
        });
    }
    go
}

impl Keyboards {
    pub fn take_flash(&mut self) -> bool {
        std::mem::take(&mut self.flash.want)
    }

    pub(super) fn flash_open(&mut self) {
        // One being written goes on being shown.
        if !self.flash.busy() {
            self.flash = Flasher::default();
            self.flash_board(0);
        }
        self.flash.want = true;
    }

    /// The keyboards that can be written: the ones known, and the one that only shows its disk.
    fn flash_boards(&self) -> Vec<(String, String, u64)> {
        self.boards.iter().filter(|b| shown(b)).map(|b| (b.dev.id.clone(), name(&b.dev).to_string(), b.state.as_ref().map_or(0, |s| s.uid))).collect()
    }

    fn flash_board(&mut self, i: usize) {
        self.flash.board = self.flash_boards().into_iter().nth(i);
    }

    pub fn flash_closed(&mut self) {
        if self.flash.step == Step::Mode
            && let Some(w) = &self.worker
        {
            w.disarm();
        }
        // What is being written cannot be stopped: it is there if the window is opened again.
        if !matches!(self.flash.step, Step::Writing | Step::ComingBack) {
            self.flash = Flasher::default();
        }
    }

    pub(super) fn flash_step(&mut self, f: Flash) {
        let to = match f {
            Flash::Waiting { old, new } => {
                self.flash.disks = (old, new);
                return;
            }
            Flash::Writing { done, total } => {
                self.flash.progress = (done, total);
                Step::Writing
            }
            Flash::Written => Step::ComingBack,
            Flash::Back { id } => {
                self.flash.back = self.boards.iter().find(|b| b.dev.id == id).and_then(|b| Some(b.state.as_ref().ok()?.uid));
                self.flash_compare();
                if self.flash.split && !self.flash.second { Step::Half } else { Step::Done }
            }
            Flash::NotBack => Step::NotBack,
            Flash::Failed(e) => {
                self.flash.failed = failed_text(&e);
                Step::Failed
            }
        };
        self.flash.step = to;
    }

    /// Is something of the copy not in the keyboard now? The halves have a configuration each:
    /// it is asked again when the cable goes to the other one.
    pub(super) fn flash_compare(&mut self) {
        if let (Copied::Yes(p), Some(now)) = (&self.flash.copy, self.flash_back().and_then(|b| b.state.as_ref().ok())) {
            self.flash.missing = Profile::load(p).is_ok_and(|f| !f.plan(now).changes.is_empty());
        }
    }

    /// The keyboard written, if it is connected.
    fn flash_back(&self) -> Option<&Board> {
        let uid = self.flash.back?;
        self.boards.iter().find(|b| b.state.as_ref().is_ok_and(|s| s.uid == uid))
    }

    /// From here the first new disk of the chip is written.
    pub(super) fn flash_arm(&mut self) {
        if let (Some(w), Some((_, image)), true) = (&self.worker, &self.flash.image, self.flash.confirmed()) {
            w.arm(image.clone(), self.flash.board.as_ref().map(|b| b.2).filter(|u| *u != 0));
            (self.flash.step, self.flash.disks, self.flash.progress) = (Step::Mode, (0, 0), (0, 0));
        }
    }

    pub fn flash_window(&mut self, ui: &mut Ui) {
        let (w, h) = (ui.c.w, ui.c.h);
        ui.c.fill_rect(0.0, 0.0, w, h, &solid(ui.theme.body_a));
        if let Some(fb) = &mut self.flash.picker
            && let Some(c) = ui.file_sheet(fb)
        {
            self.flash.picker = None;
            if let Choice::Picked(p) = c {
                self.flash.load(&p);
            }
            ui.redraw = true;
        }
        let r = Rect::new(24.0, 20.0, w - 48.0, h - 84.0);
        let was = self.flash.step;
        match was {
            Step::File => self.flash_file(ui, r),
            Step::Risk => self.flash_risk(ui, r),
            Step::Mode => self.flash_mode(ui, r),
            Step::Writing | Step::ComingBack => self.flash_writing(ui, r),
            Step::Half => {
                ui.area(r, |ui| {
                    ui.heading(tr!("A primeira metade está pronta"));
                    ui.paragraph(tr!("Ela voltou e respondeu. Agora a outra metade recebe o mesmo arquivo:"));
                    ui.space(8.0);
                    ui.paragraph(tr!("1. Tire o cabo USB desta metade."));
                    ui.paragraph(tr!("2. Só com o USB fora, ligue ou desligue o cabo entre as metades, se precisar."));
                    ui.paragraph(tr!("3. Clique em Continuar. O Glove diz quando conectar a outra metade."));
                });
                if bar(ui, "", tr!("Continuar"), true) == Some(1) {
                    self.flash.second = true;
                    self.flash_arm();
                }
            }
            Step::Done => self.flash_done(ui, r),
            Step::NotBack | Step::Failed => self.flash_recover(ui, r),
        }
        ui.redraw |= was != self.flash.step;
    }

    fn flash_file(&mut self, ui: &mut Ui, r: Rect) {
        let recovering = self.flash.recovering;
        let boards = if recovering { self.flash.board.iter().cloned().collect() } else { self.flash_boards() };
        // The one chosen may have been taken out and put back.
        if self.flash.board.as_ref().is_none_or(|b| !boards.contains(b)) {
            self.flash.board = boards.first().cloned();
        }
        let mut pick = false;
        ui.area(r, |ui| {
            ui.heading(tr!("Gravar firmware no teclado"));
            ui.label_ex(tr!("Experimental: ainda não testado em um teclado real"), 13.0, true, ui.theme.text);
            ui.space(4.0);
            ui.paragraph(tr!("O firmware é o programa que roda dentro do teclado. Troque-o só se precisar, com um arquivo .uf2 feito para o seu modelo. Para mudar teclas, macros e ajustes, não é preciso gravar firmware."));
            ui.space(4.0);
            ui.paragraph(tr!("Só funciona em teclados com o chip RP2040. O Glove não baixa nem sugere firmware."));
            ui.space(14.0);
            ui.form_row(tr!("Teclado"), 110.0, |ui| {
                if boards.is_empty() {
                    ui.label(if self.in_boot > 0 { tr!("no modo de gravação, sem nome") } else { tr!("nenhum conectado") });
                } else {
                    let names: Vec<String> = boards.iter().map(|b| b.1.clone()).collect();
                    let mut i = boards.iter().position(|b| Some(b) == self.flash.board.as_ref()).unwrap_or(0);
                    if ui.popup(&mut i, &names, 340.0) {
                        self.flash.board = boards.get(i).cloned();
                    }
                }
            });
            ui.space(6.0);
            ui.form_row("", 110.0, |ui| {
                ui.checkbox(&mut self.flash.split, tr!("É dividido em duas metades"));
            });
            ui.space(6.0);
            ui.form_row(tr!("Arquivo"), 110.0, |ui| {
                pick = ui.button(tr!("Escolher Arquivo…"));
            });
            ui.space(12.0);
            if let Some((name, image)) = &self.flash.image {
                ui.label_ex(name, 13.0, true, ui.theme.text);
                ui.paragraph(&tr!("Firmware para o RP2040, completo, com {} KB.", image.size().div_ceil(1024)));
                ui.paragraph(if self.flash.board.as_ref().is_some_and(|b| b.2 != 0 && image.is_for(b.2)) {
                    tr!("Ele traz o identificador deste modelo de teclado.")
                } else {
                    tr!("Não deu para confirmar que ele é deste modelo. Confira a origem do arquivo: um firmware de outro teclado deixa as teclas trocadas ou mudas.")
                });
            }
            if let Some(why) = &self.flash.refused {
                ui.label_ex(tr!("Este arquivo não pode ser gravado"), 13.0, true, ui.theme.text);
                ui.paragraph(why);
            }
        });
        if pick {
            self.flash.picker = Some(FileBrowser::open(None, &["uf2"]));
        }
        let on = self.flash.image.is_some() && (recovering || self.flash.board.is_some() || self.in_boot > 0) && self.idle();
        match bar(ui, tr!("Cancelar"), tr!("Continuar"), on) {
            Some(0) => ui.close = true,
            Some(_) => self.flash_risks(),
            None => {}
        }
        ui.redraw |= pick;
    }

    /// To the risks, with the copy asked for.
    pub(super) fn flash_risks(&mut self) {
        let f = &mut self.flash;
        (f.step, f.without) = (Step::Risk, false);
        f.typed.clear();
        if f.recovering {
            return;
        }
        f.copy = match (&f.board, &self.worker, data_folder()) {
            (Some(b), Some(w), Some(d)) => {
                w.copy(&b.0, d);
                Copied::Asked
            }
            _ => Copied::Failed(tr!("O teclado não está respondendo.").into()),
        };
    }

    fn flash_risk(&mut self, ui: &mut Ui, r: Rect) {
        let word = self.flash.word();
        let f = &mut self.flash;
        let board = f.board.as_ref().map_or(tr!("no modo de gravação, sem nome"), |b| b.1.as_str());
        let file = f.image.as_ref().map_or("", |i| i.0.as_str());
        ui.danger_panel(Rect::new(r.x, r.y, r.w, 326.0), tr!("Gravar firmware pode deixar o teclado sem funcionar"), |ui| {
            ui.label_ex(tr!("Experimental: ainda não testado em um teclado real"), 13.0, true, ui.theme.text);
            ui.label_ex(&tr!("Teclado: {}", board), 13.0, true, ui.theme.text);
            ui.label_ex(&tr!("Arquivo: {}", file), 13.0, true, ui.theme.text);
            ui.space(5.0);
            for t in [
                tr!("• Com o arquivo errado, ou se o cabo sair no meio, o teclado para de funcionar até ser gravado de novo."),
                tr!("• O firmware de agora não é copiado: tenha à mão o arquivo original do seu teclado."),
                tr!("• As teclas, as macros e os ajustes podem ser apagados."),
                tr!("• O teclado não digita durante a gravação. Deixe outro conectado; sem outro, tudo aqui funciona pelo mouse."),
            ] {
                ui.paragraph(t);
            }
            ui.space(5.0);
            ui.paragraph(tr!("Se der errado: conecte o cabo segurando o botão BOOT do teclado e grave o arquivo original. Esse modo fica no próprio chip, e um firmware errado não o apaga."));
        });
        ui.area(Rect::new(r.x, r.y + 334.0, r.w, 62.0), |ui| match &f.copy {
            Copied::Yes(p) => ui.paragraph(&tr!("A cópia da configuração foi salva e conferida: {}", p.file_name().unwrap_or_default().to_string_lossy())),
            Copied::Failed(why) => {
                ui.paragraph(&tr!("Não deu para copiar a configuração. {}", why));
                ui.checkbox(&mut f.without, tr!("Continuar sem a cópia: aceito perder as teclas, as macros e os ajustes"));
            }
            _ => ui.paragraph(tr!("Copiando a configuração do teclado…")),
        });
        let y = r.y + 402.0;
        ui.area(Rect::new(r.x, y, r.w, 22.0), |ui| ui.label(&tr!("Para liberar a gravação, digite {}:", word)));
        ui.text_field_in(Rect::new(r.x, y + 26.0, 260.0, 24.0), &mut f.typed, true);
        // The same with the mouse, for who has only this keyboard.
        let key = |ui: &mut Ui, x: f32, y: f32, w: f32, t: &str| cap(ui, Rect::new(x, y, w, 24.0), Turn::default(), &Label { main: t.into(), ..Default::default() }, Look::Plain, 0.85, false);
        let (x0, y0) = (r.x + 290.0, y - 2.0);
        for (row, line) in LETTERS.iter().chain([&LAST]).enumerate() {
            for (i, c) in line.chars().enumerate() {
                if key(ui, x0 + row as f32 * 10.0 + i as f32 * 36.0, y0 + row as f32 * 27.0, 33.0, &c.to_string()) {
                    f.typed.push(c);
                    ui.redraw = true;
                }
            }
        }
        if key(ui, x0 + 30.0 + 7.0 * 36.0, y0 + 81.0, 60.0, "⌫") {
            f.typed.pop();
            ui.redraw = true;
        }
        match bar(ui, tr!("Voltar"), tr!("Gravar Firmware"), self.flash.confirmed()) {
            Some(0) => self.flash.step = Step::File,
            Some(_) => {
                self.flash.second = false;
                self.flash_arm();
            }
            None => {}
        }
    }

    fn flash_mode(&mut self, ui: &mut Ui, r: Rect) {
        let f = &self.flash;
        ui.area(r, |ui| {
            ui.heading(match (f.split, f.second) {
                (false, _) => tr!("Coloque o teclado no modo de gravação"),
                (true, false) => tr!("Coloque a primeira metade no modo de gravação"),
                (true, true) => tr!("Coloque a outra metade no modo de gravação"),
            });
            ui.paragraph(tr!("A gravação começa sozinha assim que o modo aparecer. Até lá, nada foi escrito."));
            ui.space(10.0);
            ui.paragraph(tr!("1. Tire o cabo USB do teclado."));
            ui.paragraph(if f.split { tr!("2. Segure o botão BOOT da metade a gravar. Ele fica na plaquinha do chip.") } else { tr!("2. Segure o botão BOOT do teclado. Ele fica na plaquinha do chip.") });
            ui.paragraph(if f.split { tr!("3. Sem soltar, conecte o cabo USB nessa metade. Depois solte o botão.") } else { tr!("3. Sem soltar, conecte o cabo USB. Depois solte o botão.") });
            if f.split {
                ui.space(8.0);
                ui.paragraph(tr!("Nunca ligue nem desligue o cabo entre as metades com o USB conectado: isso pode queimar o teclado."));
            }
            ui.space(16.0);
            ui.progress(None, 360.0);
            ui.space(8.0);
            ui.paragraph(match f.disks {
                (0, 0) => tr!("Esperando o teclado…"),
                (_, 0) => tr!("Já havia um teclado no modo de gravação antes, e ele não é usado. Tire o cabo dele e conecte de novo segurando o botão."),
                _ => tr!("Há mais de um teclado no modo de gravação. Deixe conectado só o que vai ser gravado."),
            });
        });
        if bar(ui, tr!("Cancelar"), "", false) == Some(0) {
            if let Some(w) = &self.worker {
                w.disarm();
            }
            self.flash.step = Step::File;
        }
    }

    fn flash_writing(&mut self, ui: &mut Ui, r: Rect) {
        let f = &self.flash;
        let (done, total) = f.progress;
        ui.area(r, |ui| {
            if f.step == Step::Writing {
                ui.heading(tr!("Gravando. Não tire o cabo"));
                ui.space(10.0);
                ui.progress(Some(done as f32 / total.max(1) as f32), 480.0);
                ui.space(8.0);
                ui.paragraph(&tr!("{} de {} KB", done / 1024, total / 1024));
            } else {
                ui.heading(tr!("Esperando o teclado voltar"));
                ui.space(10.0);
                ui.progress(None, 480.0);
                ui.space(8.0);
                ui.paragraph(tr!("O arquivo foi enviado. Só está pronto quando o teclado voltar e responder, em até 30 segundos."));
            }
        });
    }

    fn flash_done(&mut self, ui: &mut Ui, r: Rect) {
        let copy = if let Copied::Yes(p) = &self.flash.copy { Some(p.clone()) } else { None };
        let missing = self.flash.missing;
        ui.area(r, |ui| {
            ui.heading(tr!("Firmware gravado"));
            ui.paragraph(tr!("O teclado voltou e respondeu."));
            ui.space(8.0);
            if missing {
                ui.paragraph(tr!("A configuração dele mudou com a gravação. Você pode trazer de volta a que foi copiada antes: o editor mostra o que muda e pede para confirmar."));
            } else if copy.is_some() {
                ui.paragraph(tr!("As teclas, as macros e os ajustes continuam como estavam."));
            }
            if self.flash.split {
                ui.space(8.0);
                ui.paragraph(tr!("Tire o cabo USB antes de ligar de novo o cabo entre as metades."));
                if missing {
                    ui.space(8.0);
                    ui.label_ex(tr!("Cada metade guarda a própria configuração"), 13.0, true, ui.theme.text);
                    ui.paragraph(tr!("Antes de restaurar, conecte o USB na metade em que você costuma usá-lo. Esta janela espera."));
                }
            }
        });
        let here = self.flash_back().map(|b| b.dev.id.clone());
        match bar(ui, if missing { tr!("Fechar") } else { "" }, if missing { tr!("Restaurar a Configuração…") } else { tr!("Fechar") }, !missing || here.is_some()) {
            Some(1) if missing => {
                if let (Some(p), Some(id)) = (copy, here) {
                    self.current = Some(id);
                    self.go(Mode::Keys);
                    self.load(&p);
                    self.want_open = true;
                }
                ui.close = true;
                ui.redraw_all_windows();
            }
            Some(_) => ui.close = true,
            None => {}
        }
    }

    fn flash_recover(&mut self, ui: &mut Ui, r: Rect) {
        let f = &self.flash;
        ui.area(r, |ui| {
            if f.step == Step::Failed {
                ui.heading(tr!("A gravação não terminou"));
                ui.paragraph(&f.failed);
            } else {
                ui.heading(tr!("O teclado não voltou"));
                ui.paragraph(tr!("O arquivo foi enviado, mas o teclado não respondeu em 30 segundos. O Glove não sabe dizer se deu certo."));
                ui.space(8.0);
                ui.paragraph(tr!("Tire o cabo, conecte de novo e experimente digitar. Um firmware que não aceita configuração pelo Glove também cai aqui, mesmo funcionando."));
            }
            ui.space(12.0);
            ui.heading(tr!("Como recuperar"));
            ui.paragraph(tr!("1. Tire o cabo USB e conecte-o de novo segurando o botão BOOT. Esse modo fica no próprio chip e continua lá."));
            ui.paragraph(tr!("2. Grave outra vez este arquivo, ou escolha o firmware original do teclado."));
            if let Copied::Yes(p) = &f.copy {
                ui.space(8.0);
                ui.paragraph(&tr!("A cópia da configuração está em {}. Com o teclado funcionando, use Restaurar Cópia… no editor.", p.display()));
            }
        });
        match bar(ui, tr!("Escolher Outro Arquivo"), tr!("Gravar de Novo"), true) {
            Some(0) => {
                // The keyboard and its copy are the same; only the file changes.
                self.flash.step = Step::File;
                (self.flash.image, self.flash.refused, self.flash.recovering) = (None, None, true);
            }
            Some(_) => self.flash_arm(),
            None => {}
        }
    }
}
