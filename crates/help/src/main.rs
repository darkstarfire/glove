//! Ajuda do Glove (como o Visualizador de Ajuda da era): os tópicos à esquerda, por
//! assunto, com busca, e a página à direita. As páginas moram em `pages/` (um arquivo
//! por página, em português e em inglês) e entram no app quando ele é compilado.

use glove_config::tr;
use glove_ui::{
    paint::draw::*,
    run, App, Menu, MenuItem, Rect, Ui, WindowOptions, SEARCH_H,
};

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/pages.rs"));
}

/// One page in the language in use: where it is (`section/file.md`), the name of its
/// section, its title and its lines.
#[derive(Clone, Debug)]
pub struct Page {
    pub path: &'static str,
    pub section: String,
    pub title: String,
    pub body: Vec<Line>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Heading(String),
    Item(String),
    Text(String),
}

/// The text of a page file: its title and lines (`# `, `## `, `- `, paragraphs).
pub fn parse(text: &str) -> (String, Vec<Line>) {
    let mut title = String::new();
    let mut body = Vec::new();
    for l in text.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()) {
        if let Some(h) = l.strip_prefix("## ") {
            body.push(Line::Heading(h.trim().to_string()));
        } else if let Some(t) = l.strip_prefix("# ") {
            if title.is_empty() {
                title = t.trim().to_string();
            } else {
                body.push(Line::Heading(t.trim().to_string()));
            }
        } else if let Some(i) = l.strip_prefix("- ") {
            body.push(Line::Item(i.trim().to_string()));
        } else {
            body.push(Line::Text(l.trim().to_string()));
        }
    }
    (title, body)
}

fn embedded(lang: &str, path: &str) -> Option<&'static str> {
    embedded::PAGES.iter().find(|(l, p, _)| *l == lang && *p == path).map(|(_, _, t)| *t)
}

/// Every page, in order, in `lang` where it is translated (in Portuguese otherwise).
/// `{{shortcuts}}` becomes `shortcuts`.
pub fn pages(lang: &str, shortcuts: &[String]) -> Vec<Page> {
    let section_name = |dir: &str| {
        let file = format!("{dir}/_section.md");
        let text = embedded(lang, &file).or_else(|| embedded("pt", &file)).unwrap_or(dir);
        parse(text).0
    };
    embedded::PAGES
        .iter()
        .filter(|(l, p, _)| *l == "pt" && !p.ends_with("/_section.md"))
        .map(|(_, path, pt)| {
            let text = embedded(lang, path).unwrap_or(pt);
            let (title, lines) = parse(text);
            let mut body = Vec::new();
            for l in lines {
                if l == Line::Text("{{shortcuts}}".into()) {
                    body.extend(shortcuts.iter().map(|s| Line::Item(s.clone())));
                } else {
                    body.push(l);
                }
            }
            let dir = path.split('/').next().unwrap_or("");
            Page { path, section: section_name(dir), title, body }
        })
        .collect()
}

