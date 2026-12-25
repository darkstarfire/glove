//! A diff of lines (Myers, O(ND)): the hunks between two texts. Used by the review of the
//! agent's changes (and the Git of code-07).

use std::ops::Range;

/// One change: the lines `old` of the first text became the lines `new` of the second.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    pub old: Range<usize>,
    pub new: Range<usize>,
}

impl Hunk {
    pub fn is_insert(&self) -> bool {
        self.old.is_empty()
    }
    pub fn is_delete(&self) -> bool {
        self.new.is_empty()
    }
}

/// The lines of a text, each with its line end (the last may have none).
pub fn lines(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

/// The hunks that turn `a` into `b` (as lines).
pub fn diff_lines(a: &[&str], b: &[&str]) -> Vec<Hunk> {
    // The common start and end are taken out first (the usual case: a few lines changed).
    let mut pre = 0;
    while pre < a.len() && pre < b.len() && a[pre] == b[pre] {
        pre += 1;
    }
    let mut suf = 0;
    while suf < a.len() - pre && suf < b.len() - pre && a[a.len() - 1 - suf] == b[b.len() - 1 - suf] {
        suf += 1;
    }
    let (x, y) = (&a[pre..a.len() - suf], &b[pre..b.len() - suf]);
    let mut out = Vec::new();
    for (o, n) in myers(x, y) {
        out.push(Hunk { old: o.start + pre..o.end + pre, new: n.start + pre..n.end + pre });
    }
    out
}

/// The hunks between two texts.
pub fn diff(a: &str, b: &str) -> Vec<Hunk> {
    diff_lines(&lines(a), &lines(b))
}

/// Myers: the shortest edit script, as the ranges that differ.
fn myers(a: &[&str], b: &[&str]) -> Vec<(Range<usize>, Range<usize>)> {
    let (n, m) = (a.len() as isize, b.len() as isize);
    if n == 0 && m == 0 {
        return Vec::new();
    }
    if n == 0 || m == 0 {
        return vec![(0..a.len(), 0..b.len())];
    }
    // Too different (or too big) for the exact path: one hunk.
    let max = (n + m) as usize;
    if max > 40_000 {
        return vec![(0..a.len(), 0..b.len())];
    }
    let off = max as isize;
    let mut v = vec![0isize; 2 * max + 2];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    'outer: for d in 0..=max as isize {
        trace.push(v.clone());
        let mut k = -d;
        while k <= d {
            let idx = (k + off) as usize;
            let mut x = if k == -d || (k != d && v[idx - 1] < v[idx + 1]) { v[idx + 1] } else { v[idx - 1] + 1 };
            let mut y = x - k;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[idx] = x;
            if x >= n && y >= m {
                trace.push(v.clone());
                break 'outer;
            }
            k += 2;
        }
        // A cap on the work: the rest as one hunk.
        if d > 4000 {
            return vec![(0..a.len(), 0..b.len())];
        }
    }
    // Back through the trace: the moves, from the end.
    let mut x = n;
    let mut y = m;
    // (is a diagonal, from x, from y)
    let mut moves: Vec<(isize, isize, isize, isize)> = Vec::new();
    for d in (1..trace.len() as isize - 1).rev() {
        let v = &trace[d as usize];
        let k = x - y;
        let idx = (k + off) as usize;
        let prev_k = if k == -d || (k != d && v[idx - 1] < v[idx + 1]) { k + 1 } else { k - 1 };
        let prev_x = v[(prev_k + off) as usize];
        let prev_y = prev_x - prev_k;
        while x > prev_x && y > prev_y {
            x -= 1;
            y -= 1;
        }
        moves.push((prev_x, prev_y, x, y));
        x = prev_x;
        y = prev_y;
    }
    // Each move is one line taken out (x grows) or put in (y grows); runs make hunks.
    moves.reverse();
    let mut out: Vec<(Range<usize>, Range<usize>)> = Vec::new();
    for (px, py, x, y) in moves {
        let (px, py, x, y) = (px as usize, py as usize, x as usize, y as usize);
        match out.last_mut() {
            Some((o, nn)) if o.end == px && nn.end == py => {
                o.end = x;
                nn.end = y;
            }
            _ => out.push((px..x, py..y)),
        }
    }
    out
}

