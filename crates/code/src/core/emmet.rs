//! Emmet: an abbreviation (`ul>li.item*3`, `div#app.main>p{Olá}`, `m10-20`) becomes the
//! HTML, JSX or CSS it stands for, as a snippet (the empty places are fields, Tab goes from one
//! to the next).

/// The kinds of text the abbreviations make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    Html,
    Jsx,
    Css,
}

/// The syntax of a language, when it has abbreviations.
pub fn syntax_of(lang: &str) -> Option<Syntax> {
    match lang {
        "html" | "vue" | "svelte" | "php" | "xml" | "astro" | "erb" | "handlebars" => Some(Syntax::Html),
        "javascriptreact" | "typescriptreact" | "jsx" | "tsx" => Some(Syntax::Jsx),
        "css" | "scss" | "less" | "sass" | "stylus" => Some(Syntax::Css),
        _ => None,
    }
}

/// The abbreviation right before the cursor in `line_before` (the text of the line up to the
/// cursor), as (where it starts, in chars, and the abbreviation). None inside a tag, or when the
/// text there is not one.
pub fn abbreviation_before(line_before: &str, syntax: Syntax) -> Option<(usize, String)> {
    let chars: Vec<char> = line_before.chars().collect();
    if syntax == Syntax::Css {
        let start = chars.iter().rposition(|c| c.is_whitespace() || *c == '{' || *c == ';').map_or(0, |p| p + 1);
        let ab: String = chars[start..].iter().collect();
        return (!ab.is_empty() && css(&ab).is_some()).then_some((start, ab));
    }
    // Inside a tag (`<div cla|`): no.
    let lt = chars.iter().rposition(|c| *c == '<');
    let gt = chars.iter().rposition(|c| *c == '>');
    if lt.is_some_and(|l| gt.is_none_or(|g| g < l)) {
        return None;
    }
    // Back to a space, a '<', or a '>' that ends a tag (`<p>ul>li|`); brackets and braces of the
    // abbreviation can hold anything.
    let mut depth = 0i32;
    let mut start = chars.len();
    while start > 0 {
        let c = chars[start - 1];
        match c {
            ']' | '}' | ')' => depth += 1,
            '[' | '{' | '(' => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            break;
        }
        if depth == 0 {
            if c.is_whitespace() || c == '<' {
                break;
            }
            if c == '>' {
                let before = &chars[..start - 1];
                let tag_end = before.iter().rposition(|x| *x == '<').is_some_and(|k| !before[k..].contains(&'>') && before.get(k + 1).is_some_and(|n| n.is_ascii_alphabetic() || *n == '/'));
                if tag_end {
                    break;
                }
            }
        }
        start -= 1;
    }
    let ab: String = chars[start..].iter().collect();
    if ab.is_empty() {
        return None;
    }
    let plain = ab.chars().all(|c| c.is_ascii_alphanumeric() || c == ':' || c == '-');
    if plain && ab != "!" && !is_known_tag(&ab) && !ab.starts_with("lorem") {
        return None;
    }
    if !ab.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '.' | '#' | '(' | '[' | '{' | '!')) {
        return None;
    }
    expand(&ab, syntax).map(|_| (start, ab))
}

/// The snippet an abbreviation stands for (None: not one).
pub fn expand(ab: &str, syntax: Syntax) -> Option<String> {
    if syntax == Syntax::Css {
        return css(ab);
    }
    if ab == "!" || ab == "html:5" {
        let s = "<!DOCTYPE html>\n<html lang=\"${1:pt-BR}\">\n<head>\n\t<meta charset=\"UTF-8\">\n\t<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n\t<title>${2:Documento}</title>\n</head>\n<body>\n\t$0\n</body>\n</html>";
        return Some(s.to_string());
    }
    let mut p = Parser { c: ab.chars().collect(), i: 0 };
    let nodes = p.list(None)?;
    if p.i != p.c.len() || nodes.is_empty() {
        return None;
    }
    let mut out = String::new();
    let mut stop = 1;
    render(&nodes, syntax, 0, &mut out, &mut stop, None);
    if !out.contains("$0") {
        // A field at the end: Tab leaves the snippet there.
        out.push_str("$0");
    }
    Some(out)
}

