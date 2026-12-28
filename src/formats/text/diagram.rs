//! Diagram sebagai graf: shape, sambungan, dan kotak pengelompok. Posisinya dihitung otomatis.
use crate::domain::layout::{Flow, Track, arrange};
use crate::domain::sim::Sim;
use crate::domain::*;
use egui::{Pos2, Rect, Vec2, vec2};

#[derive(Clone, Debug)]
pub struct Node {
    pub shape: ShapeKind,
    pub text: String,
    pub fill: Option<Rgb>,
    /// `None` = pas dengan tulisannya.
    pub size: Option<Vec2>,
    pub group: Option<usize>,
    /// Id logo di katalog `brand`.
    pub brand: Option<&'static str>,
    pub sim: Option<Sim>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    Node(usize),
    Group(usize),
}

#[derive(Clone, Debug)]
pub struct Link {
    pub from: Spot,
    pub to: Spot,
    pub text: String,
    pub heads: (Head, Head),
    pub dash: Dash,
    pub width: f32,
    /// Baris tabel yang dihubungkan, kalau ujungnya tabel.
    pub rows: (Option<usize>, Option<usize>),
}

#[derive(Clone, Debug, Default)]
pub struct Group {
    pub title: String,
    pub parent: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Diagram {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    pub groups: Vec<Group>,
    pub flow: Flow,
    pub route: Route,
}

impl Node {
    pub fn new(shape: ShapeKind, text: impl Into<String>) -> Self {
        Self { shape, text: text.into(), fill: None, size: None, group: None, brand: None, sim: None }
    }
    pub fn fill(mut self, c: Rgb) -> Self {
        self.fill = Some(c);
        self
    }
}

impl Link {
    pub fn new(from: usize, to: usize) -> Self {
        Self {
            from: Spot::Node(from),
            to: Spot::Node(to),
            text: String::new(),
            heads: (Head::None, Head::Arrow),
            dash: Dash::Solid,
            width: 1.75,
            rows: (None, None),
        }
    }
    pub fn label(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }
    pub fn heads(mut self, a: Head, b: Head) -> Self {
        self.heads = (a, b);
        self
    }
    pub fn rows(mut self, a: Option<usize>, b: Option<usize>) -> Self {
        self.rows = (a, b);
        self
    }
    pub fn dashed(mut self) -> Self {
        self.dash = Dash::Dashed;
        self
    }
}

const FONT: f32 = 18.0;
const CARD_FONT: f32 = 14.0;
const LABEL_FONT: f32 = 15.0;
const TITLE_FONT: f32 = 16.0;
/// Lebar huruf rata-rata dibanding ukurannya. Dilebihkan sedikit karena fontnya belum diketahui di sini.
const GLYPH: f32 = 0.6;
const PAD: f32 = 30.0;
const TITLE: f32 = 30.0;

fn even(v: f32) -> f32 {
    (v / 20.0).ceil() * 20.0
}

fn chars(s: &str) -> f32 {
    s.chars().count() as f32
}

/// Ukuran shape yang muat tulisannya.
fn fitted(n: &Node) -> Vec2 {
    let lines = || n.text.lines();
    if n.shape == ShapeKind::Card {
        // Lebar tiga lajurnya: nama, tipe, dan tanda kunci.
        let (mut name, mut kind, mut marks) = (0f32, 0f32, 0f32);
        let mut plain = chars(n.text.lines().next().unwrap_or_default());
        for row in rows(&n.text) {
            match Column::parse(row) {
                Some(c) if !(c.kind.is_empty() && c.marks().is_empty()) => {
                    name = name.max(chars(&c.name));
                    kind = kind.max(chars(&c.kind) + 3.0);
                    marks = marks.max(chars(c.marks()) + 3.0);
                }
                _ => plain = plain.max(chars(row)),
            }
        }
        let w = (name + kind + marks).max(plain) * CARD_FONT * 0.62 + 30.0;
        let st = Style { font_size: CARD_FONT, ..Style::default() };
        let h = title_height(&st) + rows(&n.text).count() as f32 * row_height(&st) + ROWS_PAD * 2.0;
        return vec2(even(w.max(140.0)), even(h));
    }
    let start = n.shape.default_size();
    if n.shape.label_below() {
        return start;
    }
    let word = n.text.split_whitespace().map(chars).fold(0.0, f32::max) * FONT * GLYPH;
    let line = lines().map(chars).fold(0.0, f32::max) * FONT * GLYPH;
    let want = line.min(200.0).max(word);
    let rows: f32 = lines().map(|l| (chars(l) * FONT * GLYPH / want.max(1.0) * 1.1).ceil().max(1.0)).sum();
    let logo = if n.brand.is_some() { FONT * 2.3 } else { 0.0 };
    let want = vec2(want + logo, rows * FONT * 1.35);
    let mut size = vec2(even(start.x * 0.75), even(start.y * 0.7));
    // Tiap shape menyisakan ruang tulisan yang beda, jadi dibesarkan sampai muat.
    for _ in 0..200 {
        let room = n.shape.label_rect(Rect::from_min_size(Pos2::ZERO, size)).size();
        match (room.x < want.x, room.y < want.y) {
            (false, false) => break,
            (x, y) => size += vec2(20.0 * x as u8 as f32, 20.0 * y as u8 as f32),
        }
    }
    size
}

/// Isi satu kotak yang posisinya sudah jadi, mulai dari (0, 0).
#[derive(Default)]
struct Block {
    size: Vec2,
    spots: Vec<(Spot, Rect)>,
    tracks: Vec<(usize, Track)>,
}

impl Diagram {
    pub fn new(flow: Flow) -> Self {
        Self { nodes: vec![], links: vec![], groups: vec![], flow, route: Route::Elbow }
    }

