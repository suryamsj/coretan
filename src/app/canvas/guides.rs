//! Garis bantu perataan saat menggeser.
use super::Canvas;
use crate::domain::Id;
use crate::editor::Editor;
use egui::{Rect, pos2, vec2};

impl Canvas {
    /// Cari garis sejajar dengan tepi/tengah elemen lain. Hasilnya geseran per sumbu, kalau ada.
    pub fn align_guides(&mut self, ed: &Editor, moving: Rect, skip: &[Id]) -> (Option<f32>, Option<f32>) {
        let tol = 6.0 / ed.view().zoom;
        let screen = ed.viewport;
        let v = ed.view();
        let mut best = [(tol, 0.0f32, Rect::NOTHING), (tol, 0.0, Rect::NOTHING)];
        for e in ed.elems() {
            if skip.contains(&e.id) || e.connector().is_some() {
                continue;
            }
            let r = ed.box_of(e);
            if !v.rect(r).intersects(screen) {
                continue;
            }
            let cands = [
                ([moving.min.x, moving.center().x, moving.max.x], [r.min.x, r.center().x, r.max.x]),
                ([moving.min.y, moving.center().y, moving.max.y], [r.min.y, r.center().y, r.max.y]),
            ];
            for (b, (mine, theirs)) in best.iter_mut().zip(cands) {
                for a in mine {
                    for t in theirs {
                        if (t - a).abs() < b.0 {
                            *b = ((t - a).abs(), t - a, r);
                        }
                    }
                }
            }
        }
        let d = vec2(best[0].1, best[1].1);
        let now = moving.translate(d);
        for (i, b) in best.iter().enumerate() {
            if b.2 == Rect::NOTHING {
                continue;
            }
            let u = now.union(b.2);
            let (mine, theirs) = if i == 0 {
                ([now.min.x, now.center().x, now.max.x], [b.2.min.x, b.2.center().x, b.2.max.x])
            } else {
                ([now.min.y, now.center().y, now.max.y], [b.2.min.y, b.2.center().y, b.2.max.y])
            };
            if let Some(t) = theirs.iter().find(|t| mine.iter().any(|a| (*a - **t).abs() < 0.01)) {
                self.guides.push(if i == 0 {
                    [pos2(*t, u.min.y), pos2(*t, u.max.y)]
                } else {
                    [pos2(u.min.x, *t), pos2(u.max.x, *t)]
                });
            }
        }
        let found = |i: usize| (best[i].2 != Rect::NOTHING).then_some(best[i].1);
        (found(0), found(1))
    }
}
