//! Perangkat dan jaringan.
use super::figure::{Area, Figure, Path, arc};
use std::f32::consts::{PI, TAU};

pub fn cloud(a: &Area) -> Figure {
    let pts = (0..112)
        .map(|i| {
            let t = i as f32 / 112.0 * TAU;
            let k = (0.84 + 0.16 * (t * 4.0 + 0.4).sin().abs()) / 2.0;
            a.at(0.5 + t.cos() * k, 0.5 + t.sin() * k)
        })
        .collect();
    Figure::new(Path::blob(pts), a.inset(a.w * 0.14, a.h * 0.12, a.h * 0.12))
}

pub fn server(a: &Area) -> Figure {
    let mut f = Figure::icon(a.panel(0.0, 0.0, 1.0, 1.0));
    for i in 0..3 {
        let y = i as f32 / 3.0;
        if i > 0 {
            f = f.with(a.line(&[(0.0, y), (1.0, y)]));
        }
        f = f.with(a.line(&[(0.16, y + 0.167), (0.56, y + 0.167)])).with(a.oval(0.8, y + 0.167, 0.05, 0.04));
    }
    f
}

pub fn desktop(a: &Area) -> Figure {
    Figure::icon(a.panel(0.0, 0.0, 1.0, 0.74))
        .with(a.line(&[(0.42, 0.74), (0.38, 1.0)]))
        .with(a.line(&[(0.58, 0.74), (0.62, 1.0)]))
        .with(a.line(&[(0.24, 1.0), (0.76, 1.0)]))
        .bounded_by(a.corners())
}

pub fn laptop(a: &Area) -> Figure {
    let hull = [(0.14, 0.0), (0.86, 0.0), (0.86, 0.76), (1.0, 1.0), (0.0, 1.0), (0.14, 0.76)];
    Figure::icon(a.polygon(&hull))
        .with(a.line(&[(0.14, 0.76), (0.86, 0.76)]))
        .with(a.line(&[(0.4, 0.88), (0.6, 0.88)]))
}

pub fn phone(a: &Area) -> Figure {
    Figure::icon(a.panel(0.0, 0.0, 1.0, 1.0))
        .with(a.line(&[(0.38, 0.07), (0.62, 0.07)]))
        .with(a.line(&[(0.0, 0.14), (1.0, 0.14)]))
        .with(a.line(&[(0.0, 0.86), (1.0, 0.86)]))
}

/// Titik dalam pecahan 0..1.
type Spot = (f32, f32);

/// Panah pendek dengan kepala di titik kedua.
fn arrow(a: &Area, from: Spot, to: Spot) -> [Path; 2] {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let k = 0.12 / dx.hypot(dy).max(0.01);
    let side = |s: f32| (to.0 - (dx + dy * s) * k, to.1 - (dy - dx * s) * k);
    [a.line(&[from, to]), a.line(&[side(0.8), to, side(-0.8)])]
}

fn with_arrows(a: &Area, mut f: Figure, arrows: &[(Spot, Spot)]) -> Figure {
    f.strokes.extend(arrows.iter().flat_map(|(from, to)| arrow(a, *from, *to)));
    f
}

pub fn router(a: &Area) -> Figure {
    let circle = Figure::icon(a.oval(0.5, 0.5, 0.5, 0.5));
    // Dua masuk, dua keluar.
    let arrows = [
        ((0.12, 0.5), (0.4, 0.5)),
        ((0.88, 0.5), (0.6, 0.5)),
        ((0.5, 0.4), (0.5, 0.12)),
        ((0.5, 0.6), (0.5, 0.88)),
    ];
    with_arrows(a, circle, &arrows)
}

pub fn switch(a: &Area) -> Figure {
    let body = Figure::icon(a.panel(0.0, 0.0, 1.0, 1.0));
    with_arrows(a, body, &[((0.2, 0.34), (0.8, 0.34)), ((0.8, 0.66), (0.2, 0.66))])
}

pub fn load_balancer(a: &Area) -> Figure {
    let body = Figure::icon(a.panel(0.0, 0.0, 1.0, 1.0)).with(a.oval(0.24, 0.5, 0.09, 0.09));
    let arrows = [((0.33, 0.45), (0.84, 0.2)), ((0.35, 0.5), (0.84, 0.5)), ((0.33, 0.55), (0.84, 0.8))];
    with_arrows(a, body, &arrows)
}

pub fn firewall(a: &Area) -> Figure {
    const ROWS: usize = 4;
    let mut f = Figure::icon(Path::polygon(a.corners()));
    for row in 0..ROWS {
        let (top, bottom) = (row as f32 / ROWS as f32, (row + 1) as f32 / ROWS as f32);
        if row > 0 {
            f = f.with(a.line(&[(0.0, top), (1.0, top)]));
        }
        let joints: &[f32] = if row % 2 == 0 { &[0.33, 0.67] } else { &[0.17, 0.5, 0.83] };
        for x in joints {
            f = f.with(a.line(&[(*x, top), (*x, bottom)]));
        }
    }
    f
}

pub fn globe(a: &Area) -> Figure {
    let latitude = |y: f32| {
        let half = (0.25 - (y - 0.5f32).powi(2)).sqrt();
        a.line(&[(0.5 - half, y), (0.5 + half, y)])
    };
    Figure::icon(a.oval(0.5, 0.5, 0.5, 0.5))
        .with(a.oval(0.5, 0.5, 0.22, 0.5))
        .with(latitude(0.26))
        .with(latitude(0.5))
        .with(latitude(0.74))
}

pub fn user(a: &Area) -> Figure {
    let shoulders = arc(a.at(0.5, 1.0), a.w * 0.44, a.h * 0.46, PI, TAU, 32).collect();
    Figure::icon(Path::polygon(shoulders)).with(a.oval(0.5, 0.25, 0.22, 0.24)).bounded_by(a.corners())
}

pub fn lock(a: &Area) -> Figure {
    let mut shackle = vec![a.at(0.22, 0.42)];
    shackle.extend(arc(a.at(0.5, 0.26), a.w * 0.28, a.h * 0.26, PI, TAU, 24));
    shackle.push(a.at(0.78, 0.42));
    Figure::icon(a.panel(0.0, 0.42, 1.0, 1.0))
        .with(Path::curve(shackle))
        .with(a.oval(0.5, 0.66, 0.08, 0.06))
        .with(a.line(&[(0.5, 0.72), (0.5, 0.83)]))
        .bounded_by(a.corners())
}

pub fn key(a: &Area) -> Figure {
    let teeth = [(0.42, 0.5), (1.0, 0.5), (1.0, 0.78), (0.86, 0.78), (0.86, 0.5)];
    Figure::icon(a.oval(0.22, 0.5, 0.2, 0.36))
        .with(a.oval(0.17, 0.5, 0.05, 0.09))
        .with(a.line(&teeth))
        .with(a.line(&[(0.72, 0.5), (0.72, 0.7)]))
        .bounded_by(a.corners())
}

pub fn shield(a: &Area) -> Figure {
    let half = [(0.5, 0.0), (0.72, 0.1), (1.0, 0.14), (1.0, 0.5), (0.92, 0.7), (0.76, 0.86), (0.5, 1.0)];
    let mirrored = half[1..6].iter().rev().map(|(x, y)| (1.0 - x, *y));
    let pts: Vec<_> = half.iter().copied().chain(mirrored).collect();
    Figure::icon(a.polygon(&pts)).with(a.line(&[(0.3, 0.5), (0.45, 0.65), (0.72, 0.34)]))
}