#[derive(Clone, Debug, Default)]
struct Node {
    tag: String,
    id: String,
    classes: Vec<String>,
    attrs: Vec<(String, Option<String>)>,
    text: Option<String>,
    children: Vec<Node>,
    /// Text only (`{…}` alone).
    text_only: bool,
}

struct Parser {
    c: Vec<char>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }

    /// Siblings, with their children (`a>b+c^d`).
    fn list(&mut self, close: Option<char>) -> Option<Vec<Node>> {
        let mut out: Vec<Node> = Vec::new();
        // The path of the last nodes, to put children (`>`) and climb (`^`).
        loop {
            let group = self.item()?;
            out.extend(group);
            match self.peek() {
                Some('+') => {
                    self.i += 1;
                }
                Some('>') => {
                    self.i += 1;
                    let kids = self.list(close)?;
                    // `^` inside the children climbs to here: what came back after it are siblings.
                    let (mine, up) = split_climb(kids);
                    if let Some(last) = out.last_mut() {
                        append_deepest(last, mine);
                    }
                    out.extend(up);
                    if self.peek() == close || self.peek().is_none() {
                        return Some(out);
                    }
                }
                Some('^') => {
                    // Climb: what follows belongs to the parent level.
                    let mut n = 0;
                    while self.peek() == Some('^') {
                        self.i += 1;
                        n += 1;
                    }
                    let rest = self.list(close)?;
                    out.push(Node { tag: format!("\u{1}{n}"), ..Default::default() });
                    out.extend(rest);
                    return Some(out);
                }
                c if c == close || c.is_none() => return Some(out),
                _ => return None,
            }
        }
    }

    /// One element or group, repeated (`li*3`, `(a+b)*2`).
    fn item(&mut self) -> Option<Vec<Node>> {
        let nodes = if self.peek() == Some('(') {
            self.i += 1;
            let inner = self.list(Some(')'))?;
            if self.peek() != Some(')') {
                return None;
            }
            self.i += 1;
            inner
        } else {
            vec![self.element()?]
        };
        let mut times = 1;
        if self.peek() == Some('*') {
            self.i += 1;
            let s = self.i;
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.i += 1;
            }
            times = self.c[s..self.i].iter().collect::<String>().parse().unwrap_or(1).clamp(1, 1000);
        }
        let mut out = Vec::new();
        for k in 1..=times {
            for n in &nodes {
                out.push(number(n, k, times));
            }
        }
        Some(out)
    }

    fn element(&mut self) -> Option<Node> {
        let mut n = Node::default();
        while self.peek().is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | '$' | '@' | '!')) {
            n.tag.push(self.peek().unwrap());
            self.i += 1;
        }
        loop {
            match self.peek() {
                Some('#') => {
                    self.i += 1;
                    n.id = self.name();
                }
                Some('.') => {
                    self.i += 1;
                    let c = self.name();
                    if c.is_empty() {
                        return None;
                    }
                    n.classes.push(c);
                }
                Some('[') => {
                    self.i += 1;
                    self.attrs(&mut n)?;
                }
                Some('{') => {
                    self.i += 1;
                    let mut depth = 0;
                    let mut t = String::new();
                    while let Some(c) = self.peek() {
                        self.i += 1;
                        if c == '{' {
                            depth += 1;
                        } else if c == '}' {
                            if depth == 0 {
                                break;
                            }
                            depth -= 1;
                        }
                        t.push(c);
                    }
                    n.text = Some(t);
                }
                _ => break,
            }
        }
        if n.tag.is_empty() && n.id.is_empty() && n.classes.is_empty() && n.attrs.is_empty() {
            if n.text.is_some() {
                n.text_only = true;
                return Some(n);
            }
            return None;
        }
        Some(n)
    }

    fn name(&mut self) -> String {
        let mut s = String::new();
        while self.peek().is_some_and(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '$' | '@' | ':')) {
            s.push(self.peek().unwrap());
            self.i += 1;
        }
        s
    }

    fn attrs(&mut self, n: &mut Node) -> Option<()> {
        loop {
            while self.peek() == Some(' ') {
                self.i += 1;
            }
            match self.peek() {
                Some(']') => {
                    self.i += 1;
                    return Some(());
                }
                None => return None,
                _ => {}
            }
            let mut name = String::new();
            while self.peek().is_some_and(|c| !matches!(c, '=' | ' ' | ']')) {
                name.push(self.peek().unwrap());
                self.i += 1;
            }
            let mut value = None;
            if self.peek() == Some('=') {
                self.i += 1;
                let mut v = String::new();
                match self.peek() {
                    Some(q @ ('"' | '\'')) => {
                        self.i += 1;
                        while let Some(c) = self.peek() {
                            self.i += 1;
                            if c == q {
                                break;
                            }
                            v.push(c);
                        }
                    }
                    _ => {
                        while self.peek().is_some_and(|c| !matches!(c, ' ' | ']')) {
                            v.push(self.peek().unwrap());
                            self.i += 1;
                        }
                    }
                }
                value = Some(v);
            }
            if name.is_empty() {
                return None;
            }
            n.attrs.push((name, value));
        }
    }
}