/// `b` with the hunk `h` put back as it was in `a` (the change refused).
pub fn revert(a: &str, b: &str, h: &Hunk) -> String {
    let (la, lb) = (lines(a), lines(b));
    let mut out = String::with_capacity(b.len());
    for l in &lb[..h.new.start] {
        out.push_str(l);
    }
    // The lines keep their ends, so the hunk fits back as it was.
    out.push_str(&la[h.old.clone()].concat());
    for l in &lb[h.new.end..] {
        out.push_str(l);
    }
    out
}

/// `a` with the hunk `h` taken from `b` (the change accepted: the new base).
pub fn apply(a: &str, b: &str, h: &Hunk) -> String {
    let (la, lb) = (lines(a), lines(b));
    let mut out = String::with_capacity(a.len());
    for l in &la[..h.old.start] {
        out.push_str(l);
    }
    out.push_str(&lb[h.new.clone()].concat());
    for l in &la[h.old.end..] {
        out.push_str(l);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hunks_of_two_texts() {
        assert_eq!(diff("a\nb\nc\n", "a\nb\nc\n"), vec![]);
        assert_eq!(diff("a\nb\nc\n", "a\nx\nc\n"), vec![Hunk { old: 1..2, new: 1..2 }]);
        assert_eq!(diff("a\nc\n", "a\nb\nc\n"), vec![Hunk { old: 1..1, new: 1..2 }]);
        assert_eq!(diff("a\nb\nc\n", "a\nc\n"), vec![Hunk { old: 1..2, new: 1..1 }]);
        assert_eq!(diff("a\nb\nc\nd\ne\n", "x\nb\nc\nd\ny\n"), vec![Hunk { old: 0..1, new: 0..1 }, Hunk { old: 4..5, new: 4..5 }]);
        // Inside: the shortest path, not one big hunk.
        let a = "1\n2\n3\n4\n5\n6\n7\n8\n";
        let b = "1\n2\nX\n4\n5\nY\nZ\n7\n8\n";
        assert_eq!(diff(a, b), vec![Hunk { old: 2..3, new: 2..3 }, Hunk { old: 5..6, new: 5..7 }]);
    }

    #[test]
    fn accepting_and_refusing_a_hunk() {
        let a = "um\ndois\ntrês\nquatro\n";
        let b = "um\nDOIS\ntrês\nquatro\ncinco\n";
        let hs = diff(a, b);
        assert_eq!(hs.len(), 2);
        // Refuse the first: the second stays.
        let r = revert(a, b, &hs[0]);
        assert_eq!(r, "um\ndois\ntrês\nquatro\ncinco\n");
        // Accept the first: the base has it, and only the second is left.
        let base = apply(a, b, &hs[0]);
        assert_eq!(base, "um\nDOIS\ntrês\nquatro\n");
        assert_eq!(diff(&base, b), vec![Hunk { old: 4..4, new: 4..5 }]);
        // Every hunk refused gives the old text, every hunk accepted the new one.
        let mut cur = b.to_string();
        for h in diff(a, b).iter().rev() {
            cur = revert(a, &cur, h);
        }
        assert_eq!(cur, a);
        let mut base = a.to_string();
        while let Some(h) = diff(&base, b).first().cloned() {
            base = apply(&base, b, &h);
        }
        assert_eq!(base, b);
    }

    #[test]
    fn the_end_of_the_file_without_a_line_end() {
        let a = "a\nb";
        let b = "a\nb\nc";
        let hs = diff(a, b);
        let mut cur = b.to_string();
        for h in hs.iter().rev() {
            cur = revert(a, &cur, h);
        }
        assert_eq!(cur, a);
    }
}
