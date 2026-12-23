//! The file tree at the left: the folders open as they are clicked (only what is shown is
//! read), folders first, the names in the order of the Files app.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Node {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub expanded: bool,
    /// Read when the folder is opened.
    pub children: Option<Vec<Node>>,
}

/// One row on screen.
#[derive(Clone, Debug)]
pub struct Row {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub is_dir: bool,
    pub expanded: bool,
}

/// Names left out of the tree (and of Go to File).
pub fn hidden(name: &str, exclude: &[String]) -> bool {
    exclude.iter().any(|e| e == name)
}

fn read_children(dir: &Path, exclude: &[String]) -> Vec<Node> {
    let mut out: Vec<Node> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if hidden(&name, exclude) {
                        return None;
                    }
                    let path = e.path();
                    let is_dir = path.is_dir();
                    Some(Node { path, name, is_dir, expanded: false, children: None })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| natural_cmp(&a.name.to_lowercase(), &b.name.to_lowercase())));
    out
}

/// Names with numbers in number order ("file2" before "file10").
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut ia, mut ib) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ia.peek().copied(), ib.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = ia.peek().copied().filter(char::is_ascii_digit) {
                    na.push(c);
                    ia.next();
                }
                let mut nb = String::new();
                while let Some(c) = ib.peek().copied().filter(char::is_ascii_digit) {
                    nb.push(c);
                    ib.next();
                }
                let o = na.len().cmp(&nb.len()).then_with(|| na.cmp(&nb));
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                ia.next();
                ib.next();
            }
        }
    }
}

pub struct Tree {
    pub root: Option<Node>,
    pub rows: Vec<Row>,
    pub selected: Option<PathBuf>,
    pub scroll: f32,
    pub exclude: Vec<String>,
}

impl Tree {
    pub fn new(exclude: Vec<String>) -> Self {
        Self { root: None, rows: Vec::new(), selected: None, scroll: 0.0, exclude }
    }

    pub fn set_root(&mut self, root: Option<&Path>, expanded: &[PathBuf]) {
        self.root = root.map(|r| Node { path: r.to_path_buf(), name: r.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| r.display().to_string()), is_dir: true, expanded: true, children: None });
        self.scroll = 0.0;
        if let Some(n) = &mut self.root {
            n.children = Some(read_children(&n.path, &self.exclude));
        }
        for p in expanded {
            self.expand_path(p, false);
        }
        self.rebuild();
    }

    /// The folders open, to keep in the session.
    pub fn expanded(&self) -> Vec<PathBuf> {
        fn walk(n: &Node, out: &mut Vec<PathBuf>) {
            if let Some(ch) = &n.children {
                for c in ch {
                    if c.is_dir && c.expanded {
                        out.push(c.path.clone());
                        walk(c, out);
                    }
                }
            }
        }
        let mut out = Vec::new();
        if let Some(r) = &self.root {
            walk(r, &mut out);
        }
        out
    }

    fn find_mut<'a>(n: &'a mut Node, path: &Path) -> Option<&'a mut Node> {
        if n.path == path {
            return Some(n);
        }
        if !path.starts_with(&n.path) {
            return None;
        }
        for c in n.children.as_mut()? {
            if let Some(f) = Self::find_mut(c, path) {
                return Some(f);
            }
        }
        None
    }

    pub fn toggle(&mut self, path: &Path) {
        let exclude = self.exclude.clone();
        if let Some(n) = self.root.as_mut().and_then(|r| Self::find_mut(r, path)) {
            n.expanded = !n.expanded;
            if n.expanded && n.children.is_none() {
                n.children = Some(read_children(&n.path, &exclude));
            }
        }
        self.rebuild();
    }

    /// Opens the folders down to `path` (to show an open file), and selects it.
    pub fn expand_path(&mut self, path: &Path, select: bool) {
        let exclude = self.exclude.clone();
        let Some(root) = self.root.as_mut() else { return };
        if !path.starts_with(&root.path) {
            return;
        }
        let mut cur = root.path.clone();
        let rel = path.strip_prefix(&root.path).map(Path::to_path_buf).unwrap_or_default();
        for comp in rel.components() {
            if let Some(n) = Self::find_mut(root, &cur) {
                if n.is_dir {
                    n.expanded = true;
                    if n.children.is_none() {
                        n.children = Some(read_children(&n.path, &exclude));
                    }
                }
            }
            cur.push(comp);
        }
        if let Some(n) = Self::find_mut(root, path) {
            if n.is_dir && !select {
                n.expanded = true;
                if n.children.is_none() {
                    n.children = Some(read_children(&n.path, &exclude));
                }
            }
        }
        if select {
            self.selected = Some(path.to_path_buf());
        }
        self.rebuild();
    }

    /// Reads a folder again (it changed on disk), keeping what was open in it.
    pub fn refresh(&mut self, dir: &Path) {
        let exclude = self.exclude.clone();
        let Some(n) = self.root.as_mut().and_then(|r| Self::find_mut(r, dir)) else { return };
        let Some(old) = n.children.take() else { return };
        let mut fresh = read_children(&n.path, &exclude);
        for f in &mut fresh {
            if let Some(o) = old.iter().find(|o| o.path == f.path && o.is_dir == f.is_dir) {
                f.expanded = o.expanded;
                f.children = o.children.clone();
            }
        }
        n.children = Some(fresh);
        self.rebuild();
    }

    /// The folders read so far (the ones to watch for changes).
    pub fn loaded_dirs(&self) -> Vec<PathBuf> {
        fn walk(n: &Node, out: &mut Vec<PathBuf>) {
            if n.children.is_some() {
                out.push(n.path.clone());
                for c in n.children.as_ref().unwrap() {
                    walk(c, out);
                }
            }
        }
        let mut out = Vec::new();
        if let Some(r) = &self.root {
            walk(r, &mut out);
        }
        out
    }

    pub fn rebuild(&mut self) {
        fn walk(n: &Node, depth: usize, out: &mut Vec<Row>) {
            for c in n.children.iter().flatten() {
                out.push(Row { path: c.path.clone(), name: c.name.clone(), depth, is_dir: c.is_dir, expanded: c.expanded });
                if c.is_dir && c.expanded {
                    walk(c, depth + 1, out);
                }
            }
        }
        self.rows.clear();
        if let Some(r) = &self.root {
            walk(r, 0, &mut self.rows);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_first_and_numbers_in_order() {
        let dir = std::env::temp_dir().join(format!("glove-code-tree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src/main/java")).unwrap();
        std::fs::create_dir_all(dir.join("node_modules/x")).unwrap();
        for f in ["b10.txt", "b2.txt", "A.java"] {
            std::fs::write(dir.join(f), "").unwrap();
        }
        let mut t = Tree::new(vec!["node_modules".into()]);
        t.set_root(Some(&dir), &[]);
        let names: Vec<&str> = t.rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["src", "A.java", "b2.txt", "b10.txt"]);
        t.expand_path(&dir.join("src/main/java"), true);
        assert_eq!(t.rows.iter().map(|r| r.depth).collect::<Vec<_>>(), [0, 1, 2, 0, 0, 0]);
        assert_eq!(t.expanded(), vec![dir.join("src"), dir.join("src/main")]);
        std::fs::write(dir.join("src/novo.txt"), "").unwrap();
        t.refresh(&dir.join("src"));
        assert!(t.rows.iter().any(|r| r.name == "novo.txt"));
        assert!(t.rows.iter().any(|r| r.name == "java"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
