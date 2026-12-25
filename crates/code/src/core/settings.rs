//! The settings of the Glove Code: `~/.config/glove/code/settings.json`, JSON with comments,
//! with the keys of the Zed when it has the option (so a piece of one can be copied to the
//! other). The Preferences window writes the same file; what is written by hand counts as
//! soon as it is saved. The settings of the Zed and of the VS Code can be imported.

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// When the files are saved by themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Autosave {
    Off,
    /// When the window or the tab loses the focus.
    OnFocusChange,
    /// A while after the last change (milliseconds).
    AfterDelay(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    /// Follows the Glove (light or dark appearance).
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub font_family: String,
    pub font_size: f32,
    /// Line height as a factor of the font size.
    pub line_height: f32,
    pub tab_size: usize,
    pub hard_tabs: bool,
    pub line_numbers: bool,
    pub highlight_line: bool,
    /// The code lenses of the server (references, implementations, run) at the end of the line.
    pub code_lens: bool,
    /// The problem of a line written at its end, at the right (`diagnostics.inline.enabled`).
    pub inline_diagnostics: bool,
    /// Another program for a language server (`"lsp": {"<server>": {"binary": {"path", "arguments"}}}`,
    /// as in the Zed): the server's id, the program and its arguments.
    pub lsp_binary: Vec<(String, String, Vec<String>)>,
    /// The agents of `agent_servers` (as in the Zed): name, command, arguments, environment.
    pub agent_servers: Vec<(String, String, Vec<String>, Vec<(String, String)>)>,
    /// The options of the agent's sessions chosen last (mode, model, effort).
    pub agent_options: Vec<(String, String)>,
    /// The colors of the language server (types, fields, parameters) over the syntax's.
    pub semantic_tokens: bool,
    pub show_whitespace: bool,
    pub rulers: Vec<usize>,
    pub cursor_blink: bool,
    pub autosave: Autosave,
    pub format_on_save: bool,
    /// The text pasted is formatted by the server (`format_on_paste`, `editor.formatOnPaste`).
    pub format_on_paste: bool,
    /// The actions run before formatting on save (`code_actions_on_format` of the Zed, the
    /// `editor.codeActionsOnSave` of the VS Code): `source.fixAll.eslint`, for one.
    pub code_actions_on_format: Vec<String>,
    pub theme: ThemeMode,
    /// The color theme of each mode (a Zed theme of an extension; "Glove" or empty: the
    /// Glove's own colors).
    pub theme_light: String,
    pub theme_dark: String,
    /// The icon theme (of an extension; empty: the Glove's icons).
    pub icon_theme: String,
    pub terminal_font_size: f32,
    /// Height of the terminal panel (points).
    pub terminal_height: f32,
    /// Width of the file tree (points).
    pub tree_width: f32,
    pub restore_session: bool,
    /// Folders and files left out of the tree and of Go to File.
    pub exclude: Vec<String>,
    /// A trailing line break is added on save.
    pub ensure_final_newline: bool,
    pub trim_trailing_whitespace: bool,
    /// The language servers (completion, errors, go to definition…).
    pub lsp: bool,
    /// The documentation under the mouse.
    pub hover: bool,
    /// The completion list opens by itself as you type.
    pub suggest_on_type: bool,
    /// A missing language server is installed by itself when a file of its language opens.
    pub auto_install: bool,
    /// Tab in the completion list: the next item (Shift+Tab the one above), or accept it.
    pub completion_tab_accepts: bool,
    /// Typing an opening bracket or quote closes it.
    pub autoclose: bool,
    /// Tab right before a closing bracket or quote jumps over it.
    pub tab_out: bool,
    pub indent_guides: bool,
    /// The soft wrap: None off, Some(0) at the editor's width, Some(n) at the column n.
    pub soft_wrap: Option<usize>,
    /// The column of `preferred_line_length` (for the soft wrap at it).
    pub preferred_line_length: usize,
    pub minimap: bool,
    pub sticky_scroll: bool,
    /// The fold arrows in the gutter.
    pub folding: bool,
    pub match_brackets: bool,
    /// The brackets in colors by depth.
    pub colorize_brackets: bool,
    /// The path and the symbol above the editor.
    pub breadcrumbs: bool,
    /// The abbreviations of the Emmet (HTML, JSX, CSS) expand with Tab.
    pub emmet: bool,
    /// The closing tag goes in as the opening one is typed (`<div>` → `</div>`).
    pub auto_close_tags: bool,
    /// Renaming the opening tag renames the closing one.
    pub linked_edits: bool,
    /// Pasted lines take the indent of the cursor (`auto_indent_on_paste`).
    pub auto_indent_on_paste: bool,
    /// The words of the file in the completion list.
    pub word_completions: bool,
    /// The snippets in the completion list.
    pub snippet_completions: bool,
    /// The options of each language over the general ones (`"languages": { "Python": {
    /// "tab_size": 4 } }`, as in the Zed), kept as they are in the file.
    pub languages: std::collections::BTreeMap<String, Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            font_family: "DejaVu Sans Mono".into(),
            font_size: 13.0,
            line_height: 1.45,
            tab_size: 4,
            hard_tabs: false,
            line_numbers: true,
            highlight_line: true,
            code_lens: true,
            inline_diagnostics: true,
            lsp_binary: Vec::new(),
            agent_servers: Vec::new(),
            agent_options: Vec::new(),
            semantic_tokens: true,
            show_whitespace: false,
            rulers: Vec::new(),
            cursor_blink: true,
            lsp: true,
            hover: true,
            suggest_on_type: true,
            auto_install: true,
            completion_tab_accepts: false,
            autoclose: true,
            tab_out: true,
            indent_guides: true,
            soft_wrap: None,
            preferred_line_length: 80,
            minimap: true,
            sticky_scroll: true,
            folding: true,
            match_brackets: true,
            colorize_brackets: true,
            breadcrumbs: true,
            emmet: true,
            auto_close_tags: true,
            linked_edits: true,
            auto_indent_on_paste: true,
            word_completions: true,
            snippet_completions: true,
            languages: Default::default(),
            autosave: Autosave::Off,
            format_on_save: false,
            format_on_paste: false,
            code_actions_on_format: Vec::new(),
            theme: ThemeMode::System,
            theme_light: String::new(),
            theme_dark: String::new(),
            icon_theme: String::new(),
            terminal_font_size: 12.0,
            terminal_height: 240.0,
            tree_width: 240.0,
            restore_session: true,
            exclude: vec![".git".into(), "node_modules".into(), "target".into(), ".gradle".into()],
            ensure_final_newline: true,
            trim_trailing_whitespace: false,
        }
    }
}

pub fn path() -> PathBuf {
    super::config_dir().join("settings.json")
}
/// The folder of the settings, with ~ for the home (to show).
pub fn config_dir_display() -> String {
    let d = super::config_dir().display().to_string();
    match std::env::var("HOME") {
        Ok(h) if !h.is_empty() && d.starts_with(&h) => format!("~{}", &d[h.len()..]),
        _ => d,
    }
}

