//! Gantt chart: daftar pekerjaan dengan tanggal mulai dan lamanya, digambar sebagai satu elemen.
use super::document::Page;
use super::element::{Element, Id, Kind};
use super::shape::ShapeKind;
use super::table::{row_height, title_height};
use egui::{Pos2, Rect, pos2, vec2};
use serde::{Deserialize, Serialize};

/// Tanggal sebagai jumlah hari sejak 1 Januari 1970.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub struct Date(pub i32);

impl Date {
    /// `None` kalau tanggalnya nggak ada, misalnya 30 Februari.
    pub fn new(year: i32, month: u32, day: u32) -> Option<Self> {
        if !(1..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }
        // Tahun dihitung mulai Maret, jadi 29 Februari selalu di ujung.
        let y = year - (month <= 2) as i32;
        let era = y.div_euclid(400);
        let of_era = y.rem_euclid(400);
        let of_year = (153 * (month as i32 + if month > 2 { -3 } else { 9 }) + 2) / 5 + day as i32 - 1;
        let days = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
        let date = Date(era * 146_097 + days - 719_468);
        (date.parts() == (year, month, day)).then_some(date)
    }

    /// Tahun, bulan, tanggal.
    pub fn parts(self) -> (i32, u32, u32) {
        let z = self.0 + 719_468;
        let (era, of_era) = (z.div_euclid(146_097), z.rem_euclid(146_097));
        let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let m = (5 * of_year + 2) / 153;
        let month = if m < 10 { m + 3 } else { m - 9 };
        (year + era * 400 + (month <= 2) as i32, month as u32, (of_year - (153 * m + 2) / 5 + 1) as u32)
    }

    pub fn today() -> Self {
        Date(std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs() / 86_400) as i32)
    }

    /// 0 = Senin.
    pub fn weekday(self) -> i32 {
        (self.0 + 3).rem_euclid(7)
    }

    pub fn plus(self, days: i32) -> Self {
        Date(self.0.saturating_add(days))
    }

    /// `2026-01-31`, atau dengan garis miring dan titik.
    pub fn parse(s: &str) -> Option<Self> {
        let mut n = s.trim().split(['-', '/', '.']).map(|p| p.trim().parse::<u32>());
        let (y, m, d) = (n.next()?.ok()?, n.next()?.ok()?, n.next()?.ok()?);
        if n.next().is_some() {
            return None;
        }
        // 31-01-2026 juga dimengerti.
        if y <= 31 && d > 31 { Date::new(d as i32, m, y) } else { Date::new(y as i32, m, d) }
    }
}

impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (y, m, d) = self.parts();
        write!(f, "{y:04}-{m:02}-{d:02}")
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Task {
    pub name: String,
    pub start: Date,
    /// Nol = tonggak (milestone).
    pub days: u32,
    /// Persen selesai.
    #[serde(default)]
    pub done: u8,
    #[serde(default)]
    pub critical: bool,
    /// Mulai begitu pekerjaan ini selesai; `start` lalu dihitung sendiri.
    #[serde(default)]
    pub after: Option<usize>,
    /// Cuma judul bagian, tanpa batang.
    #[serde(default)]
    pub section: bool,
}

impl Task {
    pub fn new(name: impl Into<String>, start: Date, days: u32) -> Self {
        let name = name.into();
        Self { name, start, days, done: 0, critical: false, after: None, section: false }
    }
    pub fn section(name: impl Into<String>) -> Self {
        Self { section: true, ..Self::new(name, Date(0), 0) }
    }
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Gantt {
    pub tasks: Vec<Task>,
    /// Sabtu dan Minggu nggak dihitung sebagai hari kerja.
    #[serde(default)]
    pub workdays: bool,
    /// Nama bulannya bahasa Indonesia. Dicatat di sini supaya hasil export nggak ikut bahasa aplikasi.
    #[serde(default)]
    pub indonesian: bool,
}

pub const MAX_TASKS: usize = 400;
/// Awal 1900 dan awal 2200.
const OLDEST: Date = Date(-25_567);
const NEWEST: Date = Date(84_006);
/// Lama paling panjang sebuah pekerjaan.
pub const MAX_DAYS: u32 = 3650;

/// Satu garis pembagi di atas grafik.
pub struct Tick {
    pub x: f32,
    pub label: String,
    /// Awal bulan (atau tahun): labelnya di baris atas.
    pub major: bool,
}

impl Gantt {
    /// Hari pertama setelah pekerjaannya selesai.
    pub fn end(&self, t: &Task) -> Date {
        if !self.workdays {
            return t.start.plus(t.days as i32);
        }
        let mut day = t.start;
        let mut left = t.days;
        while left > 0 {
            left -= (day.weekday() < 5) as u32;
            day = day.plus(1);
        }
        day
    }

    /// Lamanya kalau selesai sebelum `to`; kebalikan `end`.
    pub fn days_until(&self, start: Date, to: Date) -> u32 {
        let span = (start.0..to.0.min(start.0.saturating_add(MAX_DAYS as i32 * 2))).map(Date);
        span.filter(|d| !self.workdays || d.weekday() < 5).count() as u32
    }