    pub fn node(&mut self, n: Node) -> usize {
        self.nodes.push(n);
        self.nodes.len() - 1
    }

    fn parent(&self, s: Spot) -> Option<usize> {
        match s {
            Spot::Node(i) => self.nodes[i].group,
            Spot::Group(g) => self.groups[g].parent,
        }
    }

    /// Leluhur `s` yang jadi anak langsung `scope`.
    fn lifted(&self, mut s: Spot, scope: Option<usize>) -> Option<Spot> {
        while self.parent(s) != scope {
            s = Spot::Group(self.parent(s)?);
        }
        Some(s)
    }

    fn block(&self, scope: Option<usize>) -> Block {
        let all = (0..self.nodes.len()).map(Spot::Node).chain((0..self.groups.len()).map(Spot::Group));
        let items: Vec<Spot> = all.filter(|s| self.parent(*s) == scope).collect();
        let inner: Vec<Option<Block>> = items
            .iter()
            .map(|s| match s {
                Spot::Group(g) => Some(self.block(Some(*g))),
                Spot::Node(_) => None,
            })
            .collect();
        let sizes: Vec<Vec2> = items
            .iter()
            .zip(&inner)
            .map(|(s, b)| match (s, b) {
                (_, Some(b)) => {
                    let Spot::Group(g) = s else { unreachable!("cuma kotak yang punya isi") };
                    let title = chars(&self.groups[*g].title) * TITLE_FONT * GLYPH;
                    let size = b.size.max(vec2(title.max(60.0), 40.0)) + vec2(PAD * 2.0, PAD * 2.0 + TITLE);
                    vec2(even(size.x), even(size.y))
                }
                (Spot::Node(i), _) => {
                    let n = &self.nodes[*i];
                    n.size.unwrap_or_else(|| fitted(n)) + below(n)
                }
                _ => Vec2::ZERO,
            })
            .collect();
        let find = |s: Spot| self.lifted(s, scope).and_then(|s| items.iter().position(|i| *i == s));
        let edges: Vec<(usize, (usize, usize))> = self
            .links
            .iter()
            .enumerate()
            .filter_map(|(i, l)| {
                let pair = (find(l.from)?, find(l.to)?);
                (pair.0 != pair.1).then_some((i, pair))
            })
            .collect();
        let widest =
            self.links.iter().map(|l| l.text.lines().map(chars).fold(0.0, f32::max)).fold(0.0, f32::max);
        let gap = match self.flow {
            Flow::Down => 80.0,
            _ => (widest.min(24.0) * LABEL_FONT * GLYPH + 60.0).max(80.0),
        };
        let pairs: Vec<(usize, usize)> = edges.iter().map(|e| e.1).collect();
        let done = arrange(&sizes, &pairs, self.flow, gap);
        let mut out = Block::default();
        for ((spot, r), b) in items.iter().zip(&done.rects).zip(inner) {
            out.size = out.size.max(r.max.to_vec2());
            let own = if let Spot::Node(i) = spot { r.size() - below(&self.nodes[*i]) } else { r.size() };
            out.spots.push((*spot, Rect::from_min_size(r.min, own)));
            if let Some(b) = b {
                // Isinya di tengah kotak, di bawah judul.
                let free = r.size() - vec2(0.0, TITLE) - b.size;
                let at = (r.min + vec2(0.0, TITLE) + free / 2.0).to_vec2();
                let at = vec2((at.x / 10.0).round() * 10.0, (at.y / 10.0).round() * 10.0);
                out.spots.extend(b.spots.iter().map(|(s, r)| (*s, r.translate(at))));
                out.tracks.extend(
                    b.tracks
                        .into_iter()
                        .map(|(i, t)| (i, Track { via: t.via.iter().map(|p| *p + at).collect(), ..t })),
                );
            }
        }
        for ((i, _), t) in edges.iter().zip(done.tracks) {
            // Garis yang menembus kotak dibiarkan mencari sisinya sendiri.
            let l = &self.links[*i];
            if self.parent(l.from) == scope && self.parent(l.to) == scope {
                out.tracks.push((*i, t));
            }
        }
        out
    }

