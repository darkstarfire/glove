//! The editing of the change code-08: folds, lines, case, bookmarks, growing the selection and the
//! cursor history; the Emmet on Tab; the tags that close and rename together; the `.editorconfig`;
//! the breadcrumbs above the editor; and the toggles of the view (wrap, minimap, sticky scroll,
//! Zen).

use super::*;
use crate::core::{editorconfig, emmet};

/// The block comment of a language (empty: it has none).
pub(super) fn block_comment(lang: &str) -> (&'static str, &'static str) {
    match lang {
        "html" | "xml" | "markdown" | "vue" | "svelte" | "astro" => ("<!--", "-->"),
        "python" => ("\"\"\"", "\"\"\""),
        "lua" => ("--[[", "]]"),
        "haskell" => ("{-", "-}"),
        "ocaml" | "fsharp" => ("(*", "*)"),
        "shellscript" | "toml" | "yaml" | "ini" | "properties" | "makefile" | "dockerfile" | "ruby" | "perl" | "r" | "plaintext" => ("", ""),
        _ => ("/*", "*/"),
    }
}

/// HTML elements without a closing tag.
const VOID: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr", "param", "keygen", "command"];

/// Languages whose tags close and rename together.
fn tag_language(lang: &str, path: Option<&Path>) -> Option<bool> {
    let ext = path.and_then(|p| p.extension()).and_then(|e| e.to_str()).unwrap_or("");
    match lang {
        "html" | "vue" | "svelte" | "php" | "astro" => Some(true),
        "xml" => Some(false),
        _ if matches!(ext, "jsx" | "tsx" | "xhtml" | "svg" | "xaml" | "fxml") => Some(ext == "xhtml"),
        _ => None,
    }
}

fn tag_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '-' | '_' | ':' | '.')
}

/// A tag linked to its pair: the name being edited, the other one, the name they had.
#[derive(Clone, Debug, Default)]
pub(super) struct TagLink {
    tab: u64,
    this: (usize, usize),
    other: (usize, usize),
    name: String,
}

/// The headers of the blocks a line is in (by the indent), from the outermost.
pub(super) fn scope_headers(doc: &CodeDoc, line: usize) -> Vec<usize> {
    let indent_of = |l: usize| -> Option<usize> {
        let t = doc.line_text(l);
        if t.trim().is_empty() {
            return None;
        }
        Some(t.chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| if c == '\t' { doc.tab_size } else { 1 }).sum())
    };
    let Some(mut cur) = (line..(line + 50).min(doc.lines())).find_map(indent_of) else { return Vec::new() };
    let mut out = Vec::new();
    let mut l = line;
    while l > 0 && out.len() < 6 && line - l < 4000 {
        l -= 1;
        if let Some(i) = indent_of(l) {
            if i < cur {
                // Lines that only close or open a block are not headers.
                let t = doc.line_text(l);
                let t = t.trim();
                if !matches!(t, "{" | "}" | "(" | ")" | "[" | "]" | "};" | "});") && !t.starts_with('}') {
                    out.push(l);
                }
                cur = i;
                if i == 0 {
                    break;
                }
            }
        }
    }
    out.reverse();
    out
}

/// The text a header shows in the breadcrumbs: up to its brace or its colon, without the
/// modifiers.
fn header_label(text: &str) -> String {
    let t = text.trim();
    let t = t.split(['{', '=']).next().unwrap_or(t).trim_end_matches([' ', ':']).trim();
    let words: Vec<&str> = t.split_whitespace().filter(|w| !matches!(*w, "public" | "private" | "protected" | "static" | "final" | "abstract" | "pub" | "pub(crate)" | "async" | "export" | "default" | "override" | "synchronized")).collect();
    let s = words.join(" ");
    let s = match s.find('(') {
        Some(i) => format!("{}()", &s[..i]),
        None => s,
    };
    if s.chars().count() > 48 {
        format!("{}…", s.chars().take(47).collect::<String>())
    } else {
        s
    }
}

