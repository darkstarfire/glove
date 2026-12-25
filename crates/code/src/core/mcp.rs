//! The MCP server of the editor (code-05 6.1): what the Glove Code knows, as tools for the
//! agent. The agent starts `gcode` with `GLOVE_CODE_SERVER=mcp --mcp-editor <socket>`; that
//! process speaks the MCP on its standard input and output and asks the window through the
//! socket (one JSON line each way).

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

/// The socket of a window (one per process).
pub fn socket_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    dir.join(format!("glove-code-mcp-{}.sock", std::process::id()))
}

pub fn tools() -> Value {
    let obj = |props: Value, req: &[&str]| json!({ "type": "object", "properties": props, "required": req });
    json!([
        { "name": "diagnostics", "description": "The errors and warnings the language servers of the Glove Code report for the open files (or one file).", "inputSchema": obj(json!({ "path": { "type": "string", "description": "Absolute path; all files when left out" } }), &[]) },
        { "name": "open_files", "description": "The files open in the editor, which one is in front and which have unsaved changes.", "inputSchema": obj(json!({}), &[]) },
        { "name": "selection", "description": "The file in front in the editor, the line of the cursor and the selected text.", "inputSchema": obj(json!({}), &[]) },
        { "name": "symbols", "description": "The symbols (classes, functions, fields) of the file in front, from its language server.", "inputSchema": obj(json!({}), &[]) },
        { "name": "terminal_output", "description": "The last lines of the editor's terminal (the output of the last run or test).", "inputSchema": obj(json!({ "lines": { "type": "integer" } }), &[]) },
        { "name": "open_at", "description": "Opens a file in the editor for the user, at a line.", "inputSchema": obj(json!({ "path": { "type": "string" }, "line": { "type": "integer", "description": "1-based" } }), &["path"]) }
    ])
}

/// Serves the MCP on the standard input and output, asking the window at `sock`.
pub fn serve(sock: &str) {
    let mut conn = UnixStream::connect(sock).ok();
    let mut reader = conn.as_ref().and_then(|c| c.try_clone().ok()).map(BufReader::new);
    let mut out = std::io::stdout();
    for line in BufReader::new(std::io::stdin()).lines().map_while(Result::ok) {
        let Ok(m) = serde_json::from_str::<Value>(&line) else { continue };
        let id = m["id"].clone();
        if id.is_null() {
            continue;
        }
        let result = match m["method"].as_str().unwrap_or("") {
            "initialize" => json!({ "protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"), "capabilities": { "tools": {} }, "serverInfo": { "name": "glove-code", "version": env!("CARGO_PKG_VERSION") } }),
            "tools/list" => json!({ "tools": tools() }),
            "tools/call" => {
                let ask = json!({ "tool": m["params"]["name"], "args": m["params"]["arguments"] });
                let answer = match (&mut conn, &mut reader) {
                    (Some(c), Some(r)) => {
                        let _ = writeln!(c, "{ask}");
                        let mut l = String::new();
                        match r.read_line(&mut l) {
                            Ok(n) if n > 0 => serde_json::from_str::<Value>(&l).unwrap_or(json!({ "text": "bad answer", "error": true })),
                            _ => json!({ "text": "the editor closed", "error": true }),
                        }
                    }
                    _ => json!({ "text": "the editor is not reachable", "error": true }),
                };
                json!({ "content": [{ "type": "text", "text": answer["text"] }], "isError": answer["error"] == true })
            }
            "ping" => json!({}),
            _ => {
                let _ = writeln!(out, "{}", json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "method not found" } }));
                let _ = out.flush();
                continue;
            }
        };
        let _ = writeln!(out, "{}", json!({ "jsonrpc": "2.0", "id": id, "result": result }));
        let _ = out.flush();
    }
}