pub fn keymap_path() -> PathBuf {
    super::config_dir().join("keymap.json")
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64()
}

impl Settings {
    /// The settings from the file (the defaults for what is missing or wrong).
    pub fn load() -> (Self, Option<String>) {
        match std::fs::read_to_string(path()) {
            Ok(t) => match super::jsonc::parse(&t) {
                Some(v) => (Self::from_json(&v), None),
                None => (Self::default(), Some(glove_config::tr!("O settings.json tem um erro de JSON; valem os padrões.").to_string())),
            },
            Err(_) => (Self::default(), None),
        }
    }

    /// Reads the keys it knows; the rest keeps the default.
    pub fn from_json(v: &Value) -> Self {
        let mut s = Self::default();
        Self::apply(&mut s, v);
        if let Some(o) = v.get("languages").and_then(Value::as_object) {
            s.languages = o.iter().filter(|(_, x)| x.is_object()).map(|(k, x)| (k.clone(), x.clone())).collect();
        }
        s
    }

    /// The settings of a language: the general ones with that language's over them (by its
    /// name, as the Zed writes it, or by its id).
    pub fn for_lang(&self, name: &str, id: &str) -> std::borrow::Cow<'_, Settings> {
        let o = self.languages.iter().find(|(k, _)| k.eq_ignore_ascii_case(name) || k.eq_ignore_ascii_case(id)).map(|(_, v)| v);
        match o {
            None => std::borrow::Cow::Borrowed(self),
            Some(v) => {
                let mut s = self.clone();
                Self::apply(&mut s, v);
                std::borrow::Cow::Owned(s)
            }
        }
    }

    /// Writes over `s` the keys of `v` it knows.
    fn apply(s: &mut Self, v: &Value) {
        if let Some(f) = v.get("buffer_font_family").and_then(Value::as_str) {
            s.font_family = f.into();
        }
        if let Some(n) = v.get("buffer_font_size").and_then(num) {
            s.font_size = (n as f32).clamp(6.0, 72.0);
        }
        match v.get("buffer_line_height") {
            Some(Value::String(k)) if k == "standard" => s.line_height = 1.3,
            Some(Value::String(k)) if k == "comfortable" => s.line_height = 1.6,
            Some(Value::Object(o)) => {
                if let Some(n) = o.get("custom").and_then(num) {
                    s.line_height = (n as f32).clamp(1.0, 3.0);
                }
            }
            _ => {}
        }
        if let Some(n) = v.get("tab_size").and_then(Value::as_u64) {
            s.tab_size = (n as usize).clamp(1, 16);
        }
        if let Some(b) = v.get("hard_tabs").and_then(Value::as_bool) {
            s.hard_tabs = b;
        }
        if let Some(b) = v.pointer("/gutter/line_numbers").and_then(Value::as_bool) {
            s.line_numbers = b;
        }
        if let Some(k) = v.get("current_line_highlight").and_then(Value::as_str) {
            s.highlight_line = k != "none";
        }
        if let Some(m) = v.get("lsp").and_then(Value::as_object) {
            for (id, conf) in m {
                if let Some(path) = conf.pointer("/binary/path").and_then(Value::as_str) {
                    let args = conf.pointer("/binary/arguments").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                    s.lsp_binary.push((id.clone(), path.to_string(), args));
                }
            }
        }
        if let Some(m) = v.get("agent_servers").and_then(Value::as_object) {
            for (name, conf) in m {
                let Some(cmd) = conf.get("command").and_then(Value::as_str) else { continue };
                let args = conf.get("args").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                let env = conf.get("env").and_then(Value::as_object).map(|e| e.iter().filter_map(|(k, x)| x.as_str().map(|x| (k.clone(), x.to_string()))).collect()).unwrap_or_default();
                s.agent_servers.push((name.clone(), cmd.to_string(), args, env));
            }
        }
        if let Some(m) = v.get("agent_session_options").and_then(Value::as_object) {
            s.agent_options = m.iter().filter_map(|(k, x)| x.as_str().map(|x| (k.clone(), x.to_string()))).collect();
        }
        if let Some(b) = v.pointer("/diagnostics/inline/enabled").and_then(Value::as_bool) {
            s.inline_diagnostics = b;
        }
        if let Some(b) = v.get("code_lens").and_then(Value::as_bool) {
            s.code_lens = b;
        }
        if let Some(b) = v.get("semantic_tokens").and_then(Value::as_bool) {
            s.semantic_tokens = b;
        }
        if let Some(k) = v.get("show_whitespaces").and_then(Value::as_str) {
            s.show_whitespace = k == "all";
        }
        if let Some(a) = v.get("wrap_guides").and_then(Value::as_array) {
            s.rulers = a.iter().filter_map(Value::as_u64).map(|n| n as usize).collect();
        }
        if let Some(b) = v.get("cursor_blink").and_then(Value::as_bool) {
            s.cursor_blink = b;
        }
        if let Some(b) = v.get("enable_language_server").and_then(Value::as_bool) {
            s.lsp = b;
        }
        if let Some(b) = v.get("hover_popover_enabled").and_then(Value::as_bool) {
            s.hover = b;
        }
        if let Some(b) = v.get("show_completions_on_input").and_then(Value::as_bool) {
            s.suggest_on_type = b;
        }
        if let Some(b) = v.get("auto_install_language_servers").and_then(Value::as_bool) {
            s.auto_install = b;
        }
        if let Some(k) = v.get("completion_tab").and_then(Value::as_str) {
            s.completion_tab_accepts = k == "accept";
        }
        if let Some(b) = v.get("use_autoclose").and_then(Value::as_bool) {
            s.autoclose = b;
        }
        if let Some(b) = v.get("tab_out").and_then(Value::as_bool) {
            s.tab_out = b;
        }
        let enabled = |key: &str| -> Option<bool> {
            match v.get(key) {
                Some(Value::Bool(b)) => Some(*b),
                Some(Value::Object(o)) => o.get("enabled").and_then(Value::as_bool).or_else(|| o.get("show").and_then(Value::as_str).map(|k| k != "never")),
                Some(Value::String(k)) => Some(k != "never" && k != "off" && k != "none"),
                _ => None,
            }
        };
        if let Some(b) = enabled("indent_guides") {
            s.indent_guides = b;
        }
        if let Some(n) = v.get("preferred_line_length").and_then(Value::as_u64) {
            s.preferred_line_length = (n as usize).clamp(20, 400);
        }
        if let Some(k) = v.get("soft_wrap").and_then(Value::as_str) {
            s.soft_wrap = match k {
                "editor_width" => Some(0),
                "preferred_line_length" | "bounded" => Some(s.preferred_line_length),
                _ => None,
            };
        }
        if let Some(b) = enabled("minimap") {
            s.minimap = b;
        }
        if let Some(b) = enabled("sticky_scroll") {
            s.sticky_scroll = b;
        }
        if let Some(b) = v.pointer("/gutter/folds").and_then(Value::as_bool) {
            s.folding = b;
        }
        if let Some(b) = v.get("match_brackets").and_then(Value::as_bool) {
            s.match_brackets = b;
        }
        if let Some(b) = v.get("colorize_brackets").and_then(Value::as_bool) {
            s.colorize_brackets = b;
        }
        if let Some(b) = v.pointer("/toolbar/breadcrumbs").and_then(Value::as_bool) {
            s.breadcrumbs = b;
        }
        if let Some(b) = v.get("emmet").and_then(Value::as_bool) {
            s.emmet = b;
        }
        if let Some(b) = v.get("auto_close_tags").and_then(Value::as_bool) {
            s.auto_close_tags = b;
        }
        if let Some(b) = v.get("linked_edits").and_then(Value::as_bool) {
            s.linked_edits = b;
        }
        if let Some(b) = v.get("auto_indent_on_paste").and_then(Value::as_bool) {
            s.auto_indent_on_paste = b;
        }
        if let Some(b) = v.get("word_completions").and_then(Value::as_bool) {
            s.word_completions = b;
        }
        if let Some(b) = v.get("snippet_completions").and_then(Value::as_bool) {
            s.snippet_completions = b;
        }
        match v.get("autosave") {
            Some(Value::String(k)) if k == "on_focus_change" || k == "on_window_change" => s.autosave = Autosave::OnFocusChange,
            Some(Value::String(k)) if k == "off" => s.autosave = Autosave::Off,
            Some(Value::Object(o)) => {
                if let Some(ms) = o.get("after_delay").and_then(|d| d.get("milliseconds")).and_then(Value::as_u64) {
                    s.autosave = Autosave::AfterDelay(ms.max(100));
                }
            }
            _ => {}
        }
        if let Some(b) = v.get("format_on_paste").and_then(Value::as_bool) {
            s.format_on_paste = b;
        }
        if let Some(m) = v.get("code_actions_on_format").and_then(Value::as_object) {
            s.code_actions_on_format = m.iter().filter(|(_, v)| v.as_bool() == Some(true)).map(|(k, _)| k.clone()).collect();
        }
        match v.get("format_on_save") {
            Some(Value::Bool(b)) => s.format_on_save = *b,
            Some(Value::String(k)) => s.format_on_save = k == "on",
            _ => {}
        }
        if let Some(t) = v.get("theme") {
            let mode = t.as_str().map(str::to_string).or_else(|| t.get("mode").and_then(Value::as_str).map(str::to_string)).unwrap_or_default();
            s.theme = match mode.as_str() {
                "light" => ThemeMode::Light,
                "dark" => ThemeMode::Dark,
                _ => ThemeMode::System,
            };
            let name = |k: &str| t.get(k).and_then(Value::as_str).filter(|n| *n != crate::core::themes::GLOVE).map(str::to_string);
            if let Some(n) = name("light") {
                s.theme_light = n;
            }
            if let Some(n) = name("dark") {
                s.theme_dark = n;
            }
        }
        // "icon_theme": "Nome", or { "mode", "light", "dark" } as the Zed writes it.
        if let Some(t) = v.get("icon_theme") {
            let name = t.as_str().or_else(|| t.get("dark").and_then(Value::as_str)).or_else(|| t.get("light").and_then(Value::as_str)).unwrap_or("");
            s.icon_theme = if name == "Zed (Default)" { String::new() } else { name.to_string() };
        }
        if let Some(n) = v.pointer("/terminal/font_size").and_then(num) {
            s.terminal_font_size = (n as f32).clamp(6.0, 48.0);
        }
        if let Some(n) = v.pointer("/terminal/default_height").and_then(num) {
            s.terminal_height = (n as f32).clamp(80.0, 2000.0);
        }
        if let Some(n) = v.pointer("/project_panel/default_width").and_then(num) {
            s.tree_width = (n as f32).clamp(120.0, 800.0);
        }
        if let Some(b) = v.get("restore_on_startup").and_then(Value::as_str) {
            s.restore_session = b != "none";
        }
        if let Some(a) = v.get("file_scan_exclusions").and_then(Value::as_array) {
            s.exclude = a.iter().filter_map(Value::as_str).map(|p| p.trim_start_matches("**/").trim_end_matches("/**").to_string()).collect();
        }
        if let Some(b) = v.get("ensure_final_newline_on_save").and_then(Value::as_bool) {
            s.ensure_final_newline = b;
        }
        if let Some(b) = v.get("remove_trailing_whitespace_on_save").and_then(Value::as_bool) {
            s.trim_trailing_whitespace = b;
        }
    }

    /// The settings as JSON, with the keys of the Zed.
    pub fn to_json(&self) -> Value {
        let autosave = match self.autosave {
            Autosave::Off => json!("off"),
            Autosave::OnFocusChange => json!("on_focus_change"),
            Autosave::AfterDelay(ms) => json!({ "after_delay": { "milliseconds": ms } }),
        };
        let theme = match self.theme {
            ThemeMode::System => "system",
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        };
        let mut v = json!({
            "buffer_font_family": self.font_family,
            "buffer_font_size": self.font_size,
            "buffer_line_height": { "custom": ((self.line_height as f64) * 100.0).round() / 100.0 },
            "tab_size": self.tab_size,
            "hard_tabs": self.hard_tabs,
            "gutter": { "line_numbers": self.line_numbers, "folds": self.folding },
            "current_line_highlight": if self.highlight_line { "all" } else { "none" },
            "show_whitespaces": if self.show_whitespace { "all" } else { "selection" },
            "wrap_guides": self.rulers,
            "cursor_blink": self.cursor_blink,
            "enable_language_server": self.lsp,
            "hover_popover_enabled": self.hover,
            "show_completions_on_input": self.suggest_on_type,
            "auto_install_language_servers": self.auto_install,
            "completion_tab": if self.completion_tab_accepts { "accept" } else { "next" },
            "use_autoclose": self.autoclose,
            "tab_out": self.tab_out,
            "indent_guides": { "enabled": self.indent_guides },
            "soft_wrap": match self.soft_wrap { None => "none", Some(0) => "editor_width", Some(_) => "preferred_line_length" },
            "preferred_line_length": self.soft_wrap.filter(|n| *n > 0).unwrap_or(self.preferred_line_length),
            "minimap": { "show": if self.minimap { "always" } else { "never" } },
            "sticky_scroll": { "enabled": self.sticky_scroll },
            "match_brackets": self.match_brackets,
            "colorize_brackets": self.colorize_brackets,
            "toolbar": { "breadcrumbs": self.breadcrumbs },
            "emmet": self.emmet,
            "auto_close_tags": self.auto_close_tags,
            "linked_edits": self.linked_edits,
            "auto_indent_on_paste": self.auto_indent_on_paste,
            "word_completions": self.word_completions,
            "snippet_completions": self.snippet_completions,
            "autosave": autosave,
            "format_on_save": if self.format_on_save { "on" } else { "off" },
            "theme": { "mode": theme, "light": if self.theme_light.is_empty() { crate::core::themes::GLOVE } else { &self.theme_light }, "dark": if self.theme_dark.is_empty() { crate::core::themes::GLOVE } else { &self.theme_dark } },
            "terminal": { "font_size": self.terminal_font_size, "default_height": self.terminal_height },
            "project_panel": { "default_width": self.tree_width },
            "restore_on_startup": if self.restore_session { "last_session" } else { "none" },
            "file_scan_exclusions": self.exclude,
            "ensure_final_newline_on_save": self.ensure_final_newline,
            "remove_trailing_whitespace_on_save": self.trim_trailing_whitespace,
        });
        // Out of the macro (its recursion has a limit).
        v["code_lens"] = json!(self.code_lens);
        v["format_on_paste"] = json!(self.format_on_paste);
        if !self.code_actions_on_format.is_empty() {
            v["code_actions_on_format"] = Value::Object(self.code_actions_on_format.iter().map(|k| (k.clone(), json!(true))).collect());
        }
        v["diagnostics"] = json!({ "inline": { "enabled": self.inline_diagnostics } });
        v["semantic_tokens"] = json!(self.semantic_tokens);
        if !self.agent_options.is_empty() {
            v["agent_session_options"] = Value::Object(self.agent_options.iter().map(|(k, x)| (k.clone(), json!(x))).collect());
        }
        if !self.icon_theme.is_empty() {
            v["icon_theme"] = json!(self.icon_theme);
        }
        if !self.languages.is_empty() {
            v["languages"] = Value::Object(self.languages.iter().map(|(k, x)| (k.clone(), x.clone())).collect());
        }
        v
    }

    /// The file text: a comment on top, then every option with its value.
    pub fn file_text(&self) -> String {
        let body = serde_json::to_string_pretty(&self.to_json()).unwrap_or_else(|_| "{}".into());
        format!(
            "// {}\n// {}\n{body}\n",
            glove_config::tr!("Configurações do Glove Code (as chaves do Zed). Salvar aplica na hora."),
            glove_config::tr!("Os atalhos ficam no keymap.json, ao lado deste arquivo.")
        )
    }

    /// Writes the file, keeping the keys it does not know (the language servers, later).
    pub fn save(&self) -> std::io::Result<()> {
        let p = path();
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        let mut v = std::fs::read_to_string(&p).ok().and_then(|t| super::jsonc::parse(&t)).unwrap_or_else(|| json!({}));
        if let (Some(obj), Value::Object(new)) = (v.as_object_mut(), self.to_json()) {
            for (k, val) in new {
                // The other keys of "diagnostics" (the Zed has more) stay.
                if let (true, Some(Value::Object(old)), Value::Object(n)) = (k == "diagnostics", obj.get_mut(&k), &val) {
                    for (kk, vv) in n {
                        if let (Some(Value::Object(o2)), Value::Object(n2)) = (old.get_mut(kk), vv) {
                            o2.extend(n2.clone());
                        } else {
                            old.insert(kk.clone(), vv.clone());
                        }
                    }
                    continue;
                }
                obj.insert(k, val);
            }
        }
        let body = serde_json::to_string_pretty(&v).unwrap_or_else(|_| "{}".into());
        let text = format!("// {}\n{body}\n", glove_config::tr!("Configurações do Glove Code (as chaves do Zed). Salvar aplica na hora."));
        super::write_atomic(&p, text.as_bytes())
    }

    /// Creates the file with every option, if it is not there yet.
    pub fn ensure_file(&self) -> std::io::Result<PathBuf> {
        let p = path();
        if !p.exists() {
            if let Some(d) = p.parent() {
                std::fs::create_dir_all(d)?;
            }
            super::write_atomic(&p, self.file_text().as_bytes())?;
        }
        Ok(p)
    }
}

