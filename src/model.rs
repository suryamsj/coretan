//! Model dokumen: semua yang disimpan ke file `.coretan`.
use crate::geom::Geo;
use crate::images::{self, Images};
use egui::{Pos2, Rect, Vec2, emath::Rot2};
use serde::{Deserialize, Serialize};

pub type Id = u64;
pub type Rgb = [u8; 3];
pub const INK: Rgb = [30, 30, 30];

macro_rules! labeled_enum {
    ($name:ident { $($var:ident => $label:expr),+ $(,)? }) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
        pub enum $name { $($var),+ }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$var),+];
            pub fn label(self) -> &'static str { match self { $($name::$var => $label),+ } }
        }
    };
}

labeled_enum!(ShapeKind {
    Rect => "Rectangle", Rounded => "Rounded", Ellipse => "Ellipse", Diamond => "Decision",
    Parallelogram => "Input / output", Hexagon => "Preparation", Process => "Subprocess", Document => "Document",
    Cylinder => "Database", Queue => "Queue", Cloud => "Cloud", Actor => "Actor",
    Card => "Table / class", Note => "Note", Triangle => "Triangle", Text => "Text",
    Image => "Image",
});
labeled_enum!(FillStyle { Solid => "Solid", Hachure => "Hachure", Cross => "Cross" });
labeled_enum!(Dash { Solid => "Solid", Dashed => "Dashed", Dotted => "Dotted" });
labeled_enum!(Font { Hand => "Hand", Sans => "Sans", Mono => "Mono" });
labeled_enum!(Route { Straight => "Straight", Elbow => "Elbow", Curved => "Curved" });
labeled_enum!(Head {
    None => "None", Arrow => "Arrow", Triangle => "Triangle", Hollow => "Hollow triangle",
    Diamond => "Diamond", Dot => "Dot", Many => "Crow's foot",
});

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

