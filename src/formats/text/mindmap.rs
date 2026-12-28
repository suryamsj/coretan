//! Mermaid `mindmap`: tingkatannya dari spasi di awal baris.
use super::diagram::{Diagram, Link, Node};
use super::names::label;
use crate::domain::layout::Flow;
use crate::domain::{Head, Rgb, Route, ShapeKind};
use crate::lang::trf;

/// Warna tiap cabang utama.
pub const BRANCHES: [Rgb; 6] =
    [[210, 222, 255], [200, 240, 208], [255, 240, 173], [255, 214, 214], [190, 236, 242], [255, 224, 186]];

fn node(s: &str) -> Node {
    let forms = [
        ("((", "))", ShapeKind::Ellipse),
        ("))", "((", ShapeKind::Cloud),
        ("{{", "}}", ShapeKind::Hexagon),
        (")", "(", ShapeKind::Cloud),
        ("[", "]", ShapeKind::Rect),
        ("(", ")", ShapeKind::Rounded),
    ];
    for (open, close, shape) in forms {
        if let Some(body) = s.strip_suffix(close)
            && let Some(at) = body.find(open)
        {
            return Node::new(shape, label(&body[at + open.len()..]));
        }
    }
    Node::new(ShapeKind::Rounded, label(s))
}

pub fn read(lines: &[(usize, String)]) -> Result<Diagram, String> {
    let mut d = Diagram::new(Flow::Sides);
    d.route = Route::Curved;
    // (jarak dari kiri, nomor shape), dari akar ke yang terakhir.
    let mut trail: Vec<(usize, usize)> = vec![];
    for (n, line) in lines {
        let s = line.trim();
        if s.starts_with("::icon") || s.starts_with(":::") {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        while trail.last().is_some_and(|t| t.0 >= indent) {
            trail.pop();
        }
        if trail.is_empty() && !d.nodes.is_empty() {
            return Err(trf("Line {}: a mind map can only have one root. Indent this line.", &[n]));
        }
        let i = d.node(node(s));
        if let Some((_, parent)) = trail.last().copied() {
            let branch = d.links.iter().filter(|l| l.from == super::diagram::Spot::Node(0)).count();
            d.nodes[i].fill = if parent == 0 { Some(BRANCHES[branch % 6]) } else { d.nodes[parent].fill };
            d.links.push(Link::new(parent, i).heads(Head::None, Head::None));
        }
        trail.push((indent, i));
    }
    Ok(d)
}
