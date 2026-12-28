//! Gestur mouse yang sedang berjalan, dari digeser sampai dilepas.
use super::Canvas;
use crate::domain::geometry::{self, Geo};
use crate::domain::*;
use crate::editor::{Editor, GRID, Tool};
use egui::{Modifiers, Pos2, Rect, Vec2, pos2, vec2};
use std::f32::consts::FRAC_PI_4;

#[derive(Default)]
pub enum Drag {
    #[default]
    None,
    Pan,
    Move(Move),
    Resize(Resize),
    Rotate(Rotate),
    Create {
        id: Id,
        start: Pos2,
    },
    End {
        id: Id,
        first: bool,
        fresh: bool,
    },
    Via {
        id: Id,
        ix: usize,
        insert: bool,
        start: Pos2,
    },
    /// Geser batas lajur swimlane `id` setelah lajur `ix`.
    Lane {
        id: Id,
        ix: usize,
        start: Pos2,
        orig: Vec<Element>,
    },
    /// Geser batang pekerjaan `ix` di Gantt chart; `edge` = tarik ujungnya, jadi lamanya yang berubah.
    Task {
        id: Id,
        ix: usize,
        edge: bool,
        start: Pos2,
        /// Lebar satu hari waktu mulai digeser; skalanya bisa berubah di tengah jalan.
        day: f32,
        orig: Gantt,
    },
    Marquee {
        start: Pos2,
        base: Vec<Id>,
    },
    Draw {
        id: Id,
    },
    Erase,
    Quick {
        from: Id,
        side: Side,
        start: Pos2,
    },
}

/// Semua gestur menghitung ulang dari `orig`, jadi pembulatan nggak menumpuk.
fn apply(ed: &mut Editor, orig: &[Element], change: impl Fn(&mut Element)) {
    for o in orig {
        let mut e = o.clone();
        change(&mut e);
        if let Some(target) = ed.get_mut(e.id) {
            *target = e;
        }
    }
}

pub struct Move {
    start: Pos2,
    orig: Vec<Element>,
    bounds: Rect,
    /// Yang keluar masuk kotak auto layout, tanpa isi kotak yang ikut terseret.
    roots: Vec<Id>,
    /// Pesan sequence diagram; digeser naik turun di sepanjang lifeline-nya.
    slides: Vec<Id>,
    pub moved: bool,
    clicked: Id,
}

impl Move {
    pub fn new(ed: &Editor, start: Pos2, clicked: Id) -> Self {
        // Konektor yang dua-duanya nempel ke shape yang digeser ikut geser titik beloknya.
        let sel = &ed.page_ref().with_contents(&ed.movable());
        let follows =
            |c: &Connector| [c.a, c.b].iter().all(|end| end.bind.is_some_and(|b| sel.contains(&b.id)));
        let moving = |e: &&Element| sel.contains(&e.id) || e.connector().is_some_and(follows);
        let slides = |c: &Connector| {
            [c.a, c.b].iter().all(|end| {
                let line = end.bind.filter(|b| b.row.is_some() && !sel.contains(&b.id));
                line.and_then(|b| ed.get(b.id)).is_some_and(Element::is_lifeline)
            })
        };
        Self {
            start,
            orig: ed.elems().iter().filter(moving).cloned().collect(),
            slides: ed.selected().filter(|e| e.connector().is_some_and(slides)).map(|e| e.id).collect(),
            roots: ed.outermost(sel),
            bounds: ed.selection_box().unwrap_or(Rect::NOTHING),
            moved: false,
            clicked,
        }
    }
}

pub struct Rotate {
    pub orig: Vec<Element>,
    pub center: Pos2,
    /// Sudut kursor saat mulai.
    pub from: f32,
    /// Sudut shape saat mulai.
    pub angle: f32,
}

impl Rotate {
    fn drag(&self, ed: &mut Editor, p: Pos2, m: Modifiers) {
        let mut to = self.angle + (p - self.center).angle() - self.from;
        let step = if m.shift { 15f32 } else { 45.0 }.to_radians();
        let near = (to / step).round() * step;
        // Shift mengunci tiap 15 derajat; tanpa Shift cuma lengket di dekat 45 derajat.
        if m.shift || !m.command && (to - near).abs() < 2.5f32.to_radians() {
            to = near;
        }
        apply(ed, &self.orig, |e| e.rotate(self.center, to - self.angle));
    }
}

pub struct Resize {
    /// Arah pegangan, -1..1 per sumbu.
    pub handle: Vec2,
    pub orig: Vec<Element>,
    pub bounds: Rect,
    pub angle: f32,
}

