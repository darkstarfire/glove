#!/usr/bin/env python3
"""tools/code-bench: measures the Glove Code (code-01 1.1, code-03 1.3, code-05 1.2).

Generates the corpus (a file of 1 million lines, a file of 50 MB, a project of 5000 files,
and a small Go project whose language server is slow_lsp.py, answering after 500 ms), runs
gcode in the hidden test session (GLOVE_DEBUG_CTL), and for each case measures:
  - the window ready (from the start to the first frame);
  - the CPU time of the frame (p50/p99/max) while typing and while scrolling;
  - the memory (RSS) at the end;
  - the frames drawn while nothing happens (it should be 0);
  - the frame while the agent panel streams an answer (fake_agent.py, 200 chunks a second).
The times come from the Code itself (GLOVE_CODE_TRACE). Writes a text report (and --json).

Usage: tools/code-bench/bench.py [--session DIR] [--only NAME,...] [--json FILE]
The hidden session must be running (target/hidden-session/sess.sh).
"""
import argparse, json, os, shutil, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
EXE = os.path.join(REPO, "target/release/glove-apps")


def ctl(k, cmd, pause=0.0):
    # The session reads the file every 100 ms and removes it: appended, nothing is lost.
    with open(os.path.join(k, "rt/glove-ctl"), "a") as f:
        f.write(cmd + "\n")
    if pause:
        time.sleep(pause)


def test_pids():
    """The gcode of this repo's target/release (never another one)."""
    out = []
    for p in os.listdir("/proc"):
        if not p.isdigit():
            continue
        try:
            exe = os.readlink(f"/proc/{p}/exe")
            cmd = open(f"/proc/{p}/cmdline", "rb").read().split(b"\0")[0]
        except OSError:
            continue
        if exe.startswith(EXE) and os.path.basename(cmd.decode(errors="replace")) == "gcode":
            out.append(int(p))
    return out


def stop_test_gcode():
    for p in test_pids():
        try:
            os.kill(p, 15)
        except OSError:
            pass
    for _ in range(30):
        if not test_pids():
            return
        time.sleep(0.1)
    # Text changed by the bench keeps a window asking to save: it goes anyway.
    for p in test_pids():
        try:
            os.kill(p, 9)
        except OSError:
            pass
    time.sleep(0.3)


def rss_kb(pid):
    try:
        for line in open(f"/proc/{pid}/status"):
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
    except OSError:
        pass
    return 0


# The corpus


def gen_corpus(base):
    os.makedirs(base, exist_ok=True)
    big = os.path.join(base, "million.rs")
    if not os.path.exists(big):
        with open(big, "w") as f:
            for i in range(1_000_000):
                if i % 10 == 0:
                    f.write(f"fn funcao_{i}(a: i32, b: i32) -> i32 {{\n")
                elif i % 10 == 9:
                    f.write("}\n")
                else:
                    f.write(f"    let v{i} = a * {i} + b; // uma linha do corpus\n")
    large = os.path.join(base, "fifty.txt")
    if not os.path.exists(large):
        line = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor. " * 2 + "\n"
        n = 50 * 1024 * 1024 // len(line)
        with open(large, "w") as f:
            f.write(line * n)
    proj = os.path.join(base, "project")
    if not os.path.exists(os.path.join(proj, "done")):
        for d in range(50):
            dd = os.path.join(proj, f"modulo{d:02}")
            os.makedirs(dd, exist_ok=True)
            for i in range(100):
                with open(os.path.join(dd, f"arquivo{i:03}.rs"), "w") as f:
                    f.write(f"pub fn f{i}() -> u32 {{\n    {i}\n}}\n")
        with open(os.path.join(proj, "main.rs"), "w") as f:
            f.write("fn main() {\n    println!(\"5000 arquivos\");\n}\n")
        open(os.path.join(proj, "done"), "w").close()
    slow = os.path.join(base, "slow")
    os.makedirs(slow, exist_ok=True)
    with open(os.path.join(slow, "go.mod"), "w") as f:
        f.write("module lento\n\ngo 1.21\n")
    with open(os.path.join(slow, "main.go"), "w") as f:
        f.write("package main\n\nimport \"fmt\"\n\nfunc main() {\n" + "\tfmt.Println(\"linha\")\n" * 200 + "}\n")
    return {"million": big, "fifty": large, "project": proj, "slow": slow}


# One run of the Code


