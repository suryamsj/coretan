//! Jalur konektor antara dua ujung.
use super::ortho::{STUB, dominant, ortho};
use super::placed::Geo;
use super::polyline::{catmull, inside, round_corners, simplify};
use crate::domain::{Connector, End, Route, ShapeKind, Side};
use egui::{Pos2, Rect, Vec2, pos2, vec2};

/// Tempat sebuah ujung menempel.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot {
    pub geo: Geo,
    /// Tinggi baris tabel yang dituju, dalam koordinat lokal shape-nya.
    pub row: Option<f32>,
    /// Salinan yang mengintip di belakang shape-nya. Garis berhenti di tepi terluarnya.
    pub behind: u32,
}

/// Geseran tiap salinan di belakang shape.
pub const COPY_STEP: Vec2 = vec2(6.0, -6.0);

impl Spot {
    /// Potong ujung akhir `path` yang ketutup salinan, supaya kepala panahnya tetap kelihatan.
    pub fn stop_outside(&self, path: &mut Vec<Pos2>) {
        let hidden = |p: Pos2| {
            let p = self.geo.local(p);
            (1..=self.behind).any(|i| self.geo.rect.translate(COPY_STEP * i as f32).expand(2.0).contains(p))
        };
        let whole = path.clone();
        while let [.., a, b] = path[..]
            && hidden(b)
        {
            path.pop();
            let steps = a.distance(b).ceil().max(1.0);
            // Kalau seluruh ruas ini ketutup, lanjut ke ruas sebelumnya.
            if let Some(p) = (1..steps as u32).map(|i| b.lerp(a, i as f32 / steps)).find(|p| !hidden(*p)) {
                path.push(p);
            }
        }
        // Dua kotak yang hampir menempel: lebih baik ketutup daripada hilang.
        if path.len() < 2 {
            *path = whole;
        }
    }
}

impl From<Geo> for Spot {
    fn from(geo: Geo) -> Self {
        Self { geo, row: None, behind: 0 }
    }
}

type Target = Option<Spot>;

const GAP: f32 = 3.0;

/// Sisi paling wajar untuk keluar dari `from` menuju `to`: pilih sumbu yang celahnya paling lebar.
pub fn exit_dir(from: Rect, to: Rect) -> Vec2 {
    let d = to.center() - from.center();
    let gap =
        vec2(d.x.abs() - (from.width() + to.width()) / 2.0, d.y.abs() - (from.height() + to.height()) / 2.0);
    if gap.x >= gap.y { vec2(d.x.signum(), 0.0) } else { vec2(0.0, d.y.signum()) }
}

fn point(p: Pos2) -> Rect {
    Rect::from_min_max(p, p)
}

fn aabb(t: Target, e: &End) -> Rect {
    t.map_or(point(e.pos), |s| s.geo.aabb())
}

/// Titik keluar dan arahnya. `force` mengganti arah yang dipilih otomatis.
fn exit(route: Route, t: Target, e: &End, own: Rect, other: Rect, force: Option<Vec2>) -> (Pos2, Vec2) {
    let Some(Spot { geo: g, row, .. }) = t else {
        return (e.pos, dominant(other.center() - e.pos));
    };
    let side = e.bind.and_then(|b| b.side);
    if let Some(y) = row {
        // Baris tabel cuma bisa dimasuki dari kiri atau kanan.
        let side = match (side, force) {
            (Some(s @ (Side::Left | Side::Right)), _) => s,
            (_, Some(d)) if d.x < 0.0 => Side::Left,
            (_, Some(_)) => Side::Right,
            _ if g.kind == ShapeKind::Lifeline && other.center().x < own.center().x => Side::Left,
            _ if other.max.x < own.min.x => Side::Left,
            _ => Side::Right,
        };
        let x = match side {
            _ if g.kind == ShapeKind::Lifeline => g.rect.center().x,
            Side::Left => g.rect.min.x,
            _ => g.rect.max.x,
        };
        let d = if route == Route::Elbow { dominant(g.dir(side)) } else { g.dir(side) };
        return (g.place(pos2(x, y)) + d * GAP, d);
    }
    let dir = match side {
        // Jalur siku cuma kenal empat arah, jadi sisi yang miring dibulatkan.
        Some(s) if route == Route::Elbow => {
            let d = dominant(g.dir(s));
            return (g.anchor(s) + d * GAP, d);
        }
        Some(s) => return (g.anchor(s) + g.dir(s) * GAP, g.dir(s)),
        None if route == Route::Straight => {
            let d = (other.center() - own.center()).normalized();
            if d == Vec2::ZERO { vec2(1.0, 0.0) } else { d }
        }
        None => force.unwrap_or_else(|| exit_dir(own, other)),
    };
    (g.raycast(dir) + dir * GAP, dir)
}

/// Jari-jari sudut jalur siku.
pub const CORNER: f32 = 9.0;

