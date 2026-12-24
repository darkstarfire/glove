#!/usr/bin/env python3
"""A language server that answers late (500 ms, or SLOW_LSP_MS): the completion, the hover
and the problems after each change. For tools/code-bench: typing must not wait for it."""
import json, os, sys, threading

DELAY = int(os.environ.get("SLOW_LSP_MS", "500")) / 1000.0
lock = threading.Lock()

def read():
    n = 0
    while True:
        line = sys.stdin.buffer.readline()
        if not line:
            sys.exit(0)
        line = line.strip()
        if not line:
            break
        if line.lower().startswith(b"content-length:"):
            n = int(line.split(b":")[1])
    return json.loads(sys.stdin.buffer.read(n))

def send(msg):
    body = json.dumps(msg).encode()
    with lock:
        sys.stdout.buffer.write(b"Content-Length: %d\r\n\r\n" % len(body) + body)
        sys.stdout.buffer.flush()

def later(msg):
    threading.Timer(DELAY, send, [msg]).start()

while True:
    m = read()
    meth, mid = m.get("method"), m.get("id")
    if meth == "initialize":
        send({"jsonrpc": "2.0", "id": mid, "result": {"capabilities": {"textDocumentSync": 2, "completionProvider": {"triggerCharacters": ["."]}, "hoverProvider": True}}})
    elif meth == "textDocument/completion":
        items = [{"label": "palavra%d" % i, "kind": 6} for i in range(200)]
        later({"jsonrpc": "2.0", "id": mid, "result": {"isIncomplete": False, "items": items}})
    elif meth == "textDocument/hover":
        later({"jsonrpc": "2.0", "id": mid, "result": {"contents": "lento"}})
    elif meth in ("textDocument/didOpen", "textDocument/didChange"):
        uri = m["params"]["textDocument"]["uri"]
        later({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": {"uri": uri, "diagnostics": [{"range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 3}}, "severity": 2, "message": "aviso lento"}]}})
    elif mid is not None and meth is not None:
        send({"jsonrpc": "2.0", "id": mid, "result": None})