class Run:
    def __init__(self, k, home, trace, args):
        self.k, self.trace = k, trace
        if os.path.exists(trace):
            os.remove(trace)
        env = {
            "XDG_RUNTIME_DIR": os.path.join(k, "rt"),
            "WAYLAND_DISPLAY": "wayland-1",
            "HOME": home,
            "PATH": os.path.join(REPO, "target/release") + ":/usr/bin:/bin",
            "GLOVE_CODE_TRACE": trace,
            "LANG": os.environ.get("LANG", "C.UTF-8"),
        }
        self.t0 = time.monotonic()
        subprocess.Popen([os.path.join(REPO, "target/release/gcode"), "-n"] + args, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        self.ready = None
        while time.monotonic() - self.t0 < 120:
            if self.frames():
                self.ready = time.monotonic() - self.t0
                break
            time.sleep(0.01)
        pids = test_pids()
        self.pid = max(pids) if pids else None

    def frames(self):
        """(window, microseconds, ms, kind) of every pass written so far (kind A: the
        preparation of the frame, only noted; P: a region painted)."""
        try:
            lines = open(self.trace).read().splitlines()
        except OSError:
            return []
        out = []
        for l in lines:
            p = l.split()
            if len(p) == 5 and p[0] == "F":
                out.append((int(p[1]), int(p[2]), int(p[3]), p[4]))
        return out

    def flush(self):
        # The frames of what was just done end (the mouse moves draw one more).
        time.sleep(0.25)
        ctl(self.k, "move 700 420", 0.1)
        ctl(self.k, "move 702 420", 0.4)

    def during(self, act):
        """The times (µs) of what `act` does: of the preparation of each frame (the passes
        that note), and of each pass that paints."""
        self.flush()
        before = len(self.frames())
        act()
        self.flush()
        got = self.frames()[before:]
        return [f[1] for f in got if f[3] == "A"], [f[1] for f in got if f[3] == "P"]

    def idle(self, secs=5.0):
        ctl(self.k, "move 1240 780", 0.1)
        time.sleep(2.0)
        self.flush()
        ctl(self.k, "move 1240 780", 0.1)
        time.sleep(1.0)
        before = len(self.frames())
        time.sleep(secs)
        n = len(self.frames()) - before
        return n / secs


def pct(v, p):
    if not v:
        return 0.0
    v = sorted(v)
    return v[min(len(v) - 1, int(round(p / 100.0 * (len(v) - 1))))] / 1000.0


def typing(k, text, cps=30):
    for ch in text:
        if ch == "\n":
            ctl(k, "key enter")
        else:
            ctl(k, "type " + ch)
        time.sleep(1.0 / cps)


def scrolling(k, n=60):
    for i in range(n):
        ctl(k, "scroll 12" if i < n // 2 else "scroll -12")
        time.sleep(1.0 / 30)


def agent_stream(k):
    # The panel of the agent opens, a message goes and the fake agent answers for 5 s.
    ctl(k, "key ctrl+alt+i", 1.0)
    ctl(k, "type oi", 0.3)
    ctl(k, "key enter")
    time.sleep(6.0)


def case(k, home, name, args, settle, do_type=True, do_scroll=True, text=None, agent=False):
    stop_test_gcode()
    r = Run(k, home, f"/tmp/code-bench-{os.getpid()}-{name}.trace", args)
    res = {"case": name, "ready_s": r.ready}
    if r.ready is None:
        res["error"] = "a janela não abriu"
        stop_test_gcode()
        return res
    time.sleep(settle)
    ctl(k, "move 700 300", 0.1)
    ctl(k, "click", 0.5)
    if agent:
        a, ap = r.during(lambda: agent_stream(k))
        res.update(agent_n=len(a), agent_p50=pct(a, 50), agent_p99=pct(a, 99), agent_max=pct(a, 100), agent_paint_p99=pct(ap, 99))
        do_type = do_scroll = False
    if do_type:
        t, tp = r.during(lambda: typing(k, text or "let soma = valor + 1; // digitado pelo code-bench\n" * 3))
        res.update(type_n=len(t), type_p50=pct(t, 50), type_p99=pct(t, 99), type_max=pct(t, 100), type_paint_p99=pct(tp, 99))
    if do_scroll:
        s, sp = r.during(lambda: scrolling(k))
        res.update(scroll_n=len(s), scroll_p50=pct(s, 50), scroll_p99=pct(s, 99), scroll_max=pct(s, 100), scroll_paint_p99=pct(sp, 99))
    res["idle_fps"] = r.idle()
    if name == "slow-lsp":
        res["slow_server"] = any("slow_lsp.py" in open(f"/proc/{p}/cmdline", "rb").read().decode(errors="replace") for p in os.listdir("/proc") if p.isdigit() and os.path.exists(f"/proc/{p}/cmdline"))
    res["rss_mb"] = rss_kb(r.pid) / 1024.0 if r.pid else 0.0
    ctl(k, "key ctrl+z")
    stop_test_gcode()
    try:
        os.remove(r.trace)
    except OSError:
        pass
    return res


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--session", default=os.path.join(REPO, "target/hidden-session"))
    ap.add_argument("--corpus", default=os.path.join(REPO, "target/code-bench"))
    ap.add_argument("--only", default="")
    ap.add_argument("--json")
    # code-06: a web project (Next with TypeScript, ESLint and Tailwind, its node_modules
    # installed) typed with the real servers, those installed in the hidden session.
    ap.add_argument("--web", default="")
    a = ap.parse_args()
    k = a.session
    if not os.path.exists(os.path.join(k, "rt/wayland-1")):
        sys.exit(f"a sessão oculta não está rodando ({k}/sess.sh)")
    if not os.path.exists(EXE):
        sys.exit("falta o target/release/glove-apps (cargo build --release -p glove-apps)")
    c = gen_corpus(a.corpus)
    # Its own home: the settings of the bench (the slow server for Go), the session's untouched.
    home = os.path.join(a.corpus, "home")
    conf = os.path.join(home, ".config/glove/code")
    os.makedirs(conf, exist_ok=True)
    with open(os.path.join(conf, "settings.json"), "w") as f:
        json.dump({"auto_install_language_servers": False, "restore_on_startup": "none", "cursor_blink": False, "lsp": {"go": {"binary": {"path": sys.executable, "arguments": [os.path.join(HERE, "slow_lsp.py")]}}}, "agent_servers": {"Fake": {"command": sys.executable, "args": [os.path.join(HERE, "fake_agent.py")]}}}, f)
    for d in ("fonts", ".fonts"):
        src = os.path.join(k, "sess/home", d)
        if os.path.isdir(src) and not os.path.exists(os.path.join(home, d)):
            shutil.copytree(src, os.path.join(home, d))
    cases = [
        ("million", [c["million"]], 3.0, {}),
        ("fifty", [c["fifty"]], 3.0, {"text": "palavra " * 20}),
        ("project", [c["project"], os.path.join(c["project"], "main.rs")], 3.0, {}),
        ("slow-lsp", [c["slow"], os.path.join(c["slow"], "main.go")], 3.0, {"text": "\tfmt.Pr" + "intln(\"x\")\n\tfmt." * 6 + "P\n"}),
        ("agent", [c["project"], os.path.join(c["project"], "main.rs")], 2.0, {"agent": True}),
    ]
    if a.web:
        page = next((os.path.join(a.web, p) for p in ("src/app/page.tsx", "app/page.tsx", "src/App.tsx") if os.path.exists(os.path.join(a.web, p))), None)
        servers = os.path.join(k, "sess/home/.local/share/glove/code/servers")
        mine = os.path.join(home, ".local/share/glove/code/servers")
        if page and os.path.isdir(servers) and not os.path.exists(mine):
            os.makedirs(os.path.dirname(mine), exist_ok=True)
            os.symlink(servers, mine)
        if page:
            cases.append(("web", [a.web, page], 25.0, {"text": "<div className=\"flex items-center p-4 text-sm\">" * 4 + "\n"}))
    only = set(filter(None, a.only.split(",")))
    out = []
    for name, args, settle, kw in cases:
        if only and name not in only:
            continue
        print(f"… {name}", file=sys.stderr, flush=True)
        out.append(case(k, home, name, args, settle, **kw))
    print(report(out))
    if a.json:
        with open(a.json, "w") as f:
            json.dump(out, f, indent=1)


def report(rows):
    lines = ["code-bench: o preparo do quadro na CPU (ms), a memória e os quadros parado", ""]
    lines.append(f"{'caso':<10} {'pronta':>7} {'digitar p50/p99/máx':>22} {'rolar p50/p99/máx':>22} {'pintar p99':>11} {'parado':>7} {'memória':>9}")
    for r in rows:
        if "error" in r:
            lines.append(f"{r['case']:<10} {r['error']}")
            continue
        if "agent_n" in r:
            t = f"{r['agent_p50']:.1f}/{r['agent_p99']:.1f}/{r['agent_max']:.1f}"
        else:
            t = f"{r.get('type_p50', 0):.1f}/{r.get('type_p99', 0):.1f}/{r.get('type_max', 0):.1f}" if "type_n" in r else "-"
        s = f"{r.get('scroll_p50', 0):.1f}/{r.get('scroll_p99', 0):.1f}/{r.get('scroll_max', 0):.1f}" if "scroll_n" in r else "-"
        pp = f"{max(r.get('type_paint_p99', 0), r.get('scroll_paint_p99', 0), r.get('agent_paint_p99', 0)):.1f}"
        lines.append(f"{r['case']:<10} {r['ready_s']:>6.2f}s {t:>22} {s:>22} {pp:>11} {r['idle_fps']:>5.1f}/s {r['rss_mb']:>7.0f}MB" + ("" if r.get("slow_server", True) else "  (sem o servidor lento!)"))
    lines += ["", "pronta: do início ao primeiro quadro; digitar e rolar: o preparo de cada quadro (a meta é",
              "p99 ≤ 8 ms; no caso agent, a coluna de digitar é o agente respondendo, 200 trechos por",
              "segundo); pintar: cada região pintada (na CPU quando a GPU é emulada, como na sessão",
              "oculta); parado: quadros por segundo sem nada acontecer (a meta é 0)."]
    return "\n".join(lines)


if __name__ == "__main__":
    main()
