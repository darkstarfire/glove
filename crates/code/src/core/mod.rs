//! The core of the Glove Code, without any window: languages, colors, the project, the
//! search, the settings, the command line and the session. Tested without a display; the
//! app (`crate::app`) only draws and reads keys.

pub mod acp;
pub mod acpterm;
pub mod agentlog;
pub mod claudep;
pub mod cli;
pub mod colorizer;
pub mod edit;
pub mod diff;
pub mod editorconfig;
pub mod emmet;
pub mod extensions;
pub mod find;
pub mod highlight;
pub mod jsonc;
pub mod icontheme;
pub mod java;
pub mod intellij;
pub mod jproject;
pub mod lang;
pub mod lsp;
pub mod mcp;
pub mod prettier;
pub mod project;
pub mod runconf;
pub mod runner;
pub mod search;
pub mod servers;
pub mod session;
pub mod snippets;
pub mod settings;
pub mod springls;
pub mod store;
pub mod syntax;
pub mod tasks;
pub mod themes;
pub mod wasm_ext;
pub mod watch;
pub mod web;

use std::io::Write;
use std::path::Path;

/// Writes the file whole or not at all: a temporary file beside it, then a rename. Keeps
/// the permissions of the file that was there, and writes through a symbolic link to the
/// file it points at (as the Editor does).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let dir = real.parent().unwrap_or(Path::new("."));
    let name = real.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = dir.join(format!(".{name}.gcode-{}", std::process::id()));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    if let Ok(meta) = std::fs::metadata(&real) {
        let _ = std::fs::set_permissions(&tmp, meta.permissions());
    }
    std::fs::rename(&tmp, &real).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// `~/.config/glove/code` (respecting `XDG_CONFIG_HOME`).
pub fn config_dir() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    base.join("glove").join("code")
}

#[cfg(test)]
mod tests {
    #[test]
    fn write_atomic_keeps_permissions_and_links() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("glove-code-write-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("run.sh");
        std::fs::write(&f, "old").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        let link = dir.join("link.sh");
        std::os::unix::fs::symlink(&f, &link).unwrap();
        super::write_atomic(&link, b"new").unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "new");
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o755);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
