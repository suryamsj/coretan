//! Mode presentasi: tiap halaman tampil selayar penuh.
use super::canvas::link_name;
use super::{App, open_web};
use crate::domain::{Goto, Id, Page, reveal};
use crate::lang::tr;
use crate::render::paint::paint;
use crate::render::{Scene, View};
use egui::{Align2, Color32, Context, CursorIcon, FontId, Key, Pos2, Rect, Sense, Ui, ViewportCommand};
use std::collections::HashMap;

pub struct Show {
    /// Halaman yang ada isinya, sebagai nomor di dokumen.
    pages: Vec<usize>,
    at: usize,
    scene: Scene,
    /// Isi halaman muncul satu per satu.
    stepped: bool,
    /// Kelompok yang muncul bareng di halaman ini, dan berapa yang sudah kelihatan.
    steps: Vec<Vec<Id>>,
    shown: usize,
    /// Kapan kelompok terakhir muncul.
    since: f64,
    laser: bool,
    /// Jejak laser: posisi dan waktunya.
    trail: Vec<(Pos2, f64)>,
    /// Tempat tautan di layar, dari gambar terakhir.
    links: Vec<(Rect, Goto)>,
    /// Kembalikan ke keadaan semula setelah selesai.
    was_fullscreen: bool,
    /// Kapan mouse terakhir gerak.
    moved: f64,
}

/// Mouse dan nomor halaman disembunyikan setelah diam sekian detik.
const IDLE: f64 = 2.0;

/// Lama kelompok baru memudar masuk, dan lama jejak laser hilang.
const FADE: f64 = 0.25;
const TRAIL: f64 = 0.45;

enum Step {
    Go(isize),
    First,
    Last,
    Stop,
    Laser,
    /// Ganti antara bertahap dan langsung semuanya.
    Stepped,
}

impl Show {
    pub fn progress(&self) -> (usize, usize, usize) {
        (self.at, self.shown, self.steps.len())
    }

    /// Pindah ke halaman `at`, dengan isinya kosong atau sudah lengkap.
    fn turn(&mut self, at: usize, whole: bool, pages: &[Page]) {
        self.at = at;
        self.steps = reveal(&pages[self.pages[at]].elements);
        self.shown = if whole || !self.stepped { self.steps.len() } else { 1 };
    }

    fn go(&mut self, s: &Step, pages: &[Page]) {
        let last = self.pages.len() - 1;
        match s {
            Step::Go(1) if self.shown < self.steps.len() => self.shown += 1,
            Step::Go(1) if self.at < last => self.turn(self.at + 1, false, pages),
            Step::Go(-1) if self.stepped && self.shown > 1 => self.shown -= 1,
            Step::Go(-1) if self.at > 0 => self.turn(self.at - 1, true, pages),
            Step::First => self.turn(0, false, pages),
            Step::Last => self.turn(last, true, pages),
            Step::Laser => {
                self.laser = !self.laser;
                self.trail.clear();
            }
            Step::Stepped => {
                self.stepped = !self.stepped;
                self.turn(self.at, false, pages);
            }
            Step::Go(_) | Step::Stop => {}
        }
    }

    /// Titik merah dengan jejak pendek yang memudar.
    fn draw_laser(&mut self, ui: &Ui, now: f64) {
        let Some(p) = ui.input(|i| i.pointer.hover_pos()) else { return };
        if self.trail.last().is_none_or(|t| t.0 != p) {
            self.trail.push((p, now));
        }
        // Titik terakhir disimpan terus supaya jejak berikutnya mulai dari situ.
        let keep = self.trail.iter().position(|t| now - t.1 < TRAIL).unwrap_or(self.trail.len() - 1);
        self.trail.drain(..keep);
        let red = |a: f32| Color32::from_rgb(235, 38, 38).gamma_multiply(a);
        for w in self.trail.windows(2) {
            let age = (1.0 - (now - w[1].1) / TRAIL).clamp(0.0, 1.0) as f32;
            ui.painter().line_segment([w[0].0, w[1].0], (7.0 * age, red(0.5 * age)));
        }
        ui.painter().circle_filled(p, 12.0, red(0.25));
        ui.painter().circle_filled(p, 6.0, red(1.0));
        if self.trail.len() > 1 {
            ui.ctx().request_repaint();
        }
    }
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
    } else if pressed(&[Key::L]) {
        Some(Step::Laser)
    } else if pressed(&[Key::S]) {
        Some(Step::Stepped)
    } else {
        pressed(&[Key::End]).then_some(Step::Last)
    }
}