/// The settings of the Zed (`~/.config/zed/settings.json`), already in the same keys.
pub fn zed_settings() -> Option<Value> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    super::jsonc::parse(&std::fs::read_to_string(base.join("zed").join("settings.json")).ok()?)
}

/// The settings of the VS Code (`~/.config/Code/User/settings.json`, or VSCodium), turned
/// into the keys of the Zed (only the ones with an equivalent).
pub fn vscode_settings() -> Option<Value> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    let file = ["Code", "VSCodium", "Code - OSS"].iter().map(|d| base.join(d).join("User").join("settings.json")).find(|p| p.is_file())?;
    Some(from_vscode(&super::jsonc::parse(&std::fs::read_to_string(file).ok()?)?))
}

/// The keys of the VS Code that have an equivalent, in the keys of the Zed.
pub fn from_vscode(v: &Value) -> Value {
    let mut out = Map::new();
    let get = |k: &str| v.get(k);
    if let Some(f) = get("editor.fontFamily").and_then(Value::as_str) {
        // The first font of the list.
        let first = f.split(',').next().unwrap_or(f).trim().trim_matches(|c| c == '\'' || c == '"');
        out.insert("buffer_font_family".into(), json!(first));
    }
    if let Some(n) = get("editor.fontSize").and_then(Value::as_f64) {
        out.insert("buffer_font_size".into(), json!(n));
    }
    if let (Some(lh), Some(fs)) = (get("editor.lineHeight").and_then(Value::as_f64), get("editor.fontSize").and_then(Value::as_f64).or(Some(14.0))) {
        if lh > 0.0 {
            let factor = if lh < 8.0 { lh } else { lh / fs };
            out.insert("buffer_line_height".into(), json!({ "custom": factor }));
        }
    }
    if let Some(n) = get("editor.tabSize").and_then(Value::as_u64) {
        out.insert("tab_size".into(), json!(n));
    }
    if let Some(b) = get("editor.insertSpaces").and_then(Value::as_bool) {
        out.insert("hard_tabs".into(), json!(!b));
    }
    if let Some(k) = get("editor.lineNumbers").and_then(Value::as_str) {
        out.insert("gutter".into(), json!({ "line_numbers": k != "off" }));
    }
    if let Some(k) = get("editor.renderWhitespace").and_then(Value::as_str) {
        out.insert("show_whitespaces".into(), json!(if k == "all" { "all" } else { "selection" }));
    }
    if let Some(k) = get("editor.renderLineHighlight").and_then(Value::as_str) {
        out.insert("current_line_highlight".into(), json!(if k == "none" { "none" } else { "all" }));
    }
    if let Some(a) = get("editor.rulers").and_then(Value::as_array) {
        let cols: Vec<u64> = a.iter().filter_map(|r| r.as_u64().or_else(|| r.get("column").and_then(Value::as_u64))).collect();
        out.insert("wrap_guides".into(), json!(cols));
    }
    if let Some(k) = get("editor.cursorBlinking").and_then(Value::as_str) {
        out.insert("cursor_blink".into(), json!(k != "solid"));
    }
    if let Some(b) = get("editor.hover.enabled").and_then(Value::as_bool) {
        out.insert("hover_popover_enabled".into(), json!(b));
    }
    if let Some(b) = get("editor.quickSuggestions").and_then(Value::as_bool) {
        out.insert("show_completions_on_input".into(), json!(b));
    }
    if let Some(k) = get("editor.autoClosingBrackets").and_then(Value::as_str) {
        out.insert("use_autoclose".into(), json!(k != "never"));
    }
    match get("editor.wordWrap").and_then(Value::as_str) {
        Some("on") => {
            out.insert("soft_wrap".into(), json!("editor_width"));
        }
        Some("wordWrapColumn") | Some("bounded") => {
            out.insert("soft_wrap".into(), json!("preferred_line_length"));
            if let Some(n) = get("editor.wordWrapColumn").and_then(Value::as_u64) {
                out.insert("preferred_line_length".into(), json!(n));
            }
        }
        Some("off") => {
            out.insert("soft_wrap".into(), json!("none"));
        }
        _ => {}
    }
    for (vs, zed) in [("editor.codeLens", "code_lens"), ("editor.semanticHighlighting.enabled", "semantic_tokens"), ("editor.minimap.enabled", "minimap"), ("editor.stickyScroll.enabled", "sticky_scroll"), ("editor.guides.indentation", "indent_guides")] {
        if let Some(b) = get(vs).and_then(Value::as_bool) {
            out.insert(zed.into(), if zed == "minimap" { json!({ "show": if b { "always" } else { "never" } }) } else { json!({ "enabled": b }) });
        }
    }
    for (vs, key) in [("editor.bracketPairColorization.enabled", "colorize_brackets"), ("editor.linkedEditing", "linked_edits"), ("editor.autoIndentOnPaste", "auto_indent_on_paste"), ("html.autoClosingTags", "auto_close_tags"), ("emmet.showExpandedAbbreviation", "emmet")] {
        match get(vs) {
            Some(Value::Bool(b)) => {
                out.insert(key.into(), json!(b));
            }
            Some(Value::String(k)) => {
                out.insert(key.into(), json!(k != "never" && k != "off"));
            }
            _ => {}
        }
    }
    if let Some(k) = get("editor.matchBrackets").and_then(Value::as_str) {
        out.insert("match_brackets".into(), json!(k != "never"));
    }
    if let Some(b) = get("breadcrumbs.enabled").and_then(Value::as_bool) {
        out.insert("toolbar".into(), json!({ "breadcrumbs": b }));
    }
    if let Some(b) = get("editor.folding").and_then(Value::as_bool) {
        let mut g = out.get("gutter").cloned().unwrap_or_else(|| json!({}));
        g["folds"] = json!(b);
        out.insert("gutter".into(), g);
    }
    if let Some(b) = get("editor.formatOnPaste").and_then(Value::as_bool) {
        out.insert("format_on_paste".into(), json!(b));
    }
    // { "source.fixAll.eslint": "explicit" } (or true, "always").
    if let Some(m) = get("editor.codeActionsOnSave").and_then(Value::as_object) {
        let on: serde_json::Map<String, Value> = m.iter().filter(|(_, v)| v.as_bool() == Some(true) || matches!(v.as_str(), Some("explicit") | Some("always"))).map(|(k, _)| (k.clone(), json!(true))).collect();
        if !on.is_empty() {
            out.insert("code_actions_on_format".into(), Value::Object(on));
        }
    }
    if let Some(b) = get("editor.formatOnSave").and_then(Value::as_bool) {
        out.insert("format_on_save".into(), json!(if b { "on" } else { "off" }));
    }
    match get("files.autoSave").and_then(Value::as_str) {
        Some("afterDelay") => {
            let ms = get("files.autoSaveDelay").and_then(Value::as_u64).unwrap_or(1000);
            out.insert("autosave".into(), json!({ "after_delay": { "milliseconds": ms } }));
        }
        Some("onFocusChange") | Some("onWindowChange") => {
            out.insert("autosave".into(), json!("on_focus_change"));
        }
        Some("off") => {
            out.insert("autosave".into(), json!("off"));
        }
        _ => {}
    }
    if let Some(b) = get("files.insertFinalNewline").and_then(Value::as_bool) {
        out.insert("ensure_final_newline_on_save".into(), json!(b));
    }
    if let Some(b) = get("files.trimTrailingWhitespace").and_then(Value::as_bool) {
        out.insert("remove_trailing_whitespace_on_save".into(), json!(b));
    }
    if let Some(n) = get("terminal.integrated.fontSize").and_then(Value::as_f64) {
        out.insert("terminal".into(), json!({ "font_size": n }));
    }
    if let Some(k) = get("workbench.colorTheme").and_then(Value::as_str) {
        let dark = k.to_lowercase().contains("dark") || k.to_lowercase().contains("night");
        out.insert("theme".into(), json!(if dark { "dark" } else { "light" }));
    }
    // The options of a language ("[python]": { "editor.tabSize": 4 }): in "languages", by the
    // name of the Glove Code.
    let mut langs = Map::new();
    for (k, inner) in v.as_object().into_iter().flatten() {
        let Some(ids) = k.strip_prefix('[').and_then(|k| k.strip_suffix(']')) else { continue };
        let conv = from_vscode(inner);
        if conv.as_object().is_none_or(|o| o.is_empty()) {
            continue;
        }
        // "[javascript][typescript]": each one.
        for id in ids.split("][") {
            let id = match id {
                "javascriptreact" => "javascript",
                "typescriptreact" => "typescript",
                x => x,
            };
            if let Some(l) = super::lang::LANGUAGES.iter().find(|l| l.id == id) {
                langs.insert(l.name.to_string(), conv.clone());
            }
        }
    }
    if !langs.is_empty() {
        out.insert("languages".into(), Value::Object(langs));
    }
    Value::Object(out)
}