impl CodeApp {
    /// An editing command of the active tab. False when it is not one of these.
    pub(super) fn edit_command(&mut self, cmd: &str) -> bool {
        let Some(t) = self.tabs.get_mut(self.active) else { return false };
        let lang = t.lang.id;
        let comment = t.lang.comment;
        let d = &mut t.doc;
        let line = d.line_of(d.primary_sel().head);
        let mut note: Option<String> = None;
        match cmd {
            "fold.fold" => {
                d.fold_at(line);
            }
            "fold.unfold" => {
                d.unfold_at(line);
            }
            "fold.toggle" => d.toggle_fold(line),
            "fold.all" => d.fold_all(0),
            "fold.level1" => d.fold_all(1),
            "fold.level2" => d.fold_all(2),
            "fold.level3" => d.fold_all(3),
            "fold.unfold_all" => d.unfold_all(),
            "edit.join" => d.join_lines(),
            "edit.sort_asc" => d.sort_lines(false, false),
            "edit.sort_desc" => d.sort_lines(true, false),
            "edit.sort_unique" => d.sort_lines(false, true),
            "edit.upper" => d.transform_case(0),
            "edit.lower" => d.transform_case(1),
            "edit.title" => d.transform_case(2),
            "edit.trim" => d.trim_trailing_whitespace(),
            "edit.block_comment" => {
                let (o, c) = block_comment(lang);
                if o.is_empty() {
                    d.toggle_comment(comment);
                } else {
                    d.toggle_block_comment(o, c);
                }
            }
            "edit.expand" => d.grow_selection(),
            "edit.shrink" => d.shrink_selection(),
            "go.bracket" => d.goto_bracket(),
            "cursor.undo" => {
                d.cursor_undo();
            }
            "bookmark.toggle" => d.toggle_mark(),
            "bookmark.next" | "bookmark.prev" => {
                if !d.goto_mark(cmd == "bookmark.prev") {
                    note = Some(tr!("Nenhum marcador neste arquivo (Ctrl+Alt+K marca a linha).").to_string());
                }
            }
            "bookmark.clear" => d.clear_marks(),
            "edit.skip_match" => {
                self.skip_match();
                return true;
            }
            "snippet.insert" => {
                self.snippet_picker();
                return true;
            }
            "snippet.configure" => {
                let dir = crate::core::snippets::user_dir();
                let _ = std::fs::create_dir_all(&dir);
                let file = dir.join(format!("{lang}.json"));
                if !file.exists() {
                    let sample = format!(
                        "// {}\n{{\n  // \"{}\": {{\n  //   \"prefix\": \"log\",\n  //   \"body\": [\"console.log($1);\", \"$0\"],\n  //   \"description\": \"\"\n  // }}\n}}\n",
                        tr!("Trechos do Glove Code para esta linguagem, no formato do VS Code e do Zed."),
                        tr!("Exemplo")
                    );
                    let _ = std::fs::write(&file, sample);
                }
                self.open_file(&file, None);
                return true;
            }
            "emmet.expand" => {
                if !self.emmet_expand() {
                    self.say(tr!("Não há uma abreviação do Emmet antes do cursor.").to_string());
                }
                return true;
            }
            _ => return false,
        }
        t.doc.reveal = true;
        if let Some(n) = note {
            self.say(n);
        }
        true
    }

    /// A toggle of the view (it stays in the settings). False when it is not one.
    pub(super) fn view_command(&mut self, cmd: &str) -> bool {
        match cmd {
            "view.wrap" => {
                self.s.soft_wrap = if self.s.soft_wrap.is_some() { None } else { Some(0) };
            }
            "view.minimap" => self.s.minimap = !self.s.minimap,
            "view.sticky" => self.s.sticky_scroll = !self.s.sticky_scroll,
            "view.breadcrumbs" => self.s.breadcrumbs = !self.s.breadcrumbs,
            "view.guides" => self.s.indent_guides = !self.s.indent_guides,
            "view.zen" => {
                self.zen = !self.zen;
                return true;
            }
            _ => return false,
        }
        let _ = self.s.save();
        true
    }

