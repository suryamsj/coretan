//! Awal gestur: menentukan apa yang terjadi saat tombol mouse ditekan.
use super::Canvas;
use super::gestures::{Drag, Move, Resize, Rotate};
use super::handles::{GRAB, linked_at};
use crate::domain::*;
use crate::editor::{Editor, Tool};
use egui::{Modifiers, Pos2, Rect, Vec2, vec2};

/// Jarak klik ke ujung dan titik belok konektor, dalam piksel layar.
const POINT_GRAB: f32 = 9.0;

impl Canvas {
    pub fn double_click(&mut self, ed: &mut Editor, screen: Pos2) {
        if linked_at(ed, screen).is_some() {
            return;
        }
        let p = ed.view().to_world(screen);
        let via = ed.single().filter(|e| !e.locked).and_then(|e| {
            let hit = |h: &(usize, Pos2, bool)| h.2 && ed.view().to_screen(h.1).distance(screen) < POINT_GRAB;
            Some((e.id, ed.via_handles(e).into_iter().find(hit)?.0))
        });
        if let Some((id, ix)) = via {
            if let Some(c) = ed.get_mut(id).and_then(|e| e.connector_mut()) {
                c.via.remove(ix);
            }
        } else if let Some(id) = ed.hit(p) {
            ed.start_edit_part(id, ed.part_at(id, p));
        } else {
            ed.tool = Tool::Shape(ShapeKind::Text);
            self.press(ed, screen, Modifiers::NONE);
        }
    }

    pub fn press(&mut self, ed: &mut Editor, screen: Pos2, m: Modifiers) {
        let v = ed.view();
        let p = v.to_world(screen);
        match ed.tool {
            Tool::Hand => self.drag = Drag::Pan,
            Tool::Eraser => self.drag = Drag::Erase,
            Tool::Draw => {
                let id = ed.add(Kind::Draw { pts: vec![p] });
                ed.selection.clear();
                self.drag = Drag::Draw { id };
            }
            Tool::Shape(ShapeKind::Text) => {
                let at = p - vec2(0.0, ed.style.font_size * 0.6);
                let id = ed.add_shape(ShapeKind::Text, Rect::from_min_size(at, vec2(4.0, 25.0)));
                ed.drop_into_stack(id);
                ed.start_edit(id);
            }
            tool @ (Tool::Shape(_) | Tool::Logo(_) | Tool::Part(_)) => {
                let start = ed.snapped(p);
                let Some(id) = ed.add_stamp(tool, Rect::from_min_size(start, Vec2::ZERO)) else { return };
                ed.selection = vec![id];
                self.drag = Drag::Create { id, start };
            }
            Tool::Arrow | Tool::Line => {
                let bind = if m.command { None } else { ed.bind_at(p, None) };
                let pos = if bind.is_some() { p } else { ed.snapped(p) };
                let heads = if ed.tool == Tool::Arrow { ed.heads } else { (Head::None, Head::None) };
                let id = ed
                    .add_connector(End { pos, bind, head: heads.0 }, End { pos, bind: None, head: heads.1 });
                ed.selection = vec![id];
                self.drag = Drag::End { id, first: false, fresh: true };
            }
            Tool::Select => self.press_select(ed, screen, p, m),
        }
    }

    fn press_select(&mut self, ed: &mut Editor, screen: Pos2, p: Pos2, m: Modifiers) {
        self.opened = linked_at(ed, screen);
        if self.opened.is_some() {
            return;
        }
        let grabbed = connector_handle(ed, screen)
            .or_else(|| self.shape_handle(ed, screen, p))
            .or_else(|| lane_handle(ed, p))
            .or_else(|| task_handle(ed, p));
        if let Some(drag) = grabbed {
            self.drag = drag;
            return;
        }
        let Some(id) = ed.hit(p) else {
            let base = if m.shift { ed.selection.clone() } else { vec![] };
            ed.selection = base.clone();
            self.drag = Drag::Marquee { start: p, base };
            return;
        };
        let unit = ed.with_groups(&[id]);
        let selected = ed.selection.contains(&id);
        if m.shift && selected {
            ed.selection.retain(|i| !unit.contains(i));
            return;
        }
        if m.shift {
            ed.selection.extend(unit);
        } else if !selected {
            ed.selection = unit;
        }
        if m.alt {
            let copies = ed.detached_selection();
            ed.paste_elems(&copies, Vec2::ZERO);
        }
        self.drag = Drag::Move(Move::new(ed, p, id));
    }

