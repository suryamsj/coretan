//! Mermaid `sequenceDiagram`. Posisinya ditentukan urutan teksnya, jadi nggak lewat tata letak graf.
use super::cannot_read;
use super::names::label;
use crate::domain::*;
use egui::{Pos2, Rect, pos2, vec2};

#[derive(Clone, Debug)]
struct Message {
    from: usize,
    to: usize,
    text: String,
    head: Head,
    dash: Dash,
}

#[derive(Clone, Debug)]
enum Step {
    Message(Message),
    /// Catatan di atas peserta `.0` sampai `.1`.
    Note(usize, usize, String),
    /// Awal kotak seperti `loop` dan `alt`.
    Open(String),
    /// `else` dan `and`.
    Split(String),
    Close,
}

#[derive(Clone, Debug, Default)]
pub struct Sequence {
    people: Vec<(String, String)>,
    steps: Vec<Step>,
}

/// Kotak `loop` atau `alt` yang belum ditutup, melebar mengikuti isinya.
struct Frame {
    top: f32,
    title: String,
    left: f32,
    right: f32,
    splits: Vec<(f32, String)>,
}

/// Yang panjang duluan.
const ARROWS: &[(&str, Head, Dash)] = &[
    ("<<-->>", Head::Triangle, Dash::Dashed),
    ("<<->>", Head::Triangle, Dash::Solid),
    ("-->>", Head::Triangle, Dash::Dashed),
    ("->>", Head::Triangle, Dash::Solid),
    ("--x", Head::Diamond, Dash::Dashed),
    ("-x", Head::Diamond, Dash::Solid),
    ("--)", Head::Arrow, Dash::Dashed),
    ("-)", Head::Arrow, Dash::Solid),
    ("-->", Head::None, Dash::Dashed),
    ("->", Head::None, Dash::Solid),
];

const FRAMES: &[&str] = &["loop", "alt", "opt", "par", "critical", "break", "rect"];
const FONT: f32 = 16.0;
const LABEL_FONT: f32 = 15.0;
const GLYPH: f32 = 0.58;
const HEAD: f32 = 50.0;
/// Tinggi judul kotak.
const TAB: f32 = 26.0;

fn width(s: &str, font: f32) -> f32 {
    s.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * font * GLYPH
}

fn tab_width(s: &str) -> f32 {
    even(width(s, LABEL_FONT) + 24.0)
}

fn even(v: f32) -> f32 {
    (v / 20.0).ceil() * 20.0
}

impl Sequence {
    pub fn shapes(&self) -> usize {
        self.people.len()
    }

    pub fn links(&self) -> usize {
        self.steps.iter().filter(|s| matches!(s, Step::Message(_))).count()
    }

    fn person(&mut self, name: &str) -> usize {
        let name = name.trim();
        self.people.iter().position(|p| p.0 == name).unwrap_or_else(|| {
            self.people.push((name.into(), label(name)));
            self.people.len() - 1
        })
    }

    fn message(&mut self, s: &str) -> Option<Message> {
        // Panah yang muncul paling dulu; nama boleh mengandung strip biasa.
        let hit = |a: &&(&str, Head, Dash)| s.find(a.0);
        let best =
            ARROWS.iter().filter(|a| hit(a).is_some()).min_by_key(|a| (hit(a), usize::MAX - a.0.len()))?;
        let (from, rest) = s.split_once(best.0)?;
        let (to, text) = rest.split_once(':').unwrap_or((rest, ""));
        let to = to.trim().trim_start_matches(['+', '-']);
        if from.trim().is_empty() || to.is_empty() {
            return None;
        }
        let (from, to) = (self.person(from), self.person(to));
        Some(Message { from, to, text: label(text), head: best.1, dash: best.2 })
    }

    fn note(&mut self, rest: &str) -> Option<Step> {
        let (place, text) = rest.split_once(':')?;
        let place = place.trim();
        let after = |p: &str| {
            let head = place.get(..p.len())?;
            head.eq_ignore_ascii_case(p).then(|| place[p.len()..].trim())
        };
        let names = after("over ").or(after("left of ")).or(after("right of "))?;
        let ids: Vec<usize> = names.split(',').map(|n| self.person(n)).collect();
        Some(Step::Note(*ids.iter().min()?, *ids.iter().max()?, label(text)))
    }

