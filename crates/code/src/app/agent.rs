//! The agent panel (code-05): a conversation with the Claude Code (or another ACP agent) about
//! the open project, at the right of the window. The agent reads and writes through the
//! editor; what it changes is reviewed in the editor itself, hunk by hunk (the lines it took
//! out shown as phantom lines, the ones it put in with a green background), and its
//! permissions are asked inside the conversation.

use glove_config::tr;
use super::*;
use crate::core::acp::{self, ConfigOption, Modes, PermissionOption, PlanEntry, SessionInfo, SlashCommand, ToolCall, ToolContent, Update, Who};
use crate::core::acpterm::{exit_status, Terms};
use crate::core::agentlog::Log;
use glove_ui::Phantom;
use serde_json::{json, Value};

/// The package of the Claude Code's adapter to the ACP (installed by npm in the user's folder).
pub const ADAPTER_PACKAGE: &str = "@agentclientprotocol/claude-agent-acp";
pub const ADAPTER_BIN: &str = "claude-agent-acp";

const HEAD_H: f32 = 30.0;
const BAR_H: f32 = 28.0;
const PX: f32 = 13.0;
const PAD: f32 = 12.0;

/// One part of the conversation.
pub(super) enum Entry {
    User(String),
    Text { who: Who, text: String, open: bool },
    Tool { call: ToolCall, open: bool },
    Plan(Vec<PlanEntry>),
    Ask { id: Value, tool: ToolCall, options: Vec<PermissionOption>, chosen: Option<String> },
    Note(String),
}

/// An entry with its layout, made again only when it changes (or the width does).
pub(super) struct Item {
    pub e: Entry,
    ver: u64,
    lay: Option<(u64, u32, Vec<VLine>)>,
    /// The code blocks of its text (Copiar, Inserir).
    blocks: Vec<String>,
}

impl Item {
    fn new(e: Entry) -> Self {
        Item { e, ver: 1, lay: None, blocks: Vec::new() }
    }
    fn touch(&mut self) {
        self.ver += 1;
    }
    fn height(&self) -> f32 {
        self.lay.as_ref().map(|l| l.2.iter().map(|v| v.h).sum::<f32>()).unwrap_or(0.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Style {
    Prose,
    Heading,
    Code,
    Dim,
    User,
    /// The header of a tool call or of a thought (a click opens it).
    Head,
    Added,
    Removed,
    /// The row of the buttons of a permission.
    Buttons,
    Gap,
}

/// One line on screen of an entry.
#[derive(Clone, Debug)]
struct VLine {
    text: String,
    style: Style,
    h: f32,
    /// The code block it is part of (its first line shows Copiar and Inserir).
    block: Option<usize>,
    first_of_block: bool,
}

struct Conn {
    agent: acp::Agent,
    name: String,
    ready: bool,
    load: bool,
    list: bool,
    images: bool,
    embedded: bool,
    session: Option<String>,
    modes: Option<Modes>,
    config: Vec<ConfigOption>,
    commands: Vec<SlashCommand>,
    title: String,
    usage: (u64, u64),
    busy: bool,
    /// Messages written before the session opened (sent when it does).
    waiting: Vec<Vec<Value>>,
    root: PathBuf,
    /// The session of the assistant on the selection (Ctrl+I).
    inline: Option<String>,
    /// A login is wanted.
    auth: Vec<(String, String)>,
}

/// The assistant on the selection (Ctrl+I): the box over the selection, then the change in
/// place.
pub(super) struct Inline {
    pub tab: u64,
    pub path: PathBuf,
    pub from: usize,
    pub to: usize,
    pub ask: String,
    pub sent: bool,
    pub done: bool,
    pub note: String,
}

/// The list of things the `@` or the `/` offers in the message box.
struct Pick {
    /// '@' or '/'.
    kind: char,
    /// Where the `@` is (chars of the box).
    at: usize,
    items: Vec<(String, String, Value)>,
    sel: usize,
    query: String,
}

pub(super) struct AgentPanel {
    pub open: bool,
    pub anim: f32,
    conn: Option<Conn>,
    pub error: Option<String>,
    installing: Option<(std::process::Child, Instant)>,
    pub items: Vec<Item>,
    scroll: f32,
    bottom: bool,
    input: CodeDoc,
    input_view: CodeViewState,
    pub focus_input: bool,
    /// The message box has the keyboard (the editor does not take the keys).
    pub has_focus: bool,
    /// The mentions of the box: the label in the text and what goes with the message.
    mentions: Vec<(String, Value)>,
    pick: Option<Pick>,
    history: Option<Vec<SessionInfo>>,
    pub log: Log,
    terms: Terms,
    /// Seguir o agente: the file it works on opens.
    pub follow: bool,
    /// Pictures pasted for the next message: (name, mime, base64).
    attach: Vec<(String, String, String)>,
    pub inline: Option<Inline>,
    /// The texts of files as the agent's tools saw them first (the base of the review).
    seen_tools: std::collections::HashSet<String>,
    /// The phantoms of each tab, by the text's version.
    phantom_ver: HashMap<u64, (u64, u64)>,
    width: f32,
    drag: Option<(f32, f32)>,
    /// The socket of the MCP server of the editor, and its connections.
    mcp: Option<std::os::unix::net::UnixListener>,
    mcp_conns: Vec<(std::os::unix::net::UnixStream, Vec<u8>)>,
    files_cache: Option<(PathBuf, Instant, Vec<PathBuf>)>,
    /// Where the buttons of the review were (kept from the editor's clicks the next frame).
    pub review_rects: Vec<Rect>,
}

impl AgentPanel {
    pub fn new() -> Self {
        AgentPanel {
            open: false,
            anim: 0.0,
            conn: None,
            error: None,
            installing: None,
            items: Vec::new(),
            scroll: 0.0,
            bottom: true,
            input: CodeDoc::new(""),
            input_view: CodeViewState::default(),
            focus_input: false,
            has_focus: false,
            mentions: Vec::new(),
            pick: None,
            history: None,
            log: Log::default(),
            terms: Terms::default(),
            follow: false,
            attach: Vec::new(),
            inline: None,
            seen_tools: Default::default(),
            phantom_ver: HashMap::new(),
            width: 420.0,
            drag: None,
            mcp: None,
            mcp_conns: Vec::new(),
            files_cache: None,
            review_rects: Vec::new(),
        }
    }


    /// A turn of the conversation is running.
    pub fn working(&self) -> bool {
        self.conn.as_ref().is_some_and(|c| c.busy)
    }

    fn push(&mut self, e: Entry) {
        self.items.push(Item::new(e));
    }

    pub fn width(&self) -> f32 {
        self.width
    }
}

/// The Glove Code as a program to start (the link `gcode` of the apps, which run by its name).
fn gcode_program() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let link = exe.with_file_name("gcode");
    if exe.file_name().is_some_and(|n| n != "gcode") && link.exists() {
        return link;
    }
    std::env::args().next().map(PathBuf::from).filter(|p| p.is_absolute() && p.exists()).unwrap_or(exe)
}

impl Drop for AgentPanel {
    fn drop(&mut self) {
        // The agent goes with the window (its Drop ends it), and the socket of the MCP.
        self.conn = None;
        if self.mcp.is_some() {
            let _ = std::fs::remove_file(crate::core::mcp::socket_path());
        }
    }
}

/// Where the adapter is: the one of `agent_servers`, the one installed by the Glove Code, or
/// one in the PATH.
pub fn adapter_program(s: &Settings) -> Option<(PathBuf, Vec<String>, Vec<(String, String)>)> {
    if let Some((_, cmd, args, env)) = s.agent_servers.first() {
        return Some((crate::core::servers::expand_home(cmd), args.clone(), env.clone()));
    }
    let own = crate::core::servers::servers_dir().join("npm/bin").join(ADAPTER_BIN);
    if own.is_file() {
        return Some((own, Vec::new(), Vec::new()));
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(ADAPTER_BIN)).find(|p| p.is_file()).map(|p| (p, Vec::new(), Vec::new()))
}

fn has_node() -> bool {
    let Some(path) = std::env::var_os("PATH") else { return false };
    std::env::split_paths(&path).any(|d| d.join("npm").is_file())
}

/// The text of a line of Markdown for the panel: emphasis and code marks out, links by their
/// text.
fn plain_md(t: &str) -> String {
    let chars: Vec<char> = t.chars().collect();
    let mut s = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '[' {
            if let Some(close) = chars[i..].iter().position(|x| *x == ']') {
                let close = i + close;
                if chars.get(close + 1) == Some(&'(') {
                    if let Some(end) = chars[close..].iter().position(|x| *x == ')') {
                        s.extend(&chars[i + 1..close]);
                        i = close + end + 1;
                        continue;
                    }
                }
            }
        }
        if c == '`' || (c == '*' && chars.get(i + 1) == Some(&'*')) || (c == '_' && chars.get(i + 1) == Some(&'_')) {
            i += if c == '`' { 1 } else { 2 };
            continue;
        }
        s.push(c);
        i += 1;
    }
    s
}

/// Markdown in lines: (text, style, code block).
fn md(text: &str, blocks: &mut Vec<String>) -> Vec<(String, Style, Option<usize>)> {
    let mut out = Vec::new();
    let mut code: Option<usize> = None;
    for line in text.lines() {
        let t = line.trim_end();
        if t.trim_start().starts_with("```") {
            code = match code {
                Some(_) => None,
                None => {
                    blocks.push(String::new());
                    Some(blocks.len() - 1)
                }
            };
            continue;
        }
        if let Some(b) = code {
            let l = t.replace('\t', "    ");
            blocks[b].push_str(t);
            blocks[b].push('\n');
            out.push((l, Style::Code, Some(b)));
            continue;
        }
        let tt = t.trim_start();
        if let Some(h) = tt.strip_prefix('#') {
            out.push((plain_md(h.trim_start_matches('#').trim()), Style::Heading, None));
        } else if let Some(i) = tt.strip_prefix("- ").or_else(|| tt.strip_prefix("* ")) {
            let ind = " ".repeat((t.len() - tt.len()).min(8));
            out.push((format!("{ind}• {}", plain_md(i)), Style::Prose, None));
        } else if tt.starts_with('|') {
            out.push((t.to_string(), Style::Code, None));
        } else {
            out.push((plain_md(t), Style::Prose, None));
        }
    }
    out
}

impl CodeApp {
    // ------------------------------------------------------------------
    // The connection
    // ------------------------------------------------------------------

    fn agent_root(&self) -> PathBuf {
        self.root.clone().or_else(|| self.tabs.get(self.active).and_then(|t| t.path.as_ref()).and_then(|p| p.parent().map(Path::to_path_buf))).or_else(|| std::env::var_os("HOME").map(PathBuf::from)).unwrap_or_else(|| PathBuf::from("/"))
    }

    /// Starts the agent (once): the adapter, or its installation first.
    pub(super) fn agent_start(&mut self) {
        if self.agent.conn.as_ref().is_some_and(|c| !c.agent.exited) || self.agent.installing.is_some() {
            return;
        }
        self.agent.error = None;
        let root = self.agent_root();
        let Some((program, args, mut env)) = adapter_program(&self.s) else {
            if !has_node() {
                // No Node: the Claude Code alone, through `claude -p` (the fallback).
                if let Some(claude) = crate::core::claudep::claude_program() {
                    let exe = gcode_program();
                    let env = vec![("GLOVE_CODE_SERVER".to_string(), "claude-p".to_string()), ("GLOVE_CLAUDE".to_string(), claude.display().to_string())];
                    self.agent_spawn(&exe, &[], &env, &root, tr!("Claude Code (claude -p)").to_string());
                    return;
                }
                self.agent.error = Some(tr!("Falta o Node.js para o Claude Code no painel (sudo apt install nodejs npm), ou o próprio Claude Code (claude.ai/install.sh).").to_string());
                return;
            }
            self.agent_install();
            return;
        };
        // The adapter's own Claude Code is the one installed in the system when there is one
        // (the same login and settings).
        if let Some(c) = crate::core::claudep::claude_program() {
            if !env.iter().any(|(k, _)| k == "CLAUDE_CODE_EXECUTABLE") {
                env.push(("CLAUDE_CODE_EXECUTABLE".into(), c.display().to_string()));
            }
        }
        let name = self.s.agent_servers.first().map(|a| a.0.clone()).unwrap_or_else(|| "Claude Code".into());
        self.agent_spawn(&program, &args, &env, &root, name);
    }

