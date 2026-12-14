//! The clipboard history on disk, for who chose to keep it between sessions: one file
//! per copy in `~/.local/share/glove/clipboard`, readable only by the user (the folder
//! 0700, each file 0600). Secret copies never come here (the caller leaves them out).

use std::{
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::clipboard::ClipEntry;

const MAGIC: &str = "glove-clip 1";

pub fn dir() -> PathBuf {
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    data.join("glove/clipboard")
}

fn file(dir: &Path, id: u64) -> PathBuf {
    dir.join(format!("{id}.clip"))
}

/// Writes one copy: a header in text (when, pinned, each type and its size) and the data.
/// Written aside and renamed, so a file is never half written.
pub fn save(dir: &Path, id: u64, at: u64, pinned: bool, data: &[(String, Arc<Vec<u8>>)]) -> std::io::Result<()> {
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let tmp = dir.join(format!(".{id}.tmp"));
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
    let mut head = format!("{MAGIC}\n{at}\n{}\n{}\n", pinned as u8, data.len());
    for (mime, d) in data {
        head.push_str(&format!("{} {}\n", d.len(), mime.replace('\n', " ")));
    }
    f.write_all(head.as_bytes())?;
    for (_, d) in data {
        f.write_all(d)?;
    }
    f.sync_all()?;
    std::fs::rename(tmp, file(dir, id))
}

fn read(path: &Path) -> Option<ClipEntry> {
    let id: u64 = path.file_stem()?.to_str()?.parse().ok()?;
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.read_to_end(&mut bytes).ok()?;
    let mut pos = 0;
    let mut line = |bytes: &[u8]| -> Option<String> {
        let end = bytes[pos..].iter().position(|b| *b == b'\n')? + pos;
        let l = std::str::from_utf8(&bytes[pos..end]).ok()?.to_string();
        pos = end + 1;
        Some(l)
    };
    if line(&bytes)? != MAGIC {
        return None;
    }
    let at: u64 = line(&bytes)?.parse().ok()?;
    let pinned = line(&bytes)? == "1";
    let n: usize = line(&bytes)?.parse().ok()?;
    let mut types = Vec::new();
    for _ in 0..n.min(64) {
        let l = line(&bytes)?;
        let (len, mime) = l.split_once(' ')?;
        types.push((mime.to_string(), len.parse::<usize>().ok()?));
    }
    let mut data = Vec::new();
    for (mime, len) in types {
        let end = pos.checked_add(len).filter(|e| *e <= bytes.len())?;
        data.push((mime, bytes[pos..end].to_vec()));
        pos = end;
    }
    Some(crate::clipboard::entry_from(id, at, pinned, data))
}

/// Every copy kept on disk (a file that does not read whole is left out).
pub fn load(dir: &Path) -> Vec<ClipEntry> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "clip")).filter_map(|p| read(&p)).collect()
}

pub fn remove(dir: &Path, id: u64) {
    let _ = std::fs::remove_file(file(dir, id));
}

/// Erases the history from the disk (it is no longer kept there).
pub fn remove_all(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for p in rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "clip" || x == "tmp")) {
        let _ = std::fs::remove_file(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("glove-clipstore-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_copy_comes_back_and_only_the_user_reads_it() {
        let dir = temp("round");
        let data = vec![("text/plain;charset=utf-8".to_string(), Arc::new("olá\nmundo".as_bytes().to_vec())), ("image/png".to_string(), Arc::new(vec![0u8, 10, 255, 10]))];
        save(&dir, 7, 1234, true, &data).unwrap();
        save(&dir, 8, 99, false, &data[..1]).unwrap();
        assert_eq!(std::fs::metadata(file(&dir, 7)).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        let mut back = load(&dir);
        back.sort_by_key(|e| e.id);
        assert_eq!(back.len(), 2);
        assert_eq!((back[0].id, back[0].at, back[0].pinned), (7, 1234, true));
        assert_eq!(back[0].data.len(), 2);
        assert_eq!(*back[0].data[1].1, vec![0u8, 10, 255, 10]);
        assert_eq!(back[0].label, "olá mundo");
        assert!(!back[1].pinned);
        // A broken file is left out, not read as garbage.
        std::fs::write(file(&dir, 9), "glove-clip 1\n1\n0\n1\n500 text/plain\nshort").unwrap();
        assert_eq!(load(&dir).len(), 2);
        remove(&dir, 7);
        remove_all(&dir);
        assert!(load(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
