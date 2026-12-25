//! The Claude Code without its ACP adapter (code-05 2.4): the Glove Code itself speaks the
//! ACP to the panel and runs `claude -p` with JSON in and out for each message. Fewer things
//! than the adapter (no permissions asked: the mode says what it may do; no history), but no
//! Node.js.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

/// The `claude` of the system (the one the user logged in with).
pub fn claude_program() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("GLOVE_CLAUDE").map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(p);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|d| d.join("claude"))
        .chain(home.iter().flat_map(|h| [h.join(".local/bin/claude"), h.join(".claude/local/claude")]))
        .find(|p| p.is_file())
}

/// The kind of an ACP tool call for a tool of the Claude Code.
pub fn tool_kind(name: &str) -> &'static str {
    match name {
        "Read" | "NotebookRead" | "LS" => "read",
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => "edit",
        "Bash" | "BashOutput" | "KillShell" => "execute",
        "Grep" | "Glob" => "search",
        "WebFetch" | "WebSearch" => "fetch",
        "Task" | "TodoWrite" | "ExitPlanMode" => "think",
        _ => "other",
    }
}

/// The title of a tool call: the tool and what it works on.
pub fn tool_title(name: &str, input: &Value) -> String {
    let on = ["file_path", "path", "command", "pattern", "url", "query", "description"].iter().find_map(|k| input[*k].as_str()).unwrap_or("");
    let on: String = on.lines().next().unwrap_or("").chars().take(120).collect();
    if on.is_empty() { name.to_string() } else { format!("{name} {on}") }
}

struct Session {
    cwd: PathBuf,
    mode: String,
    /// The session of the Claude Code (its messages go on with `--resume`).
    claude: Option<String>,
    model: String,
}

struct Out(Mutex<std::io::Stdout>);

impl Out {
    fn send(&self, v: Value) {
        let mut o = self.0.lock().unwrap();
        let _ = writeln!(o, "{v}");
        let _ = o.flush();
    }
    fn update(&self, session: &str, u: Value) {
        self.send(json!({ "jsonrpc": "2.0", "method": "session/update", "params": { "sessionId": session, "update": u } }));
    }
}

const MODES: [(&str, &str); 4] = [("acceptEdits", "Aceitar as edições"), ("default", "Manual"), ("plan", "Planejar"), ("bypassPermissions", "Tudo permitido")];
const MODELS: [(&str, &str); 4] = [("default", "Padrão"), ("sonnet", "Sonnet"), ("opus", "Opus"), ("haiku", "Haiku")];

fn modes(current: &str) -> Value {
    json!({ "currentModeId": current, "availableModes": MODES.iter().map(|(id, n)| json!({ "id": id, "name": n })).collect::<Vec<_>>() })
}

fn config(model: &str) -> Value {
    json!([{ "id": "model", "name": "Modelo", "category": "model", "type": "select", "currentValue": model, "options": MODELS.iter().map(|(id, n)| json!({ "value": id, "name": n })).collect::<Vec<_>>() }])
}

