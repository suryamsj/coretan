//! Tema, toolbar, palet shape, inspector, dan dialog.
use crate::app::{App, Pending, Tool};
use crate::geom;
use crate::model::*;
use crate::scene::themed;
use egui::{
    Align2, Button, Color32, Context, CornerRadius, FontId, Frame, Margin, Painter, Pos2, Rect, Response,
    RichText, Sense, Shape, Slider, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};

#[derive(Clone, Copy)]
pub struct Theme {
    pub paper: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub guide: Color32,
    pub dots: Color32,
}

pub fn theme(dark: bool) -> Theme {
    let c = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let [paper, panel, raised, line, text, muted, accent, guide, dots] = if dark {
        [0x16181D, 0x1E2127, 0x2A2E36, 0x333842, 0xE4E6EB, 0x979EAC, 0x8DA2FF, 0xFF7AA8, 0x2C3038]
    } else {
        [0xFFFFFF, 0xF4F5F7, 0xE6E9EF, 0xDDE1E8, 0x23262D, 0x666D7A, 0x2F4BD8, 0xE0357A, 0xDADEE6]
    }
    .map(c);
    Theme { paper, panel, raised, line, text, muted, accent, guide, dots }
}

pub fn apply_theme(ctx: &Context, dark: bool) {
    let t = theme(dark);
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        *v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = t.panel;
        v.window_fill = t.panel;
        v.window_stroke = Stroke::new(1.0, t.line);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(8);
        v.extreme_bg_color = t.paper;
        v.selection.bg_fill = t.accent.gamma_multiply(if dark { 0.35 } else { 0.2 });
        v.selection.stroke = Stroke::new(1.0, t.accent);
        let w = &mut v.widgets;
        for (x, bg) in [
            (&mut w.noninteractive, t.panel),
            (&mut w.inactive, t.raised),
            (&mut w.hovered, t.line),
            (&mut w.active, t.line),
            (&mut w.open, t.line),
        ] {
            x.bg_fill = bg;
            x.weak_bg_fill = bg;
            x.fg_stroke = Stroke::new(1.0, t.text);
            x.bg_stroke = Stroke::NONE;
            x.corner_radius = CornerRadius::same(6);
            x.expansion = 0.0;
        }
        w.noninteractive.bg_stroke = Stroke::new(1.0, t.line);
        s.spacing.item_spacing = vec2(6.0, 6.0);
        s.spacing.button_padding = vec2(8.0, 4.0);
        s.spacing.interact_size.y = 26.0;
    });
}

const STROKES: [(Rgb, &str); 8] = [
    (INK, "Ink"),
    ([201, 42, 42], "Red"),
    ([217, 92, 15], "Orange"),
    ([43, 138, 62], "Green"),
    ([11, 114, 133], "Teal"),
    ([33, 85, 214], "Blue"),
    ([123, 44, 191], "Purple"),
    ([134, 142, 150], "Gray"),
];
const FILLS: [(Rgb, &str); 7] = [
    ([255, 214, 214], "Rose"),
    ([255, 224, 186], "Apricot"),
    ([255, 240, 173], "Yellow"),
    ([200, 240, 208], "Mint"),
    ([190, 236, 242], "Sky"),
    ([210, 222, 255], "Periwinkle"),
    ([232, 236, 240], "Gray"),
];

fn cmd(k: &str) -> String {
    if cfg!(target_os = "macos") { format!("⌘{k}") } else { format!("Ctrl+{k}") }
}

pub fn empty_hint(p: &Painter, r: Rect, t: &Theme) {
    let c = r.center();
    p.text(
        c - vec2(0.0, 22.0),
        Align2::CENTER_CENTER,
        "Drag a shape in, or press R and draw",
        FontId::new(24.0, crate::scene::family(Font::Hand)),
        t.muted,
    );
    p.text(
        c + vec2(0.0, 14.0),
        Align2::CENTER_CENTER,
        "Double-click for text. A connects shapes, P draws freehand, ? lists every shortcut.",
        FontId::proportional(13.5),
        t.muted,
    );
}

