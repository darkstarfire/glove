//! A fake language server that answers by a script (method → result, in JSON), for the parts of
//! the client that need a server: the code lenses and their resolve, the semantic tokens and
//! their legend, the symbols of the file and of the project, the references of a lens.

use glove_code::core::colorizer::Waker;
use glove_code::core::lsp::{self, Client, Event};
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};

const FAKE: &str = r#"import sys, json
script = json.load(open(sys.argv[1]))
def read():
    n = 0
    while True:
        l = sys.stdin.buffer.readline()
        if not l: sys.exit(0)
        l = l.strip()
        if not l: break
        if l.lower().startswith(b"content-length:"): n = int(l.split(b":")[1])
    return json.loads(sys.stdin.buffer.read(n))
def send(m):
    b = json.dumps(m).encode()
    sys.stdout.buffer.write(b"Content-Length: %d\r\n\r\n" % len(b) + b); sys.stdout.buffer.flush()
while True:
    m = read()
    if "id" not in m or "method" not in m: continue
    meth = m["method"]
    if meth == "codeLens/resolve":
        lens = m["params"]; lens["command"] = {"title": "2 references", "command": "java.show.references", "arguments": ["u", {}, script["refs"]]}
        send({"jsonrpc": "2.0", "id": m["id"], "result": lens})
    elif meth in script:
        send({"jsonrpc": "2.0", "id": m["id"], "result": script[meth]})
    else:
        send({"jsonrpc": "2.0", "id": m["id"], "result": None})
"#;

fn wait(c: &mut Client, mut want: impl FnMut(Event) -> bool) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        for e in c.poll() {
            if want(e) {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("o servidor falso não respondeu");
}

#[test]
fn lenses_tokens_and_symbols() {
    let dir = std::env::temp_dir().join(format!("glove-code-fake-lsp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("A.java");
    let uri = format!("file://{}", file.display());
    let script = json!({
        "initialize": { "capabilities": {
            "textDocumentSync": 2,
            "codeLensProvider": { "resolveProvider": true },
            "semanticTokensProvider": { "full": true, "legend": { "tokenTypes": ["class", "property", "method"], "tokenModifiers": [] } },
            "documentSymbolProvider": true,
            "workspaceSymbolProvider": true
        } },
        "textDocument/codeLens": [ { "range": { "start": { "line": 1, "character": 4 }, "end": { "line": 1, "character": 9 } }, "data": [1] } ],
        // class A (0,6,1) · field nomes (1,4,5) · method ola (1,12,3)
        "textDocument/semanticTokens/full": { "data": [0, 6, 1, 0, 0, 1, 4, 5, 1, 0, 0, 8, 3, 2, 0] },
        "textDocument/documentSymbol": [ { "name": "A", "kind": 5, "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 2, "character": 1 } }, "selectionRange": { "start": { "line": 0, "character": 6 }, "end": { "line": 0, "character": 7 } },
            "children": [ { "name": "ola", "detail": " : void", "kind": 6, "range": { "start": { "line": 1, "character": 12 }, "end": { "line": 1, "character": 15 } }, "selectionRange": { "start": { "line": 1, "character": 12 }, "end": { "line": 1, "character": 15 } } } ] } ],
        "workspace/symbol": [ { "name": "Agenda", "kind": 5, "containerName": "com.ex", "location": { "uri": uri, "range": { "start": { "line": 3, "character": 13 }, "end": { "line": 3, "character": 19 } } } } ],
        "refs": [ { "uri": uri, "range": { "start": { "line": 1, "character": 4 }, "end": { "line": 1, "character": 9 } } } ]
    });
    let sfile = dir.join("script.json");
    std::fs::write(&sfile, serde_json::to_vec(&script).unwrap()).unwrap();
    let py = dir.join("fake.py");
    std::fs::write(&py, FAKE).unwrap();
    let w = Waker::new().unwrap();
    let args = [py.to_string_lossy().into_owned(), sfile.to_string_lossy().into_owned()];
    let mut c = Client::start(Path::new("python3"), &args, &dir, &[], Value::Null, Value::Null, w.handle()).unwrap();
    c.did_open(&file, "java", &ropey::Rope::from_str("class A {\n    nomes; ola();\n}\n"));

    // The lenses come without the command; the resolve brings the title and the references.
    let id = c.code_lenses(&file);
    let mut lenses = Vec::new();
    wait(&mut c, |e| matches!(e, Event::Lenses { id: i, items } if i == id && { lenses = items.clone(); true }));
    assert_eq!(lenses.len(), 1);
    assert_eq!(lenses[0].start, (1, 4));
    assert!(lenses[0].title.is_none());
    assert!(c.can_resolve_lens());
    let id = c.resolve_lens(&lenses[0].raw);
    let mut resolved = None;
    wait(&mut c, |e| matches!(e, Event::LensResolved { id: i, lens } if i == id && { resolved = Some(lens.clone()); true }));
    let lens = resolved.unwrap();
    assert_eq!(lens.title.as_deref(), Some("2 references"));
    let refs = lsp::locations(&lens.command.unwrap()["arguments"][2]);
    assert_eq!(refs.len(), 1);
    assert_eq!(refs[0].start, (1, 4));

    // The semantic tokens: the numbers as they came, and the legend of the server.
    assert_eq!(c.semantic_legend().unwrap(), vec!["class", "property", "method"]);
    let id = c.semantic_tokens(&file);
    let mut data = Vec::new();
    wait(&mut c, |e| matches!(e, Event::SemanticTokens { id: i, data: d } if i == id && { data = d.clone(); true }));
    assert_eq!(data, vec![0, 6, 1, 0, 0, 1, 4, 5, 1, 0, 0, 8, 3, 2, 0]);

    // The symbols of the file (with the depth) and of the project (with where they are).
    let id = c.document_symbols(&file);
    let mut syms = Vec::new();
    wait(&mut c, |e| matches!(e, Event::Symbols { id: i, items } if i == id && { syms = items.clone(); true }));
    assert_eq!(syms.iter().map(|s| (s.name.as_str(), s.depth, s.start)).collect::<Vec<_>>(), vec![("A", 0, (0, 6)), ("ola", 1, (1, 12))]);
    let id = c.workspace_symbols("Age");
    let mut ws = Vec::new();
    wait(&mut c, |e| matches!(e, Event::Symbols { id: i, items } if i == id && { ws = items.clone(); true }));
    assert_eq!(ws.len(), 1);
    assert_eq!((ws[0].name.as_str(), ws[0].container.as_str(), ws[0].start), ("Agenda", "com.ex", (3, 13)));
    assert_eq!(lsp::path_of(&ws[0].uri).as_deref(), Some(file.as_path()));
    drop(c);
    let _ = std::fs::remove_dir_all(&dir);
}