/// The children before a climb (`^`) and the nodes after it, which go one level up.
fn split_climb(kids: Vec<Node>) -> (Vec<Node>, Vec<Node>) {
    match kids.iter().position(|k| k.tag.starts_with('\u{1}')) {
        None => (kids, Vec::new()),
        Some(i) => {
            let mut mine = kids;
            let mut up = mine.split_off(i);
            let mark = up.remove(0);
            let n: usize = mark.tag[1..].parse().unwrap_or(1);
            if n > 1 {
                // Still higher: keep the mark for the level above.
                up.insert(0, Node { tag: format!("\u{1}{}", n - 1), ..Default::default() });
            }
            (mine, up)
        }
    }
}

fn append_deepest(n: &mut Node, kids: Vec<Node>) {
    n.children.extend(kids);
}

/// `$` → the number of the repetition (`$$` with zeros, `$@-` counting down).
fn number(n: &Node, k: usize, total: usize) -> Node {
    let f = |s: &str| -> String {
        let mut out = String::new();
        let c: Vec<char> = s.chars().collect();
        let mut i = 0;
        while i < c.len() {
            if c[i] == '$' {
                let mut w = 0;
                while i < c.len() && c[i] == '$' {
                    w += 1;
                    i += 1;
                }
                let mut v = k;
                if i < c.len() && c[i] == '@' {
                    i += 1;
                    if i < c.len() && c[i] == '-' {
                        v = total - k + 1;
                        i += 1;
                    }
                    let s0 = i;
                    while i < c.len() && c[i].is_ascii_digit() {
                        i += 1;
                    }
                    if let Ok(base) = c[s0..i].iter().collect::<String>().parse::<usize>() {
                        v = v + base - 1;
                    }
                }
                out.push_str(&format!("{v:0w$}"));
            } else {
                out.push(c[i]);
                i += 1;
            }
        }
        out
    };
    Node {
        tag: f(&n.tag),
        id: f(&n.id),
        classes: n.classes.iter().map(|c| f(c)).collect(),
        attrs: n.attrs.iter().map(|(a, v)| (f(a), v.as_ref().map(|v| f(v)))).collect(),
        text: n.text.as_ref().map(|t| f(t)),
        children: n.children.iter().map(|c| number(c, k, total)).collect(),
        text_only: n.text_only,
    }
}