/// The shortcuts of the Zed (`~/.config/zed/keymap.json`), as (combo, action) pairs.
pub fn zed_keymap() -> Vec<(String, String)> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return Vec::new() };
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    load_keymap(&base.join("zed").join("keymap.json"))
}

/// The shortcuts of the VS Code (`keybindings.json`) whose command the Glove Code has, as
/// (combo, command id) pairs; a "-command" (taking a default away) is left out.
pub fn vscode_keymap() -> Vec<(String, String)> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return Vec::new() };
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    let Some(file) = ["Code", "VSCodium", "Code - OSS"].iter().map(|d| base.join(d).join("User").join("keybindings.json")).find(|p| p.is_file()) else { return Vec::new() };
    let Some(v) = std::fs::read_to_string(file).ok().and_then(|t| super::jsonc::parse(&t)) else { return Vec::new() };
    vscode_bindings(&v)
}

/// The pairs of a `keybindings.json` of the VS Code.
pub fn vscode_bindings(v: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for b in v.as_array().into_iter().flatten() {
        let (Some(key), Some(cmd)) = (b.get("key").and_then(Value::as_str), b.get("command").and_then(Value::as_str)) else { continue };
        let Some(id) = VSCODE_COMMANDS.iter().find(|(c, _)| *c == cmd).map(|(_, id)| *id) else { continue };
        // "ctrl+shift+p" and chords "ctrl+k ctrl+d": the same keys as the Zed's, with + for -.
        let zed = key.split_whitespace().map(|k| k.replace('+', "-")).collect::<Vec<_>>().join(" ");
        if let Some(combo) = zed_combo(&zed) {
            out.push((combo, id.to_string()));
        }
    }
    out
}

