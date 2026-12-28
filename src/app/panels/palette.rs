//! Sidebar kiri: katalog shape per kategori.
use crate::app::App;
use crate::domain::{Category, ShapeKind};
use crate::editor::Tool;
use crate::lang::{indonesian, tr};
use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::widgets::{IconButton, name};
use egui::{CollapsingHeader, RichText, ScrollArea, TextEdit, Ui, Vec2, vec2};

const CELL: f32 = 42.0;
const GAP: f32 = 3.0;

fn key_for(k: ShapeKind) -> &'static str {
    match k {
        ShapeKind::Rounded => "R",
        ShapeKind::Ellipse => "O",
        ShapeKind::Diamond => "D",
        _ => "",
    }
}

/// Cocok dengan nama shape atau nama kategorinya.
fn search(text: &str) -> Vec<ShapeKind> {
    let text = text.trim().to_lowercase();
    // Nama Inggrisnya tetap ketemu walau tampilannya Indonesia, dan sebaliknya.
    let hit = |s: &str| [s, indonesian(s)].iter().any(|s| s.to_lowercase().contains(&text));
    let found = |k: &ShapeKind| k.category().is_some_and(|c| hit(k.label()) || hit(c.label()));
    ShapeKind::ALL.iter().copied().filter(found).collect()
}

impl App {
    pub fn palette(&mut self, ui: &mut Ui, t: &Theme) {
        let field = TextEdit::singleline(&mut self.panels.search).hint_text(tr("Find a shape"));
        let r = ui.add(field.margin(vec2(10.0, 7.0)).desired_width(f32::INFINITY));
        name(ui, r.id, "Find a shape");
        ui.add_space(2.0);

        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if self.panels.search.trim().is_empty() {
                for c in Category::ALL {
                    let title = RichText::new(tr(c.label())).size(12.0).color(t.muted);
                    CollapsingHeader::new(title).id_salt(c.label()).default_open(true).show_unindented(
                        ui,
                        |ui| {
                            let shapes: Vec<_> = ShapeKind::in_category(*c).collect();
                            self.shape_grid(ui, &shapes, t);
                        },
                    );
                }
            } else {
                let found = search(&self.panels.search);
                if found.is_empty() {
                    ui.label(RichText::new(tr("No shape with that name.")).size(12.0).color(t.muted));
                }
                self.shape_grid(ui, &found, t);
            }
            ui.add_space(6.0);
            ui.label(
                RichText::new(tr("Drag onto the canvas, or click one and draw.")).size(12.0).color(t.muted),
            );
        });
    }

    /// Jumlah kolomnya mengikuti lebar sidebar.
    fn shape_grid(&mut self, ui: &mut Ui, shapes: &[ShapeKind], t: &Theme) {
        let columns = (((ui.available_width() + GAP) / (CELL + GAP)) as usize).max(1);
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        for row in shapes.chunks(columns) {
            ui.horizontal(|ui| row.iter().for_each(|k| self.shape_button(ui, *k, t, Vec2::splat(CELL))));
        }
    }

    pub fn shape_button(&mut self, ui: &mut Ui, k: ShapeKind, t: &Theme, size: Vec2) {
        let tool = Tool::Shape(k);
        let on = self.editor.tool == tool;
        let button = IconButton::new(Icon::Shape(k), k.label()).key(key_for(k)).on(on);
        let r = button.size(size).show(ui, t);
        if r.clicked() {
            self.editor.tool = if on { Tool::Select } else { tool };
        }
        if r.drag_started() {
            self.canvas.palette_drag = Some(k);
        }
    }
}
