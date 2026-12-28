//! Gambar Gantt chart: nama di kiri, garis waktu di atas, batang di tengahnya.
use super::rough::{Rng, stroke_path};
use super::scene::{Paint, Prim, elided, text_width};
use super::text::text_prims;
use crate::domain::*;
use egui::{Align2, Context, Pos2, Rect, pos2, vec2};

const BAR: Rgb = [165, 192, 255];
const CRITICAL: Rgb = [255, 176, 176];
const GRID: Rgb = [214, 219, 225];
const WEEKEND: Rgb = [241, 243, 246];
const PAD: f32 = 10.0;

fn corners(r: Rect) -> Vec<Pos2> {
    vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]
}

/// Bagian yang sudah selesai dibuat lebih gelap.
fn darker(c: Rgb) -> Rgb {
    c.map(|v| (v as f32 * 0.74) as u8)
}

pub fn gantt_prims(ctx: &Context, out: &mut Vec<Prim>, rng: &mut Rng, e: &Element) {
    let (Some(g), Some((_, all))) = (&e.gantt, e.shape()) else { return };
    let (Some(area), Some([top, dates, body]), Some(day)) = (e.gantt_area(), e.gantt_tops(), e.day_width())
    else {
        return;
    };
    let st = &e.style;
    let thin = Style { width: st.width.min(1.0), dash: Dash::Solid, ..st.clone() };
    let faint = |out: &mut Vec<Prim>, a: Pos2, b: Pos2| {
        out.push(Prim::Stroke { pts: vec![a, b], closed: false, width: 1.0, color: GRID });
    };

    if g.workdays && day > 2.0 {
        let (lo, hi) = g.span();
        for d in (lo.0..hi.0).map(Date).filter(|d| d.weekday() > 4) {
            let x = e.day_x(d).unwrap_or_default();
            let r = Rect::from_x_y_ranges(x..=x + day, body..=all.max.y);
            out.push(Prim::fill(corners(r), Paint::Rgb(WEEKEND)));
        }
    }
    let ticks = e.gantt_ticks();
    for major in [true, false] {
        let list: Vec<&Tick> = ticks.iter().filter(|t| t.major == major).collect();
        for (i, t) in list.iter().enumerate() {
            let row = if major { top..=dates } else { dates..=body };
            faint(out, pos2(t.x, *row.start()), pos2(t.x, all.max.y));
            // Potongan bulan yang sempit di tepi nggak muat ditulisi.
            let until = list.get(i + 1).map_or(all.max.x, |n| n.x);
            let left = t.x + if major { 6.0 } else { 3.0 };
            if text_width(ctx, st, &t.label) <= until - left {
                let r = Rect::from_x_y_ranges(left..=until, row);
                text_prims(ctx, out, st, &t.label, r, Align2::LEFT_CENTER, f32::INFINITY);
            }
        }
    }
    for i in 0..g.tasks.len() {
        if let Some(r) = e.task_rect(i).filter(|_| i > 0) {
            faint(out, r.left_top(), r.right_top());
        }
    }

    if let Some(r) = e.gantt_title() {
        let text = elided(ctx, st, e.title(), r.width() - PAD * 2.0);
        text_prims(ctx, out, st, &text, r, Align2::CENTER_CENTER, f32::INFINITY);
        stroke_path(out, rng, &thin, &Path::line(vec![r.left_bottom(), r.right_bottom()]));
    }
    stroke_path(out, rng, &thin, &Path::line(vec![pos2(all.min.x, body), pos2(all.max.x, body)]));
    stroke_path(out, rng, &thin, &Path::line(vec![pos2(area.min.x, top), pos2(area.min.x, all.max.y)]));

    for i in 0..g.tasks.len() {
        waiting_line(out, &thin, e, i);
    }
    let sections = g.tasks.iter().any(|t| t.section);
    for (i, t) in g.tasks.iter().enumerate() {
        let Some(cell) = e.task_name(i) else { continue };
        // Pekerjaan di dalam sebuah bagian menjorok sedikit dari judul bagiannya.
        let indent = PAD + if sections && !t.section { 12.0 } else { 0.0 };
        let r = Rect::from_x_y_ranges(cell.min.x + indent..=cell.max.x, cell.y_range());
        let text = elided(ctx, st, &t.name, r.width() - 4.0);
        text_prims(ctx, out, st, &text, r, Align2::LEFT_CENTER, f32::INFINITY);
        let Some(bar) = e.task_bar(i) else { continue };
        let color = if t.critical { CRITICAL } else { st.fill.unwrap_or(BAR) };
        if t.days == 0 {
            let (c, k) = (bar.center(), bar.width() / 2.0);
            let pts = vec![c - vec2(0.0, k), c + vec2(k, 0.0), c + vec2(0.0, k), c - vec2(k, 0.0)];
            out.push(Prim::fill(pts.clone(), Paint::Rgb(darker(color))));
            stroke_path(out, rng, &thin, &Path::polygon(pts));
            continue;
        }
        out.push(Prim::fill(corners(bar), Paint::Rgb(color)));
        if t.done > 0 {
            let done = Rect::from_min_size(bar.min, vec2(bar.width() * t.done as f32 / 100.0, bar.height()));
            out.push(Prim::fill(corners(done), Paint::Rgb(darker(color))));
        }
        stroke_path(out, rng, &thin, &Path::polygon(corners(bar)));
    }
}

/// Panah kecil dari pekerjaan yang ditunggu ke awal pekerjaan ke-`i`.
fn waiting_line(out: &mut Vec<Prim>, st: &Style, e: &Element, i: usize) {
    let Some(from) = e.gantt.as_ref().and_then(|g| g.tasks[i].after) else { return };
    let (Some(a), Some(b)) = (e.task_bar(from), e.task_bar(i)) else { return };
    let down = if b.min.y > a.max.y { 1.0 } else { -1.0 };
    // Turun dari ujung batang pertama, lalu masuk ke tepi atas atau bawah batang berikutnya.
    let x = b.center().x.min(b.min.x + 8.0);
    let tip = pos2(x, if down > 0.0 { b.min.y } else { b.max.y });
    let pts = vec![pos2(a.max.x, a.center().y), pos2(x, a.center().y), tip];
    let pts = if x > a.max.x { pts } else { vec![pos2(x, if down > 0.0 { a.max.y } else { a.min.y }), tip] };
    let stroke = |pts| Prim::Stroke { pts, closed: false, width: 1.0, color: st.stroke };
    out.push(stroke(pts));
    out.push(stroke(vec![tip + vec2(-3.5, -5.0 * down), tip, tip + vec2(3.5, -5.0 * down)]));
}
