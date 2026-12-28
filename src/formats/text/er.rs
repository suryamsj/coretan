//! Mermaid `erDiagram`.
use super::cannot_read;
use super::diagram::{Diagram, Link, Node, Spot};
use super::names::label;
use crate::domain::layout::Flow;
use crate::domain::{Column, Dash, Head, ShapeKind, rows};

fn table(d: &mut Diagram, names: &mut Vec<String>, raw: &str) -> usize {
    // `p[Person]` = nama pendek dengan judul.
    let (name, title) = match raw.split_once('[') {
        Some((n, t)) => (n.trim(), label(t.trim_end_matches(']'))),
        None => (raw.trim().trim_matches('"'), String::new()),
    };
    let i = names.iter().position(|n| n == name).unwrap_or_else(|| {
        names.push(name.to_owned());
        d.node(Node::new(ShapeKind::Card, name))
    });
    if !title.is_empty() {
        let body = d.nodes[i].text.split_once('\n').map(|t| format!("\n{}", t.1)).unwrap_or_default();
        d.nodes[i].text = title + &body;
    }
    i
}

fn head(mark: &str) -> Head {
    match (mark.contains(['{', '}']), mark.contains('o')) {
        (true, true) => Head::ZeroMany,
        (true, false) => Head::OneMany,
        (false, true) => Head::ZeroOne,
        (false, false) => Head::One,
    }
}

/// `CUSTOMER ||--o{ ORDER : places`
fn relation(s: &str) -> Option<(&str, &str, &str, bool, String)> {
    let (left, text) = s.split_once(':').unwrap_or((s, ""));
    let mut words = left.split_whitespace();
    let (a, mark, b) = (words.next()?, words.next()?, words.next()?);
    let dashed = mark.contains("..");
    (words.next().is_none() && (dashed || mark.contains("--"))).then(|| (a, mark, b, dashed, label(text)))
}

/// `string name PK "keterangan"` jadi `name: string PK`.
fn column(s: &str) -> Option<String> {
    let s = s.split('"').next()?;
    let mut words = s.split_whitespace();
    let (kind, name) = (words.next()?, words.next()?);
    let keys: Vec<&str> = words.map(|k| k.trim_matches(',')).filter(|k| !k.is_empty()).collect();
    Some(format!("{name}: {kind} {}", keys.join(" ")).trim_end().to_owned())
}

pub fn read(lines: &[(usize, String)]) -> Result<Diagram, String> {
    let mut d = Diagram::new(Flow::Right);
    let mut names = vec![];
    let mut open: Option<usize> = None;
    for (n, line) in lines {
        let s = line.trim();
        let bad = || cannot_read(*n, s);
        if let Some(i) = open {
            if s == "}" {
                open = None;
            } else {
                let col = column(s).ok_or_else(bad)?;
                d.nodes[i].text += &format!("\n{col}");
            }
        } else if let Some((a, mark, b, dashed, text)) = relation(s) {
            let (left, right) = mark.split_once(if dashed { ".." } else { "--" }).ok_or_else(bad)?;
            let (a, b) = (table(&mut d, &mut names, a), table(&mut d, &mut names, b));
            let mut link = Link::new(a, b).label(text).heads(head(left), head(right));
            if dashed {
                link.dash = Dash::Dashed;
            }
            d.links.push(link);
        } else if let Some(name) = s.strip_suffix('{') {
            open = Some(table(&mut d, &mut names, name));
        } else if s.starts_with("direction") {
            d.flow = super::names::flow(s.trim_start_matches("direction").trim()).ok_or_else(bad)?;
        } else if s.split_whitespace().count() == 1 {
            table(&mut d, &mut names, s);
        } else {
            return Err(bad());
        }
    }
    find_keys(&mut d);
    Ok(d)
}

/// Mermaid nggak menyebut kolom yang dihubungkan, jadi ditebak dari tanda dan nama kolomnya:
/// `customer_id FK` di sebelah `CUSTOMER` menempel ke `id PK` milik `CUSTOMER`.
fn find_keys(d: &mut Diagram) {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let columns: Vec<Vec<Option<Column>>> =
        d.nodes.iter().map(|n| rows(&n.text).map(Column::parse).collect()).collect();
    let names: Vec<String> =
        d.nodes.iter().map(|n| plain(n.text.lines().next().unwrap_or_default())).collect();
    let foreign = |child: usize, parent: usize| {
        let name = names[parent].trim_end_matches('s');
        let hit = |c: &Option<Column>| c.as_ref().is_some_and(|c| c.foreign && plain(&c.name).contains(name));
        columns[child].iter().position(hit).filter(|_| !name.is_empty())
    };
    let primary = |t: usize| columns[t].iter().position(|c| c.as_ref().is_some_and(|c| c.primary));
    for l in &mut d.links {
        let (Spot::Node(a), Spot::Node(b)) = (l.from, l.to) else { continue };
        if let Some(row) = foreign(b, a) {
            l.rows = (primary(a), Some(row));
        } else if let Some(row) = foreign(a, b) {
            l.rows = (Some(row), primary(b));
        }
    }
}
