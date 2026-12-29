#!/usr/bin/env python3
"""pam_glove.so for real (inside box.sh): each way of a login with a finger and without."""
import os, socket, subprocess, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pam_client import authenticate, SECRET

Q = "glove-auth-method:"


def reader(*cmds):
    for c in cmds:
        for _ in range(200):
            try:
                s = socket.socket(socket.AF_UNIX); s.connect(os.environ["GLOVE_FPRINT_SOCK"]); break
            except OSError:
                time.sleep(0.02)
        s.sendall(c.encode()); s.close()


def login(plan, password="glove", rhost=None):
    """plan: state -> the answer (or a function that does something and gives it)."""
    seen, times, t0 = [], {}, time.time()

    def answer(style, text):
        times.setdefault(text, time.time() - t0)
        if style == SECRET:
            seen.append("PASSWORD")
            times["PASSWORD"] = time.time() - t0
            return password
        state = text[len(Q):]
        if not seen or seen[-1] != state:
            seen.append(state)
        a = plan(state)
        times["last"] = time.time() - t0
        return a

    rc = authenticate("glove-login", "root", answer, rhost)
    return rc, seen, times, time.time() - t0


def check(name, ok, *info):
    print("ok  " if ok else "FAIL", name, *info)
    global bad
    bad |= not ok


bad = False
wait = lambda s: "fingerprint"

rc, seen, t, _ = login(wait)
check("no finger enrolled: the password", rc == 0 and seen == ["start", "PASSWORD"], seen, "%.2f s" % t["PASSWORD"])

p = subprocess.Popen(["fprintd-enroll", "-f", "right-index-finger", "root"], stdout=subprocess.PIPE, text=True)
for line in p.stdout:
    if "Enrolling" in line or "enroll-stage-passed" in line:
        reader("SCAN right")
p.wait()
check("enrolled", p.returncode == 0)

rc, seen, t, _ = login(lambda s: "password")
check("the password at once", rc == 0 and seen == ["start", "PASSWORD"], "%.2f s" % t["PASSWORD"])
rc, seen, t, _ = login(lambda s: "password", "wrong")
check("a wrong password is refused", rc != 0, "PAM", rc)
rc, seen, t, _ = login(lambda s: "root")
check("who does not know the question gets the password", rc == 0 and seen[-1] == "PASSWORD")

scanned = []
def scan(print_):
    def f(s):
        if s == "waiting" and not scanned:
            scanned.append(1); reader("SCAN " + print_)
        return "fingerprint"
    return f
rc, seen, t, total = login(scan("right"))
check("the finger enters", rc == 0 and "PASSWORD" not in seen, seen, "%.2f s" % total)

sent, missed = [0], [0]
def wrong(s):
    missed[0] += s == "nomatch"
    if s == "waiting" and sent[0] == missed[0]:
        sent[0] += 1; reader("SCAN other")
    return "fingerprint"
rc, seen, t, _ = login(wrong, "wrong")
check("three wrong fingers: the password", rc != 0 and seen.count("nomatch") == 3 and seen[-1] == "PASSWORD", seen)

n = [0]
def changes_mind(s):
    n[0] += s == "waiting"
    return "password" if n[0] > 5 else "fingerprint"
rc, seen, t, _ = login(changes_mind)
check("choosing the password while waiting", rc == 0 and t["PASSWORD"] - t["last"] < 0.3, "%.3f s" % (t["PASSWORD"] - t["last"]))
time.sleep(0.2)
check("and the reader goes free", subprocess.run(["pgrep", "-f", "glove-fingerprint-[c]heck"], stdout=subprocess.DEVNULL).returncode != 0)

rc, seen, t, _ = login(wait, rhost="10.0.0.1")
check("from another computer: only the password", rc == 0 and seen == ["PASSWORD"])

first = []
def unplug(s):
    if s == "waiting" and not first:
        first.append(1); reader("UNPLUG")
    return "fingerprint"
rc, seen, t, _ = login(unplug)
check("the reader goes away: the password", rc == 0 and seen[-1] == "PASSWORD", seen)

subprocess.run(["pkill", "-f", "fprintd -t"])
time.sleep(0.3)
rc, seen, t, _ = login(wait)
check("fprintd stopped: the password", rc == 0 and seen[-1] == "PASSWORD", "%.2f s" % t["PASSWORD"])
sys.exit(bad)
