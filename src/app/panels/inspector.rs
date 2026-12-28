//! Sidebar kanan: gaya elemen terpilih, atau bawaan untuk elemen berikutnya.
use crate::app::App;
use crate::domain::layout::Flow;
use crate::domain::*;
use crate::editor::Edit;
use crate::lang::{tr, trf};
use crate::render::themed;
use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::widgets::{IconButton, SWATCH, heading, icon_choices, name, swatch, text_choices};
use egui::{ComboBox, DragValue, Label, RichText, ScrollArea, Slider, Ui, Vec2, vec2};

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

/// Isi panel dibaca dari `sel`; perubahannya dikumpulkan dulu, baru diterapkan sekaligus.
struct Form<'a> {
    t: &'a Theme,
    dark: bool,
    sel: &'a [Element],
    cur: Style,
    styles: Vec<Edit<Style>>,
    connectors: Vec<Edit<Connector>>,
    /// Bawaan untuk konektor baru.
    route: Route,
    heads: (Head, Head),
}

impl Form<'_> {
    fn style(&mut self, f: impl Fn(&mut Style) + 'static) {
        self.styles.push(Box::new(f));
    }

    fn any(&self, f: impl Fn(&Element) -> bool) -> bool {
        self.sel.is_empty() || self.sel.iter().any(f)
    }

    fn title(&self) -> String {
        match self.sel {
            [] => tr("New shapes").into(),
            [e] => match &e.kind {
                Kind::Shape { shape, .. } => tr(shape.label()).into(),
                Kind::Connector(_) => tr("Connector").into(),
                Kind::Draw { .. } => tr("Drawing").into(),
            },
            v => trf("{} selected", &[&v.len()]),
        }
    }

    /// Deretan warna. `none` = nama untuk pilihan "tanpa warna", kalau boleh.
    /// Hasilnya `Some(None)` kalau orang memilih tanpa warna.
    fn swatches(
        &self,
        ui: &mut Ui,
        colors: &[(Rgb, &str)],
        cur: Option<Rgb>,
        none: Option<&str>,
        custom: Option<&str>,
        pattern: &str,
    ) -> Option<Option<Rgb>> {
        let mut picked = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(2.5);
            ui.spacing_mut().interact_size = Vec2::splat(SWATCH);
            if let Some(label) = none
                && swatch(ui, None, cur.is_none(), tr(label), self.t)
            {
                picked = Some(None);
            }
            for (c, label) in colors {
                let label =
                    if pattern.is_empty() { tr(label).to_owned() } else { trf(pattern, &[&tr(label)]) };
                if swatch(ui, Some(themed(*c, self.dark)), cur == Some(*c), &label, self.t) {
                    picked = Some(Some(*c));
                }
            }
            if let Some(tip) = custom {
                let mut c = cur.unwrap_or([255, 255, 255]);
                if ui.color_edit_button_srgb(&mut c).on_hover_text(tr(tip)).changed() {
                    picked = Some(Some(c));
                }
            }
        });
        picked
    }

    fn color(&mut self, ui: &mut Ui) {
        heading(ui, "Color", self.t);
        let cur = Some(self.cur.stroke);
        if let Some(Some(c)) = self.swatches(ui, &STROKES, cur, None, Some("Custom color"), "") {
            self.style(move |s| s.stroke = c);
        }
    }

    fn fill(&mut self, ui: &mut Ui) {
        heading(ui, "Fill", self.t);
        let picked =
            self.swatches(ui, &FILLS, self.cur.fill, Some("No fill"), Some("Custom fill"), "{} fill");
        if let Some(c) = picked {
            self.style(move |s| s.fill = c);
        }
        if self.cur.fill.is_some() {
            let opts = [
                (FillStyle::Solid, Icon::Fill(FillStyle::Solid), "Solid fill"),
                (FillStyle::Hachure, Icon::Fill(FillStyle::Hachure), "Hachure fill"),
                (FillStyle::Cross, Icon::Fill(FillStyle::Cross), "Cross-hatch fill"),
            ];
            if let Some(v) = icon_choices(ui, &opts, Some(self.cur.fill_style), self.t) {
                self.style(move |s| s.fill_style = v);
            }
        }
    }

    fn line(&mut self, ui: &mut Ui, can_hide: bool) {
        heading(ui, "Line", self.t);
        let widths = [
            (0.0, Icon::Width(0.0), "No outline"),
            (1.0, Icon::Width(1.0), "Thin line"),
            (1.75, Icon::Width(2.0), "Medium line"),
            (3.5, Icon::Width(4.0), "Bold line"),
        ];
        let widths = if can_hide { &widths[..] } else { &widths[1..] };
        if let Some(v) = icon_choices(ui, widths, Some(self.cur.width), self.t) {
            self.style(move |s| s.width = v);
        }
        let dashes = [
            (Dash::Solid, Icon::Dash(Dash::Solid), "Solid line"),
            (Dash::Dashed, Icon::Dash(Dash::Dashed), "Dashed line"),
            (Dash::Dotted, Icon::Dash(Dash::Dotted), "Dotted line"),
        ];
        if let Some(v) = icon_choices(ui, &dashes, Some(self.cur.dash), self.t) {
            self.style(move |s| s.dash = v);
        }
        heading(ui, "Look", self.t);
        let looks = [
            (0, Icon::Look(0), "Clean look"),
            (1, Icon::Look(1), "Sketch look"),
            (2, Icon::Look(2), "Messy look"),
        ];
        if let Some(v) = icon_choices(ui, &looks, Some(self.cur.sketch), self.t) {
            self.style(move |s| s.sketch = v);
        }
    }

    fn text(&mut self, ui: &mut Ui) {
        heading(ui, "Text", self.t);
        let fonts = [
            (Font::Hand, Icon::Font(Font::Hand), "Handwritten font"),
            (Font::Sans, Icon::Font(Font::Sans), "Sans font"),
            (Font::Mono, Icon::Font(Font::Mono), "Monospace font"),
        ];
        if let Some(v) = icon_choices(ui, &fonts, Some(self.cur.font), self.t) {
            self.style(move |s| s.font = v);
        }
        let sizes = [(14.0, "S"), (20.0, "M"), (28.0, "L"), (40.0, "XL")];
        if let Some(v) = text_choices(ui, &sizes, Some(self.cur.font_size)) {
            self.style(move |s| s.font_size = v);
        }
        let follow = Some("Text follows the line color");
        if let Some(c) = self.swatches(ui, &STROKES, self.cur.text, follow, None, "{} text") {
            self.style(move |s| s.text = c);
        }
    }

    fn connector(&mut self, ui: &mut Ui) {
        let current = self.sel.iter().find_map(|e| e.connector());
        let (route, heads, bends) = match current {
            Some(c) => (c.route, (c.a.head, c.b.head), !c.via.is_empty()),
            None if self.sel.is_empty() => (self.route, self.heads, false),
            None => return,
        };
        heading(ui, "Connector", self.t);
        let routes = [
            (Route::Straight, Icon::Route(Route::Straight), "Straight connector"),
            (Route::Elbow, Icon::Route(Route::Elbow), "Elbow connector"),
            (Route::Curved, Icon::Route(Route::Curved), "Curved connector"),
        ];
        if let Some(v) = icon_choices(ui, &routes, Some(route), self.t) {
            self.route = v;
            self.connectors.push(Box::new(move |c| c.route = v));
        }
        if let Some(h) = head_picker(ui, "Start", heads.0) {
            self.heads.0 = h;
            self.connectors.push(Box::new(move |c| c.a.head = h));
        }
        if let Some(h) = head_picker(ui, "End", heads.1) {
            self.heads.1 = h;
            self.connectors.push(Box::new(move |c| c.b.head = h));
        }
        if bends && ui.button(tr("Remove bends")).clicked() {
            self.connectors.push(Box::new(|c| c.via.clear()));
        }
    }

    fn opacity(&mut self, ui: &mut Ui) {
        heading(ui, "Opacity", self.t);
        let mut percent = self.cur.opacity * 100.0;
        let changed = ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 66.0).max(60.0);
            let slider = ui.add(Slider::new(&mut percent, 10.0..=100.0).step_by(5.0).show_value(false));
            let value = ui.add(DragValue::new(&mut percent).range(10.0..=100.0).suffix("%"));
            name(ui, slider.id, "Opacity");
            name(ui, value.id, "Opacity percent");
            slider.changed() || value.changed()
        });
        if changed.inner {
            self.style(move |s| s.opacity = percent / 100.0);
        }
    }
}

