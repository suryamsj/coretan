//! Relasi siap pakai antar tabel dan class, mengikuti notasi bakunya: crow's foot untuk ERD,
//! angka di tiap ujung dan bentuk kepala panah untuk UML.
use super::element::Connector;
use super::style::{Dash, Head};

/// Sekelompok relasi yang notasinya sama.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Notation {
    /// Crow's foot.
    Erd,
    /// Angka di kedua ujung.
    Uml,
    /// Hubungan antar class: kepala panah dan jenis garisnya.
    Class,
}

impl Notation {
    pub const ALL: [Notation; 3] = [Notation::Erd, Notation::Uml, Notation::Class];

    pub fn label(self) -> &'static str {
        match self {
            Notation::Erd => "Tables (crow's foot)",
            Notation::Uml => "UML (numbers)",
            Notation::Class => "Between classes",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Relation {
    pub label: &'static str,
    pub notation: Notation,
    heads: (Head, Head),
    /// Kosong = nggak mengubah tulisan ujungnya.
    ends: (&'static str, &'static str),
    dash: Dash,
}

const fn relation(
    notation: Notation,
    label: &'static str,
    heads: (Head, Head),
    ends: (&'static str, &'static str),
    dash: Dash,
) -> Relation {
    Relation { label, notation, heads, ends, dash }
}

use Head::{Arrow, Diamond, Hollow, None as Plain, One, OpenDiamond, ZeroMany};
use Notation::*;

/// Awal konektor = sisi pertama di namanya: "satu ke banyak" berarti satu di awal, banyak di akhir.
pub const RELATIONS: &[Relation] = &[
    relation(Erd, "One to one", (One, One), ("", ""), Dash::Solid),
    relation(Erd, "One to many", (One, ZeroMany), ("", ""), Dash::Solid),
    relation(Erd, "Many to one", (ZeroMany, One), ("", ""), Dash::Solid),
    relation(Erd, "Many to many", (ZeroMany, ZeroMany), ("", ""), Dash::Solid),
    relation(Uml, "One to one", (Plain, Plain), ("1", "1"), Dash::Solid),
    relation(Uml, "One to many", (Plain, Plain), ("1", "0..*"), Dash::Solid),
    relation(Uml, "Many to one", (Plain, Plain), ("0..*", "1"), Dash::Solid),
    relation(Uml, "Many to many", (Plain, Plain), ("0..*", "0..*"), Dash::Solid),
    relation(Class, "Association", (Plain, Plain), ("", ""), Dash::Solid),
    relation(Class, "Inheritance", (Plain, Hollow), ("", ""), Dash::Solid),
    relation(Class, "Implements", (Plain, Hollow), ("", ""), Dash::Dashed),
    relation(Class, "Dependency", (Plain, Arrow), ("", ""), Dash::Dashed),
    relation(Class, "Aggregation", (OpenDiamond, Plain), ("", ""), Dash::Solid),
    relation(Class, "Composition", (Diamond, Plain), ("", ""), Dash::Solid),
];

/// Apakah sisi ini "banyak". `None` kalau bukan tanda jumlah.
fn many(head: Head) -> Option<bool> {
    match head {
        Head::One | Head::ZeroOne => Some(false),
        Head::Many | Head::OneMany | Head::ZeroMany => Some(true),
        _ => None,
    }
}

fn many_text(text: &str) -> Option<bool> {
    let last = text.trim().rsplit("..").next()?;
    match last {
        "1" => Some(false),
        "*" | "n" | "N" | "m" | "M" => Some(true),
        _ => last.parse::<u32>().ok().map(|n| n > 1),
    }
}

impl Relation {
    /// Relasi yang sekarang ditunjukkan konektornya.
    pub fn of(c: &Connector, dash: Dash) -> Option<&'static Relation> {
        let heads = (c.a.head, c.b.head);
        let sides = many(heads.0).zip(many(heads.1));
        let texts = many_text(&c.ends[0]).zip(many_text(&c.ends[1]));
        let own = |r: &Relation| match r.notation {
            Erd => sides.is_some() && sides == many(r.heads.0).zip(many(r.heads.1)),
            Uml => {
                heads == r.heads && texts.is_some() && texts == many_text(r.ends.0).zip(many_text(r.ends.1))
            }
            // Garis polos belum tentu dimaksudkan sebagai asosiasi.
            Class => r.heads != (Plain, Plain) && heads == r.heads && dash == r.dash,
        };
        RELATIONS.iter().find(|r| own(r))
    }

    pub fn apply(&self, c: &mut Connector, dash: &mut Dash) {
        let counts = c.ends.iter().all(|t| t.is_empty() || many_text(t).is_some());
        // Belah ketupat agregasi dan komposisi tetap boleh punya angka.
        let keeps = self.notation == Uml && [c.a.head, c.b.head].iter().all(|h| many(*h).is_none());
        if !keeps {
            (c.a.head, c.b.head, *dash) = (self.heads.0, self.heads.1, self.dash);
        }
        match self.notation {
            Uml => c.ends = [self.ends.0.into(), self.ends.1.into()],
            // Jumlahnya sudah ditunjukkan kepalanya, jadi angkanya nggak perlu dobel.
            Erd if counts => c.ends = Default::default(),
            _ => {}
        }
    }
}
