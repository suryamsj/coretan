//! Kumpulkan shape dan kotak berdasarkan namanya, karena boleh dipakai sebelum dijelaskan.
use super::diagram::{Diagram, Group, Link, Node, Spot};
use crate::domain::layout::Flow;
use crate::domain::{Rgb, ShapeKind};
use crate::formats::html::strip_html;
use crate::lang::tr;

/// Kotak di dalam kotak yang masih dilayani.
const MAX_DEPTH: usize = 24;

struct Named {
    name: String,
    /// `None` = baru disebut, belum dijelaskan.
    look: Option<(ShapeKind, String)>,
    fill: Option<Rgb>,
    group: Option<usize>,
}

struct Loose {
    from: String,
    to: String,
    link: Link,
}

#[derive(Default)]
pub struct Names {
    nodes: Vec<Named>,
    groups: Vec<(String, Group)>,
    links: Vec<Loose>,
    open: Vec<usize>,
}

pub fn flow(s: &str) -> Option<Flow> {
    match s {
        "TB" | "TD" | "BT" => Some(Flow::Down),
        "LR" | "RL" => Some(Flow::Right),
        _ => None,
    }
}

/// Rapikan label Mermaid: tanda kutip, entitas, dan `<br>`.
pub fn label(s: &str) -> String {
    let s = s.trim();
    let s = s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(s);
    let s = s.trim_matches('`').replace("#quot;", "\"").replace("\\n", "\n").replace("**", "");
    let s = if s.contains(['<', '&']) { strip_html(&s) } else { s };
    s.trim().replace("#lt;", "<").replace("#gt;", ">")
}

impl Names {
    fn slot(&mut self, name: &str) -> &mut Named {
        let i = self.nodes.iter().position(|n| n.name == name).unwrap_or_else(|| {
            self.nodes.push(Named { name: name.into(), look: None, fill: None, group: None });
            self.nodes.len() - 1
        });
        &mut self.nodes[i]
    }

    /// Catat shape di kotak yang lagi terbuka.
    pub fn touch(&mut self, name: &str) {
        let open = self.open.last().copied();
        let n = self.slot(name);
        n.group = n.group.or(open);
    }

    pub fn describe(&mut self, name: &str, shape: ShapeKind, text: String) {
        self.touch(name);
        self.slot(name).look = Some((shape, text));
    }

    /// Seperti `describe`, tanpa mengubah kotak tempatnya.
    pub fn look(&mut self, name: &str, shape: ShapeKind, text: String) {
        self.slot(name).look = Some((shape, text));
    }

    pub fn paint(&mut self, name: &str, fill: Rgb) {
        self.slot(name).fill = Some(fill);
    }

    pub fn link(&mut self, from: &str, to: &str, link: Link) {
        self.links.push(Loose { from: from.into(), to: to.into(), link });
    }

    pub fn open_group(&mut self, name: &str, title: String) -> Result<(), String> {
        if self.open.len() >= MAX_DEPTH {
            return Err(tr("The groups are nested too deeply.").into());
        }
        let parent = self.open.last().copied();
        self.groups.push((name.into(), Group { title, parent }));
        self.open.push(self.groups.len() - 1);
        Ok(())
    }

    /// Return false kalau nggak ada kotak yang terbuka.
    pub fn close_group(&mut self) -> bool {
        self.open.pop().is_some()
    }

    pub fn finish(mut self, flow: Flow) -> Diagram {
        // Nama yang ternyata kotak nggak jadi shape sendiri.
        let groups = &self.groups;
        let group_of = |name: &str| groups.iter().position(|g| g.0 == name);
        self.nodes.retain(|n| n.look.is_some() || group_of(&n.name).is_none());
        let spot = |name: &str| {
            let node = self.nodes.iter().position(|n| n.name == name).map(Spot::Node);
            node.or(group_of(name).map(Spot::Group))
        };
        let mut d = Diagram::new(flow);
        d.links = self
            .links
            .iter()
            .filter_map(|l| Some(Link { from: spot(&l.from)?, to: spot(&l.to)?, ..l.link.clone() }))
            .collect();
        d.nodes = self
            .nodes
            .into_iter()
            .map(|n| {
                let (shape, text) = n.look.unwrap_or((ShapeKind::Rect, n.name));
                Node { fill: n.fill, group: n.group, ..Node::new(shape, text) }
            })
            .collect();
        d.groups = self.groups.into_iter().map(|g| g.1).collect();
        d
    }
}
