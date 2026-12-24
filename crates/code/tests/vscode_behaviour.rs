//! What the editor does on each key, against what the VS Code does (task 1.1 of code-02).
//!
//! Each case is a text with marks, keys and the text expected: `|` is a cursor, `[` and `]`
//! are a selection (anchor at `[`, cursor at `]`). The keys are the editor's operations, by
//! name; `"t:x"` types `x` one char at a time. The cases come from the VS Code documentation
//! of basic editing and its default settings (auto close, Tab Out of the Zed, `editor.*`).

use glove_ui::code::{CodeDoc, Sel};

const PAIRS: &[(char, char)] = &[('(', ')'), ('[', ']'), ('{', '}'), ('"', '"'), ('\'', '\''), ('`', '`')];

/// The text and the selections of a marked text.
fn parse(marked: &str) -> (String, Vec<Sel>) {
    let mut text = String::new();
    let mut sels = Vec::new();
    let mut anchor = None;
    let mut n = 0usize;
    for c in marked.chars() {
        match c {
            '|' => sels.push(Sel::cursor(n)),
            '[' if anchor.is_none() && !in_text_bracket(marked) => anchor = Some(n),
            ']' if anchor.is_some() => sels.push(Sel::new(anchor.take().unwrap(), n)),
            _ => {
                text.push(c);
                n += 1;
            }
        }
    }
    (text, sels)
}

/// Brackets of the code itself are written `⟦ ⟧` in the cases that need both; plain `[` `]`
/// mark a selection. (No case mixes them, so this is always false.)
fn in_text_bracket(_: &str) -> bool {
    false
}

/// The text with the marks of its selections.
fn render(d: &CodeDoc) -> String {
    let text: Vec<char> = d.text().chars().collect();
    let mut out = String::new();
    for i in 0..=text.len() {
        for s in d.sels() {
            if s.is_empty() && s.head == i {
                out.push('|');
            } else if !s.is_empty() && s.start() == i {
                out.push('[');
            } else if !s.is_empty() && s.end() == i {
                out.push(']');
            }
        }
        if let Some(c) = text.get(i) {
            out.push(*c);
        }
    }
    out
}

fn run(d: &mut CodeDoc, key: &str) {
    if let Some(t) = key.strip_prefix("t:") {
        for c in t.chars() {
            d.type_char(c);
        }
        return;
    }
    if let Some(t) = key.strip_prefix("paste:") {
        d.paste(t);
        return;
    }
    match key {
        "bs" => d.backspace(false),
        "bs_word" => d.backspace(true),
        "del" => d.delete(false),
        "enter" => d.newline(),
        "tab" => {
            if !d.tab_out() {
                d.tab();
            }
        }
        "indent" => d.indent_lines(true),
        "outdent" => d.indent_lines(false),
        "comment" => d.toggle_comment("//"),
        "block_comment" => d.toggle_block_comment("/*", "*/"),
        "dup_down" => d.duplicate_lines(true),
        "move_up" => d.move_lines(true),
        "move_down" => d.move_lines(false),
        "delete_line" => d.delete_lines(),
        "line_below" => d.open_line(false),
        "line_above" => d.open_line(true),
        "join" => d.join_lines(),
        "sort" => d.sort_lines(false, false),
        "sort_desc" => d.sort_lines(true, false),
        "sort_unique" => d.sort_lines(false, true),
        "upper" => d.transform_case(0),
        "lower" => d.transform_case(1),
        "title" => d.transform_case(2),
        "trim" => d.trim_trailing_whitespace(),
        "grow" => d.grow_selection(),
        "shrink" => d.shrink_selection(),
        "bracket" => d.goto_bracket(),
        "undo" => {
            d.undo();
        }
        "left" => d.left(false, false),
        "home" => d.home(false, false),
        other => panic!("unknown key {other}"),
    }
}