/// The commands of the VS Code with an equivalent here.
const VSCODE_COMMANDS: &[(&str, &str)] = &[
    ("workbench.action.files.newUntitledFile", "file.new"),
    ("workbench.action.files.openFile", "file.open"),
    ("workbench.action.files.openFolder", "file.open_folder"),
    ("workbench.action.openRecent", "file.recent"),
    ("workbench.action.newWindow", "file.new_window"),
    ("workbench.action.files.save", "file.save"),
    ("workbench.action.files.saveAs", "file.save_as"),
    ("workbench.action.files.saveAll", "file.save_all"),
    ("workbench.action.closeActiveEditor", "file.close"),
    ("workbench.action.closeAllEditors", "file.close_all"),
    ("workbench.action.reopenClosedEditor", "file.reopen"),
    ("workbench.action.quit", "app.quit"),
    ("workbench.action.showCommands", "palette"),
    ("workbench.action.quickOpen", "quick_open"),
    ("workbench.action.gotoLine", "go.line"),
    ("workbench.action.gotoSymbol", "go.symbol"),
    ("workbench.action.showAllSymbols", "go.symbol_project"),
    ("workbench.action.navigateBack", "go.back"),
    ("workbench.action.navigateForward", "go.forward"),
    ("actions.find", "find"),
    ("editor.action.startFindReplaceAction", "replace"),
    ("editor.action.nextMatchFindAction", "find.next"),
    ("editor.action.previousMatchFindAction", "find.prev"),
    ("workbench.action.findInFiles", "search.project"),
    ("workbench.view.explorer", "view.explorer"),
    ("workbench.action.toggleSidebarVisibility", "view.sidebar"),
    ("workbench.action.terminal.toggleTerminal", "view.terminal"),
    ("workbench.action.terminal.new", "terminal.new"),
    ("workbench.action.zoomIn", "view.zoom_in"),
    ("workbench.action.zoomOut", "view.zoom_out"),
    ("workbench.action.zoomReset", "view.zoom_reset"),
    ("workbench.action.nextEditor", "tab.next"),
    ("workbench.action.previousEditor", "tab.prev"),
    ("workbench.action.openSettings", "settings"),
    ("workbench.view.extensions", "extensions"),
    ("workbench.action.selectTheme", "theme.choose"),
    ("editor.action.commentLine", "edit.comment"),
    ("editor.action.blockComment", "edit.block_comment"),
    ("editor.action.copyLinesDownAction", "edit.copy_down"),
    ("editor.action.copyLinesUpAction", "edit.copy_up"),
    ("editor.action.moveLinesDownAction", "edit.move_down"),
    ("editor.action.moveLinesUpAction", "edit.move_up"),
    ("editor.action.deleteLines", "edit.delete_line"),
    ("editor.action.insertLineAfter", "edit.line_below"),
    ("editor.action.insertLineBefore", "edit.line_above"),
    ("editor.action.indentLines", "edit.indent"),
    ("editor.action.outdentLines", "edit.outdent"),
    ("editor.action.addSelectionToNextFindMatch", "edit.next_match"),
    ("editor.action.selectHighlights", "edit.all_matches"),
    ("editor.action.moveSelectionToNextFindMatch", "edit.skip_match"),
    ("editor.action.smartSelect.expand", "edit.expand"),
    ("editor.action.smartSelect.shrink", "edit.shrink"),
    ("cursorUndo", "cursor.undo"),
    ("editor.action.jumpToBracket", "go.bracket"),
    ("editor.action.joinLines", "edit.join"),
    ("editor.action.sortLinesAscending", "edit.sort_asc"),
    ("editor.action.sortLinesDescending", "edit.sort_desc"),
    ("editor.action.transformToUppercase", "edit.upper"),
    ("editor.action.transformToLowercase", "edit.lower"),
    ("editor.action.trimTrailingWhitespace", "edit.trim"),
    ("editor.fold", "fold.fold"),
    ("editor.unfold", "fold.unfold"),
    ("editor.toggleFold", "fold.toggle"),
    ("editor.foldAll", "fold.all"),
    ("editor.unfoldAll", "fold.unfold_all"),
    ("editor.action.toggleWordWrap", "view.wrap"),
    ("editor.action.toggleMinimap", "view.minimap"),
    ("workbench.action.toggleZenMode", "view.zen"),
    ("editor.action.formatSelection", "lsp.format_selection"),
    ("editor.action.formatDocument", "lsp.format"),
    ("editor.action.triggerSuggest", "lsp.complete"),
    ("editor.action.triggerParameterHints", "lsp.signature"),
    ("editor.action.showHover", "lsp.hover"),
    ("editor.action.revealDefinition", "lsp.definition"),
    ("editor.action.goToTypeDefinition", "lsp.type_definition"),
    ("editor.action.goToImplementation", "lsp.implementation"),
    ("editor.action.goToReferences", "lsp.references"),
    ("editor.showCallHierarchy", "lsp.call_hierarchy"),
    ("editor.showTypeHierarchy", "lsp.type_hierarchy"),
    ("editor.action.quickFix", "lsp.actions"),
    ("editor.action.organizeImports", "lsp.organize_imports"),
    ("editor.action.rename", "lsp.rename"),
    ("editor.action.marker.nextInFiles", "lsp.next_problem"),
    ("editor.action.marker.prevInFiles", "lsp.prev_problem"),
    ("workbench.actions.view.problems", "lsp.problems"),
];