/// Ikon digambar langsung, jadi nggak butuh file aset.
fn icon(p: &Painter, tool: Tool, r: Rect, s: Stroke) {
    let at = |x: f32, y: f32| r.min + r.size() * vec2(x, y);
    let line = |pts: &[(f32, f32)]| {
        p.line(pts.iter().map(|q| at(q.0, q.1)).collect(), s);
    };
    match tool {
        Tool::Shape(ShapeKind::Text) => {
            line(&[(0.15, 0.28), (0.15, 0.14), (0.85, 0.14), (0.85, 0.28)]);
            line(&[(0.5, 0.14), (0.5, 0.88)]);
            line(&[(0.36, 0.88), (0.64, 0.88)]);
        }
        Tool::Shape(k) => {
            let ratio = match k {
                ShapeKind::Actor => vec2(0.55, 1.0),
                ShapeKind::Cylinder | ShapeKind::Card | ShapeKind::Note => vec2(0.8, 0.95),
                ShapeKind::Diamond | ShapeKind::Triangle => vec2(1.0, 0.85),
                _ => vec2(1.0, 0.68),
            };
            let b = Rect::from_center_size(r.center(), r.size() * ratio);
            for path in geom::strokes(k, b, b.height() * 0.32) {
                p.add(if path.closed { Shape::closed_line(path.pts, s) } else { Shape::line(path.pts, s) });
            }
        }
        Tool::Select => {
            let pts = [(0.22, 0.08), (0.22, 0.82), (0.42, 0.63), (0.56, 0.93), (0.69, 0.87), (0.55, 0.58), (0.82, 0.56)];
            p.add(Shape::closed_line(pts.iter().map(|q| at(q.0, q.1)).collect(), s));
        }
        Tool::Hand => {
            line(&[(0.5, 0.05), (0.5, 0.95)]);
            line(&[(0.05, 0.5), (0.95, 0.5)]);
            line(&[(0.36, 0.2), (0.5, 0.05), (0.64, 0.2)]);
            line(&[(0.36, 0.8), (0.5, 0.95), (0.64, 0.8)]);
            line(&[(0.2, 0.36), (0.05, 0.5), (0.2, 0.64)]);
            line(&[(0.8, 0.36), (0.95, 0.5), (0.8, 0.64)]);
        }
        Tool::Arrow => {
            line(&[(0.1, 0.85), (0.1, 0.5), (0.9, 0.5)]);
            line(&[(0.68, 0.28), (0.9, 0.5), (0.68, 0.72)]);
        }
        Tool::Line => line(&[(0.1, 0.85), (0.9, 0.15)]),
        Tool::Draw => {
            line(&[(0.1, 0.9), (0.18, 0.62), (0.72, 0.08), (0.92, 0.28), (0.38, 0.82), (0.1, 0.9)]);
            line(&[(0.6, 0.2), (0.8, 0.4)]);
        }
        Tool::Eraser => {
            line(&[(0.32, 0.88), (0.08, 0.62), (0.58, 0.1), (0.92, 0.42), (0.48, 0.88), (0.32, 0.88)]);
            line(&[(0.33, 0.36), (0.68, 0.68)]);
            line(&[(0.32, 0.88), (0.92, 0.88)]);
        }
    }
}

fn tool_button(ui: &mut Ui, tool: Tool, on: bool, name: &str, key: &str, size: Vec2, t: &Theme) -> Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let bg = if on {
        t.accent
    } else if resp.hovered() {
        t.line
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(r, 7.0, bg);
    if resp.has_focus() {
        ui.painter().rect_stroke(r, 7.0, Stroke::new(1.5, t.accent), StrokeKind::Inside);
    }
    let fg = if on { t.paper } else { t.text };
    let side = size.min_elem() * 0.5;
    icon(ui.painter(), tool, Rect::from_center_size(r.center(), Vec2::splat(side)), Stroke::new(1.4, fg));
    resp.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, on, name));
    let tip = if key.is_empty() { name.to_owned() } else { format!("{name}  ({key})") };
    resp.on_hover_text(tip)
}

/// Nama untuk screen reader.
pub fn name(ui: &Ui, id: egui::Id, label: &str) {
    ui.ctx().accesskit_node_builder(id, |n| n.set_label(label));
}

fn heading(ui: &mut Ui, s: &str, t: &Theme) {
    ui.add_space(8.0);
    ui.label(RichText::new(s).size(12.0).color(t.muted));
}