fn head_picker(ui: &mut Ui, side: &str, cur: Head) -> Option<Head> {
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.add_sized(vec2(38.0, 24.0), Label::new(tr(side)));
        let width = ui.available_width();
        let combo =
            ComboBox::from_id_salt(side).width(width).selected_text(tr(cur.label())).show_ui(ui, |ui| {
                for h in Head::ALL {
                    if ui.selectable_label(cur == *h, tr(h.label())).clicked() {
                        picked = Some(*h);
                    }
                }
            });
        name(ui, combo.response.id, side);
    });
    picked
}

impl App {
    pub fn inspector(&mut self, ui: &mut Ui, t: &Theme) {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.inspector_form(ui, t));
    }

    fn inspector_form(&mut self, ui: &mut Ui, t: &Theme) {
        let sel: Vec<Element> = self.editor.selected().cloned().collect();
        let mut form = Form {
            t,
            dark: self.prefs.dark,
            cur: sel.first().map_or(&self.editor.style, |e| &e.style).clone(),
            sel: &sel,
            styles: vec![],
            connectors: vec![],
            route: self.editor.route,
            heads: self.editor.heads,
        };
        let outlined =
            |e: &Element| e.shape().is_some_and(|s| !matches!(s.0, ShapeKind::Text | ShapeKind::Image));
        let shapes = form.any(outlined);

        ui.add_space(6.0);
        ui.label(RichText::new(form.title()).size(15.0).strong());
        // Isi tabel paling sering diubah, jadi tempatnya paling atas.
        if let [e] = &sel[..]
            && e.is_table()
        {
            ui.push_id(e.id, |ui| self.columns(ui, e.id, t));
        }
        form.color(ui);
        if shapes {
            form.fill(ui);
        }
        if shapes || form.any(|e| e.shape().is_none()) {
            // Cuma shape yang masuk akal tanpa garis.
            form.line(ui, shapes && !sel.is_empty());
        }
        if form.any(|e| !matches!(e.kind, Kind::Draw { .. })) {
            form.text(ui);
        }
        form.connector(ui);
        form.opacity(ui);

        let Form { styles, connectors, route, heads, .. } = form;
        (self.editor.route, self.editor.heads) = (route, heads);
        self.editor.edit_selection(&styles, &connectors);

        if !sel.is_empty() {
            self.rotation(ui, &sel, t);
            self.step(ui, &sel, t);
            self.arrange(ui, &sel, t);
        }
    }

    fn rotation(&mut self, ui: &mut Ui, sel: &[Element], t: &Theme) {
        if sel.iter().all(|e| e.connector().is_some()) {
            return;
        }
        heading(ui, "Angle", t);
        let now = if let [e] = sel { e.angle.to_degrees() } else { 0.0 };
        let mut turn = None;
        ui.horizontal(|ui| {
            let mut to = now;
            let r = ui.add(DragValue::new(&mut to).suffix("°").max_decimals(1).speed(1.0));
            name(ui, r.id, "Angle");
            if r.changed() {
                turn = Some(to - now);
            }
            let sides =
                [(-90.0, Icon::RotateLeft, "Rotate left 90°"), (90.0, Icon::RotateRight, "Rotate right 90°")];
            turn = turn.or(icon_choices(ui, &sides, None, t));
        });
        if let Some(by) = turn {
            self.editor.rotate_selection(by.to_radians());
        }
    }

    /// Nomor urut di presentasi bertahap; 0 tampil sebagai "Auto".
    fn step(&mut self, ui: &mut Ui, sel: &[Element], t: &Theme) {
        heading(ui, "Presentation step", t);
        let mut n = sel[0].step.unwrap_or(0);
        let drag = DragValue::new(&mut n)
            .range(0..=999)
            .speed(0.1)
            .custom_formatter(|n, _| if n < 1.0 { tr("Auto").into() } else { format!("{n}") })
            .custom_parser(|s| Some(s.trim().parse().unwrap_or(0.0)));
        let r = ui.add_sized(vec2(64.0, 24.0), drag);
        name(ui, r.id, "Presentation step");
        if r.changed() {
            self.editor.set_step((n > 0).then_some(n));
        }
    }

    fn arrange(&mut self, ui: &mut Ui, sel: &[Element], t: &Theme) {
        heading(ui, "Order", t);
        let orders = [
            (-2, Icon::Order(-2), "Send to back"),
            (-1, Icon::Order(-1), "Send backward"),
            (1, Icon::Order(1), "Bring forward"),
            (2, Icon::Order(2), "Bring to front"),
        ];
        if let Some(v) = icon_choices(ui, &orders, None, t) {
            self.editor.reorder(v);
        }
        if sel.len() > 1 {
            self.arrange_many(ui, sel, t);
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if IconButton::new(Icon::Duplicate, "Duplicate").filled().show(ui, t).clicked() {
                self.editor.duplicate();
            }
            if IconButton::new(Icon::Delete, "Delete").filled().show(ui, t).clicked() {
                self.editor.delete_selection();
            }
        });
        ui.add_space(12.0);
    }

    fn arrange_many(&mut self, ui: &mut Ui, sel: &[Element], t: &Theme) {
        heading(ui, "Align", t);
        let sides = [
            (false, ["Align left", "Align center", "Align right"]),
            (true, ["Align top", "Align middle", "Align bottom"]),
        ];
        for (vertical, names) in sides {
            let opts = [-1, 0, 1].map(|at| (at, Icon::Align { vertical, at }, names[(at + 1) as usize]));
            if let Some(at) = icon_choices(ui, &opts, None, t) {
                self.editor.align(vertical, at);
            }
        }
        if sel.len() > 2 {
            heading(ui, "Space evenly", t);
            let opts = [
                (false, Icon::Distribute { vertical: false }, "Space evenly across"),
                (true, Icon::Distribute { vertical: true }, "Space evenly down"),
            ];
            if let Some(v) = icon_choices(ui, &opts, None, t) {
                self.editor.distribute(v);
            }
        }
        if sel.iter().any(|e| e.connector().is_some_and(|c| c.a.bind.is_some() && c.b.bind.is_some())) {
            heading(ui, "Tidy up", t);
            let opts = [
                (Flow::Down, Icon::Tidy { down: true }, "Tidy up, top to bottom"),
                (Flow::Right, Icon::Tidy { down: false }, "Tidy up, left to right"),
            ];
            if let Some(flow) = icon_choices(ui, &opts, None, t) {
                self.tidy(flow);
            }
        }
        heading(ui, "Group", t);
        let grouped = sel[0].group.is_some() && sel.iter().all(|e| e.group == sel[0].group);
        let (icon, label) = if grouped { (Icon::Ungroup, "Ungroup") } else { (Icon::Group, "Group") };
        if IconButton::new(icon, label).filled().show(ui, t).clicked() {
            self.editor.group(!grouped);
        }
    }
}