    /// Ctrl+K Ctrl+D: the last occurrence chosen is left, and the next one is chosen instead.
    fn skip_match(&mut self) {
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        let p = t.doc.primary_sel();
        if p.is_empty() {
            self.select_next_match(false);
            return;
        }
        let q = Query { text: t.doc.slice(p.start(), p.end()), case: true, word: self.next_match_word, regex: false };
        let Ok(found) = q.matches(&t.doc.text()) else { return };
        let mut sels: Vec<Sel> = t.doc.sels().iter().copied().filter(|s| *s != p).collect();
        let taken = |a: usize, sels: &[Sel]| sels.iter().any(|s| s.start() == a);
        let next = found.iter().find(|(a, _)| *a >= p.end() && !taken(*a, &sels)).or_else(|| found.iter().find(|(a, _)| *a != p.start() && !taken(*a, &sels)));
        if let Some(&(a, b)) = next {
            sels.push(Sel::new(a, b));
            t.doc.set_sels(sels);
            t.doc.reveal = true;
        }
    }

    /// Inserir Trecho: the list of the snippets of the language, at the cursor.
    fn snippet_picker(&mut self) {
        self.local_completion(true);
    }

    /// Expands the Emmet abbreviation before the cursor. False when there is none.
    pub(super) fn emmet_expand(&mut self) -> bool {
        let Some(t) = self.tabs.get_mut(self.active) else { return false };
        let ext = t.path.as_ref().and_then(|p| p.extension()).and_then(|e| e.to_str()).unwrap_or("");
        let syn = if matches!(ext, "jsx" | "tsx") { Some(emmet::Syntax::Jsx) } else { emmet::syntax_of(t.lang.id) };
        let Some(syn) = syn else { return false };
        if t.doc.sels().len() != 1 || !t.doc.primary_sel().is_empty() {
            return false;
        }
        let head = t.doc.primary_sel().head;
        let ls = t.doc.line_start(t.doc.line_of(head));
        let before = t.doc.slice(ls, head);
        let Some((start, ab)) = emmet::abbreviation_before(&before, syn) else { return false };
        let Some(snip) = emmet::expand(&ab, syn) else { return false };
        t.doc.set_sels(vec![Sel::new(ls + start, head)]);
        t.doc.insert_snippet(&snip, &|_| None);
        t.view.take_focus = true;
        self.ide.completion = None;
        true
    }

    /// Tab with an abbreviation before the cursor (and no list open): the Emmet.
    pub(super) fn emmet_tab(&mut self, ui: &Ui, taken: &mut Vec<String>) {
        if !self.s.emmet || taken.iter().any(|k| k == "Tab") || !ui.keys().iter().any(|k| k.combo == "Tab") {
            return;
        }
        if self.tabs.get(self.active).is_none_or(|t| t.doc.snippet_active()) {
            return;
        }
        if self.emmet_expand() {
            taken.push("Tab".into());
        }
    }