impl Resize {
    fn drag(&self, ed: &mut Editor, p: Pos2, m: Modifiers) {
        let h = self.handle;
        let corner = h.x != 0.0 && h.y != 0.0;
        let has_text = self.orig.iter().any(Element::is_text);
        let has_image = self.orig.iter().any(|e| e.image.is_some());
        // Shape miring diubah ukurannya di koordinat lokalnya sendiri.
        let local = Geo { kind: ShapeKind::Rect, rect: self.bounds, angle: self.angle };
        let q = match self.angle {
            a if a != 0.0 => local.local(p),
            _ if has_text => p,
            _ => ed.snapped(p),
        };
        let mut to = self.stretched(q);
        if corner && (m.shift || has_text || has_image) {
            to = self.proportional(to);
        }
        let k = to.size() / self.old_size();
        apply(ed, &self.orig, |e| {
            match &mut e.kind {
                Kind::Shape { rect, .. } if self.angle != 0.0 => {
                    *rect = Rect::from_center_size(local.place(to.center()), to.size());
                }
                _ => e.scale(self.bounds, to),
            }
            if let Some(l) = &mut e.lanes {
                // Tepi yang ditarik mengubah lajur di sebelahnya; lajur lain diam.
                let by = if l.down { self.bounds.min.y - to.min.y } else { self.bounds.min.x - to.min.x };
                l.list[0].size = (l.list[0].size + by).max(LANE_MIN);
            }
            if let Some(s) = &mut e.stack {
                s.fixed = (s.fixed.0 || h.x != 0.0, s.fixed.1 || h.y != 0.0);
            }
            if let Kind::Shape { shape: ShapeKind::Text, wrap, .. } = &mut e.kind {
                // Sudut mengubah ukuran huruf, sisi kiri-kanan mengatur lebar barisnya.
                if corner {
                    e.style.font_size = (e.style.font_size * k.x).clamp(4.0, 400.0);
                } else if h.x != 0.0 {
                    *wrap = true;
                }
            }
        });
    }

    fn old_size(&self) -> Vec2 {
        self.bounds.size().max(vec2(0.1, 0.1))
    }

    fn stretched(&self, q: Pos2) -> Rect {
        const MIN: f32 = 10.0;
        let (h, mut r) = (self.handle, self.bounds);
        if h.x > 0.0 {
            r.max.x = q.x.max(r.min.x + MIN)
        } else if h.x < 0.0 {
            r.min.x = q.x.min(r.max.x - MIN)
        }
        if h.y > 0.0 {
            r.max.y = q.y.max(r.min.y + MIN)
        } else if h.y < 0.0 {
            r.min.y = q.y.min(r.max.y - MIN)
        }
        r
    }

    /// Perbandingan sisi tetap, sudut seberang pegangan diam.
    fn proportional(&self, r: Rect) -> Rect {
        let (h, old, b) = (self.handle, self.old_size(), self.bounds);
        let k = (r.width() / old.x).max(r.height() / old.y);
        let fixed =
            pos2(if h.x > 0.0 { b.min.x } else { b.max.x }, if h.y > 0.0 { b.min.y } else { b.max.y });
        Rect::from_two_pos(fixed, fixed + h * old * k)
    }
}

