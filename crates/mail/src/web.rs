//! E-mails em HTML desenhados pelo motor da Jangada (`jangada --render-mail`, o WPE WebKit):
//! o Correio manda o HTML e recebe a imagem da mensagem inteira e onde ficam os links.
//! Sem a Jangada com o motor WPE instalada, o Correio mostra o texto, como antes.
//!
//! Script nenhum roda, e imagens e estilos de fora só vêm quando a pessoa pede
//! (`remote`): são os rastreadores dos e-mails.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};

use glove_ui::paint::tiny_skia::{IntSize, Pixmap};

/// Altura de cada faixa da imagem (pixels): só as que aparecem são desenhadas.
const STRIP: u32 = 512;

/// O que pedir: a mensagem, a largura (pontos CSS), a escala da tela e se vem o de fora.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub uid: u32,
    pub width: i32,
    pub scale_x100: i32,
    pub remote: bool,
}

/// Uma mensagem desenhada.
pub struct Rendered {
    /// A imagem em faixas de `STRIP` pixels de altura, de cima para baixo.
    pub strips: Vec<Pixmap>,
    /// Largura da imagem (pixels).
    pub px_w: u32,
    /// O tamanho do documento em pontos CSS (a imagem tem `px_w / css_w` pixels por ponto).
    pub css_w: f32,
    pub css_h: f32,
    /// Os links: (x, y, largura, altura) em pontos CSS e o endereço.
    pub links: Vec<([f32; 4], String)>,
}

impl Rendered {
    pub fn strip_h() -> u32 {
        STRIP
    }
}

enum Reply {
    Done(u64, Result<Rendered, String>),
    Gone,
}

pub struct Web {
    child: Option<(Child, ChildStdin)>,
    rx: Option<Receiver<Reply>>,
    next_id: u64,
    /// O pedido que está no motor (um de cada vez).
    in_flight: Option<(u64, Key)>,
    done: HashMap<Key, std::rc::Rc<Rendered>>,
    /// A ordem de uso, para guardar só as últimas.
    order: Vec<Key>,
    failed: HashMap<Key, String>,
    /// O motor não existe ou caiu de vez.
    broken: bool,
    crashes: u32,
}

/// A Jangada com o motor WPE está instalada?
pub fn available() -> bool {
    std::path::Path::new("/usr/lib/jangada/motor/VERSAO").is_file() && which("jangada")
}

fn knows_render_mail() -> bool {
    Command::new("jangada").arg("--help").stdin(Stdio::null()).stderr(Stdio::null()).output().is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).contains("--render-mail"))
}

fn which(prog: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(prog).is_file()))
}

impl Web {
    pub fn new() -> Web {
        Web { child: None, rx: None, next_id: 1, in_flight: None, done: HashMap::new(), order: Vec::new(), failed: HashMap::new(), broken: !available(), crashes: 0 }
    }

    /// Dá para desenhar HTML (a Jangada com WPE existe e não caiu).
    pub fn usable(&self) -> bool {
        !self.broken
    }

    /// A mensagem desenhada para `key`, se já veio.
    pub fn get(&mut self, key: &Key) -> Option<std::rc::Rc<Rendered>> {
        let r = self.done.get(key).cloned();
        if r.is_some() {
            self.order.retain(|k| k != key);
            self.order.push(*key);
        }
        r
    }

    /// A última desenhada da mensagem `uid` em qualquer largura (para mostrar esticada
    /// enquanto a da largura nova não vem).
    pub fn any_of(&self, uid: u32, remote: bool) -> Option<std::rc::Rc<Rendered>> {
        self.order.iter().rev().find(|k| k.uid == uid && k.remote == remote).and_then(|k| self.done.get(k).cloned())
    }

    pub fn failed(&self, key: &Key) -> bool {
        self.failed.contains_key(key)
    }

    /// Está esperando o motor (quem chama redesenha logo para ver a resposta).
    pub fn busy(&self) -> bool {
        self.in_flight.is_some()
    }

    /// Pede `key` (se não estiver pronta, nem pedida, nem com o motor ocupado).
    pub fn request(&mut self, key: Key, html: &str) {
        if self.broken || self.done.contains_key(&key) || self.failed.contains_key(&key) || self.in_flight.is_some() {
            return;
        }
        if self.child.is_none() && !self.start() {
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        let line = serde_json::json!({"id": id, "width": key.width, "scale": key.scale_x100 as f64 / 100.0, "remote": key.remote, "html": html});
        let ok = self.child.as_mut().is_some_and(|(_, stdin)| writeln!(stdin, "{line}").and_then(|_| stdin.flush()).is_ok());
        if ok {
            self.in_flight = Some((id, key));
        } else {
            self.stop();
        }
    }

    /// Lê as respostas que chegaram. Devolve verdadeiro quando alguma chegou.
    pub fn poll(&mut self) -> bool {
        let mut got = false;
        while let Some(r) = self.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            got = true;
            match r {
                Reply::Done(id, res) => {
                    let Some((want, key)) = self.in_flight else { continue };
                    if want != id {
                        continue;
                    }
                    self.in_flight = None;
                    match res {
                        Ok(r) => {
                            self.done.insert(key, std::rc::Rc::new(r));
                            self.order.push(key);
                            // Só as últimas 8 (cada uma pode ter dezenas de MB).
                            while self.order.len() > 8 {
                                let old = self.order.remove(0);
                                self.done.remove(&old);
                            }
                        }
                        Err(e) => {
                            eprintln!("glove-mail: o motor da Jangada não desenhou a mensagem: {e}");
                            self.failed.insert(key, e);
                        }
                    }
                }
                Reply::Gone => {
                    // Caiu: liga de novo no próximo pedido; na terceira queda, desiste.
                    if let Some((_, key)) = self.in_flight.take() {
                        self.failed.insert(key, "o motor parou".into());
                    }
                    self.stop();
                    self.crashes += 1;
                    self.broken = self.crashes >= 3;
                }
            }
        }
        got
    }