    /// `look` menentukan font dan tingkat coretannya.
    pub fn elements(&self, look: &Style) -> Vec<Element> {
        let mut d = Drawing::new(look);
        let columns = self.columns();
        let width_of = |i: usize| even(width(&self.people[i].1, FONT) + 40.0).max(120.0);
        let mut y = HEAD + 40.0;
        // Nomor elemen dimulai dari peserta, jadi pesan bisa langsung menunjuknya.
        let count = self.people.len() as Id;
        d.next = count;
        let mut frames: Vec<Frame> = vec![];
        for step in &self.steps {
            match step {
                Step::Message(m) => {
                    let lines = m.text.lines().count().max(1) as f32;
                    y += (lines - 1.0) * LABEL_FONT * 1.35;
                    let tick = ((y - HEAD) / TICK).round() as usize;
                    let (a, b) = (columns[m.from], columns[m.to]);
                    let right = if m.from == m.to { a + width(&m.text, LABEL_FONT) + 40.0 } else { a };
                    for f in &mut frames {
                        (f.left, f.right) = (f.left.min(a.min(b)), f.right.max(a.max(b)).max(right));
                    }
                    y += d.message(m, tick);
                }
                Step::Note(a, b, text) => {
                    let (left, right) = (columns[*a], columns[*b]);
                    let w = even(width(text, LABEL_FONT) + 40.0).clamp(100.0, 260.0);
                    let w = w.max(right - left + 80.0);
                    let lines =
                        (width(text, LABEL_FONT) / (w - 24.0)).ceil().max(text.lines().count() as f32);
                    let h = even(lines * LABEL_FONT * 1.35 + 20.0);
                    let at = Rect::from_min_size(pos2((left + right - w) / 2.0, y - 20.0), vec2(w, h));
                    for f in &mut frames {
                        (f.left, f.right) = (f.left.min(at.min.x), f.right.max(at.max.x));
                    }
                    d.shape(ShapeKind::Rect, at, text, Some([255, 240, 173]), LABEL_FONT);
                    y += h + 30.0;
                }
                Step::Open(title) => {
                    frames.push(Frame {
                        top: y - 20.0,
                        title: title.clone(),
                        left: f32::MAX,
                        right: f32::MIN,
                        splits: vec![],
                    });
                    y += 50.0;
                }
                Step::Split(title) => {
                    if let Some(f) = frames.last_mut() {
                        f.splits.push((y - 20.0, title.clone()));
                        y += 50.0;
                    }
                }
                Step::Close => {
                    let Some(Frame { top, title, left, right, splits }) = frames.pop() else { continue };
                    let (left, right) = if left > right { (0.0, 120.0) } else { (left, right) };
                    let title_room = left - 20.0 + tab_width(&title);
                    let r = Rect::from_min_max(
                        pos2(left - 40.0, top),
                        pos2((right + 40.0).max(title_room), y - 10.0),
                    );
                    // Kotak luarnya harus memuat kotak ini juga.
                    for f in &mut frames {
                        (f.left, f.right) = (f.left.min(r.min.x + 20.0), f.right.max(r.max.x - 20.0));
                    }
                    d.frame(r, &title, &splits);
                    y += 20.0;
                }
            }
        }
        let height = even(y + 10.0);
        let lines = self.people.iter().enumerate().map(|(i, p)| {
            let w = width_of(i);
            let rect = Rect::from_min_size(pos2(columns[i] - w / 2.0, 0.0), vec2(w, height));
            let style = Style { font_size: FONT, fill: Some([210, 222, 255]), ..d.style.clone() };
            let kind = Kind::Shape { shape: ShapeKind::Lifeline, rect, wrap: false };
            element(i as Id + 1, style, &p.1, kind)
        });
        let lines: Vec<Element> = lines.collect();
        d.back.into_iter().chain(lines).chain(d.front).collect()
    }

    /// Posisi tiap peserta: cukup renggang untuk namanya dan pesan di antaranya.
    fn columns(&self) -> Vec<f32> {
        let n = self.people.len();
        let half = |i: usize| even(width(&self.people[i].1, FONT) + 40.0).max(120.0) / 2.0;
        let mut gaps: Vec<f32> = (1..n).map(|i| half(i - 1) + half(i) + 40.0).collect();
        for s in &self.steps {
            let Step::Message(m) = s else { continue };
            let (a, b) = (m.from.min(m.to), m.from.max(m.to));
            let need = width(&m.text, LABEL_FONT) + 50.0;
            if a == b {
                if let Some(g) = gaps.get_mut(a) {
                    *g = g.max(need + 40.0);
                }
                continue;
            }
            let have: f32 = gaps[a..b].iter().sum();
            if have < need {
                let more = (need - have) / (b - a) as f32;
                gaps[a..b].iter_mut().for_each(|g| *g += more);
            }
        }
        let mut x = 0.0;
        let mut out = vec![0.0; n.min(1)];
        for g in gaps {
            x += even(g);
            out.push(x);
        }
        out
    }
}

fn element(id: Id, style: Style, text: &str, kind: Kind) -> Element {
    Element {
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
    }
}

struct Drawing {
    style: Style,
    next: Id,
    /// Kotak di belakang garis peserta, dan sisanya di depan.
    back: Vec<Element>,
    front: Vec<Element>,
}

impl Drawing {
    fn new(look: &Style) -> Self {
        let style =
            Style { font: look.font, sketch: look.sketch, fill_style: FillStyle::Solid, ..Style::default() };
        Self { style, next: 0, back: vec![], front: vec![] }
    }

    fn id(&mut self) -> Id {
        self.next += 1;
        self.next
    }

