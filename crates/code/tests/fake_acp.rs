//! The ACP client against a fake agent that follows a script (code-05 1.1): initialize, a
//! session, a message, the updates, a permission, reading and writing a file (the write is a
//! change to review, not on the disk), a terminal, and a cancel. Every message the client
//! sends is checked against the JSON schema of the ACP (`tests/acp-schema.json`, version 1,
//! from `@agentclientprotocol/sdk` 2.16.1).

use glove_code::core::acp::{self, Agent, Event, TerminalAsk, Update};
use glove_code::core::acpterm::{exit_status, Terms};
use glove_code::core::agentlog::Log;
use glove_code::core::colorizer::Waker;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------------------
// A small validator of JSON schema (the parts the ACP schema uses).

struct Schema {
    defs: Value,
}

impl Schema {
    fn load() -> Self {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/acp-schema.json");
        let v: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
        Schema { defs: v["$defs"].clone() }
    }

    fn check(&self, def: &str, v: &Value) -> Result<(), String> {
        let s = self.defs.get(def).ok_or_else(|| format!("no {def} in the schema"))?;
        self.valid(s, v, def)
    }

    fn valid(&self, s: &Value, v: &Value, at: &str) -> Result<(), String> {
        if let Some(r) = s["$ref"].as_str() {
            let name = r.trim_start_matches("#/$defs/");
            self.valid(&self.defs[name], v, name)?;
        }
        if let Some(c) = s.get("const") {
            if c != v {
                return Err(format!("{at}: {v} is not {c}"));
            }
        }
        if let Some(e) = s["enum"].as_array() {
            if !e.contains(v) {
                return Err(format!("{at}: {v} not in {e:?}"));
            }
        }
        if let Some(t) = s.get("type") {
            let types: Vec<&str> = match t {
                Value::String(x) => vec![x.as_str()],
                Value::Array(a) => a.iter().filter_map(|x| x.as_str()).collect(),
                _ => vec![],
            };
            let ok = types.iter().any(|t| match *t {
                "object" => v.is_object(),
                "array" => v.is_array(),
                "string" => v.is_string(),
                "integer" => v.is_i64() || v.is_u64(),
                "number" => v.is_number(),
                "boolean" => v.is_boolean(),
                "null" => v.is_null(),
                _ => true,
            });
            if !ok {
                return Err(format!("{at}: {v} is not {types:?}"));
            }
        }
        if let (Some(req), Some(o)) = (s["required"].as_array(), v.as_object()) {
            for r in req.iter().filter_map(|r| r.as_str()) {
                if !o.contains_key(r) {
                    return Err(format!("{at}: no {r} in {v}"));
                }
            }
        }
        if let (Some(props), Some(o)) = (s["properties"].as_object(), v.as_object()) {
            for (k, ps) in props {
                if let Some(x) = o.get(k) {
                    self.valid(ps, x, &format!("{at}.{k}"))?;
                }
            }
        }
        if let (Some(items), Some(a)) = (s.get("items"), v.as_array()) {
            for x in a {
                self.valid(items, x, &format!("{at}[]"))?;
            }
        }
        if let Some(all) = s["allOf"].as_array() {
            for x in all {
                self.valid(x, v, at)?;
            }
        }
        if let Some(any) = s["anyOf"].as_array() {
            if !any.iter().any(|x| self.valid(x, v, at).is_ok()) {
                return Err(format!("{at}: none of anyOf fits {v}"));
            }
        }
        if let Some(one) = s["oneOf"].as_array() {
            let n = one.iter().filter(|x| self.valid(x, v, at).is_ok()).count();
            if n != 1 {
                return Err(format!("{at}: {n} of oneOf fit {v}"));
            }
        }
        if let Some(not) = s.get("not") {
            if self.valid(not, v, at).is_ok() {
                return Err(format!("{at}: {v} fits the not"));
            }
        }
        Ok(())
    }
}