    /// Pegangan putar, ubah ukuran, atau titik sambung cepat di bawah kursor.
    fn shape_handle(&self, ed: &Editor, screen: Pos2, p: Pos2) -> Option<Drag> {
        let orig = || ed.selected().cloned().collect();
        if let Some((bounds, angle)) = ed.frame() {
            if self.rotate_handle(ed).is_some_and(|q| q.distance(screen) < GRAB) {
                let center = bounds.center();
                let from = (p - center).angle();
                return Some(Drag::Rotate(Rotate { orig: orig(), center, from, angle }));
            }
            if let Some(handle) = self.handle_at(ed, screen) {
                return Some(Drag::Resize(Resize { handle, orig: orig(), bounds, angle }));
            }
        }
        let from = self.quick_target(ed, Some(screen))?;
        let dots = self.quick_dots(ed, from)?;
        let (side, _) = dots.into_iter().find(|(_, q)| q.distance(screen) < GRAB)?;
        Some(Drag::Quick { from, side, start: screen })
    }
}

/// Batas antar lajur di swimlane yang lagi dipilih.
fn lane_handle(ed: &Editor, p: Pos2) -> Option<Drag> {
    let (id, ix) = lane_border(ed, p)?;
    let inside = ed.page_ref().with_contents(&[id]);
    // Garis yang menempel ke isinya ikut dicatat, karena belokannya bisa berubah.
    let touches = |e: &&Element| {
        let bound = |c: &Connector| [c.a, c.b].iter().any(|e| e.bind.is_some_and(|b| inside.contains(&b.id)));
        inside.contains(&e.id) || e.connector().is_some_and(bound)
    };
    let orig = ed.elems().iter().filter(touches).cloned().collect();
    Some(Drag::Lane { id, ix, start: p, orig })
}

pub fn lane_border(ed: &Editor, p: Pos2) -> Option<(Id, usize)> {
    let e = ed.single().filter(|e| ed.tool == Tool::Select && !e.locked)?;
    Some((e.id, e.lane_border(p, 5.0 / ed.view().zoom)?))
}

/// Batang pekerjaan di Gantt chart yang lagi dipilih.
fn task_handle(ed: &Editor, p: Pos2) -> Option<Drag> {
    let (id, ix, edge) = task_at(ed, p)?;
    let e = ed.get(id)?;
    let day = e.day_width()?;
    Some(Drag::Task { id, ix, edge, start: p, day, orig: e.gantt.clone()? })
}

pub fn task_at(ed: &Editor, p: Pos2) -> Option<(Id, usize, bool)> {
    let e = ed.single().filter(|e| ed.tool == Tool::Select && !e.locked)?;
    let (ix, edge) = e.task_at(p, 6.0 / ed.view().zoom)?;
    Some((e.id, ix, edge))
}

/// Ujung atau titik belok konektor terpilih yang ada di bawah kursor.
fn connector_handle(ed: &Editor, screen: Pos2) -> Option<Drag> {
    let v = ed.view();
    let near = |q: Pos2| v.to_screen(q).distance(screen) < POINT_GRAB;
    let e = ed.single().filter(|e| e.connector().is_some() && !e.locked)?;
    let path = &ed.scene.get(e.id)?.path;
    let end = |first| Some(Drag::End { id: e.id, first, fresh: false });
    if near(*path.first()?) {
        return end(true);
    }
    if near(*path.last()?) {
        return end(false);
    }
    let (ix, _, exists) = ed.via_handles(e).into_iter().find(|h| near(h.1))?;
    Some(Drag::Via { id: e.id, ix, insert: !exists, start: screen })
}