/// Writes imported shortcuts into `keymap.json` (each one over what was there).
pub fn import_keymap(pairs: &[(String, String)]) -> std::io::Result<usize> {
    let file = keymap_path();
    for (combo, action) in pairs {
        set_binding(&file, combo, if action.is_empty() { None } else { Some(action) })?;
    }
    Ok(pairs.len())
}

/// Merges imported settings into the file (the imported keys win).
pub fn import(v: &Value) -> std::io::Result<Settings> {
    let mut cur = std::fs::read_to_string(path()).ok().and_then(|t| super::jsonc::parse(&t)).unwrap_or_else(|| Settings::default().to_json());
    if let (Some(obj), Some(new)) = (cur.as_object_mut(), v.as_object()) {
        for (k, val) in new {
            obj.insert(k.clone(), val.clone());
        }
    }
    let s = Settings::from_json(&cur);
    let p = path();
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    let body = serde_json::to_string_pretty(&cur).unwrap_or_else(|_| "{}".into());
    super::write_atomic(&p, format!("// {}\n{body}\n", glove_config::tr!("Configurações do Glove Code (as chaves do Zed). Salvar aplica na hora.")).as_bytes())?;
    Ok(s)
}

/// Whether a path is one the settings leave out.
pub fn excluded(s: &Settings, name: &str) -> bool {
    s.exclude.iter().any(|e| e == name)
}

