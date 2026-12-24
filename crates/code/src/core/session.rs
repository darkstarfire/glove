//! Estado do Glove Code guardado entre uma vez e outra: o projeto aberto, os arquivos
//! das abas e a aba escolhida. Aberto sem argumentos, o Code volta como estava
//! (reabrir o projeto da última vez, E11).
//!
//! Fica em `~/.local/state/glove/code-session.toml` (respeitando `XDG_STATE_HOME`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub root: Option<PathBuf>,
    pub files: Vec<PathBuf>,
    pub current: usize,
    /// Pastas abertas na gaveta.
    pub expanded: Vec<PathBuf>,
    /// Os projetos da janela (com mais de um; o primeiro é o `root`).
    pub roots: Vec<PathBuf>,
}

/// `~/.local/state/glove/code-session.toml`.
pub fn path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("state")))?;
    Some(base.join("glove").join("code-session.toml"))
}

impl Session {
    pub fn load() -> Option<Self> {
        Self::load_from(&path()?)
    }

    /// Lê a sessão, sem os arquivos e pastas que não existem mais.
    pub fn load_from(file: &Path) -> Option<Self> {
        let mut s: Session = toml::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
        let cur = s.files.get(s.current).cloned();
        s.files.retain(|f| f.is_file());
        s.current = cur.and_then(|c| s.files.iter().position(|f| *f == c)).unwrap_or(0);
        s.root = s.root.filter(|r| r.is_dir());
        s.roots.retain(|r| r.is_dir());
        s.expanded.retain(|d| d.is_dir());
        Some(s)
    }

    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&path().ok_or_else(|| std::io::Error::other("sem pasta de estado"))?)
    }

    pub fn save_to(&self, file: &Path) -> std::io::Result<()> {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = toml::to_string(self).map_err(std::io::Error::other)?;
        super::write_atomic(file, text.as_bytes())
    }
}

/// `~/.local/state/glove/code-recent.toml`: os projetos abertos por último.
fn recent_path() -> Option<PathBuf> {
    Some(path()?.with_file_name("code-recent.toml"))
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Recent {
    projects: Vec<PathBuf>,
}

/// Os projetos abertos por último (o mais novo primeiro), só os que ainda existem.
pub fn recent_projects() -> Vec<PathBuf> {
    let Some(p) = recent_path() else { return Vec::new() };
    let r: Recent = std::fs::read_to_string(p).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
    r.projects.into_iter().filter(|p| p.is_dir()).collect()
}

/// Põe o projeto no começo da lista (no máximo 15).
pub fn remember_project(project: &Path) {
    let Some(file) = recent_path() else { return };
    let mut list = recent_projects();
    list.retain(|p| p != project);
    list.insert(0, project.to_path_buf());
    list.truncate(15);
    if let Ok(text) = toml::to_string(&Recent { projects: list }) {
        if let Some(d) = file.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = super::write_atomic(&file, text.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarda_e_volta_sem_o_que_sumiu() {
        let dir = std::env::temp_dir().join(format!("glove-code-sessao-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("proj/src")).unwrap();
        std::fs::write(dir.join("proj/a.rs"), "").unwrap();
        std::fs::write(dir.join("proj/b.rs"), "").unwrap();
        let s = Session {
            root: Some(dir.join("proj")),
            files: vec![dir.join("proj/a.rs"), dir.join("proj/sumiu.rs"), dir.join("proj/b.rs")],
            current: 2,
            expanded: vec![dir.join("proj/src"), dir.join("proj/nada")],
            roots: Vec::new(),
        };
        let file = dir.join("estado/code-session.toml");
        s.save_to(&file).unwrap();
        let back = Session::load_from(&file).unwrap();
        assert_eq!(back.files, vec![dir.join("proj/a.rs"), dir.join("proj/b.rs")]);
        // A aba escolhida continua sendo o b.rs.
        assert_eq!(back.current, 1);
        assert_eq!(back.expanded, vec![dir.join("proj/src")]);
        assert_eq!(back.root, Some(dir.join("proj")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