    fn start(&mut self) -> bool {
        // An older Jangada would take `--render-mail` for an address and open a window:
        // its help says whether it knows the option.
        if !knows_render_mail() {
            self.broken = true;
            return false;
        }
        let spawned = Command::new("jangada").arg("--render-mail").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        let Ok(mut child) = spawned else {
            self.broken = true;
            return false;
        };
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            self.broken = true;
            return false;
        };
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if let Some(r) = read_reply(&line) {
                    if tx.send(r).is_err() {
                        return;
                    }
                }
            }
            let _ = tx.send(Reply::Gone);
        });
        self.child = Some((child, stdin));
        self.rx = Some(rx);
        true
    }

    fn stop(&mut self) {
        if let Some((mut c, stdin)) = self.child.take() {
            drop(stdin);
            let _ = c.kill();
            std::thread::spawn(move || c.wait());
        }
        self.rx = None;
        self.in_flight = None;
    }
}

impl Drop for Web {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Uma linha de resposta do motor: lê a imagem do arquivo (e o apaga).
fn read_reply(line: &str) -> Option<Reply> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    let id = v.get("id")?.as_u64()?;
    if v.get("ok").and_then(|o| o.as_bool()) != Some(true) {
        return Some(Reply::Done(id, Err(v.get("error").and_then(|e| e.as_str()).unwrap_or("?").to_string())));
    }
    let file = v.get("file")?.as_str()?.to_string();
    let data = std::fs::read(&file);
    let _ = std::fs::remove_file(&file);
    let num = |k: &str| v.get(k).and_then(|n| n.as_f64()).unwrap_or(0.0);
    let (w, h, stride) = (num("w") as u32, num("h") as u32, num("stride") as usize);
    let data = match data {
        Ok(d) => d,
        Err(e) => return Some(Reply::Done(id, Err(e.to_string()))),
    };
    let Some(strips) = to_strips(&data, w, h, stride) else {
        return Some(Reply::Done(id, Err("imagem com tamanho errado".into())));
    };
    let links = v
        .get("links")
        .and_then(|l| l.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|l| {
                    let l = l.as_array()?;
                    let f = |i: usize| l.get(i).and_then(|n| n.as_f64()).map(|n| n as f32);
                    Some(([f(0)?, f(1)?, f(2)?, f(3)?], l.get(4)?.as_str()?.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
    Some(Reply::Done(id, Ok(Rendered { strips, px_w: w, css_w: num("css_w").max(1.0) as f32, css_h: num("css_h").max(1.0) as f32, links })))
}

/// BGRA pré-multiplicado (o do motor) em faixas RGBA pré-multiplicado (o do glove-ui).
fn to_strips(data: &[u8], w: u32, h: u32, stride: usize) -> Option<Vec<Pixmap>> {
    if w == 0 || h == 0 || stride < w as usize * 4 || data.len() < stride * (h as usize - 1) + w as usize * 4 {
        return None;
    }
    let mut out = Vec::new();
    let mut y0 = 0;
    while y0 < h {
        let sh = STRIP.min(h - y0);
        let mut px = Vec::with_capacity((w * sh * 4) as usize);
        for y in y0..y0 + sh {
            let row = &data[y as usize * stride..y as usize * stride + w as usize * 4];
            for p in row.chunks_exact(4) {
                px.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
            }
        }
        out.push(Pixmap::from_vec(px, IntSize::from_wh(w, sh)?)?);
        y0 += sh;
    }
    Some(out)
}

/// O HTML pronto para o motor: as imagens embutidas (`cid:`) viram `data:`.
pub fn inline_cids(html: &str, parts: &[(String, String, Vec<u8>)]) -> String {
    use base64::Engine;
    let mut out = html.to_string();
    for (cid, mime, data) in parts {
        if cid.is_empty() {
            continue;
        }
        let needle = format!("cid:{cid}");
        if out.contains(&needle) {
            let uri = format!("data:{};base64,{}", if mime.is_empty() { "application/octet-stream" } else { mime }, base64::engine::general_purpose::STANDARD.encode(data));
            out = out.replace(&needle, &uri);
        }
    }
    out
}

/// O HTML pede coisas de fora (imagens, estilos, fontes)?
pub fn has_remote(html: &str) -> bool {
    let l = html.to_ascii_lowercase();
    ["src=\"http", "src='http", "src=http", "url(http", "url('http", "url(\"http", "<link", "background=\"http", "srcset=\""].iter().any(|p| l.contains(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_and_colours() {
        // 2×3, BGRA com 4 bytes de sobra por linha: o azul vira o primeiro canal do RGBA.
        let (w, h, stride) = (2u32, 3u32, 12usize);
        let mut d = vec![0u8; stride * h as usize];
        for y in 0..h as usize {
            for x in 0..w as usize {
                d[y * stride + x * 4..y * stride + x * 4 + 4].copy_from_slice(&[10, 20, 30, 255]);
            }
        }
        let s = to_strips(&d, w, h, stride).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(&s[0].data()[..4], &[30, 20, 10, 255]);
        assert!(to_strips(&d, w, h + 1, stride).is_none());
    }

    #[test]
    fn cids_and_remote() {
        let html = "<img src=\"cid:logo@x\"><p>oi</p>";
        let out = inline_cids(html, &[("logo@x".into(), "image/png".into(), vec![1, 2, 3])]);
        assert!(out.contains("src=\"data:image/png;base64,AQID\""));
        assert!(!has_remote(html));
        assert!(has_remote("<img SRC=\"https://t.co/p.gif\">"));
    }
}
