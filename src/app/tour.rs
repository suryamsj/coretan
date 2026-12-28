//! Sambutan saat pertama kali dibuka, dilanjutkan tur yang menyorot bagian aplikasi satu per satu.
use super::App;
use super::dialogs::Dialog;
use super::preview::Preview;
use crate::command::Command;
use crate::domain::Style;
use crate::formats::text;
use crate::lang::{Lang, tr, trf};
use crate::ui::app_icon;
use crate::ui::theme::Theme;
use crate::ui::widgets::text_choices;
use egui::{
    Align, Align2, Area, Button, Color32, ColorImage, Context, Frame, Id, Key, Layout, Modifiers, Order,
    Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2,
};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Welcome,
    Tools,
    Shapes,
    Connect,
    Corner,
    Pages,
    Ready,
}

const STEPS: [Step; 7] =
    [Step::Welcome, Step::Tools, Step::Shapes, Step::Connect, Step::Corner, Step::Pages, Step::Ready];

impl Step {
    /// Panel yang disorot; `None` = kartunya di tengah.
    fn target(self) -> Option<&'static str> {
        match self {
            Step::Tools => Some("rail"),
            Step::Shapes => Some("palette"),
            Step::Corner => Some("topbar"),
            Step::Pages => Some("pages"),
            Step::Welcome | Step::Connect | Step::Ready => None,
        }
    }
}

pub struct Tour {
    at: usize,
    /// Tombol utamanya perlu diberi fokus, supaya Enter langsung melanjutkan.
    focus: bool,
    /// Laci bentuk dibuka sebentar untuk ditunjukkan, lalu dikembalikan seperti semula.
    drawer: bool,
    icon: Option<TextureHandle>,
    sample: Option<Preview>,
}

enum Go {
    To(usize),
    End(Option<Command>),
}

const WIDTH: f32 = 330.0;
const GAP: f32 = 14.0;

fn key(ctx: &Context, c: Command) -> String {
    c.shortcut().map(|s| ctx.format_shortcut(&s)).unwrap_or_default()
}

/// Gambar kecil untuk langkah menyambung shape.
fn sample(ctx: &Context) -> Option<Preview> {
    let (idea, good, done) = (tr("Idea"), tr("Good?"), tr("Done"));
    let source = format!("flowchart LR\nA([{idea}]) --> B{{{good}}}\nB --> C[{done}]");
    let read = text::read(&source)?.ok()?;
    Some(Preview::new(ctx, read.elements(&Style::default())))
}

fn icon(ctx: &Context) -> Option<TextureHandle> {
    let p = app_icon::render(192)?;
    let image = ColorImage::from_rgba_premultiplied([192, 192], p.data());
    Some(ctx.load_texture("tour-icon", image, Default::default()))
}

/// Di samping panel yang tinggi, di bawah atau di atas panel yang lebar.
fn beside(hole: Rect, screen: Rect) -> (Pos2, Align2) {
    let x = hole.min.x.clamp(screen.min.x + GAP, screen.max.x - WIDTH - 60.0);
    if hole.height() > hole.width() {
        (pos2(hole.max.x + GAP, hole.center().y), Align2::LEFT_CENTER)
    } else if hole.center().y < screen.center().y {
        (pos2(hole.max.x, hole.max.y + GAP), Align2::RIGHT_TOP)
    } else {
        (pos2(x, hole.min.y - GAP), Align2::LEFT_BOTTOM)
    }
}

/// Gelapkan semuanya kecuali `hole`, dan tahan semua klik ke baliknya.
fn backdrop(ctx: &Context, hole: Option<Rect>, t: &Theme) {
    let screen = ctx.content_rect();
    Area::new(Id::unique("tour-back")).order(Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        ui.allocate_rect(screen, Sense::click_and_drag());
        let p = ui.painter();
        let shade = Color32::from_black_alpha(if t.dark { 150 } else { 105 });
        let Some(h) = hole else {
            p.rect_filled(screen, 0.0, shade);
            return;
        };
        let parts = [
            Rect::from_min_max(screen.min, pos2(screen.max.x, h.min.y)),
            Rect::from_min_max(pos2(screen.min.x, h.max.y), screen.max),
            Rect::from_min_max(pos2(screen.min.x, h.min.y), h.left_bottom()),
            Rect::from_min_max(h.right_top(), pos2(screen.max.x, h.max.y)),
        ];
        for r in parts {
            p.rect_filled(r, 0.0, shade);
        }
        p.rect_stroke(h, 4.0, Stroke::new(2.0, t.accent), StrokeKind::Outside);
    });
}