impl Canvas {
    pub fn drag_to(&mut self, ed: &mut Editor, screen: Pos2, delta: Vec2, m: Modifiers) {
        let v = ed.view();
        let p = v.to_world(screen);
        self.guides.clear();
        let mut drag = std::mem::take(&mut self.drag);
        match &mut drag {
            Drag::None => {}
            Drag::Pan => ed.view_mut().pan += delta,
            Drag::Erase => {
                if let Some(id) = ed.hit(p) {
                    ed.delete(&[id]);
                }
            }
            Drag::Draw { id } => {
                if let Some(Kind::Draw { pts }) = ed.get_mut(*id).map(|e| &mut e.kind)
                    && pts.last().is_none_or(|l| l.distance(p) * v.zoom > 2.5)
                {
                    pts.push(p);
                }
            }
            Drag::Create { id, start } => stretch_new(ed, *id, *start, p, m.shift),
            Drag::Marquee { start, base } => {
                let area = Rect::from_two_pos(*start, p);
                let inside = |e: &&Element| ed.scene.get(e.id).is_some_and(|c| area.contains_rect(c.bounds));
                let ids: Vec<Id> = base
                    .iter()
                    .copied()
                    .chain(ed.elems().iter().filter(|e| !e.locked).filter(inside).map(|e| e.id))
                    .collect();
                ed.selection = ed.with_groups(&ids);
            }
            Drag::End { id, first, .. } => {
                let p = if m.shift { lock_angle(ed, *id, *first, p) } else { p };
                ed.set_end(*id, *first, p, m.command);
            }
            Drag::Via { insert: true, start, .. } if start.distance(screen) < 4.0 => {}
            Drag::Via { id, ix, insert, .. } => {
                let q = ed.snapped(p);
                if let Some(c) = ed.get_mut(*id).and_then(|e| e.connector_mut()) {
                    if std::mem::take(insert) {
                        c.via.insert(*ix, q);
                    } else if let Some(x) = c.via.get_mut(*ix) {
                        *x = q;
                    }
                }
            }
            Drag::Lane { id, ix, start, orig } => {
                let old = orig.iter().find(|e| e.id == *id).and_then(|e| e.lanes.as_ref());
                let size = old.map(|l| l.list[*ix].size + if l.down { p.y - start.y } else { p.x - start.x });
                apply(ed, orig, |_| ());
                if let Some(size) = size {
                    let size = if ed.snap { (size / GRID).round() * GRID } else { size };
                    ed.page_mut().size_lane(*id, *ix, size);
                }
            }
            Drag::Task { id, ix, edge, start, day, orig } => {
                let by = ((p.x - start.x) / *day).round() as i32;
                if let Some(g) = ed.page_mut().gantt_mut(*id) {
                    *g = orig.clone();
                    let t = &mut g.tasks[*ix];
                    if *edge {
                        t.days = t.days.saturating_add_signed(by).clamp(1, MAX_DAYS);
                    } else if by != 0 {
                        // Digeser sendiri berarti nggak lagi menunggu yang lain.
                        t.start = t.start.plus(by);
                        t.after = None;
                    }
                }
            }
            Drag::Quick { from, side, start } => {
                if start.distance(screen) > 5.0 {
                    let bind = Some(Bind::new(*from, Some(*side)));
                    let id = ed.add_connector(
                        End { pos: p, bind, head: ed.heads.0 },
                        End { pos: p, bind: None, head: ed.heads.1 },
                    );
                    ed.selection = vec![id];
                    drag = Drag::End { id, first: false, fresh: true };
                }
            }
            Drag::Move(g) => self.drag_selection(ed, g, p, m),
            Drag::Rotate(g) => g.drag(ed, p, m),
            Drag::Resize(g) => g.drag(ed, p, m),
        }
        self.drag = drag;
    }

    fn drag_selection(&mut self, ed: &mut Editor, g: &mut Move, p: Pos2, m: Modifiers) {
        let mut d = p - g.start;
        if !g.moved && d.length() * ed.view().zoom < 4.0 {
            return;
        }
        g.moved = true;
        if m.shift {
            if d.x.abs() > d.y.abs() { d.y = 0.0 } else { d.x = 0.0 }
        }
        let ids: Vec<Id> = g.orig.iter().map(|e| e.id).collect();
        // Di atas kotak auto layout, bendanya masuk ke susunannya; Cmd/Ctrl untuk menolak.
        let host = ed.page_ref().stack_at(p, &ids).filter(|_| !m.command && !g.roots.is_empty());
        ed.page_mut().take_out(&g.roots);
        if let Some(host) = host {
            ed.page_mut().put_in(host, &g.roots, g.bounds.translate(d));
        } else if !m.command && g.bounds.is_finite() {
            let guide = self.align_guides(ed, g.bounds.translate(d), &ids);
            let grid = ed.snapped(g.bounds.min + d) - (g.bounds.min + d);
            d.x += guide.0.unwrap_or(grid.x);
            d.y += guide.1.unwrap_or(grid.y);
        }
        let ticks = (d.y / TICK).round() as isize;
        apply(ed, &g.orig, |e| {
            e.map_points(|q| q + d);
            if g.slides.contains(&e.id)
                && let Some(c) = e.connector_mut()
            {
                for b in [&mut c.a, &mut c.b].into_iter().filter_map(|end| end.bind.as_mut()) {
                    b.row = b.row.map(|r| r.saturating_add_signed(ticks));
                }
            }
        });
    }

    /// Yang lagi di tangan, jadi belum boleh ditarik ke tempatnya di kotak auto layout.
    pub fn held(&self) -> Vec<Id> {
        match &self.drag {
            Drag::Move(g) if g.moved => g.orig.iter().map(|e| e.id).collect(),
            _ => vec![],
        }
    }

    /// Kotak auto layout yang bakal menerima benda yang lagi digeser.
    pub fn drop_host(&self, ed: &Editor) -> Option<Id> {
        match &self.drag {
            Drag::Move(g) if g.moved => ed.page_ref().stack_of(*g.roots.first()?),
            _ => None,
        }
    }

