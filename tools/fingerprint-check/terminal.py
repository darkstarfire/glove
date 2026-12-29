#!/usr/bin/env python3
"""terminal.py: sudo in a terminal, with the finger or the password in the same line (inside
box.sh, with SUDO=1 and PASSWD, after `fprintd-enroll` of ana)."""
import os, pty, select, signal, socket, subprocess, sys, time

ASK, bad = b"Encoste o dedo", 0


def scan(c):
    s = socket.socket(socket.AF_UNIX); s.connect(os.environ["GLOVE_FPRINT_SOCK"]); s.sendall(c.encode()); s.close()


def run(args, plan, lang="pt_BR.UTF-8", limit=12):
    """Runs args in a terminal. plan: [(text to wait for, what to do)]. What came, its exit code."""
    pid, fd = pty.fork()
    if pid == 0:
        os.environ["LANG"] = lang
        for v in ("LC_ALL", "LC_MESSAGES"): os.environ.pop(v, None)
        os.execvp(args[0], args)
    out, at, t = b"", 0, time.time()
    while time.time() - t < limit:
        if select.select([fd], [], [], 0.05)[0]:
            try: d = os.read(fd, 4096)
            except OSError: break
            if not d: break
            out += d
        if plan and plan[0][0] in out[at:]:
            at = out.index(plan[0][0], at) + len(plan[0][0])
            do = plan.pop(0)[1]
            time.sleep(0.3)
            os.write(fd, do) if isinstance(do, bytes) else do()
    else:
        os.kill(pid, signal.SIGKILL)
    return out, os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1])


def check(what, ok, seen=""):
    global bad
    print("ok  " if ok else "FAIL", what, "" if ok else seen, flush=True)
    bad |= not ok


p = subprocess.Popen(["fprintd-enroll", "-f", "right-index-finger", "ana"], stdout=subprocess.DEVNULL); time.sleep(0.6)
while p.poll() is None:
    try: scan("SCAN right")
    except OSError: pass
    time.sleep(0.15)
right, wrong = lambda: scan("SCAN right"), lambda: scan("SCAN other")
S = ["sudo", "-k", "echo", "RAN"]
o, c = run(S, [(ASK, right)]); check("the finger", b"RAN" in o and b"Digital reconhecida" in o and c == 0, o)
o, c = run(S, [(ASK, b"glove\n")]); check("the password in the same line, not asked again", b"RAN" in o and c == 0 and b"senha para" not in o and b"glove" not in o, o)
o, c = run(S, [(ASK, b"no\n"), (ASK, b"glove\n")]); check("a wrong password, and the right one", b"RAN" in o and c == 0, o)
o, c = run(S, [(ASK, b"\n"), (b"para ana: ", b"glove\n")]); check("only Enter: the question of sudo", b"RAN" in o and c == 0, o)
o, c = run(S, [(ASK, b"\x03")], limit=6); check("Ctrl+C gives up", b"RAN" not in o and b"para ana" not in o and b"PAM" not in o and c in (-2, 130), (o, c))
o, c = run(S, [(ASK, wrong), (b"reconhecido", wrong), (b"reconhecido", wrong), (b"para ana: ", b"glove\n")]); check("three wrong fingers: the password", b"RAN" in o and c == 0, o)
o, c = run(S, [(ASK, wrong), (b"reconhecido", right)]); check("a wrong finger, and the right one", b"RAN" in o and c == 0, o)
o, c = run(S, [(b"Touch the finger", right)], lang="en_US.UTF-8"); check("in English", b"RAN" in o and b"recognized" in o, o)
o, c = run(["sudo", "-k", "-i", "echo", "RAN"], [(ASK, right)]); check("sudo -i", b"RAN" in o and c == 0, o)
o, c = run(["sh", "-c", "echo glove | sudo -S -k -p '' echo RAN"], []); check("sudo -S does not wait", b"RAN" in o and ASK not in o and c == 0, o)
t = time.time(); o, c = run(["sudo", "-k", "-n", "true"], []); check("sudo -n does not wait", c == 1 and ASK not in o and time.time() - t < 2, (o, c))
o, c = run(["sh", "-c", "stty -a >/tmp/b$$; sudo -k true; stty -a | cmp - /tmp/b$$ && echo SAME; rm /tmp/b$$"], [(ASK, right)]); check("the terminal is left as it was", b"SAME" in o, o)
o, c = run(["bash", "-c", "sudo -k true; read -t 1 x; echo \"LEFT[$x]\""], [(ASK, b"glo"), (b"", right)]); check("half a password does not go to the shell", b"LEFT[]" in o and b"glo" not in o, o)
seat = "/run/systemd/sessions"
for f in os.listdir(seat): open(f"{seat}/{f}", "w").write("REMOTE=1\n")
o, c = run(S, [(b"para ana: ", b"glove\n")]); check("from another computer: only the password", b"RAN" in o and ASK not in o, o)
for f in os.listdir(seat): open(f"{seat}/{f}", "w").write("REMOTE=0\n")
subprocess.run(["fprintd-delete", "ana"], stdout=subprocess.DEVNULL)
o, c = run(S, [(b"para ana: ", b"glove\n")]); check("no finger enrolled: as always", b"RAN" in o and ASK not in o, o)
sys.exit(bad)
