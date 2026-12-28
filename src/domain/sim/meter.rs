//! Pencatat hasil beberapa detik terakhir.
use std::collections::VecDeque;

/// Lama satu ember, dan banyaknya: jendelanya 3 detik.
const STEP: f64 = 0.25;
const KEEP: i64 = 12;
/// Sampel latensi per ember; selebihnya nggak bikin persentilnya lebih tepat.
const SAMPLES: usize = 400;

#[derive(Default)]
struct Bucket {
    at: i64,
    done: u32,
    failed: u32,
    /// Slot terpakai dikali lamanya.
    busy: f64,
    ms: Vec<f32>,
}

#[derive(Default)]
pub struct Meter(VecDeque<Bucket>);

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Stats {
    /// Berhasil per detik.
    pub done: f32,
    /// Gagal per detik.
    pub failed: f32,
    /// 99% selesai lebih cepat dari ini, dalam milidetik.
    pub p99: f32,
    /// Rata-rata slot terpakai.
    pub slots: f32,
}

impl Stats {
    pub fn fail_share(&self) -> f32 {
        self.failed / (self.done + self.failed).max(1e-6)
    }
}

impl Meter {
    fn bucket(&mut self, now: f64) -> &mut Bucket {
        let at = (now / STEP) as i64;
        if self.0.back().is_none_or(|b| b.at != at) {
            self.0.push_back(Bucket { at, ..Default::default() });
            while self.0.front().is_some_and(|b| b.at <= at - KEEP) {
                self.0.pop_front();
            }
        }
        self.0.back_mut().unwrap()
    }

    pub fn add(&mut self, now: f64, ms: f64, ok: bool) {
        let b = self.bucket(now);
        if !ok {
            b.failed += 1;
            return;
        }
        b.done += 1;
        if b.ms.len() < SAMPLES {
            b.ms.push(ms as f32);
        } else {
            // Ganti bergiliran, supaya yang datang belakangan juga terwakili.
            b.ms[b.done as usize % SAMPLES] = ms as f32;
        }
    }

    pub fn busy(&mut self, now: f64, area: f64) {
        self.bucket(now).busy += area;
    }

    pub fn stats(&self, now: f64) -> Stats {
        let oldest = (now / STEP) as i64 - KEEP;
        let recent = || self.0.iter().filter(move |b| b.at > oldest);
        // Ember yang sekarang belum penuh, jadi jendelanya sedikit kurang dari 3 detik.
        let span = (now - ((oldest + 1).max(0) as f64 * STEP)).max(STEP) as f32;
        let mut ms: Vec<f32> = recent().flat_map(|b| b.ms.iter().copied()).collect();
        let p99 = if ms.is_empty() {
            0.0
        } else {
            let k = (ms.len() - 1) * 99 / 100;
            *ms.select_nth_unstable_by(k, f32::total_cmp).1
        };
        Stats {
            done: recent().map(|b| b.done).sum::<u32>() as f32 / span,
            failed: recent().map(|b| b.failed).sum::<u32>() as f32 / span,
            p99,
            slots: recent().map(|b| b.busy).sum::<f64>() as f32 / span,
        }
    }
}