const VOID: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr", "param"];
const INLINE: &[&str] = &["a", "abbr", "b", "bdi", "bdo", "br", "cite", "code", "data", "dfn", "em", "i", "kbd", "label", "mark", "q", "s", "samp", "small", "span", "strong", "sub", "sup", "time", "u", "var", "img", "input", "button", "select", "textarea"];
const TAGS: &[&str] = &[
    "a", "abbr", "address", "area", "article", "aside", "audio", "b", "base", "blockquote", "body", "br", "button", "canvas", "caption", "cite", "code", "col", "colgroup", "data", "datalist", "dd",
    "del", "details", "dfn", "dialog", "div", "dl", "dt", "em", "embed", "fieldset", "figcaption", "figure", "footer", "form", "h1", "h2", "h3", "h4", "h5", "h6", "head", "header", "hgroup", "hr",
    "html", "i", "iframe", "img", "input", "ins", "kbd", "label", "legend", "li", "link", "main", "map", "mark", "menu", "meta", "meter", "nav", "noscript", "object", "ol", "optgroup", "option",
    "output", "p", "param", "picture", "pre", "progress", "q", "s", "samp", "script", "section", "select", "slot", "small", "source", "span", "strong", "style", "sub", "summary", "sup", "svg",
    "table", "tbody", "td", "template", "textarea", "tfoot", "th", "thead", "time", "title", "tr", "track", "u", "ul", "var", "video", "wbr", "btn", "bq", "fig", "sect", "art", "hdr", "ftr",
    "nav", "inp", "lnk", "pic", "obj", "emb", "src", "opt", "ifr", "mn", "str", "tarea", "lorem", "link:css", "input:text", "input:checkbox", "input:radio", "input:password", "input:email",
    "input:submit", "input:hidden", "input:number", "input:button", "script:src", "a:link", "a:mail", "img:srcset",
];

fn is_known_tag(t: &str) -> bool {
    TAGS.contains(&t) || t.starts_with("input:") || t.starts_with("lorem")
}

/// The tag a node without one gets, by its parent.
fn implicit(parent: Option<&str>) -> &'static str {
    match parent {
        Some("ul" | "ol" | "menu") => "li",
        Some("table" | "tbody" | "thead" | "tfoot") => "tr",
        Some("tr") => "td",
        Some("select" | "optgroup" | "datalist") => "option",
        Some("audio" | "video") => "source",
        Some("picture") => "source",
        Some(p) if INLINE.contains(&p) => "span",
        _ => "div",
    }
}

/// Aliases and their default attributes.
fn alias(tag: &str) -> (String, Vec<(String, Option<String>)>) {
    let a = |n: &str| (n.to_string(), None);
    let (t, attrs): (&str, Vec<(String, Option<String>)>) = match tag {
        "a" => ("a", vec![a("href")]),
        "a:link" => ("a", vec![("href".into(), Some("http://".into()))]),
        "a:mail" => ("a", vec![("href".into(), Some("mailto:".into()))]),
        "img" => ("img", vec![a("src"), a("alt")]),
        "img:srcset" => ("img", vec![a("srcset"), a("src"), a("alt")]),
        "input" | "inp" => ("input", vec![("type".into(), Some("text".into())), a("name"), a("id")]),
        "link" | "lnk" | "link:css" => ("link", vec![("rel".into(), Some("stylesheet".into())), a("href")]),
        "script:src" => ("script", vec![a("src")]),
        "form" => ("form", vec![a("action")]),
        "label" => ("label", vec![a("for")]),
        "iframe" | "ifr" => ("iframe", vec![a("src"), ("frameborder".into(), Some("0".into()))]),
        "btn" => ("button", vec![]),
        "bq" => ("blockquote", vec![]),
        "fig" => ("figure", vec![]),
        "sect" => ("section", vec![]),
        "art" => ("article", vec![]),
        "hdr" => ("header", vec![]),
        "ftr" => ("footer", vec![]),
        "pic" => ("picture", vec![]),
        "obj" => ("object", vec![]),
        "emb" => ("embed", vec![]),
        "opt" => ("option", vec![]),
        "mn" => ("main", vec![]),
        "str" => ("strong", vec![]),
        "tarea" => ("textarea", vec![a("name"), a("id"), ("cols".into(), Some("30".into())), ("rows".into(), Some("10".into()))]),
        "select" => ("select", vec![a("name"), a("id")]),
        "option" => ("option", vec![a("value")]),
        "meta" => ("meta", vec![]),
        t if t.starts_with("input:") => {
            let ty = &t[6..];
            return ("input".into(), vec![("type".into(), Some(ty.to_string())), a("name"), a("id")]);
        }
        t => (t, vec![]),
    };
    (t.to_string(), attrs)
}

const LOREM: &str = "Lorem ipsum dolor sit amet consectetur adipisicing elit sed do eiusmod tempor incididunt ut labore et dolore magna aliqua ut enim ad minim veniam quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat duis aute irure dolor in reprehenderit in voluptate velit esse cillum dolore eu fugiat nulla pariatur";