/// Tombol pilihan berjajar selebar panel. Return pilihan baru kalau diklik.
fn choices<T: Copy + PartialEq>(ui: &mut Ui, opts: &[(T, &str)], cur: Option<T>) -> Option<T> {
    let gap = 4.0;
    let w = (ui.available_width() - gap * (opts.len() - 1) as f32) / opts.len() as f32;
    let mut out = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.spacing_mut().button_padding.x = 2.0;
        for (v, name) in opts {
            let on = cur == Some(*v);
            let b = Button::selectable(on, RichText::new(*name).size(12.5))
                .frame_when_inactive(true)
                .min_size(vec2(w, 26.0));
            if ui.add(b).clicked() {
                out = Some(*v);
            }
        }
    });
    out
}

fn swatch(ui: &mut Ui, color: Option<Color32>, on: bool, name: &str, t: &Theme) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(21.0), Sense::click());
    let inner = r.shrink(3.0);
    match color {
        Some(c) => {
            ui.painter().rect(inner, 4.0, c, Stroke::new(1.0, t.line), StrokeKind::Inside);
        }
        None => {
            ui.painter().rect(inner, 4.0, t.paper, Stroke::new(1.0, t.line), StrokeKind::Inside);
            ui.painter().line_segment([inner.left_bottom(), inner.right_top()], Stroke::new(1.5, t.guide));
        }
    }
    if on || resp.hovered() || resp.has_focus() {
        let c = if on { t.accent } else { t.muted };
        ui.painter().rect_stroke(r, 6.0, Stroke::new(1.5, c), StrokeKind::Inside);
    }
    resp.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, on, name));
    resp.on_hover_text(name).clicked()
}

fn menu_item(ui: &mut Ui, on: bool, name: &str, key: &str) -> bool {
    let mut b = Button::new(name);
    if !key.is_empty() {
        b = b.shortcut_text(key);
    }
    let hit = ui.add_enabled(on, b).clicked();
    if hit {
        ui.close();
    }
    hit
}

type StyleEdit = Box<dyn Fn(&mut Style)>;
type ElemEdit = Box<dyn Fn(&mut Element)>;

