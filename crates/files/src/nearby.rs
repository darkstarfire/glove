//! The paired computers with Glove (Preferences > Nearby Devices): sending files to them, and what
//! was pasted from them. Who does it is `glove-nearby`, by its local socket (lines of JSON).

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Where glove-nearby leaves what is pasted from another computer, to be taken from there.
pub fn stage() -> PathBuf {
    let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    cache.unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache")).join("glove/nearby")
}

fn talk() -> Option<(UnixStream, serde_json::Value)> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
    let s = UnixStream::connect(Path::new(&dir).join("glove-nearby.sock")).ok()?;
    // It is in this computer: if it does not answer now, it is hung.
    s.set_read_timeout(Some(Duration::from_millis(200))).ok()?;
    s.set_write_timeout(Some(Duration::from_millis(500))).ok()?;
    let mut line = String::new();
    BufReader::new(&s).read_line(&mut line).ok()?;
    Some((s, serde_json::from_str(&line).ok()?))
}

fn devices(v: &serde_json::Value) -> Vec<(String, String)> {
    let yes = |d: &serde_json::Value, k: &str| d[k].as_bool() == Some(true);
    let all = v["devices"].as_array().map(Vec::as_slice).unwrap_or_default();
    all.iter().filter(|d| yes(d, "paired") && yes(d, "near")).filter_map(|d| Some((d["id"].as_str()?.to_string(), d["name"].as_str()?.to_string()))).collect()
}

/// The paired computers that are near: who they are and their names. Kept for a moment, as an open
/// menu asks at each frame.
pub fn near() -> Vec<(String, String)> {
    type Kept = Option<(Instant, Vec<(String, String)>)>;
    thread_local!(static KEPT: RefCell<Kept> = const { RefCell::new(None) });
    KEPT.with_borrow_mut(|k| match k {
        Some((at, v)) if at.elapsed() < Duration::from_secs(3) => v.clone(),
        _ => {
            let v = talk().map(|(_, v)| devices(&v)).unwrap_or_default();
            *k = Some((Instant::now(), v.clone()));
            v
        }
    })
}

/// Asks to send. The window of how it goes is of glove-nearby.
pub fn send(id: &str, paths: &[PathBuf]) -> bool {
    let Some((mut s, _)) = talk() else { return false };
    let order = serde_json::json!({"do": "send", "id": id, "paths": paths});
    s.write_all(format!("{order}\n").as_bytes()).is_ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_paired_ones_that_are_near() {
        let v = serde_json::json!({"devices": [{"id": "a", "name": "Sala", "paired": true, "near": true}, {"id": "b", "name": "Longe", "paired": true, "near": false}, {"id": "c", "name": "Outro", "paired": false, "near": true}]});
        assert_eq!(super::devices(&v), [("a".to_string(), "Sala".to_string())]);
        assert!(super::devices(&serde_json::json!({})).is_empty());
    }
}
