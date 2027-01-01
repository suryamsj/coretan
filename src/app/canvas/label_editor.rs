//! Kotak isian yang menimpa label saat disunting.
use crate::domain::geometry;
use crate::domain::*;
use crate::editor::{Editor, Part};
use crate::render::scene::{end_label_area, label_layout};
use crate::render::text::{family, job, layout};
use crate::render::themed;
use crate::ui::widgets::name;
use egui::{Align, FontId, Key, Modifiers, Pos2, Rect, Ui, pos2, vec2};

pub fn show(ed: &mut Editor, ui: &mut Ui, dark: bool) {
    let v = ed.view();
    let Some(mut edit) = ed.editing.take() else { return };
    let Some(e) = ed.get(edit.id).cloned() else { return };
    let ctx = ui.ctx().clone();
    let size = |wrap: f32| {
        let t = if edit.text.is_empty() { " " } else { &edit.text };
        layout(&ctx, &e.style, t, wrap).size()
    };
    let strip = match edit.part {
        Part::Lane(i) => e.lane_head(i),
        Part::Task(i) => e.task_name(i),
        _ => e.pool_title().or(e.gantt_title()),
    };
    let (area, halign) = match &e.kind {
        Kind::Shape { shape: ShapeKind::Pool | ShapeKind::Gantt, rect, .. } => {
            // Selalu mendatar supaya enak diketik, walau hasilnya nanti ditulis ke atas.
            let r = strip.unwrap_or(Rect::from_min_size(rect.min, vec2(rect.width(), 30.0)));
            let size = size(f32::INFINITY) + vec2(e.style.font_size * 2.0, 0.0);
            let left = r.min.x + 8.0;
            let x = if r.width() > size.x + 16.0 { r.center().x - size.x / 2.0 } else { left };
            (Rect::from_min_size(pos2(x, r.center().y - size.y / 2.0), size), Align::Min)
        }
        Kind::Shape { shape: ShapeKind::Text, rect, wrap } => {
            let w = if *wrap { rect.width() } else { size(f32::INFINITY).x + e.style.font_size };
            (Rect::from_min_size(rect.min, vec2(w, size(w).y)), Align::Min)
        }
        Kind::Shape { shape: ShapeKind::Card, rect, .. } => (rect.shrink2(vec2(10.0, 5.0)), Align::Min),
        Kind::Shape { .. } if e.stack.is_some() => (e.title_area().unwrap_or(Rect::ZERO), Align::Min),
        Kind::Shape { shape, rect, .. } => {
            // Dengan logo, kotaknya cuma sepanjang tulisannya; dilebihkan supaya huruf berikutnya muat.
            let a = match label_layout(&ctx, &e, &edit.text) {
                Some((Some(_), a)) => a.expand2(vec2(e.style.font_size, 0.0)),
                _ => shape.label_rect(*rect),
            };
            let s = size(a.width());
            let y = if shape.label_below() { a.min.y } else { a.center().y - s.y / 2.0 };
            (Rect::from_min_size(pos2(a.min.x, y), vec2(a.width(), s.y)), Align::Center)
        }
        _ if edit.part != Part::Label => {
            let path = ed.scene.get(e.id).map(|c| c.path.clone()).unwrap_or_default();
            let a = end_label_area(&ctx, &e, &path, edit.part == Part::Start, &edit.text);
            // Ruang lebih supaya huruf berikutnya muat, dan kotak kosong tetap kelihatan.
            (a.expand2(vec2(e.style.font_size, 0.0)), Align::Center)
        }
        _ => {
            let mid = ed.scene.get(e.id).map_or(Pos2::ZERO, |c| geometry::along(&c.path, 0.5));
            (Rect::from_center_size(mid, vec2(220.0, size(220.0).y)), Align::Center)
        }
    };
    let r = v.rect(area);
    // Tab: selesai mengetik, lanjut ke shape berikutnya.
    let grows = e.shape().is_some() && !e.is_text() && !e.is_lifeline() && !e.is_pool() && !e.is_gantt();
    let tab = grows.then(|| {
        ui.input_mut(|i| {
            let sibling = i.consume_key(Modifiers::SHIFT, Key::Tab);
            (sibling || i.consume_key(Modifiers::NONE, Key::Tab)).then_some(sibling)
        })
    });
    let tab = tab.flatten();
    edit.rect = r;
    if e.is_pool() || e.is_gantt() {
        ui.painter_at(ed.canvas).rect_filled(r.expand(4.0), 4.0, themed([232, 236, 240], dark));
    }
    let id = egui::Id::unique("coretan-edit");
    let color = themed(e.style.stroke, dark);
    // Tinggi barisnya harus sama dengan label yang sudah jadi.
    let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, wrap: f32| {
        let font = FontId::new(e.style.font_size * v.zoom, family(e.style.font));
        let mut job = job(ui.ctx(), font, text.as_str(), color, wrap);
        job.halign = halign;
        ui.fonts_mut(|f| f.layout_job(job))
    };
    let out = ui
        .scope_builder(egui::UiBuilder::new().max_rect(r.expand2(vec2(1.0, 40.0))), |ui| {
            ui.set_clip_rect(ed.canvas);
            ui.put(
                r,
                egui::TextEdit::multiline(&mut edit.text)
                    .id(id)
                    .frame(egui::Frame::NONE)
                    .margin(0)
                    .desired_rows(1)
                    .lock_focus(true)
                    .desired_width(r.width())
                    .align(egui::Align2([halign, Align::Min]))
                    .font(FontId::new(e.style.font_size * v.zoom, family(e.style.font)))
                    .text_color(color)
                    .layouter(&mut layouter),
            )
        })
        .inner;
    let label = match edit.part {
        Part::Label => "Label text",
        Part::Start => "Start label",
        Part::End => "End label",
        Part::Lane(_) => "Lane name",
        Part::Task(_) => "Task name",
    };
    name(ui, id, label);
    if edit.focus {
        out.request_focus();
        edit.focus = false;
        // Mulai dengan semua teks terpilih, jadi langsung ketimpa saat ngetik.
        let mut st = egui::TextEdit::load_state(&ctx, id).unwrap_or_default();
        let end = egui::text::CCursor::new(edit.text.chars().count());
        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), end)));
        egui::TextEdit::store_state(&ctx, id, st);
    }
    let done = tab.is_some()
        || ui.input(|i| i.key_pressed(Key::Escape) || i.modifiers.command && i.key_pressed(Key::Enter));
    ed.editing = Some(edit);
    if done {
        ed.finish_edit();
        ctx.memory_mut(|m| m.surrender_focus(id));
    }
    match tab {
        Some(true) => ed.add_sibling(),
        Some(false) => ed.add_child(),
        None => false,
    };
}
