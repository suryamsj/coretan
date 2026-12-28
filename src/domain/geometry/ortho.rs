//! Pencarian jalur siku yang menghindari shape.
use egui::{Pos2, Rect, Vec2, pos2, vec2};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Jarak keluar dari shape sebelum boleh belok.
pub const STUB: f32 = 22.0;

/// Arah sumbu yang paling dekat dengan `d`.
pub fn dominant(d: Vec2) -> Vec2 {
    if d.x.abs() >= d.y.abs() { vec2(d.x.signum(), 0.0) } else { vec2(0.0, d.y.signum()) }
}

/// `own` = shape di kedua ujung, `walls` = shape lain yang dihindari.
/// Dijkstra di grid kecil (sisi-sisi shape + garis tengah) supaya jalur siku nggak nabrak shape.
pub fn ortho(a: Pos2, da: Vec2, b: Pos2, db: Option<Vec2>, own: &[Rect], walls: &[Rect]) -> Vec<Pos2> {
    let obs: Vec<Rect> = own.iter().chain(walls).copied().collect();
    let axis = |a: f32, b: f32, lo: fn(&Rect) -> f32, hi: fn(&Rect) -> f32| {
        let mut v = vec![a, b, (a + b) / 2.0];
        for r in &obs {
            v.extend([lo(r) - STUB, hi(r) + STUB]);
        }
        // Celah sempit di antara dua shape dilewati tepat di tengahnya.
        for w in walls {
            for r in &obs {
                for (from, to) in [(hi(w), lo(r)), (hi(r), lo(w))] {
                    if (4.0..STUB * 2.0).contains(&(to - from)) {
                        v.push((from + to) / 2.0);
                    }
                }
            }
        }
        v.sort_by(f32::total_cmp);
        v.dedup_by(|x, y| (*x - *y).abs() < 0.01);
        v
    };
    let xs = axis(a.x, b.x, |r| r.min.x, |r| r.max.x);
    let ys = axis(a.y, b.y, |r| r.min.y, |r| r.max.y);
    let near = |v: &[f32], t: f32| {
        (0..v.len()).min_by(|&i, &j| (v[i] - t).abs().total_cmp(&(v[j] - t).abs())).unwrap()
    };
    let mid = (near(&xs, (a.x + b.x) / 2.0), near(&ys, (a.y + b.y) / 2.0));
    const DIRS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    let dir_ix = |d: Vec2| {
        DIRS.iter().position(|v| v.0 as f32 == d.x.round() && v.1 as f32 == d.y.round()).unwrap_or(0)
    };
    let (nx, ny) = (xs.len(), ys.len());
    let ix = |x: usize, y: usize, d: usize| (y * nx + x) * 4 + d;
    let blocked = |p: Pos2, q: Pos2| {
        let s = Rect::from_two_pos(p, q);
        obs.iter().any(|r| {
            let r = r.shrink(1.0);
            s.min.x < r.max.x && s.max.x > r.min.x && s.min.y < r.max.y && s.max.y > r.min.y
        })
    };

    let mut cost = vec![u64::MAX; nx * ny * 4];
    let mut prev = vec![usize::MAX; nx * ny * 4];
    let start = ix(near(&xs, a.x), near(&ys, a.y), dir_ix(da));
    let goal = (near(&xs, b.x), near(&ys, b.y));
    let goal_dir = db.map(dir_ix);
    cost[start] = 0;
    let mut heap = BinaryHeap::from([Reverse((0u64, start))]);
    let mut best: Option<(u64, usize)> = None;
    while let Some(Reverse((c, s))) = heap.pop() {
        if c > cost[s] {
            continue;
        }
        if best.is_some_and(|b| c >= b.0) {
            break;
        }
        let (x, y, d) = (s / 4 % nx, s / 4 / nx, s % 4);
        if (x, y) == goal {
            let extra = match goal_dir {
                Some(g) if g == d => 0,
                Some(g) if (g + 2) % 4 == d => 50_000,
                Some(_) => 4_000,
                None => 0,
            };
            if best.is_none_or(|b| c + extra < b.0) {
                best = Some((c + extra, s));
            }
        }
        for (nd, (dx, dy)) in DIRS.iter().enumerate() {
            let (tx, ty) = (x as i32 + dx, y as i32 + dy);
            if (nd + 2) % 4 == d || tx < 0 || ty < 0 || tx >= nx as i32 || ty >= ny as i32 {
                continue;
            }
            let (tx, ty) = (tx as usize, ty as usize);
            let (p, q) = (pos2(xs[x], ys[y]), pos2(xs[tx], ys[ty]));
            // Belok di garis tengah sedikit lebih murah, hasilnya bentuk Z yang simetris.
            let on_mid = if *dx == 0 { x == mid.0 } else { y == mid.1 };
            let turn = if nd == d {
                0
            } else if on_mid {
                3_900
            } else {
                4_000
            };
            let c2 = c + (p.distance(q) * 100.0) as u64 + turn + if blocked(p, q) { 200_000 } else { 0 };
            let t = ix(tx, ty, nd);
            if c2 < cost[t] {
                cost[t] = c2;
                prev[t] = s;
                heap.push(Reverse((c2, t)));
            }
        }
    }
    let mut out = vec![];
    let mut s = best.map_or(start, |b| b.1);
    while s != usize::MAX {
        out.push(pos2(xs[s / 4 % nx], ys[s / 4 / nx]));
        s = prev[s];
    }
    out.reverse();
    out[0] = a;
    out
}
