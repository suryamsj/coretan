//! Sidebar kiri: katalog shape per kategori, komponen simulasi, dan logo teknologi.
use crate::app::App;
use crate::domain::brand::{BRANDS, Brand, BrandGroup};
use crate::domain::sim::Role;
use crate::domain::{Category, Element, ShapeKind};
use crate::editor::Tool;
use crate::lang::{indonesian, tr, trf};
use crate::render::logo_color;
use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::widgets::{IconButton, name, row, text_choices};
use egui::{
    Button, CollapsingHeader, Popup, PopupCloseBehavior, Rect, Response, RichText, ScrollArea, TextEdit, Ui,
    Vec2, vec2,
};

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

/// Isi laci yang lagi dibuka.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Drawer {
    #[default]
    Shapes,
    Tech,
}

/// Cocok dengan nama shape atau nama kategorinya, lalu komponen dan logo.
fn search(text: &str) -> Vec<Tool> {
    let text = text.trim().to_lowercase();
    // Nama Inggrisnya tetap ketemu walau tampilannya Indonesia, dan sebaliknya.
    let hit = |s: &str| [s, indonesian(s)].iter().any(|s| s.to_lowercase().contains(&text));
    let found = |k: &&ShapeKind| k.category().is_some_and(|c| hit(k.label()) || hit(c.label()));
    let shapes = ShapeKind::ALL.iter().filter(found).map(|k| Tool::Shape(*k));
    shapes.chain(find_logos(&text).map(|b| Tool::Logo(b.id))).collect()
}

fn find_logos(text: &str) -> impl Iterator<Item = &'static Brand> {
    let text = text.trim().to_lowercase();
    BRANDS.iter().filter(move |b| b.matches(&text))
}

fn section(ui: &mut Ui, title: &str, t: &Theme, add: impl FnOnce(&mut Ui)) {
    let text = RichText::new(tr(title)).size(12.0).color(t.muted);
    CollapsingHeader::new(text).id_salt(title).default_open(true).show_unindented(ui, add);
}

impl App {
    pub fn palette(&mut self, ui: &mut Ui, t: &Theme) {
        let field = TextEdit::singleline(&mut self.panels.search).hint_text(tr("Find a shape or logo"));
        let r = ui.add(field.margin(vec2(10.0, 7.0)).desired_width(f32::INFINITY));
        name(ui, r.id, "Find a shape or logo");
        let searching = !self.panels.search.trim().is_empty();
        if !searching {
            let drawers = [(Drawer::Shapes, tr("Shapes")), (Drawer::Tech, tr("Tech"))];
            if let Some(d) = text_choices(ui, &drawers, Some(self.panels.drawer), t) {
                self.panels.drawer = d;
            }
        }
        ui.add_space(2.0);

        // Tiap laci mengingat posisi gulirnya sendiri.
        let id = (self.panels.drawer == Drawer::Tech, searching);
        ScrollArea::vertical().id_salt(id).auto_shrink(false).show(ui, |ui| {
            if searching {
                let found = search(&self.panels.search);
                if found.is_empty() {
                    ui.label(RichText::new(tr("Nothing with that name.")).size(12.0).color(t.muted));
                }
                self.stamp_grid(ui, &found, t);
            } else if self.panels.drawer == Drawer::Shapes {
                for c in Category::ALL {
                    let shapes: Vec<_> = ShapeKind::in_category(*c).map(Tool::Shape).collect();
                    section(ui, c.label(), t, |ui| self.stamp_grid(ui, &shapes, t));
                }
            } else {
                let parts: Vec<_> = Role::ALL.iter().map(|r| Tool::Part(*r)).collect();
                section(ui, "Parts to simulate", t, |ui| self.stamp_grid(ui, &parts, t));
                for g in BrandGroup::ALL {
                    let logos: Vec<_> =
                        BRANDS.iter().filter(|b| b.group == *g).map(|b| Tool::Logo(b.id)).collect();
                    section(ui, g.label(), t, |ui| self.stamp_grid(ui, &logos, t));
                }
            }
            ui.add_space(6.0);
            ui.label(
                RichText::new(tr("Drag onto the canvas, or click one and draw.")).size(12.0).color(t.muted),
            );
        });
    }

