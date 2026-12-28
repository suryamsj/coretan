//! Teks jadi diagram: Mermaid dan SQL.
pub mod diagram;
mod er;
mod flowchart;
mod mindmap;
mod names;
mod sql;
mod state;

pub use diagram::Diagram;

pub struct Parsed {
    /// Nama jenisnya untuk ditampilkan, misalnya "flowchart".
    pub kind: &'static str,
    pub diagram: Diagram,
}

/// Kepala Mermaid yang dikenal tapi belum bisa dibaca.
const UNREAD: &[&str] = &[
    "sequenceDiagram",
    "classDiagram",
    "classDiagram-v2",
    "gantt",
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
        |kind, d: Result<Diagram, String>| Some(d.and_then(checked).map(|diagram| Parsed { kind, diagram }));
    match first {
        "graph" | "flowchart" | "flowchart-elk" if direction && !more => {
            done("flowchart", flowchart::read(body, second))
        }
        "stateDiagram" | "stateDiagram-v2" if second.is_none() => done("state diagram", state::read(body)),
        "erDiagram" if second.is_none() => done("ER diagram", er::read(body)),
        "mindmap" if second.is_none() => done("mind map", mindmap::read(body)),
        _ if UNREAD.contains(&first) && second.is_none() => Some(Err(format!(
            "Coretan can't read {first} yet. It reads flowchart, stateDiagram, erDiagram, mindmap, and SQL."
        ))),
        _ if sql::looks_like(text) => done("ER diagram", sql::read(text)),
        _ => None,
    }
}

fn checked(d: Diagram) -> Result<Diagram, String> {
    match d.nodes.len() {
        0 => Err("There are no shapes in this text yet.".into()),
        n if n > MAX_SHAPES => Err(format!("This has {n} shapes. The limit is {MAX_SHAPES}.")),
        _ => Ok(d),
    }
}

fn cannot_read(line: usize, text: &str) -> String {
    let short: String = text.trim().chars().take(60).collect();
    format!("Line {line}: can't read \"{short}\"")
}
