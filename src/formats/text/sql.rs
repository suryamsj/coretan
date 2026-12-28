//! `CREATE TABLE` jadi diagram ER. Cukup longgar untuk MySQL, PostgreSQL, SQLite, dan SQL Server.
use super::diagram::{Diagram, Link, Node};
use crate::domain::layout::Flow;
use crate::domain::{Head, ShapeKind};
use crate::lang::trf;

#[derive(Clone, PartialEq, Debug)]
enum Token {
    Word(String),
    /// Nama atau teks dalam tanda kutip; nggak pernah dianggap kata kunci.
    Quoted(String),
    Mark(char),
}

impl Token {
    fn is(&self, word: &str) -> bool {
        matches!(self, Token::Word(w) if w.eq_ignore_ascii_case(word))
    }
    fn text(&self) -> String {
        match self {
            Token::Word(s) | Token::Quoted(s) => s.clone(),
            Token::Mark(c) => c.to_string(),
        }
    }
}

pub fn looks_like(text: &str) -> bool {
    let t = tokens(text);
    let start = t.iter().position(|t| t.is("create"));
    // Harus di awal kalimat SQL, bukan di tengah tulisan biasa.
    start.is_some_and(|i| {
        (i == 0 || t[i - 1] == Token::Mark(';'))
            && t[i..].iter().take(5).any(|t| t.is("table"))
            && t[i..].contains(&Token::Mark('('))
    })
}

fn tokens(text: &str) -> Vec<Token> {
    let mut out = vec![];
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '-' if it.peek() == Some(&'-') => while it.next().is_some_and(|c| c != '\n') {},
            '#' => while it.next().is_some_and(|c| c != '\n') {},
            '/' if it.peek() == Some(&'*') => {
                let mut last = ' ';
                it.next();
                for c in it.by_ref() {
                    if last == '*' && c == '/' {
                        break;
                    }
                    last = c;
                }
            }
            '"' | '`' | '\'' | '[' => {
                let close = if c == '[' { ']' } else { c };
                out.push(Token::Quoted(it.by_ref().take_while(|c| *c != close).collect()));
            }
            c if c.is_alphanumeric() || c == '_' => {
                let mut w = String::from(c);
                while let Some(c) = it.next_if(|c| c.is_alphanumeric() || matches!(c, '_' | '$')) {
                    w.push(c);
                }
                out.push(Token::Word(w));
            }
            c if c.is_whitespace() => {}
            c => out.push(Token::Mark(c)),
        }
    }
    out
}

/// Nama tabel mulai di `i`, skemanya dibuang. Return (nama, posisi setelahnya).
fn table_name(t: &[Token], mut i: usize) -> Option<(String, usize)> {
    let mut name = t.get(i)?.text();
    while t.get(i + 1) == Some(&Token::Mark('.')) {
        i += 2;
        name = t.get(i)?.text();
    }
    Some((name, i + 1))
}

/// Posisi setelah kurung penutup untuk kurung buka di `i`.
fn after_group(t: &[Token], i: usize) -> usize {
    let mut depth = 0;
    for (k, x) in t.iter().enumerate().skip(i) {
        match x {
            Token::Mark('(') => depth += 1,
            Token::Mark(')') => {
                depth -= 1;
                if depth == 0 {
                    return k + 1;
                }
            }
            _ => {}
        }
    }
    t.len()
}

/// Nama-nama di dalam kurung yang dibuka di `i`.
fn names_in(t: &[Token], i: usize) -> Vec<String> {
    if t.get(i) != Some(&Token::Mark('(')) {
        return vec![];
    }
    let inner = &t[i + 1..after_group(t, i).saturating_sub(1).max(i + 1)];
    inner.iter().filter(|x| !matches!(x, Token::Mark(_))).map(Token::text).collect()
}

