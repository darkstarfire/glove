#!/usr/bin/env python3
"""Generates crates/compositor/src/search/emoji.tsv: the table of the "Emoji and Symbols"
screen of the Quick Search, with names in Portuguese and in English.

Sources (Unicode License v3, https://www.unicode.org/license.txt):
  emoji-test.txt   https://unicode.org/Public/emoji/15.1/emoji-test.txt
  pt.xml, en.xml   https://raw.githubusercontent.com/unicode-org/cldr/release-45/common/annotations/
  pt-d.xml         .../release-45/common/annotationsDerived/pt.xml

Usage: tools/emoji-table.py DIR   (DIR holds emoji-test.txt, pt.xml, en.xml and pt-d.xml)

Columns, tab-separated: kind (e: emoji, drawn with the colour font; s: symbol, drawn with the
text font), the characters, the group (number), the name in Portuguese, the name in
English, other words (both languages), the five skin tones (space-separated, or empty).
"""
import re
import sys
import unicodedata
from pathlib import Path
from xml.etree import ElementTree

GROUPS = ["Smileys & Emotion", "People & Body", "Animals & Nature", "Food & Drink", "Travel & Places", "Activities", "Objects", "Symbols", "Flags"]
TONES = ["light skin tone", "medium-light skin tone", "medium skin tone", "medium-dark skin tone", "dark skin tone"]
SYMBOLS_GROUP = len(GROUPS)

# Symbols that are not emoji: (characters, Portuguese, English, other words).
SYMBOLS = [
    ("©", "direitos autorais", "copyright", "c"), ("®", "marca registrada", "registered", "r"), ("™", "marca comercial", "trade mark", "tm"),
    ("°", "grau", "degree", "temperatura"), ("º", "ordinal masculino", "masculine ordinal", "numero"), ("ª", "ordinal feminino", "feminine ordinal", ""),
    ("±", "mais ou menos", "plus-minus", ""), ("×", "vezes", "multiplication", "multiplicar"), ("÷", "dividido", "division", "dividir"),
    ("≠", "diferente", "not equal", ""), ("≈", "aproximadamente", "almost equal", "cerca"), ("≤", "menor ou igual", "less than or equal", ""),
    ("≥", "maior ou igual", "greater than or equal", ""), ("∞", "infinito", "infinity", ""), ("√", "raiz quadrada", "square root", ""),
    ("π", "pi", "pi", ""), ("µ", "micro", "micro", "mu"), ("Ω", "ohm", "ohm", "omega"), ("∑", "somatório", "summation", "soma sigma"),
    ("∆", "delta", "delta", "variacao"), ("‰", "por mil", "per mille", ""), ("½", "um meio", "one half", "metade"), ("¼", "um quarto", "one quarter", ""),
    ("¾", "três quartos", "three quarters", ""), ("¹", "elevado a um", "superscript one", ""), ("²", "ao quadrado", "superscript two", "elevado"),
    ("³", "ao cubo", "superscript three", "elevado"), ("€", "euro", "euro", "moeda"), ("£", "libra", "pound", "moeda"), ("¥", "iene", "yen", "moeda"),
    ("¢", "centavo", "cent", "moeda"), ("₿", "bitcoin", "bitcoin", "moeda"), ("→", "seta para a direita", "right arrow", ""),
    ("←", "seta para a esquerda", "left arrow", ""), ("↑", "seta para cima", "up arrow", ""), ("↓", "seta para baixo", "down arrow", ""),
    ("↔", "seta para os dois lados", "left right arrow", ""), ("⇒", "seta dupla para a direita", "double right arrow", "implica"),
    ("⇐", "seta dupla para a esquerda", "double left arrow", ""), ("↵", "seta de retorno", "return arrow", "enter"),
    ("…", "reticências", "ellipsis", "tres pontos"), ("—", "travessão", "em dash", ""), ("–", "meia-risca", "en dash", "traco"),
    ("«", "aspas angulares de abrir", "left guillemet", ""), ("»", "aspas angulares de fechar", "right guillemet", ""),
    ("“", "aspas de abrir", "left double quote", ""), ("”", "aspas de fechar", "right double quote", ""), ("‘", "aspa simples de abrir", "left single quote", ""),
    ("’", "aspa simples de fechar", "right single quote", "apostrofo"), ("•", "marcador", "bullet", "ponto"), ("·", "ponto mediano", "middle dot", ""),
    ("§", "parágrafo de lei", "section", "secao"), ("¶", "parágrafo", "pilcrow", ""), ("†", "adaga", "dagger", "cruz"), ("‡", "adaga dupla", "double dagger", ""),
    ("¿", "interrogação invertida", "inverted question mark", ""), ("¡", "exclamação invertida", "inverted exclamation mark", ""),
    ("✓", "marca de conferido", "check mark", "certo ok"), ("✗", "xis", "ballot x", "errado"), ("★", "estrela cheia", "black star", ""),
    ("☆", "estrela vazia", "white star", ""), ("♪", "nota musical", "eighth note", "musica"), ("♫", "notas musicais", "beamed notes", "musica"),
    ("⌘", "tecla comando", "command key", "mac"), ("⌥", "tecla opção", "option key", "alt"), ("⇧", "tecla shift", "shift key", "maiusculas"),
    ("⌃", "tecla control", "control key", "ctrl"), ("⏎", "tecla retorno", "return key", "enter"), ("⌫", "tecla apagar", "delete key", "backspace"),
    ("⎋", "tecla escape", "escape key", "esc"), ("⇥", "tecla tab", "tab key", ""), ("␣", "espaço", "space", "barra"),
    ("α", "alfa", "alpha", "grego"), ("β", "beta", "beta", "grego"), ("γ", "gama", "gamma", "grego"), ("λ", "lambda", "lambda", "grego"),
    ("θ", "teta", "theta", "grego"), ("φ", "fi", "phi", "grego"), ("ℓ", "litro", "script l", ""), ("№", "número", "numero sign", ""),
]


