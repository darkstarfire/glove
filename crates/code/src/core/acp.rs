//! The client of the Agent Client Protocol (ACP, agentclientprotocol.com, version 1): the
//! Glove Code runs an agent (the Claude Code through `claude-agent-acp`, or another one of
//! `agent_servers`) as a child, and talks JSON-RPC 2.0 with it, one message per line.
//!
//! As the LSP client: a thread reads the messages, the frame takes them (`poll`), and the
//! agent's requests to the editor (permission, files, terminals) come as events that the app
//! answers with `respond`.

use super::colorizer::WakeHandle;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};

pub const PROTOCOL_VERSION: u64 = 1;

/// Who wrote a piece of the conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    User,
    Agent,
    Thought,
}

/// What a tool call shows.
#[derive(Debug, Clone, PartialEq)]
pub enum ToolContent {
    Text(String),
    Diff { path: PathBuf, old: Option<String>, new: String },
    Terminal(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ToolCall {
    pub id: String,
    pub title: String,
    /// read, edit, delete, move, search, execute, think, fetch, switch_mode, other.
    pub kind: String,
    /// pending, in_progress, completed, failed.
    pub status: String,
    pub content: Vec<ToolContent>,
    pub locations: Vec<(PathBuf, Option<u32>)>,
    pub raw_input: Value,
}

impl ToolCall {
    /// A `tool_call` (or the `toolCall` of a permission request, a partial one).
    pub fn from_value(v: &Value) -> Self {
        let mut t = ToolCall { id: str_of(&v["toolCallId"]), kind: "other".into(), status: "pending".into(), ..Default::default() };
        t.update(v);
        t
    }

    /// A `tool_call_update`: only the fields it has change.
    pub fn update(&mut self, v: &Value) {
        if let Some(s) = v["title"].as_str() {
            self.title = s.to_string();
        }
        if let Some(s) = v["kind"].as_str() {
            self.kind = s.to_string();
        }
        if let Some(s) = v["status"].as_str() {
            self.status = s.to_string();
        }
        if let Some(a) = v["content"].as_array() {
            self.content = a.iter().filter_map(tool_content).collect();
        }
        if let Some(a) = v["locations"].as_array() {
            self.locations = a.iter().filter_map(|l| Some((PathBuf::from(l["path"].as_str()?), l["line"].as_u64().map(|n| n as u32)))).collect();
        }
        if !v["rawInput"].is_null() {
            self.raw_input = v["rawInput"].clone();
        }
    }
}

fn tool_content(v: &Value) -> Option<ToolContent> {
    match v["type"].as_str()? {
        "content" => Some(ToolContent::Text(block_text(&v["content"]))),
        "diff" => Some(ToolContent::Diff { path: PathBuf::from(v["path"].as_str()?), old: v["oldText"].as_str().map(String::from), new: v["newText"].as_str().unwrap_or("").to_string() }),
        "terminal" => Some(ToolContent::Terminal(str_of(&v["terminalId"]))),
        _ => None,
    }
}

/// The text of a content block (a link and a picture as a short mark).
pub fn block_text(v: &Value) -> String {
    match v["type"].as_str() {
        Some("text") => v["text"].as_str().unwrap_or("").to_string(),
        Some("resource_link") => format!("[{}]({})", v["name"].as_str().unwrap_or(""), v["uri"].as_str().unwrap_or("")),
        Some("resource") => v["resource"]["text"].as_str().map(String::from).unwrap_or_else(|| v["resource"]["uri"].as_str().unwrap_or("").to_string()),
        Some("image") => "🖼".into(),
        _ => String::new(),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanEntry {
    pub content: String,
    /// pending, in_progress, completed.
    pub status: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlashCommand {
    pub name: String,
    pub description: String,
    pub hint: Option<String>,
}

/// An option of the session the agent offers (the model, the effort…).
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigOption {
    pub id: String,
    pub name: String,
    pub category: Option<String>,
    /// A select: its value and the choices (value, name).
    pub current: String,
    pub choices: Vec<(String, String)>,
    /// A boolean option.
    pub boolean: Option<bool>,
}

pub fn config_options(v: &Value) -> Vec<ConfigOption> {
    let Some(a) = v.as_array() else { return Vec::new() };
    a.iter()
        .filter_map(|o| {
            let mut choices = Vec::new();
            // The choices, or groups of them.
            for c in o["options"].as_array().into_iter().flatten() {
                if let Some(g) = c["options"].as_array() {
                    for c in g {
                        choices.push((str_of(&c["value"]), c["name"].as_str().unwrap_or("").to_string()));
                    }
                } else {
                    choices.push((str_of(&c["value"]), c["name"].as_str().unwrap_or("").to_string()));
                }
            }
            Some(ConfigOption {
                id: str_of(&o["id"]),
                name: o["name"].as_str()?.to_string(),
                category: o["category"].as_str().map(String::from),
                current: str_of(&o["currentValue"]),
                choices,
                boolean: if o["type"] == "boolean" { o["currentValue"].as_bool() } else { None },
            })
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Modes {
    pub current: String,
    pub all: Vec<(String, String)>,
}

fn modes(v: &Value) -> Option<Modes> {
    Some(Modes { current: str_of(&v["currentModeId"]), all: v["availableModes"].as_array()?.iter().map(|m| (str_of(&m["id"]), m["name"].as_str().unwrap_or("").to_string())).collect() })
}

/// A `session/update`.
#[derive(Debug, Clone, PartialEq)]
pub enum Update {
    Chunk { who: Who, text: String, message: Option<String> },
    Tool(ToolCall),
    ToolUpdate { id: String, raw: Value },
    Plan(Vec<PlanEntry>),
    Commands(Vec<SlashCommand>),
    Mode(String),
    Config(Vec<ConfigOption>),
    Title(String),
    Usage { used: u64, size: u64 },
    Other,
}

fn update(v: &Value) -> Update {
    let chunk = |who| Update::Chunk { who, text: block_text(&v["content"]), message: v["messageId"].as_str().map(String::from) };
    match v["sessionUpdate"].as_str().unwrap_or("") {
        "user_message_chunk" => chunk(Who::User),
        "agent_message_chunk" => chunk(Who::Agent),
        "agent_thought_chunk" => chunk(Who::Thought),
        "tool_call" => Update::Tool(ToolCall::from_value(v)),
        "tool_call_update" => Update::ToolUpdate { id: str_of(&v["toolCallId"]), raw: v.clone() },
        "plan" => Update::Plan(v["entries"].as_array().into_iter().flatten().map(|e| PlanEntry { content: e["content"].as_str().unwrap_or("").to_string(), status: e["status"].as_str().unwrap_or("pending").to_string() }).collect()),
        "available_commands_update" => Update::Commands(
            v["availableCommands"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| SlashCommand { name: c["name"].as_str().unwrap_or("").to_string(), description: c["description"].as_str().unwrap_or("").to_string(), hint: c["input"]["hint"].as_str().map(String::from) })
                .collect(),
        ),
        "current_mode_update" => Update::Mode(str_of(&v["currentModeId"])),
        "config_option_update" => Update::Config(config_options(&v["configOptions"])),
        "session_info_update" => v["title"].as_str().map(|t| Update::Title(t.to_string())).unwrap_or(Update::Other),
        "usage_update" => Update::Usage { used: v["used"].as_u64().unwrap_or(0), size: v["size"].as_u64().unwrap_or(0) },
        _ => Update::Other,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PermissionOption {
    pub id: String,
    pub name: String,
    /// allow_once, allow_always, reject_once, reject_always.
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionInfo {
    pub id: String,
    pub cwd: PathBuf,
    pub title: Option<String>,
    pub updated: Option<String>,
}

/// What the agent asks the editor to do with a terminal.
#[derive(Debug, Clone, PartialEq)]
pub enum TerminalAsk {
    Create { command: String, args: Vec<String>, env: Vec<(String, String)>, cwd: Option<PathBuf>, limit: Option<u64> },
    Output(String),
    Wait(String),
    Kill(String),
    Release(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The answer to `initialize`.
    Ready { name: String, load_session: bool, list_sessions: bool, images: bool, embedded: bool, auth: Vec<(String, String)> },
    /// A session opened (new or loaded).
    Session { id: String, modes: Option<Modes>, config: Vec<ConfigOption>, loaded: bool },
    Sessions(Vec<SessionInfo>),
    Update { session: String, update: Update },
    /// The turn ended (`end_turn`, `cancelled`, `refusal`…).
    TurnEnded { session: String, stop: String },
    Permission { id: Value, session: String, tool: ToolCall, options: Vec<PermissionOption> },
    ReadFile { id: Value, session: String, path: PathBuf, line: Option<u32>, limit: Option<u32> },
    WriteFile { id: Value, session: String, path: PathBuf, content: String },
    Terminal { id: Value, session: String, ask: TerminalAsk },
    /// A request failed (what was asked, the message).
    Failed { what: String, message: String, auth: bool },
    Exited { log: Vec<String> },
}

#[derive(Debug, Clone)]
enum Req {
    Initialize,
    NewSession,
    LoadSession(String),
    ListSessions,
    Prompt(String),
    Authenticate,
    /// An option of a session set: its answer has all the options as they are now.
    Config(String),
    Other(String),
}

pub struct Agent {
    child: Option<Child>,
    outbox: Sender<String>,
    rx: Receiver<Value>,
    next_id: u64,
    pending: HashMap<u64, Req>,
    stderr: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    pub exited: bool,
    /// What was asked before the answer to `initialize` (sent after it).
    queued: Vec<String>,
    ready: bool,
}

fn str_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        v => v.to_string(),
    }
}

impl Agent {
    /// Starts the agent and says who the editor is (`initialize`): it reads and writes the
    /// files through the editor and runs the terminals of the agent.
    pub fn start(program: &Path, args: &[String], env: &[(String, String)], cwd: &Path, wake: WakeHandle) -> std::io::Result<Self> {
        Self::spawn(Command::new(program), args, env, cwd, wake)
    }

    /// The same, with another name for the program (the Glove Code running as an agent).
    pub fn start_as(program: &Path, arg0: &str, args: &[String], env: &[(String, String)], cwd: &Path, wake: WakeHandle) -> std::io::Result<Self> {
        use std::os::unix::process::CommandExt;
        let mut c = Command::new(program);
        c.arg0(arg0);
        Self::spawn(c, args, env, cwd, wake)
    }

    fn spawn(mut cmd: Command, args: &[String], env: &[(String, String)], cwd: &Path, wake: WakeHandle) -> std::io::Result<Self> {
        use std::os::unix::process::CommandExt;
        // A group of its own: the programs it starts (the Claude Code) end with it.
        cmd.process_group(0);
        let mut child = cmd.args(args).envs(env.iter().map(|(k, v)| (k, v))).current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let stdin = child.stdin.take().ok_or_else(|| std::io::Error::other("no stdin"))?;
        let stdout = child.stdout.take().ok_or_else(|| std::io::Error::other("no stdout"))?;
        let stderr = child.stderr.take();
        let mut a = Self::with_pipes(stdin, stdout, stderr, wake);
        a.child = Some(child);
        Ok(a)
    }

    /// The agent on two pipes (the tests run the fake one in a thread).
    pub fn with_pipes(stdin: impl Write + Send + 'static, stdout: impl std::io::Read + Send + 'static, stderr: Option<impl std::io::Read + Send + 'static>, wake: WakeHandle) -> Self {
        // GLOVE_CODE_ACP_TRACE=file: every message, both ways.
        let trace: Option<std::sync::Arc<std::sync::Mutex<std::fs::File>>> = std::env::var_os("GLOVE_CODE_ACP_TRACE").and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok()).map(|f| std::sync::Arc::new(std::sync::Mutex::new(f)));
        let (tx, rx) = mpsc::channel();
        let trace_in = trace.clone();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                let Ok(line) = line else { break };
                if line.trim().is_empty() {
                    continue;
                }
                if let Some(t) = &trace_in {
                    let _ = writeln!(t.lock().unwrap(), "<- {line}");
                }
                let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
                if tx.send(v).is_err() {
                    break;
                }
                wake.wake();
            }
            let _ = tx.send(Value::Null);
            wake.wake();
        });
        let errs = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        if let Some(e) = stderr {
            let errs = errs.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(e).lines().map_while(Result::ok) {
                    let mut v = errs.lock().unwrap();
                    v.push(line);
                    if v.len() > 60 {
                        v.remove(0);
                    }
                }
            });
        }
        let (outbox, to_write) = mpsc::channel::<String>();
        std::thread::spawn(move || {
            let mut w = stdin;
            for m in to_write {
                if let Some(t) = &trace {
                    let _ = writeln!(t.lock().unwrap(), "-> {m}");
                }
                if w.write_all(m.as_bytes()).and_then(|_| w.write_all(b"\n")).and_then(|_| w.flush()).is_err() {
                    break;
                }
            }
        });
        let mut a = Agent { child: None, outbox, rx, next_id: 1, pending: HashMap::new(), stderr: errs, exited: false, queued: Vec::new(), ready: false };
        let params = json!({
            "protocolVersion": PROTOCOL_VERSION,
            "clientCapabilities": { "fs": { "readTextFile": true, "writeTextFile": true }, "terminal": true },
            "clientInfo": { "name": "glove-code", "title": "Glove Code", "version": env!("CARGO_PKG_VERSION") },
        });
        let id = a.take_id(Req::Initialize);
        let _ = a.outbox.send(json!({ "jsonrpc": "2.0", "id": id, "method": "initialize", "params": params }).to_string());
        a
    }

    fn take_id(&mut self, r: Req) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.pending.insert(id, r);
        id
    }

    fn send(&mut self, msg: Value) {
        let m = msg.to_string();
        if self.ready {
            let _ = self.outbox.send(m);
        } else {
            self.queued.push(m);
        }
    }

    fn request(&mut self, method: &str, params: Value, r: Req) -> u64 {
        let id = self.take_id(r);
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        id
    }

    pub fn new_session(&mut self, cwd: &Path, mcp: Value) -> u64 {
        self.request("session/new", json!({ "cwd": cwd, "mcpServers": mcp }), Req::NewSession)
    }

    pub fn load_session(&mut self, id: &str, cwd: &Path, mcp: Value) -> u64 {
        self.request("session/load", json!({ "sessionId": id, "cwd": cwd, "mcpServers": mcp }), Req::LoadSession(id.to_string()))
    }

    pub fn list_sessions(&mut self, cwd: &Path) -> u64 {
        self.request("session/list", json!({ "cwd": cwd }), Req::ListSessions)
    }

    /// Sends a message (content blocks: text, links to files, resources, pictures).
    pub fn prompt(&mut self, session: &str, blocks: Vec<Value>) -> u64 {
        self.request("session/prompt", json!({ "sessionId": session, "prompt": blocks }), Req::Prompt(session.to_string()))
    }

    pub fn cancel(&mut self, session: &str) {
        self.send(json!({ "jsonrpc": "2.0", "method": "session/cancel", "params": { "sessionId": session } }));
    }

    pub fn set_mode(&mut self, session: &str, mode: &str) -> u64 {
        self.request("session/set_mode", json!({ "sessionId": session, "modeId": mode }), Req::Other("session/set_mode".into()))
    }

    pub fn set_config(&mut self, session: &str, config: &str, value: Value) -> u64 {
        let mut p = json!({ "sessionId": session, "configId": config, "value": value });
        if value.is_boolean() {
            p["type"] = json!("boolean");
        }
        self.request("session/set_config_option", p, Req::Config(session.to_string()))
    }

    pub fn authenticate(&mut self, method: &str) -> u64 {
        self.request("authenticate", json!({ "methodId": method }), Req::Authenticate)
    }

    /// The answer to a request of the agent.
    pub fn respond(&mut self, id: &Value, result: Value) {
        let _ = self.outbox.send(json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string());
    }

    pub fn respond_error(&mut self, id: &Value, code: i64, message: &str) {
        let _ = self.outbox.send(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }).to_string());
    }

    /// The answer to a permission: the option chosen, or None (cancelled).
    pub fn permit(&mut self, id: &Value, option: Option<&str>) {
        let outcome = match option {
            Some(o) => json!({ "outcome": "selected", "optionId": o }),
            None => json!({ "outcome": "cancelled" }),
        };
        self.respond(id, json!({ "outcome": outcome }));
    }

    pub fn log(&self) -> Vec<String> {
        self.stderr.lock().map(|v| v.clone()).unwrap_or_default()
    }

    pub fn kill(&mut self) {
        if let Some(c) = &mut self.child {
            unsafe {
                libc::kill(-(c.id() as i32), libc::SIGTERM);
            }
            let _ = c.kill();
            let _ = c.wait();
        }
        self.exited = true;
    }

    /// What came from the agent since the last frame.
    pub fn poll(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        while let Ok(v) = self.rx.try_recv() {
            if v.is_null() {
                if !self.exited {
                    self.exited = true;
                    out.push(Event::Exited { log: self.log() });
                }
                continue;
            }
            let method = v["method"].as_str();
            match (method, v.get("id")) {
                // An answer.
                (None, Some(idv)) => {
                    let Some(r) = idv.as_u64().and_then(|i| self.pending.remove(&i)) else { continue };
                    if let Some(e) = v.get("error") {
                        let message = e["message"].as_str().unwrap_or("").to_string();
                        // -32000: the agent wants a login.
                        let auth = e["code"].as_i64() == Some(-32000) || matches!(r, Req::Authenticate);
                        let what = match &r {
                            Req::Initialize => "initialize".to_string(),
                            Req::NewSession => "session/new".into(),
                            Req::LoadSession(_) => "session/load".into(),
                            Req::ListSessions => "session/list".into(),
                            Req::Prompt(s) => {
                                out.push(Event::TurnEnded { session: s.clone(), stop: "error".into() });
                                "session/prompt".into()
                            }
                            Req::Authenticate => "authenticate".into(),
                            Req::Config(_) => "session/set_config_option".into(),
                            Req::Other(m) => m.clone(),
                        };
                        if matches!(r, Req::Initialize) {
                            self.ready = true;
                            for m in std::mem::take(&mut self.queued) {
                                let _ = self.outbox.send(m);
                            }
                        }
                        out.push(Event::Failed { what, message, auth });
                        continue;
                    }
                    let res = &v["result"];
                    match r {
                        Req::Initialize => {
                            self.ready = true;
                            for m in std::mem::take(&mut self.queued) {
                                let _ = self.outbox.send(m);
                            }
                            let c = &res["agentCapabilities"];
                            out.push(Event::Ready {
                                name: res["agentInfo"]["title"].as_str().or(res["agentInfo"]["name"].as_str()).unwrap_or("").to_string(),
                                load_session: c["loadSession"].as_bool().unwrap_or(false),
                                list_sessions: !c["sessionCapabilities"]["list"].is_null(),
                                images: c["promptCapabilities"]["image"].as_bool().unwrap_or(false),
                                embedded: c["promptCapabilities"]["embeddedContext"].as_bool().unwrap_or(false),
                                auth: res["authMethods"].as_array().into_iter().flatten().map(|m| (str_of(&m["id"]), m["name"].as_str().unwrap_or("").to_string())).collect(),
                            });
                        }
                        Req::NewSession => out.push(Event::Session { id: str_of(&res["sessionId"]), modes: modes(&res["modes"]), config: config_options(&res["configOptions"]), loaded: false }),
                        Req::LoadSession(id) => out.push(Event::Session { id, modes: modes(&res["modes"]), config: config_options(&res["configOptions"]), loaded: true }),
                        Req::ListSessions => out.push(Event::Sessions(
                            res["sessions"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .map(|s| SessionInfo { id: str_of(&s["sessionId"]), cwd: PathBuf::from(s["cwd"].as_str().unwrap_or("")), title: s["title"].as_str().map(String::from), updated: s["updatedAt"].as_str().map(String::from) })
                                .collect(),
                        )),
                        Req::Prompt(s) => out.push(Event::TurnEnded { session: s, stop: res["stopReason"].as_str().unwrap_or("end_turn").to_string() }),
                        Req::Config(session) => {
                            let config = config_options(&res["configOptions"]);
                            if !config.is_empty() {
                                out.push(Event::Update { session, update: Update::Config(config) });
                            }
                        }
                        Req::Authenticate | Req::Other(_) => {}
                    }
                }
                // A notification.
                (Some("session/update"), None) => {
                    let p = &v["params"];
                    out.push(Event::Update { session: str_of(&p["sessionId"]), update: update(&p["update"]) });
                }
                (Some(_), None) => {}
                // A request of the agent.
                (Some(m), Some(id)) => {
                    let p = &v["params"];
                    let session = str_of(&p["sessionId"]);
                    let id = id.clone();
                    let tid = || str_of(&p["terminalId"]);
                    match m {
                        "session/request_permission" => out.push(Event::Permission {
                            id,
                            session,
                            tool: ToolCall::from_value(&p["toolCall"]),
                            options: p["options"].as_array().into_iter().flatten().map(|o| PermissionOption { id: str_of(&o["optionId"]), name: o["name"].as_str().unwrap_or("").to_string(), kind: o["kind"].as_str().unwrap_or("").to_string() }).collect(),
                        }),
                        "fs/read_text_file" => out.push(Event::ReadFile { id, session, path: PathBuf::from(p["path"].as_str().unwrap_or("")), line: p["line"].as_u64().map(|n| n as u32), limit: p["limit"].as_u64().map(|n| n as u32) }),
                        "fs/write_text_file" => out.push(Event::WriteFile { id, session, path: PathBuf::from(p["path"].as_str().unwrap_or("")), content: p["content"].as_str().unwrap_or("").to_string() }),
                        "terminal/create" => out.push(Event::Terminal {
                            id,
                            session,
                            ask: TerminalAsk::Create {
                                command: p["command"].as_str().unwrap_or("").to_string(),
                                args: p["args"].as_array().into_iter().flatten().filter_map(|a| a.as_str().map(String::from)).collect(),
                                env: p["env"].as_array().into_iter().flatten().filter_map(|e| Some((e["name"].as_str()?.to_string(), e["value"].as_str()?.to_string()))).collect(),
                                cwd: p["cwd"].as_str().map(PathBuf::from),
                                limit: p["outputByteLimit"].as_u64(),
                            },
                        }),
                        "terminal/output" => out.push(Event::Terminal { id, session, ask: TerminalAsk::Output(tid()) }),
                        "terminal/wait_for_exit" => out.push(Event::Terminal { id, session, ask: TerminalAsk::Wait(tid()) }),
                        "terminal/kill" => out.push(Event::Terminal { id, session, ask: TerminalAsk::Kill(tid()) }),
                        "terminal/release" => out.push(Event::Terminal { id, session, ask: TerminalAsk::Release(tid()) }),
                        _ => self.respond_error(&id, -32601, "method not found"),
                    }
                }
                (None, None) => {}
            }
        }
        out
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        self.kill();
    }
}

/// The text of a file to give to the agent: from `line` (1-based), at most `limit` lines.
pub fn slice_lines(text: &str, line: Option<u32>, limit: Option<u32>) -> String {
    if line.is_none() && limit.is_none() {
        return text.to_string();
    }
    let from = line.unwrap_or(1).max(1) as usize - 1;
    let it = text.split_inclusive('\n').skip(from);
    match limit {
        Some(n) => it.take(n as usize).collect(),
        None => it.collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_updates() {
        let u = update(&json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": "Olá" } }));
        assert_eq!(u, Update::Chunk { who: Who::Agent, text: "Olá".into(), message: None });
        let u = update(&json!({ "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Ler main.rs", "kind": "read", "status": "pending", "locations": [{ "path": "/p/main.rs", "line": 3 }] }));
        let Update::Tool(t) = u else { panic!() };
        assert_eq!((t.id.as_str(), t.kind.as_str(), t.locations[0].1), ("t1", "read", Some(3)));
        let mut t = t;
        t.update(&json!({ "toolCallId": "t1", "status": "completed", "content": [{ "type": "diff", "path": "/p/a", "oldText": "a", "newText": "b" }] }));
        assert_eq!(t.status, "completed");
        assert_eq!(t.title, "Ler main.rs");
        assert!(matches!(&t.content[0], ToolContent::Diff { new, .. } if new == "b"));
        let c = config_options(&json!([{ "id": "model", "name": "Modelo", "type": "select", "currentValue": "opus", "options": [{ "value": "opus", "name": "Opus" }, { "group": "g", "name": "Outros", "options": [{ "value": "haiku", "name": "Haiku" }] }] }]));
        assert_eq!(c[0].choices.len(), 2);
        assert_eq!(c[0].current, "opus");
    }

    #[test]
    fn the_lines_asked() {
        assert_eq!(slice_lines("a\nb\nc\n", Some(2), Some(1)), "b\n");
        assert_eq!(slice_lines("a\nb\nc\n", None, None), "a\nb\nc\n");
        assert_eq!(slice_lines("a\nb\nc", Some(3), None), "c");
    }
}