    /// Jumlah kolomnya mengikuti lebar sidebar.
    fn stamp_grid(&mut self, ui: &mut Ui, tools: &[Tool], t: &Theme) {
        grid(ui, tools, |ui, tool| self.stamp_button(ui, *tool, t, Vec2::splat(CELL)));
    }

    pub fn stamp_button(&mut self, ui: &mut Ui, tool: Tool, t: &Theme, size: Vec2) {
        let on = self.editor.tool == tool;
        let r = match tool {
            Tool::Shape(k) => {
                let b = IconButton::new(Icon::Shape(k), k.label()).key(key_for(k)).on(on);
                b.size(size).show(ui, t)
            }
            Tool::Part(role) => {
                IconButton::new(Icon::Shape(role.shape()), role.label()).on(on).size(size).show(ui, t)
            }
            Tool::Logo(id) => match Brand::find(id) {
                Some(b) => self.logo_button(ui, b, on, t),
                None => return,
            },
            _ => return,
        };
        if r.clicked() {
            self.editor.tool = if on { Tool::Select } else { tool };
        }
        if r.drag_started() {
            self.canvas.palette_drag = Some(tool);
        }
    }

    fn logo_button(&mut self, ui: &mut Ui, b: &Brand, on: bool, t: &Theme) -> Response {
        let size = Vec2::splat(CELL);
        let place = Rect::from_min_size(ui.cursor().min, size);
        let mut button = IconButton::new(Icon::Shapes, b.title).on(on).size(size).verbatim();
        // Yang belum kelihatan belum dimuat; katalognya ratusan.
        if ui.is_rect_visible(place)
            && let Some(texture) = self.textures.logo_at(ui.ctx(), b, 24.0 * ui.pixels_per_point())
        {
            button = button.logo(texture.id(), logo_color(b.color, t.dark));
        }
        button.show(ui, t)
    }

    /// Baris logo di panel gaya: logo sekarang, saran dari namanya, dan pemilihnya.
    pub fn logo_row(&mut self, ui: &mut Ui, e: &Element, t: &Theme) {
        let now = e.logo();
        let mut picked: Option<Option<&Brand>> = None;
        row(ui, "Logo", t, |ui| {
            let text = now.map_or(tr("Choose..."), |b| b.title);
            let open = ui.add_sized(vec2(ui.available_width(), 28.0), Button::new(text));
            name(ui, open.id, "Logo");
            let popup = Popup::menu(&open).close_behavior(PopupCloseBehavior::CloseOnClickOutside);
            popup.show(|ui| {
                ui.set_width((CELL + GAP) * 6.0);
                let field = TextEdit::singleline(&mut self.panels.logo_search).hint_text(tr("Find a logo"));
                let r = ui.add(field.margin(vec2(10.0, 7.0)).desired_width(f32::INFINITY));
                name(ui, r.id, "Find a logo");
                if now.is_some() && ui.button(tr("Remove logo")).clicked() {
                    picked = Some(None);
                }
                let found: Vec<_> = find_logos(&self.panels.logo_search).collect();
                ScrollArea::vertical().max_height(260.0).auto_shrink([false, true]).show(ui, |ui| {
                    if found.is_empty() {
                        ui.label(RichText::new(tr("Nothing with that name.")).size(12.0).color(t.muted));
                    }
                    grid(ui, &found, |ui, b| {
                        let on = now.is_some_and(|n| n.id == b.id);
                        if self.logo_button(ui, b, on, t).clicked() {
                            picked = Some(Some(b));
                        }
                    });
                });
                if picked.is_some() {
                    ui.close();
                }
            });
            if let Some(b) = Brand::named_in(e.title()).filter(|_| now.is_none())
                && ui.button(trf("Use the {} logo", &[&b.title])).clicked()
            {
                picked = Some(Some(b));
            }
        });
        if let Some(b) = picked {
            self.editor.set_logo(e.id, b);
        }
    }
}

fn grid<T>(ui: &mut Ui, items: &[T], mut add: impl FnMut(&mut Ui, &T)) {
    let columns = (((ui.available_width() + GAP) / (CELL + GAP)) as usize).max(1);
    ui.spacing_mut().item_spacing = vec2(GAP, GAP);
    for row in items.chunks(columns) {
        ui.horizontal(|ui| row.iter().for_each(|i| add(ui, i)));
    }
}
