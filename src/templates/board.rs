//! Papan kecil untuk menyusun template yang posisinya diatur tangan.
use crate::domain::*;
use egui::{Pos2, Rect, pos2, vec2};

pub const BLUE: Rgb = [210, 222, 255];
pub const GREEN: Rgb = [200, 240, 208];
pub const YELLOW: Rgb = [255, 240, 173];
pub const ROSE: Rgb = [255, 214, 214];
pub const SKY: Rgb = [190, 236, 242];
pub const APRICOT: Rgb = [255, 224, 186];
pub const GRAY: Rgb = [244, 246, 248];

pub struct Board {
    look: Style,
    pub elems: Vec<Element>,
}

impl Board {
    pub fn new(look: &Style) -> Self {
        let look = Style {
            font: look.font,
            sketch: look.sketch,
            fill_style: FillStyle::Solid,
            font_size: 18.0,
            ..Style::default()
        };
        Self { look, elems: vec![] }
    }

    fn push(&mut self, style: Style, text: &str, kind: Kind) -> Id {
        let id = self.elems.len() as Id + 1;
        let seed = id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 12;
        let text = text.to_owned();
        self.elems.push(Element {
            id,
            seed,
            group: None,
            style,
            text,
            angle: 0.0,
            image: None,
            step: None,
            stack: None,
            brand: None,
            sim: None,
            kind,
        });
        id
    }

    /// `at` = [x, y, lebar, tinggi].
    pub fn shape(&mut self, shape: ShapeKind, at: [f32; 4], text: &str, fill: Option<Rgb>) -> Id {
        let rect = Rect::from_min_size(pos2(at[0], at[1]), vec2(at[2], at[3]));
        let style = Style { fill, ..self.look.clone() };
        self.push(style, text, Kind::Shape { shape, rect, wrap: false })
    }

    pub fn text(&mut self, x: f32, y: f32, size: f32, text: &str) -> Id {
        let rect = Rect::from_min_size(pos2(x, y), vec2(10.0, size));
        let style = Style { font_size: size, ..self.look.clone() };
        self.push(style, text, Kind::Shape { shape: ShapeKind::Text, rect, wrap: false })
    }

    pub fn link(&mut self, a: (Id, Side), b: (Id, Side), text: &str) -> &mut Element {
        let end = |(id, side), head| End { pos: Pos2::ZERO, bind: Some(Bind::new(id, Some(side))), head };
        let c = Connector { a: end(a, Head::None), b: end(b, Head::Arrow), route: Route::Elbow, via: vec![] };
        let style = Style { font_size: 15.0, ..self.look.clone() };
        self.push(style, text, Kind::Connector(c));
        self.elems.last_mut().unwrap()
    }

    /// Garis polos tanpa kepala, ujungnya mengikuti posisi shape.
    pub fn line(&mut self, a: Id, b: Id) -> &mut Element {
        let e = self.link((a, Side::Right), (b, Side::Left), "");
        if let Some(c) = e.connector_mut() {
            c.route = Route::Straight;
            c.b.head = Head::None;
            for end in [&mut c.a, &mut c.b] {
                end.bind = end.bind.map(|b| Bind { side: None, ..b });
            }
        }
        e
    }
}