impl Side {
    pub fn dir(self) -> Vec2 {
        match self {
            Side::Top => Vec2::new(0.0, -1.0),
            Side::Right => Vec2::new(1.0, 0.0),
            Side::Bottom => Vec2::new(0.0, 1.0),
            Side::Left => Vec2::new(-1.0, 0.0),
        }
    }
    pub fn opposite(self) -> Side {
        match self {
            Side::Top => Side::Bottom,
            Side::Right => Side::Left,
            Side::Bottom => Side::Top,
            Side::Left => Side::Right,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Style {
    pub stroke: Rgb,
    pub fill: Option<Rgb>,
    pub fill_style: FillStyle,
    pub width: f32,
    pub dash: Dash,
    /// 0 = rapi (draw.io), 1..=2 = makin coret-coretan (Excalidraw).
    pub sketch: u8,
    pub opacity: f32,
    pub font: Font,
    pub font_size: f32,
    /// `None` = ikut warna garis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<Rgb>,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            stroke: INK,
            fill: None,
            fill_style: FillStyle::Hachure,
            width: 1.75,
            dash: Dash::Solid,
            sketch: 1,
            opacity: 1.0,
            font: Font::Hand,
            font_size: 20.0,
            text: None,
        }
    }
}

/// Tempelan ujung konektor ke sebuah shape. `side: None` = mengambang, ikut posisi shape lawan.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Bind {
    pub id: Id,
    pub side: Option<Side>,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct End {
    pub pos: Pos2,
    pub bind: Option<Bind>,
    pub head: Head,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Connector {
    pub a: End,
    pub b: End,
    pub route: Route,
    #[serde(default)]
    pub via: Vec<Pos2>,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Kind {
    /// `wrap` hanya dipakai `ShapeKind::Text`: false = lebar ngikutin isi.
    Shape { shape: ShapeKind, rect: Rect, wrap: bool },
    Connector(Connector),
    Draw { pts: Vec<Pos2> },
}

/// Ke rentang -180..180 derajat, dan nol yang beneran nol.
pub fn norm_angle(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let a = if a.abs() <= PI { a } else { (a + PI).rem_euclid(TAU) - PI };
    if a.abs() < 1e-4 { 0.0 } else { a }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Element {
    pub id: Id,
    pub seed: u64,
    #[serde(default)]
    pub group: Option<Id>,
    pub style: Style,
    #[serde(default)]
    pub text: String,
    /// Rotasi shape dalam radian, searah jarum jam, berporos di tengah `rect`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle: f32,
    /// Kunci ke `Doc::images`, untuk `ShapeKind::Image`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    pub kind: Kind,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

impl Element {
    pub fn shape(&self) -> Option<(ShapeKind, Rect)> {
        match &self.kind {
            Kind::Shape { shape, rect, .. } => Some((*shape, *rect)),
            _ => None,
        }
    }
    pub fn geo(&self) -> Option<Geo> {
        self.shape().map(|(kind, rect)| Geo { kind, rect, angle: self.angle })
    }
    pub fn connector(&self) -> Option<&Connector> {
        match &self.kind {
            Kind::Connector(c) => Some(c),
            _ => None,
        }
    }
    pub fn connector_mut(&mut self) -> Option<&mut Connector> {
        match &mut self.kind {
            Kind::Connector(c) => Some(c),
            _ => None,
        }
    }
    pub fn is_text(&self) -> bool {
        matches!(self.kind, Kind::Shape { shape: ShapeKind::Text, .. })
    }

    /// Putar mengelilingi `c`. Shape ikut miring, coretan dan titik konektor dipindah titiknya.
    pub fn rotate(&mut self, c: Pos2, by: f32) {
        let r = Rot2::from_angle(by);
        let turn = |p: Pos2| c + r * (p - c);
        match &mut self.kind {
            Kind::Shape { rect, .. } => {
                *rect = Rect::from_center_size(turn(rect.center()), rect.size());
                self.angle = norm_angle(self.angle + by);
            }
            _ => self.map_points(turn),
        }
    }

    /// Skala dari kotak `from` ke `to`. Shape miring dipertahankan sudutnya.
    pub fn scale(&mut self, from: Rect, to: Rect) {
        let k = to.size() / from.size().max(Vec2::splat(0.1));
        let map = |p: Pos2| to.min + (p - from.min) * k;
        match &mut self.kind {
            Kind::Shape { rect, .. } if self.angle != 0.0 => {
                let (s, c) = (self.angle.sin().powi(2), self.angle.cos().powi(2));
                let size = rect.size() * Vec2::new(c * k.x + s * k.y, s * k.x + c * k.y);
                *rect = Rect::from_center_size(map(rect.center()), size);
            }
            _ => self.map_points(map),
        }
    }

    /// Petakan semua titik. Ujung konektor yang nempel ke shape dibiarkan, dia ikut shape-nya.
    pub fn map_points(&mut self, f: impl Fn(Pos2) -> Pos2) {
        match &mut self.kind {
            Kind::Shape { rect, .. } => *rect = Rect::from_two_pos(f(rect.min), f(rect.max)),
            Kind::Draw { pts } => pts.iter_mut().for_each(|p| *p = f(*p)),
            Kind::Connector(c) => {
                for e in [&mut c.a, &mut c.b] {
                    if e.bind.is_none() {
                        e.pos = f(e.pos);
                    }
                }
                c.via.iter_mut().for_each(|p| *p = f(*p));
            }
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Page {
    pub name: String,
    pub elements: Vec<Element>,
}

impl Page {
    pub fn get(&self, id: Id) -> Option<&Element> {
        self.elements.iter().find(|e| e.id == id)
    }
    pub fn get_mut(&mut self, id: Id) -> Option<&mut Element> {
        self.elements.iter_mut().find(|e| e.id == id)
    }
}

/// 2: rotasi, warna teks sendiri, gambar.
pub const FORMAT_VERSION: u32 = 2;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Doc {
    pub coretan: u32,
    pub pages: Vec<Page>,
    #[serde(default, with = "images::as_base64", skip_serializing_if = "Images::is_empty")]
    pub images: Images,
}

impl Default for Doc {
    fn default() -> Self {
        Self { coretan: FORMAT_VERSION, pages: vec![Page { name: "Page 1".into(), elements: vec![] }], images: Images::new() }
    }
}

impl Doc {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("model selalu bisa diserialisasi")
    }

    /// Salinan tanpa gambar yang sudah nggak dipakai elemen mana pun.
    pub fn pruned(&self) -> Self {
        let mut d = self.clone();
        let used: std::collections::HashSet<&String> =
            self.pages.iter().flat_map(|p| &p.elements).filter_map(|e| e.image.as_ref()).collect();
        d.images.retain(|k, _| used.contains(k));
        d
    }

    pub fn from_json(s: &str) -> Result<Self, String> {
        let mut doc: Doc = serde_json::from_str(s).map_err(|e| format!("Not a valid Coretan file: {e}"))?;
        if doc.coretan > FORMAT_VERSION {
            return Err(format!("This file was made by a newer Coretan (format {}).", doc.coretan));
        }
        doc.coretan = FORMAT_VERSION;
        if doc.pages.is_empty() {
            doc.pages = Doc::default().pages;
        }
        Ok(doc)
    }

    pub fn max_id(&self) -> Id {
        self.pages.iter().flat_map(|p| &p.elements).map(|e| e.id.max(e.group.unwrap_or(0))).max().unwrap_or(0)
    }
}

/// Salin elemen dengan id baru, dan jaga relasi (tempelan + grup) antar salinan.
pub fn remap(elems: &[Element], next_id: &mut Id) -> Vec<Element> {
    let mut fresh = || {
        *next_id += 1;
        *next_id
    };
    let mut map = std::collections::HashMap::new();
    for e in elems {
        map.insert(e.id, fresh());
        if let Some(g) = e.group {
            map.entry(g).or_insert_with(&mut fresh);
        }
    }
    elems
        .iter()
        .cloned()
        .map(|mut e| {
            e.id = map[&e.id];
            e.group = e.group.map(|g| map[&g]);
            if let Some(c) = e.connector_mut() {
                for end in [&mut c.a, &mut c.b] {
                    end.bind = end.bind.and_then(|b| Some(Bind { id: *map.get(&b.id)?, side: b.side }));
                }
            }
            e
        })
        .collect()
}
