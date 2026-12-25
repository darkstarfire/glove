#!/usr/bin/env python3
"""A fake ACP agent for the code-bench: each message is answered with 200 chunks a second for
five seconds (Markdown with code blocks), a tool call and a plan, as a busy agent does."""
import json, sys, time

def send(m):
    sys.stdout.write(json.dumps(m) + "\n")
    sys.stdout.flush()

def update(sid, u):
    send({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid, "update": u}})

WORDS = "o agente escreve uma resposta longa com `código`, **negrito** e listas ".split()

for line in sys.stdin:
    try:
        m = json.loads(line)
    except ValueError:
        continue
    mid, method, p = m.get("id"), m.get("method"), m.get("params", {})
    if method == "initialize":
        send({"jsonrpc": "2.0", "id": mid, "result": {"protocolVersion": 1, "agentCapabilities": {"promptCapabilities": {"embeddedContext": True}}, "authMethods": [], "agentInfo": {"name": "fake", "title": "Fake agent"}}})
    elif method == "session/new":
        send({"jsonrpc": "2.0", "id": mid, "result": {"sessionId": "bench", "modes": {"currentModeId": "default", "availableModes": [{"id": "default", "name": "Manual"}]}}})
    elif method == "session/prompt":
        sid = p["sessionId"]
        update(sid, {"sessionUpdate": "plan", "entries": [{"content": "Ler o código", "priority": "high", "status": "completed"}, {"content": "Responder", "priority": "high", "status": "in_progress"}]})
        update(sid, {"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Read main.rs", "kind": "read", "status": "in_progress"})
        update(sid, {"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": "fn main() {}\n" * 20}}]})
        n = 0
        start = time.time()
        while time.time() - start < 5.0:
            n += 1
            if n % 40 == 0:
                text = "\n\n```rust\nfn exemplo_%d() -> u32 {\n    %d\n}\n```\n\n- item %d\n" % (n, n, n)
            else:
                text = WORDS[n % len(WORDS)] + " "
            update(sid, {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}})
            time.sleep(1.0 / 200)
        send({"jsonrpc": "2.0", "id": mid, "result": {"stopReason": "end_turn"}})
    elif mid is not None:
        send({"jsonrpc": "2.0", "id": mid, "result": {}})