/// Serves the ACP on the standard input and output (`GLOVE_CODE_SERVER=claude-p`).
pub fn serve() {
    let Some(claude) = claude_program() else {
        eprintln!("claude not found");
        std::process::exit(1);
    };
    let out = Arc::new(Out(Mutex::new(std::io::stdout())));
    let sessions: Arc<Mutex<Vec<(String, Session)>>> = Arc::default();
    let running: Arc<Mutex<Vec<(String, Child)>>> = Arc::default();
    let mut next = 0u32;
    for line in BufReader::new(std::io::stdin()).lines().map_while(Result::ok) {
        let Ok(m) = serde_json::from_str::<Value>(&line) else { continue };
        let id = m["id"].clone();
        let p = &m["params"];
        let ok = |r: Value| out.send(json!({ "jsonrpc": "2.0", "id": id, "result": r }));
        let err = |c: i64, msg: &str| out.send(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": c, "message": msg } }));
        match m["method"].as_str().unwrap_or("") {
            "initialize" => ok(json!({
                "protocolVersion": 1,
                "agentCapabilities": { "loadSession": false, "promptCapabilities": { "image": true, "embeddedContext": true } },
                "authMethods": [],
                "agentInfo": { "name": "claude-p", "title": "Claude Code (claude -p)", "version": env!("CARGO_PKG_VERSION") }
            })),
            "session/new" => {
                next += 1;
                let sid = format!("glove-{}-{next}", std::process::id());
                let cwd = PathBuf::from(p["cwd"].as_str().unwrap_or("/"));
                sessions.lock().unwrap().push((sid.clone(), Session { cwd, mode: "acceptEdits".into(), claude: None, model: "default".into() }));
                ok(json!({ "sessionId": sid, "modes": modes("acceptEdits"), "configOptions": config("default") }));
            }
            "session/set_mode" => {
                let sid = p["sessionId"].as_str().unwrap_or("");
                if let Some((_, s)) = sessions.lock().unwrap().iter_mut().find(|(i, _)| i == sid) {
                    s.mode = p["modeId"].as_str().unwrap_or("default").into();
                }
                ok(json!({}));
                out.update(sid, json!({ "sessionUpdate": "current_mode_update", "currentModeId": p["modeId"] }));
            }
            "session/set_config_option" => {
                let sid = p["sessionId"].as_str().unwrap_or("");
                let mut model = String::new();
                if let Some((_, s)) = sessions.lock().unwrap().iter_mut().find(|(i, _)| i == sid) {
                    if p["configId"] == "model" {
                        s.model = p["value"].as_str().unwrap_or("default").into();
                    }
                    model = s.model.clone();
                }
                ok(json!({ "configOptions": config(&model) }));
            }
            "session/cancel" => {
                let sid = p["sessionId"].as_str().unwrap_or("");
                for (s, c) in running.lock().unwrap().iter_mut() {
                    if s == sid {
                        let _ = c.kill();
                    }
                }
            }
            "session/prompt" => {
                let sid = p["sessionId"].as_str().unwrap_or("").to_string();
                let (cwd, mode, resume, model) = match sessions.lock().unwrap().iter().find(|(i, _)| *i == sid) {
                    Some((_, s)) => (s.cwd.clone(), s.mode.clone(), s.claude.clone(), s.model.clone()),
                    None => {
                        err(-32602, "no such session");
                        continue;
                    }
                };
                let content = prompt_content(&p["prompt"]);
                let mut cmd = Command::new(&claude);
                cmd.args(["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--permission-mode", &mode]);
                if model != "default" {
                    cmd.args(["--model", &model]);
                }
                if let Some(r) = &resume {
                    cmd.args(["--resume", r]);
                }
                let child = cmd.current_dir(&cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
                let mut child = match child {
                    Ok(c) => c,
                    Err(e) => {
                        err(-32603, &e.to_string());
                        continue;
                    }
                };
                if let Some(mut i) = child.stdin.take() {
                    let msg = json!({ "type": "user", "message": { "role": "user", "content": content } });
                    let _ = writeln!(i, "{msg}");
                }
                let stdout = child.stdout.take();
                let stderr = child.stderr.take();
                running.lock().unwrap().push((sid.clone(), child));
                let (out, sessions, running, id) = (out.clone(), sessions.clone(), running.clone(), id.clone());
                std::thread::spawn(move || {
                    let errs = stderr.map(|e| std::thread::spawn(move || BufReader::new(e).lines().map_while(Result::ok).collect::<Vec<_>>()));
                    let mut stop = "end_turn";
                    let mut said = false;
                    if let Some(o) = stdout {
                        for l in BufReader::new(o).lines().map_while(Result::ok) {
                            let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
                            if let Some(s) = v["session_id"].as_str() {
                                if let Some((_, x)) = sessions.lock().unwrap().iter_mut().find(|(i, _)| *i == sid) {
                                    x.claude = Some(s.to_string());
                                }
                            }
                            said |= relay(&out, &sid, &v, &cwd);
                            if v["type"] == "result" && v["is_error"] == true && v["subtype"] != "success" {
                                stop = if v["subtype"] == "error_max_turns" { "max_turn_requests" } else { "end_turn" };
                            }
                        }
                    }
                    let mut cancelled = false;
                    let mut code = None;
                    {
                        let mut r = running.lock().unwrap();
                        if let Some(k) = r.iter().position(|(s, _)| *s == sid) {
                            let (_, mut c) = r.remove(k);
                            if let Ok(st) = c.wait() {
                                use std::os::unix::process::ExitStatusExt;
                                cancelled = st.signal().is_some();
                                code = st.code();
                            }
                        }
                    }
                    let errs = errs.and_then(|t| t.join().ok()).unwrap_or_default();
                    if cancelled {
                        stop = "cancelled";
                    } else if !said && code.is_some_and(|c| c != 0) {
                        let last = errs.iter().rev().find(|l| !l.trim().is_empty()).cloned().unwrap_or_default();
                        out.send(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32603, "message": last } }));
                        return;
                    }
                    out.send(json!({ "jsonrpc": "2.0", "id": id, "result": { "stopReason": stop } }));
                });
            }
            "" => {}
            _ if !id.is_null() => err(-32601, "method not found"),
            _ => {}
        }
    }
    for (_, c) in running.lock().unwrap().iter_mut() {
        let _ = c.kill();
    }
}