    /// The tags of HTML, XML and JSX: `>` puts the closing tag, `</` completes it, and renaming
    /// one tag renames its pair.
    pub(super) fn tags_follow(&mut self, resp: &glove_ui::CodeResponse) {
        let Some(t) = self.tabs.get_mut(self.active) else { return };
        let Some(html) = tag_language(t.lang.id, t.path.as_deref()) else {
            self.tag_link = None;
            return;
        };
        let d = &mut t.doc;
        let single = d.sels().len() == 1 && d.primary_sel().is_empty();
        // Linked rename: the name being edited changed, its pair follows.
        if self.s.linked_edits && resp.changed {
            if let Some(link) = self.tag_link.take().filter(|l| l.tab == t.id) {
                let head = d.primary_sel().head;
                let a = link.this.0;
                let mut b = a;
                while d.char_at(b).is_some_and(tag_char) {
                    b += 1;
                }
                let new_name = d.slice(a, b);
                let old_len = link.this.1 - link.this.0;
                let delta = (b - a) as isize - old_len as isize;
                let (mut c, mut e) = link.other;
                if c > a {
                    c = (c as isize + delta) as usize;
                    e = (e as isize + delta) as usize;
                }
                if single && head >= a && head <= b && new_name != link.name && d.slice(c, e) == link.name {
                    let keep = d.sels().to_vec();
                    d.apply_edits_then(vec![(c, e, new_name.clone())], keep);
                    let d2 = (b - a) as isize - (e - c) as isize;
                    let (a2, b2) = if c < a { ((a as isize + d2) as usize, (b as isize + d2) as usize) } else { (a, b) };
                    let other = (c, c + new_name.chars().count());
                    self.tag_link = Some(TagLink { tab: link.tab, this: (a2, b2), other, name: new_name });
                    return;
                }
            }
        }
        // `>` closes the tag; `</` completes the name of the one open.
        if self.s.auto_close_tags && single && !resp.typed.is_empty() {
            let head = d.primary_sel().head;
            match resp.typed.chars().last() {
                Some('>') => {
                    let from = head.saturating_sub(2000);
                    let before = d.slice(from, head.saturating_sub(1));
                    if let Some(lt) = before.rfind('<') {
                        let inside = &before[lt + 1..];
                        let name: String = inside.chars().take_while(|c| tag_char(*c)).collect();
                        let ok = !name.is_empty() && !inside.contains('>') && !inside.ends_with('/') && name.chars().next().is_some_and(|c| c.is_alphabetic()) && !(html && VOID.contains(&name.to_lowercase().as_str()));
                        // Not when the closing tag is already right there.
                        let after = d.slice(head, head + name.chars().count() + 3);
                        if ok && after != format!("</{name}>") {
                            d.apply_edits_then(vec![(head, head, format!("</{name}>"))], vec![Sel::cursor(head)]);
                        }
                    }
                }
                Some('/') if head >= 2 && d.char_at(head - 2) == Some('<') => {
                    if let Some(name) = open_tag_before(d, head - 2) {
                        let close = if d.char_at(head) == Some('>') { name.clone() } else { format!("{name}>") };
                        let end = head + close.chars().count();
                        d.apply_edits_then(vec![(head, head, close)], vec![Sel::cursor(end)]);
                    }
                }
                _ => {}
            }
        }
        // A cursor in a tag's name: link it to its pair.
        if self.s.linked_edits && (resp.moved || resp.changed) {
            self.tag_link = None;
            if single {
                let id = t.id;
                if let Some(l) = link_at(&t.doc, t.doc.primary_sel().head) {
                    self.tag_link = Some(TagLink { tab: id, ..l });
                }
            }
        }
    }

    /// The `.editorconfig` of a file, on its tab.
    pub(super) fn apply_editorconfig(&mut self, i: usize) {
        let Some(t) = self.tabs.get_mut(i) else { return };
        let Some(p) = t.path.clone() else { return };
        let ec = editorconfig::for_file(&p);
        if let Some(soft) = ec.soft_tabs {
            t.doc.soft_tabs = soft;
        }
        if let Some(n) = ec.size() {
            t.doc.tab_size = n;
        } else if let Some(n) = ec.tab_width.filter(|n| *n > 0 && *n <= 16) {
            t.doc.tab_size = n;
        }
        if t.doc.is_empty() {
            if let Some(crlf) = ec.crlf {
                t.crlf = crlf;
            }
        }
        t.ec = ec;
    }

