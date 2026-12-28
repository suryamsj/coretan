//! Jalur konektor antara dua ujung.
use super::ortho::{STUB, dominant, ortho};
use super::placed::Geo;
use super::polyline::{catmull, inside, round_corners, simplify};
use crate::domain::{Connector, End, Route};
use egui::{Pos2, Rect, Vec2, vec2};

type Target = Option<Geo>;

const GAP: f32 = 3.0;

/// Sisi paling wajar untuk keluar dari `from` menuju `to`: pilih sumbu yang celahnya paling lebar.
fn exit_dir(from: Rect, to: Rect) -> Vec2 {
    let d = to.center() - from.center();
    let gap =
        vec2(d.x.abs() - (from.width() + to.width()) / 2.0, d.y.abs() - (from.height() + to.height()) / 2.0);
    if gap.x >= gap.y { vec2(d.x.signum(), 0.0) } else { vec2(0.0, d.y.signum()) }
}

/// Hitung jalur konektor jadi polyline. Return (titik, smooth).
pub fn connector_path(c: &Connector, sa: Target, sb: Target) -> (Vec<Pos2>, bool) {
    let point = |p: Pos2| Rect::from_min_max(p, p);
    let ra = sa.map_or(point(c.a.pos), Geo::aabb);
    let rb = sb.map_or(point(c.b.pos), Geo::aabb);
    let side = |e: &End| e.bind.and_then(|b| b.side);
    let to_a = c.via.first().map_or(rb, |p| point(*p));
    let to_b = c.via.last().map_or(ra, |p| point(*p));

    // Straight yang mengambang mengarah langsung ke lawan; sisanya keluar tegak lurus sisi.
    let resolve = |s: Target, e: &End, own: Rect, other: Rect| -> (Pos2, Vec2) {
        match s {
            None => (e.pos, dominant(other.center() - e.pos)),
            Some(g) => {
                let dir = match side(e) {
                    // Jalur siku cuma kenal empat arah, jadi sisi yang miring dibulatkan.
                    Some(s) if c.route == Route::Elbow => {
                        let d = dominant(g.dir(s));
                        return (g.anchor(s) + d * GAP, d);
                    }
                    Some(s) => return (g.anchor(s) + g.dir(s) * GAP, g.dir(s)),
                    None if c.route == Route::Straight => {
                        let d = (other.center() - own.center()).normalized();
                        if d == Vec2::ZERO { vec2(1.0, 0.0) } else { d }
                    }
                    None => exit_dir(own, other),
                };
                (g.raycast(dir) + dir * GAP, dir)
            }
        }
    };
    let (mut a, da) = resolve(sa, &c.a, ra, to_a);
    let (mut b, db) = resolve(sb, &c.b, rb, to_b);
    // Ujung yang sisinya terkunci bikin arah sebenarnya bukan pusat shape; bidik ulang ujung satunya.
    if c.route == Route::Straight && c.via.is_empty() {
        let aim = |s: Target, e: &End, p: Pos2, cur: Pos2| match s {
            Some(g) if side(e).is_none() && !inside(p, &g.outline()) => {
                let d = (p - g.rect.center()).normalized();
                g.raycast(d) + d * GAP
            }
            _ => cur,
        };
        if side(&c.b).is_some() || sb.is_none() {
            a = aim(sa, &c.a, b, a);
        }
        if side(&c.a).is_some() || sa.is_none() {
            b = aim(sb, &c.b, a, b);
        }
    }

    match c.route {
        Route::Straight => {
            let mut p = vec![a];
            p.extend(&c.via);
            p.push(b);
            (p, false)
        }
        Route::Curved if c.via.is_empty() => {
            let k = (a.distance(b) * 0.45).max(30.0).min(a.distance(b).max(1.0) * 1.5);
            let (c1, c2) = (a + da * k, b + db * k);
            let p = (0..=40)
                .map(|i| {
                    let (t, s) = (i as f32 / 40.0, 1.0 - i as f32 / 40.0);
                    (a.to_vec2() * (s * s * s)
                        + c1.to_vec2() * (3.0 * s * s * t)
                        + c2.to_vec2() * (3.0 * s * t * t)
                        + b.to_vec2() * (t * t * t))
                        .to_pos2()
                })
                .collect();
            (p, true)
        }
        Route::Curved => {
            let mut p = vec![a];
            p.extend(&c.via);
            p.push(b);
            (catmull(&p), true)
        }
        Route::Elbow => {
            let mut stub = STUB;
            // Shape miring: keluar dulu dari kotak luarnya sebelum belok.
            let clear = |g: Target, p: Pos2, d: Vec2| {
                g.map_or(0.0, |g| {
                    let r = g.aabb();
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
            if c.via.is_empty() && da == -db && facing > 0.0 {
                stub = stub.min(facing / 2.0);
            }
            let sa_stub = if sa.is_some() { stub + ca } else { 0.0 };
            let sb_stub = if sb.is_some() { stub + cb } else { 0.0 };
            let obs: Vec<Rect> = [sa, sb].into_iter().flatten().map(Geo::aabb).collect();
            let mut stops = vec![a + da * sa_stub];
            stops.extend(&c.via);
            stops.push(b + db * sb_stub);
            let mut p = vec![a, stops[0]];
            let mut dir = da;
            for i in 1..stops.len() {
                let end = (i == stops.len() - 1).then_some(-db);
                let leg = ortho(stops[i - 1], dir, stops[i], end, &obs);
                if let [.., x, y] = leg[..]
                    && x != y
                {
                    dir = dominant(y - x);
                }
                p.extend(&leg[1..]);
            }
            p.push(b);
            (round_corners(&simplify(&p), 9.0), true)
        }
    }
}
