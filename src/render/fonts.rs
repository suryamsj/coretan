//! Font diambil dari sistem saat jalan, dengan cadangan font bawaan egui kalau nggak ketemu.
use crate::domain::Font;
use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

const HAND: &[(&str, u32)] = &[
    ("/System/Library/Fonts/Supplemental/ChalkboardSE.ttc", 0),
    ("/System/Library/Fonts/Supplemental/Bradley Hand Bold.ttf", 0),
    ("C:\\Windows\\Fonts\\segoepr.ttf", 0),
    ("C:\\Windows\\Fonts\\Inkfree.ttf", 0),
    ("/usr/share/fonts/truetype/comic-neue/ComicNeue-Regular.ttf", 0),
];
const SANS: &[(&str, u32)] = &[
    ("/System/Library/Fonts/HelveticaNeue.ttc", 0),
    ("C:\\Windows\\Fonts\\segoeui.ttf", 0),
    ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
];
/// Pasangan tebal dari `SANS`, dengan urutan yang sama.
const BOLD: &[(&str, u32)] = &[
    ("/System/Library/Fonts/HelveticaNeue.ttc", 1),
    ("C:\\Windows\\Fonts\\segoeuib.ttf", 0),
    ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 0),
];

pub struct Fonts {
    pub defs: FontDefinitions,
}

impl Fonts {
    pub fn load() -> Self {
        let mut defs = FontDefinitions::default();
        let sans_fallback = defs.families[&FontFamily::Proportional].clone();
        for (name, family, list) in [
            ("hand", FontFamily::Name("hand".into()), HAND),
            ("sans", FontFamily::Proportional, SANS),
            ("bold", super::text::bold(), BOLD),
        ] {
            let mut chain = sans_fallback.clone();
            if let Some((bytes, ix)) = list.iter().find_map(|(p, i)| Some((std::fs::read(p).ok()?, *i))) {
                defs.font_data.insert(name.into(), Arc::new(FontData::from_blob(Arc::new(bytes), ix)));
                chain.insert(0, name.into());
            }
            defs.families.insert(family, chain);
        }
        Self { defs }
    }

    /// Data font utama untuk sebuah keluarga, dipakai export PNG.
    pub fn primary(&self, f: Font) -> &FontData {
        self.first(&super::text::family(f))
    }

    pub fn bold(&self) -> &FontData {
        self.first(&super::text::bold())
    }

    fn first(&self, family: &FontFamily) -> &FontData {
        &self.defs.font_data[&self.defs.families[family][0]]
    }
}