    /// The breadcrumbs: the path of the file in the project and the blocks of the cursor. A
    /// click on a folder shows it in the tree, on a block goes to it.
    pub(super) fn breadcrumbs(&mut self, ui: &mut Ui, r: Rect, ch: Chrome) {
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(ch.editor_bg));
        ui.c.fill_rect(r.x, r.y + r.h - 1.0, r.w, 1.0, &solid(ch.border));
        let Some(t) = self.tabs.get(self.active) else { return };
        let mut parts: Vec<(String, Option<PathBuf>, Option<usize>)> = Vec::new();
        if let Some(p) = &t.path {
            let root = self.roots.iter().find(|r| p.starts_with(r)).cloned();
            let rel = root.as_ref().and_then(|r| p.strip_prefix(r).ok()).map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from(p.file_name().unwrap_or_default()));
            let mut acc = root.clone().unwrap_or_else(|| p.parent().map(Path::to_path_buf).unwrap_or_default());
            if self.roots.len() > 1 {
                if let Some(r) = &root {
                    parts.push((r.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), Some(r.clone()), None));
                }
            }
            for c in rel.components() {
                acc = acc.join(c);
                parts.push((c.as_os_str().to_string_lossy().into_owned(), Some(acc.clone()), None));
            }
        } else {
            parts.push((t.name(), None, None));
        }
        let line = t.doc.line_of(t.doc.primary_sel().head);
        for h in scope_headers(&t.doc, line) {
            let label = header_label(&t.doc.line_text(h));
            if !label.is_empty() {
                parts.push((label, None, Some(h)));
            }
        }
        let fs = 11.5;
        let base = r.y + r.h / 2.0 + 4.0;
        let mut x = r.x + 12.0;
        let sep = "›";
        let mut clicked: Option<(Option<PathBuf>, Option<usize>)> = None;
        let n = parts.len();
        for (k, (label, path, line)) in parts.into_iter().enumerate() {
            let w = ui.fonts.measure(&label, fs, false);
            if x + w > r.x + r.w - 8.0 {
                ui.fonts.draw(ui.c, "…", x, base, fs, false, ch.status_text);
                break;
            }
            let hr = Rect::new(x - 3.0, r.y + 2.0, w + 6.0, r.h - 4.0);
            let hit = ui.hit(hr);
            if hit.hover {
                ui.c.fill(rrect(hr.x, hr.y, hr.w, hr.h, 3.0), &solid(ch.row_hover));
            }
            let last = k + 1 == n;
            ui.fonts.draw(ui.c, &label, x, base, fs, last, if last { ch.text } else { ch.status_text });
            if hit.clicked {
                clicked = Some((path, line));
            }
            x += w + 6.0;
            if !last {
                ui.fonts.draw(ui.c, sep, x, base, fs, false, ch.status_text);
                x += ui.fonts.measure(sep, fs, false) + 6.0;
            }
        }
        match clicked {
            Some((Some(p), _)) => {
                self.side_visible = true;
                self.side = Side::Files;
                self.tree.expand_path(&p, true);
            }
            Some((None, Some(l))) => {
                self.push_history();
                self.goto(l + 1, None);
            }
            _ => {}
        }
    }
}

/// The tag still open before `pos` (for `</`): the innermost one without its closing tag.
fn open_tag_before(d: &CodeDoc, pos: usize) -> Option<String> {
    let from = pos.saturating_sub(200_000);
    let text: Vec<char> = d.slice(from, pos).chars().collect();
    let mut stack: Vec<String> = Vec::new();
    let mut i = 0;
    while i < text.len() {
        if text[i] == '<' {
            let close = text.get(i + 1) == Some(&'/');
            let s = if close { i + 2 } else { i + 1 };
            let mut j = s;
            while j < text.len() && tag_char(text[j]) {
                j += 1;
            }
            let name: String = text[s..j].iter().collect();
            // The end of the tag (a quoted '>' is not one).
            let mut k = j;
            let mut quote: Option<char> = None;
            while k < text.len() {
                match (quote, text[k]) {
                    (None, '"' | '\'') => quote = Some(text[k]),
                    (Some(q), c) if c == q => quote = None,
                    (None, '>') => break,
                    _ => {}
                }
                k += 1;
            }
            let self_closing = k > 0 && k < text.len() && text[k - 1] == '/';
            if !name.is_empty() && name.chars().next().is_some_and(|c| c.is_alphabetic()) {
                if close {
                    if let Some(p) = stack.iter().rposition(|n| *n == name) {
                        stack.truncate(p);
                    }
                } else if !self_closing && !VOID.contains(&name.to_lowercase().as_str()) {
                    stack.push(name);
                }
            }
            i = k.max(i + 1);
        } else {
            i += 1;
        }
    }
    stack.pop()
}