/// The keymap: (combo of the Glove, command) pairs from `keymap.json` in the format of the
/// Zed (`[{ "context": "Editor", "bindings": { "ctrl-shift-p": "command_palette::Toggle" } }]`).
pub fn load_keymap(file: &Path) -> Vec<(String, String)> {
    let Some(v) = std::fs::read_to_string(file).ok().and_then(|t| super::jsonc::parse(&t)) else { return Vec::new() };
    let mut out = Vec::new();
    for block in v.as_array().into_iter().flatten() {
        let Some(b) = block.get("bindings").and_then(Value::as_object) else { continue };
        for (keys, action) in b {
            let action = match action {
                Value::String(a) => a.clone(),
                Value::Array(a) => a.first().and_then(Value::as_str).unwrap_or("").to_string(),
                Value::Null => String::new(),
                _ => continue,
            };
            if let Some(combo) = zed_combo(keys) {
                out.push((combo, action));
            }
        }
    }
    out
}

/// "Ctrl+Shift+P" → "ctrl-shift-p" (the other way of [`zed_combo`]); a chord gives each key.
pub fn zed_keys(combo: &str) -> String {
    if combo.contains(' ') {
        return combo.split_whitespace().map(zed_keys).collect::<Vec<_>>().join(" ");
    }
    let parts: Vec<&str> = combo.split('+').collect();
    let (mods, key) = parts.split_at(parts.len() - 1);
    let key = match key[0] {
        "Return" => "enter".to_string(),
        "Escape" => "escape".into(),
        "BackSpace" => "backspace".into(),
        "Prior" => "pageup".into(),
        "Next" => "pagedown".into(),
        "slash" => "/".into(),
        "backslash" => "\\".into(),
        "grave" => "`".into(),
        "comma" => ",".into(),
        "period" => ".".into(),
        "bracketleft" => "[".into(),
        "bracketright" => "]".into(),
        "minus" => "-".into(),
        "equal" => "=".into(),
        "semicolon" => ";".into(),
        "apostrophe" => "'".into(),
        k => k.to_lowercase(),
    };
    let mut out: Vec<String> = mods.iter().map(|m| m.to_lowercase()).collect();
    out.push(key);
    out.join("-")
}

/// Changes one shortcut in `keymap.json`, keeping the rest of the file: `Some(action)` binds
/// it, `None` takes it away from the defaults too (null, as in the Zed). The shortcut goes in
/// the first block without a context (made when there is none).
pub fn set_binding(file: &Path, combo: &str, action: Option<&str>) -> std::io::Result<()> {
    edit_keymap(file, |blocks| {
        let keys = zed_keys(combo);
        remove_combo(blocks, combo);
        let i = match blocks.iter().position(|b| b.get("context").is_none() && b.get("bindings").is_some_and(Value::is_object)) {
            Some(i) => i,
            None => {
                blocks.insert(0, json!({ "bindings": {} }));
                0
            }
        };
        if let Some(b) = blocks[i].get_mut("bindings").and_then(Value::as_object_mut) {
            b.insert(keys, action.map(|a| json!(a)).unwrap_or(Value::Null));
        }
    })
}

/// Takes a shortcut out of `keymap.json` (it goes back to the default, if it had one).
pub fn reset_binding(file: &Path, combo: &str) -> std::io::Result<()> {
    edit_keymap(file, |blocks| remove_combo(blocks, combo))
}

fn remove_combo(blocks: &mut [Value], combo: &str) {
    for b in blocks.iter_mut() {
        if let Some(m) = b.get_mut("bindings").and_then(Value::as_object_mut) {
            m.retain(|k, _| zed_combo(k).as_deref() != Some(combo));
        }
    }
}

fn edit_keymap(file: &Path, f: impl FnOnce(&mut Vec<Value>)) -> std::io::Result<()> {
    let mut blocks: Vec<Value> = std::fs::read_to_string(file).ok().and_then(|t| super::jsonc::parse(&t)).and_then(|v| v.as_array().cloned()).unwrap_or_default();
    f(&mut blocks);
    // The blocks left empty go away.
    blocks.retain(|b| b.get("bindings").and_then(Value::as_object).is_none_or(|m| !m.is_empty()) || b.get("context").is_some());
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d)?;
    }
    let body = serde_json::to_string_pretty(&Value::Array(blocks)).unwrap_or_else(|_| "[]".into());
    let text = format!("// {}\n{body}\n", glove_config::tr!("Os atalhos do Glove Code, no formato do Zed (as ações pelo nome do Zed ou do Glove Code)."));
    super::write_atomic(file, text.as_bytes())
}

