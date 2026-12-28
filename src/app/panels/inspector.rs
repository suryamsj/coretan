//! Sidebar kanan: gaya elemen terpilih, atau bawaan untuk elemen berikutnya.
use crate::app::{App, simulate};
use crate::command::Command;
use crate::domain::layout::Flow;
use crate::domain::sim::Sim;
use crate::domain::*;
use crate::editor::{Edit, Tool};
use crate::lang::{tr, trf};
use crate::render::themed;
use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::widgets::{IconButton, SWATCH, icon_choices, name, row, swatch, text_choices};
use egui::{
    Align, Button, CollapsingHeader, ComboBox, DragValue, Layout, RichText, ScrollArea, Slider, TextEdit, Ui,
    Vec2, vec2,
};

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

/// Pengaturan khusus tiap jenis diagram punya tab sendiri, terpisah dari gaya yang berlaku untuk semuanya.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Tab {
    #[default]
    Simulation,
    Columns,
    Lanes,
    Tasks,
    Layout,
    Connector,
    Arrange,
    Style,
}

impl Tab {
    fn label(self) -> &'static str {
        match self {
            Tab::Simulation => "Simulation",
            Tab::Columns => "Columns",
            Tab::Lanes => "Lanes",
            Tab::Tasks => "Tasks",
            Tab::Layout => "Layout",
            Tab::Connector => "Connector",
            Tab::Arrange => "Arrange",
            Tab::Style => "Style",
        }
    }

    /// Tab yang ada untuk pilihan ini, yang khusus duluan. `connecting` = mau menggambar konektor.
    fn all(sel: &[Element], simulating: bool, connecting: bool) -> Vec<Tab> {
        let one = |f: fn(&Element) -> bool| matches!(sel, [e] if f(e));
        let lines = sel.iter().filter(|e| e.connector().is_some()).count();
        let only_lines = lines > 0 && lines == sel.len();
        let tabs = [
            (simulating && one(|e| Sim::of(e).is_some()), Tab::Simulation),
            (one(Element::is_table), Tab::Columns),
            (one(Element::is_pool), Tab::Lanes),
            (one(Element::is_gantt), Tab::Tasks),
            (one(|e| e.stack.is_some()), Tab::Layout),
            (only_lines || (sel.is_empty() && connecting), Tab::Connector),
            (sel.len() > 1, Tab::Arrange),
            (lines > 0 && !only_lines, Tab::Connector),
            (true, Tab::Style),
        ];
        tabs.into_iter().filter(|t| t.0).map(|t| t.1).collect()
    }
}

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
            [e] if e.stack.is_some() => tr("Auto layout").into(),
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
        // Bulatannya lebih pendek dari jalur pilihan, jadi ditengahkan ke nama barisnya.
        ui.add_space(5.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(1.0, 5.0);
            ui.spacing_mut().interact_size = Vec2::splat(SWATCH - 4.0);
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
        let cur = Some(self.cur.stroke);
        let t = self.t;
        let picked =
            row(ui, "Color", t, |ui| self.swatches(ui, &STROKES, cur, None, Some("Custom color"), ""));
        if let Some(Some(c)) = picked {
            self.style(move |s| s.stroke = c);
        }
    }

    fn fill(&mut self, ui: &mut Ui) {
        row(ui, "Fill", self.t, |ui| {
            let none = Some("No fill");
            let picked = self.swatches(ui, &FILLS, self.cur.fill, none, Some("Custom fill"), "{} fill");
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
        });
    }

    fn line(&mut self, ui: &mut Ui, can_hide: bool) {
        let widths = [
            (0.0, Icon::Width(0.0), "No outline"),
            (1.0, Icon::Width(1.0), "Thin line"),
            (1.75, Icon::Width(2.0), "Medium line"),
            (3.5, Icon::Width(4.0), "Bold line"),
        ];
        let widths = if can_hide { &widths[..] } else { &widths[1..] };
        let dashes = [
            (Dash::Solid, Icon::Dash(Dash::Solid), "Solid line"),
            (Dash::Dashed, Icon::Dash(Dash::Dashed), "Dashed line"),
            (Dash::Dotted, Icon::Dash(Dash::Dotted), "Dotted line"),
        ];
        row(ui, "Line", self.t, |ui| {
            if let Some(v) = icon_choices(ui, widths, Some(self.cur.width), self.t) {
                self.style(move |s| s.width = v);
            }
            if let Some(v) = icon_choices(ui, &dashes, Some(self.cur.dash), self.t) {
                self.style(move |s| s.dash = v);
            }
        });
        let looks = [
            (0, Icon::Look(0), "Clean look"),
            (1, Icon::Look(1), "Sketch look"),
            (2, Icon::Look(2), "Messy look"),
        ];
        let t = self.t;
        if let Some(v) = row(ui, "Look", t, |ui| icon_choices(ui, &looks, Some(self.cur.sketch), t)) {
            self.style(move |s| s.sketch = v);
        }
    }

    fn text(&mut self, ui: &mut Ui) {
        let fonts = [
            (Font::Hand, Icon::Font(Font::Hand), "Handwritten font"),
            (Font::Sans, Icon::Font(Font::Sans), "Sans font"),
            (Font::Mono, Icon::Font(Font::Mono), "Monospace font"),
        ];
        let sizes = [(14.0, "S"), (20.0, "M"), (28.0, "L"), (40.0, "XL")];
        row(ui, "Text", self.t, |ui| {
            if let Some(v) = icon_choices(ui, &fonts, Some(self.cur.font), self.t) {
                self.style(move |s| s.font = v);
            }
            if let Some(v) = text_choices(ui, &sizes, Some(self.cur.font_size), self.t) {
                self.style(move |s| s.font_size = v);
            }
            let follow = Some("Text follows the line color");
            if let Some(c) = self.swatches(ui, &STROKES, self.cur.text, follow, None, "{} text") {
                self.style(move |s| s.text = c);
            }
        });
    }

    fn connector(&mut self, ui: &mut Ui) {
        let current = self.sel.iter().find_map(|e| e.connector());
        let (route, heads, bends) = match current {
            Some(c) => (c.route, (c.a.head, c.b.head), !c.via.is_empty()),
            None if self.sel.is_empty() => (self.route, self.heads, false),
            None => return,
        };
        let routes = [
            (Route::Straight, Icon::Route(Route::Straight), "Straight connector"),
            (Route::Elbow, Icon::Route(Route::Elbow), "Elbow connector"),
            (Route::Curved, Icon::Route(Route::Curved), "Curved connector"),
        ];
        let t = self.t;
        if let Some(v) = row(ui, "Path", t, |ui| icon_choices(ui, &routes, Some(route), t)) {
            self.route = v;
            self.connectors.push(Box::new(move |c| c.route = v));
        }
        let ends = current.map(|c| c.ends.clone());
        for (i, head) in [heads.0, heads.1].into_iter().enumerate() {
            self.end_row(ui, i, head, ends.as_ref().map(|e| e[i].clone()));
        }
        if bends && ui.button(tr("Remove bends")).clicked() {
            self.connectors.push(Box::new(|c| c.via.clear()));
        }
    }

    /// Kepala panah dan tulisan di satu ujung. `text` cuma ada kalau konektornya sudah digambar.
    fn end_row(&mut self, ui: &mut Ui, i: usize, head: Head, text: Option<String>) {
        let (title, label) = [("Start", "Start label"), ("End", "End label")][i];
        let mut typed = None;
        let picked = row(ui, title, self.t, |ui| {
            let picked = head_picker(ui, title, head);
            if let Some(mut text) = text {
                ui.add_space(2.0);
                let edit = TextEdit::singleline(&mut text).hint_text(tr("Text at this end"));
                let r = ui.add(edit.desired_width(f32::INFINITY));
                name(ui, r.id, label);
                typed = r.changed().then_some(text);
            }
            picked
        });
        if let Some(text) = typed {
            self.connectors.push(Box::new(move |c| c.ends[i] = text.clone()));
        }
        if let Some(h) = picked {
            if i == 0 {
                self.heads.0 = h
            } else {
                self.heads.1 = h
            }
            self.connectors.push(Box::new(move |c| if i == 0 { c.a.head = h } else { c.b.head = h }));
        }
    }

    fn opacity(&mut self, ui: &mut Ui) {
        let mut percent = self.cur.opacity * 100.0;
        let changed = row(ui, "Opacity", self.t, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().slider_width = (ui.available_width() - 62.0).max(60.0);
                let slider = ui.add(Slider::new(&mut percent, 10.0..=100.0).step_by(5.0).show_value(false));
                let value = ui.add(DragValue::new(&mut percent).range(10.0..=100.0).suffix("%"));
                name(ui, slider.id, "Opacity");
                name(ui, value.id, "Opacity percent");
                slider.changed() || value.changed()
            })
            .inner
        });
        if changed {
            self.style(move |s| s.opacity = percent / 100.0);
        }
    }
}

