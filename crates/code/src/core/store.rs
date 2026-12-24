//! The store of extensions: search, install, update and remove extensions of the public
//! registry of the Zed's (the one the Zed downloads its compiled extensions from,
//! `api.zed.dev`). Only the ones with no code or with the interface the Glove Code runs
//! (`zed_extension_api` 0.6 and 0.7, `wasm_ext`) go in. Installed in
//! `~/.local/share/glove/code/extensions/installed/<id>/`; the Zed's own are not touched.
//! (From the mide, `src/code/store.rs`.)

use serde::Deserialize;
use std::path::PathBuf;

const API: &str = "https://api.zed.dev/extensions";
/// The interface of the extensions the Glove Code runs: from…to.
pub const MIN_WASM_API: &str = "0.6.0";
pub const MAX_WASM_API: &str = "0.7.0";

/// An extension of the registry.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Listing {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub authors: Vec<String>,
    pub repository: String,
    pub wasm_api_version: Option<String>,
    pub provides: Vec<String>,
    pub download_count: u64,
}

impl Listing {
    /// The Glove Code runs it (no code, or the interface it has).
    pub fn compatible(&self) -> bool {
        self.wasm_api_version.as_deref().is_none_or(|v| !newer(MIN_WASM_API, v) && !newer(v, &format!("{MAX_WASM_API}.999")))
    }
}

/// `a` is newer than `b` ("0.10.2" > "0.9.9").
pub fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| v.trim_start_matches('v').split(['.', '-']).map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let (x, y) = (parts(a), parts(b));
    for k in 0..x.len().max(y.len()) {
        let (p, q) = (x.get(k).copied().unwrap_or(0), y.get(k).copied().unwrap_or(0));
        if p != q {
            return p > q;
        }
    }
    false
}

#[derive(Deserialize)]
struct Page {
    data: Vec<Listing>,
}

fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let out = std::process::Command::new("curl").args(["-sSfL", "--max-time", "90", "-H", "User-Agent: glove-code"]).args(args).output().map_err(|e| format!("curl: {e}"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Searches the registry (empty: the most downloaded).
pub fn search(query: &str) -> Result<Vec<Listing>, String> {
    let q: String = query.trim().chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '+' }).collect();
    let url = format!("{API}?filter={q}&max_schema_version=1");
    let body = curl(&[&url])?;
    let mut list = serde_json::from_slice::<Page>(&body).map_err(|e| e.to_string())?.data;
    list.sort_by_key(|l| std::cmp::Reverse(l.download_count));
    Ok(list)
}

/// The folder of an extension installed by the Glove Code.
pub fn install_dir(id: &str) -> Option<PathBuf> {
    Some(super::extensions::installed_root()?.join(id))
}

/// Downloads and installs (or updates) the extension `id`. Gives its folder.
pub fn install(id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || id.contains(['/', '.', ' ']) {
        return Err("id inválido".into());
    }
    let dest = install_dir(id).ok_or("sem pasta de dados")?;
    let parent = dest.parent().ok_or("sem pasta de dados")?.to_path_buf();
    std::fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
    let tmp = parent.join(format!(".{id}.download"));
    let archive = parent.join(format!(".{id}.tar.gz"));
    let _ = std::fs::remove_dir_all(&tmp);
    let url = format!("{API}/{id}/download?min_schema_version=0&max_schema_version=1&min_wasm_api_version={MIN_WASM_API}&max_wasm_api_version={MAX_WASM_API}");
    curl(&["-o", &archive.to_string_lossy(), &url])?;
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let out = std::process::Command::new("tar").args(["-xzf", &archive.to_string_lossy(), "-C", &tmp.to_string_lossy()]).output().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&archive);
    if !out.status.success() || !tmp.join("extension.toml").exists() {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(format!("o pacote da extensão {id} veio inválido"));
    }
    // The old version goes, the new one comes (the work folder, with the downloaded
    // servers, stays).
    let _ = std::fs::remove_dir_all(&dest);
    std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// Removes an extension installed by the Glove Code (not the Zed's).
pub fn uninstall(id: &str) -> Result<(), String> {
    let dir = install_dir(id).ok_or("sem pasta de dados")?;
    if !dir.join("extension.toml").exists() {
        return Err(format!("{id} não foi instalada pelo Glove Code"));
    }
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    if let Some(work) = super::wasm_ext::work_dir(id) {
        let _ = std::fs::remove_dir_all(work);
    }
    Ok(())
}

/// The installed version of an extension and whether it is the Zed's (read only).
pub fn installed_version(id: &str) -> Option<(String, bool)> {
    super::extensions::installed().into_iter().find(|e| e.manifest.id == id).map(|e| (e.manifest.version, e.from_zed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_compatibility() {
        assert!(newer("0.10.2", "0.9.9"));
        assert!(!newer("0.7.0", "0.7.0"));
        assert!(newer("1.0", "0.99.1"));
        let mut l = Listing { wasm_api_version: Some("0.7.0".into()), ..Default::default() };
        assert!(l.compatible());
        l.wasm_api_version = Some("0.6.0".into());
        assert!(l.compatible());
        l.wasm_api_version = Some("0.1.0".into());
        assert!(!l.compatible());
        l.wasm_api_version = Some("0.8.0".into());
        assert!(!l.compatible());
        l.wasm_api_version = None;
        assert!(l.compatible());
    }
}
