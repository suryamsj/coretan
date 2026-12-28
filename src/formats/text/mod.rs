//! Teks jadi diagram: Mermaid dan SQL.
mod class;
pub mod diagram;
mod er;
mod flowchart;
mod gantt;
mod mindmap;
mod names;
mod sequence;
mod sql;
mod state;

pub use diagram::Diagram;
pub use sequence::Sequence;

use crate::domain::{Element, Gantt, Style};
use crate::lang::{tr, trf};

pub struct Parsed {
    /// Nama jenisnya untuk ditampilkan, misalnya "flowchart".
    pub kind: &'static str,
    pub body: Body,
}

pub enum Body {
    Graph(Diagram),
    Sequence(Sequence),
    /// Judul dan pekerjaannya.
    Gantt(String, Gantt),
}

impl Parsed {
    /// `look` menentukan font dan tingkat coretannya.
    pub fn elements(&self, look: &Style) -> Vec<Element> {
        match &self.body {
            Body::Graph(d) => d.elements(look),
            Body::Sequence(s) => s.elements(look),
            Body::Gantt(title, g) => vec![gantt::element(title, g, look)],
        }
    }

    /// Jumlah shape dan konektornya.
    pub fn counts(&self) -> (usize, usize) {
        match &self.body {
            Body::Graph(d) => (d.nodes.len(), d.links.len()),
            Body::Sequence(s) => (s.shapes(), s.links()),
            Body::Gantt(_, g) => (g.tasks.iter().filter(|t| !t.section).count(), 0),
        }
    }
}

/// Kepala Mermaid yang dikenal tapi belum bisa dibaca.
const UNREAD: &[&str] = &[
    "pie",
    "journey",
    "gitGraph",
    "timeline",
    "quadrantChart",
    "requirementDiagram",
    "sankey-beta",
    "C4Context",
];

const MAX_SHAPES: usize = 1500;

/// Buang pagar Markdown, judul YAML, dan komentar. Nomor barisnya tetap sama dengan aslinya.
fn clean(text: &str) -> Vec<(usize, String)> {
    let mut lines: Vec<(usize, String)> = text
        .trim_start_matches('\u{feff}')
        .lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l.trim_end().replace('\t', "    ")))
        .filter(|(_, l)| !l.trim_start().starts_with("```") && !l.trim_start().starts_with("%%"))
        .skip_while(|(_, l)| l.trim().is_empty())
        .collect();
    if lines.first().is_some_and(|l| l.1.trim() == "---")
        && let Some(end) = lines.iter().skip(1).position(|l| l.1.trim() == "---")
    {
        lines.drain(..end + 2);
    }
    lines.retain(|l| !l.1.trim().is_empty());
    lines
}

/// `None` kalau teksnya bukan Mermaid atau SQL.
pub fn read(text: &str) -> Option<Result<Parsed, String>> {
    let lines = clean(text);
    let header = lines.first()?.1.trim().trim_end_matches(';').to_owned();
    let mut words = header.split_whitespace();
    let (first, second, more) = (words.next()?, words.next(), words.next().is_some());
    let body = &lines[1..];
    let direction = second.is_none_or(|d| names::flow(d).is_some());
    let done =
        |kind, body: Result<Body, String>| Some(body.map(|body| Parsed { kind, body }).and_then(checked));
    let graph = |kind, d: Result<Diagram, String>| done(kind, d.map(Body::Graph));
    match first {
        "graph" | "flowchart" | "flowchart-elk" if direction && !more => {
            graph("flowchart", flowchart::read(body, second))
        }
        "stateDiagram" | "stateDiagram-v2" if second.is_none() => graph("state diagram", state::read(body)),
        "sequenceDiagram" if second.is_none() => {
            done("sequence diagram", sequence::read(body).map(Body::Sequence))
        }
        "classDiagram" | "classDiagram-v2" if second.is_none() => graph("class diagram", class::read(body)),
        "erDiagram" if second.is_none() => graph("ER diagram", er::read(body)),
        "gantt" if second.is_none() => done("Gantt chart", gantt::read(body).map(|(t, g)| Body::Gantt(t, g))),
        "mindmap" if second.is_none() => graph("mind map", mindmap::read(body)),
        _ if UNREAD.contains(&first) && second.is_none() => Some(Err(trf(
            "Coretan can't read {} yet. It reads flowchart, sequence, class, state, ER, gantt, mindmap, and SQL.",
            &[&first],
        ))),
        _ if sql::looks_like(text) => graph("ER diagram", sql::read(text)),
        _ => None,
    }
}

fn checked(p: Parsed) -> Result<Parsed, String> {
    let (shapes, links) = p.counts();
    match shapes.max(links) {
        0 => Err(tr("There are no shapes in this text yet.").into()),
        n if n > MAX_SHAPES => Err(trf("This has {} shapes. The limit is {}.", &[&n, &MAX_SHAPES])),
        _ => Ok(p),
    }
}

fn cannot_read(line: usize, text: &str) -> String {
    let short: String = text.trim().chars().take(60).collect();
    trf("Line {}: can't read \"{}\"", &[&line, &short])
}