/// The name of the tag at `pos` and the name of its pair (opening ↔ closing).
fn link_at(d: &CodeDoc, pos: usize) -> Option<TagLink> {
    // Back to the start of the name.
    let mut a = pos;
    while a > 0 && d.char_at(a - 1).is_some_and(tag_char) {
        a -= 1;
    }
    let closing = a >= 2 && d.char_at(a - 1) == Some('/') && d.char_at(a - 2) == Some('<');
    if !closing && (a == 0 || d.char_at(a - 1) != Some('<')) {
        return None;
    }
    let mut b = a;
    while d.char_at(b).is_some_and(tag_char) {
        b += 1;
    }
    let name = d.slice(a, b);
    if name.is_empty() {
        return None;
    }
    let reach = 200_000;
    if !closing {
        // Forward: the closing tag of the same depth.
        let end = (b + reach).min(d.len());
        let text: Vec<char> = d.slice(b, end).chars().collect();
        let mut depth = 0usize;
        let mut i = 0;
        while i + 1 < text.len() {
            if text[i] == '<' {
                let close = text[i + 1] == '/';
                let s = if close { i + 2 } else { i + 1 };
                let mut j = s;
                while j < text.len() && tag_char(text[j]) {
                    j += 1;
                }
                let n: String = text[s..j].iter().collect();
                if n == name {
                    if close {
                        if depth == 0 {
                            return Some(TagLink { this: (a, b), other: (b + s, b + j), name, ..Default::default() });
                        }
                        depth -= 1;
                    } else {
                        // A self-closing one does not count.
                        let rest: String = text[j..text.len().min(j + 400)].iter().collect();
                        let gt = rest.find('>').unwrap_or(0);
                        if !rest[..gt].ends_with('/') {
                            depth += 1;
                        }
                    }
                }
                i = j.max(i + 1);
            } else {
                i += 1;
            }
        }
        None
    } else {
        // Back: the opening tag of the same depth.
        let start = (a - 2).saturating_sub(reach);
        let text: Vec<char> = d.slice(start, a - 2).chars().collect();
        let mut depth = 0usize;
        let mut i = text.len();
        while i > 0 {
            i -= 1;
            if text[i] != '<' {
                continue;
            }
            let close = text.get(i + 1) == Some(&'/');
            let s = if close { i + 2 } else { i + 1 };
            let mut j = s;
            while j < text.len() && tag_char(text[j]) {
                j += 1;
            }
            let n: String = text[s..j].iter().collect();
            if n != name {
                continue;
            }
            if close {
                depth += 1;
            } else {
                let rest: String = text[j..text.len().min(j + 400)].iter().collect();
                let gt = rest.find('>').unwrap_or(0);
                if rest[..gt].ends_with('/') {
                    continue;
                }
                if depth == 0 {
                    return Some(TagLink { this: (a, b), other: (start + s, start + j), name, ..Default::default() });
                }
                depth -= 1;
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags() {
        let d = CodeDoc::new("<div><p>x</p><div/></div>");
        assert_eq!(open_tag_before(&d, 9), Some("p".into()));
        assert_eq!(open_tag_before(&d, 19), Some("div".into()));
        let l = link_at(&d, 2).unwrap();
        assert_eq!(l.this, (1, 4));
        assert_eq!(d.slice(l.other.0, l.other.1), "div");
        assert_eq!(l.other.0, 21);
        let l = link_at(&d, 22).unwrap();
        assert_eq!(l.other, (1, 4));
    }

    #[test]
    fn breadcrumb_labels() {
        assert_eq!(header_label("    public static void main(String[] args) {"), "void main()");
        assert_eq!(header_label("class Agenda {"), "class Agenda");
        assert_eq!(header_label("def run(self):"), "def run()");
        assert_eq!(header_label("pub fn new() -> Self {"), "fn new()");
    }

    #[test]
    fn scopes() {
        let d = CodeDoc::new("class A {\n    void f() {\n        int x;\n    }\n}\n");
        assert_eq!(scope_headers(&d, 2), vec![0, 1]);
    }
}
