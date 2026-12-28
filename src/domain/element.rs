//! Elemen di kanvas: shape, konektor, dan coretan bebas.
use super::brand::Brand;
use super::gantt::Gantt;
use super::geometry::Geo;
use super::lanes::Lanes;
use super::shape::ShapeKind;
use super::sim::Sim;
use super::stack::Stack;
use super::style::{Head, Route, Style};
use egui::{Pos2, Rect, Vec2, emath::Rot2};
use serde::{Deserialize, Serialize};

pub type Id = u64;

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
    /// Sisi yang sama kalau susunannya diputar antara ke kanan dan ke bawah.
    pub fn turned(self) -> Side {
        match self {
            Side::Right => Side::Bottom,
            Side::Bottom => Side::Right,
            Side::Left => Side::Top,
            Side::Top => Side::Left,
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

/// Tempelan ujung konektor ke sebuah shape. `side: None` = mengambang, ikut posisi shape lawan.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Bind {
    pub id: Id,
    pub side: Option<Side>,
    /// Menempel ke baris tabel atau titik waktu ini, bukan ke seluruh shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<usize>,
}

impl Bind {
    pub fn new(id: Id, side: Option<Side>) -> Self {
        Self { id, side, row: None }
    }
    pub fn row(self, row: Option<usize>) -> Self {
        Self { row, ..self }
    }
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
    /// Tulisan kecil di dekat ujung awal dan akhirnya, misalnya "1" dan "0..*".
    #[serde(default, skip_serializing_if = "no_text")]
    pub ends: [String; 2],
}

fn no_text(ends: &[String; 2]) -> bool {
    ends.iter().all(String::is_empty)
}

impl Connector {
    pub fn new(a: End, b: End, route: Route) -> Self {
        Self { a, b, route, via: vec![], ends: Default::default() }
    }
    pub fn via(self, via: Vec<Pos2>) -> Self {
        Self { via, ..self }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Kind {
    /// `wrap` hanya dipakai `ShapeKind::Text`: false = lebar ngikutin isi.
    Shape {
        shape: ShapeKind,
        rect: Rect,
        wrap: bool,
    },
    Connector(Connector),
    Draw {
        pts: Vec<Pos2>,
    },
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
    /// Urutan muncul di presentasi bertahap, mulai dari 1. `None` = otomatis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<u32>,
    /// Auto layout untuk isi kotak ini.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<Stack>,
    /// Lajur-lajurnya, untuk `ShapeKind::Pool`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lanes: Option<Lanes>,
    /// Daftar pekerjaannya, untuk `ShapeKind::Gantt`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gantt: Option<Gantt>,
    /// Logo teknologi, id-nya di katalog `brand`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brand: Option<String>,
    /// Cara kerjanya saat disimulasikan. `None` = ditebak.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sim: Option<Sim>,
    /// Nggak bisa diklik, digeser, atau dihapus di kanvas sampai dibuka lagi.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<Goto>,
    pub kind: Kind,
}

/// Tujuan sebuah elemen kalau dibuka.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Goto {
    Web(String),
    /// Nomor halaman, mulai dari 0.
    Page(usize),
}

/// Acakan garis bawaan untuk sebuah id. JSON aman untuk integer sampai 2^53.
pub fn seed_of(id: Id) -> u64 {
    id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 12
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

impl Element {
    pub fn new(id: Id, style: Style, text: impl Into<String>, kind: Kind) -> Self {
        Self {
            id,
            seed: seed_of(id),
            group: None,
            style,
            text: text.into(),
            angle: 0.0,
            image: None,
            step: None,
            stack: None,
            lanes: None,
            gantt: None,
            brand: None,
            sim: None,
            locked: false,
            link: None,
            kind,
        }
    }
    /// Semua tulisannya, termasuk yang di ujung konektor.
    pub fn texts(&self) -> impl Iterator<Item = &str> {
        let ends = self.connector().map(|c| c.ends.iter()).into_iter().flatten();
        let lanes = self.lanes.iter().flat_map(|l| l.list.iter().map(|l| &l.name));
        let tasks = self.gantt.iter().flat_map(|g| g.tasks.iter().map(|t| &t.name));
        std::iter::once(&self.text)
            .chain(ends)
            .chain(lanes)
            .chain(tasks)
            .map(String::as_str)
            .filter(|t| !t.is_empty())
    }
    pub fn logo(&self) -> Option<&'static Brand> {
        Brand::find(self.brand.as_deref()?)
    }
    /// Baris pertama tulisannya.
    pub fn title(&self) -> &str {
        self.text.lines().next().unwrap_or_default()
    }
    /// Boleh diberi logo: semua shape yang punya label.
    pub fn takes_logo(&self) -> bool {
        self.shape().is_some_and(|s| {
            use ShapeKind::*;
            !matches!(s.0, Text | Image | Lifeline | Pool | Gantt)
        })
    }
    /// Selalu tegak, nggak bisa diputar.
    pub fn upright(&self) -> bool {
        self.stack.is_some() || self.is_pool() || self.is_gantt()
    }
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
            if let Some(s) = &mut e.stack {
                s.items = s.items.iter().filter_map(|i| map.get(i).copied()).collect();
            }
            if let Some(c) = e.connector_mut() {
                for end in [&mut c.a, &mut c.b] {
                    end.bind = end.bind.and_then(|b| Some(Bind { id: *map.get(&b.id)?, ..b }));
                }
            }
            e
        })
        .collect()
}
