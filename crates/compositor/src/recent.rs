//! Itens Recentes do menu principal: apps abertos (guardados pelo Glove) e
//! documentos (lidos do `recently-used.xbel`, o mesmo arquivo dos apps GTK).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::SystemTime;

/// The file with the recent apps, in the state folder of Glove.
const FILE: &str = "recent-apps";
/// Its name up to Glove 0.15.1.
const OLD_FILE: &str = "recentes";

/// Quantos itens de cada tipo o menu mostra.
/// Quantos guardar; o menu mostra quantos as Preferências pedirem (até isso).
pub const MAX: usize = 50;

/// A reading of the recent documents: the date of the `xbel` read and the documents that
/// exist, the most recent first.
type Docs = (Option<SystemTime>, Vec<(String, PathBuf)>);

#[derive(Default)]
pub struct Recent {
    /// app_id, do mais recente para o mais antigo.
    pub apps: Vec<String>,
    /// Momento do último "Limpar Menu" (ISO 8601, UTC): documentos mais antigos somem.
    cleared: String,
    /// The recent documents read last (in a thread: `refresh_documents`), the most recent
    /// first, with the date of the `xbel` they came from.
    docs: Vec<(String, PathBuf)>,
    docs_stamp: Option<SystemTime>,
    /// The reading under way.
    docs_reading: Option<Receiver<Docs>>,
}

fn state_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
    Some(base.join("glove"))
}

fn state_file() -> Option<PathBuf> {
    Some(state_dir()?.join(FILE))
}

/// What an older version stored, in today's format: the key `limpo` is `cleared` and the
/// apps have today's window ids (an app that comes up twice keeps its first line, the most
/// recent). `None` when there is nothing to change.
fn convert_old(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut apps: Vec<&str> = Vec::new();
    let mut changed = false;
    for line in text.lines() {
        match line.split_once(' ') {
            Some(("limpo", t)) => {
                out.push_str(&format!("cleared {t}\n"));
                changed = true;
            }
            Some(("app", id)) => {
                let now = glove_config::current_window_id(id);
                changed |= now.is_some();
                let id = now.unwrap_or(id);
                if apps.contains(&id) {
                    changed = true;
                } else {
                    apps.push(id);
                    out.push_str(&format!("app {id}\n"));
                }
            }
            _ => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    changed.then_some(out)
}

/// Brings what an older version stored in `dir` to today's name and format. It happens
/// once: after that there is nothing left to move or to change.
fn migrate(dir: &Path) {
    let file = dir.join(FILE);
    glove_config::move_stored(&dir.join(OLD_FILE), &file);
    if let Some(text) = std::fs::read_to_string(&file).ok().and_then(|t| convert_old(&t)) {
        let _ = std::fs::write(&file, text);
    }
}

fn xbel_file() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(base.join("recently-used.xbel"))
}

impl Recent {
    pub fn load() -> Self {
        state_dir().map(|d| Self::load_from(&d)).unwrap_or_default()
    }

    fn load_from(dir: &Path) -> Self {
        migrate(dir);
        let mut r = Self::default();
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap_or_default();
        for line in text.lines() {
            match line.split_once(' ') {
                Some(("app", id)) => r.apps.push(id.to_string()),
                Some(("cleared", t)) => r.cleared = t.to_string(),
                _ => {}
            }
        }
        r
    }

    fn save(&self) {
        let Some(p) = state_file() else { return };
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let mut out = String::new();
        if !self.cleared.is_empty() {
            out.push_str(&format!("cleared {}\n", self.cleared));
        }
        for a in &self.apps {
            out.push_str(&format!("app {a}\n"));
        }
        let _ = std::fs::write(p, out);
    }

    /// Põe o app no topo da lista. Devolve verdadeiro se a lista mudou.
    pub fn add_app(&mut self, app_id: &str) -> bool {
        if app_id.is_empty() || self.apps.first().is_some_and(|a| a == app_id) {
            return false;
        }
        self.apps.retain(|a| a != app_id);
        self.apps.insert(0, app_id.to_string());
        self.apps.truncate(MAX);
        self.save();
        true
    }

    /// "Limpar Menu": esquece os apps e esconde os documentos usados até agora.
    pub fn clear(&mut self) {
        self.apps.clear();
        self.cleared = iso_now();
        self.save();
    }

    /// Documentos recentes que ainda existem, do mais recente para o mais antigo. From
    /// the last reading, without touching any file: the menu of the glove opens at once.
    /// (It read the `xbel` and asked about every document in it, on the compositor's
    /// thread; one on a network drive, as Google Drive through rclone, or on a disk that
    /// was asleep held everything, the mouse too, for seconds.)
    pub fn documents(&self) -> Vec<PathBuf> {
        self.docs.iter().filter(|(t, _)| *t > self.cleared).map(|(_, p)| p.clone()).take(MAX).collect()
    }

    /// Takes the reading of the documents that arrived and, if the `xbel` changed (or
    /// `again`: the menu of the glove just opened, and a document may have been deleted
    /// since), starts another in a thread. One at a time: a slow drive holds only that
    /// thread. Called at the 1 s beat; here only a stat of the `xbel`, in the home folder.
    pub fn refresh_documents(&mut self, again: bool) {
        let Some(xbel) = xbel_file() else { return };
        let stamp = std::fs::metadata(&xbel).and_then(|m| m.modified()).ok();
        self.refresh_documents_with(stamp, again, move || read_documents(&xbel));
    }

    fn refresh_documents_with(&mut self, stamp: Option<SystemTime>, again: bool, read: impl FnOnce() -> Docs + Send + 'static) {
        if let Some(rx) = &self.docs_reading {
            match rx.try_recv() {
                Ok((s, docs)) => {
                    self.docs = docs;
                    self.docs_stamp = s;
                    self.docs_reading = None;
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => self.docs_reading = None,
            }
        }
        if stamp == self.docs_stamp && !again {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(read());
        });
        self.docs_reading = Some(rx);
    }
}

/// Reads the `xbel` and keeps the documents that still exist (a stat of each: done in a
/// thread, it may wait for a network drive or a disk waking up).
fn read_documents(xbel: &Path) -> Docs {
    let stamp = std::fs::metadata(xbel).and_then(|m| m.modified()).ok();
    let text = std::fs::read_to_string(xbel).unwrap_or_default();
    (stamp, existing(parse_xbel(&text), |p| p.is_file()))
}

/// The documents that exist, the most recent first.
fn existing(docs: Vec<(String, PathBuf)>, exists: impl Fn(&Path) -> bool) -> Vec<(String, PathBuf)> {
    let mut docs: Vec<(String, PathBuf)> = docs.into_iter().filter(|(_, p)| exists(p)).collect();
    docs.sort_by(|a, b| b.0.cmp(&a.0));
    docs
}

/// Valor de um atributo dentro de uma tag (`name="valor"`).
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let start = tag.find(&key)? + key.len();
    let len = tag[start..].find('"')?;
    Some(&tag[start..start + len])
}

