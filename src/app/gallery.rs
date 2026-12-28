//! Dialog pilih template.
use super::App;
use super::dialogs::{Dialog, modal};
use super::preview::Preview;
use crate::templates::{self, Topic};
use crate::ui::theme::Theme;
use egui::{
    Align2, Context, FontId, Rect, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, Ui, WidgetInfo,
    vec2,
};

pub struct Gallery(Vec<Preview>);

const CARD: egui::Vec2 = vec2(210.0, 150.0);
const NAME: f32 = 28.0;

impl App {
    pub fn open_gallery(&mut self, ctx: &Context) {
        let look = &self.editor.style;
        let previews = templates::ALL.iter().map(|t| Preview::new(ctx, (t.build)(look))).collect();
        self.dialog = Some(Dialog::Templates(Gallery(previews)));
    }

    pub fn gallery(&mut self, ctx: &Context, t: &Theme, g: Gallery) {
        let mut picked = None;
        let dark = self.prefs.dark;
        let r = modal(ctx, "templates", |ui| {
            let screen = ctx.content_rect();
            // Tiga kolom, atau dua kalau jendelanya sempit.
            let columns = if screen.width() > 760.0 { 3 } else { 2 };
            ui.set_width(columns as f32 * (CARD.x + 12.0));
            ui.label(RichText::new("Start from a template").size(16.0).strong());
            ui.label("It goes on this page if it's empty, or on a new page.");
            let tall = (screen.height() - 190.0).max(200.0);
            ScrollArea::vertical()
                .auto_shrink([false, true])
                .min_scrolled_height(tall)
                .max_height(tall)
                .show(ui, |ui| {
                    for topic in Topic::ALL {
                        ui.add_space(10.0);
                        ui.label(RichText::new(topic.label()).color(t.muted));
                        let of_topic: Vec<usize> =
                            (0..templates::ALL.len()).filter(|i| templates::ALL[*i].topic == topic).collect();
                        for row in of_topic.chunks(columns) {
                            ui.horizontal(|ui| {
                                for i in row {
                                    if card(ui, t, templates::ALL[*i].name, &g.0[*i], dark) {
                                        picked = Some(*i);
                                    }
                                }
                            });
                        }
                    }
                });
            ui.add_space(10.0);
            ui.button("Cancel").clicked()
        });
        if let Some(i) = picked {
            self.use_template(i, &g.0[i]);
        } else if !(r.inner || r.should_close()) {
            self.dialog = Some(Dialog::Templates(g));
        }
    }

    fn use_template(&mut self, i: usize, preview: &Preview) {
        let ed = &mut self.editor;
        if !ed.elems().is_empty() {
            ed.add_page();
        }
        // Nama yang sudah diganti orangnya jangan ditimpa.
        let taken = |name: &str| ed.doc.pages.iter().any(|p| p.name == name);
        let base = templates::ALL[i].name;
        let name = (2..).map(|n| format!("{base} {n}")).find(|n| !taken(n)).filter(|_| taken(base));
        let page = &mut ed.doc.pages[ed.page];
        if page.name.starts_with("Page ") {
            page.name = name.unwrap_or(base.into());
        }
        ed.paste_at(&preview.elems, egui::Pos2::ZERO);
        ed.selection.clear();
        ed.fit_next = true;
    }
}

fn card(ui: &mut Ui, t: &Theme, name: &str, preview: &Preview, dark: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(CARD, Sense::click());
    let hot = resp.hovered() || resp.has_focus();
    let line = if hot { Stroke::new(1.5, t.accent) } else { Stroke::new(1.0, t.line) };
    ui.painter().rect(r, 8.0, t.paper, line, StrokeKind::Inside);
    let picture = Rect::from_min_max(r.min, r.max - vec2(0.0, NAME)).shrink(12.0);
    preview.show(ui, picture, dark, t.paper);
    let at = r.center_bottom() - vec2(0.0, NAME / 2.0 + 2.0);
    ui.painter().text(at, Align2::CENTER_CENTER, name, FontId::proportional(13.5), t.text);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    resp.clicked()
}