fn title(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).size(17.0).strong());
    ui.add_space(2.0);
}

fn main_button(ui: &mut Ui, s: &str, t: &Theme) -> egui::Response {
    let b = Button::new(RichText::new(s).color(t.paper)).fill(t.accent);
    ui.add(b.min_size(vec2(0.0, 30.0)))
}

impl App {
    /// Cuma sekali, dan nggak kalau ada pekerjaan yang baru dipulihkan.
    pub fn welcome(&mut self) {
        if !self.prefs.toured && self.editor.elems().is_empty() && self.session.path.is_none() {
            self.start_tour();
        }
    }

    pub fn start_tour(&mut self) {
        self.editor.finish_edit();
        self.dialog = Some(Dialog::Tour(Tour {
            at: 0,
            focus: true,
            drawer: self.prefs.left,
            icon: None,
            sample: None,
        }));
    }

    /// Ditutup dari luar, misalnya karena ada file yang dibuka. Turnya masih akan ditawarkan lagi.
    pub fn close_tour(&mut self) {
        if let Some(Dialog::Tour(tour)) = &self.dialog {
            self.prefs.left = tour.drawer;
            self.dialog = None;
        }
    }

    pub fn tour(&mut self, ctx: &Context, t: &Theme, mut tour: Tour) {
        let step = STEPS[tour.at];
        let area = step.target().and_then(|id| ctx.memory(|m| m.area_rect(Id::unique(id))));
        let hole = area.map(|r| r.expand(5.0));
        backdrop(ctx, hole, t);

        let mut go = None;
        let pressed = |k| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        if pressed(Key::Escape) {
            go = Some(Go::End(None));
        } else if pressed(Key::ArrowRight) && tour.at + 1 < STEPS.len() {
            go = Some(Go::To(tour.at + 1));
        } else if pressed(Key::ArrowLeft) && tour.at > 0 {
            go = Some(Go::To(tour.at - 1));
        }

        // Tombol panah juga memindahkan fokus, bisa sampai ke tombol di balik tur.
        let arrows = [Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown];
        let focus = tour.focus || ctx.memory(|m| m.focused().is_none());
        tour.focus = go.is_some() || arrows.iter().any(|k| ctx.input(|i| i.key_pressed(*k)));

        let screen = ctx.content_rect();
        let (at, pivot) = hole.map_or((screen.center(), Align2::CENTER_CENTER), |h| beside(h, screen));
        // Tiap langkah punya area sendiri, jadi ukurannya nggak terbawa dari langkah sebelumnya.
        let card = Area::new(Id::unique("tour").with(tour.at)).order(Order::Tooltip).pivot(pivot);
        card.fixed_pos(at).show(ctx, |ui| {
            Frame::popup(&ctx.global_style()).inner_margin(18).show(ui, |ui| {
                ui.set_width(WIDTH);
                match step {
                    Step::Welcome => self.welcome_card(ui, &mut tour, t),
                    Step::Connect => connect_card(ui, &mut tour, self.prefs.dark, t),
                    Step::Ready => {
                        if let Some(c) = ready_card(ui) {
                            go = Some(Go::End(Some(c)));
                        }
                    }
                    _ => panel_card(ui, step),
                }
                ui.add_space(12.0);
                go = buttons(ui, tour.at, focus, t).or(go.take());
            });
        });

        match go {
            Some(Go::End(c)) => {
                self.prefs.left = tour.drawer;
                self.prefs.toured = true;
                // Tombol yang barusan diklik masih pegang fokus, dan itu menahan perintah lain.
                if let Some(id) = ctx.memory(|m| m.focused()) {
                    ctx.memory_mut(|m| m.surrender_focus(id));
                }
                if let Some(c) = c {
                    self.queue.push(c);
                    ctx.request_repaint();
                }
                return;
            }
            Some(Go::To(n)) => {
                tour.at = n;
                tour.focus = true;
                self.prefs.left = tour.drawer || STEPS[n] == Step::Shapes;
                ctx.request_repaint();
            }
            None => {}
        }
        self.dialog = Some(Dialog::Tour(tour));
    }

