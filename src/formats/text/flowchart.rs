//! Mermaid `flowchart`.
use super::cannot_read;
use super::diagram::{Diagram, Link};
use super::names::{Names, flow, label};
use crate::domain::layout::Flow;
use crate::domain::{Dash, Head, ShapeKind};
use crate::formats::values::hex;

/// Pembuka, penutup, dan shape-nya. Yang lebih panjang duluan.
const BRACKETS: &[(&str, &str, ShapeKind)] = &[
    ("(((", ")))", ShapeKind::OnPage),
    ("((", "))", ShapeKind::OnPage),
    ("([", "])", ShapeKind::Terminator),
    ("[[", "]]", ShapeKind::Process),
    ("[(", ")]", ShapeKind::Cylinder),
    ("{{", "}}", ShapeKind::Hexagon),
    ("[/", "/]", ShapeKind::Parallelogram),
    ("[/", "\\]", ShapeKind::Trapezoid),
    ("[\\", "\\]", ShapeKind::Parallelogram),
    ("[\\", "/]", ShapeKind::ManualOperation),
    ("[", "]", ShapeKind::Rect),
    ("(", ")", ShapeKind::Rounded),
    ("{", "}", ShapeKind::Diamond),
    (">", "]", ShapeKind::Step),
];

const IGNORED: &[&str] =
    &["classDef", "class", "linkStyle", "click", "accTitle", "accDescr", "accTitle:", "accDescr:"];

struct Cursor<'a>(&'a str);

impl<'a> Cursor<'a> {
    fn skip_space(&mut self) {
        self.0 = self.0.trim_start();
    }

    fn eat(&mut self, s: &str) -> bool {
        self.0.strip_prefix(s).map(|r| self.0 = r).is_some()
    }

    fn take(&mut self, len: usize) -> &'a str {
        let (a, b) = self.0.split_at(len);
        self.0 = b;
        a
    }

    fn name(&mut self) -> Option<&'a str> {
        let mut end = 0;
        for (i, c) in self.0.char_indices() {
            let next = self.0[i + c.len_utf8()..].chars().next();
            // Strip boleh di tengah nama, asal bukan awal sebuah garis.
            let joins = matches!(c, '-' | '.') && i > 0 && next.is_some_and(char::is_alphanumeric);
            if !(c.is_alphanumeric() || c == '_' || joins) {
                break;
            }
            end = i + c.len_utf8();
        }
        (end > 0).then(|| self.take(end))
    }

    /// Isi kurung beserta shape-nya.
    fn bracket(&mut self) -> Option<(ShapeKind, String)> {
        let quoted = |rest: &str| {
            let body = rest.trim_start();
            let lead = rest.len() - body.len();
            body.strip_prefix('"').and_then(|b| b.find('"')).map_or(0, |e| lead + e + 2)
        };
        let hit = |(open, close, shape): &(&str, &str, ShapeKind)| {
            let rest = self.0.strip_prefix(open)?;
            let from = quoted(rest);
            let end = from + rest[from..].find(close)?;
            // Penutup lain yang lebih dulu berarti ini bukan pasangannya.
            let strict = !matches!(*open, "[/" | "[\\") || !rest[from..end].contains(']');
            strict.then_some((open.len(), end, close.len(), *shape))
        };
        let (open, end, close, shape) = BRACKETS.iter().find_map(hit)?;
        let text = label(&self.0[open..open + end]);
        self.0 = &self.0[open + end + close..];
        Some((shape, text))
    }

    fn node(&mut self, names: &mut Names) -> Option<String> {
        self.skip_space();
        let id = self.name()?.to_owned();
        match self.bracket() {
            Some((shape, text)) => names.describe(&id, shape, text),
            None => names.touch(&id),
        }
        if self.eat(":::") {
            self.name();
        }
        if self.0.starts_with("@{") {
            let end = self.0.find('}').map_or(self.0.len(), |i| i + 1);
            self.take(end);
        }
        Some(id)
    }

    /// `A & B & C`
    fn nodes(&mut self, names: &mut Names) -> Option<Vec<String>> {
        let mut out = vec![self.node(names)?];
        loop {
            self.skip_space();
            if !self.eat("&") {
                return Some(out);
            }
            out.push(self.node(names)?);
        }
    }

    /// Garis penghubung. `Some(None)` = garis yang memang nggak kelihatan.
    fn link(&mut self) -> Option<Option<Link>> {
        self.skip_space();
        let run = |s: &str| s.len() - s.trim_start_matches(['-', '=', '.']).len();
        if self.0.starts_with("~~~") {
            self.0 = self.0.trim_start_matches('~');
            return Some(None);
        }
        let head = |c: &str| match c {
            "<" | ">" => Head::Arrow,
            "o" => Head::Dot,
            "x" => Head::Diamond,
            _ => Head::None,
        };
        let mut link = Link::new(0, 0);
        link.heads = (Head::None, Head::None);
        if let Some(c) =
            ["<", "o", "x"].into_iter().find(|c| self.0.strip_prefix(c).is_some_and(|r| run(r) > 1))
        {
            link.heads.0 = head(c);
            self.0 = &self.0[1..];
        }
        let n = run(self.0);
        if n < 2 {
            return None;
        }
        let line = self.take(n);
        if line.contains('.') {
            link.dash = Dash::Dashed;
        }
        if line.contains('=') {
            link.width = 3.5;
        }
        // "o" dan "x" juga bisa jadi awal nama shape berikutnya.
        let tip = |s: &str| {
            let after = s.chars().nth(1).is_none_or(|c| c.is_whitespace() || c == '|');
            s.starts_with('>') || after && s.starts_with(['o', 'x'])
        };
        if tip(self.0) {
            link.heads.1 = head(self.take(1));
        } else if matches!(line, "--" | "==" | "-.") {
            // Label di tengah garis: `A -- teks --> B`.
            let close = [("--", '-'), ("==", '='), ("-.", '.')].iter().find(|c| c.0 == line)?.1;
            let marks: &[&str] = match close {
                '-' => &["--"],
                '=' => &["=="],
                _ => &[".-"],
            };
            let at = marks.iter().filter_map(|m| self.0.find(m)).min()?;
            link.text = label(self.take(at));
            let n = run(self.0);
            self.take(n);
            if tip(self.0) {
                link.heads.1 = head(self.take(1));
            }
        }
        self.skip_space();
        if self.eat("|") {
            let end = self.0.find('|')?;
            link.text = label(self.take(end));
            self.eat("|");
        }
        Some(Some(link))
    }
}