/// (data mais recente, caminho) de cada `<bookmark>` com `file://`.
fn parse_xbel(text: &str) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for chunk in text.split("<bookmark ").skip(1) {
        let tag = format!(" {}", chunk.split('>').next().unwrap_or(""));
        let Some(path) = attr(&tag, "href").and_then(|h| h.strip_prefix("file://")) else { continue };
        let when = ["visited", "modified", "added"].iter().filter_map(|k| attr(&tag, k)).max().unwrap_or("").to_string();
        out.push((when, PathBuf::from(unescape(&percent_decode(path)))));
    }
    out
}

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

fn unescape(s: &str) -> String {
    s.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'")
}

/// Agora em ISO 8601 (UTC), comparável com as datas do xbel.
fn iso_now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    // Dias desde 1970 → data civil (algoritmo de Howard Hinnant).
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_xbel() {
        let x = r#"<xbel><bookmark href="file:///home/a/Meu%20texto.txt" added="2026-01-01T10:00:00Z" modified="2026-01-02T10:00:00Z" visited="2026-01-03T10:00:00.5Z">
        </bookmark><bookmark href="https://site" modified="2026-01-05T00:00:00Z"></bookmark>
        <bookmark href="file:///tmp/a&amp;b.png" added="2025-12-01T00:00:00Z"></bookmark></xbel>"#;
        let v = parse_xbel(x);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0], ("2026-01-03T10:00:00.5Z".to_string(), PathBuf::from("/home/a/Meu texto.txt")));
        assert_eq!(v[1].1, PathBuf::from("/tmp/a&b.png"));
    }

    use std::time::{Duration, Instant};

    /// Waits for the reading under way and takes it (as the 1 s beat does).
    fn arrived(r: &mut Recent, stamp: Option<SystemTime>) {
        let t = Instant::now();
        while r.docs_reading.is_some() && t.elapsed() < Duration::from_secs(5) {
            r.refresh_documents_with(stamp, false, || unreachable!("uma leitura de cada vez"));
            std::thread::yield_now();
        }
    }

    #[test]
    fn os_documentos_recentes_sao_lidos_numa_thread_e_o_menu_nao_toca_em_arquivo() {
        let doc = |t: &str, p: &str| (t.to_string(), PathBuf::from(p));
        let (s1, s2) = (Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1)), Some(SystemTime::UNIX_EPOCH + Duration::from_secs(2)));
        let mut r = Recent::default();
        // Before any reading, the menu has no documents (and does not wait for one).
        r.refresh_documents_with(s1, false, move || (s1, vec![doc("2026-01-02", "/b"), doc("2026-01-03", "/c")]));
        assert!(r.documents().is_empty());
        arrived(&mut r, s1);
        assert_eq!(r.documents(), [PathBuf::from("/b"), PathBuf::from("/c")]);
        // The xbel did not change: nothing is read, beat after beat.
        r.refresh_documents_with(s1, false, || unreachable!("nada mudou"));
        assert!(r.docs_reading.is_none());
        // "Limpar Menu" hides them at once, with no reading.
        r.cleared = "2026-01-02z".into();
        assert_eq!(r.documents(), [PathBuf::from("/c")]);
        // The xbel changed: read again.
        r.refresh_documents_with(s2, false, move || (s2, vec![doc("2026-01-04", "/d")]));
        arrived(&mut r, s2);
        assert_eq!(r.documents(), [PathBuf::from("/d")]);
        // The menu opened (a file may have been deleted): read again, for the next time.
        r.refresh_documents_with(s2, true, move || (s2, vec![]));
        assert!(r.docs_reading.is_some());
        arrived(&mut r, s2);
        assert!(r.documents().is_empty());
    }

    #[test]
    fn ficam_os_que_existem_do_mais_recente_para_o_mais_antigo() {
        let docs = vec![("2026-01-01".to_string(), PathBuf::from("/a")), ("2026-01-03".to_string(), PathBuf::from("/media/gdrive/x")), ("2026-01-02".to_string(), PathBuf::from("/b"))];
        let v = existing(docs, |p| p != Path::new("/media/gdrive/x"));
        assert_eq!(v, [("2026-01-02".to_string(), PathBuf::from("/b")), ("2026-01-01".to_string(), PathBuf::from("/a"))]);
    }

    #[test]
    fn data_iso() {
        let t = iso_now();
        assert_eq!(t.len(), 20);
        assert!(t.as_str() > "2025-01-01");
    }

    /// An empty folder of its own for a test (never the real home).
    fn test_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("glove-recent-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn converts_old_keys_and_ids() {
        let old = "limpo 2026-01-01T00:00:00Z\napp glove.Agenda\napp org.mozilla.firefox\napp glove.Calendar\napp glove.Files\n";
        let new = "cleared 2026-01-01T00:00:00Z\napp glove.Calendar\napp org.mozilla.firefox\napp glove.Files\n";
        assert_eq!(convert_old(old).as_deref(), Some(new));
        // Today's format (and nothing at all) has nothing to change.
        assert_eq!(convert_old(new), None);
        assert_eq!(convert_old(""), None);
    }

    #[test]
    fn moves_and_converts_the_old_file_once() {
        let d = test_dir("old");
        std::fs::write(d.join("recentes"), "limpo 2026-02-03T04:05:06Z\napp glove.Correio\napp foot\n").unwrap();
        let r = Recent::load_from(&d);
        assert_eq!(r.apps, vec!["glove.Mail".to_string(), "foot".to_string()]);
        assert_eq!(r.cleared, "2026-02-03T04:05:06Z");
        assert!(!d.join("recentes").exists());
        let stored = std::fs::read_to_string(d.join("recent-apps")).unwrap();
        assert_eq!(stored, "cleared 2026-02-03T04:05:06Z\napp glove.Mail\napp foot\n");
        // The second time there is nothing left to do.
        migrate(&d);
        assert_eq!(std::fs::read_to_string(d.join("recent-apps")).unwrap(), stored);
        assert_eq!(Recent::load_from(&d).apps, r.apps);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn leaves_todays_file_alone() {
        let d = test_dir("new");
        // The file in use wins: an old one beside it stays where it is.
        let text = "cleared 2026-02-03T04:05:06Z\napp glove.Mail\nsomething else\n";
        std::fs::write(d.join("recent-apps"), text).unwrap();
        std::fs::write(d.join("recentes"), "app glove.Agenda\n").unwrap();
        let r = Recent::load_from(&d);
        assert_eq!(r.apps, vec!["glove.Mail".to_string()]);
        assert_eq!(std::fs::read_to_string(d.join("recent-apps")).unwrap(), text);
        assert!(d.join("recentes").exists());
        // Nothing stored yet: nothing is created.
        let empty = test_dir("empty");
        assert!(Recent::load_from(&empty).apps.is_empty());
        assert!(!empty.join("recent-apps").exists());
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&empty);
    }
}