    /// `look` menentukan font dan tingkat coretannya.
    pub fn elements(&self, look: &Style) -> Vec<Element> {
        let block = self.block(None);
        let style =
            Style { font: look.font, sketch: look.sketch, fill_style: FillStyle::Solid, ..Style::default() };
        let id = |s: Spot| match s {
            Spot::Node(i) => i as Id + 1,
            Spot::Group(g) => (self.nodes.len() + g) as Id + 1,
        };
        let mut next = (self.nodes.len() + self.groups.len()) as Id;
        let make = |id: Id, style: Style, text: &str, kind: Kind| Element {
            id,
            seed: id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 12,
            group: None,
            style,
            text: text.into(),
            angle: 0.0,
            image: None,
            step: None,
            stack: None,
            brand: None,
            sim: None,
            kind,
        };
        let (mut boxes, mut shapes, mut links) = (vec![], vec![], vec![]);
        for (spot, rect) in &block.spots {
            match spot {
                Spot::Group(g) => {
                    let st = Style { stroke: [134, 142, 150], fill: Some([244, 246, 248]), ..style.clone() };
                    let kind = Kind::Shape { shape: ShapeKind::Rounded, rect: *rect, wrap: false };
                    boxes.push(make(id(*spot), st, "", kind));
                    if !self.groups[*g].title.is_empty() {
                        next += 1;
                        let st = Style { font_size: TITLE_FONT, ..style.clone() };
                        let at = Rect::from_min_size(rect.min + vec2(14.0, 10.0), vec2(40.0, 20.0));
                        let kind = Kind::Shape { shape: ShapeKind::Text, rect: at, wrap: false };
                        boxes.push(make(next, st, &self.groups[*g].title, kind));
                    }
                }
                Spot::Node(i) => {
                    let n = &self.nodes[*i];
                    let mut st = Style { fill: n.fill, font_size: FONT, ..style.clone() };
                    if n.shape == ShapeKind::Card {
                        (st.font, st.font_size) = (Font::Mono, CARD_FONT);
                    }
                    let kind = Kind::Shape { shape: n.shape, rect: *rect, wrap: false };
                    let made = make(id(*spot), st, &n.text, kind);
                    shapes.push(Element { brand: n.brand.map(str::to_owned), sim: n.sim, ..made });
                }
            }
        }
        for (i, l) in self.links.iter().enumerate() {
            let track = block.tracks.iter().find(|t| t.0 == i).map(|t| &t.1);
            let loops = l.from == l.to;
            let sides = match track {
                Some(t) => (Some(t.sides.0), Some(t.sides.1)),
                None if loops => (Some(Side::Right), Some(Side::Bottom)),
                None => (None, None),
            };
            let end = |s: Spot, side: Option<Side>, row: Option<usize>, head| {
                let side = side.filter(|_| row.is_none());
                End { pos: Pos2::ZERO, bind: Some(Bind::new(id(s), side).row(row)), head }
            };
            next += 1;
            let st = Style { font_size: LABEL_FONT, dash: l.dash, width: l.width, ..style.clone() };
            let c = Connector {
                a: end(l.from, sides.0, l.rows.0, l.heads.0),
                b: end(l.to, sides.1, l.rows.1, l.heads.1),
                route: self.route,
                via: track.filter(|_| l.rows == (None, None)).map(|t| t.via.clone()).unwrap_or_default(),
            };
            links.push(make(next, st, &l.text, Kind::Connector(c)));
        }
        boxes.into_iter().chain(links).chain(shapes).collect()
    }
}

/// Ruang untuk tulisan di bawah shape ikon, dan untuk angka simulasinya.
fn below(n: &Node) -> Vec2 {
    let lines = if n.shape.label_below() { n.text.lines().count() as f32 } else { 0.0 };
    let card = if n.sim.is_some() { 60.0 } else { 0.0 };
    vec2(0.0, even(lines * FONT * 1.35) + card)
}