/// Jalur siku dengan sudut yang masih tajam.
pub fn elbow_corners(c: &Connector, sa: Target, sb: Target, walls: &[Rect]) -> Vec<Pos2> {
    Line { c, sa, sb }.around(walls)
}

/// Hitung jalur konektor jadi polyline. `walls` = shape lain yang sebaiknya dihindari.
/// Return (titik, smooth).
pub fn connector_path(c: &Connector, sa: Target, sb: Target, walls: &[Rect]) -> (Vec<Pos2>, bool) {
    let line = Line { c, sa, sb };
    match c.route {
        Route::Straight => (line.straight(), false),
        Route::Curved => {
            let p = line.curve();
            if c.via.is_empty() && count_hits(&p, walls) > 0 {
                return (round_corners(&line.around(walls), 34.0), true);
            }
            (p, true)
        }
        Route::Elbow => (round_corners(&line.around(walls), CORNER), true),
    }
}

/// Berapa `walls` yang ditembus garis.
fn count_hits(p: &[Pos2], walls: &[Rect]) -> usize {
    walls.iter().filter(|w| crosses(p, w)).count()
}

fn crosses(p: &[Pos2], wall: &Rect) -> bool {
    let r = wall.shrink(2.0);
    p.windows(2).any(|w| r.intersects(Rect::from_two_pos(w[0], w[1])))
}

struct Line<'a> {
    c: &'a Connector,
    sa: Target,
    sb: Target,
}

type Turn = (Option<Vec2>, Option<Vec2>);