fn request_def(method: &str) -> &'static str {
    match method {
        "initialize" => "InitializeRequest",
        "session/new" => "NewSessionRequest",
        "session/load" => "LoadSessionRequest",
        "session/list" => "ListSessionsRequest",
        "session/prompt" => "PromptRequest",
        "session/cancel" => "CancelNotification",
        "session/set_mode" => "SetSessionModeRequest",
        "session/set_config_option" => "SetSessionConfigOptionRequest",
        "authenticate" => "AuthenticateRequest",
        m => panic!("the client sent {m}"),
    }
}

fn response_def(method: &str) -> &'static str {
    match method {
        "session/request_permission" => "RequestPermissionResponse",
        "fs/read_text_file" => "ReadTextFileResponse",
        "fs/write_text_file" => "WriteTextFileResponse",
        "terminal/create" => "CreateTerminalResponse",
        "terminal/output" => "TerminalOutputResponse",
        "terminal/wait_for_exit" => "WaitForTerminalExitResponse",
        "terminal/kill" => "KillTerminalResponse",
        "terminal/release" => "ReleaseTerminalResponse",
        m => panic!("an answer to {m}"),
    }
}

// ---------------------------------------------------------------------------------------
// The fake agent.

struct Fake {
    out: std::io::PipeWriter,
    lines: std::io::Lines<BufReader<std::io::PipeReader>>,
    schema: Arc<Schema>,
    /// What the client sent, in order (method, or "answer to <method>").
    seen: Arc<Mutex<Vec<String>>>,
    errors: Arc<Mutex<Vec<String>>>,
    asked: HashMap<u64, String>,
    next: u64,
    root: PathBuf,
}

impl Fake {
    fn send(&mut self, v: Value) {
        writeln!(self.out, "{v}").unwrap();
        self.out.flush().unwrap();
    }

    fn notify(&mut self, update: Value) {
        self.send(json!({ "jsonrpc": "2.0", "method": "session/update", "params": { "sessionId": "s1", "update": update } }));
    }

    /// The next message of the client, checked.
    fn next(&mut self) -> Value {
        let line = self.lines.next().expect("the client went away").unwrap();
        let v: Value = serde_json::from_str(&line).unwrap();
        let what = if let Some(m) = v["method"].as_str() {
            if let Err(e) = self.schema.check(request_def(m), &v["params"]) {
                self.errors.lock().unwrap().push(e);
            }
            m.to_string()
        } else {
            let m = self.asked.remove(&v["id"].as_u64().unwrap()).unwrap();
            if v.get("error").is_none() {
                if let Err(e) = self.schema.check(response_def(&m), &v["result"]) {
                    self.errors.lock().unwrap().push(e);
                }
            }
            format!("answer to {m}")
        };
        self.seen.lock().unwrap().push(what);
        v
    }

