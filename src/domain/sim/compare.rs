//! Ukur satu sistem dengan beban tertentu, supaya dua rancangan bisa dibandingkan dengan adil.
use super::{Engine, Level, Limit, Network, limit};
use crate::domain::Id;

/// Detik pemanasan sebelum diukur, dan lama pengukurannya. Keduanya waktu simulasi.
const WARM_UP: usize = 10;
pub const MEASURED: usize = 20;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Part {
    pub id: Id,
    /// Rata-rata seberapa penuh, 0..1. `None` untuk yang nggak punya batas.
    pub busy: Option<f32>,
    pub level: Level,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Figures {
    /// Rata-rata per detik.
    pub done: f32,
    pub failed: f32,
    pub lost: f32,
    /// Milidetik untuk 1% yang paling lambat.
    pub p99: f32,
    pub limit: Limit,
    pub parts: Vec<Part>,
}

/// Acakannya selalu mulai dari angka yang sama, jadi hasilnya bisa diulang.
pub fn measure(net: &Network, load: f32) -> Figures {
    let mut engine = Engine::new(net.clone(), load);
    let second = |e: &mut Engine| (0..20).for_each(|_| e.advance(0.05));
    (0..WARM_UP).for_each(|_| second(&mut engine));
    let mut out = Figures {
        done: 0.0,
        failed: 0.0,
        lost: 0.0,
        p99: 0.0,
        limit: limit(net),
        parts: engine.nodes().map(|(id, _)| Part { id, busy: None, level: Level::Fine }).collect(),
    };
    let share = 1.0 / MEASURED as f32;
    for _ in 0..MEASURED {
        second(&mut engine);
        let total = engine.total();
        out.done += total.done * share;
        out.failed += total.failed * share;
        out.lost += engine.lost() * share;
        out.p99 += total.p99 * share;
        for (part, (_, s)) in out.parts.iter_mut().zip(engine.nodes()) {
            part.busy = s.fullness().map(|f| part.busy.unwrap_or(0.0) + f * share);
            part.level = s.level();
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Better,
    Worse,
    Same,
}

/// Beda di bawah ini dianggap kebetulan dari acakannya.
const NOISE: f32 = 0.05;

pub fn judge(before: f32, after: f32, more_is_better: bool) -> Verdict {
    let gap = after - before;
    if gap.abs() <= NOISE * before.abs().max(after.abs()) || gap.abs() < 0.05 {
        Verdict::Same
    } else if (gap > 0.0) == more_is_better {
        Verdict::Better
    } else {
        Verdict::Worse
    }
}