/// A key as people read it: Super+Left → Super+←, space → espaço.
pub fn pretty_keys(keys: &str) -> String {
    keys.split('+')
        .map(|k| match k {
            "Left" => "←".to_string(),
            "Right" => "→".to_string(),
            "Up" => "↑".to_string(),
            "Down" => "↓".to_string(),
            "space" | "Space" => tr!("espaço|tecla").to_string(),
            "Return" => "Enter".to_string(),
            "BackSpace" => "Backspace".to_string(),
            "Escape" => "Esc".to_string(),
            "comma" => tr!("vírgula").to_string(),
            k if k.chars().count() == 1 => k.to_uppercase(),
            k => k.to_string(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Every shortcut of the system with the key it has now ("Bloquear a Tela: Super+L").
fn shortcut_lines() -> Vec<String> {
    let config = glove_config::Config::load();
    glove_config::ACTIONS
        .iter()
        .map(|(id, _)| {
            let keys = config.shortcuts.iter().find(|s| s.action == *id).map(|s| s.keys.trim().to_string()).unwrap_or_default();
            let keys = if keys.is_empty() { tr!("sem tecla").to_string() } else { pretty_keys(&keys) };
            format!("{}: {keys}", glove_config::action_label(id))
        })
        .collect()
}

/// The pages that have every word of `query` (in the title, the section or the text).
pub fn matching(pages: &[Page], query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    let words: Vec<&str> = q.split_whitespace().collect();
    (0..pages.len())
        .filter(|i| {
            let p = &pages[*i];
            words.iter().all(|w| {
                p.title.to_lowercase().contains(w)
                    || p.section.to_lowercase().contains(w)
                    || p.body.iter().any(|l| match l {
                        Line::Heading(t) | Line::Item(t) | Line::Text(t) => t.to_lowercase().contains(w),
                    })
            })
        })
        .collect()
}

/// The page asked on the command line: its file name (`app-files`, `pane-dock`), or a word
/// of its title.
pub fn find_page(pages: &[Page], want: &str) -> Option<usize> {
    let w = want.trim().to_lowercase();
    if w.is_empty() {
        return None;
    }
    let stem = |p: &Page| p.path.rsplit('/').next().unwrap_or("").trim_end_matches(".md").to_string();
    pages
        .iter()
        .position(|p| stem(p) == w || stem(p).split_once('-').is_some_and(|(n, rest)| n.chars().all(|c| c.is_ascii_digit()) && rest == w))
        .or_else(|| pages.iter().position(|p| p.title.to_lowercase().contains(&w)))
}

/// Quebra o texto em linhas que caibam em `max` (palavra por palavra).
fn wrap(ui: &Ui, text: &str, px: f32, bold: bool, max: f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let try_line = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if ui.text_width(&try_line, px, bold) > max && !line.is_empty() {
            out.push(std::mem::take(&mut line));
            line = word.to_string();
        } else {
            line = try_line;
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// The lines of `page` broken to `max`: (text, size, bold, indent).
fn lay_page(ui: &Ui, page: &Page, max: f32) -> Vec<(String, f32, bool, f32)> {
    let mut lines: Vec<(String, f32, bool, f32)> = vec![(page.title.clone(), 18.0, true, 0.0)];
    for l in &page.body {
        match l {
            Line::Heading(t) => {
                lines.push((String::new(), 6.0, false, 0.0));
                lines.extend(wrap(ui, t, 14.0, true, max).into_iter().map(|l| (l, 14.0, true, 0.0)));
            }
            Line::Item(t) => {
                for (k, l) in wrap(ui, t, 12.0, false, max - 16.0).into_iter().enumerate() {
                    lines.push((if k == 0 { format!("•  {l}") } else { format!("    {l}") }, 12.0, false, 6.0));
                }
            }
            Line::Text(t) => {
                lines.extend(wrap(ui, t, 12.0, false, max).into_iter().map(|l| (l, 12.0, false, 0.0)));
                lines.push((String::new(), 4.0, false, 0.0));
            }
        }
    }
    lines
}

struct Ajuda {
    pages: Vec<Page>,
    page: Option<usize>,
    query: String,
    scroll: f32,
    /// The lines of the page shown, broken for its width (page, width, lines): measured word
    /// by word, every frame, they cost most of a frame.
    laid: Option<(usize, u32, Vec<(String, f32, bool, f32)>)>,
}

impl App for Ajuda {
    fn ui(&mut self, ui: &mut Ui) {
        let (w, h) = (ui.c.w, ui.c.h);
        if ui.keys().iter().any(|k| k.combo == "Ctrl+W") || ui.menu_actions().iter().any(|a| a == "close") {
            ui.close = true;
            return;
        }
        let bar = 44.0;
        ui.c.fill_rect(0.0, 0.0, w, bar, &solid(rgba(228, 228, 232, 255)));
        ui.c.hline(0.0, bar - 1.0, w, rgba(140, 140, 146, 255));
        ui.fonts.draw(ui.c, tr!("Ajuda do Glove"), 14.0, bar / 2.0 + 5.0, 13.0, true, rgba(30, 30, 34, 255));
        ui.search_field_in(Rect::new(w - 230.0, (bar - SEARCH_H) / 2.0, 216.0, SEARCH_H), &mut self.query, tr!("Buscar na ajuda"));
        // Topics by subject (only the ones with the words of the search).
        let found = matching(&self.pages, &self.query);
        let mut rows: Vec<String> = Vec::new();
        let mut headings: Vec<bool> = Vec::new();
        let mut row_page: Vec<Option<usize>> = Vec::new();
        for &i in &found {
            if rows.is_empty() || row_page.iter().rev().flatten().next().is_some_and(|&j| self.pages[j].section != self.pages[i].section) {
                rows.push(self.pages[i].section.clone());
                headings.push(true);
                row_page.push(None);
            }
            rows.push(self.pages[i].title.clone());
            headings.push(false);
            row_page.push(Some(i));
        }
        let list_w = 220.0;
        let mut sel = self.page.and_then(|p| row_page.iter().position(|r| *r == Some(p)));
        ui.area(Rect::new(8.0, bar + 8.0, list_w, h - bar - 16.0), |ui| {
            ui.list_grouped(&mut sel, &rows, &headings, list_w, h - bar - 16.0);
        });
        if let Some(i) = sel.and_then(|s| row_page.get(s).copied().flatten()) {
            if self.page != Some(i) {
                self.page = Some(i);
                self.scroll = 0.0;
            }
        }
        // The page.
        // The same sunken area as the list of topics.
        let frame = Rect::new(list_w + 16.0, bar + 8.0, w - list_w - 24.0, h - bar - 16.0);
        ui.sunken(frame);
        let r = Rect::new(frame.x + 1.0, frame.y + 1.0, frame.w - 2.0, frame.h - 2.0);
        let Some(p) = self.page.filter(|p| found.contains(p)).or_else(|| found.first().copied()) else {
            ui.fonts.draw(ui.c, tr!("Nada encontrado para essa busca."), r.x + 20.0, r.y + 30.0, 12.0, false, rgba(130, 130, 136, 255));
            ui.sunken_edge(frame);
            return;
        };
        let page = &self.pages[p];
        // The page scrolls with the wheel and with its bar, at the right.
        let sb = Rect::new(r.x + r.w - glove_ui::SCROLLBAR_W, r.y, glove_ui::SCROLLBAR_W, r.h);
        let r = Rect::new(r.x, r.y, r.w - glove_ui::SCROLLBAR_W, r.h);
        let max = r.w - 50.0;
        // (text, size, bold, indent, space before)
        if self.laid.as_ref().is_none_or(|(lp, lw, _)| *lp != p || *lw != max.to_bits()) {
            self.laid = Some((p, max.to_bits(), lay_page(ui, page, max)));
        }
        let lines = &self.laid.as_ref().unwrap().2;
        let total: f32 = lines.iter().map(|l| l.1 * 1.6).sum::<f32>() + 30.0;
        self.scroll = (self.scroll - ui.scroll_in(r)).clamp(0.0, (total - r.h).max(0.0));
        ui.vscrollbar_in(sb, &mut self.scroll, total, r.h, 12.0 * 1.6 * 3.0);
        let mut y = r.y + 30.0 - self.scroll;
        for &(ref t, px, bold, indent) in lines {
            if y > r.y + 10.0 && y < r.y + r.h {
                // Headings in navy on the light page; in the dark theme a light blue (the
                // navy is too saturated for the automatic lightening and stayed dark).
                let heading = if ui.theme.dark { rgba(128, 178, 255, 255) } else { rgba(20, 40, 90, 255) };
                let ink = if bold { heading } else { rgba(30, 30, 34, 255) };
                ui.fonts.draw(ui.c, &t, r.x + 22.0 + indent, y, px, bold, ink);
            }
            y += px * 1.6;
        }
        ui.sunken_edge(frame);
    }

    fn menus(&self) -> Vec<Menu> {
        vec![Menu::new(tr!("Arquivo"), vec![MenuItem::new("close", tr!("Fechar"), "Ctrl+W")])]
    }
}

pub fn main() {
    let pages = pages(glove_config::idioma(), &shortcut_lines());
    // "glove-help app-files" (the name of the page file) or a word of the title opens it.
    let want = std::env::args().nth(1).unwrap_or_default();
    let page = find_page(&pages, &want).or(Some(0));
    let opts = WindowOptions { title: tr!("Ajuda").into(), app_id: "glove.Help".into(), size: (860, 560), fixed: false, min_size: None };
    if let Err(e) = run(opts, Ajuda { pages, page, query: String::new(), scroll: 0.0, laid: None }) {
        eprintln!("glove-help: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn repo() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
    }

    fn stems() -> Vec<String> {
        embedded::PAGES.iter().filter(|(l, _, _)| *l == "pt").map(|(_, p, _)| p.rsplit('/').next().unwrap().trim_end_matches(".md").to_string()).collect()
    }

    #[test]
    fn every_page_follows_the_format() {
        assert!(!embedded::PAGES.is_empty());
        for (lang, path, text) in embedded::PAGES {
            let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
            assert!(first.starts_with("# "), "{lang}/{path}: the first line is the title (\"# …\")");
            if path.ends_with("/_section.md") {
                assert_eq!(text.lines().filter(|l| !l.trim().is_empty()).count(), 1, "{lang}/{path}: only the name of the section");
                continue;
            }
            assert!(text.lines().filter(|l| !l.trim().is_empty()).count() >= 3, "{lang}/{path}: a page with almost nothing");
            for l in text.lines() {
                for bad in ["**", "](", "```", "| ", "### ", "  - ", "\t"] {
                    assert!(!l.contains(bad), "{lang}/{path}: \"{bad}\" is not in the format of the Help: {l}");
                }
                assert!(!l.trim_start().starts_with(|c: char| c.is_ascii_digit()) || !l.contains(". ") || !l.trim_start().chars().nth(1).is_some_and(|c| c == '.'), "{lang}/{path}: numbered list: {l}");
            }
        }
    }

    #[test]
    fn every_page_in_english_has_its_portuguese_one() {
        for (lang, path, _) in embedded::PAGES.iter().filter(|(l, _, _)| *l != "pt") {
            assert!(embedded("pt", path).is_some(), "{lang}/{path} has no page in pt/");
        }
    }

    #[test]
    fn every_page_is_translated_to_english() {
        for (_, path, _) in embedded::PAGES.iter().filter(|(l, _, _)| *l == "pt") {
            assert!(embedded("en", path).is_some(), "pt/{path} has no translation in en/");
        }
    }

    #[test]
    fn every_pane_of_the_preferences_has_its_page() {
        let prefs = std::fs::read_to_string(repo().join("crates/prefs/src/main.rs")).unwrap();
        let stems = stems();
        let ids: Vec<&str> = prefs.split("PaneInfo { pane: ").skip(1).filter_map(|s| s.split("id: \"").nth(1)?.split('"').next()).collect();
        assert!(ids.len() > 20);
        for id in ids {
            assert!(stems.iter().any(|s| s.ends_with(&format!("pane-{id}"))), "the pane \"{id}\" of the Preferences has no page (pane-{id}.md)");
        }
    }

    /// Helpers that are not apps someone opens (screens of the system, the theme writer).
    const NOT_APPS: &[&str] = &["glove-login", "glove-logout", "glove-auth", "glove-apptheme", "glove-prefs"];

    #[test]
    fn every_app_has_its_page() {
        let apps = std::fs::read_to_string(repo().join("crates/apps/src/main.rs")).unwrap();
        let list = apps.split("pub const APPS: &[&str] = &[").nth(1).unwrap().split(']').next().unwrap();
        let stems = stems();
        // The name of the program and the folder of its crate.
        let folder = |app: &str| match app {
            "glove-edit" => "editor".to_string(),
            "glove-view" => "viewer".to_string(),
            // The short name of the Glove Code (as the code of the VS Code).
            "gcode" => "code".to_string(),
            a => a.trim_start_matches("glove-").to_string(),
        };
        for app in list.split(',').map(|a| a.trim().trim_matches('"')).filter(|a| !a.is_empty() && !NOT_APPS.contains(a)) {
            let f = folder(app);
            assert!(stems.iter().any(|s| s.ends_with(&format!("app-{f}"))), "the app {app} has no page (app-{f}.md)");
        }
    }

    #[test]
    fn the_pages_come_in_the_language_asked() {
        let pt = pages("pt", &["Bloquear a Tela: Super+L".into()]);
        let en = pages("en", &[]);
        assert_eq!(pt.len(), en.len());
        assert!(pt.iter().all(|p| !p.title.is_empty() && !p.section.is_empty()));
        // The list of shortcuts goes in place of its mark.
        let all = pt.iter().find(|p| p.body.iter().any(|l| *l == Line::Item("Bloquear a Tela: Super+L".into()))).expect("the page of shortcuts");
        assert!(!all.body.iter().any(|l| matches!(l, Line::Text(t) if t.contains("{{"))));
    }

    #[test]
    fn search_and_opening_a_page_by_name() {
        let pt = pages("pt", &[]);
        assert!(!matching(&pt, "").is_empty());
        assert!(matching(&pt, "zzzz qqqq").is_empty());
        let clip = find_page(&pt, "05-area-de-transferencia").or_else(|| find_page(&pt, "area-de-transferencia"));
        assert!(clip.is_some());
        assert!(find_page(&pt, "app-files").is_some());
        assert_eq!(pretty_keys("Super+Left"), "Super+←");
        assert_eq!(pretty_keys("Ctrl+Super+space"), format!("Ctrl+Super+{}", tr!("espaço|tecla")));
    }

    #[test]
    fn parse_reads_the_four_kinds_of_line() {
        let (t, b) = parse("# Título\nUm parágrafo.\n\n## Sub\n- item\n");
        assert_eq!(t, "Título");
        assert_eq!(b, vec![Line::Text("Um parágrafo.".into()), Line::Heading("Sub".into()), Line::Item("item".into())]);
    }
}
