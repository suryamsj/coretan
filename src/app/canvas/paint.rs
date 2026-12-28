//! Lukis isi kanvas dan semua alat bantunya.
use super::gestures::Drag;
use super::handles::{GRAB, HANDLES, link_badge};
use super::{Canvas, Look};
use crate::domain::Kind;
use crate::editor::{Editor, GRID, SIDES, Tool};
use crate::lang::tr;
use crate::render::paint::paint as paint_element;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::Theme;
use egui::{Align2, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

fn near(hover: Option<Pos2>, q: Pos2) -> bool {
    hover.is_some_and(|h| h.distance(q) < GRAB)
}

fn knob(p: &Painter, t: &Theme, q: Pos2, r: f32, solid: bool) {
    p.circle(q, r, if solid { t.accent } else { t.paper }, Stroke::new(1.5, t.accent));
}

fn paint_rotate_handle(p: &Painter, q: Pos2, hot: bool, t: &Theme) {
    // Panah melingkar.
    let ink = Stroke::new(1.5, if hot { t.paper } else { t.accent });
    p.circle(q, 8.0, if hot { t.accent } else { t.paper }, Stroke::new(1.0, t.accent));
    let arc: Vec<Pos2> = (0..=12).map(|i| q + Vec2::angled(-3.6 + i as f32 / 12.0 * 4.2) * 4.0).collect();
    let (tip, d) = (arc[12], Vec2::angled(0.6 + 1.3));
    p.add(Shape::line(arc, ink));
    p.add(Shape::line(vec![tip - d * 2.8 + d.rot90() * 2.6, tip, tip - d * 2.8 - d.rot90() * 2.6], ink));
}

/// Grid titik, jaraknya menyesuaikan zoom.
fn paint_grid(ed: &Editor, p: &Painter, t: &Theme) {
    let v = ed.view();
    let mut step = GRID * 2.0 * v.zoom;
    while step < 14.0 {
        step *= 2.0;
    }
    while step > 56.0 {
        step /= 2.0;
    }
    let start = |lo: f32, pan: f32| lo + (pan - lo).rem_euclid(step);
    let mut y = start(ed.canvas.min.y, v.pan.y);
    while y < ed.canvas.max.y {
        let mut x = start(ed.canvas.min.x, v.pan.x);
        while x < ed.canvas.max.x {
            p.rect_filled(Rect::from_center_size(pos2(x, y), Vec2::splat(1.5)), 0.0, t.dots);
            x += step;
        }
        y += step;
    }
}

fn empty_hint(p: &Painter, r: Rect, t: &Theme) {
    let c = r.center();
    p.text(
        c - vec2(0.0, 22.0),
        Align2::CENTER_CENTER,
        tr("Press R and draw your first box"),
        FontId::proportional(22.0),
        t.text,
    );
    p.text(
        c + vec2(0.0, 14.0),
        Align2::CENTER_CENTER,
        tr("Double-click writes, A connects, ? shows every shortcut."),
        FontId::proportional(13.5),
        t.muted,
    );
}

/// Lambang tautan, dan gembok di benda terkunci yang lagi dipilih.
fn paint_badges(ed: &Editor, p: &Painter, t: &Theme, hover: Option<Pos2>) {
    for e in ed.elems() {
        if let Some(r) = link_badge(ed, e) {
            let hot = hover.is_some_and(|h| r.contains(h));
            let (back, ink) = if hot { (t.accent, t.paper) } else { (t.paper, t.accent) };
            p.rect(r, 6.0, back, Stroke::new(1.0, t.accent.gamma_multiply(0.5)), StrokeKind::Inside);
            icons::paint(p, Icon::Link, r.shrink(3.0), ink);
        }
    }
    for e in ed.selected().filter(|e| e.locked) {
        let r = ed.view().rect(ed.box_of(e)).expand(4.0);
        p.rect_stroke(r, 2.0, Stroke::new(1.0, t.muted), StrokeKind::Middle);
        let at = Rect::from_center_size(r.right_top(), Vec2::splat(20.0));
        p.rect(at, 6.0, t.paper, Stroke::new(1.0, t.muted), StrokeKind::Inside);
        icons::paint(p, Icon::Lock, at.shrink(2.5), t.muted);
    }
}

impl Canvas {
    pub fn paint(&self, ed: &Editor, ui: &Ui, hover: Option<Pos2>, look: &Look) {
        let t = &look.theme;
        let p = &ui.painter_at(ed.canvas);
        p.rect_filled(ed.canvas, 0.0, t.paper);
        if look.grid {
            paint_grid(ed, p, t);
        }
        self.paint_elements(ed, p, look);
        self.paint_selection(ed, p, t);
        paint_badges(ed, p, t, hover);
        self.paint_handles(ed, p, t, hover);
        self.paint_quick_dots(ed, p, t, hover);
        self.paint_bind_target(ed, p, t, hover);
        let v = ed.view();
        let thin = Stroke::new(1.0, t.accent);
        if let Some((_, r)) = self.drop_host(ed).and_then(|id| ed.get(id)?.shape()) {
            let line = Stroke::new(2.0, t.accent);
            p.rect_stroke(v.rect(r).expand(3.0), 6.0, line, StrokeKind::Middle);
        }
        for g in &self.guides {
            p.line_segment(g.map(|q| v.to_screen(q)), Stroke::new(1.0, t.guide));
        }
        if let (Drag::Marquee { start, .. }, Some(h)) = (&self.drag, ui.input(|i| i.pointer.interact_pos())) {
            let r = Rect::from_two_pos(v.to_screen(*start), h);
            p.rect(r, 2.0, t.accent.gamma_multiply(0.08), thin, StrokeKind::Middle);
        }
        if let (Tool::Eraser, Some(h)) = (ed.tool, hover) {
            p.circle_stroke(h, 8.0, Stroke::new(1.5, t.muted));
        }
        if ed.elems().is_empty() && self.is_idle() {
            empty_hint(p, ed.canvas, t);
        }
    }

    fn paint_elements(&self, ed: &Editor, p: &Painter, look: &Look) {
        let v = ed.view();
        for e in ed.elems() {
            let Some(c) = ed.scene.get(e.id) else { continue };
            if v.rect(c.bounds).expand(20.0 * v.zoom.max(1.0)).intersects(ed.canvas) {
                paint_element(
                    p,
                    c,
                    v,
                    look.theme.dark,
                    look.theme.paper,
                    ed.editing.as_ref().filter(|i| i.id == e.id).map(|i| i.part.area(c)),
                    look.textures,
                );
            }
        }
    }

    fn paint_selection(&self, ed: &Editor, p: &Painter, t: &Theme) {
        let v = ed.view();
        for e in ed.selected() {
            match &e.kind {
                Kind::Connector(_) => {
                    if let Some(c) = ed.scene.get(e.id) {
                        let pts = c.path.iter().map(|q| v.to_screen(*q)).collect();
                        p.add(Shape::line(pts, Stroke::new(1.0, t.accent.gamma_multiply(0.55))));
                    }
                }
                _ if ed.selection.len() > 1 => {
                    let r = v.rect(ed.box_of(e)).expand(3.0);
                    p.rect_stroke(r, 2.0, Stroke::new(1.0, t.accent.gamma_multiply(0.5)), StrokeKind::Middle);
                }
                _ => {}
            }
        }
    }

    fn paint_handles(&self, ed: &Editor, p: &Painter, t: &Theme, hover: Option<Pos2>) {
        let v = ed.view();
        let thin = Stroke::new(1.0, t.accent);
        let creating = matches!(self.drag, Drag::Create { .. } | Drag::Draw { .. });
        if self.resizable(ed) && !creating {
            if ed.frame().is_some() {
                let at = |h: Vec2| self.handle_pos(ed, h).unwrap();
                p.add(Shape::closed_line([0, 2, 4, 6].map(|i| at(HANDLES[i])).to_vec(), thin));
                for h in self.handles(ed) {
                    p.rect(
                        Rect::from_center_size(at(h), Vec2::splat(7.0)),
                        2.0,
                        t.paper,
                        thin,
                        StrokeKind::Middle,
                    );
                }
                if let Some(q) = self.rotate_handle(ed) {
                    let hot = near(hover, q) || matches!(self.drag, Drag::Rotate(_));
                    paint_rotate_handle(p, q, hot, t);
                }
            }
        } else if let Some(e) =
            ed.single().filter(|e| e.connector().is_some() && !e.locked && ed.editing.is_none())
        {
            for (_, q, real) in ed.via_handles(e) {
                knob(p, t, v.to_screen(q), if real { 5.0 } else { 3.5 }, !real);
            }
            if let Some(path) = ed.scene.get(e.id).map(|c| &c.path) {
                knob(p, t, v.to_screen(path[0]), 5.0, false);
                knob(p, t, v.to_screen(path[path.len() - 1]), 5.0, false);
            }
        }
    }

    fn paint_quick_dots(&self, ed: &Editor, p: &Painter, t: &Theme, hover: Option<Pos2>) {
        // Titik sambung cepat di sekitar shape.
        if let Some(d) = self.quick_target(ed, hover).and_then(|id| self.quick_dots(ed, id)) {
            for (side, q) in d {
                let hot = near(hover, q);
                let (r, col) = if hot { (9.0, t.accent) } else { (6.0, t.accent.gamma_multiply(0.35)) };
                p.circle_filled(q, r, col);
                let dir = self
                    .quick_target(ed, hover)
                    .and_then(|i| ed.get(i)?.geo())
                    .map_or(side.dir(), |g| g.dir(side));
                let (d, n) = (dir * r * 0.45, dir.rot90() * r * 0.45);
                p.add(Shape::line(
                    vec![q - d * 0.4 + n, q + d * 0.7, q - d * 0.4 - n],
                    Stroke::new(1.5, t.paper),
                ));
            }
        }
    }

    /// Sorot shape yang bakal ditempel konektor.
    fn paint_bind_target(&self, ed: &Editor, p: &Painter, t: &Theme, hover: Option<Pos2>) {
        let v = ed.view();
        let target = match (&self.drag, ed.tool, hover) {
            (Drag::End { id, first, .. }, ..) => {
                ed.get(*id).and_then(|e| e.connector()).and_then(|c| if *first { c.a.bind } else { c.b.bind })
            }
            (Drag::None, Tool::Arrow | Tool::Line, Some(h)) => ed.bind_at(v.to_world(h), None),
            _ => None,
        };
        if let Some((b, g)) = target.and_then(|b| Some((b, ed.get(b.id)?.geo()?))) {
            let pts = g.outline().iter().map(|q| v.to_screen(*q)).collect();
            p.add(Shape::closed_line(pts, Stroke::new(4.0, t.accent.gamma_multiply(0.3))));
            if let Some(row) = b.row {
                let e = ed.get(b.id);
                if let Some(r) = e.and_then(|e| e.row_rect(row)) {
                    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
                    let pts = pts.map(|q| v.to_screen(g.place(q))).to_vec();
                    let fill = t.accent.gamma_multiply(0.18);
                    p.add(Shape::convex_polygon(pts, fill, Stroke::NONE));
                } else if let Some(y) = e.and_then(|e| e.row_middle(row)) {
                    knob(p, t, v.to_screen(g.place(pos2(g.rect.center().x, y))), 5.0, true);
                }
                return;
            }
            for s in SIDES {
                let on = b.side == Some(s);
                knob(p, t, v.to_screen(g.anchor(s)), if on { 6.5 } else { 4.0 }, on);
            }
        }
    }
}