fn lorem(n: usize) -> String {
    let words: Vec<&str> = LOREM.split(' ').collect();
    let mut out: Vec<&str> = (0..n).map(|i| words[i % words.len()]).collect();
    if out.is_empty() {
        out.push("Lorem");
    }
    format!("{}.", out.join(" "))
}

/// Escapes text for a snippet.
fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('$', "\\$").replace('}', "\\}")
}

fn render(nodes: &[Node], syn: Syntax, depth: usize, out: &mut String, stop: &mut usize, parent: Option<&str>) {
    let indent = "\t".repeat(depth);
    for (k, n) in nodes.iter().enumerate() {
        if k > 0 || depth > 0 {
            if !out.is_empty() {
                out.push('\n');
            }
        }
        out.push_str(&indent);
        render_one(n, syn, depth, out, stop, parent);
    }
}

fn render_one(n: &Node, syn: Syntax, depth: usize, out: &mut String, stop: &mut usize, parent: Option<&str>) {
    if n.text_only {
        out.push_str(&esc(n.text.as_deref().unwrap_or("")));
        return;
    }
    if let Some(num) = n.tag.strip_prefix("lorem") {
        let words = num.parse().unwrap_or(30);
        out.push_str(&lorem(words));
        return;
    }
    let raw = if n.tag.is_empty() { implicit(parent).to_string() } else { n.tag.clone() };
    let (tag, mut defaults) = alias(&raw);
    let mut attrs: Vec<(String, Option<String>)> = Vec::new();
    if !n.id.is_empty() {
        attrs.push(("id".into(), Some(n.id.clone())));
    }
    if !n.classes.is_empty() {
        let name = if syn == Syntax::Jsx { "className" } else { "class" };
        attrs.push((name.into(), Some(n.classes.join(" "))));
    }
    for (a, v) in &n.attrs {
        defaults.retain(|(d, _)| d != a);
        attrs.push((a.clone(), v.clone()));
    }
    // The defaults first (href of a, src of img), then the rest.
    let mut all = defaults;
    for a in attrs {
        all.retain(|(d, _)| *d != a.0);
        all.push(a);
    }
    out.push('<');
    out.push_str(&tag);
    for (a, v) in &all {
        let a = if syn == Syntax::Jsx && a == "for" { "htmlFor" } else { a.as_str() };
        match v {
            Some(v) if !v.is_empty() => out.push_str(&format!(" {a}=\"{}\"", esc(v))),
            _ => {
                out.push_str(&format!(" {a}=\"${{{}}}\"", *stop));
                *stop += 1;
            }
        }
    }
    if VOID.contains(&tag.as_str()) {
        out.push_str(if syn == Syntax::Jsx { " />" } else { ">" });
        return;
    }
    out.push('>');
    if let Some(t) = &n.text {
        out.push_str(&esc(t));
    }
    if n.children.is_empty() {
        if n.text.is_none() {
            out.push_str(&format!("${{{}}}", *stop));
            *stop += 1;
        }
    } else {
        let inline = n.children.len() == 1 && n.children[0].children.is_empty() && (n.children[0].text_only || n.children[0].tag.starts_with("lorem") || INLINE.contains(&alias(&n.children[0].tag).0.as_str()));
        if inline {
            render_one(&n.children[0], syn, depth, out, stop, Some(&tag));
        } else {
            out.push('\n');
            let mut inner = String::new();
            render(&n.children, syn, depth + 1, &mut inner, stop, Some(&tag));
            out.push_str(&inner);
            out.push('\n');
            out.push_str(&"\t".repeat(depth));
        }
    }
    out.push_str(&format!("</{tag}>"));
}