/// (what, before, keys, after)
const CASES: &[(&str, &str, &[&str], &str)] = &[
    // ---- Pairs (editor.autoClosingBrackets, autoClosingQuotes, autoSurround) ----
    ("( closes", "a|", &["t:("], "a(|)"),
    ("{ closes", "fn x() |", &["t:{"], "fn x() {|}"),
    ("quote closes", "x = |", &["t:\""], "x = \"|\""),
    ("apostrophe in a word does not close", "don|", &["t:'"], "don'|"),
    ("before a word it does not close", "|abc", &["t:("], "(|abc"),
    ("before a closer it closes", "(|)", &["t:["], "([|])"),
    ("typing the closer goes over it", "(|)", &["t:)"], "()|"),
    ("typing the closing quote goes over it", "\"abc|\"", &["t:\""], "\"abc\"|"),
    ("backspace in an empty pair deletes both", "f(|)", &["bs"], "f|"),
    ("backspace in an empty quote pair", "'|'", &["bs"], "|"),
    ("selection is wrapped", "a [bc] d", &["t:("], "a ([bc]) d"),
    ("selection is wrapped in quotes", "[word]", &["t:\""], "\"[word]\""),
    ("a pair on each cursor", "a| b|", &["t:("], "a(|) b(|)"),
    // ---- Tab Out (Zed) ----
    ("tab out of )", "f(x|)", &["tab"], "f(x)|"),
    ("tab out of a quote", "\"abc|\"", &["tab"], "\"abc\"|"),
    ("tab out of two", "f(g(x|))", &["tab", "tab"], "f(g(x))|"),
    ("tab out of }", "{ x |}", &["tab"], "{ x }|"),
    ("tab with no closer goes to the next stop", "x|", &["tab"], "x   |"),
    ("tab out on every cursor", "(a|) (b|)", &["tab"], "(a)| (b)|"),
    // ---- Typing and deleting ----
    ("backspace", "ab|c", &["bs"], "a|c"),
    ("backspace word", "foo bar|", &["bs_word"], "foo |"),
    ("delete", "a|bc", &["del"], "a|c"),
    ("enter keeps the indent", "    x|", &["enter"], "    x\n    |"),
    ("enter between braces opens a block", "f() {|}", &["enter"], "f() {\n    |\n}"),
    ("typing replaces the selection", "a [bc] d", &["t:x"], "a x| d"),
    ("several cursors type", "|a\n|b", &["t:-"], "-|a\n-|b"),
    ("undo a typed word", "|", &["t:abc", "undo"], "|"),
    // ---- Lines (editor.action.*) ----
    ("indent a selection", "[a\nb]", &["indent"], "[    a\n    b]"),
    ("outdent", "    |a", &["outdent"], "|a"),
    ("comment a line", "|x = 1", &["comment"], "// |x = 1"),
    ("uncomment a line", "// |x = 1", &["comment"], "|x = 1"),
    ("duplicate down", "a|\nb", &["dup_down"], "a\na|\nb"),
    ("move a line up", "a\nb|", &["move_up"], "b|\na"),
    ("move a line down", "a|\nb", &["move_down"], "b\na|"),
    ("delete a line", "a\nb|\nc", &["delete_line"], "a\nc|"),
    ("new line below", "    a|bc", &["line_below"], "    abc\n    |"),
    ("new line above", "    a|bc", &["line_above"], "    |\n    abc"),
    ("join lines", "a|\n    b", &["join"], "a| b"),
    ("sort lines", "[c\na\nb]", &["sort"], "[a\nb\nc]"),
    ("sort lines backwards", "[a\nc\nb]", &["sort_desc"], "[c\nb\na]"),
    ("sort and drop the repeated", "[b\na\nb]", &["sort_unique"], "[a\nb]"),
    ("upper case", "[abc]", &["upper"], "[ABC]"),
    ("lower case", "[ABC]", &["lower"], "[abc]"),
    ("title case", "[hello world]", &["title"], "[Hello World]"),
    ("trim trailing spaces", "a   \nb|", &["trim"], "a\nb|"),
    ("block comment", "x [a + b] y", &["block_comment"], "x [/* a + b */] y"),
    // ---- Selection ----
    ("grow to the word", "foo ba|r baz", &["grow"], "foo [bar] baz"),
    ("grow to the brackets' inside", "f(a, b|)", &["grow", "grow"], "f([a, b])"),
    ("shrink back", "foo ba|r baz", &["grow", "grow", "shrink"], "foo [bar] baz"),
    ("go to the bracket", "|(a (b) c)", &["bracket"], "(a (b) c|)"),
    // ---- Paste (auto_indent_on_paste) ----
    ("paste a block at the indent", "x {\n    |\n}", &["paste:if y {\n        z;\n    }"], "x {\n    if y {\n        z;\n    }|\n}"),
];

#[test]
fn vscode_cases() {
    let mut failed = Vec::new();
    for (what, before, keys, after) in CASES {
        let (text, sels) = parse(before);
        let mut d = CodeDoc::new(&text);
        d.pairs = PAIRS.to_vec();
        d.tab_out = true;
        d.tab_size = 4;
        d.soft_tabs = true;
        if !sels.is_empty() {
            d.set_sels(sels);
        }
        for k in *keys {
            run(&mut d, k);
        }
        let got = render(&d);
        if got != *after {
            failed.push(format!("{what}: {before:?} {keys:?}\n   expected {after:?}\n        got {got:?}"));
        }
    }
    assert!(failed.is_empty(), "{} of {} cases differ:\n{}", failed.len(), CASES.len(), failed.join("\n"));
}
