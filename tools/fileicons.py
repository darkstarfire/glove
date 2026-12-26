#!/usr/bin/env python3
"""Monta os ícones de arquivo embutidos no Glove Code (crates/code/data/fileicons.tar.gz).

Uso: tools/fileicons.py PASTA_DA_EXTENSAO_MATERIAL_ICON_THEME LICENCA_MIT LICENCA_APACHE

A pasta é a extensão "material-icon-theme" do Zed instalada (Arquivo ▸ Extensões…). Entram só os
ícones dos arquivos (as pastas são as do Glove) e a tabela de nomes e finais de arquivo, com as
licenças: os desenhos são do Material Icon Theme (MIT) e a tabela, da extensão do Zed (Apache 2.0).
"""
import io, json, os, sys, tarfile

src, mit, apache = sys.argv[1:4]
theme = json.load(open(os.path.join(src, 'icon_themes', 'material-icon-theme.json')))
t = theme['themes'][0]
# Nomes que a tabela usa sem o ícone na lista (o .gitignore, o .gitattributes) e o ícone dos
# arquivos sem tipo conhecido ("default", o que o Glove Code procura).
for key, svg in (('git', 'git'), ('template', 'template'), ('default', 'file')):
    if key not in t['file_icons'] and os.path.exists(os.path.join(src, 'icons', svg + '.svg')):
        t['file_icons'][key] = {'path': './icons/' + svg + '.svg'}
# Os do Eclipse e os scripts do Maven e do Gradle, que a tabela não conhece.
for stem, key in (('.classpath', 'xml'), ('.factorypath', 'xml'), ('mvnw', 'console'), ('gradlew', 'console')):
    if key in t['file_icons']:
        t['file_stems'].setdefault(stem, key)
used = set(t['file_suffixes'].values()) | set(t['file_stems'].values()) | {'default'}
icons = {k: v for k, v in t['file_icons'].items() if k in used}
out = {'name': 'Glove', 'themes': [{'name': 'Glove', 'appearance': 'light', 'file_icons': icons,
       'file_suffixes': t['file_suffixes'], 'file_stems': t['file_stems']}]}
dest = os.path.join(os.path.dirname(__file__), '..', 'crates', 'code', 'data', 'fileicons.tar.gz')
with tarfile.open(dest, 'w:gz') as tar:
    def add(name, data):
        info = tarfile.TarInfo(name); info.size = len(data); info.mtime = 0
        tar.addfile(info, io.BytesIO(data))
    add('theme.json', json.dumps(out, separators=(',', ':'), sort_keys=True).encode())
    for p in sorted({v['path'] for v in icons.values()}):
        add(p.lstrip('./'), open(os.path.join(src, p.lstrip('./')), 'rb').read())
    add('LICENSE-icons-MIT', open(mit, 'rb').read())
    add('LICENSE-table-Apache-2.0', open(apache, 'rb').read())
print(dest, os.path.getsize(dest) // 1024, 'KB,', len(icons), 'ícones')
