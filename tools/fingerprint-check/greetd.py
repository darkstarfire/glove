#!/usr/bin/env python3
"""A greetd for the box (box.sh): the protocol and the way of the real one (0.10.3), where the
PAM transaction runs in a process of its own and is killed when the login is given up.

    greetd.py SOCKET     prints each message, and "SESSION user cmd" when one would start
"""
import json, os, signal, socket, struct, sys, threading

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pam_client import authenticate

KIND = {1: "secret", 2: "visible", 3: "error", 4: "info"}


class Session:
    def __init__(self, user):
        self.user, self.ok = user, False
        (a, b), (c, d) = os.pipe(), os.pipe()
        self.pid = os.fork()
        if self.pid == 0:
            os.close(a); os.close(d)
            out, inp = os.fdopen(b, "w", buffering=1), os.fdopen(c)

            def answer(style, text):
                print(json.dumps([KIND[style], text]), file=out)
                line = inp.readline()
                return json.loads(line) if line else None

            rc = authenticate("glove-login", user, answer)
            print(json.dumps(["end", rc]), file=out)
            os._exit(0)
        os.close(b); os.close(c)
        self.out, self.inp = os.fdopen(a), os.fdopen(d, "w", buffering=1)

    def next(self):
        kind, text = json.loads(self.out.readline() or '["end", 1]')
        if kind != "end":
            return {"type": "auth_message", "auth_message_type": kind, "auth_message": text}
        self.ok = text == 0
        return {"type": "success"} if self.ok else {"type": "error", "error_type": "auth_error", "description": f"PAM {text}"}

    def cancel(self):
        os.kill(self.pid, signal.SIGKILL)
        os.waitpid(self.pid, 0)


session = None


def attend(c):
    global session
    while True:
        h = c.recv(4, socket.MSG_WAITALL)
        if len(h) < 4:
            # The login screen ended (the real greetd starts it all again).
            if session:
                session.cancel()
                session = None
            return
        m = json.loads(c.recv(struct.unpack("=I", h)[0], socket.MSG_WAITALL))
        t = m["type"]
        if t == "create_session":
            if session:
                r = {"type": "error", "error_type": "error", "description": "a session is already being configured"}
            else:
                session = Session(m["username"]); r = session.next()
        elif t == "post_auth_message_response" and session:
            session.inp.write(json.dumps(m.get("response")) + "\n"); session.inp.flush()
            r = session.next()
        elif t == "start_session" and session and session.ok:
            print("SESSION", session.user, " ".join(m["cmd"]), flush=True); r = {"type": "success"}
            session = None
        elif t == "cancel_session":
            if session:
                session.cancel()
            session = None; r = {"type": "success"}
        else:
            r = {"type": "error", "error_type": "error", "description": "no session"}
        if t in ("create_session", "cancel_session", "start_session") or r["type"] != "auth_message":
            print(t, "->", r.get("auth_message", r.get("description", r["type"])), flush=True)
        b = json.dumps(r, separators=(",", ":")).encode()
        c.sendall(struct.pack("=I", len(b)) + b)


s = socket.socket(socket.AF_UNIX)
s.bind(sys.argv[1]); s.listen()
while True:
    threading.Thread(target=attend, args=(s.accept()[0],), daemon=True).start()
