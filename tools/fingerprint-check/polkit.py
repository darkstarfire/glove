#!/usr/bin/env python3
"""The password window's side of polkit (inside box.sh): polkit's own helper with the PAM service
of Glove. The daemon is a mock that only writes down who was authenticated. The program that
asks is this one, under the name glove-auth (a copy of the interpreter) and under its own."""
import os, re, shutil, subprocess, sys, tempfile, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
HELPER = "/usr/lib/polkit-1/polkit-agent-helper-1"
Q = "PAM_PROMPT_ECHO_ON glove-auth-method:"


def ask(plan, password="glove", user="root"):
    p = subprocess.Popen([HELPER, user], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, bufsize=1)
    p.stdin.write("cookie-1\n")
    seen, end = [], None
    for l in p.stdout:
        l = l.rstrip("\n")
        if l.startswith(Q):
            state = l[len(Q):]
            if not seen or seen[-1] != state:
                seen.append(state)
            p.stdin.write(plan(state) + "\n")
        elif l.startswith("PAM_PROMPT"):
            seen.append("PASSWORD")
            p.stdin.write(password + "\n")
        elif l in ("SUCCESS", "FAILURE"):
            end = l
            break
    p.stdin.close(); p.wait()
    return end, seen


def main():
    from pam_client import authenticate  # noqa: F401 (the same folder; fails early if missing)
    import socket

    def reader(c):
        s = socket.socket(socket.AF_UNIX); s.connect(os.environ["GLOVE_FPRINT_SOCK"]); s.sendall(c.encode()); s.close()

    bad = False

    def check(name, ok, *info):
        nonlocal bad
        print("ok  " if ok else "FAIL", name, *info)
        bad |= not ok

    glove = sys.argv[1] == "glove"
    if not glove:
        end, seen = ask(lambda s: "fingerprint")
        check("another program: only the password, without the question", end == "SUCCESS" and seen == ["PASSWORD"], end, seen)
        return bad
    end, seen = ask(lambda s: "password")
    check("the password at once", end == "SUCCESS" and seen == ["start", "PASSWORD"], end, seen)
    # Requests that somebody else could start, waiting for a touch of the administrator.
    go = lambda s: "fingerprint"
    end, seen = ask(go, user="ana")
    check("in the name of another account: only the password", seen == ["PASSWORD"], end, seen)
    seat = "/run/systemd/seats/seat0"
    was = open(seat).read()
    open(seat, "w").write("ACTIVE=2\nACTIVE_UID=1002\n")
    end, seen = ask(go)
    check("another account at the screen: only the password", seen == ["PASSWORD"], end, seen)
    open(seat, "w").write(was)
    m = re.search(r"/session-([^/]*)\.scope", open("/proc/self/cgroup").read())
    if m:
        f = "/run/systemd/sessions/" + m[1]
        open(f, "w").write("REMOTE=1\n")
        end, seen = ask(go)
        check("from a remote session: only the password", seen == ["PASSWORD"], end, seen)
        open(f, "w").write("REMOTE=0\n")
    else:
        print("--   from a remote session: not tested (this terminal is not in a session of logind)")
    end, seen = ask(lambda s: "password", "no")
    check("a wrong password", end == "FAILURE", end, seen)

    def right(s, st={"t": 0}):
        if s == "waiting" and not st["t"]:
            st["t"] = 1; reader("SCAN right")
        return "fingerprint"
    end, seen = ask(right)
    check("the finger", end == "SUCCESS" and "PASSWORD" not in seen, end, seen)
    n, misses = [0], [0]

    def wrong(s):
        misses[0] += s == "nomatch"
        if s == "waiting" and n[0] == 0 or s == "nomatch" and n[0] < 3:
            n[0] += 1; time.sleep(0.2); reader("SCAN other")
        return "fingerprint"
    end, seen = ask(wrong)
    check("three wrong fingers: the password", end == "SUCCESS" and seen[-1] == "PASSWORD" and misses[0] == 3, end, seen, misses[0])
    return bad


if len(sys.argv) > 1:
    sys.exit(main())
bus = os.environ["DBUS_SYSTEM_BUS_ADDRESS"]
subprocess.run(["busctl", f"--address={bus}", "call", "org.freedesktop.PolicyKit1", "/org/freedesktop/PolicyKit1/Authority", "org.freedesktop.DBus.Mock", "AddMethod", "sssss",
                "org.freedesktop.PolicyKit1.Authority", "AuthenticationAgentResponse2", "us(sa{sv})", "", ""], check=True, stdout=subprocess.DEVNULL)
p = subprocess.Popen(["fprintd-enroll", "-f", "right-index-finger", "root"], stdout=subprocess.PIPE, text=True)
import socket
for line in p.stdout:
    if "Enrolling" in line or "enroll-stage-passed" in line:
        s = socket.socket(socket.AF_UNIX); s.connect(os.environ["GLOVE_FPRINT_SOCK"]); s.sendall(b"SCAN right"); s.close()
p.wait()
d = tempfile.mkdtemp()
me = os.path.join(d, "glove-auth")
shutil.copy(os.path.realpath(sys.executable), me)
env = dict(os.environ, PYTHONHOME=sys.base_prefix)
rc = [subprocess.run([exe, "-W", "ignore", __file__, who], env=env).returncode for exe, who in ((sys.executable, "other"), (me, "glove"))]
shutil.rmtree(d)
sys.exit(any(rc))