impl App {
    pub fn panels(&mut self, ui: &mut Ui) {
        let t = theme(self.dark);
        let bar = |m: Margin| Frame::new().fill(t.panel).inner_margin(m);
        egui::Panel::top("top")
            .frame(bar(Margin::symmetric(10, 6)))
            .show(ui, |ui| self.top_bar(ui, &t));
        egui::Panel::bottom("bottom")
            .frame(bar(Margin::symmetric(10, 4)))
            .show(ui, |ui| self.bottom_bar(ui, &t));
        egui::Panel::left("palette")
            .resizable(false)
            .exact_size(148.0)
            .frame(bar(Margin::symmetric(8, 6)))
            .show(ui, |ui| self.palette(ui, &t));
        egui::Panel::right("inspector")
            .resizable(false)
            .exact_size(236.0)
            .frame(bar(Margin::symmetric(12, 4)))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.inspector(ui, &t))
            });
    }

    fn top_bar(&mut self, ui: &mut Ui, t: &Theme) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            // MenuBar maunya selebar layar, jadi dikurung.
            ui.allocate_ui(vec2(148.0, 30.0), |ui| egui::MenuBar::new().ui(ui, |ui| self.menus(ui, &ctx)));
            ui.separator();
            let tools = [
                (Tool::Select, "Select", "V"),
                (Tool::Hand, "Pan", "H or Space"),
                (Tool::Arrow, "Arrow", "A"),
                (Tool::Line, "Line", "L"),
                (Tool::Draw, "Draw", "P"),
                (Tool::Shape(ShapeKind::Text), "Text", "T"),
                (Tool::Eraser, "Eraser", "E"),
            ];
            ui.spacing_mut().item_spacing.x = 3.0;
            for (tool, name, key) in tools {
                if tool_button(ui, tool, self.tool == tool, name, key, vec2(34.0, 30.0), t).clicked() {
                    self.tool = tool;
                }
            }
            ui.add_space(6.0);
            let tip = "Stay on the current tool after drawing  (Q)";
            if ui.selectable_label(self.lock, "Keep tool").on_hover_text(tip).clicked() {
                self.lock = !self.lock;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let label = if self.dark { "Light" } else { "Dark" };
                if ui.button(label).on_hover_text("Switch theme. Exports always use light colors.").clicked() {
                    self.dark = !self.dark;
                    apply_theme(&ctx, self.dark);
                }
                ui.separator();
                let all = |lvl: u8, app: &App| {
                    if app.elems().is_empty() {
                        app.style.sketch == lvl
                    } else {
                        app.elems().iter().all(|e| (e.style.sketch == 0) == (lvl == 0))
                    }
                };
                for (lvl, name) in [(0, "Clean"), (1, "Sketch")] {
                    let on = all(lvl, self);
                    if ui
                        .selectable_label(on, name)
                        .on_hover_text(format!("Turn the whole page {}", name.to_lowercase()))
                        .clicked()
                    {
                        self.set_sketch_all(lvl);
                    }
                }
            });
        });
    }

    fn menus(&mut self, ui: &mut Ui, ctx: &Context) {
        ui.menu_button("File", |ui| {
            if menu_item(ui, true, "New", &cmd("N")) {
                self.request(ctx, Pending::New);
            }
            if menu_item(ui, true, "Open...", &cmd("O")) {
                self.request(ctx, Pending::Open(None));
            }
            ui.separator();
            if menu_item(ui, true, "Save", &cmd("S")) {
                self.save(false);
            }
            if menu_item(ui, true, "Save as...", &cmd("Shift+S")) {
                self.save(true);
            }
            ui.separator();
            let what = if self.selection.is_empty() { "page" } else { "selection" };
            let any = !self.elems().is_empty();
            if menu_item(ui, any, &format!("Export {what} as PNG..."), "") {
                self.export(true, true);
            }
            if menu_item(ui, any, &format!("Export {what} as PNG, transparent..."), "") {
                self.export(true, false);
            }
            if menu_item(ui, any, &format!("Export {what} as SVG..."), "") {
                self.export(false, true);
            }
        });
        ui.menu_button("Edit", |ui| {
            if menu_item(ui, self.can_undo(), "Undo", &cmd("Z")) {
                self.step_history(true);
            }
            if menu_item(ui, self.can_redo(), "Redo", &cmd("Shift+Z")) {
                self.step_history(false);
            }
            ui.separator();
            let sel = !self.selection.is_empty();
            if menu_item(ui, sel, "Copy", &cmd("C")) {
                self.copy(ctx);
            }
            if menu_item(ui, sel, "Duplicate", &cmd("D")) {
                self.duplicate();
            }
            if menu_item(ui, sel, "Delete", "Del") {
                self.delete_selection();
            }
            ui.separator();
            if menu_item(ui, true, "Select all", &cmd("A")) {
                self.select_all();
            }
        });
        ui.menu_button("View", |ui| {
            if menu_item(ui, true, "Fit page", "Shift+1") {
                self.fit(false);
            }
            if menu_item(ui, !self.selection.is_empty(), "Fit selection", "Shift+2") {
                self.fit(true);
            }
            ui.separator();
            ui.checkbox(&mut self.snap, "Snap to grid");
        });
        if ui.button("Help").clicked() {
            self.show_help = true;
        }
    }

    fn palette(&mut self, ui: &mut Ui, t: &Theme) {
        heading(ui, "Shapes", t);
        egui::Grid::new("shapes").spacing(vec2(3.0, 3.0)).show(ui, |ui| {
            for (i, k) in ShapeKind::ALL.iter().filter(|k| !matches!(k, ShapeKind::Text | ShapeKind::Image)).enumerate() {
                let key = match k {
                    ShapeKind::Rounded => "R",
                    ShapeKind::Ellipse => "O",
                    ShapeKind::Diamond => "D",
                    _ => "",
                };
                let tool = Tool::Shape(*k);
                let r = tool_button(ui, tool, self.tool == tool, k.label(), key, Vec2::splat(42.0), t);
                if r.clicked() {
                    self.tool = if self.tool == tool { Tool::Select } else { tool };
                }
                if r.drag_started() {
                    self.palette_drag = Some(*k);
                }
                if i % 3 == 2 {
                    ui.end_row();
                }
            }
        });
        ui.add_space(4.0);
        if ui.button("Add image...").on_hover_text("Or drop or paste one onto the canvas  (I)").clicked() {
            self.pick_images();
        }
        ui.add_space(4.0);
        ui.label(RichText::new("Drag onto the canvas, or click one and draw.").size(12.0).color(t.muted));
    }

    fn inspector(&mut self, ui: &mut Ui, t: &Theme) {
        let sel: Vec<Element> = self.selected().cloned().collect();
        let cur = sel.first().map_or(self.style.clone(), |e| e.style.clone());
        let mut edits: Vec<StyleEdit> = vec![];
        let mut elem_edits: Vec<ElemEdit> = vec![];
        let shapes = sel.is_empty()
            || sel.iter().any(|e| e.shape().is_some_and(|s| !matches!(s.0, ShapeKind::Text | ShapeKind::Image)));
        let texts = sel.is_empty() || sel.iter().any(|e| !matches!(e.kind, Kind::Draw { .. }));
        let lines = shapes || sel.iter().any(|e| e.shape().is_none());

        ui.spacing_mut().slider_width = 130.0;
        ui.add_space(6.0);
        let title = match &sel[..] {
            [] => "New shapes".to_owned(),
            [e] => match &e.kind {
                Kind::Shape { shape, .. } => shape.label().to_owned(),
                Kind::Connector(_) => "Connector".into(),
                Kind::Draw { .. } => "Drawing".into(),
            },
            v => format!("{} selected", v.len()),
        };
        ui.label(RichText::new(title).size(15.0).strong());

        heading(ui, "Color", t);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(2.5);
                ui.spacing_mut().interact_size = Vec2::splat(21.0);
            for (c, name) in STROKES {
                if swatch(ui, Some(themed(c, self.dark)), cur.stroke == c, name, t) {
                    edits.push(Box::new(move |s| s.stroke = c));
                }
            }
            let mut c = cur.stroke;
            if ui.color_edit_button_srgb(&mut c).on_hover_text("Custom color").changed() {
                edits.push(Box::new(move |s| s.stroke = c));
            }
        });

        if shapes {
            heading(ui, "Fill", t);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(2.5);
                ui.spacing_mut().interact_size = Vec2::splat(21.0);
                if swatch(ui, None, cur.fill.is_none(), "No fill", t) {
                    edits.push(Box::new(|s| s.fill = None));
                }
                for (c, name) in FILLS {
                    if swatch(ui, Some(themed(c, self.dark)), cur.fill == Some(c), name, t) {
                        edits.push(Box::new(move |s| s.fill = Some(c)));
                    }
                }
                let mut c = cur.fill.unwrap_or([255, 255, 255]);
                if ui.color_edit_button_srgb(&mut c).on_hover_text("Custom fill").changed() {
                    edits.push(Box::new(move |s| s.fill = Some(c)));
                }
            });
            if cur.fill.is_some() {
                let o: Vec<_> = FillStyle::ALL.iter().map(|f| (*f, f.label())).collect();
                if let Some(v) = choices(ui, &o, Some(cur.fill_style)) {
                    edits.push(Box::new(move |s| s.fill_style = v));
                }
            }
        }

        if lines {
            heading(ui, "Line", t);
            let w = [(0.0f32, "None"), (1.0, "Thin"), (1.75, "Medium"), (3.5, "Bold")];
            // Cuma shape yang masuk akal tanpa garis.
            let w = if shapes && !sel.is_empty() { &w[..] } else { &w[1..] };
            if let Some(v) = choices(ui, w, Some(cur.width)) {
                edits.push(Box::new(move |s| s.width = v));
            }
            let o: Vec<_> = Dash::ALL.iter().map(|f| (*f, f.label())).collect();
            if let Some(v) = choices(ui, &o, Some(cur.dash)) {
                edits.push(Box::new(move |s| s.dash = v));
            }
            heading(ui, "Look", t);
            if let Some(v) = choices(ui, &[(0u8, "Clean"), (1, "Sketch"), (2, "Messy")], Some(cur.sketch)) {
                edits.push(Box::new(move |s| s.sketch = v));
            }
        }

        if texts {
            heading(ui, "Text", t);
            let o: Vec<_> = Font::ALL.iter().map(|f| (*f, f.label())).collect();
            if let Some(v) = choices(ui, &o, Some(cur.font)) {
                edits.push(Box::new(move |s| s.font = v));
            }
            let sizes = [(14.0f32, "S"), (20.0, "M"), (28.0, "L"), (40.0, "XL")];
            if let Some(v) = choices(ui, &sizes, Some(cur.font_size)) {
                edits.push(Box::new(move |s| s.font_size = v));
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(2.5);
                if swatch(ui, None, cur.text.is_none(), "Text follows the line color", t) {
                    edits.push(Box::new(|s| s.text = None));
                }
                for (c, name) in STROKES {
                    let name = format!("{name} text");
                    if swatch(ui, Some(themed(c, self.dark)), cur.text == Some(c), &name, t) {
                        edits.push(Box::new(move |s| s.text = Some(c)));
                    }
                }
            });
        }

        // Konektor
        let con = sel.iter().find_map(|e| e.connector().cloned());
        let (route, heads) = match &con {
            Some(c) => (c.route, (c.a.head, c.b.head)),
            None => (self.route, self.heads),
        };
        if con.is_some() || sel.is_empty() {
            heading(ui, "Connector", t);
            let o: Vec<_> = Route::ALL.iter().map(|f| (*f, f.label())).collect();
            if let Some(v) = choices(ui, &o, Some(route)) {
                self.route = v;
                elem_edits.push(Box::new(move |e| {
                    if let Some(c) = e.connector_mut() {
                        c.route = v;
                    }
                }));
            }
            for (first, side, cur) in [(true, "Start", heads.0), (false, "End", heads.1)] {
                ui.horizontal(|ui| {
                    ui.add_sized(vec2(38.0, 24.0), egui::Label::new(side));
                    let combo = egui::ComboBox::from_id_salt(side).width(150.0).selected_text(cur.label()).show_ui(ui, |ui| {
                        for h in Head::ALL {
                            if ui.selectable_label(cur == *h, h.label()).clicked() {
                                if first { self.heads.0 = *h } else { self.heads.1 = *h }
                                elem_edits.push(Box::new(move |e| {
                                    if let Some(c) = e.connector_mut() {
                                        if first { c.a.head = *h } else { c.b.head = *h }
                                    }
                                }));
                            }
                        }
                    });
                    name(ui, combo.response.id, side);
                });
            }
            if con.is_some_and(|c| !c.via.is_empty()) && ui.button("Remove bends").clicked() {
                elem_edits.push(Box::new(|e| {
                    if let Some(c) = e.connector_mut() {
                        c.via.clear();
                    }
                }));
            }
        }

        let mut turn = None;
        if sel.iter().any(|e| e.connector().is_none()) {
            heading(ui, "Angle", t);
            let now = if let [e] = &sel[..] { e.angle.to_degrees() } else { 0.0 };
            ui.horizontal(|ui| {
                let mut a = now;
                let r = ui.add(egui::DragValue::new(&mut a).suffix("°").max_decimals(1).speed(1.0));
                name(ui, r.id, "Angle");
                if r.changed() {
                    turn = Some(a - now);
                }
                for (by, label) in [(-90.0, "Left 90°"), (90.0, "Right 90°")] {
                    if ui.button(label).clicked() {
                        turn = Some(by);
                    }
                }
            });
        }

        heading(ui, "Opacity", t);
        let mut op = cur.opacity * 100.0;
        let (slider, value) = ui
            .horizontal(|ui| {
                let s = ui.add(Slider::new(&mut op, 10.0..=100.0).step_by(5.0).show_value(false));
                (s, ui.add(egui::DragValue::new(&mut op).range(10.0..=100.0).suffix("%")))
            })
            .inner;
        name(ui, slider.id, "Opacity");
        name(ui, value.id, "Opacity percent");
        if slider.changed() || value.changed() {
            edits.push(Box::new(move |s| s.opacity = op / 100.0));
        }

        // Pengaturan baru jadi bawaan juga untuk gambar berikutnya.
        for f in &edits {
            f(&mut self.style);
        }
        let ids = self.selection.clone();
        for e in self.doc.pages[self.page].elements.iter_mut().filter(|e| ids.contains(&e.id)) {
            edits.iter().for_each(|f| f(&mut e.style));
            elem_edits.iter().for_each(|f| f(e));
        }

        if let Some(by) = turn {
            self.rotate_selection(by.to_radians());
        }
        if !sel.is_empty() {
            self.arrange(ui, &sel, t);
        }
    }

    fn arrange(&mut self, ui: &mut Ui, sel: &[Element], t: &Theme) {
        heading(ui, "Order", t);
        if let Some(v) = choices(ui, &[(-2, "Back"), (-1, "Down"), (1, "Up"), (2, "Front")], None) {
            self.reorder(v);
        }
        if sel.len() > 1 {
            heading(ui, "Align", t);
            if let Some(v) = choices(ui, &[(-1, "Left"), (0, "Center"), (1, "Right")], None) {
                self.align(false, v);
            }
            if let Some(v) = choices(ui, &[(-1, "Top"), (0, "Middle"), (1, "Bottom")], None) {
                self.align(true, v);
            }
            if sel.len() > 2 {
                heading(ui, "Space evenly", t);
                if let Some(v) = choices(ui, &[(false, "Across"), (true, "Down")], None) {
                    self.distribute(v);
                }
            }
            heading(ui, "Group", t);
            let grouped = sel[0].group.is_some() && sel.iter().all(|e| e.group == sel[0].group);
            if ui.button(if grouped { "Ungroup" } else { "Group" }).clicked() {
                self.group(!grouped);
            }
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui.button("Duplicate").clicked() {
                self.duplicate();
            }
            if ui.button("Delete").clicked() {
                self.delete_selection();
            }
        });
        ui.add_space(12.0);
    }

    fn bottom_bar(&mut self, ui: &mut Ui, t: &Theme) {
        ui.horizontal(|ui| {
            let mut go = None;
            let mut remove = None;
            for i in 0..self.doc.pages.len() {
                if let Some((ix, name)) = self.renaming.as_mut().filter(|r| r.0 == i) {
                    let r = ui.add(egui::TextEdit::singleline(name).desired_width(110.0));
                    crate::ui::name(ui, r.id, "Page name");
                    if r.lost_focus() {
                        if !name.trim().is_empty() {
                            self.doc.pages[*ix].name = name.trim().to_owned();
                        }
                        self.renaming = None;
                    } else if !r.has_focus() {
                        r.request_focus();
                    }
                    continue;
                }
                let r = ui
                    .selectable_label(i == self.page, &self.doc.pages[i].name)
                    .on_hover_text("Double-click to rename, right-click for more");
                if r.clicked() {
                    go = Some(i);
                }
                if r.double_clicked() {
                    self.renaming = Some((i, self.doc.pages[i].name.clone()));
                }
                r.context_menu(|ui| {
                    if menu_item(ui, true, "Rename", "") {
                        self.renaming = Some((i, self.doc.pages[i].name.clone()));
                    }
                    if menu_item(ui, self.doc.pages.len() > 1, "Delete page", "") {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = go.filter(|i| *i != self.page) {
                self.go_to_page(i);
            }
            if let Some(i) = remove {
                self.remove_page(i);
            }
            if ui.button("Add page").clicked() {
                self.add_page();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let c = self.canvas.center();
                if ui.button("Fit").on_hover_text("Fit page  (Shift+1)").clicked() {
                    self.fit(false);
                }
                if ui.button("+").on_hover_text("Zoom in").clicked() {
                    self.zoom_by(1.2, c);
                }
                let z = format!("{:.0}%", self.view().zoom * 100.0);
                if ui.add(Button::new(z).min_size(vec2(52.0, 0.0))).on_hover_text("Reset to 100%").clicked() {
                    self.zoom_by(1.0 / self.view().zoom, c);
                }
                if ui.button("−").on_hover_text("Zoom out").clicked() {
                    self.zoom_by(1.0 / 1.2, c);
                }
                if self.dirty {
                    ui.label(RichText::new("Unsaved changes").size(12.0).color(t.muted));
                }
            });
        });
    }

    pub fn overlays(&mut self, ctx: &Context) {
        let t = theme(self.dark);

        // Bayangan shape yang lagi diseret dari palet.
        if let (Some(k), Some(p)) = (self.palette_drag, ctx.input(|i| i.pointer.interact_pos())) {
            let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("ghost"));
            let painter = ctx.layer_painter(layer);
            let r = Rect::from_center_size(p, crate::app::default_size(k) * self.view().zoom);
            for path in geom::strokes(k, r, 30.0 * self.view().zoom) {
                let s = Stroke::new(1.5, t.accent);
                painter.add(if path.closed { Shape::closed_line(path.pts, s) } else { Shape::line(path.pts, s) });
            }
        }

        if let Some((msg, at)) = &self.toast {
            let left = 3.5 - at.elapsed().as_secs_f32();
            if left <= 0.0 {
                self.toast = None;
            } else {
                egui::Area::new(egui::Id::unique("toast"))
                    .order(egui::Order::Foreground)
                    .interactable(false)
                    .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -52.0))
                    .show(ctx, |ui| {
                        Frame::new().fill(t.text).corner_radius(8).inner_margin(Margin::symmetric(14, 8)).show(
                            ui,
                            |ui| ui.label(RichText::new(msg).color(t.paper)),
                        )
                    });
                ctx.request_repaint_after_secs(left);
            }
        }

        if let Some(p) = self.pending.clone() {
            let r = egui::Modal::new(egui::Id::unique("unsaved")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
                ui.set_width(340.0);
                ui.label(RichText::new(format!("Save changes to {}?", self.file_name())).size(16.0).strong());
                ui.label("If you don't save, the changes since your last save are gone.");
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let save = Button::new(RichText::new("Save").color(t.paper)).fill(t.accent);
                    if ui.add(save).clicked() && self.save(false) {
                        self.run_pending(ctx, p.clone());
                    }
                    if ui.button("Don't save").clicked() {
                        self.run_pending(ctx, p.clone());
                    }
                    if ui.button("Cancel").clicked() {
                        self.pending = None;
                    }
                });
            });
            if r.should_close() {
                self.pending = None;
            }
        }

        if self.show_help {
            let r = egui::Modal::new(egui::Id::unique("help")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
                ui.set_width(460.0);
                ui.label(RichText::new("Shortcuts").size(16.0).strong());
                ui.add_space(6.0);
                egui::Grid::new("keys").num_columns(2).spacing(vec2(24.0, 7.0)).show(ui, |ui| {
                    let rows = [
                        ("V  H  E".into(), "Select, pan, eraser"),
                        ("R  O  D".into(), "Rounded box, ellipse, decision"),
                        ("A  L  P  T".into(), "Arrow, line, freehand, text"),
                        ("I, paste, or drop a file".into(), "Add an image"),
                        ("Double-click or Enter".into(), "Edit text"),
                        ("Click a side arrow".into(), "Clone the shape and connect it"),
                        ("Drag a side arrow".into(), "Pull out a connector"),
                        ("Drag a dot on a connector".into(), "Add a bend; double-click removes it"),
                        ("Scroll, Space+drag".into(), "Pan"),
                        ("Pinch or ".to_owned() + &cmd("scroll"), "Zoom"),
                        ("Shift while dragging".into(), "Keep proportions, lock the angle"),
                        ("Alt+drag".into(), "Drag out a copy"),
                        (cmd("drag"), "Ignore snapping and attaching"),
                        (cmd("G") + "  " + &cmd("Shift+G"), "Group, ungroup"),
                        (cmd("]") + "  " + &cmd("["), "Move up, move down"),
                    ];
                    for (k, what) in rows {
                        ui.label(RichText::new(k).strong());
                        ui.label(what);
                        ui.end_row();
                    }
                });
                ui.add_space(10.0);
                ui.button("Close").clicked()
            });
            if r.inner || r.should_close() {
                self.show_help = false;
            }
        }
    }
}

/// Dipakai ikon app: dua kotak yang disambung.
pub fn app_icon_svg() -> String {
    let p = |v: &[Pos2]| v.iter().map(|q| format!("{:.1},{:.1}", q.x, q.y)).collect::<Vec<_>>().join(" ");
    let a = geom::outline(ShapeKind::Rounded, Rect::from_min_size(pos2(232.0, 262.0), vec2(270.0, 190.0)));
    let b = geom::outline(ShapeKind::Ellipse, Rect::from_min_size(pos2(530.0, 560.0), vec2(262.0, 200.0)));
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1024 1024\" width=\"1024\" height=\"1024\">\
         <rect x=\"100\" y=\"100\" width=\"824\" height=\"824\" rx=\"185\" fill=\"#2F4BD8\"/>\
         <g fill=\"none\" stroke=\"#fff\" stroke-width=\"34\" stroke-linejoin=\"round\" stroke-linecap=\"round\">\
         <polygon points=\"{}\"/><polygon points=\"{}\" fill=\"#fff\"/>\
         <path d=\"M367 452 C362 560 380 662 500 660 M446 606 L502 660 L446 714\"/></g></svg>",
        p(&a),
        p(&b)
    )
}
