//! Mermaid `stateDiagram`.
use super::cannot_read;
use super::diagram::{Diagram, Link};
use super::names::{Names, flow, label};
use crate::domain::layout::Flow;
use crate::domain::{INK, ShapeKind};
use egui::vec2;

/// Nama dalam untuk titik awal dan akhir; keduanya ditulis `[*]` di Mermaid.
const START: &str = "[*] start";
const FINISH: &str = "[*] end";

pub fn read(lines: &[(usize, String)]) -> Result<Diagram, String> {
    let mut names = Names::default();
    let mut way = Flow::Down;
    let mut note = false;
    // Titik awal/akhir beda untuk tiap kotak.
    let mut scopes = vec![0];
    let mut count = 0;
    for (n, line) in lines {
        let s = line.trim().trim_end_matches(';').trim();
        if note {
            note = s != "end note";
            continue;
        }
        let bad = || cannot_read(*n, s);
        let (word, rest) = s.split_once(char::is_whitespace).unwrap_or((s, ""));
        let rest = rest.trim();
        if let Some((a, tail)) = s.split_once("-->") {
            let (b, text) = tail.split_once(':').unwrap_or((tail, ""));
            let (a, b) = (a.trim(), b.trim());
            if a.is_empty() || b.is_empty() {
                return Err(bad());
            }
            let scope = scopes.last().unwrap_or(&0);
            let end = |s: &str, kind: &str| if s == "[*]" { format!("{kind}{scope}") } else { s.to_owned() };
            let (a, b) = (end(a, START), end(b, FINISH));
            for x in [&a, &b] {
                if x.starts_with("[*]") {
                    names.describe(x, ShapeKind::Ellipse, String::new());
                } else {
                    names.touch(x);
                }
            }
            names.link(&a, &b, Link::new(0, 0).label(label(text)));
        } else if word == "direction" {
            way = flow(rest).ok_or_else(bad)?;
        } else if word == "note" {
            // `note right of A : teks` selesai di baris yang sama.
            note = !rest.contains(':');
        } else if s == "}" {
            if !names.close_group() {
                return Err(bad());
            }
            scopes.pop();
        } else if word == "state" {
            state(rest, &mut names).ok_or_else(bad)??;
            if rest.ends_with('{') {
                count += 1;
                scopes.push(count);
            }
        } else if let Some((name, text)) = s.split_once(':') {
            names.describe(name.trim(), ShapeKind::Rounded, label(text));
        } else if s.split_whitespace().count() == 1 && s != "--" {
            names.touch(s);
        } else if s != "--" && !matches!(word, "classDef" | "class") {
            return Err(bad());
        }
    }
    let mut d = names.finish(way);
    for node in &mut d.nodes {
        if node.shape == ShapeKind::Ellipse {
            node.size = Some(vec2(20.0, 20.0));
            node.fill = Some(INK);
        } else if node.shape == ShapeKind::Rect {
            node.shape = ShapeKind::Rounded;
        }
    }
    Ok(d)
}

/// Bagian setelah kata `state`.
fn state(rest: &str, names: &mut Names) -> Option<Result<(), String>> {
    let (body, opens) = match rest.strip_suffix('{') {
        Some(b) => (b.trim(), true),
        None => (rest, false),
    };
    let (name, title) = match body.split_once(" as ") {
        Some((title, name)) => (name.trim(), label(title)),
        None => (body, body.to_owned()),
    };
    if name.is_empty() {
        return None;
    }
    if opens {
        return Some(names.open_group(name, title));
    }
    if let Some((name, kind)) = name.split_once("<<") {
        let shape = if kind.starts_with("choice") { ShapeKind::Diamond } else { ShapeKind::Rect };
        names.describe(name.trim(), shape, String::new());
    } else {
        names.describe(name, ShapeKind::Rounded, title);
    }
    Some(Ok(()))
}