def plain(s):
    return s.replace("️", "")


def clean(s):
    return re.sub(r"\s+", " ", s.replace("\t", " ")).strip()


def fold(s):
    s = unicodedata.normalize("NFD", s.lower())
    return "".join(c for c in s if unicodedata.category(c) != "Mn")


def annotations(path):
    names, words = {}, {}
    for a in ElementTree.parse(path).getroot().iter("annotation"):
        cp = plain(a.get("cp"))
        if a.get("type") == "tts":
            names[cp] = clean(a.text)
        else:
            words[cp] = [clean(w) for w in a.text.split("|")]
    return names, words


def main(src):
    src = Path(src)
    pt_names, pt_words = annotations(src / "pt.xml")
    d_names, d_words = annotations(src / "pt-d.xml")
    pt_names.update(d_names)
    pt_words.update(d_words)
    _, en_words = annotations(src / "en.xml")
    entries, by_name, group = [], {}, None
    tones = {}
    for line in (src / "emoji-test.txt").read_text(encoding="utf-8").splitlines():
        if line.startswith("# group:"):
            group = line.split(":", 1)[1].strip()
            continue
        m = re.match(r"^([0-9A-F ]+?)\s*; fully-qualified\s*# \S+ E[\d.]+ (.+)$", line)
        if not m or group not in GROUPS:
            continue
        chars = "".join(chr(int(c, 16)) for c in m.group(1).split())
        name = m.group(2)
        if "skin tone" in name:
            # Only the ones of a single tone are offered as variants of the base.
            base, _, tone = name.partition(": ")
            if tone in TONES:
                tones.setdefault(base, {})[tone] = chars
            continue
        by_name[name] = len(entries)
        entries.append((chars, GROUPS.index(group), name))
    rows = []
    for chars, g, en in entries:
        key = plain(chars)
        pt = pt_names.get(key, en)
        seen = {fold(pt), fold(en)}
        words = []
        for w in pt_words.get(key, []) + en_words.get(key, []):
            if fold(w) not in seen:
                seen.add(fold(w))
                words.append(w)
        t = tones.get(en, {})
        variants = " ".join(t[x] for x in TONES) if len(t) == len(TONES) else ""
        rows.append(("e", chars, g, pt, en, " ".join(words), variants))
    for chars, pt, en, words in SYMBOLS:
        rows.append(("s", chars, SYMBOLS_GROUP, pt, en, words, ""))
    out = Path(__file__).resolve().parent.parent / "crates/compositor/src/search/emoji.tsv"
    out.write_text("".join("\t".join(str(c) for c in r) + "\n" for r in rows), encoding="utf-8")
    print(f"{len(rows)} rows ({sum(1 for r in rows if r[6])} with skin tones) -> {out}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
