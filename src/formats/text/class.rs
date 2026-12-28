//! Mermaid `classDiagram`.
use super::cannot_read;
use super::diagram::{Diagram, Link};
use super::names::{Names, flow, label};
use crate::domain::layout::Flow;
use crate::domain::{Dash, Head, ShapeKind};

#[derive(Default)]
struct Class {
    name: String,
    title: Option<String>,
    /// `<<interface>>` dan sejenisnya.
    kind: String,
    fields: Vec<String>,
    methods: Vec<String>,
}

impl Class {
    fn member(&mut self, s: &str) {
        let s = s.trim().trim_end_matches(';').trim();
        if let Some(kind) = s.strip_prefix("<<").and_then(|s| s.strip_suffix(">>")) {
            self.kind = kind.trim().into();
        } else if s.contains('(') {
            self.methods.push(generic(s));
        } else if !s.is_empty() {
            self.fields.push(generic(s));
        }
    }

    fn text(&self) -> String {
        let title = self.title.clone().unwrap_or_else(|| generic(&self.name));
        let title = if self.kind.is_empty() { title } else { format!("«{}» {title}", self.kind) };
        let mut out = vec![title];
        out.extend(self.fields.iter().cloned());
        if !self.methods.is_empty() {
            if !self.fields.is_empty() {
                out.push("--".into());
            }
            out.extend(self.methods.iter().cloned());
        }
        out.join("\n")
    }
}

/// `List~int~` ditulis `List<int>`; penanda abstrak dan statis di belakangnya dibuang.
fn generic(s: &str) -> String {
    let mut open = true;
    let swap = |c: char| {
        if c != '~' {
            return c;
        }
        open = !open;
        if open { '>' } else { '<' }
    };
    s.trim_end_matches(['*', '$']).chars().map(swap).collect()
}

#[derive(Default)]
struct Classes(Vec<Class>);

impl Classes {
    fn slot(&mut self, name: &str) -> &mut Class {
        let i = self.0.iter().position(|c| c.name == name).unwrap_or_else(|| {
            self.0.push(Class { name: name.into(), ..Class::default() });
            self.0.len() - 1
        });
        &mut self.0[i]
    }
}

/// Nama tanpa kutip, gaya `:::merah`, dan tipe `~T~` di belakangnya.
fn class_name(s: &str) -> &str {
    let s = s.split(":::").next().unwrap_or(s);
    s.split('~').next().unwrap_or(s).trim().trim_matches('`')
}

/// `A "1" *-- "many" B : berisi`
fn relation(s: &str) -> Option<(String, String, Link)> {
    let (at, line) = ["--", ".."].iter().filter_map(|l| Some((s.find(l)?, *l))).min()?;
    let (left, right) = (&s[..at], &s[at + 2..]);
    let marks = [("<|", Head::Hollow), ("*", Head::Diamond), ("o", Head::OpenDiamond), ("<", Head::Arrow)];
    let mut link = Link::new(0, 0).heads(Head::None, Head::None);
    let mut left = left.trim_end();
    for (mark, head) in marks {
        // "o" juga huruf; baru dianggap tanda kalau terpisah dari nama di depannya.
        if let Some(rest) = left.strip_suffix(mark)
            && (mark != "o" || rest.ends_with([' ', '"']))
        {
            (left, link.heads.0) = (rest.trim_end(), head);
            break;
        }
    }
    let mut right = right;
    for (mark, head) in marks.map(|m| {
        (
            if m.0 == "<|" {
                "|>"
            } else if m.0 == "<" {
                ">"
            } else {
                m.0
            },
            m.1,
        )
    }) {
        if let Some(rest) = right.strip_prefix(mark)
            && (mark != "o" || rest.starts_with([' ', '"']))
        {
            (right, link.heads.1) = (rest, head);
            break;
        }
    }
    if line == ".." {
        link.dash = Dash::Dashed;
    }
    let quoted = |s: &str| -> Option<(String, String)> {
        let (before, rest) = s.split_once('"')?;
        let (inside, after) = rest.split_once('"')?;
        Some((inside.trim().to_owned(), format!("{before}{after}")))
    };
    // Tulisan setelah titik dua, tapi bukan `:::gaya`.
    let split = right.replace(":::", "\u{1}\u{1}\u{1}");
    let (right, text) = split.split_once(':').unwrap_or((&split, ""));
    let right = right.replace('\u{1}', ":");
    let (many_a, left) = quoted(left).unwrap_or((String::new(), left.into()));
    let (many_b, right) = quoted(&right).unwrap_or((String::new(), right));
    let (a, b) = (class_name(&left), class_name(&right));
    let plain = |s: &str| !s.is_empty() && !s.contains(char::is_whitespace);
    if !plain(a) || !plain(b) {
        return None;
    }
    let counts = match (many_a.as_str(), many_b.as_str()) {
        ("", "") => String::new(),
        (a, "") => a.into(),
        ("", b) => b.into(),
        (a, b) => format!("{a} : {b}"),
    };
    link.text = [label(text), counts].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
    Some((a.into(), b.into(), link))
}