impl Line<'_> {
    fn ends(&self, route: Route, force: Turn) -> [(Pos2, Vec2); 2] {
        let c = self.c;
        let (ra, rb) = (aabb(self.sa, &c.a), aabb(self.sb, &c.b));
        let to_a = c.via.first().map_or(rb, |p| point(*p));
        let to_b = c.via.last().map_or(ra, |p| point(*p));
        [exit(route, self.sa, &c.a, ra, to_a, force.0), exit(route, self.sb, &c.b, rb, to_b, force.1)]
    }

    fn through(&self, a: Pos2, b: Pos2) -> Vec<Pos2> {
        std::iter::once(a).chain(self.c.via.iter().copied()).chain([b]).collect()
    }

    fn straight(&self) -> Vec<Pos2> {
        let (c, sa, sb) = (self.c, self.sa, self.sb);
        let [(mut a, _), (mut b, _)] = self.ends(Route::Straight, (None, None));
        // Ujung yang sisinya terkunci bikin arah sebenarnya bukan pusat shape; bidik ulang ujung satunya.
        if c.via.is_empty() {
            let locked = |t: Target, e: &End| {
                e.bind.is_some_and(|b| b.side.is_some()) || t.is_some_and(|s| s.row.is_some())
            };
            let aim = |t: Target, e: &End, p: Pos2, cur: Pos2| match t {
                Some(s) if !locked(t, e) && !inside(p, &s.geo.outline()) => {
                    let d = (p - s.geo.rect.center()).normalized();
                    s.geo.raycast(d) + d * GAP
                }
                _ => cur,
            };
            if locked(sb, &c.b) || sb.is_none() {
                a = aim(sa, &c.a, b, a);
            }
            if locked(sa, &c.a) || sa.is_none() {
                b = aim(sb, &c.b, a, b);
            }
        }
        self.through(a, b)
    }

    fn curve(&self) -> Vec<Pos2> {
        let [(a, da), (b, db)] = self.ends(Route::Curved, (None, None));
        if !self.c.via.is_empty() {
            return catmull(&self.through(a, b));
        }
        let k = (a.distance(b) * 0.45).max(30.0).min(a.distance(b).max(1.0) * 1.5);
        let (c1, c2) = (a + da * k, b + db * k);
        (0..=40)
            .map(|i| {
                let (t, s) = (i as f32 / 40.0, 1.0 - i as f32 / 40.0);
                (a.to_vec2() * (s * s * s)
                    + c1.to_vec2() * (3.0 * s * s * t)
                    + c2.to_vec2() * (3.0 * s * t * t)
                    + b.to_vec2() * (t * t * t))
                    .to_pos2()
            })
            .collect()
    }

    /// Jalur siku. Yang biasa dipakai dulu; kalau menembus shape lain, baru cari jalan memutar,
    /// termasuk lewat sisi lain untuk ujung yang sisinya bebas.
    fn around(&self, walls: &[Rect]) -> Vec<Pos2> {
        let plain = self.elbow((None, None), &[]);
        if count_hits(&plain, walls) == 0 {
            return plain;
        }
        let own: Vec<Rect> =
            [self.sa, self.sb].into_iter().flatten().map(|s| s.geo.body().shrink(1.0)).collect();
        let score = |p: &[Pos2]| {
            let len: f32 = p.windows(2).map(|w| w[0].distance(w[1])).sum();
            len + 60.0 * p.len() as f32 + 4000.0 * (count_hits(p, walls) + count_hits(p, &own)) as f32
        };
        let mut best = (score(&plain), plain.clone());
        let far: f32 = 1.5 * plain.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() + 400.0;
        for a in options(self.sa, &self.c.a) {
            for b in options(self.sb, &self.c.b) {
                self.detour((a, b), walls, |p| {
                    let s = score(p);
                    if s < best.0 {
                        best = (s, p.to_vec());
                    }
                });
                // Sisi yang wajar sudah cukup; sisi lain cuma dicoba kalau jalannya buntu atau kejauhan.
                if best.0 < far {
                    return best.1;
                }
            }
        }
        best.1
    }

    /// Cuma dinding yang beneran tertabrak yang ikut dihitung, jadi jalurnya nggak memutar jauh
    /// dan pencariannya tetap ringan.
    fn detour(&self, force: Turn, walls: &[Rect], mut found: impl FnMut(&[Pos2])) {
        let mut used: Vec<Rect> = vec![];
        for _ in 0..8 {
            let p = self.elbow(force, &used);
            let new: Vec<Rect> =
                walls.iter().filter(|w| crosses(&p, w) && !used.contains(w)).copied().collect();
            found(&p);
            if new.is_empty() || used.len() > 40 {
                break;
            }
            used.extend(new);
        }
    }

    fn elbow(&self, force: Turn, walls: &[Rect]) -> Vec<Pos2> {
        let (sa, sb) = (self.sa, self.sb);
        let [(a, da), (b, db)] = self.ends(Route::Elbow, force);
        let mut stub = STUB;
        // Shape miring: keluar dulu dari kotak luarnya sebelum belok.
        let clear = |t: Target, p: Pos2, d: Vec2| {
            t.map_or(0.0, |s| {
                let r = s.geo.body();
                let edge = if d.x > 0.0 {
                    r.max.x - p.x
                } else if d.x < 0.0 {
                    p.x - r.min.x
                } else if d.y > 0.0 {
                    r.max.y - p.y
                } else {
                    p.y - r.min.y
                };
                edge.max(0.0)
            })
        };
        let (ca, cb) = (clear(sa, a, da), clear(sb, b, db));
        let facing = (b - a).dot(da) - ca - cb;
        if self.c.via.is_empty() && da == -db && facing > 0.0 {
            stub = stub.min(facing / 2.0);
        }
        // Kalau shape sebelah mepet, belok di tengah celahnya.
        let room = |p: Pos2, d: Vec2| {
            let near = |w: &Rect| {
                let q = p + d * (STUB + 6.0);
                let hit = w.intersects(Rect::from_two_pos(p, q));
                hit.then(|| {
                    let edge = pos2(p.x.clamp(w.min.x, w.max.x), p.y.clamp(w.min.y, w.max.y));
                    (edge - p).dot(d) / 2.0
                })
            };
            walls.iter().filter_map(near).fold(stub, f32::min).max(0.0)
        };
        // Titik belok yang lebih dekat dari jarak itu langsung dituju, tanpa kelok balik.
        let bend = |p: Option<&Pos2>, from: Pos2, d: Vec2| {
            let k = p.map_or(STUB, |p| (*p - from).dot(d));
            if (4.0..STUB).contains(&k) { k } else { STUB }
        };
        let (near_a, near_b) =
            (bend(self.c.via.first(), a + da * ca, da), bend(self.c.via.last(), b + db * cb, db));
        let sa_stub = if sa.is_some() { room(a + da * ca, da).min(near_a) + ca } else { 0.0 };
        let sb_stub = if sb.is_some() { room(b + db * cb, db).min(near_b) + cb } else { 0.0 };
        let own: Vec<Rect> = [sa, sb].into_iter().flatten().map(|s| s.geo.body()).collect();
        let mut stops = vec![a + da * sa_stub];
        stops.extend(&self.c.via);
        stops.push(b + db * sb_stub);
        let mut p = vec![a, stops[0]];
        let mut dir = da;
        for i in 1..stops.len() {
            let end = (i == stops.len() - 1).then_some(-db);
            let leg = ortho(stops[i - 1], dir, stops[i], end, &own, walls);
            if let [.., x, y] = leg[..]
                && x != y
            {
                dir = dominant(y - x);
            }
            p.extend(&leg[1..]);
        }
        p.push(b);
        simplify(&p)
    }
}

/// Arah keluar yang boleh dicoba untuk sebuah ujung.
fn options(t: Target, e: &End) -> Vec<Option<Vec2>> {
    let sideways = [vec2(1.0, 0.0), vec2(-1.0, 0.0)];
    let mut out = vec![None];
    match t {
        Some(s) if s.row.is_some() => {
            if !matches!(e.bind.and_then(|b| b.side), Some(Side::Left | Side::Right)) {
                out.extend(sideways.map(Some));
            }
        }
        Some(_) if e.bind.is_some_and(|b| b.side.is_none()) => {
            out.extend(sideways.map(Some));
            out.extend([Some(vec2(0.0, 1.0)), Some(vec2(0.0, -1.0))]);
        }
        _ => {}
    }
    out
}
