"""The summary of tools/cpu-audit: the apps by CPU pixels per frame, and the places in the
code that paint the most on the CPU across all of them.

    python3 tools/cpu-audit/report.py OUT_DIR
"""
import collections
import pathlib
import re
import sys

out = pathlib.Path(sys.argv[1])
apps = []
sites = collections.Counter()
where = collections.defaultdict(set)
for f in sorted(out.glob("*.txt")):
    if f.name == "resumo.txt":
        continue
    text = f.read_text()
    phases = re.findall(r"fase (\w+): (\d+) quadros, ([\d.]+) ms em media, ([\d.]+) ms no pior, (\d+) pixels", text)
    if not phases:
        continue
    px = max(int(p[4]) for p in phases)
    worst = max(float(p[3]) for p in phases)
    avg = sum(float(p[2]) * int(p[1]) for p in phases) / sum(int(p[1]) for p in phases)
    apps.append((px, worst, avg, f.stem))
    for m in re.finditer(r"cpu\s+(\d+) px/quadro\s+\d+ vezes  (.*)", text):
        sites[m.group(2)] += int(m.group(1))
        where[m.group(2)].add(f.stem)

lines = ["app                     pixels da CPU/quadro (pior fase)   pior quadro   quadro medio"]
for px, worst, avg, name in sorted(apps, reverse=True):
    lines.append(f"{name:<24}{px:>14}                     {worst:>7.1f} ms   {avg:>7.1f} ms")
lines.append("")
lines.append("onde mais se pinta na CPU (soma dos pixels por quadro de todos os apps):")
for site, px in sites.most_common(30):
    lines.append(f"{px:>10}  {site}   [{', '.join(sorted(where[site]))[:80]}]")
report = "\n".join(lines)
(out / "resumo.txt").write_text(report + "\n")
print(report)
