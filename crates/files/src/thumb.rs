//! Prévia de imagens na coluna de detalhes: a foto é aberta numa thread (reduzida
//! a no máximo 2560 pixels de lado) e desenhada no tamanho que couber, com zoom.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

use glove_ui::paint::tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

/// Arquivos maiores que isto ficam só com o ícone (decodificar custaria muita memória).
const MAX_BYTES: u64 = 40 * 1024 * 1024;
/// Lado máximo guardado (a prévia raramente é maior; o zoom amplia a partir dela).
const MAX_SIDE: u32 = 2560;

/// O Arquivos sabe mostrar a prévia deste arquivo?
pub fn supported(p: &Path) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.len() <= MAX_BYTES) && glove_ui::image::format_of(p).is_some()
}

/// Reduz pela metade até caber em `side` (sem serrilhado) e o resto bilinear.
fn shrink(mut img: Pixmap, side: u32) -> Pixmap {
    let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() };
    let step = |src: &Pixmap, w: u32, h: u32| {
        let mut out = Pixmap::new(w.max(1), h.max(1))?;
        out.draw_pixmap(0, 0, src.as_ref(), &paint, Transform::from_scale(w.max(1) as f32 / src.width() as f32, h.max(1) as f32 / src.height() as f32), None);
        Some(out)
    };
    while img.width().max(img.height()) > side * 2 {
        match step(&img, img.width() / 2, img.height() / 2) {
            Some(n) => img = n,
            None => break,
        }
    }
    let k = (side as f32 / img.width().max(img.height()) as f32).min(1.0);
    if k < 1.0 {
        if let Some(n) = step(&img, (img.width() as f32 * k).round() as u32, (img.height() as f32 * k).round() as u32) {
            img = n;
        }
    }
    img
}

/// A foto reduzida e as dimensões originais.
type Pic = Option<(Pixmap, (u32, u32))>;

/// Os pedidos (número, foto) para a thread e as respostas (número, foto aberta).
type Jobs = (Sender<(u64, PathBuf)>, Receiver<(u64, Pic)>);

/// Abre e reduz a foto de `path`.
fn open(path: &Path) -> Pic {
    glove_ui::image::decode(path).ok().map(|i| {
        let size = (i.width(), i.height());
        (shrink(i, MAX_SIDE), size)
    })
}

/// A thread que abre as fotos, uma de cada vez. Pedidos que chegam enquanto ela abre
/// uma foto esperam, e só o último vale: andando rápido pela pasta (as setas presas),
/// as fotos que já passaram nem são abertas. Antes, cada item escolhido tinha a sua
/// thread, e dezenas de fotos grandes abriam ao mesmo tempo para serem jogadas fora.
fn worker(decode: fn(&Path) -> Pic) -> Jobs {
    let (tx, rx) = channel::<(u64, PathBuf)>();
    let (done_tx, done_rx) = channel();
    std::thread::spawn(move || {
        // Termina quando a prévia some (o Sender cai).
        while let Ok(mut job) = rx.recv() {
            while let Ok(newer) = rx.try_recv() {
                job = newer;
            }
            if done_tx.send((job.0, decode(&job.1))).is_err() {
                break;
            }
        }
    });
    (tx, done_rx)
}

/// A imagem da prévia (uma só: a do item escolhido) e o tamanho original dela.
pub struct Thumbs {
    want: Option<PathBuf>,
    /// O número do último pedido (o resultado de um pedido mais velho é jogado fora).
    asked: u64,
    waiting: bool,
    ready: Pic,
    /// A thread que abre as fotos (começa no primeiro pedido).
    jobs: Option<Jobs>,
    decode: fn(&Path) -> Pic,
}

impl Default for Thumbs {
    fn default() -> Self {
        Thumbs { want: None, asked: 0, waiting: false, ready: None, jobs: None, decode: open }
    }
}

impl Thumbs {
    /// A imagem de `p` (e as dimensões originais). `None` enquanto abre (ou se
    /// falhar); o segundo valor diz se ainda está abrindo.
    pub fn get(&mut self, p: &Path) -> (Option<&(Pixmap, (u32, u32))>, bool) {
        if self.want.as_deref() != Some(p) {
            self.want = Some(p.to_path_buf());
            self.ready = None;
            self.asked += 1;
            self.waiting = true;
            let decode = self.decode;
            let (tx, _) = self.jobs.get_or_insert_with(|| worker(decode));
            if tx.send((self.asked, p.to_path_buf())).is_err() {
                self.jobs = None;
                self.waiting = false;
            }
        }
        if self.waiting {
            if let Some((_, rx)) = &self.jobs {
                while let Ok((n, img)) = rx.try_recv() {
                    if n == self.asked {
                        self.ready = img;
                        self.waiting = false;
                    }
                }
            }
            if self.waiting {
                return (None, true);
            }
        }
        (self.ready.as_ref(), false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    static OPENED: AtomicUsize = AtomicUsize::new(0);

    /// Uma "foto" que demora a abrir e diz o seu nome na largura (1.png tem 1 pixel…).
    fn slow(p: &Path) -> Pic {
        OPENED.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(40));
        let w: u32 = p.file_stem()?.to_str()?.parse().ok()?;
        Some((Pixmap::new(w, 1)?, (w, 1)))
    }

    #[test]
    fn andando_rapido_so_a_ultima_foto_e_aberta() {
        let mut t = Thumbs { decode: slow, ..Default::default() };
        // As setas presas: 12 fotos escolhidas uma atrás da outra.
        for i in 1..=12 {
            let p = PathBuf::from(format!("{i}.png"));
            assert!(t.get(&p).0.is_none());
        }
        let last = PathBuf::from("12.png");
        let t0 = Instant::now();
        let got = loop {
            let (img, busy) = t.get(&last);
            if let Some((pm, size)) = img {
                break Some((pm.width(), *size));
            }
            if !busy || t0.elapsed() > Duration::from_secs(5) {
                break None;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        // A foto mostrada é a escolhida por último, e as do meio nem foram abertas.
        assert_eq!(got, Some((12, (12, 1))));
        assert!(OPENED.load(Ordering::SeqCst) <= 3, "abertas: {}", OPENED.load(Ordering::SeqCst));
        // Voltar a uma foto que já passou: ela abre (e não fica a anterior).
        let back = PathBuf::from("5.png");
        let t0 = Instant::now();
        while t.get(&back).1 && t0.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(t.get(&back).0.map(|(pm, _)| pm.width()), Some(5));
    }

    /// Uma foto que não abre (sem contar nas aberturas do outro teste).
    fn broken(_: &Path) -> Pic {
        std::thread::sleep(Duration::from_millis(10));
        None
    }

    #[test]
    fn foto_que_nao_abre_termina_sem_imagem() {
        let mut t = Thumbs { decode: broken, ..Default::default() };
        let bad = PathBuf::from("nao-e-numero.png");
        let t0 = Instant::now();
        while t.get(&bad).1 && t0.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(matches!(t.get(&bad), (None, false)));
    }
}
