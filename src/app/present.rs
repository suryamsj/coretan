//! Mode presentasi: tiap halaman tampil selayar penuh.
use super::App;
use crate::domain::Id;
use crate::render::paint::paint;
use crate::render::{Scene, View};
use crate::ui::theme::theme;
use egui::{Align2, Context, CursorIcon, FontId, Key, Sense, Ui, ViewportCommand};

pub struct Show {
    /// Halaman yang ada isinya, sebagai nomor di dokumen.
    pages: Vec<usize>,
    at: usize,
    scene: Scene,
    /// Kembalikan ke keadaan semula setelah selesai.
    was_fullscreen: bool,
    /// Kapan mouse terakhir gerak.
    moved: f64,
}

/// Mouse dan nomor halaman disembunyikan setelah diam sekian detik.
const IDLE: f64 = 2.0;

enum Step {
    Go(isize),
    First,
    Last,
    Stop,
}

fn step(ctx: &Context) -> Option<Step> {
    let pressed = |keys: &[Key]| ctx.input(|i| keys.iter().any(|k| i.key_pressed(*k)));
    if pressed(&[Key::Escape]) {
        Some(Step::Stop)
    } else if pressed(&[Key::ArrowRight, Key::ArrowDown, Key::Space, Key::Enter, Key::PageDown]) {
        Some(Step::Go(1))
    } else if pressed(&[Key::ArrowLeft, Key::ArrowUp, Key::Backspace, Key::PageUp]) {
        Some(Step::Go(-1))
    } else if pressed(&[Key::Home]) {
        Some(Step::First)
    } else {
        pressed(&[Key::End]).then_some(Step::Last)
    }
}

impl App {
    /// Mulai dari halaman yang lagi dibuka.
    pub fn start_show(&mut self, ctx: &Context) {
        self.editor.finish_edit();
        let filled = |i: &usize| !self.editor.doc.pages[*i].elements.is_empty();
        let pages: Vec<usize> = (0..self.editor.doc.pages.len()).filter(filled).collect();
        if pages.is_empty() {
            return;
        }
        let at = pages.iter().position(|p| *p >= self.editor.page).unwrap_or(pages.len() - 1);
        let (was_fullscreen, moved) = ctx.input(|i| (i.viewport().fullscreen.unwrap_or(false), i.time));
        self.show = Some(Show { pages, at, scene: Scene::default(), was_fullscreen, moved });
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(true));
    }

    fn stop_show(&mut self, ctx: &Context) {
        let Some(s) = self.show.take() else { return };
        if !s.was_fullscreen {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        }
        self.editor.go_to_page(s.pages[s.at]);
        self.editor.fit_next = true;
    }

    pub fn present(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let Some(show) = &mut self.show else { return };
        let area = ui.max_rect();
        let click = ui.interact(area, ui.scope_id().with("show"), Sense::click());
        let last = show.pages.len() - 1;
        let next = step(&ctx).or(click.clicked().then_some(Step::Go(1)));
        match next {
            Some(Step::Stop) => return self.stop_show(&ctx),
            Some(Step::Go(by)) => show.at = show.at.saturating_add_signed(by).min(last),
            Some(Step::First) => show.at = 0,
            Some(Step::Last) => show.at = last,
            None => {}
        }
        let page = &self.editor.doc.pages[show.pages[show.at]];
        show.scene.update(&ctx, &page.elements);
        for key in page.elements.iter().filter_map(|e| e.image.as_ref()) {
            self.textures.ensure(&ctx, key, &self.editor.doc.images);
        }

        let dark = self.prefs.dark;
        let t = theme(dark);
        ui.painter().rect_filled(area, 0.0, t.paper);
        let ids: Vec<Id> = page.elements.iter().map(|e| e.id).collect();
        if let Some(b) = show.scene.bounds(&ids) {
            let room = area.shrink(area.size().min_elem() * 0.06);
            let zoom = (room.width() / b.width()).min(room.height() / b.height()).min(4.0);
            let view = View { pan: area.center() - b.center() * zoom, zoom };
            for c in page.elements.iter().filter_map(|e| show.scene.get(e.id)) {
                paint(ui.painter(), c, view, dark, t.paper, false, &self.textures);
            }
        }

        let (moving, now) = ctx.input(|i| (i.pointer.delta() != egui::Vec2::ZERO || next.is_some(), i.time));
        if moving {
            show.moved = now;
        }
        let rest = IDLE - (now - show.moved);
        if rest > 0.0 {
            let text = format!("{} / {}   Esc to exit", show.at + 1, show.pages.len());
            let at = area.right_bottom() - egui::vec2(20.0, 16.0);
            ui.painter().text(at, Align2::RIGHT_BOTTOM, text, FontId::proportional(14.0), t.muted);
            ctx.request_repaint_after_secs(rest as f32 + 0.05);
        } else {
            ctx.set_cursor_icon(CursorIcon::None);
        }
    }
}
