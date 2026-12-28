//! Katalog logo teknologi.
mod marks;

pub use marks::BRANDS;

use super::style::Rgb;
use serde::{Deserialize, Serialize};

labeled_enum!(BrandGroup {
    Languages => "Languages",
    Frameworks => "Frameworks",
    Data => "Databases and data",
    Cloud => "Cloud and hosting",
    Tools => "Tools and servers",
    Ai => "AI",
    Business => "Business",
    Social => "Social",
});

#[derive(Debug)]
pub struct Brand {
    /// Tersimpan di file, jadi jangan diganti.
    pub id: &'static str,
    pub title: &'static str,
    pub group: BrandGroup,
    pub color: Rgb,
    /// Sisi kotak koordinat `path`.
    pub view: f32,
    /// Sebutan lain, huruf kecil.
    pub also: &'static [&'static str],
    /// Jalur SVG.
    pub path: &'static str,
}

/// Namanya juga kata biasa, jadi cuma dianggap logo kalau seluruh labelnya memang itu.
const COMMON: &[&str] = &[
    "apple", "argo", "bun", "c", "caddy", "claude", "clerk", "consul", "css", "dart", "expo", "express",
    "flask", "gin", "git", "go", "grab", "helm", "jest", "kong", "line", "linear", "make", "meta", "miro",
    "neon", "node", "notion", "railway", "remix", "render", "resend", "solid", "spring", "swift", "threads",
    "vault", "visa", "vite", "x", "zoom",
];

/// Potong jadi kata; tanda yang memang bagian nama, seperti `C++` dan `Next.js`, dipertahankan.
fn words(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || "+#.".contains(c)))
        .map(|w| w.trim_matches('.').to_owned())
        .filter(|w| !w.is_empty())
        .collect()
}

impl Brand {
    pub fn find(id: &str) -> Option<&'static Brand> {
        BRANDS.iter().find(|b| b.id == id)
    }

    fn names(&self) -> impl Iterator<Item = String> {
        [self.title, self.id].into_iter().chain(self.also.iter().copied()).map(str::to_lowercase)
    }

    /// Logo yang namanya disebut di `text`; yang paling panjang menang.
    pub fn named_in(text: &str) -> Option<&'static Brand> {
        let text = words(text);
        let mut best: Option<(usize, &Brand)> = None;
        for b in BRANDS {
            for name in b.names() {
                let name = words(&name);
                let common = name.len() == 1 && COMMON.contains(&name[0].as_str());
                let hit = !name.is_empty()
                    && if common { text == name } else { text.windows(name.len()).any(|w| w == name) };
                let size = name.iter().map(String::len).sum();
                if hit && best.is_none_or(|x| size > x.0) {
                    best = Some((size, b));
                }
            }
        }
        best.map(|b| b.1)
    }

    pub fn matches(&self, search: &str) -> bool {
        self.names().any(|n| n.contains(search))
    }
}