/// Pecah di koma terluar.
fn split(t: &[Token]) -> Vec<&[Token]> {
    let (mut out, mut from, mut depth) = (vec![], 0, 0);
    for (i, x) in t.iter().enumerate() {
        match x {
            Token::Mark('(') => depth += 1,
            Token::Mark(')') => depth -= 1,
            Token::Mark(',') if depth == 0 => {
                out.push(&t[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(&t[from..]);
    out.retain(|p| !p.is_empty());
    out
}

struct Column {
    name: String,
    kind: String,
    primary: bool,
    foreign: bool,
}

struct Table {
    name: String,
    columns: Vec<Column>,
}

struct Reference {
    from: String,
    columns: Vec<String>,
    to: String,
    /// Kolom tujuannya; kosong = primary key.
    keys: Vec<String>,
}

/// Tabel tujuan dari kata `REFERENCES` di `t`.
fn target(t: &[Token]) -> Option<(String, Vec<String>)> {
    let i = t.iter().position(|x| x.is("references"))?;
    let (name, next) = table_name(t, i + 1)?;
    Some((name, names_in(t, next)))
}

/// Syarat tabel: PRIMARY KEY, FOREIGN KEY, dan sejenisnya. Return false kalau ini sebuah kolom.
fn constraint(part: &[Token], table: &mut Table, refs: &mut Vec<Reference>) -> bool {
    let named = part[0].is("constraint");
    let t = if named { part.get(2..).unwrap_or_default() } else { part };
    let Some(first) = t.first() else { return named };
    let key = t.get(1).is_some_and(|x| x.is("key"));
    if first.is("primary") && key {
        let open = t.iter().position(|x| *x == Token::Mark('(')).unwrap_or(t.len());
        let keys = names_in(t, open);
        table.columns.iter_mut().filter(|c| keys.contains(&c.name)).for_each(|c| c.primary = true);
        true
    } else if first.is("foreign") && key {
        let open = t.iter().position(|x| *x == Token::Mark('(')).unwrap_or(t.len());
        if let Some((to, keys)) = target(t) {
            refs.push(Reference { from: table.name.clone(), columns: names_in(t, open), to, keys });
        }
        true
    } else {
        let paren = |i: usize| t.get(i) == Some(&Token::Mark('('));
        let index =
            ["key", "index", "unique", "fulltext", "spatial", "exclude", "check"].iter().any(|w| first.is(w));
        // Kolom juga boleh bernama `key`; bedanya, kolom diikuti tipe.
        let length = matches!(t.get(3), Some(Token::Word(w)) if w.starts_with(|c: char| c.is_ascii_digit()));
        named
            || index
                && (paren(1) || paren(2) && !length || t.get(1).is_some_and(|x| x.is("key") || x.is("index")))
    }
}

fn column(part: &[Token]) -> Option<Column> {
    let name = part.first()?.text();
    let mut kind = part.get(1).filter(|x| matches!(x, Token::Word(_))).map(Token::text).unwrap_or_default();
    if part.get(2) == Some(&Token::Mark('(')) && kind.len() < 12 && !kind.eq_ignore_ascii_case("enum") {
        kind += &format!("({})", names_in(part, 2).join(","));
    }
    let primary = part.windows(2).any(|w| w[0].is("primary") && w[1].is("key"));
    Some(Column { name, kind: kind.to_lowercase(), primary, foreign: false })
}

pub fn read(text: &str) -> Result<Diagram, String> {
    let all = tokens(text);
    let mut tables: Vec<Table> = vec![];
    let mut refs: Vec<Reference> = vec![];
    for t in all.split(|x| *x == Token::Mark(';')) {
        let Some(at) = t.iter().position(|x| x.is("table")) else { continue };
        let skip = |mut i: usize| {
            while t.get(i).is_some_and(|x| ["if", "not", "exists", "only"].iter().any(|w| x.is(w))) {
                i += 1;
            }
            i
        };
        let Some((name, next)) = table_name(t, skip(at + 1)) else { continue };
        if t[0].is("create") && t.get(next) == Some(&Token::Mark('(')) {
            let end = after_group(t, next);
            if end == t.len() && t.last() != Some(&Token::Mark(')')) {
                return Err(trf("Table {} is missing its closing bracket.", &[&name]));
            }
            let mut table = Table { name: name.clone(), columns: vec![] };
            for part in split(&t[next + 1..end - 1]) {
                if !constraint(part, &mut table, &mut refs)
                    && let Some(c) = column(part)
                {
                    if let Some((to, keys)) = target(part) {
                        refs.push(Reference { from: name.clone(), columns: vec![c.name.clone()], to, keys });
                    }
                    table.columns.push(c);
                }
            }
            tables.push(table);
        } else if t[0].is("alter") {
            let mut dummy = Table { name, columns: vec![] };
            for part in split(&t[next..]) {
                let from = part.iter().position(|x| x.is("constraint") || x.is("foreign"));
                if let Some(i) = from {
                    constraint(&part[i..], &mut dummy, &mut refs);
                }
            }
        }
    }
    Ok(draw(tables, &refs))
}

fn draw(mut tables: Vec<Table>, refs: &[Reference]) -> Diagram {
    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    for r in refs {
        for t in tables.iter_mut().filter(|t| same(&t.name, &r.from)) {
            t.columns.iter_mut().filter(|c| r.columns.contains(&c.name)).for_each(|c| c.foreign = true);
        }
    }
    let mut d = Diagram::new(Flow::Right);
    for t in &tables {
        let mut text = t.name.clone();
        for c in &t.columns {
            let marks = [(c.primary, " PK"), (c.foreign, " FK")].map(|m| if m.0 { m.1 } else { "" }).concat();
            let kind = if c.kind.is_empty() { String::new() } else { format!(": {}", c.kind) };
            text += &format!("\n{}{kind}{marks}", c.name);
        }
        d.node(Node::new(ShapeKind::Card, text));
    }
    for r in refs {
        // Induk di kiri, anaknya (yang banyak) di kanan.
        let find = |name: &str| tables.iter().position(|t| same(&t.name, name));
        if let (Some(parent), Some(child)) = (find(&r.to), find(&r.from)) {
            let row = |t: &Table, name: Option<&String>| {
                t.columns.iter().position(|c| name.is_some_and(|n| same(&c.name, n)))
            };
            let key = row(&tables[parent], r.keys.first())
                .or_else(|| tables[parent].columns.iter().position(|c| c.primary));
            let link = Link::new(parent, child).heads(Head::One, Head::ZeroMany);
            d.links.push(link.rows(key, row(&tables[child], r.columns.first())));
        }
    }
    d
}