    /// Contoh awal untuk yang baru digambar.
    pub fn sample(names: [&str; 3], indonesian: bool) -> Self {
        let today = Date::today();
        let next = |name, days, after| Task { after: Some(after), ..Task::new(name, today, days) };
        let tasks = vec![Task::new(names[0], today, 5), next(names[1], 10, 0), next(names[2], 0, 1)];
        let mut g = Gantt { tasks, workdays: false, indonesian };
        g.settle();
        g
    }

    /// Hari kerja pertama mulai dari `d`.
    fn workday(&self, mut d: Date) -> Date {
        while self.workdays && d.weekday() > 4 {
            d = d.plus(1);
        }
        d
    }

    /// Hitung ulang tanggal mulai semua yang menunggu pekerjaan lain. Angka yang ngawur dari file dibatasi.
    pub fn settle(&mut self) {
        self.tasks.truncate(MAX_TASKS);
        for t in &mut self.tasks {
            t.start = t.start.clamp(OLDEST, NEWEST);
            t.days = t.days.min(MAX_DAYS);
            t.done = t.done.min(100);
        }
        let n = self.tasks.len();
        for i in 0..n {
            let t = &self.tasks[i];
            let fine = |a: usize| a < n && !self.tasks[a].section && !t.section && !self.waits_on(a, i);
            if t.after.is_some_and(|a| !fine(a)) {
                self.tasks[i].after = None;
            }
        }
        // Paling lama `n` putaran sampai rantai terpanjang selesai dihitung.
        for _ in 0..n {
            let mut moved = false;
            for i in 0..n {
                let Some(a) = self.tasks[i].after else { continue };
                let end = self.workday(self.end(&self.tasks[a]));
                moved |= self.tasks[i].start != end.min(NEWEST);
                self.tasks[i].start = end.min(NEWEST);
            }
            if !moved {
                break;
            }
        }
    }

    /// Apakah `i` langsung atau nggak langsung menunggu `on`.
    pub fn waits_on(&self, mut i: usize, on: usize) -> bool {
        for _ in 0..=self.tasks.len() {
            if i == on {
                return true;
            }
            match self.tasks.get(i).and_then(|t| t.after) {
                Some(a) => i = a,
                None => return false,
            }
        }
        true
    }

    pub fn span(&self) -> (Date, Date) {
        let bars = || self.tasks.iter().filter(|t| !t.section);
        let lo = bars().map(|t| t.start).min().unwrap_or(Date(0));
        let hi = bars().map(|t| self.end(t)).max().unwrap_or(lo);
        // Sehari kosong di kedua tepi, supaya batangnya nggak menempel ke garis.
        (lo.plus(-1), hi.max(lo.plus(5)).plus(1))
    }

    fn renumber(&mut self, to: impl Fn(usize) -> Option<usize>) {
        self.tasks.iter_mut().for_each(|t| t.after = t.after.and_then(&to));
    }

    pub fn remove(&mut self, i: usize) {
        if i < self.tasks.len() {
            self.tasks.remove(i);
            self.renumber(|a| (a != i).then_some(if a > i { a - 1 } else { a }));
        }
    }

    pub fn swap(&mut self, i: usize, to: usize) {
        if i.max(to) < self.tasks.len() {
            self.tasks.swap(i, to);
            self.renumber(|a| {
                Some(if a == i {
                    to
                } else if a == to {
                    i
                } else {
                    a
                })
            });
        }
    }

    fn month(&self, m: u32) -> &'static str {
        const EN: [&str; 12] =
            ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        const ID: [&str; 12] =
            ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"];
        if self.indonesian { ID[m as usize - 1] } else { EN[m as usize - 1] }
    }
}

impl Element {
    pub fn is_gantt(&self) -> bool {
        matches!(self.shape(), Some((ShapeKind::Gantt, _)))
    }

    fn chart(&self) -> Option<(&Gantt, Rect)> {
        Some((self.gantt.as_ref()?, self.shape().filter(|_| self.is_gantt())?.1))
    }

    /// Tinggi satu baris pekerjaan.
    pub fn task_height(&self) -> f32 {
        row_height(&self.style) + 8.0
    }

    pub fn gantt_title(&self) -> Option<Rect> {
        let (_, r) = self.chart().filter(|_| !self.text.trim().is_empty())?;
        Some(Rect::from_min_size(r.min, vec2(r.width(), title_height(&self.style))))
    }

    /// Batas atas baris bulan, baris tanggal, dan pekerjaan pertama.
    pub fn gantt_tops(&self) -> Option<[f32; 3]> {
        let (_, r) = self.chart()?;
        let top = self.gantt_title().map_or(r.min.y, |t| t.max.y);
        let h = row_height(&self.style) + 4.0;
        Some([top, top + h, top + h * 2.0])
    }

