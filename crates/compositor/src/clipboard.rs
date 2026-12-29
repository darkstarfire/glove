//! The clipboard, kept by Glove. Whatever is copied (in a Wayland or an X11 app) goes on
//! to the apps of the other kind at once, and its light types (text, HTML, the list of
//! files, a PNG) are read into a history. The app that copied stays the owner while it is
//! open (pasting keeps every format it offers, even its own); when it closes, Glove takes
//! over with what it kept, so pasting still works. Anything copied before can be copied
//! again (the menu in the bar, or Super+Shift+V where one is typing, which also pastes).
//!
//! The history stays in memory unless the person chooses to keep it between sessions
//! (Preferences ▸ Quick Search ▸ Clipboard): then each copy goes to a file only they can
//! read (`clipstore`). A copy that a password manager marks as secret
//! (`x-kde-passwordManagerHint`), or made in an app the person excluded, is kept only as
//! the current one: out of the history and never on disk.

use std::{
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    sync::Arc,
    time::{Duration, Instant},
};

use glove_config::tr;
use smithay::{
    reexports::calloop::channel::{channel, Event as ChannelEvent, Sender},
    wayland::selection::{
        data_device::{current_data_device_selection_userdata, request_data_device_client_selection, set_data_device_selection},
        SelectionTarget,
    },
};

use crate::{
    shell::{MenuAction, MenuNode},
    state::Glove,
};
use glove_paint::chrome::MenuItem;

/// Who offers the selection that Glove set.
#[derive(Clone, Debug, PartialEq)]
pub enum ClipOwner {
    /// An entry of the history (by its id).
    History(u64),
    /// An X11 app owns it (Glove passes the requests on) while it is being read.
    X11,
}

/// What a copy is, for the filter of the history.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClipKind {
    Text,
    Image,
    Files,
    Link,
    Color,
}

pub struct ClipEntry {
    pub id: u64,
    /// The data in each type (text, picture, list of files…), as the app gave it.
    pub data: Vec<(String, Arc<Vec<u8>>)>,
    /// What the menu shows.
    pub label: String,
    /// Marked as secret: not shown in the history.
    pub secret: bool,
    /// Kept through "Delete All" and past the time limit; Ctrl+1…0 paste the first ten.
    pub pinned: bool,
    /// When it was copied (seconds since 1970).
    pub at: u64,
    pub kind: ClipKind,
    /// The text to search in (lower case, no accents; the start of a long text).
    pub norm: String,
}

#[derive(Default)]
pub struct Clipboard {
    /// Newest first.
    pub history: Vec<ClipEntry>,
    /// The entry that is the clipboard now.
    pub current: Option<u64>,
    next_id: u64,
    /// Each new copy counts one; a reading of an older copy that arrives late is dropped.
    pub(crate) generation: u64,
    /// The copy that `current` is of: another number, and the newest is still being read.
    pub(crate) settled: u64,
    tx: Option<Sender<ClipRead>>,
    /// The Wayland app that owns the clipboard now (it copied); Glove takes over when it
    /// goes away. Or an X11 app owns it.
    owner_client: Option<smithay::reexports::wayland_server::backend::ClientId>,
    x11_owned: bool,
    /// The entry with what the owner copied (read), not yet offered by Glove.
    pending: Option<u64>,
    /// The owner went away before the reading ended: take over when it ends.
    owner_gone: bool,
    gone_watch: bool,
    /// The app in front when the copy was made (for the excluded apps).
    copier: String,
    /// Paste in sequence: the copies still to paste (oldest first), and the newest copy
    /// that the last sequence covered.
    seq: Vec<u64>,
    seq_mark: u64,
    /// The history kept on disk was already read in this session.
    restored: bool,
}

/// What `Clipboard::add` and the others took out of the history (to take off the disk).
pub type Gone = Vec<u64>;

impl Clipboard {
    /// The copy as the newest entry of the history (the same again: the older goes, and
    /// its pin stays). `hidden`: kept only as the current one. Gives the id and the ids
    /// of the entries that left.
    pub fn add(&mut self, data: Vec<(String, Vec<u8>)>, now: u64, hidden: bool) -> (u64, Gone) {
        let secret = hidden || data.iter().any(|(m, d)| m == SECRET_HINT && d.starts_with(b"secret"));
        let label = label_of(&data);
        let kind = kind_of(&data);
        let norm = norm_of(&data, &label);
        // The same again (the same text, or the same types and data): the older one goes.
        let text = text_of(&data);
        let mut gone = Vec::new();
        let mut pinned = false;
        self.history.retain(|e| {
            // Compared without copying what each entry holds (there may be a thousand).
            let theirs = TEXT_TYPES.iter().find_map(|t| e.data.iter().find(|(m, _)| m == t)).map(|(_, d)| String::from_utf8_lossy(d));
            let same_text = text.is_some() && theirs.as_deref() == text.as_deref();
            let same_all = e.data.len() == data.len() && e.data.iter().zip(&data).all(|(a, b)| a.0 == b.0 && *a.1 == b.1);
            let keep = !(same_text || same_all) && !e.secret;
            if !keep {
                pinned |= e.pinned && !secret;
                gone.push(e.id);
            }
            keep
        });
        self.next_id += 1;
        let id = self.next_id;
        let data: Vec<(String, Arc<Vec<u8>>)> = data.into_iter().map(|(m, d)| (m, Arc::new(d))).collect();
        self.history.insert(0, ClipEntry { id, data, label, secret, pinned, at: now, kind, norm });
        // Limits: the number of entries and the memory (the pinned ones always stay).
        let (mut count, mut total) = (0usize, 0usize);
        self.history.retain(|e| {
            count += 1;
            total += e.data.iter().map(|(_, d)| d.len()).sum::<usize>();
            let keep = e.pinned || e.id == id || (count <= MAX_ENTRIES && total <= MAX_TOTAL);
            if !keep {
                gone.push(e.id);
            }
            keep
        });
        (id, gone)
    }