/// The ACP blocks of a message as the content of a message of the Claude Code.
fn prompt_content(blocks: &Value) -> Value {
    let mut v = Vec::new();
    for b in blocks.as_array().into_iter().flatten() {
        match b["type"].as_str().unwrap_or("") {
            "text" => v.push(json!({ "type": "text", "text": b["text"] })),
            "image" => v.push(json!({ "type": "image", "source": { "type": "base64", "media_type": b["mimeType"], "data": b["data"] } })),
            "resource" => {
                let r = &b["resource"];
                v.push(json!({ "type": "text", "text": format!("<context uri=\"{}\">\n{}\n</context>", r["uri"].as_str().unwrap_or(""), r["text"].as_str().unwrap_or("")) }));
            }
            "resource_link" => v.push(json!({ "type": "text", "text": format!("@{}", b["uri"].as_str().unwrap_or("").trim_start_matches("file://")) })),
            _ => {}
        }
    }
    Value::Array(v)
}

/// One message of `claude -p` as updates of the session. True when it said something.
fn relay(out: &Out, sid: &str, v: &Value, cwd: &Path) -> bool {
    let mut said = false;
    match v["type"].as_str().unwrap_or("") {
        "assistant" => {
            for c in v.pointer("/message/content").and_then(Value::as_array).into_iter().flatten() {
                match c["type"].as_str().unwrap_or("") {
                    "text" => {
                        said = true;
                        out.update(sid, json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": c["text"] } }));
                    }
                    "thinking" if c["thinking"].as_str().is_some_and(|t| !t.is_empty()) => out.update(sid, json!({ "sessionUpdate": "agent_thought_chunk", "content": { "type": "text", "text": c["thinking"] } })),
                    "tool_use" => {
                        said = true;
                        let name = c["name"].as_str().unwrap_or("");
                        let input = &c["input"];
                        if name == "TodoWrite" {
                            let entries: Vec<Value> = input["todos"].as_array().into_iter().flatten().map(|t| json!({ "content": t["content"], "priority": "medium", "status": t["status"] })).collect();
                            out.update(sid, json!({ "sessionUpdate": "plan", "entries": entries }));
                            continue;
                        }
                        let mut locations = Vec::new();
                        if let Some(p) = input["file_path"].as_str().or(input["notebook_path"].as_str()) {
                            let p = if Path::new(p).is_absolute() { PathBuf::from(p) } else { cwd.join(p) };
                            locations.push(json!({ "path": p }));
                        }
                        let mut content = Vec::new();
                        if name == "Edit" {
                            content.push(json!({ "type": "diff", "path": input["file_path"], "oldText": input["old_string"], "newText": input["new_string"] }));
                        } else if name == "Write" {
                            content.push(json!({ "type": "diff", "path": input["file_path"], "oldText": null, "newText": input["content"] }));
                        }
                        out.update(sid, json!({ "sessionUpdate": "tool_call", "toolCallId": c["id"], "title": tool_title(name, input), "kind": tool_kind(name), "status": "in_progress", "rawInput": input, "locations": locations, "content": content }));
                    }
                    _ => {}
                }
            }
        }
        "user" => {
            for c in v.pointer("/message/content").and_then(Value::as_array).into_iter().flatten() {
                if c["type"] != "tool_result" {
                    continue;
                }
                let text = match &c["content"] {
                    Value::String(s) => s.clone(),
                    Value::Array(a) => a.iter().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n"),
                    _ => String::new(),
                };
                let failed = c["is_error"] == true;
                let mut u = json!({ "sessionUpdate": "tool_call_update", "toolCallId": c["tool_use_id"], "status": if failed { "failed" } else { "completed" } });
                if !text.is_empty() {
                    u["content"] = json!([{ "type": "content", "content": { "type": "text", "text": text.chars().take(8000).collect::<String>() } }]);
                }
                // The text of the file before the edit (the base of the review in the editor).
                if v["tool_use_result"].is_object() {
                    u["_meta"] = json!({ "claudeCode": { "toolResponse": v["tool_use_result"] } });
                }
                out.update(sid, u);
            }
        }
        "result" => {
            if let (Some(used), Some(cost)) = (v.pointer("/usage/input_tokens").and_then(Value::as_u64), v["total_cost_usd"].as_f64()) {
                out.update(sid, json!({ "sessionUpdate": "usage_update", "used": used, "size": 200000, "cost": { "amount": cost, "currency": "USD" } }));
            }
            if v["is_error"] == true {
                if let Some(r) = v["result"].as_str() {
                    said = true;
                    out.update(sid, json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": r } }));
                }
            }
        }
        _ => {}
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_messages_of_claude_p_become_updates() {
        assert_eq!(tool_kind("Edit"), "edit");
        assert_eq!(tool_title("Bash", &json!({ "command": "cargo test\nx" })), "Bash cargo test");
        let c = prompt_content(&json!([{ "type": "text", "text": "oi" }, { "type": "resource", "resource": { "uri": "file:///a", "text": "x" } }]));
        assert_eq!(c[1]["text"], "<context uri=\"file:///a\">\nx\n</context>");
    }
}