/// "ctrl-shift-p" → "Ctrl+Shift+P" (the combos of the Glove: Ctrl, Alt, Shift, Super, then the
/// key name of XKB). A sequence ("ctrl-k ctrl-d") gives each key, with a space.
pub fn zed_combo(keys: &str) -> Option<String> {
    if keys.contains(' ') {
        // A chord ("ctrl-k ctrl-d"): each key.
        let parts: Option<Vec<String>> = keys.split_whitespace().map(zed_combo).collect();
        return parts.map(|p| p.join(" "));
    }
    let parts: Vec<&str> = keys.split('-').collect();
    let (mods, key) = parts.split_at(parts.len().checked_sub(1)?);
    let key = key[0];
    let (mut ctrl, mut alt, mut shift, mut sup) = (false, false, false, false);
    for m in mods {
        match *m {
            "ctrl" | "secondary" => ctrl = true,
            "alt" => alt = true,
            "shift" => shift = true,
            "super" | "cmd" | "win" => sup = true,
            _ => return None,
        }
    }
    let name = match key {
        "" => return None,
        "enter" => "Return".to_string(),
        "escape" => "Escape".to_string(),
        "tab" => "Tab".to_string(),
        "backspace" => "BackSpace".to_string(),
        "delete" => "Delete".to_string(),
        "space" => "space".to_string(),
        "up" => "Up".into(),
        "down" => "Down".into(),
        "left" => "Left".into(),
        "right" => "Right".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "pageup" => "Prior".into(),
        "pagedown" => "Next".into(),
        "/" => "slash".into(),
        "\\" => "backslash".into(),
        "`" => "grave".into(),
        "," => "comma".into(),
        "." => "period".into(),
        "[" => "bracketleft".into(),
        "]" => "bracketright".into(),
        "-" => "minus".into(),
        "=" => "equal".into(),
        ";" => "semicolon".into(),
        "'" => "apostrophe".into(),
        k if k.len() > 1 && k.starts_with('f') && k[1..].parse::<u8>().is_ok() => k.to_uppercase(),
        k if k.chars().count() == 1 => k.to_uppercase(),
        _ => return None,
    };
    let mut out = Vec::new();
    if ctrl {
        out.push("Ctrl".to_string());
    }
    if alt {
        out.push("Alt".to_string());
    }
    if shift {
        out.push("Shift".to_string());
    }
    if sup {
        out.push("Super".to_string());
    }
    out.push(name);
    Some(out.join("+"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_keys_of_the_zed() {
        let v = super::super::jsonc::parse(r#"{ // comentário
            "buffer_font_size": 16, "tab_size": 2, "hard_tabs": true,
            "gutter": { "line_numbers": false }, "autosave": { "after_delay": { "milliseconds": 500 } },
            "theme": { "mode": "dark", "light": "One Light" }, "wrap_guides": [80, 120],
        }"#)
        .unwrap();
        let s = Settings::from_json(&v);
        assert_eq!(s.font_size, 16.0);
        assert_eq!(s.tab_size, 2);
        assert!(s.hard_tabs);
        assert!(!s.line_numbers);
        assert_eq!(s.autosave, Autosave::AfterDelay(500));
        assert_eq!(s.theme, ThemeMode::Dark);
        assert_eq!(s.rulers, vec![80, 120]);
    }

    #[test]
    fn round_trip() {
        let mut s = Settings::default();
        s.font_size = 15.0;
        s.autosave = Autosave::OnFocusChange;
        s.rulers = vec![100];
        assert_eq!(Settings::from_json(&s.to_json()), s);
    }

    #[test]
    fn imports_the_vscode_keys() {
        let v = json!({
            "editor.fontFamily": "'JetBrains Mono', monospace", "editor.fontSize": 15, "editor.tabSize": 2,
            "editor.insertSpaces": false, "files.autoSave": "afterDelay", "editor.rulers": [80, { "column": 100 }],
            "workbench.colorTheme": "Default Dark Modern",
        });
        let s = Settings::from_json(&from_vscode(&v));
        assert_eq!(s.font_family, "JetBrains Mono");
        assert_eq!(s.font_size, 15.0);
        assert_eq!(s.tab_size, 2);
        assert!(s.hard_tabs);
        assert_eq!(s.autosave, Autosave::AfterDelay(1000));
        assert_eq!(s.rulers, vec![80, 100]);
        assert_eq!(s.theme, ThemeMode::Dark);
    }

    #[test]
    fn zed_key_names() {
        assert_eq!(zed_combo("ctrl-shift-p").as_deref(), Some("Ctrl+Shift+P"));
        assert_eq!(zed_combo("ctrl-/").as_deref(), Some("Ctrl+slash"));
        assert_eq!(zed_combo("alt-up").as_deref(), Some("Alt+Up"));
        assert_eq!(zed_combo("f12").as_deref(), Some("F12"));
        assert_eq!(zed_combo("ctrl-k ctrl-d").as_deref(), Some("Ctrl+K Ctrl+D"));
    }

    #[test]
    fn the_options_of_a_language_are_over_the_general_ones() {
        let v = json!({ "tab_size": 4, "languages": { "Python": { "tab_size": 2, "format_on_save": "on" }, "Go": { "hard_tabs": true } } });
        let s = Settings::from_json(&v);
        assert_eq!(s.tab_size, 4);
        assert_eq!(s.for_lang("Python", "python").tab_size, 2);
        assert!(s.for_lang("Python", "python").format_on_save);
        assert!(s.for_lang("go", "go").hard_tabs);
        assert_eq!(s.for_lang("Rust", "rust").tab_size, 4);
        // And they go back to the file.
        let back = Settings::from_json(&s.to_json());
        assert_eq!(back.for_lang("Python", "python").tab_size, 2);
    }

    #[test]
    fn shortcuts_are_written_and_read_back() {
        for c in ["Ctrl+Shift+P", "Ctrl+slash", "Alt+Return", "Ctrl+K Ctrl+D", "F12", "Ctrl+grave"] {
            assert_eq!(zed_combo(&zed_keys(c)).as_deref(), Some(c), "{c}");
        }
        let dir = std::env::temp_dir().join(format!("gcode-keymap-{}", std::process::id()));
        let f = dir.join("keymap.json");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&f, r#"[{ "context": "Editor", "bindings": { "ctrl-q": "editor::Foo" } }]"#).unwrap();
        set_binding(&f, "Ctrl+Shift+P", Some("file_finder::Toggle")).unwrap();
        set_binding(&f, "Ctrl+N", None).unwrap();
        let m = load_keymap(&f);
        assert!(m.contains(&("Ctrl+Shift+P".to_string(), "file_finder::Toggle".to_string())));
        assert!(m.contains(&("Ctrl+N".to_string(), String::new())));
        assert!(m.contains(&("Ctrl+Q".to_string(), "editor::Foo".to_string())));
        reset_binding(&f, "Ctrl+Shift+P").unwrap();
        reset_binding(&f, "Ctrl+N").unwrap();
        let m = load_keymap(&f);
        assert_eq!(m, vec![("Ctrl+Q".to_string(), "editor::Foo".to_string())]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn imports_the_languages_and_the_shortcuts_of_the_vs_code() {
        let v = json!({ "editor.tabSize": 4, "[python]": { "editor.tabSize": 2, "editor.formatOnSave": true }, "[javascript][typescript]": { "editor.insertSpaces": false } });
        let z = from_vscode(&v);
        assert_eq!(z["languages"]["Python"]["tab_size"], 2);
        assert_eq!(z["languages"]["Python"]["format_on_save"], "on");
        assert_eq!(z["languages"]["TypeScript"]["hard_tabs"], true);
        let k = json!([{ "key": "ctrl+shift+u", "command": "workbench.action.files.openFolder" }, { "key": "ctrl+k ctrl+c", "command": "editor.action.commentLine" }, { "key": "ctrl+q", "command": "something.unknown" }]);
        let b = vscode_bindings(&k);
        assert_eq!(b, vec![("Ctrl+Shift+U".to_string(), "file.open_folder".to_string()), ("Ctrl+K Ctrl+C".to_string(), "edit.comment".to_string())]);
    }
}