pub fn read(lines: &[(usize, String)]) -> Result<Diagram, String> {
    let (mut names, mut classes) = (Names::default(), Classes::default());
    let mut way = Flow::Down;
    let mut body: Option<String> = None;
    for (n, line) in lines {
        let s = line.trim();
        let bad = || cannot_read(*n, s);
        if let Some(name) = &body {
            match s.strip_suffix('}') {
                Some(last) => {
                    classes.slot(name).member(last);
                    body = None;
                }
                None => classes.slot(name).member(s),
            }
            continue;
        }
        let (word, rest) = s.split_once(char::is_whitespace).unwrap_or((s, ""));
        let rest = rest.trim();
        if word == "class" {
            let (head, inside) = match rest.split_once('{') {
                Some((h, b)) => (h.trim(), Some(b)),
                None => (rest, None),
            };
            let (name, title) = match head.split_once('[') {
                Some((n, t)) => (class_name(n), Some(label(t.split(']').next().unwrap_or(t)))),
                None => (class_name(head), head.contains('~').then(|| generic(head))),
            };
            if name.is_empty() {
                return Err(bad());
            }
            names.touch(name);
            let class = classes.slot(name);
            class.title = title.or(class.title.take());
            match inside.map(|b| (b.trim(), b.trim().strip_suffix('}'))) {
                Some((_, Some(done))) => done.split(';').for_each(|m| class.member(m)),
                Some((first, None)) => {
                    class.member(first);
                    body = Some(name.to_owned());
                }
                None => {}
            }
        } else if word == "namespace" {
            let name = rest.trim_end_matches('{').trim();
            names.open_group(name, label(name))?;
        } else if s == "}" {
            if !names.close_group() {
                return Err(bad());
            }
        } else if word == "direction" {
            way = flow(rest).ok_or_else(bad)?;
        } else if matches!(word, "note" | "click" | "link" | "callback" | "style" | "classDef" | "cssClass") {
            // Hiasan, nggak mengubah isi diagramnya.
        } else if let Some(tail) = s.strip_prefix("<<") {
            let (kind, name) = tail.split_once(">>").ok_or_else(bad)?;
            let name = class_name(name);
            names.touch(name);
            classes.slot(name).kind = kind.trim().into();
        } else if let Some((a, b, link)) = relation(s) {
            for name in [&a, &b] {
                names.touch(name);
                classes.slot(name);
            }
            names.link(&a, &b, link);
        } else if let Some((name, member)) = s.split_once(':')
            && !name.trim().contains(char::is_whitespace)
        {
            let name = class_name(name);
            names.touch(name);
            classes.slot(name).member(member);
        } else {
            return Err(bad());
        }
    }
    for c in &classes.0 {
        names.look(&c.name, ShapeKind::Card, c.text());
    }
    Ok(names.finish(way))
}