    fn welcome_card(&mut self, ui: &mut Ui, tour: &mut Tour, t: &Theme) {
        let icon = tour.icon.take().or_else(|| icon(ui.ctx()));
        ui.vertical_centered(|ui| {
            if let Some(i) = &icon {
                ui.image((i.id(), Vec2::splat(72.0)));
            }
            ui.add_space(6.0);
            title(ui, tr("Welcome to Coretan"));
            ui.label(tr("Draw diagrams for class, reports, and work. Let's take a one-minute look around."));
        });
        tour.icon = icon;
        ui.add_space(12.0);
        let langs =
            [(Lang::English, Command::English.label()), (Lang::Indonesian, Command::Indonesian.label())];
        if let Some(l) = text_choices(ui, &langs, Some(self.prefs.lang), t) {
            self.set_lang(l);
        }
    }
}

fn panel_card(ui: &mut Ui, step: Step) {
    let ctx = ui.ctx().clone();
    let (head, body) = match step {
        Step::Tools => (
            tr("Your tools"),
            tr("Pick a shape, then drag on the canvas to draw it. Double-click a shape to write in it.")
                .to_owned(),
        ),
        Step::Shapes => (
            tr("Every shape is in here"),
            trf(
                "Flowchart, BPMN, tables, and technology logos. Drag one onto the canvas. {} opens and closes this drawer.",
                &[&key(&ctx, Command::LeftSidebar)],
            ),
        ),
        Step::Corner => (
            tr("Looks, slides, and settings"),
            tr("Switch between neat and hand-drawn, or present your pages as slides. Settings for whatever you select show up right below.")
                .to_owned(),
        ),
        _ => (
            tr("Pages, all in one file"),
            trf(
                "Add as many pages as you need. Save with {}. Unsaved work is backed up and comes back if the app closes by accident.",
                &[&key(&ctx, Command::Save)],
            ),
        ),
    };
    title(ui, head);
    ui.label(body);
}

fn connect_card(ui: &mut Ui, tour: &mut Tour, dark: bool, t: &Theme) {
    title(ui, tr("Connect your shapes"));
    let shown = tour.sample.take().or_else(|| sample(ui.ctx()));
    let (r, _) = ui.allocate_exact_size(vec2(WIDTH, 96.0), Sense::hover());
    ui.painter().rect_filled(r, 8.0, t.paper);
    if let Some(p) = &shown {
        p.show(ui, r.shrink(12.0), dark, t.paper);
    }
    tour.sample = shown;
    ui.add_space(6.0);
    ui.label(tr("Select a shape and drag the small arrow at its side. Or press Tab to add the next shape, already connected."));
}

fn ready_card(ui: &mut Ui) -> Option<Command> {
    title(ui, tr("You're ready"));
    ui.label(tr(
        "Start from a template, turn text into a diagram, or just draw. This tour stays in the Help menu.",
    ));
    ui.add_space(8.0);
    let wide = |ui: &mut Ui, s: &str| ui.add_sized(vec2(WIDTH, 32.0), Button::new(s)).clicked();
    let templates = wide(ui, tr("Browse templates")).then_some(Command::Templates);
    templates.or(wide(ui, tr("Diagram from text")).then_some(Command::FromText))
}

/// Titik kemajuan di kiri, tombol di kanan.
fn buttons(ui: &mut Ui, at: usize, focus: bool, t: &Theme) -> Option<Go> {
    let last = at + 1 == STEPS.len();
    let mut go = None;
    ui.horizontal(|ui| {
        if at == 0 {
            go = ui.button(tr("Skip")).clicked().then_some(Go::End(None));
        } else {
            let (r, _) = ui.allocate_exact_size(vec2((STEPS.len() - 1) as f32 * 11.0, 30.0), Sense::hover());
            for i in 1..STEPS.len() {
                let c = pos2(r.min.x + (i as f32 - 0.5) * 11.0, r.center().y);
                ui.painter().circle_filled(c, 3.0, if i == at { t.accent } else { t.line });
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let label = match at {
                0 => tr("Show me around"),
                _ if last => tr("Start drawing"),
                _ => tr("Next"),
            };
            let r = main_button(ui, label, t);
            if focus {
                r.request_focus();
            }
            if r.clicked() {
                go = Some(if last { Go::End(None) } else { Go::To(at + 1) });
            }
            if at > 0 && ui.button(tr("Back")).clicked() {
                go = Some(Go::To(at - 1));
            }
            if at > 0 && !last && ui.button(tr("Skip")).clicked() {
                go = Some(Go::End(None));
            }
        });
    });
    go
}