    fn agent_spawn(&mut self, program: &Path, args: &[String], env: &[(String, String)], root: &Path, name: String) {
        self.mcp_listen();
        let started = if env.iter().any(|(k, _)| k == "GLOVE_CODE_SERVER") {
            // The Glove Code itself (the fallback through `claude -p`): its name says what it is.
            crate::core::acp::Agent::start_as(program, "gcode", args, env, root, self.waker.handle())
        } else {
            crate::core::acp::Agent::start(program, args, env, root, self.waker.handle())
        };
        match started {
            Ok(mut agent) => {
                agent.new_session(root, self.mcp_servers());
                self.agent.conn = Some(Conn {
                    agent,
                    name,
                    ready: false,
                    load: false,
                    list: false,
                    images: false,
                    embedded: false,
                    session: None,
                    modes: None,
                    config: Vec::new(),
                    commands: Vec::new(),
                    title: String::new(),
                    usage: (0, 0),
                    busy: false,
                    waiting: Vec::new(),
                    root: root.to_path_buf(),
                    inline: None,
                    auth: Vec::new(),
                });
            }
            Err(e) => self.agent.error = Some(tr!("Não deu para iniciar o agente: {}", e).to_string()),
        }
    }

    /// Installs the adapter with npm in the folder of the servers (no password).
    fn agent_install(&mut self) {
        let prefix = crate::core::servers::servers_dir().join("npm");
        let _ = std::fs::create_dir_all(&prefix);
        match std::process::Command::new("npm").args(["install", "-g", "--prefix"]).arg(&prefix).arg(ADAPTER_PACKAGE).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).spawn() {
            Ok(c) => {
                self.agent.installing = Some((c, Instant::now()));
                self.agent.push(Entry::Note(tr!("Instalando o adaptador do Claude Code (npm, na sua pasta)…").to_string()));
            }
            Err(e) => self.agent.error = Some(tr!("Não deu para instalar: {}", e).to_string()),
        }
    }

    /// The MCP server of the editor, offered to the agent (the editor's tools).
    fn mcp_servers(&self) -> Value {
        if self.agent.mcp.is_none() {
            return json!([]);
        }
        let exe = gcode_program();
        let sock = crate::core::mcp::socket_path();
        json!([{ "name": "glove-code", "command": exe, "args": ["--mcp-editor", sock], "env": [{ "name": "GLOVE_CODE_SERVER", "value": "mcp" }] }])
    }


    /// A new conversation (the old one stays in the history of the agent).
    pub(super) fn agent_new(&mut self) {
        self.agent.items.clear();
        self.agent.history = None;
        let root = self.agent_root();
        let mcp = self.mcp_servers();
        match &mut self.agent.conn {
            Some(c) if !c.agent.exited => {
                c.session = None;
                c.title.clear();
                c.busy = false;
                c.root = root.clone();
                c.agent.new_session(&root, mcp);
            }
            _ => self.agent_start(),
        }
        self.agent.focus_input = true;
    }

    /// Sends what is in the box (and the mentions and pictures it has).
    fn agent_send(&mut self) {
        let text = self.agent.input.text();
        let text = text.trim().to_string();
        if text.is_empty() && self.agent.attach.is_empty() {
            return;
        }
        let mut blocks = vec![json!({ "type": "text", "text": text })];
        let embedded = self.agent.conn.as_ref().is_some_and(|c| c.embedded);
        for (label, b) in std::mem::take(&mut self.agent.mentions) {
            if !text.contains(&label) {
                continue;
            }
            // A resource with its text when the agent takes it; else the text inside the message.
            if b["type"] == "resource" && !embedded {
                blocks.push(json!({ "type": "text", "text": format!("{}:\n{}", label, b["resource"]["text"].as_str().unwrap_or("")) }));
            } else {
                blocks.push(b);
            }
        }
        let images = self.agent.conn.as_ref().is_some_and(|c| c.images);
        for (name, mime, data) in std::mem::take(&mut self.agent.attach) {
            if images {
                blocks.push(json!({ "type": "image", "mimeType": mime, "data": data }));
            } else {
                blocks.push(json!({ "type": "text", "text": format!("({name})") }));
            }
        }
        self.agent.input = CodeDoc::new("");
        self.agent.input_view = CodeViewState::default();
        self.agent.pick = None;
        let mut shown = text.clone();
        if blocks.iter().any(|b| b["type"] == "image") {
            shown.push_str(" 🖼");
        }
        self.agent.push(Entry::User(shown));
        self.agent.bottom = true;
        self.agent_prompt(blocks);
    }

    fn agent_prompt(&mut self, blocks: Vec<Value>) {
        if self.agent.conn.as_ref().is_none_or(|c| c.agent.exited) {
            self.agent_start();
        }
        let Some(c) = &mut self.agent.conn else { return };
        match &c.session {
            Some(s) => {
                let s = s.clone();
                c.agent.prompt(&s, blocks);
                c.busy = true;
            }
            None => {
                c.waiting.push(blocks);
                c.busy = true;
            }
        }
    }

    pub(super) fn agent_cancel(&mut self) {
        if let Some(c) = &mut self.agent.conn {
            if let Some(s) = c.session.clone() {
                c.agent.cancel(&s);
            }
            c.waiting.clear();
        }
        // The permissions waiting are cancelled too.
        for it in &mut self.agent.items {
            if let Entry::Ask { id, chosen: chosen @ None, .. } = &mut it.e {
                if let Some(c) = &mut self.agent.conn {
                    c.agent.permit(id, None);
                }
                *chosen = Some(String::new());
                it.ver += 1;
            }
        }
    }

    /// Asks with the text given (from the editor, the Problems, a failed test).
    pub(super) fn agent_ask_about(&mut self, label: String, block: Value) {
        self.agent.open = true;
        self.agent_start();
        let mut t = self.agent.input.text();
        if !t.is_empty() && !t.ends_with(' ') && !t.ends_with('\n') {
            t.push(' ');
        }
        t.push_str(&label);
        t.push(' ');
        self.agent.input = CodeDoc::new(&t);
        let n = self.agent.input.len();
        self.agent.input.set_cursor(n, false);
        self.agent.mentions.push((label, block));
        self.agent.focus_input = true;
    }

    /// The problems of the project, or the output of the last run or test, to the conversation.
    pub(super) fn agent_ask_mention(&mut self, what: &str) {
        match self.agent_mention_items(what).into_iter().find(|(l, _, _)| l.trim_start_matches('@') == what) {
            Some((label, _, block)) => self.agent_ask_about(label, block),
            None => {
                self.say(if what == tr!("problemas") { tr!("Nenhum problema.").to_string() } else { tr!("Nada executado ainda.").to_string() });
            }
        }
    }