/// The CSS abbreviations: (abbreviation, property, value when it has one).
const CSS: &[(&str, &str, &str)] = &[
    ("m", "margin", ""), ("mt", "margin-top", ""), ("mr", "margin-right", ""), ("mb", "margin-bottom", ""), ("ml", "margin-left", ""), ("ma", "margin", "auto"),
    ("p", "padding", ""), ("pt", "padding-top", ""), ("pr", "padding-right", ""), ("pb", "padding-bottom", ""), ("pl", "padding-left", ""),
    ("w", "width", ""), ("h", "height", ""), ("maw", "max-width", ""), ("mah", "max-height", ""), ("miw", "min-width", ""), ("mih", "min-height", ""),
    ("d", "display", ""), ("db", "display", "block"), ("di", "display", "inline"), ("dib", "display", "inline-block"), ("df", "display", "flex"), ("dif", "display", "inline-flex"), ("dg", "display", "grid"), ("dn", "display", "none"),
    ("pos", "position", ""), ("posa", "position", "absolute"), ("posr", "position", "relative"), ("posf", "position", "fixed"), ("poss", "position", "sticky"),
    ("t", "top", ""), ("r", "right", ""), ("b", "bottom", ""), ("l", "left", ""), ("z", "z-index", ""), ("ins", "inset", ""),
    ("fl", "float", ""), ("fll", "float", "left"), ("flr", "float", "right"), ("cl", "clear", "both"),
    ("c", "color", ""), ("bg", "background", ""), ("bgc", "background-color", ""), ("bgi", "background-image", "url(${1})"), ("bgs", "background-size", ""),
    ("fz", "font-size", ""), ("fw", "font-weight", ""), ("fwb", "font-weight", "bold"), ("fs", "font-style", ""), ("fsi", "font-style", "italic"), ("ff", "font-family", ""), ("lh", "line-height", ""),
    ("ta", "text-align", ""), ("tac", "text-align", "center"), ("tal", "text-align", "left"), ("tar", "text-align", "right"), ("td", "text-decoration", ""), ("tdn", "text-decoration", "none"), ("tdu", "text-decoration", "underline"),
    ("tt", "text-transform", ""), ("ttu", "text-transform", "uppercase"), ("ttl", "text-transform", "lowercase"), ("ti", "text-indent", ""), ("ts", "text-shadow", ""), ("lts", "letter-spacing", ""),
    ("bd", "border", ""), ("bdn", "border", "none"), ("bdt", "border-top", ""), ("bdb", "border-bottom", ""), ("bdl", "border-left", ""), ("bdr", "border-right", ""), ("bdc", "border-color", ""), ("bdrs", "border-radius", ""), ("br", "border-radius", ""),
    ("bxs", "box-shadow", ""), ("bxz", "box-sizing", "border-box"), ("op", "opacity", ""), ("ov", "overflow", ""), ("ovh", "overflow", "hidden"), ("ova", "overflow", "auto"), ("ovs", "overflow", "scroll"),
    ("cur", "cursor", ""), ("cup", "cursor", "pointer"), ("jc", "justify-content", ""), ("jcc", "justify-content", "center"), ("jcsb", "justify-content", "space-between"), ("jcsa", "justify-content", "space-around"), ("jcfs", "justify-content", "flex-start"), ("jcfe", "justify-content", "flex-end"),
    ("ai", "align-items", ""), ("aic", "align-items", "center"), ("aifs", "align-items", "flex-start"), ("aife", "align-items", "flex-end"), ("as", "align-self", ""), ("ac", "align-content", ""),
    ("fd", "flex-direction", ""), ("fdc", "flex-direction", "column"), ("fdr", "flex-direction", "row"), ("fxw", "flex-wrap", "wrap"), ("fx", "flex", ""), ("fg", "flex-grow", ""), ("fsh", "flex-shrink", ""), ("fb", "flex-basis", ""),
    ("gap", "gap", ""), ("gtc", "grid-template-columns", ""), ("gtr", "grid-template-rows", ""), ("ga", "grid-area", ""), ("gc", "grid-column", ""), ("gr", "grid-row", ""),
    ("trs", "transition", ""), ("trf", "transform", ""), ("an", "animation", ""), ("us", "user-select", ""), ("usn", "user-select", "none"), ("va", "vertical-align", ""), ("vam", "vertical-align", "middle"),
    ("ws", "white-space", ""), ("wsnw", "white-space", "nowrap"), ("con", "content", "\"${1}\""), ("ol", "outline", ""), ("oln", "outline", "none"), ("v", "visibility", ""), ("vh", "visibility", "hidden"),
    ("lis", "list-style", ""), ("lisn", "list-style", "none"), ("ob", "object-fit", ""), ("ofc", "object-fit", "cover"), ("pe", "pointer-events", ""), ("pen", "pointer-events", "none"),
];

