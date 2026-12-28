//! Dialog teks jadi diagram, dengan pratinjau langsung.
use super::App;
use super::dialogs::{Dialog, modal};
use super::preview::Preview;
use crate::domain::Style;
use crate::formats::text::{self, Parsed};
use crate::ui::theme::Theme;
use crate::ui::widgets::name;
use egui::{Button, Context, FontId, Rect, RichText, ScrollArea, Sense, StrokeKind, TextEdit, Ui, vec2};

const EXAMPLES: &[(&str, &str)] = &[
    (
        "Flowchart",
        "flowchart TD\n    A([Start]) --> B{Logged in?}\n    B -->|Yes| C[Dashboard]\n    B -->|No| D[Login page]\n    D --> B\n",
    ),
    (
        "Tables",
        "CREATE TABLE customers (\n  id INT PRIMARY KEY,\n  name VARCHAR(100)\n);\n\nCREATE TABLE orders (\n  id INT PRIMARY KEY,\n  customer_id INT REFERENCES customers(id),\n  total DECIMAL(10,2)\n);\n",
    ),
    (
        "Mind map",
        "mindmap\n  root((Launch))\n    Product\n      Pricing\n      Demo\n    Marketing\n      Website\n      Events\n",
    ),
    (
        "States",
        "stateDiagram-v2\n    [*] --> Draft\n    Draft --> Review : submit\n    Review --> Draft : reject\n    Review --> Published : approve\n    Published --> [*]\n",
    ),
];

enum Outcome {
    Empty,
    Bad(String),
    Good { summary: String, preview: Preview },
}

pub struct TextBox {
    text: String,
    outcome: Outcome,
}

fn count(n: usize, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

pub fn summary(p: &Parsed) -> String {
    let d = &p.diagram;
    format!("{}, {}, {}", p.kind, count(d.nodes.len(), "shape"), count(d.links.len(), "connector"))
}

fn read(ctx: &Context, s: &str, look: &Style) -> Outcome {
    if s.trim().is_empty() {
        return Outcome::Empty;
    }
    match text::read(s) {
        Some(Ok(p)) => {
            let summary = format!("Found a {}.", summary(&p)).replace("a ER", "an ER");
            Outcome::Good { summary, preview: Preview::new(ctx, p.diagram.elements(look)) }
        }
        Some(Err(e)) => Outcome::Bad(e),
        None => {
            Outcome::Bad("Start with flowchart, stateDiagram, erDiagram, mindmap, or CREATE TABLE.".into())
        }
    }
}

impl App {
    pub fn open_text_box(&mut self) {
        self.dialog = Some(Dialog::FromText(TextBox { text: String::new(), outcome: Outcome::Empty }));
    }

    pub fn text_box(&mut self, ctx: &Context, t: &Theme, mut b: TextBox) {
        let (mut insert, dark) = (false, self.prefs.dark);
        let look = self.editor.style.clone();
        let r = modal(ctx, "from-text", |ui| {
            let screen = ctx.content_rect().size();
            let size = vec2((screen.x - 120.0).min(900.0), (screen.y - 260.0).clamp(180.0, 420.0));
            ui.set_width(size.x);
            ui.label(RichText::new("Diagram from text").size(16.0).strong());
            ui.label("Paste Mermaid or SQL. Everything stays editable after you insert it.");
            ui.add_space(4.0);
            let mut changed = false;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Examples").color(t.muted));
                for (label, example) in EXAMPLES {
                    if ui.button(*label).clicked() {
                        b.text = (*example).to_owned();
                        changed = true;
                    }
                }
            });
            ui.add_space(4.0);
            ui.horizontal_top(|ui| {
                changed |= source(ui, &mut b.text, vec2(size.x * 0.42, size.y));
                let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.y), Sense::hover());
                ui.painter().rect(area, 6.0, t.paper, egui::Stroke::new(1.0, t.line), StrokeKind::Inside);
                if let Outcome::Good { preview, .. } = &b.outcome {
                    preview.show(ui, area.shrink(16.0), dark, t.paper);
                }
            });
            if changed {
                b.outcome = read(ctx, &b.text, &look);
            }
            ui.add_space(4.0);
            match &b.outcome {
                Outcome::Empty => {
                    ui.label(RichText::new("The preview shows up here as you type.").color(t.muted))
                }
                Outcome::Bad(e) => ui.label(RichText::new(e).color(t.guide)),
                Outcome::Good { summary, .. } => ui.label(summary),
            };
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let ready = matches!(b.outcome, Outcome::Good { .. });
                let button = Button::new(RichText::new("Insert").color(t.paper)).fill(t.accent);
                insert = ui.add_enabled(ready, button).clicked();
                ui.button("Cancel").clicked()
            })
            .inner
        });
        match b.outcome {
            Outcome::Good { preview, .. } if insert => self.insert_diagram(&preview.elems),
            _ if r.inner || r.should_close() => {}
            _ => self.dialog = Some(Dialog::FromText(b)),
        }
    }

    /// Taruh di tengah layar, atau di kanan isi halaman kalau di situ bakal bertumpuk.
    pub fn insert_diagram(&mut self, elems: &[crate::domain::Element]) {
        let ed = &mut self.editor;
        let area = |elems: &[crate::domain::Element]| {
            elems.iter().filter_map(|e| e.shape()).fold(Rect::NOTHING, |a, s| a.union(s.1))
        };
        let all: Vec<_> = ed.elems().iter().map(|e| e.id).collect();
        let used = ed.scene.bounds(&all);
        let size = area(elems).size();
        let mut center = ed.view().to_world(ed.viewport.center());
        if let Some(used) = used.filter(|u| u.intersects(Rect::from_center_size(center, size))) {
            center = used.right_center() + vec2(80.0 + size.x / 2.0, 0.0);
        }
        ed.fit_next = true;
        ed.paste_at(elems, center);
    }
}

fn source(ui: &mut Ui, text: &mut String, size: egui::Vec2) -> bool {
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(area.min, size)));
    ScrollArea::both()
        .auto_shrink(false)
        .show(&mut inner, |ui| {
            let r = ui.add_sized(
                ui.available_size(),
                TextEdit::multiline(text)
                    .font(FontId::monospace(13.0))
                    .desired_width(f32::INFINITY)
                    .code_editor(),
            );
            name(ui, r.id, "Diagram text");
            if text.is_empty() && ui.memory(|m| m.focused().is_none()) {
                r.request_focus();
            }
            r.changed()
        })
        .inner
}
