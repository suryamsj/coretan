//! Bentuk kursor mouse.
use super::Canvas;
use super::gestures::{Drag, Move};
use super::handles::{GRAB, linked_at};
use super::press::{lane_border, task_at};
use crate::domain::ShapeKind;
use crate::editor::{Editor, Tool};
use egui::{CursorIcon, Pos2, Vec2, vec2};
use std::f32::consts::FRAC_PI_4;

impl Canvas {
    pub fn cursor(&self, ed: &Editor, hover: Option<Pos2>, space: bool) -> CursorIcon {
        if matches!(self.drag, Drag::Pan) {
            return CursorIcon::Grabbing;
        }
        if space || ed.tool == Tool::Hand {
            return CursorIcon::Grab;
        }
        let resize = |h: Vec2| match (h.x * h.y, h.x) {
            (k, _) if k > 0.0 => CursorIcon::ResizeNwSe,
            (k, _) if k < 0.0 => CursorIcon::ResizeNeSw,
            (_, 0.0) => CursorIcon::ResizeVertical,
            _ => CursorIcon::ResizeHorizontal,
        };
        // Kursor panah ikut arah pegangan yang sudah miring, dibulatkan ke 45 derajat.
        let turned = |h: Vec2, by: f32| {
            let d = Vec2::angled(((h.angle() + by) / FRAC_PI_4).round() * FRAC_PI_4);
            vec2(d.x.round(), d.y.round())
        };
        match (&self.drag, ed.tool, hover) {
            (Drag::Resize(g), ..) => resize(turned(g.handle, g.angle)),
            (Drag::Rotate(_), ..) => CursorIcon::Grabbing,
            (Drag::Move(Move { moved: true, .. }), ..) => CursorIcon::Move,
            (Drag::None, Tool::Select, Some(p)) => {
                let dot = self
                    .quick_target(ed, Some(p))
                    .and_then(|id| self.quick_dots(ed, id))
                    .is_some_and(|d| d.iter().any(|x| x.1.distance(p) < GRAB));
                if ed.editing.as_ref().is_some_and(|e| e.rect.contains(p)) {
                    CursorIcon::Text
                } else if linked_at(ed, p).is_some() {
                    CursorIcon::PointingHand
                } else if self.rotate_handle(ed).is_some_and(|q| q.distance(p) < GRAB) {
                    CursorIcon::Grab
                } else if let (Some(h), Some((_, angle))) = (self.handle_at(ed, p), ed.frame()) {
                    resize(turned(h, angle))
                } else if let Some((id, _)) = lane_border(ed, ed.view().to_world(p)) {
                    let down = ed.get(id).and_then(|e| e.lanes.as_ref()).is_some_and(|l| l.down);
                    if down { CursorIcon::ResizeVertical } else { CursorIcon::ResizeHorizontal }
                } else if let Some((_, _, edge)) = task_at(ed, ed.view().to_world(p)) {
                    if edge { CursorIcon::ResizeHorizontal } else { CursorIcon::Grab }
                } else if dot {
                    CursorIcon::PointingHand
                } else if ed.hit(ed.view().to_world(p)).is_some() {
                    CursorIcon::Move
                } else {
                    CursorIcon::Default
                }
            }
            (Drag::None, Tool::Shape(ShapeKind::Text), _) => CursorIcon::Text,
            (Drag::None, Tool::Select, _) => CursorIcon::Default,
            _ => CursorIcon::Crosshair,
        }
    }
}
