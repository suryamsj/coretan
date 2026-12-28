//! Cari beban tertinggi yang masih sanggup dilayani.
use super::{Engine, Id, Network};

/// Beban tertinggi yang dicoba, per detik.
pub const HIGHEST: f32 = 10_000.0;
/// Lama tiap percobaan, dalam detik simulasi.
const TRIAL: f64 = 8.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Limit {
    pub load: f32,
    /// Yang duluan nggak sanggup; `None` = kuat sampai `HIGHEST`.
    pub gives: Option<Id>,
}

fn strained(net: &Network, load: f32) -> Option<Id> {
    let mut e = Engine::new(net.clone(), load);
    while e.now < TRIAL {
        e.advance(TRIAL - e.now);
    }
    e.culprit().or_else(|| e.too_slow())
}

/// Naikkan dua kali lipat sampai ada yang menyerah, lalu persempit di antaranya.
pub fn limit(net: &Network) -> Limit {
    let (mut low, mut high) = (0.0, 8.0);
    let mut gives = loop {
        if let Some(id) = strained(net, high) {
            break id;
        }
        if high >= HIGHEST {
            return Limit { load: HIGHEST, gives: None };
        }
        (low, high) = (high, (high * 2.0).min(HIGHEST));
    };
    for _ in 0..5 {
        let middle = (low + high) / 2.0;
        match strained(net, middle) {
            Some(id) => (high, gives) = (middle, id),
            None => low = middle,
        }
    }
    Limit { load: low, gives: Some(gives) }
}