fn head_picker(ui: &mut Ui, side: &str, cur: Head) -> Option<Head> {
    let mut picked = None;
    let combo = ComboBox::from_id_salt(side).width(ui.available_width());
    let combo = combo.selected_text(tr(cur.label())).show_ui(ui, |ui| {
        for h in Head::ALL {
            if ui.selectable_label(cur == *h, tr(h.label())).clicked() {
                picked = Some(*h);
            }
        }
    });
    name(ui, combo.response.id, side);
    picked
}

impl App {
    pub fn inspector(&mut self, ui: &mut Ui, t: &Theme) {
        ScrollArea::vertical()
            .auto_shrink([false, true])
            .max_height(ui.available_height())
            .show(ui, |ui| self.inspector_form(ui, t));
    }

    fn inspector_form(&mut self, ui: &mut Ui, t: &Theme) {
        let sel: Vec<Element> = self.editor.selected().cloned().collect();
        let connecting = matches!(self.editor.tool, Tool::Arrow | Tool::Line);
        let tabs = Tab::all(&sel, self.sim.is_some(), connecting);
        // Yang terakhir dipilih tetap terbuka selama jenis berikutnya juga punya.
        let tab = if tabs.contains(&self.panels.tab) { self.panels.tab } else { tabs[0] };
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
        let mut act = None;
        ui.horizontal(|ui| {
            let title = match &sel[..] {
                [e] if tabs.contains(&Tab::Simulation) => simulate::title(e),
                [] if connecting => tr("Connector").into(),
                _ => form.title(),
            };
            ui.label(RichText::new(title).size(14.0).strong());
            if !sel.is_empty() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (icon, c) in [(Icon::Delete, Command::Delete), (Icon::Duplicate, Command::Duplicate)]
                    {
                        let b = IconButton::new(icon, c.label()).size(vec2(28.0, 26.0));
                        act = b.show(ui, t).clicked().then_some(c).or(act);
                    }
                    let locked = sel.iter().all(|e| e.locked);
                    let b = IconButton::new(Icon::Lock, Command::Locked.label()).on(locked);
                    let b = b.size(vec2(28.0, 26.0)).show(ui, t);
                    act = b.clicked().then_some(Command::Locked).or(act);
                });
            }
        });
        if tabs.len() > 1 {
            ui.add_space(4.0);
            let names: Vec<_> = tabs.iter().map(|v| (*v, tr(v.label()))).collect();
            if let Some(v) = text_choices(ui, &names, Some(tab), t) {
                self.panels.tab = v;
            }
            ui.add_space(6.0);
        }
        let first = sel.first();
        ui.push_id((tab.label(), first.map(|e| e.id)), |ui| match (tab, first) {
            (Tab::Simulation, Some(e)) => self.sim_form(ui, e, t),
            (Tab::Columns, Some(e)) => self.columns(ui, e.id, t),
            (Tab::Lanes, Some(e)) => self.lanes_form(ui, e, t),
            (Tab::Tasks, Some(e)) => self.gantt_form(ui, e, t),
            (Tab::Layout, Some(e)) => {
                if let Some(s) = &e.stack {
                    self.stack_form(ui, e.id, s.clone(), t);
                }
            }
            (Tab::Connector, _) => {
                if let Some(e) = first.filter(|_| sel.iter().all(|e| e.connector().is_some())) {
                    self.relation_row(ui, e, t);
                }
                form.connector(ui);
            }
            (Tab::Arrange, _) => self.arrange_many(ui, &sel, t),
            _ => self.style_form(ui, &mut form, t),
        });

        let Form { styles, connectors, route, heads, .. } = form;
        (self.editor.route, self.editor.heads) = (route, heads);
        self.editor.edit_selection(&styles, &connectors);
        if let Some(c) = act {
            self.run(&ui.ctx().clone(), c);
        }
    }

    /// Yang berlaku untuk semua jenis elemen: warna, garis, teks, tautan, dan urutannya.
    fn style_form(&mut self, ui: &mut Ui, form: &mut Form, t: &Theme) {
        let sel = form.sel;
        let outlined =
            |e: &Element| e.shape().is_some_and(|s| !matches!(s.0, ShapeKind::Text | ShapeKind::Image));
        let shapes = form.any(outlined);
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
        if let [e] = sel
            && e.takes_logo()
        {
            self.logo_row(ui, e, t);
        }
        if let Some(e) = sel.first() {
            self.link_row(ui, e, t);
        }
        if let [e] = sel
            && stackable(e)
            && e.stack.is_none()
        {
            self.stack_button(ui, t);
        }
        // Yang jarang diubah nggak perlu menuhin panel.
        ui.add_space(4.0);
        let more = RichText::new(tr("More")).size(12.0).color(t.muted);
        CollapsingHeader::new(more).id_salt("more").show_unindented(ui, |ui| {
            form.opacity(ui);
            if !sel.is_empty() {
                self.rotation(ui, sel, t);
                self.step(ui, sel, t);
                self.order(ui, t);
            }
        });
    }

    /// Relasi siap pakai; kedua ujungnya langsung terisi sesuai notasi bakunya.
    fn relation_row(&mut self, ui: &mut Ui, e: &Element, t: &Theme) {
        let now = e.connector().and_then(|c| Relation::of(c, e.style.dash));
        let mut picked = None;
        row(ui, "Relation", t, |ui| {
            let combo = ComboBox::from_id_salt("relation").width(ui.available_width()).height(520.0);
            let combo = combo.selected_text(now.map_or(tr("Choose..."), |r| tr(r.label)));
            let r = combo.show_ui(ui, |ui| {
                for n in Notation::ALL {
                    ui.label(RichText::new(tr(n.label())).size(12.0).color(t.muted));
                    for r in RELATIONS.iter().filter(|r| r.notation == n) {
                        ui.push_id(n.label(), |ui| {
                            if ui.selectable_label(now == Some(r), tr(r.label)).clicked() {
                                picked = Some(r);
                            }
                        });
                    }
                }
            });
            name(ui, r.response.id, "Relation");
        });
        if let Some(r) = picked {
            self.editor.set_relation(r);
        }
    }

    /// Tautan ke halaman lain atau alamat web.
    fn link_row(&mut self, ui: &mut Ui, e: &Element, t: &Theme) {
        let mut new = e.link.clone();
        let pages = &self.editor.doc.pages;
        row(ui, "Link", t, |ui| {
            let now = match &e.link {
                None => tr("No link").to_owned(),
                Some(Goto::Web(_)) => tr("Web address").to_owned(),
                Some(Goto::Page(n)) => pages.get(*n).map_or(String::new(), |p| p.name.clone()),
            };
            let combo = ComboBox::from_id_salt("link").width(ui.available_width()).selected_text(now);
            let r = combo.show_ui(ui, |ui| {
                ui.selectable_value(&mut new, None, tr("No link"));
                let web = matches!(e.link, Some(Goto::Web(_)));
                if ui.selectable_label(web, tr("Web address")).clicked() && !web {
                    new = Some(Goto::Web(String::new()));
                }
                for (i, p) in pages.iter().enumerate().filter(|p| p.0 != self.editor.page) {
                    ui.push_id(i, |ui| ui.selectable_value(&mut new, Some(Goto::Page(i)), &p.name));
                }
            });
            name(ui, r.response.id, "Link");
            if let Some(Goto::Web(url)) = &mut new {
                ui.add_space(2.0);
                let edit = TextEdit::singleline(url).hint_text("https://...");
                let r = ui.add(edit.desired_width(f32::INFINITY));
                name(ui, r.id, "Web address");
                if !url.is_empty() && web_address(url).is_none() {
                    ui.label(RichText::new(tr("This address can't be opened")).size(12.0).color(t.muted));
                }
            }
        });
        if new != e.link {
            self.editor.set_link(new);
        }
    }

    fn stack_button(&mut self, ui: &mut Ui, t: &Theme) {
        let c = Command::AutoLayout;
        let ctx = ui.ctx().clone();
        let key = c.shortcut().map(|s| ctx.format_shortcut(&s)).unwrap_or_default();
        ui.add_space(6.0);
        let b = Button::new(tr(c.label())).shortcut_text(RichText::new(key).color(t.muted));
        if ui.add_sized(vec2(ui.available_width(), 30.0), b).clicked() {
            self.run(&ctx, c);
        }
    }

    /// Pengaturan kotak auto layout.
    fn stack_form(&mut self, ui: &mut Ui, id: Id, old: Stack, t: &Theme) {
        let mut s = old.clone();
        let ways = [
            (true, Icon::Stack { down: true }, "Stack down"),
            (false, Icon::Stack { down: false }, "Stack across"),
        ];
        if let Some(v) = row(ui, "Direction", t, |ui| icon_choices(ui, &ways, Some(s.down), t)) {
            s.down = v;
        }
        let (vertical, down) = (!s.down, s.down);
        let names = if down {
            ["Align left", "Align center", "Align right", "Same width"]
        } else {
            ["Align top", "Align middle", "Align bottom", "Same height"]
        };
        let aligns = [
            (StackAlign::Start, Icon::Align { vertical, at: -1 }, names[0]),
            (StackAlign::Center, Icon::Align { vertical, at: 0 }, names[1]),
            (StackAlign::End, Icon::Align { vertical, at: 1 }, names[2]),
            (StackAlign::Stretch, Icon::Stretch { down }, names[3]),
        ];
        if let Some(v) = row(ui, "Align", t, |ui| icon_choices(ui, &aligns, Some(s.align), t)) {
            s.align = v;
        }
        for (label, value) in [("Gap", &mut s.gap), ("Padding", &mut s.pad)] {
            row(ui, label, t, |ui| {
                let drag = DragValue::new(value).range(0.0..=200.0).speed(0.5).max_decimals(0);
                let r = ui.add_sized(vec2(64.0, 26.0), drag);
                name(ui, r.id, label);
            });
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if s.fixed != (false, false) && ui.button(tr("Fit to contents")).clicked() {
                s.fixed = (false, false);
            }
            if ui.button(tr("Remove auto layout")).clicked() {
                self.editor.unstack();
            }
        });
        if s != old {
            self.editor.set_stack(id, s);
        }
    }

    fn rotation(&mut self, ui: &mut Ui, sel: &[Element], t: &Theme) {
        if sel.iter().all(|e| e.connector().is_some() || e.upright()) {
            return;
        }
        let now = if let [e] = sel { e.angle.to_degrees() } else { 0.0 };
        let mut turn = None;
        row(ui, "Angle", t, |ui| {
            ui.horizontal(|ui| {
                let mut to = now;
                let r = ui.add(DragValue::new(&mut to).suffix("°").max_decimals(1).speed(1.0));
                name(ui, r.id, "Angle");
                if r.changed() {
                    turn = Some(to - now);
                }
                let sides = [
                    (-90.0, Icon::RotateLeft, "Rotate left 90°"),
                    (90.0, Icon::RotateRight, "Rotate right 90°"),
                ];
                turn = turn.or(icon_choices(ui, &sides, None, t));
            })
        });
        if let Some(by) = turn {
            self.editor.rotate_selection(by.to_radians());
        }
    }

    /// Nomor urut di presentasi bertahap; 0 tampil sebagai "Auto".
    fn step(&mut self, ui: &mut Ui, sel: &[Element], t: &Theme) {
        let mut n = sel[0].step.unwrap_or(0);
        let drag = DragValue::new(&mut n)
            .range(0..=999)
            .speed(0.1)
            .custom_formatter(|n, _| if n < 1.0 { tr("Auto").into() } else { format!("{n}") })
            .custom_parser(|s| Some(s.trim().parse().unwrap_or(0.0)));
        let changed = row(ui, "Slide step", t, |ui| {
            let r = ui.add_sized(vec2(64.0, 26.0), drag);
            name(ui, r.id, "Presentation step");
            r.on_hover_text(tr("Presentation step")).changed()
        });
        if changed {
            self.editor.set_step((n > 0).then_some(n));
        }
    }

    fn order(&mut self, ui: &mut Ui, t: &Theme) {
        let orders = [
            (-2, Icon::Order(-2), "Send to back"),
            (-1, Icon::Order(-1), "Send backward"),
            (1, Icon::Order(1), "Bring forward"),
            (2, Icon::Order(2), "Bring to front"),
        ];
        if let Some(v) = row(ui, "Order", t, |ui| icon_choices(ui, &orders, None, t)) {
            self.editor.reorder(v);
        }
    }

    fn arrange_many(&mut self, ui: &mut Ui, sel: &[Element], t: &Theme) {
        self.stack_button(ui, t);
        let sides = [
            (false, ["Align left", "Align center", "Align right"]),
            (true, ["Align top", "Align middle", "Align bottom"]),
        ];
        row(ui, "Align", t, |ui| {
            for (vertical, names) in sides {
                let opts = [-1, 0, 1].map(|at| (at, Icon::Align { vertical, at }, names[(at + 1) as usize]));
                if let Some(at) = icon_choices(ui, &opts, None, t) {
                    self.editor.align(vertical, at);
                }
            }
        });
        if sel.len() > 2 {
            let opts = [
                (false, Icon::Distribute { vertical: false }, "Space evenly across"),
                (true, Icon::Distribute { vertical: true }, "Space evenly down"),
            ];
            if let Some(v) = row(ui, "Spacing", t, |ui| icon_choices(ui, &opts, None, t)) {
                self.editor.distribute(v);
            }
        }
        if sel.iter().any(|e| e.connector().is_some_and(|c| c.a.bind.is_some() && c.b.bind.is_some())) {
            let opts = [
                (Flow::Down, Icon::Tidy { down: true }, "Tidy up, top to bottom"),
                (Flow::Right, Icon::Tidy { down: false }, "Tidy up, left to right"),
            ];
            if let Some(flow) = row(ui, "Tidy up", t, |ui| icon_choices(ui, &opts, None, t)) {
                self.tidy(flow);
            }
        }
        let grouped = sel[0].group.is_some() && sel.iter().all(|e| e.group == sel[0].group);
        let opt = if grouped { (true, Icon::Ungroup, "Ungroup") } else { (false, Icon::Group, "Group") };
        if row(ui, "Group", t, |ui| icon_choices(ui, &[opt], None, t)).is_some() {
            self.editor.group(!grouped);
        }
    }
}