impl App {
    /// Mulai dari halaman yang lagi dibuka.
    pub fn start_show(&mut self, ctx: &Context, stepped: bool) {
        self.editor.finish_edit();
        let filled = |i: &usize| !self.editor.doc.pages[*i].elements.is_empty();
        let pages: Vec<usize> = (0..self.editor.doc.pages.len()).filter(filled).collect();
        if pages.is_empty() {
            return;
        }
        let at = pages.iter().position(|p| *p >= self.editor.page).unwrap_or(pages.len() - 1);
        let (was_fullscreen, moved) = ctx.input(|i| (i.viewport().fullscreen.unwrap_or(false), i.time));
        let mut show = Show {
            pages,
            at,
            scene: Scene::default(),
            stepped,
            steps: vec![],
            shown: 0,
            since: moved,
            laser: false,
            trail: vec![],
            links: vec![],
            was_fullscreen,
            moved,
        };
        show.turn(at, false, &self.editor.doc.pages);
        self.show = Some(show);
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
        let t = self.theme();
        let Some(show) = &mut self.show else { return };
        let area = ui.max_rect();
        let click = ui.interact(area, ui.scope_id().with("show"), Sense::click());
        let now = ctx.input(|i| i.time);
        let under = |p: Pos2| show.links.iter().rev().find(|l| l.0.contains(p)).map(|l| l.1.clone());
        let link = ctx.input(|i| i.pointer.latest_pos()).and_then(under);
        if let Some(l) = &link {
            click.clone().on_hover_text_at_pointer(link_name(l, &self.editor.doc.pages));
        }
        let mut next = step(&ctx);
        if click.clicked() {
            match &link {
                Some(Goto::Web(url)) => open_web(&ctx, url),
                // Halaman kosong nggak ikut ditampilkan, jadi nggak ada yang bisa dituju.
                Some(Goto::Page(n)) => {
                    if let Some(at) = show.pages.iter().position(|p| p == n) {
                        show.turn(at, false, &self.editor.doc.pages);
                        show.since = now - FADE;
                    }
                }
                None => next = next.or(Some(Step::Go(1))),
            }
        }
        let count = self.editor.doc.pages.len();
        match next {
            Some(Step::Stop) => return self.stop_show(&ctx),
            Some(ref s) => {
                let before = show.progress();
                show.go(s, &self.editor.doc.pages);
                // Yang memudar cuma isi baru, bukan saat mundur atau langsung lengkap.
                let forward = show.stepped && show.progress() > before && matches!(s, Step::Go(1));
                show.since = if forward { now } else { now - FADE };
            }
            None => {}
        }
        let page = &self.editor.doc.pages[show.pages[show.at]];
        show.scene.update(&ctx, &page.elements);
        self.textures.prepare(&ctx, &page.elements, &self.editor.doc.images);

        ui.painter().rect_filled(area, 0.0, t.paper);
        let ids: Vec<Id> = page.elements.iter().map(|e| e.id).collect();
        if let Some(b) = show.scene.bounds(&ids) {
            let room = area.shrink(area.size().min_elem() * 0.06);
            let zoom = (room.width() / b.width()).min(room.height() / b.height()).min(4.0);
            let view = View { pan: area.center() - b.center() * zoom, zoom };
            let fresh = ((now - show.since) / FADE).clamp(0.0, 1.0) as f32;
            let fresh = if show.stepped { fresh } else { 1.0 };
            let mut soft = ui.painter().clone();
            soft.multiply_opacity(fresh);
            let order: HashMap<Id, usize> =
                show.steps.iter().enumerate().flat_map(|(i, s)| s.iter().map(move |id| (*id, i))).collect();
            show.links.clear();
            for c in page.elements.iter().filter_map(|e| show.scene.get(e.id)) {
                let painter = match order.get(&c.elem.id).map_or(0, |i| i + 1) {
                    i if i > show.shown => continue,
                    i if i == show.shown => &soft,
                    _ => ui.painter(),
                };
                if let Some(l) = c.elem.link.as_ref().filter(|l| l.usable(count)) {
                    show.links.push((view.rect(c.bounds), l.clone()));
                }
                paint(painter, c, view, t.dark, t.paper, None, &self.textures);
            }
            if fresh < 1.0 {
                ctx.request_repaint();
            }
        }

        let moving = ctx.input(|i| i.pointer.delta() != egui::Vec2::ZERO) || next.is_some();
        if moving {
            show.moved = now;
        }
        let rest = IDLE - (now - show.moved);
        if rest > 0.0 {
            let keys = tr("S: step by step    L: laser    Esc: exit");
            let text = format!("{} / {}    {keys}", show.at + 1, show.pages.len());
            let at = area.right_bottom() - egui::vec2(20.0, 16.0);
            ui.painter().text(at, Align2::RIGHT_BOTTOM, text, FontId::proportional(14.0), t.muted);
            ctx.request_repaint_after_secs(rest as f32 + 0.05);
        }
        if show.laser {
            show.draw_laser(ui, now);
        }
        if link.is_some() && !show.laser {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        } else if show.laser || rest <= 0.0 {
            ctx.set_cursor_icon(CursorIcon::None);
        }
    }
}