/// Pecah di titik koma yang bukan bagian dari label.
fn statements(line: &str) -> Vec<&str> {
    let (mut out, mut from, mut depth, mut quoted) = (vec![], 0, 0i32, false);
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '[' | '(' | '{' if !quoted => depth += 1,
            ']' | ')' | '}' if !quoted => depth -= 1,
            ';' if !quoted && depth <= 0 => {
                out.push(&line[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(&line[from..]);
    out.into_iter().map(str::trim).filter(|s| !s.is_empty()).collect()
}

fn chain(s: &str, names: &mut Names) -> Option<()> {
    let mut c = Cursor(s);
    let mut from = c.nodes(names)?;
    loop {
        c.skip_space();
        if c.0.is_empty() {
            return Some(());
        }
        let link = c.link()?;
        let to = c.nodes(names)?;
        if let Some(link) = link {
            for a in &from {
                for b in &to {
                    names.link(a, b, link.clone());
                }
            }
        }
        from = to;
    }
}

fn subgraph(rest: &str, names: &mut Names) -> Result<(), String> {
    let mut c = Cursor(rest);
    let id = c.name().unwrap_or_default().to_owned();
    c.skip_space();
    match c.bracket() {
        Some((_, title)) if !id.is_empty() => names.open_group(&id, title),
        _ => names.open_group(rest.trim().trim_matches('"'), label(rest)),
    }
}

pub fn read(lines: &[(usize, String)], direction: Option<&str>) -> Result<Diagram, String> {
    let mut names = Names::default();
    for (n, line) in lines {
        for s in statements(line) {
            let (word, rest) = s.split_once(char::is_whitespace).unwrap_or((s, ""));
            match word {
                "subgraph" => subgraph(rest, &mut names)?,
                "end" if rest.is_empty() => {
                    if !names.close_group() {
                        return Err(cannot_read(*n, s));
                    }
                }
                // Arah per kotak belum didukung; satu diagram satu arah.
                "direction" if flow(rest.trim()).is_some() => {}
                "style" => {
                    let (name, css) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                    let fill = css.split(',').find_map(|p| hex(p.trim().strip_prefix("fill:")?));
                    if let Some(c) = fill {
                        names.paint(name, c);
                    }
                }
                w if IGNORED.contains(&w) => {}
                _ => chain(s, &mut names).ok_or_else(|| cannot_read(*n, s))?,
            }
        }
    }
    Ok(names.finish(direction.and_then(flow).unwrap_or(Flow::Down)))
}