    /// Clears the history: the pinned entries stay, and what is the clipboard now stays
    /// out of sight, so pasting still works.
    pub fn clear(&mut self) -> Gone {
        let cur = self.current;
        let mut gone = Vec::new();
        self.history.retain(|e| {
            let keep = e.pinned || Some(e.id) == cur;
            if !keep {
                gone.push(e.id);
            }
            keep
        });
        for e in self.history.iter_mut().filter(|e| !e.pinned) {
            e.secret = true;
            gone.push(e.id);
        }
        self.seq.clear();
        gone
    }

    /// Takes out what is older than `keep_secs` (the pinned entries and the clipboard of
    /// now stay).
    pub fn expire(&mut self, now: u64, keep_secs: u64) -> Gone {
        let cur = self.current;
        let mut gone = Vec::new();
        self.history.retain(|e| {
            let keep = e.pinned || Some(e.id) == cur || now.saturating_sub(e.at) <= keep_secs;
            if !keep {
                gone.push(e.id);
            }
            keep
        });
        gone
    }

    pub fn remove(&mut self, id: u64) {
        self.history.retain(|e| e.id != id);
        self.seq.retain(|s| *s != id);
    }

    /// Pins or lets go; true when the entry exists.
    pub fn pin(&mut self, id: u64, on: bool) -> bool {
        match self.history.iter_mut().find(|e| e.id == id && !e.secret) {
            Some(e) => {
                e.pinned = on;
                true
            }
            None => false,
        }
    }

    /// What the history shows: the pinned entries first, then the others, newest first;
    /// only the ones with every word of `words` (already normalized) and of `kind`.
    pub fn listed(&self, words: &[&str], kind: Option<ClipKind>) -> Vec<&ClipEntry> {
        let fits = |e: &&ClipEntry| !e.secret && kind.is_none_or(|k| e.kind == k) && words.iter().all(|w| e.norm.contains(w));
        self.history.iter().filter(|e| e.pinned).filter(fits).chain(self.history.iter().filter(|e| !e.pinned).filter(fits)).collect()
    }

    /// The pinned entry Ctrl+`n` pastes (1…9, then 0 for the tenth).
    pub fn pinned_nth(&self, n: usize) -> Option<u64> {
        self.history.iter().filter(|e| e.pinned && !e.secret).nth(n).map(|e| e.id)
    }

    /// Paste in sequence: the next copy to paste. The series is what was copied one after
    /// the other (no more than `SERIES_GAP` between two copies) since the last copy pasted
    /// this way, oldest first; None when there is nothing left.
    pub fn sequence_next(&mut self) -> Option<u64> {
        if self.seq.is_empty() {
            let mut recent: Vec<(u64, u64)> = self.history.iter().filter(|e| !e.secret && e.id > self.seq_mark).map(|e| (e.id, e.at)).collect();
            recent.sort_by(|a, b| b.0.cmp(&a.0));
            // From the newest back, while the copies came close to each other: what was
            // copied hours ago is not part of what one is carrying now.
            let mut last = None;
            for (id, at) in recent {
                if last.is_some_and(|l: u64| l.saturating_sub(at) > SERIES_GAP) {
                    break;
                }
                last = Some(at);
                self.seq.insert(0, id);
            }
        }
        if self.seq.is_empty() {
            return None;
        }
        let id = self.seq.remove(0);
        // A copy made in the middle of the series (after this one) comes in the next.
        self.seq_mark = self.seq_mark.max(id);
        Some(id)
    }

    /// Entries read from the disk at the start of the session (newest first); the copies
    /// of earlier sessions are not a series to paste in sequence.
    pub fn restore(&mut self, mut entries: Vec<ClipEntry>) {
        entries.sort_by(|a, b| b.at.cmp(&a.at).then(b.id.cmp(&a.id)));
        self.next_id = entries.iter().map(|e| e.id).max().unwrap_or(0).max(self.next_id);
        self.seq_mark = self.next_id;
        self.history = entries;
    }
}

/// A stored entry back into the history (the label, the kind and the search text are
/// worked out again).
pub fn entry_from(id: u64, at: u64, pinned: bool, data: Vec<(String, Vec<u8>)>) -> ClipEntry {
    let label = label_of(&data);
    let (kind, norm) = (kind_of(&data), norm_of(&data, &label));
    ClipEntry { id, data: data.into_iter().map(|(m, d)| (m, Arc::new(d))).collect(), label, secret: false, pinned, at, kind, norm }
}

/// What the copy is: files, a picture, or text (an address and a colour apart).
fn kind_of(data: &[(String, Vec<u8>)]) -> ClipKind {
    if data.iter().any(|(m, _)| m == "text/uri-list" || m == "x-special/gnome-copied-files") {
        return ClipKind::Files;
    }
    match text_of(data) {
        Some(t) => {
            let t = t.trim();
            let one_word = !t.is_empty() && !t.contains(char::is_whitespace);
            if one_word && (t.starts_with("http://") || t.starts_with("https://")) {
                ClipKind::Link
            } else if is_color(t) {
                ClipKind::Color
            } else {
                ClipKind::Text
            }
        }
        None if data.iter().any(|(m, _)| m.starts_with("image/")) => ClipKind::Image,
        None => ClipKind::Text,
    }
}

