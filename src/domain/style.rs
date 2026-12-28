//! Gaya gambar sebuah elemen.
use serde::{Deserialize, Serialize};

pub type Rgb = [u8; 3];
pub const INK: Rgb = [30, 30, 30];

labeled_enum!(FillStyle { Solid => "Solid", Hachure => "Hachure", Cross => "Cross" });
labeled_enum!(Dash { Solid => "Solid", Dashed => "Dashed", Dotted => "Dotted" });
labeled_enum!(Font { Hand => "Hand", Sans => "Sans", Mono => "Mono" });
labeled_enum!(Route { Straight => "Straight", Elbow => "Elbow", Curved => "Curved" });
labeled_enum!(Head {
    None => "None", Arrow => "Arrow", Triangle => "Triangle", Hollow => "Hollow triangle",
    Diamond => "Diamond", OpenDiamond => "Hollow diamond", Dot => "Dot", One => "Exactly one",
    ZeroOne => "Zero or one", OneMany => "One or more", ZeroMany => "Zero or more", Many => "Crow's foot",
});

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