/// Properties whose numbers go without a unit.
const UNITLESS: &[&str] = &["z-index", "opacity", "line-height", "font-weight", "flex-grow", "flex-shrink", "flex", "order"];

/// A CSS abbreviation (`m10-20`, `w100p`, `df`, `c#333`) as a snippet.
pub fn css(ab: &str) -> Option<String> {
    let ab = ab.trim();
    let important = ab.ends_with('!');
    let ab = ab.trim_end_matches('!');
    // The longest abbreviation that starts it, followed by a value (or nothing).
    let (key, prop, fixed) = CSS
        .iter()
        .filter(|(k, _, _)| ab.starts_with(k))
        .filter(|(k, _, _)| {
            let rest = &ab[k.len()..];
            rest.is_empty() || rest.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '.' | '#' | ':'))
        })
        .max_by_key(|(k, _, _)| k.len())?;
    let rest = &ab[key.len()..];
    let imp = if important { " !important" } else { "" };
    if rest.is_empty() {
        return Some(if fixed.is_empty() { format!("{prop}: ${{1}}{imp};$0") } else { format!("{prop}: {fixed}{imp};$0") });
    }
    if !fixed.is_empty() {
        return None;
    }
    if let Some(color) = rest.strip_prefix('#') {
        let hex = match color.len() {
            1 => color.repeat(6),
            2 => color.repeat(3),
            _ => color.to_string(),
        };
        return Some(format!("{prop}: #{hex}{imp};$0"));
    }
    if let Some(v) = rest.strip_prefix(':') {
        return Some(format!("{prop}: {v}{imp};$0"));
    }
    // Numbers separated by '-' (a '-' right before a number at the start, or after a separator, is a minus).
    let unitless = UNITLESS.contains(prop);
    let mut values = Vec::new();
    let c: Vec<char> = rest.chars().collect();
    let mut i = 0;
    while i < c.len() {
        let mut neg = false;
        if c[i] == '-' {
            if values.is_empty() || (i > 0 && c[i - 1] == '-') {
                neg = true;
            }
            i += 1;
            if i < c.len() && c[i] == '-' {
                neg = true;
                i += 1;
            }
        }
        let s = i;
        while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') {
            i += 1;
        }
        if s == i {
            return None;
        }
        let num: String = c[s..i].iter().collect();
        let us = i;
        while i < c.len() && c[i].is_ascii_alphabetic() {
            i += 1;
        }
        let unit: String = c[us..i].iter().collect();
        let unit = match unit.as_str() {
            "" => {
                if unitless || num == "0" {
                    ""
                } else {
                    "px"
                }
            }
            "p" => "%",
            "e" => "em",
            "r" => "rem",
            "x" => "ex",
            "w" => "vw",
            "h" => "vh",
            u => return Some(format!("{prop}: {}{num}{u}{imp};$0", if neg { "-" } else { "" })),
        };
        values.push(format!("{}{num}{unit}", if neg { "-" } else { "" }));
    }
    if values.is_empty() {
        return None;
    }
    Some(format!("{prop}: {}{imp};$0", values.join(" ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glove_ui::code::parse_snippet;

    fn html(ab: &str) -> String {
        let s = expand(ab, Syntax::Html).unwrap_or_else(|| panic!("{ab}"));
        parse_snippet(&s, &|_| None).text
    }

    #[test]
    fn the_table_of_abbreviations() {
        let cases: &[(&str, &str)] = &[
            ("div", "<div></div>"),
            ("p.intro", "<p class=\"intro\"></p>"),
            ("#app", "<div id=\"app\"></div>"),
            (".a.b", "<div class=\"a b\"></div>"),
            ("a", "<a href=\"\"></a>"),
            ("img", "<img src=\"\" alt=\"\">"),
            ("br", "<br>"),
            ("ul>li*3", "<ul>\n\t<li></li>\n\t<li></li>\n\t<li></li>\n</ul>"),
            ("ul>li.item$*2", "<ul>\n\t<li class=\"item1\"></li>\n\t<li class=\"item2\"></li>\n</ul>"),
            ("li.n$$*2", "<li class=\"n01\"></li>\n<li class=\"n02\"></li>"),
            ("div+p", "<div></div>\n<p></p>"),
            ("div>p+span", "<div>\n\t<p></p>\n\t<span></span>\n</div>"),
            ("div>p^span", "<div>\n\t<p></p>\n</div>\n<span></span>"),
            ("p{Olá}", "<p>Olá</p>"),
            ("a{Ir}", "<a href=\"\">Ir</a>"),
            ("li>a", "<li><a href=\"\"></a></li>"),
            ("ul>.x", "<ul>\n\t<li class=\"x\"></li>\n</ul>"),
            ("table>.r>.c", "<table>\n\t<tr class=\"r\">\n\t\t<td class=\"c\"></td>\n\t</tr>\n</table>"),
            ("input:email", "<input type=\"email\" name=\"\" id=\"\">"),
            ("btn.ok", "<button class=\"ok\"></button>"),
            ("div[data-x=1 title=\"Oi\"]", "<div data-x=\"1\" title=\"Oi\"></div>"),
            ("(header>nav)+main", "<header>\n\t<nav></nav>\n</header>\n<main></main>"),
            ("select>option*2", "<select name=\"\" id=\"\">\n\t<option value=\"\"></option>\n\t<option value=\"\"></option>\n</select>"),
            ("p>lorem4", "<p>Lorem ipsum dolor sit.</p>"),
            ("h$*2", "<h1></h1>\n<h2></h2>"),
            ("label[for=n]", "<label for=\"n\"></label>"),
            ("span.a$@-*3", "<span class=\"a3\"></span>\n<span class=\"a2\"></span>\n<span class=\"a1\"></span>"),
            ("form>input+btn{Enviar}", "<form action=\"\">\n\t<input type=\"text\" name=\"\" id=\"\">\n\t<button>Enviar</button>\n</form>"),
        ];
        for (ab, want) in cases {
            assert_eq!(&html(ab), want, "{ab}");
        }
        let jsx = parse_snippet(&expand("div.a>br", Syntax::Jsx).unwrap(), &|_| None).text;
        assert_eq!(jsx, "<div className=\"a\"><br /></div>");
        assert!(expand("!", Syntax::Html).unwrap().contains("<!DOCTYPE html>"));
    }

    #[test]
    fn css_abbreviations() {
        let cases: &[(&str, &str)] = &[
            ("m10", "margin: 10px;"),
            ("m10-20", "margin: 10px 20px;"),
            ("m-10", "margin: -10px;"),
            ("w100p", "width: 100%;"),
            ("p1e", "padding: 1em;"),
            ("df", "display: flex;"),
            ("jcsb", "justify-content: space-between;"),
            ("c#3", "color: #333333;"),
            ("op.5", "opacity: .5;"),
            ("z10", "z-index: 10;"),
            ("lh1.5", "line-height: 1.5;"),
            ("m0", "margin: 0;"),
            ("pos", "position: ;"),
            ("fw700", "font-weight: 700;"),
            ("m10!", "margin: 10px !important;"),
        ];
        for (ab, want) in cases {
            let s = css(ab).unwrap_or_else(|| panic!("{ab}"));
            assert_eq!(parse_snippet(&s, &|_| None).text, *want, "{ab}");
        }
        assert!(css("hello").is_none());
    }

    #[test]
    fn finds_the_abbreviation() {
        assert_eq!(abbreviation_before("  ul>li*2", Syntax::Html), Some((2, "ul>li*2".into())));
        assert_eq!(abbreviation_before("<p>div.a", Syntax::Html).map(|x| x.1), Some("div.a".into()));
        assert_eq!(abbreviation_before("<div cla", Syntax::Html), None);
        assert_eq!(abbreviation_before("hello", Syntax::Html), None);
        assert_eq!(abbreviation_before("  m10", Syntax::Css), Some((2, "m10".into())));
    }
}