/// "#1e90ff", "#fff", "rgb(30, 144, 255)", "hsl(210 100% 56%)".
fn is_color(t: &str) -> bool {
    let low = t.to_ascii_lowercase();
    if let Some(hex) = low.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    ["rgb(", "rgba(", "hsl(", "hsla(", "oklch("].iter().any(|p| low.starts_with(p)) && low.ends_with(')') && low.len() <= 48
}

/// The text the search looks in.
fn norm_of(data: &[(String, Vec<u8>)], label: &str) -> String {
    let text = text_of(data).map(|t| t.chars().take(SEARCH_CHARS).collect::<String>()).unwrap_or_default();
    crate::search::normalize(&format!("{label} {text}"))
}

/// Wayland apps that went away (from `ClientData::disconnected`, outside the state).
pub static GONE: std::sync::Mutex<Option<Sender<smithay::reexports::wayland_server::backend::ClientId>>> = std::sync::Mutex::new(None);

pub struct ClipRead {
    generation: u64,
    data: Vec<(String, Vec<u8>)>,
}

/// How many entries the history keeps, and how much in all.
const MAX_ENTRIES: usize = 1000;
/// How much of a text the search looks in.
/// Paste in sequence: two copies further apart than this (seconds) are not one series.
const SERIES_GAP: u64 = 300;
const SEARCH_CHARS: usize = 4000;
const MAX_TOTAL: usize = 128 << 20;
/// The most read from one copy (each type, all types) and how long it may take.
const MAX_TYPE: usize = 32 << 20;
const MAX_COPY: usize = 64 << 20;
const READ_TIME: Duration = Duration::from_secs(3);
/// Types not worth reading (X11 bookkeeping).
const SKIP: [&str; 6] = ["TARGETS", "MULTIPLE", "TIMESTAMP", "SAVE_TARGETS", "DELETE", "INSERT_SELECTION"];
const SECRET_HINT: &str = "x-kde-passwordManagerHint";

/// A pipe: (read end, write end), closed on exec.
pub(crate) fn pipe() -> Option<(OwnedFd, OwnedFd)> {
    let mut fds = [0; 2];
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return None;
    }
    Some(unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) })
}

