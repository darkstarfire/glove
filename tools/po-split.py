#!/usr/bin/env python3
"""Separa as traduções de um crate (para levá-lo a outro repositório).

Uso: tools/po-split.py CATALOGO.po PASTA_DO_CRATE [PASTA...]  > novo.po

Escreve as entradas do catálogo cujo texto em português (msgid) aparece como texto entre
aspas no código das pastas (os tr!("…") e os textos passados a tr_dyn), na ordem do catálogo.
"""
import os, re, sys

def entries(path):
    out, cur = [], None
    for line in open(path, encoding='utf-8'):
        if line.startswith('msgid '):
            cur = {'id': [line[6:].strip()], 'str': [], 'lines': [line]}
            out.append(cur)
            mode = 'id'
        elif line.startswith('msgstr ') and cur:
            cur['str'].append(line[7:].strip()); cur['lines'].append(line); mode = 'str'
        elif line.startswith('"') and cur:
            cur[mode].append(line.strip()); cur['lines'].append(line)
        elif line.startswith('#') or not line.strip():
            continue
    return out

def unquote(parts):
    return ''.join(eval(p) for p in parts)

catalog, dirs = sys.argv[1], sys.argv[2:]
text = ''
for d in dirs:
    for root, _, files in os.walk(d):
        for f in files:
            if f.endswith('.rs'):
                text += open(os.path.join(root, f), encoding='utf-8').read()
literals = set()
for m in re.finditer(r'"((?:[^"\\]|\\.)*)"', text):
    try:
        literals.add(eval('"' + m.group(1) + '"'))
    except Exception:
        literals.add(m.group(1))
sys.stdout.write('msgid ""\nmsgstr ""\n"Content-Type: text/plain; charset=UTF-8\\n"\n"Language: en\\n"\n')
n = 0
for e in entries(catalog):
    k = unquote(e['id'])
    if k and k in literals:
        sys.stdout.write('\n' + ''.join(e['lines']))
        n += 1
print(n, 'traduções', file=sys.stderr)