    /// Daerah grafiknya, di kanan nama pekerjaan. Lebar nama dikira-kira dari jumlah hurufnya.
    pub fn gantt_area(&self) -> Option<Rect> {
        let (g, r) = self.chart()?;
        let longest = g.tasks.iter().map(|t| t.name.chars().count()).max().unwrap_or(0) as f32;
        let names = (longest * self.style.font_size * 0.58 + 24.0).clamp(80.0, r.width() * 0.4);
        Some(Rect::from_min_max(pos2(r.min.x + names, self.gantt_tops()?[2]), r.max))
    }

    pub fn task_rect(&self, i: usize) -> Option<Rect> {
        let (g, r) = self.chart()?;
        let top = self.gantt_tops()?[2] + self.task_height() * i as f32;
        (i < g.tasks.len()).then(|| Rect::from_x_y_ranges(r.x_range(), top..=top + self.task_height()))
    }

    /// Lebar satu hari di gambar.
    pub fn day_width(&self) -> Option<f32> {
        let (lo, hi) = self.chart()?.0.span();
        Some(self.gantt_area()?.width() / (hi.0 - lo.0).max(1) as f32)
    }

    pub fn day_x(&self, d: Date) -> Option<f32> {
        Some(self.gantt_area()?.min.x + (d.0 - self.chart()?.0.span().0.0) as f32 * self.day_width()?)
    }

    /// Tempat nama pekerjaan ke-`i`.
    pub fn task_name(&self, i: usize) -> Option<Rect> {
        let row = self.task_rect(i)?;
        Some(Rect::from_x_y_ranges(row.min.x..=self.gantt_area()?.min.x, row.y_range()))
    }

    /// Batang pekerjaan ke-`i`; untuk tonggak, kotak yang memuat belah ketupatnya.
    pub fn task_bar(&self, i: usize) -> Option<Rect> {
        let (g, _) = self.chart()?;
        let t = g.tasks.get(i).filter(|t| !t.section)?;
        let row = self.task_rect(i)?.shrink2(vec2(0.0, 5.0));
        let (a, b) = (self.day_x(t.start)?, self.day_x(g.end(t))?);
        if t.days == 0 {
            return Some(Rect::from_center_size(pos2(a, row.center().y), vec2(row.height(), row.height())));
        }
        Some(Rect::from_x_y_ranges(a..=b.max(a + 2.0), row.y_range()))
    }

    /// Batang di titik `p`, dan apakah kena tepi kanannya.
    pub fn task_at(&self, p: Pos2, edge: f32) -> Option<(usize, bool)> {
        let count = self.chart()?.0.tasks.len();
        (0..count).find_map(|i| {
            let r = self.task_bar(i)?;
            let milestone = self.chart()?.0.tasks[i].days == 0;
            let reach = if milestone { 0.0 } else { edge };
            let hit = Rect::from_min_max(r.min, pos2(r.max.x + reach, r.max.y)).contains(p);
            hit.then(|| (i, !milestone && p.x > r.max.x - edge.min(r.width() * 0.3)))
        })
    }

    /// Pembagi waktunya: hari, minggu, atau bulan, tergantung yang masih muat ditulis.
    pub fn gantt_ticks(&self) -> Vec<Tick> {
        let Some(((g, _), day)) = self.chart().zip(self.day_width()) else { return vec![] };
        let (lo, hi) = g.span();
        let room = self.style.font_size * 1.7;
        let mut out = vec![];
        let long = day * 31.0 < room * 1.6;
        for d in lo.0..hi.0 {
            let date = Date(d);
            let (y, m, n) = date.parts();
            let x = self.day_x(date).unwrap_or_default();
            let first = d == lo.0;
            if long {
                // Bertahun-tahun: tahun di atas, bulan nggak ditulis.
                if first || (m, n) == (1, 1) {
                    out.push(Tick { x, label: y.to_string(), major: true });
                }
                continue;
            }
            if first || n == 1 {
                out.push(Tick { x, label: format!("{} {y}", g.month(m)), major: true });
            }
            if day >= room || day * 7.0 >= room && date.weekday() == 0 {
                out.push(Tick { x, label: n.to_string(), major: false });
            }
        }
        out
    }
}

/// Tinggi yang pas untuk semua barisnya.
fn height(e: &Element, tasks: usize) -> f32 {
    let title = if e.text.trim().is_empty() { 0.0 } else { title_height(&e.style) };
    title + (row_height(&e.style) + 4.0) * 2.0 + e.task_height() * tasks.max(1) as f32
}

impl Page {
    pub fn settle_charts(&mut self) {
        for e in &mut self.elements {
            if !e.is_gantt() {
                e.gantt = None;
                continue;
            }
            let g = e.gantt.get_or_insert_default();
            g.settle();
            let n = g.tasks.len();
            let h = height(e, n);
            e.angle = 0.0;
            if let Kind::Shape { rect, .. } = &mut e.kind {
                let w = rect.width().max(240.0);
                if (rect.height() - h).abs() > 0.01 || (rect.width() - w).abs() > 0.01 {
                    *rect = Rect::from_min_size(rect.min, vec2(w, h));
                }
            }
        }
    }

    pub fn gantt_mut(&mut self, id: Id) -> Option<&mut Gantt> {
        self.get_mut(id)?.gantt.as_mut()
    }
}