    fn shape(&mut self, shape: ShapeKind, rect: Rect, text: &str, fill: Option<Rgb>, font_size: f32) {
        let style = Style { fill, font_size, ..self.style.clone() };
        let e = element(self.id(), style, text, Kind::Shape { shape, rect, wrap: false });
        self.front.push(e);
    }

    /// Return jarak ke langkah berikutnya.
    fn message(&mut self, m: &Message, tick: usize) -> f32 {
        let loops = m.from == m.to;
        let side = loops.then_some(Side::Right);
        let end = |i: usize, row: usize, head| {
            let bind = Bind::new(i as Id + 1, side).row(Some(row));
            End { pos: Pos2::ZERO, bind: Some(bind), head }
        };
        let route = if loops { Route::Elbow } else { Route::Straight };
        let last = if loops { tick + 3 } else { tick };
        let c =
            Connector { a: end(m.from, tick, Head::None), b: end(m.to, last, m.head), route, via: vec![] };
        let style = Style { font_size: LABEL_FONT, dash: m.dash, ..self.style.clone() };
        let e = element(self.id(), style, &m.text, Kind::Connector(c));
        self.front.push(e);
        if loops { 80.0 } else { 50.0 }
    }

    /// Judul kotak: berlatar supaya nggak ketiban garis peserta di belakangnya.
    fn tab(&mut self, at: Pos2, text: &str, width: f32) {
        let gray = [134, 142, 150];
        let style = Style {
            font_size: LABEL_FONT,
            fill: Some([232, 236, 240]),
            stroke: gray,
            text: Some(INK),
            width: 1.0,
            sketch: 0,
            ..self.style.clone()
        };
        let rect = Rect::from_min_size(at, vec2(width, TAB));
        let e = element(self.id(), style, text, Kind::Shape { shape: ShapeKind::Rect, rect, wrap: false });
        self.front.push(e);
    }

    fn frame(&mut self, r: Rect, title: &str, splits: &[(f32, String)]) {
        let gray = Style { stroke: [134, 142, 150], ..self.style.clone() };
        // Kotak dalam selesai duluan, jadi yang luar diselipkan di belakangnya.
        let kind = Kind::Shape { shape: ShapeKind::Rect, rect: r, wrap: false };
        let e = element(self.id(), gray.clone(), "", kind);
        self.back.insert(0, e);
        if !title.is_empty() {
            self.tab(r.min, title, tab_width(title));
        }
        for (y, title) in splits {
            let end = |x: f32| End { pos: pos2(x, *y), bind: None, head: Head::None };
            let c = Connector { a: end(r.min.x), b: end(r.max.x), route: Route::Straight, via: vec![] };
            let style = Style { dash: Dash::Dashed, ..gray.clone() };
            let e = element(self.id(), style, "", Kind::Connector(c));
            self.back.push(e);
            self.tab(pos2(r.min.x, *y), title, tab_width(title));
        }
    }
}

pub fn read(lines: &[(usize, String)]) -> Result<Sequence, String> {
    let mut d = Sequence::default();
    // Untuk tiap `end`: kotak yang digambar, atau `box` yang cuma mengelompokkan peserta.
    let mut open: Vec<bool> = vec![];
    let mut numbered = false;
    for (n, line) in lines {
        let s = line.trim().trim_end_matches(';').trim();
        let bad = || cannot_read(*n, s);
        let (word, rest) = s.split_once(char::is_whitespace).unwrap_or((s, ""));
        let rest = rest.trim();
        match word {
            "participant" | "actor" | "create" => {
                let rest = rest.trim_start_matches("participant ").trim_start_matches("actor ");
                let (name, title) = rest.split_once(" as ").unwrap_or((rest, rest));
                let i = d.person(name);
                d.people[i].1 = label(title);
            }
            "autonumber" => numbered = rest != "off",
            "activate" | "deactivate" | "destroy" | "title" | "title:" | "link" | "links" => {}
            "accTitle:" | "accDescr:" => {}
            "box" => open.push(false),
            "end" if rest.is_empty() => match open.pop() {
                Some(true) => d.steps.push(Step::Close),
                Some(false) => {}
                None => return Err(bad()),
            },
            "else" | "and" | "option" if open.contains(&true) => {
                d.steps.push(Step::Split(format!("[{}]", label(if rest.is_empty() { word } else { rest }))));
            }
            _ if word.eq_ignore_ascii_case("note") => {
                let step = d.note(rest).ok_or_else(bad)?;
                d.steps.push(step);
            }
            w if FRAMES.contains(&w) && !ARROWS.iter().any(|a| rest.starts_with(a.0)) => {
                open.push(true);
                let title = if w == "rect" { String::new() } else { format!("{w} [{}]", label(rest)) };
                d.steps.push(Step::Open(title.replace(" []", "")));
            }
            _ => {
                let mut m = d.message(s).ok_or_else(bad)?;
                if numbered {
                    m.text = format!("{}. {}", d.links() + 1, m.text);
                }
                d.steps.push(Step::Message(m));
            }
        }
    }
    for _ in open.iter().filter(|o| **o) {
        d.steps.push(Step::Close);
    }
    Ok(d)
}