    /// Asks the client and waits for the answer.
    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let id = 100 + self.next;
        self.asked.insert(id, method.into());
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let v = self.next();
        assert_eq!(v["id"], id, "the answer to {method}");
        v
    }

    fn run(mut self) {
        let file = self.root.join("Main.java");
        loop {
            let v = self.next();
            let id = v["id"].clone();
            match v["method"].as_str() {
                Some("initialize") => self.send(json!({ "jsonrpc": "2.0", "id": id, "result": { "protocolVersion": 1, "agentCapabilities": { "loadSession": true, "promptCapabilities": { "embeddedContext": true } }, "agentInfo": { "name": "fake", "title": "Agente falso", "version": "1" }, "authMethods": [] } })),
                Some("session/new") => self.send(json!({ "jsonrpc": "2.0", "id": id, "result": {
                    "sessionId": "s1",
                    "modes": { "currentModeId": "default", "availableModes": [{ "id": "default", "name": "Perguntar" }, { "id": "acceptEdits", "name": "Aceitar edições" }] },
                    "configOptions": [{ "id": "model", "name": "Modelo", "type": "select", "currentValue": "opus", "options": [{ "value": "opus", "name": "Opus" }, { "value": "sonnet", "name": "Sonnet" }] }]
                } })),
                Some("session/set_config_option") => self.send(json!({ "jsonrpc": "2.0", "id": id, "result": { "configOptions": [] } })),
                Some("session/prompt") => {
                    let text = v["params"]["prompt"][0]["text"].as_str().unwrap_or("").to_string();
                    if text.contains("pare") {
                        // A long turn, until the client cancels it.
                        self.notify(json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": "Pensando…" } }));
                        let c = self.next();
                        assert_eq!(c["method"], "session/cancel");
                        self.send(json!({ "jsonrpc": "2.0", "id": id, "result": { "stopReason": "cancelled" } }));
                        continue;
                    }
                    self.notify(json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": "Vou ler o " } }));
                    self.notify(json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": "arquivo." } }));
                    self.notify(json!({ "sessionUpdate": "plan", "entries": [{ "content": "Ler", "priority": "high", "status": "in_progress" }, { "content": "Mudar", "priority": "high", "status": "pending" }] }));
                    self.notify(json!({ "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Ler Main.java", "kind": "read", "status": "in_progress", "locations": [{ "path": file, "line": 1 }] }));
                    let r = self.ask("fs/read_text_file", json!({ "sessionId": "s1", "path": file }));
                    let content = r["result"]["content"].as_str().unwrap().to_string();
                    assert!(content.contains("unsaved"), "the agent reads the text of the editor, not saved: {content}");
                    self.notify(json!({ "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed" }));
                    let new = content.replace("int x", "long x");
                    let p = self.ask("session/request_permission", json!({ "sessionId": "s1", "toolCall": { "toolCallId": "t2", "title": "Editar Main.java", "kind": "edit", "content": [{ "type": "diff", "path": file, "oldText": content, "newText": new }] }, "options": [{ "optionId": "yes", "name": "Permitir", "kind": "allow_once" }, { "optionId": "always", "name": "Sempre", "kind": "allow_always" }, { "optionId": "no", "name": "Recusar", "kind": "reject_once" }] }));
                    assert_eq!(p["result"]["outcome"]["optionId"], "yes");
                    self.ask("fs/write_text_file", json!({ "sessionId": "s1", "path": file, "content": new }));
                    let t = self.ask("terminal/create", json!({ "sessionId": "s1", "command": "echo", "args": ["compilou"], "cwd": self.root }));
                    let tid = t["result"]["terminalId"].clone();
                    self.notify(json!({ "sessionUpdate": "tool_call", "toolCallId": "t3", "title": "echo compilou", "kind": "execute", "status": "in_progress", "content": [{ "type": "terminal", "terminalId": tid }] }));
                    let w = self.ask("terminal/wait_for_exit", json!({ "sessionId": "s1", "terminalId": tid }));
                    assert_eq!(w["result"]["exitCode"], 0);
                    let o = self.ask("terminal/output", json!({ "sessionId": "s1", "terminalId": tid }));
                    assert_eq!(o["result"]["output"], "compilou\n");
                    self.ask("terminal/release", json!({ "sessionId": "s1", "terminalId": tid }));
                    self.notify(json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": " Pronto." } }));
                    self.send(json!({ "jsonrpc": "2.0", "id": id, "result": { "stopReason": "end_turn" } }));
                }
                Some("session/cancel") => {}
                m => panic!("the fake does not know {m:?}"),
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// The editor's side, as the Glove Code does it.

struct Host {
    /// The text of the open files (not saved).
    docs: HashMap<PathBuf, String>,
    log: Log,
    terms: Terms,
    said: String,
    plan: usize,
    tools: Vec<acp::ToolCall>,
    ended: Vec<String>,
}

impl Host {
    fn handle(&mut self, a: &mut Agent, e: Event, root: &Path, w: &Waker) {
        match e {
            Event::Update { update: Update::Chunk { text, .. }, .. } => self.said.push_str(&text),
            Event::Update { update: Update::Plan(p), .. } => self.plan = p.len(),
            Event::Update { update: Update::Tool(t), .. } => self.tools.push(t),
            Event::Update { update: Update::ToolUpdate { id, raw }, .. } => {
                if let Some(t) = self.tools.iter_mut().find(|t| t.id == id) {
                    t.update(&raw);
                }
            }
            Event::ReadFile { id, path, line, limit, .. } => {
                let text = self.docs.get(&path).cloned().unwrap_or_else(|| std::fs::read_to_string(&path).unwrap_or_default());
                a.respond(&id, json!({ "content": acp::slice_lines(&text, line, limit) }));
            }
            Event::WriteFile { id, path, content, .. } => {
                let before = self.docs.get(&path).cloned();
                self.log.track(&path, before.as_deref(), false);
                self.docs.insert(path, content);
                a.respond(&id, json!({}));
            }
            Event::Permission { id, options, .. } => {
                let o = options.iter().find(|o| o.kind == "allow_once").unwrap();
                a.permit(&id, Some(&o.id));
            }
            Event::Terminal { id, ask, .. } => match ask {
                TerminalAsk::Create { command, args, env, cwd, limit } => {
                    let t = self.terms.create(&command, &args, &env, cwd.unwrap_or(root.to_path_buf()), limit, w.handle()).unwrap();
                    a.respond(&id, json!({ "terminalId": t }));
                }
                TerminalAsk::Wait(t) => self.terms.all.get_mut(&t).unwrap().waiting.push(id),
                TerminalAsk::Output(t) => {
                    let term = &self.terms.all[&t];
                    let (output, truncated) = term.output();
                    a.respond(&id, json!({ "output": output, "truncated": truncated, "exitStatus": term.exit.as_ref().map(exit_status) }));
                }
                TerminalAsk::Kill(t) => {
                    self.terms.kill(&t);
                    a.respond(&id, json!({}));
                }
                TerminalAsk::Release(t) => {
                    self.terms.release(&t);
                    a.respond(&id, json!({}));
                }
            },
            Event::TurnEnded { stop, .. } => self.ended.push(stop),
            _ => {}
        }
    }
}

#[test]
fn a_conversation_with_the_fake_agent() {
    let root = std::env::temp_dir().join(format!("gcode-acp-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("Main.java");
    std::fs::write(&file, "class Main { int x; }\n").unwrap();

    let (agent_in_r, agent_in_w) = std::io::pipe().unwrap();
    let (cli_in_r, cli_in_w) = std::io::pipe().unwrap();
    let schema = Arc::new(Schema::load());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let errors = Arc::new(Mutex::new(Vec::new()));
    let fake = Fake { out: cli_in_w, lines: BufReader::new(agent_in_r).lines(), schema, seen: seen.clone(), errors: errors.clone(), asked: HashMap::new(), next: 0, root: root.clone() };
    std::thread::spawn(move || fake.run());

    let w = Waker::new().unwrap();
    let mut a = Agent::with_pipes(agent_in_w, cli_in_r, None::<std::io::PipeReader>, w.handle());
    let mut host = Host { docs: HashMap::new(), log: Log::default(), terms: Terms::default(), said: String::new(), plan: 0, tools: Vec::new(), ended: Vec::new() };
    // The file is open in the editor, changed and not saved.
    host.docs.insert(file.clone(), "class Main { int x; } // unsaved\n".into());

    let pump = |a: &mut Agent, host: &mut Host, until: &dyn Fn(&Host, &[Event]) -> bool| -> Vec<Event> {
        let start = Instant::now();
        let mut all = Vec::new();
        while start.elapsed() < Duration::from_secs(10) {
            for (_, waiting) in host.terms.reap() {
                for id in waiting {
                    let t = host.terms.all.values().find(|t| t.exit.is_some()).unwrap();
                    let e = t.exit.clone().unwrap();
                    a.respond(&id, exit_status(&e));
                }
            }
            let evs = a.poll();
            for e in evs.iter().cloned() {
                host.handle(a, e, &root, &w);
            }
            all.extend(evs);
            if until(host, &all) {
                return all;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the conversation stopped: {all:?}");
    };

    // Asked before the answer to initialize: it goes after it.
    a.new_session(&root, json!([]));
    let evs = pump(&mut a, &mut host, &|_, e| e.iter().any(|e| matches!(e, Event::Session { .. })));
    assert!(evs.iter().any(|e| matches!(e, Event::Ready { name, load_session: true, embedded: true, .. } if name == "Agente falso")));
    let Some(Event::Session { id, modes, config, .. }) = evs.iter().find(|e| matches!(e, Event::Session { .. })).cloned() else { unreachable!() };
    assert_eq!(id, "s1");
    assert_eq!(modes.unwrap().all.len(), 2);
    assert_eq!(config[0].choices.len(), 2);
    a.set_config("s1", "model", json!("sonnet"));

    a.prompt("s1", vec![json!({ "type": "text", "text": "troque int por long" }), json!({ "type": "resource_link", "name": "Main.java", "uri": format!("file://{}", file.display()) })]);
    pump(&mut a, &mut host, &|h, _| !h.ended.is_empty());
    assert_eq!(host.ended, ["end_turn"]);
    assert_eq!(host.said, "Vou ler o arquivo. Pronto.");
    assert_eq!(host.plan, 2);
    assert_eq!(host.tools.iter().find(|t| t.id == "t1").unwrap().status, "completed");
    // The write is a change to review: in the editor, not on the disk.
    assert_eq!(host.docs[&file], "class Main { long x; } // unsaved\n");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "class Main { int x; }\n");
    assert_eq!(host.log.hunks(&file, &host.docs[&file]).len(), 1);
    // Refused: the text before the agent.
    let back = host.log.refuse(&file, &host.docs[&file], 0).unwrap();
    assert_eq!(back, "class Main { int x; } // unsaved\n");

    // A turn stopped.
    a.prompt("s1", vec![json!({ "type": "text", "text": "pare" })]);
    pump(&mut a, &mut host, &|h, _| h.said.ends_with("Pensando…"));
    a.cancel("s1");
    pump(&mut a, &mut host, &|h, _| h.ended.len() == 2);
    assert_eq!(host.ended[1], "cancelled");

    let errors = errors.lock().unwrap().clone();
    assert!(errors.is_empty(), "outside the ACP schema:\n{}", errors.join("\n"));
    let seen = seen.lock().unwrap().clone();
    for m in ["initialize", "session/new", "session/set_config_option", "session/prompt", "answer to fs/read_text_file", "answer to session/request_permission", "answer to fs/write_text_file", "answer to terminal/create", "answer to terminal/wait_for_exit", "answer to terminal/output", "answer to terminal/release", "session/cancel"] {
        assert!(seen.iter().any(|s| s == m), "the client did not send {m}: {seen:?}");
    }
    // initialize first.
    assert_eq!(seen[0], "initialize");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_validator_refuses_what_is_outside_the_schema() {
    let s = Schema::load();
    assert!(s.check("PromptRequest", &json!({ "sessionId": "s", "prompt": [{ "type": "text", "text": "a" }] })).is_ok());
    assert!(s.check("PromptRequest", &json!({ "sessionId": "s" })).is_err());
    assert!(s.check("PromptRequest", &json!({ "sessionId": "s", "prompt": [{ "type": "texto" }] })).is_err());
    assert!(s.check("RequestPermissionResponse", &json!({ "outcome": { "outcome": "selected", "optionId": "x" } })).is_ok());
    assert!(s.check("RequestPermissionResponse", &json!({ "outcome": { "outcome": "talvez" } })).is_err());
}