/// Reads all the pipes at the same time (an app may write them in any order) until each
/// ends, up to the limits. Only the types that ended whole are kept.
fn read_all(pipes: Vec<(String, OwnedFd)>) -> Vec<(String, Vec<u8>)> {
    let deadline = Instant::now() + READ_TIME;
    // The order the app offered them in (its preferred type first) is kept: an app that
    // pastes the first type it knows gets the same as from the app that copied.
    let order: Vec<String> = pipes.iter().map(|(m, _)| m.clone()).collect();
    let mut open: Vec<(String, OwnedFd, Vec<u8>)> = pipes.into_iter().map(|(m, f)| (m, f, Vec::new())).collect();
    let mut done = Vec::new();
    let mut total = 0usize;
    let mut buf = vec![0u8; 64 << 10];
    while !open.is_empty() {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        let mut pfds: Vec<libc::pollfd> = open.iter().map(|(_, f, _)| libc::pollfd { fd: f.as_raw_fd(), events: libc::POLLIN, revents: 0 }).collect();
        let n = unsafe { libc::poll(pfds.as_mut_ptr(), pfds.len() as libc::nfds_t, left.as_millis().min(1000) as i32) };
        if n < 0 {
            break;
        }
        let mut finished = Vec::new();
        for (i, p) in pfds.iter().enumerate() {
            if p.revents == 0 {
                continue;
            }
            let r = unsafe { libc::read(p.fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
            if r > 0 {
                let r = r as usize;
                total += r;
                open[i].2.extend_from_slice(&buf[..r]);
                if open[i].2.len() > MAX_TYPE || total > MAX_COPY {
                    // Too big: this type is left out.
                    open[i].2 = Vec::new();
                    finished.push((i, false));
                }
            } else if r == 0 {
                finished.push((i, true));
            } else if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                finished.push((i, false));
            }
        }
        finished.sort_by(|a, b| b.0.cmp(&a.0));
        for (i, whole) in finished {
            let (m, _, data) = open.remove(i);
            if whole {
                done.push((m, data));
            }
        }
    }
    done.sort_by_key(|(m, _)| order.iter().position(|o| o == m));
    done
}

pub(crate) const TEXT_TYPES: [&str; 5] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING", "TEXT"];

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The text in the copy, if there is text.
fn text_of(data: &[(String, Vec<u8>)]) -> Option<String> {
    TEXT_TYPES.iter().find_map(|t| data.iter().find(|(m, _)| m == t)).map(|(_, d)| String::from_utf8_lossy(d).into_owned())
}

/// What the menu shows for a copy: the start of the text, the size of a picture, the
/// name of the file (or how many).
fn label_of(data: &[(String, Vec<u8>)]) -> String {
    if let Some((_, uris)) = data.iter().find(|(m, _)| m == "text/uri-list") {
        let files: Vec<&str> = std::str::from_utf8(uris).unwrap_or("").lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        if files.len() == 1 {
            let name = files[0].rsplit('/').next().unwrap_or(files[0]);
            return crate::desk::decode_uri(name);
        }
        if files.len() > 1 {
            return tr!("{} arquivos", files.len()).to_string();
        }
    }
    if let Some(t) = text_of(data) {
        let one: String = t.split_whitespace().collect::<Vec<_>>().join(" ");
        if !one.is_empty() {
            let mut s: String = one.chars().take(60).collect();
            if one.chars().count() > 60 {
                s.push('…');
            }
            return s;
        }
    }
    if let Some((_, png)) = data.iter().find(|(m, _)| m == "image/png") {
        // The size is in the header (IHDR): width and height after the signature.
        if png.len() > 24 {
            let w = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
            let h = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
            return tr!("Imagem ({}×{})", w, h).to_string();
        }
    }
    if data.iter().any(|(m, _)| m.starts_with("image/")) {
        return tr!("Imagem").to_string();
    }
    tr!("Conteúdo copiado").to_string()
}

impl Glove {
    fn clip_sender(&mut self) -> Sender<ClipRead> {
        if let Some(tx) = &self.clip.tx {
            return tx.clone();
        }
        let (tx, rx) = channel::<ClipRead>();
        let _ = self.loop_handle.insert_source(rx, |ev, _, data| {
            if let ChannelEvent::Msg(r) = ev {
                data.state.clip_arrived(r);
            }
        });
        self.clip.tx = Some(tx.clone());
        tx
    }

    /// The types read for the history (and to take over when the app goes): the text
    /// ones, HTML, the list of files and a picture. The heavy or app-own types are left to
    /// the app while it is open.
    fn clip_types(mimes: &[String]) -> Vec<String> {
        const LIGHT: [&str; 10] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING", "TEXT", "text/html", "text/uri-list", "x-special/gnome-copied-files", "image/png", SECRET_HINT];
        let mut v: Vec<String> = mimes.iter().filter(|m| LIGHT.contains(&m.as_str())).cloned().collect();
        // A picture in another format only: that one.
        if v.is_empty() {
            v.extend(mimes.iter().filter(|m| m.starts_with("image/")).take(1).cloned());
        }
        v.retain(|m| !SKIP.contains(&m.as_str()));
        v
    }

    /// Watches for apps going away (the owner of the clipboard among them).
    fn clip_watch_gone(&mut self) {
        if self.clip.gone_watch {
            return;
        }
        self.clip.gone_watch = true;
        let (tx, rx) = channel::<smithay::reexports::wayland_server::backend::ClientId>();
        if let Ok(mut g) = GONE.lock() {
            *g = Some(tx);
        }
        let _ = self.loop_handle.insert_source(rx, |ev, _, data| {
            if let ChannelEvent::Msg(id) = ev {
                data.state.clip_client_gone(id);
            }
        });
    }

    /// A Wayland app copied: it goes on to the X11 apps at once, and the light types are
    /// read (after this call: the new selection is only set when the handler returns).
    pub fn clip_from_wayland(&mut self, mimes: Vec<String>) {
        self.clip_watch_gone();
        self.clip.copier = self.focused_window().map(|w| crate::shell::window_info(&w).1).unwrap_or_default();
        self.clip.generation += 1;
        let generation = self.clip.generation;
        self.clip.owner_client = self.seat.get_keyboard().and_then(|k| k.current_focus()).and_then(|f| {
            use smithay::{reexports::wayland_server::Resource, wayland::seat::WaylandFocus};
            f.wl_surface().and_then(|s| s.client()).map(|c| c.id())
        });
        self.clip.x11_owned = false;
        self.clip.pending = None;
        self.clip.owner_gone = false;
        if let Some(xwm) = self.xwm.as_mut() {
            let _ = xwm.new_selection(SelectionTarget::Clipboard, Some(mimes.clone()));
        }
        let types = Self::clip_types(&mimes);
        self.loop_handle.insert_idle(move |data| {
            let st = &mut data.state;
            if st.clip.generation != generation {
                return;
            }
            let seat = st.seat.clone();
            let mut pipes = Vec::new();
            for m in types {
                let Some((r, w)) = pipe() else { continue };
                if request_data_device_client_selection(&seat, m.clone(), w).is_ok() {
                    pipes.push((m, r));
                }
            }
            st.clip_read(generation, pipes);
        });
    }

    /// A Wayland app went away: if it owned the clipboard, Glove takes over with what it
    /// kept.
    pub fn clip_client_gone(&mut self, id: smithay::reexports::wayland_server::backend::ClientId) {
        if self.clip.owner_client.as_ref() != Some(&id) {
            return;
        }
        self.clip.owner_client = None;
        self.clip_owner_gone();
    }

    /// The Wayland app's offer was withdrawn with no new one (its window or its data
    /// source went, the app may still run): Glove takes over with what it read, as when
    /// the app quits (after the handler returns: smithay sets the empty selection then).
    /// A copy marked secret is let go (a password manager clearing it stays cleared).
    pub fn clip_source_gone(&mut self) {
        let generation = self.clip.generation;
        self.loop_handle.insert_idle(move |data| {
            let st = &mut data.state;
            if st.clip.generation != generation {
                return;
            }
            let secret = st.clip.pending.is_some_and(|id| st.clip.history.iter().any(|e| e.id == id && e.secret));
            if st.clip.owner_client.is_some() && !secret {
                st.clip.owner_client = None;
                st.clip_owner_gone();
            } else if let Some(xwm) = st.xwm.as_mut() {
                let _ = xwm.new_selection(SelectionTarget::Clipboard, None);
            }
        });
    }

    /// The X11 app that owned the clipboard let it go (it closed).
    pub fn clip_x11_cleared(&mut self) {
        if self.clip.x11_owned {
            self.clip.x11_owned = false;
            self.clip_owner_gone();
        }
    }

    fn clip_owner_gone(&mut self) {
        match self.clip.pending.take() {
            Some(id) => {
                if let Some(e) = self.clip.history.iter().find(|e| e.id == id) {
                    let mimes: Vec<String> = e.data.iter().map(|(m, _)| m.clone()).collect();
                    self.clip_offer(id, mimes);
                }
            }
            None => self.clip.owner_gone = true,
        }
    }

    /// An X11 app copied: the Wayland apps can paste at once (Glove passes the requests
    /// on), and it is read to be kept.
    pub fn clip_from_x11(&mut self, mimes: Vec<String>) {
        self.clip.copier = self.focused_window().map(|w| crate::shell::window_info(&w).1).unwrap_or_default();
        self.clip.generation += 1;
        let generation = self.clip.generation;
        self.clip.owner_client = None;
        self.clip.x11_owned = true;
        self.clip.pending = None;
        self.clip.owner_gone = false;
        let dh = self.display_handle.clone();
        set_data_device_selection(&dh, &self.seat.clone(), mimes.clone(), ClipOwner::X11);
        let handle = self.loop_handle.clone();
        let mut pipes = Vec::new();
        if let Some(xwm) = self.xwm.as_mut() {
            for m in Self::clip_types(&mimes) {
                let Some((r, w)) = pipe() else { continue };
                if xwm.send_selection(SelectionTarget::Clipboard, m.clone(), w, handle.clone()).is_ok() {
                    pipes.push((m, r));
                }
            }
        }
        self.clip_read(generation, pipes);
    }

    fn clip_read(&mut self, generation: u64, pipes: Vec<(String, OwnedFd)>) {
        if pipes.is_empty() {
            return;
        }
        let tx = self.clip_sender();
        std::thread::spawn(move || {
            let data = read_all(pipes);
            let _ = tx.send(ClipRead { generation, data });
        });
    }

    /// The copy was read: it goes into the history; the app stays the owner (Glove takes
    /// over when it goes away, or already went).
    fn clip_arrived(&mut self, r: ClipRead) {
        if r.generation != self.clip.generation || r.data.is_empty() {
            return;
        }
        let app = self.clip.copier.clone();
        let id = self.clip_add(r.data, &app);
        self.clip.current = Some(id);
        self.clip.settled = r.generation;
        self.clip.pending = Some(id);
        self.nearby_share_late();
        if std::mem::take(&mut self.clip.owner_gone) {
            self.clip_owner_gone();
        }
    }

    /// Keeps a copy made by Glove itself (files of the desk, a screenshot) as the newest
    /// entry and makes it the clipboard.
    pub fn clip_keep(&mut self, data: Vec<(String, Vec<u8>)>) {
        let mimes: Vec<String> = data.iter().map(|(m, _)| m.clone()).collect();
        let id = self.clip_add(data, "");
        self.clip.generation += 1;
        self.clip.owner_client = None;
        self.clip.x11_owned = false;
        self.clip.pending = None;
        self.clip_offer(id, mimes);
    }

    /// The copy as the newest entry of the history, and on disk when the person keeps the
    /// history between sessions. `app`: who copied (an excluded app's copy stays out).
    fn clip_add(&mut self, data: Vec<(String, Vec<u8>)>, app: &str) -> u64 {
        let hidden = self.config.clipboard.excludes(app);
        let (id, gone) = self.clip.add(data, now_secs(), hidden);
        self.clip_forget(&gone);
        self.clip_store(id);
        id
    }

    /// Writes an entry to disk (in another thread), when the history is kept there and the
    /// entry may be seen.
    fn clip_store(&self, id: u64) {
        if !self.config.clipboard.on_disk() {
            return;
        }
        let Some(e) = self.clip.history.iter().find(|e| e.id == id && !e.secret) else { return };
        let (at, pinned, data) = (e.at, e.pinned, e.data.clone());
        std::thread::spawn(move || {
            if let Err(err) = crate::clipstore::save(&crate::clipstore::dir(), id, at, pinned, &data) {
                tracing::warn!("clipboard: entry {id} not kept on disk: {err}");
            }
        });
    }

    /// Takes entries off the disk.
    fn clip_forget(&self, ids: &[u64]) {
        if ids.is_empty() {
            return;
        }
        let ids = ids.to_vec();
        std::thread::spawn(move || {
            let dir = crate::clipstore::dir();
            for id in ids {
                crate::clipstore::remove(&dir, id);
            }
        });
    }

    /// At the start of the session and when the preference changes: the history kept on
    /// disk comes back (once), what is past its time goes, and a history that is no longer
    /// kept on disk is erased from it.
    pub fn clip_apply_prefs(&mut self) {
        let prefs = self.config.clipboard.clone();
        if !prefs.on_disk() {
            self.clip.restored = false;
            std::thread::spawn(|| crate::clipstore::remove_all(&crate::clipstore::dir()));
            return;
        }
        if !std::mem::replace(&mut self.clip.restored, true) {
            if self.clip.history.is_empty() {
                self.clip.restore(crate::clipstore::load(&crate::clipstore::dir()));
            } else {
                // Turned on in the middle of a session: what is in memory goes to disk.
                for id in self.clip.history.iter().filter(|e| !e.secret).map(|e| e.id).collect::<Vec<_>>() {
                    self.clip_store(id);
                }
            }
        }
        if let Some(keep) = prefs.keep_secs() {
            let gone = self.clip.expire(now_secs(), keep);
            self.clip_forget(&gone);
        }
    }

    fn clip_offer(&mut self, id: u64, mimes: Vec<String>) {
        self.clip.current = Some(id);
        self.clip.settled = self.clip.generation;
        let dh = self.display_handle.clone();
        set_data_device_selection(&dh, &self.seat.clone(), mimes.clone(), ClipOwner::History(id));
        if let Some(xwm) = self.xwm.as_mut() {
            let _ = xwm.new_selection(SelectionTarget::Clipboard, Some(mimes));
        }
    }

    /// Makes an entry of the history the clipboard again (it goes to the top).
    pub fn clip_use(&mut self, id: u64) {
        let Some(i) = self.clip.history.iter().position(|e| e.id == id) else { return };
        let e = self.clip.history.remove(i);
        let mimes: Vec<String> = e.data.iter().map(|(m, _)| m.clone()).collect();
        self.clip.history.insert(0, e);
        self.clip.generation += 1;
        self.clip.owner_client = None;
        self.clip.x11_owned = false;
        self.clip.pending = None;
        self.clip_offer(id, mimes);
    }

    pub fn clip_delete(&mut self, id: u64) {
        self.clip.remove(id);
        self.clip_forget(&[id]);
    }

    /// Clears the history (the pinned entries stay; what is the clipboard now stays out
    /// of sight, so pasting still works).
    pub fn clip_clear(&mut self) {
        let gone = self.clip.clear();
        self.clip_forget(&gone);
    }

    pub fn clip_pin(&mut self, id: u64, on: bool) {
        if self.clip.pin(id, on) {
            self.clip_store(id);
        }
    }

    /// Offers an entry as the clipboard where it is in the history, only in `mimes`.
    fn clip_offer_as(&mut self, id: u64, mimes: Vec<String>) {
        self.clip.generation += 1;
        self.clip.owner_client = None;
        self.clip.x11_owned = false;
        self.clip.pending = None;
        self.clip_offer(id, mimes);
    }

    /// The text of what the clipboard holds now, if it is text.
    pub fn clip_current_text(&self) -> Option<String> {
        let e = self.clip.history.iter().find(|e| Some(e.id) == self.clip.current)?;
        let d = TEXT_TYPES.iter().find_map(|t| e.data.iter().find(|(m, _)| m == t)).map(|(_, d)| d)?;
        Some(String::from_utf8_lossy(d).into_owned())
    }

    /// Pastes what is the clipboard now where one was typing.
    pub fn clip_paste_now(&mut self) {
        self.clip_paste_soon();
    }

    /// Pastes after the panel or the menu closes and the window has the keyboard again.
    fn clip_paste_soon(&mut self) {
        let terminal = self.focused_window().map(|w| crate::shell::window_info(&w).1.to_lowercase()).is_some_and(|a| a.contains("term") || a.contains("konsole") || a.contains("kitty") || a.contains("alacritty") || a.contains("ptyxis"));
        use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
        // With the keys of the shortcut still down (Super, Ctrl+1) the window would get
        // another combination: the paste waits for them to go up, for a while.
        let mut tries = 0;
        let _ = self.loop_handle.insert_source(Timer::from_duration(Duration::from_millis(60)), move |_, _, data| {
            let held = data.state.seat.get_keyboard().map(|k| k.modifier_state()).is_some_and(|m| m.ctrl || m.alt || m.shift || m.logo);
            tries += 1;
            if held && tries < 100 {
                return TimeoutAction::ToDuration(Duration::from_millis(30));
            }
            data.state.inject_paste(terminal);
            TimeoutAction::Drop
        });
    }

    /// Pastes only the text of an entry (no style, no picture).
    pub fn clip_paste_plain(&mut self, id: u64) {
        let Some(e) = self.clip.history.iter().find(|e| e.id == id) else { return };
        let mimes: Vec<String> = e.data.iter().map(|(m, _)| m.clone()).filter(|m| TEXT_TYPES.contains(&m.as_str())).collect();
        if mimes.is_empty() {
            return;
        }
        self.clip_offer_as(id, mimes);
        self.clip_paste_soon();
    }

    /// Paste in sequence: each press pastes the next copy of the series, oldest first;
    /// with nothing left, a notice says so.
    pub fn clip_paste_next(&mut self) {
        // A copy of the series deleted meanwhile is skipped.
        while let Some(id) = self.clip.sequence_next() {
            let Some(e) = self.clip.history.iter().find(|e| e.id == id) else { continue };
            let mimes: Vec<String> = e.data.iter().map(|(m, _)| m.clone()).collect();
            self.clip_offer_as(id, mimes);
            self.clip_paste_soon();
            return;
        }
        self.show_text_notice(tr!("Não há mais o que colar").to_string());
    }

    /// An entry whose files are in another computer: offered now, and brought when pasted
    /// (nearby.rs). Out of the history and of the disk. Gives its id.
    pub(crate) fn clip_far(&mut self, data: Vec<(String, Vec<u8>)>) -> u64 {
        let mimes: Vec<String> = data.iter().map(|(m, _)| m.clone()).collect();
        let (id, gone) = self.clip.add(data, now_secs(), true);
        self.clip_forget(&gone);
        self.clip_offer_as(id, mimes);
        id
    }

    /// The data of what is the clipboard now, if it is known and not a secret.
    pub(crate) fn clip_open(&self) -> Option<&ClipEntry> {
        self.clip.history.iter().find(|e| Some(e.id) == self.clip.current && !e.secret)
    }

    /// Gives an entry to who pastes.
    pub(crate) fn clip_give(&mut self, id: u64, mime: String, fd: OwnedFd) {
        if let Some(fd) = self.nearby_paste(id, &mime, fd) {
            self.clip_send(id, &mime, fd);
        }
    }

    /// Writes the data of an entry in the type asked for (in another thread: a big
    /// picture into a pipe takes a while).
    pub fn clip_send(&self, id: u64, mime: &str, fd: OwnedFd) {
        let Some(d) = self.clip.history.iter().find(|e| e.id == id).and_then(|e| e.data.iter().find(|(m, _)| m == mime).map(|(_, d)| d.clone())) else { return };
        std::thread::spawn(move || {
            use std::io::Write;
            let _ = std::fs::File::from(fd).write_all(&d);
        });
    }

    /// An X11 app wants what the Wayland apps (or Glove) offer.
    pub fn clip_send_to_x11(&mut self, mime: String, fd: OwnedFd) {
        let owner = current_data_device_selection_userdata(&self.seat).map(|o| o.clone());
        match owner {
            Some(ClipOwner::History(id)) => self.clip_give(id, mime, fd),
            Some(ClipOwner::X11) => {}
            None => {
                let _ = request_data_device_client_selection(&self.seat, mime, fd);
            }
        }
    }

    /// A Wayland app wants what Glove offers.
    pub fn clip_send_to_wayland(&mut self, owner: &ClipOwner, mime: String, fd: OwnedFd) {
        match owner {
            ClipOwner::History(id) => self.clip_give(*id, mime, fd),
            ClipOwner::X11 => {
                let handle = self.loop_handle.clone();
                if let Some(xwm) = self.xwm.as_mut() {
                    let _ = xwm.send_selection(SelectionTarget::Clipboard, mime, fd, handle);
                }
            }
        }
    }

    /// The history as a menu. `paste`: choosing also pastes (the window where one is
    /// typing); otherwise it only becomes the clipboard.
    pub fn clipboard_menu(&self, paste: bool) -> Vec<MenuNode> {
        let shown: Vec<&ClipEntry> = self.clip.history.iter().filter(|e| !e.secret).take(20).collect();
        let mut v = Vec::new();
        if shown.is_empty() {
            v.push(MenuNode::new(MenuItem::item(tr!("Nada copiado ainda")).disabled(), None));
        }
        for e in &shown {
            let action = if paste { MenuAction::ClipPaste(e.id) } else { MenuAction::ClipUse(e.id) };
            v.push(MenuNode::new(MenuItem::check(e.label.clone(), self.clip.current == Some(e.id)), Some(action)));
        }
        if !paste && !shown.is_empty() {
            v.push(MenuNode::sep());
            let mut del = MenuNode::new(MenuItem::sub(tr!("Apagar")), None);
            del.sub = shown.iter().map(|e| MenuNode::new(MenuItem::item(e.label.clone()), Some(MenuAction::ClipDelete(e.id)))).collect();
            v.push(del);
            v.push(MenuNode::new(MenuItem::item(tr!("Limpar Histórico")), Some(MenuAction::ClipClear)));
        }
        v
    }

    /// Super+Shift+V: the history next to where one is typing (the mouse, if it is on the
    /// window in focus; otherwise the middle of that window). Choosing pastes.
    pub fn show_clipboard_popup(&mut self) {
        let nodes = self.clipboard_menu(true);
        let pos = match self.focused_window().and_then(|w| self.space.element_geometry(&w)) {
            Some(g) if g.to_f64().contains(self.pointer_pos) => self.pointer_pos,
            Some(g) => ((g.loc.x + g.size.w / 3) as f64, (g.loc.y + g.size.h / 3) as f64).into(),
            None => self.pointer_pos,
        };
        self.show_context_menu(nodes, pos);
    }

    /// Chooses an entry and pastes it in the window in focus (Ctrl+V; in a terminal,
    /// Ctrl+Shift+V).
    pub fn clip_paste(&mut self, id: u64) {
        self.clip_use(id);
        self.clip_paste_soon();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<(String, Vec<u8>)> {
        vec![("text/plain;charset=utf-8".to_string(), s.as_bytes().to_vec())]
    }

    #[test]
    fn pinned_entries_outlive_delete_all_and_the_time_limit() {
        let mut c = Clipboard::default();
        let (a, _) = c.add(text("fatura de maio"), 100, false);
        let (b, _) = c.add(text("outra coisa"), 200, false);
        assert!(c.pin(a, true));
        // Past the time limit: the pinned one stays, the other goes.
        assert_eq!(c.expire(100_000, 3600), vec![b]);
        assert_eq!(c.listed(&[], None).iter().map(|e| e.id).collect::<Vec<_>>(), [a]);
        let (d, _) = c.add(text("mais uma"), 100_001, false);
        c.current = Some(d);
        let gone = c.clear();
        assert!(gone.contains(&d) && !gone.contains(&a));
        // Only the pinned one is listed; the clipboard of now still pastes, out of sight.
        assert_eq!(c.listed(&[], None).iter().map(|e| e.id).collect::<Vec<_>>(), [a]);
        assert!(c.history.iter().any(|e| e.id == d && e.secret));
        // Copying the pinned text again keeps the pin.
        let (again, gone) = c.add(text("fatura de maio"), 100_002, false);
        assert!(gone.contains(&a));
        assert_eq!(c.pinned_nth(0), Some(again));
    }

    #[test]
    fn the_history_is_searched_and_filtered_by_kind() {
        let mut c = Clipboard::default();
        c.add(text("Fatura número 12"), 1, false);
        c.add(text("https://exemplo.org/fatura"), 2, false);
        c.add(text("#1e90ff"), 3, false);
        c.add(vec![("text/uri-list".to_string(), b"file:///home/x/fatura.pdf\r\n".to_vec())], 4, false);
        c.add(vec![("image/png".to_string(), vec![0u8; 30])], 5, false);
        let labels = |v: Vec<&ClipEntry>| v.iter().map(|e| e.kind).collect::<Vec<_>>();
        assert_eq!(labels(c.listed(&["fatura"], None)), [ClipKind::Files, ClipKind::Link, ClipKind::Text]);
        assert_eq!(labels(c.listed(&["numero", "fatura"], None)), [ClipKind::Text]);
        assert_eq!(labels(c.listed(&[], Some(ClipKind::Color))), [ClipKind::Color]);
        assert_eq!(labels(c.listed(&[], Some(ClipKind::Image))), [ClipKind::Image]);
        assert_eq!(c.listed(&["nada"], None).len(), 0);
        assert!(is_color("rgb(30, 144, 255)") && is_color("#FFF") && !is_color("#12") && !is_color("rgb"));
    }

    #[test]
    fn a_secret_or_an_excluded_copy_stays_out() {
        let mut c = Clipboard::default();
        let mut secret = text("s3nha");
        secret.push((SECRET_HINT.to_string(), b"secret".to_vec()));
        let (s, _) = c.add(secret, 1, false);
        let (h, _) = c.add(text("de um app excluído"), 2, true);
        assert!(c.listed(&[], None).is_empty());
        assert!(!c.pin(s, true) && !c.pin(h, true));
        // The next copy takes the hidden ones out for good.
        c.add(text("normal"), 3, false);
        assert_eq!(c.history.len(), 1);
    }

    #[test]
    fn paste_in_sequence_goes_from_the_oldest_copy() {
        let mut c = Clipboard::default();
        c.add(text("antes"), 1, false);
        // What was there when the session started is not part of a series.
        let before = std::mem::take(&mut c.history);
        c.restore(before);
        let (a, _) = c.add(text("A"), 2, false);
        let (b, _) = c.add(text("B"), 3, false);
        let (d, _) = c.add(text("C"), 4, false);
        assert_eq!([c.sequence_next(), c.sequence_next(), c.sequence_next()], [Some(a), Some(b), Some(d)]);
        assert_eq!(c.sequence_next(), None);
        // A new series: only what was copied after the last one.
        let (e, _) = c.add(text("D"), 5, false);
        assert_eq!([c.sequence_next(), c.sequence_next()], [Some(e), None]);
        // A copy of long before is not carried along; one made in the middle of a series
        // comes right after it.
        c.add(text("de manhã"), 1000, false);
        let (f, _) = c.add(text("F"), 9000, false);
        let (g, _) = c.add(text("G"), 9010, false);
        assert_eq!(c.sequence_next(), Some(f));
        let (h, _) = c.add(text("H"), 9020, false);
        assert_eq!([c.sequence_next(), c.sequence_next(), c.sequence_next()], [Some(g), Some(h), None]);
    }

    #[test]
    fn a_thousand_entries_are_filtered_in_time() {
        let mut c = Clipboard::default();
        for i in 0..1000 {
            c.add(text(&format!("texto copiado número {i} com algumas palavras a mais para ter tamanho de frase")), i, false);
        }
        assert_eq!(c.history.len(), 1000);
        let t = Instant::now();
        let found = c.listed(&["numero", "99"], None).len();
        let took = t.elapsed();
        // 99, 199 … 999 and 990 … 998.
        assert_eq!(found, 19);
        assert!(took < Duration::from_millis(8), "{took:?}");
    }

    #[test]
    fn read_keeps_the_offered_order() {
        // The second type ends first; the kept order is still the app's.
        let (r1, w1) = pipe().unwrap();
        let (r2, w2) = pipe().unwrap();
        let t = std::thread::spawn(move || {
            let mut f2 = std::fs::File::from(w2);
            std::io::Write::write_all(&mut f2, b"png").unwrap();
            drop(f2);
            std::thread::sleep(Duration::from_millis(50));
            let mut f1 = std::fs::File::from(w1);
            std::io::Write::write_all(&mut f1, b"file:///a.png").unwrap();
        });
        let got = read_all(vec![("text/uri-list".into(), r1), ("image/png".into(), r2)]);
        t.join().unwrap();
        let types: Vec<&str> = got.iter().map(|(m, _)| m.as_str()).collect();
        assert_eq!(types, ["text/uri-list", "image/png"]);
    }

    #[test]
    fn nomes_no_menu() {
        let t = |s: &str| vec![("text/plain;charset=utf-8".to_string(), s.as_bytes().to_vec())];
        assert_eq!(label_of(&t("  olá\n  mundo  ")), "olá mundo");
        let long = "a".repeat(80);
        assert_eq!(label_of(&t(&long)).chars().count(), 61);
        let files = vec![("text/uri-list".to_string(), b"file:///home/x/foto%20nova.png\r\n".to_vec())];
        assert_eq!(label_of(&files), "foto nova.png");
        let mut png = vec![0u8; 30];
        png[16..20].copy_from_slice(&800u32.to_be_bytes());
        png[20..24].copy_from_slice(&600u32.to_be_bytes());
        assert_eq!(label_of(&[("image/png".to_string(), png)]), "Imagem (800×600)");
    }

    #[test]
    fn le_os_canos_juntos() {
        let (r1, w1) = pipe().unwrap();
        let (r2, w2) = pipe().unwrap();
        std::thread::spawn(move || {
            use std::io::Write;
            let mut a = std::fs::File::from(w1);
            let mut b = std::fs::File::from(w2);
            // Big enough to fill a pipe: written in turns, read together.
            let chunk = vec![7u8; 100_000];
            b.write_all(&chunk).unwrap();
            drop(b);
            a.write_all(b"texto").unwrap();
        });
        let mut got = read_all(vec![("a".into(), r1), ("b".into(), r2)]);
        got.sort_by(|x, y| x.0.cmp(&y.0));
        assert_eq!(got[0], ("a".to_string(), b"texto".to_vec()));
        assert_eq!(got[1].1.len(), 100_000);
    }
}