    pub fn release(&mut self, ed: &mut Editor, screen: Pos2, m: Modifiers) {
        self.guides.clear();
        let z = ed.view().zoom;
        // Setelah satu gambar jadi, alatnya balik ke Select kecuali dikunci.
        let mut drew = false;
        match std::mem::take(&mut self.drag) {
            Drag::Create { id, start } => {
                finish_new(ed, id, start);
                drew = true;
            }
            Drag::End { id, fresh, .. } => {
                if fresh {
                    drop_stray_connector(ed, id);
                }
                drew = fresh;
            }
            Drag::Via { id, ix, .. } => drop_straight_bend(ed, id, ix, z),
            Drag::Move(Move { moved: false, clicked, .. }) if !m.shift && !m.alt => {
                ed.selection = ed.with_groups(&[clicked]);
            }
            // Bagian dalam swimlane tembus untuk ditarik, tapi diklik biasa tetap memilihnya.
            Drag::Marquee { start, .. } if ed.view().to_screen(start).distance(screen) < 4.0 && !m.shift => {
                // Yang terkunci juga cuma kepilih lewat klik, supaya bisa dibuka lagi.
                let under = ed.pool_at(start).or_else(|| ed.locked_at(start));
                ed.selection = ed.with_groups(&under.into_iter().collect::<Vec<_>>());
            }
            Drag::Quick { from, side, start } if start.distance(screen) <= 5.0 => ed.quick_clone(from, side),
            _ => {}
        }
        if drew && !ed.lock {
            ed.tool = Tool::Select;
        }
    }
}

fn stretch_new(ed: &mut Editor, id: Id, start: Pos2, p: Pos2, square: bool) {
    let mut q = ed.snapped(p);
    if square {
        let d = q - start;
        let side = d.x.abs().max(d.y.abs());
        q = start + vec2(side * d.x.signum(), side * d.y.signum());
    }
    if let Some(Kind::Shape { rect, .. }) = ed.get_mut(id).map(|e| &mut e.kind) {
        *rect = Rect::from_two_pos(start, q);
    }
    even_lanes(ed, id);
}

/// Selama digambar, lajurnya selalu dibagi rata.
fn even_lanes(ed: &mut Editor, id: Id) {
    if let Some(l) = ed.get_mut(id).and_then(|e| e.lanes.as_mut()) {
        l.list.iter_mut().for_each(|l| l.size = 0.0);
    }
}

/// Klik tanpa ditarik = shape ukuran bawaan di titik itu.
fn finish_new(ed: &mut Editor, id: Id, start: Pos2) {
    let Some((kind, r)) = ed.get(id).and_then(Element::shape) else { return };
    let z = ed.view().zoom;
    let new = if r.width() * z < 8.0 && r.height() * z < 8.0 {
        let size = ed.tool.stamp().map_or(kind.default_size(), |s| s.1);
        Rect::from_min_size(ed.snapped(start - size / 2.0), size)
    } else {
        // Tarikan yang gepeng total nggak bisa diklik lagi.
        Rect::from_min_max(r.min, r.max.max(r.min + vec2(GRID, GRID)))
    };
    if let Some(Kind::Shape { rect, .. }) = ed.get_mut(id).map(|e| &mut e.kind) {
        *rect = new;
    }
    even_lanes(ed, id);
    ed.drop_into_stack(id);
}

/// Kunci ke kelipatan 45 derajat dari ujung satunya.
fn lock_angle(ed: &Editor, id: Id, first: bool, p: Pos2) -> Pos2 {
    let Some(path) = ed.scene.get(id).map(|c| &c.path) else { return p };
    let origin = if first { path[path.len() - 1] } else { path[0] };
    let d = p - origin;
    let dir = Vec2::angled((d.angle() / FRAC_PI_4).round() * FRAC_PI_4);
    origin + dir * d.dot(dir)
}

/// Klik tanpa ditarik nggak boleh meninggalkan konektor yang nyaris nggak kelihatan.
fn drop_stray_connector(ed: &mut Editor, id: Id) {
    let bound = |c: &Connector| c.a.bind.is_some() && c.b.bind.is_some();
    let len: f32 = ed.scene.get(id).map_or(0.0, |c| c.path.windows(2).map(|w| w[0].distance(w[1])).sum());
    let attached = ed.get(id).and_then(|e| e.connector()).is_some_and(bound);
    if !attached && len * ed.view().zoom < 10.0 {
        ed.delete(&[id]);
    }
}

/// Titik belok yang balik lurus dibuang sendiri.
fn drop_straight_bend(ed: &mut Editor, id: Id, ix: usize, zoom: f32) {
    let Some((a, b)) = ed.scene.get(id).map(|c| (c.path[0], c.path[c.path.len() - 1])) else { return };
    let Some(c) = ed.get_mut(id).and_then(|e| e.connector_mut()) else { return };
    let Some(&p) = c.via.get(ix) else { return };
    let prev = if ix == 0 { a } else { c.via[ix - 1] };
    let next = c.via.get(ix + 1).copied().unwrap_or(b);
    let off = match c.route {
        Route::Straight => geometry::dist_seg(p, prev, next),
        _ => p.distance(prev).min(p.distance(next)),
    };
    if off * zoom < 7.0 {
        c.via.remove(ix);
    }
}