    /// "Perguntar ao Claude sobre isto": the selection (or the line) goes to the message box.
    pub(super) fn agent_ask_selection(&mut self) {
        let Some(t) = self.tabs.get(self.active) else {
            self.agent.open = true;
            self.agent.focus_input = true;
            return;
        };
        let s = t.doc.primary_sel();
        let (a, b) = if s.is_empty() {
            let l = t.doc.line_of(s.head);
            (t.doc.line_start(l), t.doc.line_end(l))
        } else {
            (s.start(), s.end())
        };
        let text: String = t.doc.rope().slice(a..b).to_string();
        let name = t.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| tr!("sem nome").to_string());
        let (l0, l1) = (t.doc.line_of(a) + 1, t.doc.line_of(b) + 1);
        let label = if l0 == l1 { format!("@{name}:{l0}") } else { format!("@{name}:{l0}-{l1}") };
        let uri = t.path.as_ref().map(|p| format!("file://{}#L{l0}-{l1}", p.display())).unwrap_or_else(|| "untitled".into());
        // The problems of those lines go together.
        let mut probs = String::new();
        if let Some(ds) = t.path.as_ref().and_then(|p| self.ide.diags.get(p)) {
            for d in ds.iter().filter(|d| (d.start.0 as usize + 1) >= l0 && (d.start.0 as usize + 1) <= l1) {
                probs.push_str(&format!("\n// {:?} line {}: {}", d.severity, d.start.0 + 1, d.message.lines().next().unwrap_or("")));
            }
        }
        self.agent_ask_about(label, json!({ "type": "resource", "resource": { "uri": uri, "mimeType": "text/plain", "text": format!("{text}{probs}") } }));
    }

    // ------------------------------------------------------------------
    // What comes from the agent
    // ------------------------------------------------------------------

    pub(super) fn agent_poll(&mut self) {
        // The installation of the adapter.
        if let Some((c, _)) = &mut self.agent.installing {
            if let Ok(Some(st)) = c.try_wait() {
                let mut err = String::new();
                if let Some(e) = c.stderr.as_mut() {
                    use std::io::Read;
                    let _ = e.read_to_string(&mut err);
                }
                self.agent.installing = None;
                if st.success() {
                    self.agent.push(Entry::Note(tr!("O adaptador do Claude Code foi instalado.").to_string()));
                    self.agent_start();
                } else {
                    let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").to_string();
                    self.agent.error = Some(tr!("A instalação do adaptador falhou: {}", last).to_string());
                }
            }
        }
        // The terminals of the agent that ended: the waits are answered.
        let ended = self.agent.terms.reap();
        if !ended.is_empty() {
            for (tid, waiting) in ended {
                let e = self.agent.terms.all.get(&tid).and_then(|t| t.exit.clone()).unwrap_or((None, None));
                if let Some(c) = &mut self.agent.conn {
                    for id in waiting {
                        c.agent.respond(&id, exit_status(&e));
                    }
                }
            }
            self.agent_touch_terminals();
        } else if self.agent.terms.running() {
            self.agent_touch_terminals();
        }
        let Some(c) = &mut self.agent.conn else { return };
        let events = c.agent.poll();
        for e in events {
            self.agent_event(e);
        }
    }

    fn agent_touch_terminals(&mut self) {
        for it in &mut self.agent.items {
            if let Entry::Tool { call, .. } = &it.e {
                if call.content.iter().any(|c| matches!(c, ToolContent::Terminal(_))) {
                    it.ver += 1;
                }
            }
        }
    }

    fn agent_event(&mut self, e: acp::Event) {
        use acp::Event as E;
        match e {
            E::Ready { name, load_session, list_sessions, images, embedded, auth } => {
                if let Some(c) = &mut self.agent.conn {
                    if !name.is_empty() {
                        c.name = name;
                    }
                    c.ready = true;
                    c.load = load_session;
                    c.list = list_sessions;
                    c.images = images;
                    c.embedded = embedded;
                    c.auth = auth;
                }
            }
            E::Session { id, modes, config, loaded } => {
                let Some(c) = &mut self.agent.conn else { return };
                if c.inline.as_deref() == Some("…") {
                    c.inline = Some(id.clone());
                    self.inline_session_ready(id);
                    return;
                }
                c.session = Some(id.clone());
                c.modes = modes;
                c.config = config;
                // The mode chosen last time, the model and the effort.
                let want: Vec<(String, String)> = self.s.agent_options.clone();
                for (k, v) in want {
                    if let Some(o) = c.config.iter_mut().find(|o| o.id == k && o.current != v && o.choices.iter().any(|(cv, _)| *cv == v)) {
                        c.agent.set_config(&id, &k, json!(v));
                        o.current = v;
                    }
                }
                let waiting = std::mem::take(&mut c.waiting);
                if !waiting.is_empty() {
                    for b in waiting {
                        c.agent.prompt(&id, b);
                    }
                } else if !loaded {
                    c.busy = false;
                }
                if loaded {
                    c.busy = false;
                }
            }
            E::Sessions(list) => self.agent.history = Some(list),
            E::Update { session, update } => {
                let inline = self.agent.conn.as_ref().and_then(|c| c.inline.clone());
                if inline.as_deref() == Some(session.as_str()) {
                    self.inline_update(update);
                    return;
                }
                self.agent_update(update);
            }
            E::TurnEnded { session, stop } => {
                let inline = self.agent.conn.as_ref().and_then(|c| c.inline.clone());
                if inline.as_deref() == Some(session.as_str()) {
                    self.inline_ended(&stop);
                    return;
                }
                if let Some(c) = &mut self.agent.conn {
                    c.busy = false;
                }
                match stop.as_str() {
                    "cancelled" => self.agent.push(Entry::Note(tr!("Parado.").to_string())),
                    "refusal" => self.agent.push(Entry::Note(tr!("O agente recusou o pedido.").to_string())),
                    "max_tokens" | "max_turn_requests" => self.agent.push(Entry::Note(tr!("O agente parou no limite da resposta.").to_string())),
                    _ => {}
                }
                // The files it changed on the disk are read again now.
                self.agent_settle_files();
            }
            E::Permission { id, session, tool, options } => {
                let inline = self.agent.conn.as_ref().and_then(|c| c.inline.clone());
                self.agent_track_tool(&tool, true);
                if inline.as_deref() == Some(session.as_str()) {
                    // The assistant on the selection: its one edit goes, to be reviewed in place.
                    if let Some(o) = options.iter().find(|o| o.kind == "allow_once" || o.kind == "allow_always") {
                        let o = o.id.clone();
                        if let Some(c) = &mut self.agent.conn {
                            c.agent.permit(&id, Some(&o));
                        }
                        return;
                    }
                }
                self.agent.push(Entry::Ask { id, tool, options, chosen: None });
                self.agent.bottom = true;
                self.agent.open = true;
            }
            E::ReadFile { id, path, line, limit, .. } => {
                // From the editor: the text not saved yet too.
                let text = self.tabs.iter().find(|t| t.path.as_deref() == Some(path.as_path())).map(|t| t.doc.text()).or_else(|| std::fs::read_to_string(&path).ok());
                if let Some(c) = &mut self.agent.conn {
                    match text {
                        Some(t) => c.agent.respond(&id, json!({ "content": acp::slice_lines(&t, line, limit) })),
                        None => c.agent.respond_error(&id, -32002, &format!("{}: not found", path.display())),
                    }
                }
            }
            E::WriteFile { id, path, content, .. } => {
                // Not on the disk: a change in the editor, to review.
                let before = self.tabs.iter().find(|t| t.path.as_deref() == Some(path.as_path())).map(|t| t.doc.text()).or_else(|| std::fs::read_to_string(&path).ok());
                self.agent.log.track(&path, before.as_deref(), false);
                let tab = match self.tabs.iter().position(|t| t.path.as_deref() == Some(path.as_path())) {
                    Some(i) => Some(i),
                    None => {
                        let keep = self.active;
                        if before.is_none() {
                            let _ = std::fs::write(&path, "");
                        }
                        let ok = self.open_file(&path, None);
                        let i = self.tabs.iter().position(|t| t.path.as_deref() == Some(path.as_path()));
                        if ok && !self.agent.follow {
                            self.active = keep.min(self.tabs.len().saturating_sub(1));
                        }
                        i
                    }
                };
                if let Some(i) = tab {
                    self.tabs[i].doc.replace_all(&content);
                }
                if let Some(c) = &mut self.agent.conn {
                    c.agent.respond(&id, json!({}));
                }
            }
            E::Terminal { id, ask, .. } => {
                use acp::TerminalAsk as T;
                let root = self.agent.conn.as_ref().map(|c| c.root.clone()).unwrap_or_default();
                let wake = self.waker.handle();
                let Some(c) = &mut self.agent.conn else { return };
                match ask {
                    T::Create { command, args, env, cwd, limit } => match self.agent.terms.create(&command, &args, &env, cwd.unwrap_or(root), limit, wake) {
                        Ok(t) => c.agent.respond(&id, json!({ "terminalId": t })),
                        Err(e) => c.agent.respond_error(&id, -32603, &e.to_string()),
                    },
                    T::Output(t) => match self.agent.terms.all.get(&t) {
                        Some(term) => {
                            let (output, truncated) = term.output();
                            c.agent.respond(&id, json!({ "output": output, "truncated": truncated, "exitStatus": term.exit.as_ref().map(exit_status) }));
                        }
                        None => c.agent.respond_error(&id, -32602, "no such terminal"),
                    },
                    T::Wait(t) => match self.agent.terms.all.get_mut(&t) {
                        Some(term) => match &term.exit {
                            Some(e) => c.agent.respond(&id, exit_status(e)),
                            None => term.waiting.push(id),
                        },
                        None => c.agent.respond_error(&id, -32602, "no such terminal"),
                    },
                    T::Kill(t) => {
                        self.agent.terms.kill(&t);
                        c.agent.respond(&id, json!({}));
                    }
                    T::Release(t) => {
                        self.agent.terms.release(&t);
                        c.agent.respond(&id, json!({}));
                    }
                }
            }
            E::Failed { what, message, auth } => {
                if let Some(c) = &mut self.agent.conn {
                    if what == "session/prompt" || what == "session/new" {
                        c.busy = false;
                    }
                }
                let m = if auth || message.to_lowercase().contains("auth") || message.contains("/login") {
                    tr!("O Claude Code pede o login: rode claude no terminal (Ctrl+J) e use /login, ou escreva /login aqui.").to_string()
                } else {
                    format!("{what}: {message}")
                };
                self.agent.push(Entry::Note(m));
            }
            E::Exited { log } => {
                let last: Vec<String> = log.iter().rev().filter(|l| !l.trim().is_empty()).take(3).cloned().collect::<Vec<_>>().into_iter().rev().collect();
                if let Some(c) = &mut self.agent.conn {
                    c.busy = false;
                }
                self.agent.push(Entry::Note(if last.is_empty() { tr!("O agente parou.").to_string() } else { tr!("O agente parou: {}", last.join(" / ")).to_string() }));
            }
        }
    }

    fn agent_update(&mut self, u: Update) {
        match u {
            Update::Chunk { who, text, .. } => {
                if who == Who::User {
                    // The history of a loaded conversation.
                    if let Some(Item { e: Entry::User(t), ver, .. }) = self.agent.items.last_mut() {
                        t.push_str(&text);
                        *ver += 1;
                    } else {
                        self.agent.push(Entry::User(text));
                    }
                    return;
                }
                match self.agent.items.last_mut() {
                    Some(it @ Item { e: Entry::Text { .. }, .. }) if matches!(&it.e, Entry::Text { who: w, .. } if *w == who) => {
                        if let Entry::Text { text: t, .. } = &mut it.e {
                            t.push_str(&text);
                        }
                        it.touch();
                    }
                    _ => self.agent.push(Entry::Text { who, text, open: false }),
                }
            }
            Update::Tool(call) => {
                self.agent_track_tool(&call, false);
                self.agent_follow(&call);
                if let Some(it) = self.agent.items.iter_mut().rev().find(|it| matches!(&it.e, Entry::Tool { call: c, .. } if c.id == call.id)) {
                    it.e = Entry::Tool { call, open: false };
                    it.touch();
                } else {
                    self.agent.push(Entry::Tool { call, open: false });
                }
            }
            Update::ToolUpdate { id, raw } => {
                // The text of the file before an edit (the Claude Code says it).
                if let (Some(p), Some(orig)) = (raw.pointer("/_meta/claudeCode/toolResponse/filePath").and_then(Value::as_str), raw.pointer("/_meta/claudeCode/toolResponse/originalFile")) {
                    let p = PathBuf::from(p);
                    if self.agent.log.get(&p).is_none() {
                        self.agent.log.track(&p, orig.as_str(), true);
                    }
                }
                let mut changed = None;
                for it in self.agent.items.iter_mut().rev() {
                    if let Entry::Tool { call, .. } = &mut it.e {
                        if call.id == id {
                            call.update(&raw);
                            it.ver += 1;
                            changed = Some(call.clone());
                            break;
                        }
                    }
                }
                if let Some(call) = changed {
                    self.agent_track_tool(&call, false);
                    self.agent_follow(&call);
                    if call.status == "completed" && call.kind == "edit" {
                        self.agent_reload_files(false);
                    }
                }
            }
            Update::Plan(p) => {
                if let Some(it) = self.agent.items.iter_mut().rev().find(|it| matches!(it.e, Entry::Plan(_))) {
                    it.e = Entry::Plan(p);
                    it.touch();
                } else {
                    self.agent.push(Entry::Plan(p));
                }
            }
            Update::Commands(c) => {
                if let Some(conn) = &mut self.agent.conn {
                    conn.commands = c;
                }
            }
            Update::Mode(m) => {
                if let Some(conn) = &mut self.agent.conn {
                    if let Some(modes) = &mut conn.modes {
                        modes.current = m;
                    }
                }
            }
            Update::Config(cfg) => {
                if let Some(conn) = &mut self.agent.conn {
                    if !cfg.is_empty() {
                        conn.config = cfg;
                    }
                }
            }
            Update::Title(t) => {
                if let Some(conn) = &mut self.agent.conn {
                    conn.title = t;
                }
            }
            Update::Usage { used, size } => {
                if let Some(conn) = &mut self.agent.conn {
                    conn.usage = (used, size);
                }
            }
            Update::Other => {}
        }
        self.agent.bottom = self.agent.bottom || self.agent.items.len() < 3;
    }

    /// A tool that edits a file: the text the file has now is the base of the review (taken
    /// before the agent writes it).
    fn agent_track_tool(&mut self, call: &ToolCall, asking: bool) {
        if call.kind != "edit" && call.kind != "delete" && call.kind != "move" {
            return;
        }
        if call.status == "completed" || call.status == "failed" {
            return;
        }
        let mut paths: Vec<PathBuf> = call.locations.iter().map(|l| l.0.clone()).collect();
        if let Some(p) = call.raw_input["file_path"].as_str().or(call.raw_input["path"].as_str()) {
            paths.push(PathBuf::from(p));
        }
        for c in &call.content {
            if let ToolContent::Diff { path, .. } = c {
                paths.push(path.clone());
            }
        }
        let _ = asking;
        for p in paths {
            if self.agent.log.get(&p).is_some() {
                continue;
            }
            let before = std::fs::read_to_string(&p).ok();
            self.agent.log.track(&p, before.as_deref(), true);
            self.agent.seen_tools.insert(call.id.clone());
        }
    }

    /// Seguir o agente: the file and the line it works on.
    fn agent_follow(&mut self, call: &ToolCall) {
        if !self.agent.follow {
            return;
        }
        if let Some((p, line)) = call.locations.first() {
            if p.is_file() {
                self.open_file(p, line.map(|l| (l as usize + 1, None)));
            }
        }
    }

    /// The files the agent changed on the disk: the open tabs read them again (keeping the
    /// undo, so Ctrl+Z takes the agent's change back).
    fn agent_settle_files(&mut self) {
        self.agent_reload_files(true);
    }

    fn agent_reload_files(&mut self, settle: bool) {
        let paths: Vec<PathBuf> = self.agent.log.files.iter().filter(|c| c.on_disk).map(|c| c.path.clone()).collect();
        for p in paths {
            let Ok(text) = std::fs::read_to_string(&p) else { continue };
            if let Some(t) = self.tabs.iter_mut().find(|t| t.path.as_deref() == Some(p.as_path())) {
                if !t.doc.modified() && t.doc.text() != text {
                    t.doc.replace_all(&text);
                    t.doc.mark_saved();
                    t.mtime = mtime(&p);
                }
            }
            if settle {
                self.agent.log.settle(&p, &text);
            }
        }
    }

    // ------------------------------------------------------------------
    // The review in the editor
    // ------------------------------------------------------------------

    /// The text a changed file has now (the tab's, else the disk's).
    fn agent_now(&self, p: &Path) -> Option<String> {
        self.tabs.iter().find(|t| t.path.as_deref() == Some(p)).map(|t| t.doc.text()).or_else(|| std::fs::read_to_string(p).ok())
    }

    /// The lines added by the agent in a tab (for their background) and the phantoms of the
    /// lines it took out.
    pub(super) fn agent_review_marks(&mut self, i: usize, dark: bool) -> Vec<usize> {
        let Some(p) = self.tabs[i].path.clone() else { return Vec::new() };
        let Some(c) = self.agent.log.get(&p) else {
            if !self.tabs[i].view.phantoms.is_empty() {
                self.tabs[i].view.phantoms.clear();
                self.tabs[i].view.phantom_key += 1;
            }
            return Vec::new();
        };
        let t = &self.tabs[i];
        let now = t.doc.text();
        let hunks = crate::core::diff::diff(&c.base, &now);
        let base_lines: Vec<&str> = crate::core::diff::lines(&c.base);
        let mut added = Vec::new();
        let mut ph = Vec::new();
        let (bg, fg) = if dark { (rgba(80, 30, 34, 255), rgba(240, 170, 170, 255)) } else { (rgba(255, 228, 228, 255), rgba(150, 40, 40, 255)) };
        for h in &hunks {
            added.extend(h.new.clone());
            if !h.old.is_empty() {
                ph.push(Phantom { before: h.new.start, lines: base_lines[h.old.clone()].iter().map(|l| l.trim_end_matches('\n').to_string()).collect(), bg, fg });
            }
        }
        let key = (t.doc.version, c.base.len() as u64 ^ (hunks.len() as u64) << 32);
        let tab = t.id;
        if self.agent.phantom_ver.get(&tab) != Some(&key) || self.tabs[i].view.phantoms != ph {
            self.agent.phantom_ver.insert(tab, key);
            if self.tabs[i].view.phantoms != ph {
                self.tabs[i].view.phantoms = ph;
                self.tabs[i].view.phantom_key += 1;
            }
        }
        added
    }

    /// The buttons of each change of the agent in the editor (Aceitar, Recusar), at the
    /// right of its first line.
    pub(super) fn agent_review_buttons(&mut self, ui: &mut Ui, editor_r: Rect, resp: &glove_ui::CodeResponse, ch: Chrome) {
        self.agent.review_rects.clear();
        let i = self.active;
        let Some(p) = self.tabs.get(i).and_then(|t| t.path.clone()) else { return };
        if self.agent.log.get(&p).is_none() {
            return;
        }
        // At the right of the text, out of the minimap and the scroll bar.
        let mm = if self.s.minimap && !self.zen && editor_r.w > 420.0 { 84.0 } else { 0.0 };
        let now = self.tabs[i].doc.text();
        let hunks = self.agent.log.hunks(&p, &now);
        let lh = resp.line_h;
        let mut act: Option<(usize, bool)> = None;
        for (k, h) in hunks.iter().enumerate() {
            // The top of the change: its phantom lines, or its first line.
            let y = resp.phantom_y.iter().find(|(l, _)| *l == h.new.start).map(|v| v.1).or_else(|| resp.line_y.iter().find(|(l, _)| *l == h.new.start).map(|v| v.1)).or_else(|| if h.new.start >= self.tabs[i].doc.lines() { resp.phantom_y.last().map(|v| v.1) } else { None });
            let Some(y) = y else { continue };
            if y < editor_r.y || y > editor_r.y + editor_r.h - lh {
                continue;
            }
            let labels = [tr!("Aceitar").to_string(), tr!("Recusar").to_string()];
            let mut x = editor_r.x + editor_r.w - mm - 16.0;
            for (j, l) in labels.iter().enumerate().rev() {
                let w = ui.fonts.measure(l, 11.5, false) + 14.0;
                x -= w + 4.0;
                let r = Rect::new(x, y + 1.0, w, lh - 2.0);
                let hit = ui.hit(r);
                let base = if j == 0 { rgba(46, 140, 70, 255) } else { rgba(190, 60, 60, 255) };
                let bg = if hit.hover { base } else { fade(base, 0.86) };
                ui.c.fill(rrect(r.x, r.y, r.w, r.h, 4.0), &solid(bg));
                ui.fonts.draw(ui.c, l, r.x + 7.0, r.y + r.h / 2.0 + 4.0, 11.5, false, rgba(255, 255, 255, 255));
                ui.reserve(r);
                self.agent.review_rects.push(r);
                if hit.clicked {
                    act = Some((k, j == 0));
                }
            }
        }
        let _ = ch;
        if let Some((k, accept)) = act {
            self.agent_review(&p, Some(k), accept);
        }
    }

    /// Accepts or refuses a change of the agent (`k`: one hunk; None: the whole file).
    pub(super) fn agent_review(&mut self, p: &Path, k: Option<usize>, accept: bool) {
        let Some(now) = self.agent_now(p) else {
            self.agent.log.accept_file(p);
            return;
        };
        let on_disk = self.agent.log.get(p).is_some_and(|c| c.on_disk);
        let new_text = match (k, accept) {
            (Some(k), true) => {
                self.agent.log.accept(p, &now, k);
                None
            }
            (None, true) => {
                self.agent.log.accept_file(p);
                None
            }
            (Some(k), false) => {
                let t = self.agent.log.refuse(p, &now, k);
                t.map(|t| (t, false))
            }
            (None, false) => self.agent.log.refuse_file(p),
        };
        let Some((text, created)) = new_text else { return };
        if created && k.is_none() {
            // A file the agent made: refused, it goes away.
            if let Some(i) = self.tabs.iter().position(|t| t.path.as_deref() == Some(p)) {
                self.tabs[i].doc.mark_saved();
                self.close_tab_now(i);
            }
            let _ = std::fs::remove_file(p);
            return;
        }
        match self.tabs.iter().position(|t| t.path.as_deref() == Some(p)) {
            Some(i) => {
                self.tabs[i].doc.replace_all(&text);
                // What the agent wrote on the disk goes back there too.
                if on_disk {
                    self.save(i);
                }
            }
            None => {
                let _ = std::fs::write(p, &text);
            }
        }
        if k.is_some() {
            self.agent.log.settle(p, &text);
        }
    }

    pub(super) fn agent_review_all(&mut self, accept: bool) {
        let paths: Vec<PathBuf> = self.agent.log.files.iter().map(|c| c.path.clone()).collect();
        for p in paths {
            self.agent_review(&p, None, accept);
        }
    }

    // ------------------------------------------------------------------
    // The panel
    // ------------------------------------------------------------------

    pub(super) fn agent_panel(&mut self, ui: &mut Ui, r: Rect, ch: Chrome, dark: bool) {
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(ch.side_bg));
        ui.c.fill_rect(r.x, r.y, 1.0, r.h, &solid(ch.border));
        // The divider drags.
        let div = Rect::new(r.x - 3.0, r.y, 6.0, r.h);
        let hit = ui.hit(div);
        if hit.hover || self.agent.drag.is_some() {
            ui.set_cursor(glove_ui::Cursor::ColResize);
        }
        if hit.pressed {
            self.agent.drag = Some((ui.pointer().0, self.agent.width));
        }
        if let Some((x0, w0)) = self.agent.drag {
            if ui.mouse_down() {
                self.agent.width = (w0 - (ui.pointer().0 - x0)).clamp(300.0, 900.0);
            } else {
                self.agent.drag = None;
            }
        }
        self.agent_head(ui, Rect::new(r.x, r.y, r.w, HEAD_H), ch);
        let bar = Rect::new(r.x, r.y + HEAD_H, r.w, BAR_H);
        self.agent_bar(ui, bar, ch);
        // The box at the bottom, the changes over it, the conversation in the rest.
        let input_lines = self.agent.input.lines().clamp(2, 8) as f32;
        let input_h = input_lines * (PX * 1.45).round() + 16.0 + 30.0;
        let changes = self.agent.log.files.len();
        let changes_h = if changes == 0 { 0.0 } else { 30.0 + 22.0 * changes.min(5) as f32 };
        let conv = Rect::new(r.x, bar.y + BAR_H, r.w, (r.h - HEAD_H - BAR_H - input_h - changes_h).max(40.0));
        if let Some(list) = self.agent.history.take() {
            let keep = self.agent_history(ui, conv, ch, &list);
            if keep {
                self.agent.history = Some(list);
            }
        } else {
            self.agent_conversation(ui, conv, ch, dark);
        }
        if changes > 0 {
            self.agent_changes(ui, Rect::new(r.x, conv.y + conv.h, r.w, changes_h), ch);
        }
        self.agent_input(ui, Rect::new(r.x, r.y + r.h - input_h, r.w, input_h), ch, dark);
    }

    fn agent_head(&mut self, ui: &mut Ui, r: Rect, ch: Chrome) {
        ui.c.fill_rect(r.x + 1.0, r.y + r.h - 1.0, r.w, 1.0, &solid(ch.border));
        let title = match &self.agent.conn {
            Some(c) if !c.title.is_empty() => c.title.clone(),
            Some(c) => c.name.clone(),
            None => "Claude Code".into(),
        };
        let base = r.y + r.h / 2.0 + 4.5;
        let tw = r.w - 3.0 * 30.0 - PAD;
        let t = ui.fonts.ellipsize(&title, 12.5, true, tw);
        ui.fonts.draw(ui.c, &t, r.x + PAD, base, 12.5, true, ch.text);
        // New, history, close.
        let mut x = r.x + r.w - 28.0;
        for (icon, what, tip) in [("✕", 2, tr!("Fechar o painel").to_string()), ("≡", 1, tr!("Conversas anteriores").to_string()), ("+", 0, tr!("Nova conversa").to_string())] {
            let b = Rect::new(x, r.y + 3.0, 24.0, r.h - 6.0);
            let h = ui.hit(b);
            if h.hover {
                ui.c.fill(rrect(b.x, b.y, b.w, b.h, 4.0), &solid(ch.row_hover));
            }
            let w = ui.fonts.measure(icon, 12.0, false);
            ui.fonts.draw(ui.c, icon, b.x + (b.w - w) / 2.0, base, 12.0, false, ch.dim);
            ui.tooltip(b, &tip);
            if h.clicked {
                match what {
                    0 => self.agent_new(),
                    1 => {
                        if self.agent.history.is_some() {
                            self.agent.history = None;
                        } else {
                            self.agent_start();
                            if let Some(c) = &mut self.agent.conn {
                                let root = c.root.clone();
                                c.agent.list_sessions(&root);
                                self.agent.history = Some(Vec::new());
                            }
                        }
                    }
                    _ => self.agent.open = false,
                }
            }
            x -= 28.0;
        }
    }

    /// The options of the session: the mode, the model, the effort (as the agent offers them).
    fn agent_bar(&mut self, ui: &mut Ui, r: Rect, ch: Chrome) {
        ui.c.fill_rect(r.x + 1.0, r.y + r.h - 1.0, r.w, 1.0, &solid(ch.border));
        let Some(c) = &self.agent.conn else {
            let t = if self.agent.installing.is_some() { tr!("Instalando…").to_string() } else { tr!("Escreva para começar.").to_string() };
            ui.fonts.draw(ui.c, &t, r.x + PAD, r.y + r.h / 2.0 + 4.0, 11.5, false, ch.dim);
            return;
        };
        let session = c.session.clone();
        // The selects of the session: the mode first (from the modes when there is no option).
        let mut opts: Vec<(String, String, Vec<(String, String)>)> = c.config.iter().filter(|o| o.boolean.is_none() && !o.choices.is_empty()).map(|o| (o.id.clone(), o.current.clone(), o.choices.clone())).collect();
        if !opts.iter().any(|o| o.0 == "mode") {
            if let Some(m) = &c.modes {
                opts.insert(0, ("__mode".into(), m.current.clone(), m.all.clone()));
            }
        }
        opts.sort_by_key(|o| match o.0.as_str() {
            "mode" | "__mode" => 0,
            "model" => 1,
            _ => 2,
        });
        let usage = c.usage;
        let mut x = r.x + PAD - 4.0;
        let mut changed: Option<(String, String)> = None;
        for (id, cur, choices) in &opts {
            let name = choices.iter().find(|c| c.0 == *cur).map(|c| c.1.clone()).unwrap_or_else(|| cur.clone());
            let label = format!("{name} ▾");
            let w = ui.fonts.measure(&label, 11.5, false) + 14.0;
            if x + w > r.x + r.w - 60.0 {
                break;
            }
            let b = Rect::new(x, r.y + 4.0, w, r.h - 8.0);
            let h = ui.hit(b);
            if h.hover {
                ui.c.fill(rrect(b.x, b.y, b.w, b.h, 4.0), &solid(ch.row_hover));
            }
            ui.fonts.draw(ui.c, &label, b.x + 7.0, b.y + b.h / 2.0 + 4.0, 11.5, false, ch.text);
            if h.clicked {
                let items: Vec<MenuItem> = choices.iter().map(|(v, n)| MenuItem::new(&format!("agentopt:{id}:{v}"), n, "")).collect();
                ui.context_menu((b.x, b.y + b.h), &items);
            }
            x += w + 4.0;
        }
        for a in ui.menu_actions().to_vec() {
            if let Some(rest) = a.strip_prefix("agentopt:") {
                if let Some((id, v)) = rest.split_once(':') {
                    changed = Some((id.to_string(), v.to_string()));
                }
            }
        }
        if usage.1 > 0 {
            let t = format!("{}k/{}k", usage.0 / 1000, usage.1 / 1000);
            let w = ui.fonts.measure(&t, 10.5, false);
            ui.fonts.draw(ui.c, &t, r.x + r.w - PAD - w, r.y + r.h / 2.0 + 4.0, 10.5, false, ch.dim);
            ui.tooltip(Rect::new(r.x + r.w - PAD - w, r.y, w, r.h), &tr!("O contexto usado da conversa"));
        }
        if let (Some((id, v)), Some(s)) = (changed, session) {
            let c = self.agent.conn.as_mut().unwrap();
            if id == "__mode" {
                c.agent.set_mode(&s, &v);
                if let Some(m) = &mut c.modes {
                    m.current = v.clone();
                }
            } else {
                c.agent.set_config(&s, &id, json!(v));
                if let Some(o) = c.config.iter_mut().find(|o| o.id == id) {
                    o.current = v.clone();
                }
            }
            // Remembered for the next conversations.
            self.s.agent_options.retain(|(k, _)| *k != id);
            self.s.agent_options.push((id, v));
            let _ = self.s.save();
        }
    }

    fn agent_history(&mut self, ui: &mut Ui, r: Rect, ch: Chrome, list: &[SessionInfo]) -> bool {
        let old = Self::clip(ui, r);
        let mut y = r.y + 8.0;
        ui.fonts.draw(ui.c, &tr!("Conversas anteriores"), r.x + PAD, y + 12.0, 12.0, true, ch.text);
        y += 26.0;
        let mut keep = true;
        if list.is_empty() {
            ui.fonts.draw(ui.c, &tr!("Nenhuma ainda (ou o agente não guarda as conversas)."), r.x + PAD, y + 12.0, 11.5, false, ch.dim);
        }
        for s in list {
            if y > r.y + r.h {
                break;
            }
            let row = Rect::new(r.x + 4.0, y, r.w - 8.0, 40.0);
            let h = ui.hit(row);
            if h.hover {
                ui.c.fill(rrect(row.x, row.y, row.w, row.h, 5.0), &solid(ch.row_hover));
            }
            let title = s.title.clone().unwrap_or_else(|| s.id.chars().take(8).collect());
            let t = ui.fonts.ellipsize(&title, 12.0, false, row.w - 16.0);
            ui.fonts.draw(ui.c, &t, row.x + 8.0, row.y + 16.0, 12.0, false, ch.text);
            if let Some(u) = &s.updated {
                let u: String = u.replace('T', " ").chars().take(16).collect();
                ui.fonts.draw(ui.c, &u, row.x + 8.0, row.y + 32.0, 10.5, false, ch.dim);
            }
            if h.clicked {
                keep = false;
                self.agent.items.clear();
                let mcp = self.mcp_servers();
                if let Some(c) = &mut self.agent.conn {
                    c.busy = true;
                    c.title = s.title.clone().unwrap_or_default();
                    c.session = None;
                    c.agent.load_session(&s.id, &s.cwd, mcp);
                }
            }
            y += 42.0;
        }
        ui.c.set_clip(old);
        keep
    }

    /// The layout of an entry at a width (only when it changed).
    fn agent_layout(&mut self, fonts: &Fonts, k: usize, w: f32) {
        let wq = w.round() as u32;
        let it = &self.agent.items[k];
        if it.lay.as_ref().is_some_and(|l| l.0 == it.ver && l.1 == wq) {
            return;
        }
        let lh = (PX * 1.45).round();
        let mono_px = (self.font_size * 0.88).max(11.0);
        let mlh = (mono_px * 1.4).round();
        let mut out: Vec<VLine> = Vec::new();
        
        let mono = &self.mono;
        let mut blocks = Vec::new();
        let prose = |out: &mut Vec<VLine>, text: &str, style: Style, ind: f32| {
            let px = if style == Style::Heading { PX + 1.0 } else { PX };
            for part in super::ide::wrap(fonts, text, px, w - 2.0 * PAD - ind) {
                out.push(VLine { text: part, style, h: lh, block: None, first_of_block: false });
            }
        };
        let code = |out: &mut Vec<VLine>, text: &str, style: Style, block: Option<usize>, first: bool| {
            // Code is cut at the width (no wrap), as in the editor.
            let max = ((w - 2.0 * PAD - 12.0) / mono.measure("m", mono_px, false).max(1.0)) as usize;
            let t: String = if text.chars().count() > max { text.chars().take(max.saturating_sub(1)).chain(std::iter::once('…')).collect() } else { text.to_string() };
            out.push(VLine { text: t, style, h: mlh, block, first_of_block: first });
        };
        let gap = |out: &mut Vec<VLine>, h: f32| out.push(VLine { text: String::new(), style: Style::Gap, h, block: None, first_of_block: false });
        match &it.e {
            Entry::User(t) => {
                gap(&mut out, 6.0);
                for l in t.lines() {
                    prose(&mut out, l, Style::User, 10.0);
                }
                gap(&mut out, 10.0);
            }
            Entry::Text { who: Who::Thought, text, open } => {
                out.push(VLine { text: format!("{} {}", if *open { "▾" } else { "▸" }, tr!("Pensamento")), style: Style::Head, h: lh, block: None, first_of_block: false });
                if *open {
                    for l in text.lines() {
                        prose(&mut out, l, Style::Dim, 12.0);
                    }
                }
                gap(&mut out, 4.0);
            }
            Entry::Text { text, .. } => {
                let mut prev_block = None;
                for (l, style, b) in md(text, &mut blocks) {
                    if style == Style::Code {
                        code(&mut out, &l, Style::Code, b, b.is_some() && b != prev_block);
                    } else if l.is_empty() {
                        gap(&mut out, lh * 0.5);
                    } else {
                        prose(&mut out, &l, style, 0.0);
                    }
                    prev_block = b;
                }
                gap(&mut out, 6.0);
            }
            Entry::Tool { call, open } => {
                let icon = match call.status.as_str() {
                    "completed" => "✓",
                    "failed" => "✗",
                    "in_progress" => "◌",
                    _ => "·",
                };
                let title = if call.title.is_empty() { call.kind.clone() } else { call.title.replace(['\n', '\r', '\t'], " ") };
                out.push(VLine { text: format!("{} {icon} {title}", if *open { "▾" } else { "▸" }), style: Style::Head, h: lh, block: None, first_of_block: false });
                if *open {
                    tool_lines(&call.content, &self.agent.terms, &mut |t, s| code(&mut out, t, s, None, false));
                }
                gap(&mut out, 2.0);
            }
            Entry::Plan(p) => {
                out.push(VLine { text: tr!("Plano").to_string(), style: Style::Heading, h: lh, block: None, first_of_block: false });
                for e in p {
                    let mark = match e.status.as_str() {
                        "completed" => "☑",
                        "in_progress" => "◐",
                        _ => "☐",
                    };
                    prose(&mut out, &format!("{mark} {}", e.content), if e.status == "completed" { Style::Dim } else { Style::Prose }, 4.0);
                }
                gap(&mut out, 6.0);
            }
            Entry::Ask { tool, chosen, options, .. } => {
                gap(&mut out, 4.0);
                let title = if tool.title.is_empty() { tr!("O agente pede licença").to_string() } else { tool.title.clone() };
                prose(&mut out, &format!("🔒 {title}"), Style::Heading, 0.0);
                if let Some(cmd) = tool.raw_input["command"].as_str() {
                    code(&mut out, &format!("$ {cmd}"), Style::Code, None, false);
                }
                tool_lines(&tool.content, &self.agent.terms, &mut |t, s| code(&mut out, t, s, None, false));
                match chosen {
                    None => out.push(VLine { text: String::new(), style: Style::Buttons, h: 32.0, block: None, first_of_block: false }),
                    Some(c) if c.is_empty() => prose(&mut out, &tr!("Cancelado."), Style::Dim, 0.0),
                    Some(c) => {
                        let n = options.iter().find(|o| o.id == *c).map(|o| o.name.clone()).unwrap_or_else(|| c.clone());
                        prose(&mut out, &format!("→ {n}"), Style::Dim, 0.0);
                    }
                }
                gap(&mut out, 8.0);
            }
            Entry::Note(t) => {
                prose(&mut out, t, Style::Dim, 0.0);
                gap(&mut out, 6.0);
            }
        }
        let ver = it.ver;
        self.agent.items[k].lay = Some((ver, wq, out));
        self.agent.items[k].blocks = blocks;
    }

    fn agent_conversation(&mut self, ui: &mut Ui, r: Rect, ch: Chrome, dark: bool) {
        let w = r.w;
        for k in 0..self.agent.items.len() {
            self.agent_layout(ui.fonts, k, w);
        }
        let total: f32 = self.agent.items.iter().map(|i| i.height()).sum::<f32>() + 12.0;
        let max = (total - r.h).max(0.0);
        let wheel = ui.scroll_in(r);
        if wheel != 0.0 {
            self.agent.scroll = (self.agent.scroll - wheel).clamp(0.0, max);
            self.agent.bottom = self.agent.scroll >= max - 2.0;
        }
        if self.agent.bottom {
            self.agent.scroll = max;
        }
        self.agent.scroll = self.agent.scroll.clamp(0.0, max);
        let old = Self::clip(ui, r);
        if self.agent.items.is_empty() {
            let msg = match (&self.agent.error, &self.agent.conn) {
                (Some(e), _) => e.clone(),
                (None, Some(c)) if !c.ready => tr!("Iniciando o {}…", c.name).to_string(),
                _ => tr!("Pergunte sobre o projeto, peça uma mudança ou um teste. @ menciona um arquivo, a seleção, os problemas ou o terminal; / mostra os comandos.").to_string(),
            };
            let mut y = r.y + 20.0;
            for l in super::ide::wrap(&ui.fonts, &msg, 12.0, r.w - 2.0 * PAD) {
                ui.fonts.draw(ui.c, &l, r.x + PAD, y + 12.0, 12.0, false, ch.dim);
                y += 18.0;
            }
        }
        let mono_px = (self.font_size * 0.88).max(11.0);
        let code_bg = if dark { rgba(28, 29, 32, 255) } else { rgba(232, 234, 238, 255) };
        let user_bg = if dark { rgba(52, 56, 64, 255) } else { rgba(226, 232, 242, 255) };
        let (add_c, rem_c) = if dark { (rgba(120, 200, 130, 255), rgba(235, 120, 120, 255)) } else { (rgba(30, 130, 50, 255), rgba(180, 40, 40, 255)) };
        let mut y = r.y + 6.0 - self.agent.scroll;
        let mut toggle: Option<usize> = None;
        let mut permit: Option<(usize, String)> = None;
        let mut copy: Option<String> = None;
        let mut insert: Option<String> = None;
        for k in 0..self.agent.items.len() {
            let h = self.agent.items[k].height();
            if y + h < r.y || y > r.y + r.h {
                y += h;
                continue;
            }
            let item_top = y;
            let lines = self.agent.items[k].lay.as_ref().map(|l| l.2.clone()).unwrap_or_default();
            // The background of the user's message.
            if matches!(self.agent.items[k].e, Entry::User(_)) {
                let body: f32 = lines.iter().filter(|l| l.style == Style::User).map(|l| l.h).sum();
                ui.c.fill(rrect(r.x + PAD - 4.0, y + 6.0 - 4.0, r.w - 2.0 * PAD + 8.0, body + 8.0, 6.0), &solid(user_bg));
            }
            for l in &lines {
                let base = y + l.h / 2.0 + 4.5;
                match l.style {
                    Style::Gap => {}
                    Style::Prose | Style::User => ui.fonts.draw(ui.c, &l.text, r.x + PAD + if l.style == Style::User { 6.0 } else { 0.0 }, base, PX, false, ch.text),
                    Style::Heading => ui.fonts.draw(ui.c, &l.text, r.x + PAD, base, PX + 1.0, true, ch.text),
                    Style::Dim => ui.fonts.draw(ui.c, &l.text, r.x + PAD + 8.0, base, PX - 1.0, false, ch.dim),
                    Style::Head => {
                        let row = Rect::new(r.x + PAD - 4.0, y, r.w - 2.0 * PAD + 8.0, l.h);
                        let hit = ui.hit(row);
                        if hit.hover {
                            ui.c.fill(rrect(row.x, row.y, row.w, row.h, 4.0), &solid(ch.row_hover));
                        }
                        let t = ui.fonts.ellipsize(&l.text, PX - 0.5, false, row.w - 8.0);
                        ui.fonts.draw(ui.c, &t, r.x + PAD, base, PX - 0.5, false, ch.dim);
                        if hit.clicked {
                            toggle = Some(k);
                        }
                    }
                    Style::Code | Style::Added | Style::Removed => {
                        ui.c.fill_rect(r.x + PAD - 4.0, y, r.w - 2.0 * PAD + 8.0, l.h, &solid(code_bg));
                        let col = match l.style {
                            Style::Added => add_c,
                            Style::Removed => rem_c,
                            _ => ch.text,
                        };
                        self.mono.draw(ui.c, &l.text, r.x + PAD + 2.0, base, mono_px, false, col);
                        // Copiar and Inserir at the top of a code block, under the mouse.
                        if l.first_of_block {
                            if let Some(b) = l.block {
                                let block_r = Rect::new(r.x, y, r.w, l.h * 3.0);
                                if ui.hit(block_r).hover {
                                    let mut bx = r.x + r.w - PAD;
                                    for (j, label) in [tr!("Inserir").to_string(), tr!("Copiar").to_string()].iter().enumerate() {
                                        let bw = ui.fonts.measure(label, 10.5, false) + 12.0;
                                        bx -= bw + 4.0;
                                        let br = Rect::new(bx, y + 1.0, bw, l.h - 2.0);
                                        let hh = ui.hit(br);
                                        ui.c.fill(rrect(br.x, br.y, br.w, br.h, 3.0), &solid(if hh.hover { ch.row_sel } else { ch.row_hover }));
                                        ui.fonts.draw(ui.c, label, br.x + 6.0, br.y + br.h / 2.0 + 3.5, 10.5, false, ch.text);
                                        if hh.clicked {
                                            let text = self.agent.items[k].blocks.get(b).cloned().unwrap_or_default();
                                            if j == 0 {
                                                insert = Some(text);
                                            } else {
                                                copy = Some(text);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Style::Buttons => {
                        if let Entry::Ask { options, .. } = &self.agent.items[k].e {
                            let mut bx = r.x + PAD;
                            for o in options {
                                let bw = ui.fonts.measure(&o.name, 11.5, false) + 18.0;
                                if bx + bw > r.x + r.w - PAD {
                                    break;
                                }
                                let br = Rect::new(bx, y + 4.0, bw, l.h - 8.0);
                                let hh = ui.hit(br);
                                let allow = o.kind.starts_with("allow");
                                if allow {
                                    ui.c.fill(rrect(br.x, br.y, br.w, br.h, 5.0), &solid(if hh.hover { ch.accent } else { fade(ch.accent, 0.85) }));
                                } else {
                                    ui.c.fill(rrect(br.x, br.y, br.w, br.h, 5.0), &solid(ch.border));
                                    ui.c.fill(rrect(br.x + 1.0, br.y + 1.0, br.w - 2.0, br.h - 2.0, 4.0), &solid(if hh.hover { ch.side_bg } else { ch.editor_bg }));
                                }
                                let fg = if allow { rgba(255, 255, 255, 255) } else { ch.text };
                                ui.fonts.draw(ui.c, &o.name, br.x + 9.0, br.y + br.h / 2.0 + 4.0, 11.5, false, fg);
                                if hh.clicked {
                                    permit = Some((k, o.id.clone()));
                                }
                                bx += bw + 6.0;
                            }
                        }
                    }
                }
                y += l.h;
            }
            let _ = item_top;
        }
        ui.c.set_clip(old);
        // The scroll bar.
        if max > 0.0 {
            let mut off = self.agent.scroll;
            ui.vscrollbar_in(Rect::new(r.x + r.w - 10.0, r.y, 10.0, r.h), &mut off, total, r.h, 40.0);
            if (off - self.agent.scroll).abs() > 0.5 {
                self.agent.scroll = off;
                self.agent.bottom = off >= max - 2.0;
            }
        }
        if let Some(k) = toggle {
            match &mut self.agent.items[k].e {
                Entry::Tool { open, .. } | Entry::Text { open, .. } => *open = !*open,
                _ => {}
            }
            self.agent.items[k].touch();
            self.agent.bottom = false;
        }
        if let Some((k, opt)) = permit {
            if let Entry::Ask { id, chosen, .. } = &mut self.agent.items[k].e {
                if let Some(c) = &mut self.agent.conn {
                    c.agent.permit(id, Some(&opt));
                }
                *chosen = Some(opt);
            }
            self.agent.items[k].touch();
        }
        if let Some(t) = copy {
            ui.copy(&t);
            self.say(tr!("Copiado.").to_string());
        }
        if let Some(t) = insert {
            if let Some(tab) = self.tabs.get_mut(self.active) {
                tab.doc.paste(&t);
                tab.view.take_focus = true;
            }
        }
    }

    /// The files the agent changed, with Aceitar tudo and Recusar tudo.
    fn agent_changes(&mut self, ui: &mut Ui, r: Rect, ch: Chrome) {
        ui.c.fill_rect(r.x + 1.0, r.y, r.w, 1.0, &solid(ch.border));
        let n = self.agent.log.files.len();
        let base = r.y + 19.0;
        ui.fonts.draw(ui.c, &tr!("Mudanças do agente ({})", n), r.x + PAD, base, 11.5, true, ch.text);
        let mut act: Option<bool> = None;
        let mut x = r.x + r.w - PAD;
        for (accept, label) in [(false, tr!("Recusar tudo").to_string()), (true, tr!("Aceitar tudo").to_string())] {
            let w = ui.fonts.measure(&label, 11.0, false) + 14.0;
            x -= w + 4.0;
            let b = Rect::new(x, r.y + 5.0, w, 20.0);
            let h = ui.hit(b);
            ui.c.fill(rrect(b.x, b.y, b.w, b.h, 4.0), &solid(if h.hover { ch.row_sel } else { ch.row_hover }));
            ui.fonts.draw(ui.c, &label, b.x + 7.0, b.y + 14.0, 11.0, false, ch.text);
            if h.clicked {
                act = Some(accept);
            }
        }
        let mut y = r.y + 30.0;
        let mut open: Option<PathBuf> = None;
        let root = self.agent_root();
        let files: Vec<PathBuf> = self.agent.log.files.iter().take(5).map(|c| c.path.clone()).collect();
        for p in files {
            let row = Rect::new(r.x + 4.0, y, r.w - 8.0, 22.0);
            let h = ui.hit(row);
            if h.hover {
                ui.c.fill(rrect(row.x, row.y, row.w, row.h, 4.0), &solid(ch.row_hover));
            }
            let name = p.strip_prefix(&root).unwrap_or(&p).display().to_string();
            let now = self.agent_now(&p).unwrap_or_default();
            let (a, rm) = self.agent.log.counts(&p, &now);
            let counts = format!("+{a} −{rm}");
            let cw = ui.fonts.measure(&counts, 11.0, false);
            let t = ui.fonts.ellipsize(&name, 11.5, false, row.w - cw - 30.0);
            super::fileicons::draw(ui, &p, false, false, row.x + 6.0, row.y + 3.0, 16.0);
            ui.fonts.draw(ui.c, &t, row.x + 28.0, row.y + 15.5, 11.5, false, ch.text);
            ui.fonts.draw(ui.c, &counts, row.x + row.w - cw - 8.0, row.y + 15.5, 11.0, false, ch.dim);
            if h.clicked {
                open = Some(p.clone());
            }
            y += 22.0;
        }
        if let Some(p) = open {
            // The first change of the file.
            let now = self.agent_now(&p).unwrap_or_default();
            let line = self.agent.log.hunks(&p, &now).first().map(|h| h.new.start + 1).unwrap_or(1);
            self.open_file(&p, Some((line, None)));
        }
        if let Some(a) = act {
            self.agent_review_all(a);
        }
    }

    /// The message box, with its `@` and `/` lists.
    fn agent_input(&mut self, ui: &mut Ui, r: Rect, ch: Chrome, dark: bool) {
        ui.c.fill_rect(r.x + 1.0, r.y, r.w, 1.0, &solid(ch.border));
        let boxr = Rect::new(r.x + PAD - 4.0, r.y + 8.0, r.w - 2.0 * PAD + 8.0, r.h - 8.0 - 30.0);
        let mut colors = if dark { CodeColors::dark() } else { CodeColors::light() };
        colors.bg = if dark { rgba(30, 31, 34, 255) } else { rgba(255, 255, 255, 255) };
        colors.gutter_bg = colors.bg;
        colors.match_bg = colors.bg;
        colors.current_line = colors.bg;
        ui.sunken(boxr);
        let inner = Rect::new(boxr.x + 2.0, boxr.y + 4.0, boxr.w - 4.0, boxr.h - 8.0);
        let blink = !self.s.cursor_blink || (self.activity.elapsed().as_millis() / BLINK.as_millis()) % 2 == 0;
        // The editor of the kit measures the text by columns: the monospace font.
        let fonts = &self.mono;
        let look = CodeLook {
            font: fonts,
            px: PX,
            line_height: 1.45,
            colors,
            line_numbers: false,
            highlight_line: false,
            show_whitespace: false,
            cursor_on: blink,
            rulers: Vec::new(),
            indent_guides: false,
            wrap: Some(((inner.w - 24.0) / fonts.measure("n", PX, false).max(1.0)) as usize),
            minimap: false,
            sticky_scroll: false,
            folding: false,
            bracket_match: false,
        };
        if std::mem::take(&mut self.agent.focus_input) {
            self.agent.input_view.take_focus = true;
        }
        let picking = self.agent.pick.is_some();
        // Enter sends (Shift+Enter breaks the line); with a list open, it picks.
        let skip = |k: &glove_ui::ui::KeyPress| -> bool { (k.combo == "Return" || k.combo == "KP_Enter") || (picking && (k.combo == "Up" || k.combo == "Down" || k.combo == "Escape" || k.combo == "Tab")) };
        let mut plain = glove_ui::Plain;
        // A scope of its own: its id does not move with what the panel draws before it.
        let (input, view) = (&mut self.agent.input, &mut self.agent.input_view);
        let resp = scoped(ui, "agent-input", |ui| ui.code_view(input, view, &look, &mut plain, &skip, inner));
        self.agent.has_focus = resp.focused;
        if resp.focused {
            // The popups of the editor close (the keys are here now).
            self.ide.completion = None;
        }
        let empty = self.agent.input.is_empty();
        if empty {
            let hint = tr!("Escreva para o Claude (Enter envia, Shift+Enter quebra a linha)");
            let t = ui.fonts.ellipsize(&hint, PX - 1.0, false, inner.w - 16.0);
            ui.fonts.draw(ui.c, &t, inner.x + 6.0, inner.y + 14.0, PX - 1.0, false, ch.dim);
        }
        let mut send = false;
        if resp.focused {
            for k in ui.keys().to_vec() {
                match k.combo.as_str() {
                    "Return" | "KP_Enter" if self.agent.pick.is_some() => self.agent_pick_accept(),
                    "Return" | "KP_Enter" => send = true,
                    "Shift+Return" => {
                        self.agent.input.insert("\n");
                    }
                    "Escape" if self.agent.pick.is_some() => self.agent.pick = None,
                    "Up" => {
                        if let Some(p) = &mut self.agent.pick {
                            p.sel = p.sel.saturating_sub(1);
                        }
                    }
                    "Down" => {
                        if let Some(p) = &mut self.agent.pick {
                            p.sel = (p.sel + 1).min(p.items.len().saturating_sub(1));
                        }
                    }
                    "Tab" if self.agent.pick.is_some() => self.agent_pick_accept(),
                    _ => {}
                }
            }
            // A picture pasted (a file of a picture, from the Files).
            if resp.changed {
                self.agent_pick_follow();
            }
        }
        // The bottom row: what is attached, the send or stop button.
        let busy = self.agent.conn.as_ref().is_some_and(|c| c.busy);
        let by = r.y + r.h - 28.0;
        let mut x = r.x + PAD;
        // Seguir o agente.
        let follow = tr!("Seguir");
        let fw = ui.fonts.measure(&follow, 11.0, false) + 22.0;
        let fr = Rect::new(x - 4.0, by + 3.0, fw, 22.0);
        let fh = ui.hit(fr);
        if fh.hover || self.agent.follow {
            ui.c.fill(rrect(fr.x, fr.y, fr.w, fr.h, 4.0), &solid(if self.agent.follow { ch.row_sel } else { ch.row_hover }));
        }
        ui.fonts.draw(ui.c, &format!("{} {follow}", if self.agent.follow { "◉" } else { "○" }), fr.x + 6.0, fr.y + 15.0, 11.0, false, ch.text);
        ui.tooltip(fr, &tr!("Seguir o agente: o arquivo em que ele mexe abre no editor"));
        if fh.clicked {
            self.agent.follow = !self.agent.follow;
        }
        x += fw + 4.0;
        for (name, _, _) in &self.agent.attach {
            let t = format!("🖼 {name}");
            ui.fonts.draw(ui.c, &t, x, by + 18.0, 11.0, false, ch.dim);
            x += ui.fonts.measure(&t, 11.0, false) + 8.0;
        }
        let label = if busy { tr!("Parar").to_string() } else { tr!("Enviar").to_string() };
        let bw = ui.fonts.measure(&label, 12.0, false) + 22.0;
        let b = Rect::new(r.x + r.w - PAD - bw, by + 2.0, bw, 24.0);
        let h = ui.hit(b);
        let c = if busy { rgba(190, 60, 60, 255) } else { ch.accent };
        ui.c.fill(rrect(b.x, b.y, b.w, b.h, 5.0), &solid(if h.hover { c } else { fade(c, 0.84) }));
        ui.fonts.draw(ui.c, &label, b.x + 11.0, b.y + 16.5, 12.0, false, rgba(255, 255, 255, 255));
        if h.clicked {
            if busy {
                self.agent_cancel();
            } else {
                send = true;
            }
        }
        if send && !busy {
            self.agent_send_or_command(ui);
        } else if send && busy {
            // Written while it works: goes when it ends (the Claude Code queues it).
            self.agent_send_or_command(ui);
        }
        // The list of the `@` or the `/`, over the box.
        if self.agent.pick.is_some() {
            self.agent_pick_ui(ui, boxr, ch);
        }
        // Pictures pasted as files.
        if let Some(t) = ui.take_paste() {
            self.agent_paste_files(&t);
        }
    }

    fn agent_send_or_command(&mut self, ui: &mut Ui) {
        let t = self.agent.input.text();
        let t = t.trim();
        // The login, here and in the terminal.
        if t == "/login" {
            self.agent.input = CodeDoc::new("");
            self.agent.push(Entry::Note(tr!("O login abre no terminal: siga o que ele pede, depois volte e escreva de novo.").to_string()));
            let dir = self.agent_root();
            let claude = crate::core::claudep::claude_program().map(|p| p.display().to_string()).unwrap_or_else(|| "claude".into());
            self.run_in_terminal(ui, &dir, &format!("{claude} /login"));
            return;
        }
        self.agent_send();
    }

    fn agent_paste_files(&mut self, t: &str) {
        for l in t.lines() {
            let p = crate::core::lsp::path_of(l.trim()).unwrap_or_else(|| PathBuf::from(l.trim()));
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            let mime = match ext.as_str() {
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "gif" => "image/gif",
                "webp" => "image/webp",
                _ => continue,
            };
            if let Ok(bytes) = std::fs::read(&p) {
                use base64::Engine;
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.agent.attach.push((name, mime.into(), base64::engine::general_purpose::STANDARD.encode(bytes)));
            }
        }
    }

    // ------------------------------------------------------------------
    // The `@` and the `/`
    // ------------------------------------------------------------------

    /// After a change of the box: a list opens at an `@` (or a `/` at the start), and follows
    /// what is typed after it.
    fn agent_pick_follow(&mut self) {
        let doc = &self.agent.input;
        let head = doc.primary_sel().head;
        let text: Vec<char> = doc.text().chars().collect();
        let mut start = head;
        while start > 0 && !text[start - 1].is_whitespace() && text[start - 1] != '@' {
            start -= 1;
        }
        let at = start.checked_sub(1).filter(|&a| text.get(a) == Some(&'@'));
        let slash = (start == 0 || text[..start].iter().all(|c| c.is_whitespace())) && text.get(start) == Some(&'/');
        let kind = if at.is_some() { '@' } else if slash { '/' } else { ' ' };
        if kind == ' ' {
            self.agent.pick = None;
            return;
        }
        let from = at.unwrap_or(start);
        let query: String = text[from + 1..head].iter().collect();
        if query.contains(char::is_whitespace) {
            self.agent.pick = None;
            return;
        }
        if kind == '@' {
            if let Some(root) = self.root.clone() {
                if self.agent.files_cache.as_ref().is_none_or(|c| c.0 != root || c.1.elapsed() > Duration::from_secs(20)) {
                    let mut files: Vec<PathBuf> = crate::core::project::files(&root, 20000).into_iter().map(|f| root.join(f)).collect();
                    let mut dirs: Vec<PathBuf> = files.iter().filter_map(|f| f.parent().map(Path::to_path_buf)).filter(|d| d.starts_with(&root) && *d != root).collect();
                    dirs.sort();
                    dirs.dedup();
                    files.extend(dirs);
                    self.agent.files_cache = Some((root, Instant::now(), files));
                }
            }
        }
        let items = if kind == '@' { self.agent_mention_items(&query) } else { self.agent_command_items(&query) };
        let sel = self.agent.pick.as_ref().filter(|p| p.query == query).map(|p| p.sel).unwrap_or(0);
        self.agent.pick = if items.is_empty() { None } else { Some(Pick { kind, at: from, items, sel, query }) };
    }

    fn agent_command_items(&self, q: &str) -> Vec<(String, String, Value)> {
        let mut v: Vec<(String, String, Value)> = self.agent.conn.as_ref().map(|c| c.commands.iter().filter(|c| c.name.starts_with(q)).map(|c| (format!("/{}", c.name), c.description.clone(), Value::Null)).collect()).unwrap_or_default();
        if "login".starts_with(q) && !v.iter().any(|x| x.0 == "/login") {
            v.push(("/login".into(), tr!("Entrar na conta do Claude").to_string(), Value::Null));
        }
        v.truncate(30);
        v
    }

    /// What `@` can mention: the selection, the problems, the terminal, the last test, the
    /// symbols of the file, and the files and folders of the project.
    fn agent_mention_items(&self, q: &str) -> Vec<(String, String, Value)> {
        let ql = q.to_lowercase();
        let mut v = Vec::new();
        let fits = |s: &str| ql.is_empty() || s.to_lowercase().contains(&ql);
        if let Some(t) = self.tabs.get(self.active) {
            let s = t.doc.primary_sel();
            if !s.is_empty() && fits(&tr!("seleção")) {
                let text: String = t.doc.rope().slice(s.start()..s.end()).to_string();
                let name = t.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let (l0, l1) = (t.doc.line_of(s.start()) + 1, t.doc.line_of(s.end()) + 1);
                let label = format!("@{name}:{l0}-{l1}");
                let uri = t.path.as_ref().map(|p| format!("file://{}#L{l0}-{l1}", p.display())).unwrap_or_default();
                v.push((label, tr!("a seleção").to_string(), json!({ "type": "resource", "resource": { "uri": uri, "mimeType": "text/plain", "text": text } })));
            }
        }
        if fits(&tr!("problemas")) {
            let mut text = String::new();
            for (p, ds) in &self.ide.diags {
                for d in ds.iter().take(50) {
                    text.push_str(&format!("{}:{}:{}: {}\n", p.display(), d.start.0 + 1, d.start.1 + 1, d.message.lines().next().unwrap_or("")));
                }
            }
            if !text.is_empty() {
                v.push((tr!("@problemas").to_string(), tr!("os erros e avisos do projeto").to_string(), json!({ "type": "resource", "resource": { "uri": "glove-code://problems", "mimeType": "text/plain", "text": text } })));
            }
        }
        if let Some(s) = self.terms.get(self.term_cur) {
            if fits(&tr!("terminal")) {
                v.push((tr!("@terminal").to_string(), tr!("o que o terminal mostra").to_string(), json!({ "type": "resource", "resource": { "uri": "glove-code://terminal", "mimeType": "text/plain", "text": s.recent_text(200) } })));
            }
        }
        if let Some(fd) = self.run_term {
            if let Some(s) = self.terms.iter().find(|s| s.fd() == fd) {
                if fits(&tr!("teste")) {
                    v.push((tr!("@teste").to_string(), tr!("a saída da última execução ou teste").to_string(), json!({ "type": "resource", "resource": { "uri": "glove-code://last-run", "mimeType": "text/plain", "text": s.recent_text(300) } })));
                }
            }
        }
        // The symbols of the file (from the outline the server gave).
        let tab_key = self.tabs.get(self.active).map(|t| format!("doc:{}:", t.id)).unwrap_or_default();
        let syms: Vec<(String, usize)> = if !tab_key.is_empty() && self.ide.symbols_have.starts_with(&tab_key) { self.ide.symbols.iter().map(|s| (s.name.clone(), s.start.0 as usize)).collect() } else { Vec::new() };
        for (name, line) in syms.into_iter().filter(|(n, _)| !ql.is_empty() && n.to_lowercase().contains(&ql)).take(8) {
            if let Some(p) = self.tabs.get(self.active).and_then(|t| t.path.clone()) {
                let label = format!("@{name}");
                v.push((label, format!("{}:{}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), line + 1), json!({ "type": "resource_link", "name": name, "uri": format!("file://{}#L{}", p.display(), line + 1) })));
            }
        }
        // The files and folders of the project.
        if let Some(root) = &self.root {
            let mut n = 0;
            let files = self.agent.files_cache.as_ref().filter(|c| c.0 == *root).map(|c| c.2.clone()).unwrap_or_default();
            for p in files {
                let rel = p.strip_prefix(root).unwrap_or(&p).display().to_string();
                if !ql.is_empty() && !rel.to_lowercase().contains(&ql) {
                    continue;
                }
                let is_dir = p.is_dir();
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                v.push((format!("@{rel}"), if is_dir { tr!("pasta").to_string() } else { String::new() }, json!({ "type": "resource_link", "name": name, "uri": format!("file://{}", p.display()), "mimeType": if is_dir { "inode/directory" } else { "text/plain" } })));
                n += 1;
                if n >= 40 {
                    break;
                }
            }
        }
        v
    }

    fn agent_pick_accept(&mut self) {
        let Some(p) = self.agent.pick.take() else { return };
        let Some((label, _, block)) = p.items.get(p.sel).cloned() else { return };
        let head = self.agent.input.primary_sel().head;
        let text: String = self.agent.input.text();
        let chars: Vec<char> = text.chars().collect();
        let mut out: String = chars[..p.at].iter().collect();
        out.push_str(&label);
        out.push(' ');
        let rest: String = chars[head..].iter().collect();
        let cursor = out.chars().count();
        out.push_str(&rest);
        self.agent.input = CodeDoc::new(&out);
        self.agent.input.set_cursor(cursor, false);
        self.agent.focus_input = true;
        if p.kind == '@' {
            self.agent.mentions.push((label, block));
        }
    }

    fn agent_pick_ui(&mut self, ui: &mut Ui, boxr: Rect, ch: Chrome) {
        let Some(p) = &self.agent.pick else { return };
        let n = p.items.len().min(10);
        let row_h = 24.0;
        let h = n as f32 * row_h + 8.0;
        let r = Rect::new(boxr.x, boxr.y - h - 4.0, boxr.w, h);
        ui.c.fill(rrect(r.x, r.y, r.w, r.h, 6.0), &solid(ch.border));
        ui.c.fill(rrect(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0, 6.0), &solid(ch.editor_bg));
        let first = p.sel.saturating_sub(n.saturating_sub(1));
        let mut clicked = None;
        for (j, (label, hint, _)) in p.items.iter().enumerate().skip(first).take(n) {
            let y = r.y + 4.0 + (j - first) as f32 * row_h;
            let row = Rect::new(r.x + 4.0, y, r.w - 8.0, row_h);
            let hh = ui.hit(row);
            if j == p.sel || hh.hover {
                ui.c.fill(rrect(row.x, row.y, row.w, row.h, 4.0), &solid(if j == p.sel { ch.row_sel } else { ch.row_hover }));
            }
            let hw = if hint.is_empty() { 0.0 } else { ui.fonts.measure(hint, 11.0, false).min(row.w * 0.45) };
            let t = ui.fonts.ellipsize(label, 12.0, false, row.w - hw - 20.0);
            ui.fonts.draw(ui.c, &t, row.x + 8.0, y + 16.0, 12.0, false, ch.text);
            if !hint.is_empty() {
                let ht = ui.fonts.ellipsize(hint, 11.0, false, hw);
                ui.fonts.draw(ui.c, &ht, row.x + row.w - hw - 6.0, y + 16.0, 11.0, false, ch.dim);
            }
            if hh.clicked {
                clicked = Some(j);
            }
        }
        ui.reserve(r);
        if let Some(j) = clicked {
            if let Some(p) = &mut self.agent.pick {
                p.sel = j;
            }
            self.agent_pick_accept();
        }
    }

    // ------------------------------------------------------------------
    // The MCP server of the editor
    // ------------------------------------------------------------------

    fn mcp_listen(&mut self) {
        if self.agent.mcp.is_some() {
            return;
        }
        let p = crate::core::mcp::socket_path();
        let _ = std::fs::remove_file(&p);
        if let Ok(l) = std::os::unix::net::UnixListener::bind(&p) {
            let _ = l.set_nonblocking(true);
            self.agent.mcp = Some(l);
        }
    }

    /// The questions of the MCP server (the agent's tools), answered from what the editor has.
    pub(super) fn mcp_poll(&mut self, ui: &mut Ui) {
        use std::io::{Read, Write};
        let Some(l) = &self.agent.mcp else { return };
        while let Ok((c, _)) = l.accept() {
            let _ = c.set_nonblocking(true);
            self.agent.mcp_conns.push((c, Vec::new()));
        }
        let mut asks = Vec::new();
        self.agent.mcp_conns.retain_mut(|(c, buf)| {
            let mut b = [0u8; 4096];
            loop {
                match c.read(&mut b) {
                    Ok(0) => return false,
                    Ok(n) => buf.extend_from_slice(&b[..n]),
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(_) => return false,
                }
            }
            true
        });
        for (k, (_, buf)) in self.agent.mcp_conns.iter_mut().enumerate() {
            while let Some(n) = buf.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = buf.drain(..=n).collect();
                if let Ok(v) = serde_json::from_slice::<Value>(&line) {
                    asks.push((k, v));
                }
            }
        }
        for (k, v) in asks {
            let (text, error) = self.mcp_tool(ui, v["tool"].as_str().unwrap_or(""), &v["args"]);
            if let Some((c, _)) = self.agent.mcp_conns.get_mut(k) {
                let _ = c.set_nonblocking(false);
                let _ = writeln!(c, "{}", json!({ "text": text, "error": error }));
                let _ = c.set_nonblocking(true);
            }
        }
        if !self.agent.mcp_conns.is_empty() {
            ui.wake_after(Duration::from_millis(100));
        }
    }

    fn mcp_tool(&mut self, _ui: &mut Ui, tool: &str, args: &Value) -> (String, bool) {
        match tool {
            "diagnostics" => {
                let only = args["path"].as_str().map(PathBuf::from);
                let mut out = String::new();
                let mut paths: Vec<&PathBuf> = self.ide.diags.keys().filter(|p| only.as_ref().is_none_or(|o| o == *p)).collect();
                paths.sort();
                for p in paths {
                    for d in &self.ide.diags[p] {
                        let sev = format!("{:?}", d.severity).to_lowercase();
                        out.push_str(&format!("{}:{}:{}: {sev}: {}\n", p.display(), d.start.0 + 1, d.start.1 + 1, d.message.replace('\n', " ")));
                    }
                }
                if out.is_empty() {
                    out = "No problems.".into();
                }
                (out, false)
            }
            "open_files" => {
                let mut out = String::new();
                for (i, t) in self.tabs.iter().enumerate() {
                    let name = t.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "(untitled)".into());
                    out.push_str(&format!("{name}{}{}\n", if i == self.active { " [active]" } else { "" }, if t.doc.modified() { " [unsaved]" } else { "" }));
                }
                (if out.is_empty() { "No files open.".into() } else { out }, false)
            }
            "selection" => match self.tabs.get(self.active) {
                Some(t) => {
                    let s = t.doc.primary_sel();
                    let name = t.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "(untitled)".into());
                    let text: String = t.doc.rope().slice(s.start()..s.end()).to_string();
                    (format!("{name}\ncursor line {}\nselection lines {}-{}:\n{text}", t.doc.line_of(s.head) + 1, t.doc.line_of(s.start()) + 1, t.doc.line_of(s.end()) + 1), false)
                }
                None => ("No file open.".into(), false),
            },
            "symbols" => {
                let key = self.tabs.get(self.active).map(|t| format!("doc:{}:", t.id)).unwrap_or_default();
                if key.is_empty() || !self.ide.symbols_have.starts_with(&key) {
                    self.want_symbols(false, "");
                    return ("The symbols are not ready yet (the language server was asked); try again.".into(), false);
                }
                let out: String = self.ide.symbols.iter().map(|s| format!("{}{} (line {})\n", "  ".repeat(s.depth), s.name, s.start.0 + 1)).collect();
                (out, false)
            }
            "terminal_output" => {
                let n = args["lines"].as_u64().unwrap_or(200).min(2000) as usize;
                let s = self.run_term.and_then(|fd| self.terms.iter().find(|s| s.fd() == fd)).or_else(|| self.terms.get(self.term_cur));
                match s {
                    Some(s) => (s.recent_text(n), false),
                    None => ("No terminal open.".into(), false),
                }
            }
            "open_at" => {
                let Some(p) = args["path"].as_str() else { return ("path is missing".into(), true) };
                let line = args["line"].as_u64().map(|l| l.max(1) as usize);
                if self.open_file(Path::new(p), line.map(|l| (l, None))) {
                    ("Opened.".into(), false)
                } else {
                    ("Could not open it.".into(), true)
                }
            }
            _ => (format!("unknown tool {tool}"), true),
        }
    }

    // ------------------------------------------------------------------
    // The assistant on the selection (Ctrl+I)
    // ------------------------------------------------------------------

    pub(super) fn inline_open(&mut self) {
        let Some(t) = self.tabs.get(self.active) else { return };
        let Some(path) = t.path.clone() else {
            self.say(tr!("Salve o arquivo antes de pedir ao Claude.").to_string());
            return;
        };
        let s = t.doc.primary_sel();
        let (from, to) = if s.is_empty() {
            let l = t.doc.line_of(s.head);
            (t.doc.line_start(l), t.doc.line_end(l))
        } else {
            (s.start(), s.end())
        };
        self.agent.inline = Some(Inline { tab: t.id, path, from, to, ask: String::new(), sent: false, done: false, note: String::new() });
        self.agent_start();
    }

    fn inline_send(&mut self) {
        let Some(il) = &mut self.agent.inline else { return };
        if il.ask.trim().is_empty() {
            return;
        }
        il.sent = true;
        il.note = tr!("O Claude está mudando…").to_string();
        let root = self.agent_root();
        let mcp = self.mcp_servers();
        if self.agent.conn.as_ref().is_none_or(|c| c.agent.exited) {
            self.agent_start();
        }
        if let Some(c) = &mut self.agent.conn {
            c.inline = Some("…".into());
            c.agent.new_session(&root, mcp);
        }
    }

    fn inline_session_ready(&mut self, id: String) {
        let Some(il) = &self.agent.inline else { return };
        let Some(i) = self.tab_index(il.tab) else { return };
        let (ask, path, from, to) = (il.ask.clone(), il.path.clone(), il.from, il.to);
        let doc = &self.tabs[i].doc;
        let (l0, l1) = (doc.line_of(from) + 1, doc.line_of(to) + 1);
        let sel: String = doc.rope().slice(from.min(doc.len())..to.min(doc.len())).to_string();
        // Saved first: the agent edits the file on the disk.
        if doc.modified() {
            self.save(i);
        }
        let prompt = format!(
            "{}\n\nArquivo: {}\nLinhas {l0} a {l1}:\n```\n{sel}\n```\n\n{}",
            ask,
            path.display(),
            "Mude só esse trecho do arquivo, editando o arquivo direto (sem rodar comandos e sem explicar). Responda só \"pronto\"."
        );
        if let Some(c) = &mut self.agent.conn {
            c.agent.set_mode(&id, "acceptEdits");
            c.agent.prompt(&id, vec![json!({ "type": "text", "text": prompt })]);
        }
        let before = self.agent_now(&path);
        self.agent.log.track(&path, before.as_deref(), true);
    }

    fn inline_update(&mut self, u: Update) {
        if let Update::ToolUpdate { raw, .. } = &u {
            if raw["status"] == "completed" {
                self.agent_reload_files(false);
            }
        }
    }

    fn inline_ended(&mut self, stop: &str) {
        self.agent_settle_files();
        if let Some(il) = &mut self.agent.inline {
            il.done = true;
            il.note = if stop == "end_turn" { tr!("Enter aceita, Esc descarta.").to_string() } else { tr!("Não deu certo ({}). Esc fecha.", stop).to_string() };
        }
        if let Some(c) = &mut self.agent.conn {
            c.inline = None;
        }
    }

    /// The box of the assistant over the selection; Enter sends, then accepts; Esc discards.
    pub(super) fn inline_ui(&mut self, ui: &mut Ui, editor_r: Rect, resp: &glove_ui::CodeResponse, ch: Chrome) {
        let Some(il) = &self.agent.inline else { return };
        if self.tabs.get(self.active).map(|t| t.id) != Some(il.tab) {
            return;
        }
        let i = self.active;
        // Under the lines it changes (over them when there is no room below).
        let doc = &self.tabs[i].doc;
        let (first, last) = (doc.line_of(il.from.min(doc.len())), doc.line_of(il.to.min(doc.len())));
        let lh = resp.line_h;
        let top = resp.line_y.iter().find(|(l, _)| *l == first).map(|v| v.1);
        let below = resp.line_y.iter().find(|(l, _)| *l == last).map(|v| v.1 + lh).or(top.map(|t| t + lh)).unwrap_or(editor_r.y + 4.0);
        let w = (editor_r.w - 80.0).clamp(280.0, 640.0);
        let y = if below + 44.0 < editor_r.y + editor_r.h { below + 4.0 } else { (top.unwrap_or(below) - 44.0).max(editor_r.y + 2.0) };
        let r = Rect::new(editor_r.x + 50.0, y, w, 36.0);
        ui.c.fill(rrect(r.x, r.y, r.w, r.h, 7.0), &solid(ch.accent));
        ui.c.fill(rrect(r.x + 1.5, r.y + 1.5, r.w - 3.0, r.h - 3.0, 6.0), &solid(ch.editor_bg));
        self.agent.review_rects.push(r);
        let (sent, done, note) = (il.sent, il.done, il.note.clone());
        let mut ask = il.ask.clone();
        let fr = Rect::new(r.x + 8.0, r.y + 6.0, r.w - 16.0, r.h - 12.0);
        if !sent {
            let (_, enter) = scoped(ui, "agent-inline", |ui| ui.text_field_in(fr, &mut ask, true));
            if let Some(il) = &mut self.agent.inline {
                il.ask = ask;
            }
            if enter {
                self.inline_send();
            }
            if let Some(il) = &self.agent.inline {
                if il.ask.is_empty() {
                    ui.fonts.draw(ui.c, &tr!("Peça uma mudança nestas linhas (Enter envia, Esc fecha)"), fr.x + 8.0, fr.y + fr.h / 2.0 + 4.5, 12.0, false, ch.dim);
                }
            }
        } else {
            ui.fonts.draw(ui.c, &format!("✦ {}", note), fr.x + 4.0, fr.y + fr.h / 2.0 + 4.5, 12.0, false, ch.text);
        }
        ui.reserve(r);
        let keys: Vec<String> = ui.keys().iter().map(|k| k.combo.clone()).collect();
        for k in keys {
            match k.as_str() {
                "Escape" => {
                    let path = self.agent.inline.take().map(|il| il.path);
                    if let (Some(p), true) = (path, done) {
                        self.agent_review(&p, None, false);
                    } else if !done {
                        self.agent_cancel_inline();
                    }
                    return;
                }
                "Return" | "KP_Enter" if done => {
                    if let Some(il) = self.agent.inline.take() {
                        self.agent_review(&il.path, None, true);
                    }
                    return;
                }
                _ => {}
            }
        }
    }

    fn agent_cancel_inline(&mut self) {
        if let Some(c) = &mut self.agent.conn {
            if let Some(s) = c.inline.clone().filter(|s| s != "…") {
                c.agent.cancel(&s);
            }
            c.inline = None;
        }
    }
}

fn fade(mut c: Color, a: f32) -> Color {
    c.set_alpha(a);
    c
}

/// The lines of what a tool shows (its text, its diff, the output of its terminal).
fn tool_lines(content: &[ToolContent], terms: &Terms, out: &mut dyn FnMut(&str, Style)) {
    for c in content {
        match c {
            ToolContent::Text(t) => {
                let t = t.trim().trim_start_matches("```").trim_end_matches("```").trim();
                for l in t.lines().take(40) {
                    out(l, Style::Code);
                }
                if t.lines().count() > 40 {
                    out("…", Style::Dim);
                }
            }
            ToolContent::Diff { path, old, new } => {
                out(&path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), Style::Dim);
                let old = old.clone().unwrap_or_default();
                let (a, b) = (crate::core::diff::lines(&old), crate::core::diff::lines(new));
                let mut n = 0;
                for h in crate::core::diff::diff_lines(&a, &b) {
                    for l in &a[h.old.clone()] {
                        out(&format!("- {}", l.trim_end_matches('\n')), Style::Removed);
                        n += 1;
                    }
                    for l in &b[h.new.clone()] {
                        out(&format!("+ {}", l.trim_end_matches('\n')), Style::Added);
                        n += 1;
                    }
                    if n > 60 {
                        out("…", Style::Dim);
                        break;
                    }
                }
            }
            ToolContent::Terminal(id) => {
                if let Some(t) = terms.all.get(id) {
                    out(&format!("$ {}", t.command), Style::Dim);
                    let (o, _) = t.output();
                    let lines: Vec<&str> = o.lines().collect();
                    for l in &lines[lines.len().saturating_sub(30)..] {
                        out(l, Style::Code);
                    }
                    if let Some(e) = &t.exit {
                        out(&format!("({})", e.0.map(|c| c.to_string()).or(e.1.clone()).unwrap_or_default()), Style::Dim);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_in_lines() {
        let mut b = Vec::new();
        let l = md("# Título\nTexto com **negrito** e `código`.\n- um\n```rust\nfn a() {}\n```\nfim", &mut b);
        assert_eq!(l[0], ("Título".into(), Style::Heading, None));
        assert_eq!(l[1].0, "Texto com negrito e código.");
        assert_eq!(l[2].0, "• um");
        assert_eq!(l[3], ("fn a() {}".into(), Style::Code, Some(0)));
        assert_eq!(b[0], "fn a() {}\n");
        assert_eq!(l[4].0, "fim");
    }
}
