//! Bandingkan dua rancangan sistem dengan beban yang sama, misalnya sebelum dan sesudah ditambah cache.
use super::dialogs::modal;
use super::report::{self, BAD, GOOD, Line, Report};
use super::simulate::{count, duration, title};
use super::{App, Dialog};
use crate::domain::sim::{Figures, HIGHEST, Level, MEASURED, Network, Verdict, judge, measure};
use crate::domain::{Element, Id};
use crate::formats::export::Options;
use crate::lang::{tr, trf};
use crate::render::{Scene, themed};
use crate::ui::theme::Theme;
use crate::ui::widgets::{name, row};
use egui::{Button, ComboBox, Context, DragValue, Grid, RichText, ScrollArea, Ui, vec2};

/// Rancangan yang disimpan sebagai "sebelum", selama aplikasinya terbuka.
pub struct Saved {
    pub elems: Vec<Element>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pick {
    Saved,
    Page(usize),
}

pub struct Compare {
    pub before: Option<Pick>,
    pub after: Pick,
    pub load: f32,
    result: Option<Measured>,
}

/// Hasil hitungan, dan masukannya supaya cuma dihitung ulang kalau ada yang berubah.
struct Measured {
    of: (Network, Network, f32),
    figures: [Figures; 2],
}

/// Kesibukan satu komponen, kalau komponennya ada di rancangan itu.
type Load = Option<(f32, Level)>;

/// Bedanya dalam kata-kata pendek.
fn change(before: f32, after: f32, more_is_better: bool) -> (String, Verdict) {
    let v = judge(before, after, more_is_better);
    let text = match after / before {
        _ if v == Verdict::Same => tr("About the same").to_owned(),
        _ if before < 0.05 => tr("From zero").to_owned(),
        _ if after < 0.05 => tr("Gone").to_owned(),
        r if r >= 2.0 => trf("{}× as much", &[&count(r)]),
        r => format!("{:+.0}%", (r - 1.0) * 100.0),
    };
    (text, v)
}

fn line(label: &str, cells: [String; 2], (text, v): (String, Verdict)) -> Line {
    let [a, b] = cells;
    let ink = match v {
        Verdict::Better => Some(GOOD),
        Verdict::Worse => Some(BAD),
        Verdict::Same => None,
    };
    Line { cells: [label.to_owned(), a, b, text], ink }
}

fn called(elems: &[Element], id: Id) -> String {
    elems.iter().find(|e| e.id == id).map(title).unwrap_or_default()
}

/// Susun angka mentah jadi baris tabel.
fn lines(elems: [&[Element]; 2], f: &[Figures; 2]) -> (Vec<Line>, Vec<Line>) {
    let rate = |v: f32| trf("{}/s", &[&count(v)]);
    let mut figures = vec![];
    let mut add = |label: &str, get: fn(&Figures) -> f32, show: &dyn Fn(f32) -> String, more: bool| {
        let (a, b) = (get(&f[0]), get(&f[1]));
        figures.push(line(tr(label), [show(a), show(b)], change(a, b, more)));
    };
    add("Finished", |f| f.done, &rate, true);
    add("Slowest 1%", |f| f.p99, &duration, false);
    add("Failing", |f| f.failed, &rate, false);
    if f.iter().any(|f| f.lost > 0.0) {
        add("Lost from queues", |f| f.lost, &rate, false);
    }
    let holds = |v: f32| if v >= HIGHEST { trf("Over {}/s", &[&count(HIGHEST)]) } else { rate(v) };
    add("Holds up to", |f| if f.limit.gives.is_some() { f.limit.load } else { HIGHEST }, &holds, true);
    let gives = [0, 1].map(|i| match f[i].limit.gives {
        Some(id) => called(elems[i], id),
        None => tr("Nothing gives").to_owned(),
    });
    figures.push(line(tr("Gives first"), gives, (String::new(), Verdict::Same)));

    // Komponen dicocokkan dari namanya, karena halaman lain punya id sendiri.
    let mut names: Vec<(String, [Load; 2])> = vec![];
    for i in [0, 1] {
        for p in &f[i].parts {
            let Some(busy) = p.busy else { continue };
            let name = called(elems[i], p.id);
            // Yang namanya kembar dalam satu diagram tetap dapat barisnya masing-masing.
            let free = names.iter_mut().find(|n| n.0 == name && n.1[i].is_none());
            match free {
                Some(n) => n.1[i] = Some((busy, p.level)),
                None => {
                    let mut both = [None; 2];
                    both[i] = Some((busy, p.level));
                    names.push((name, both));
                }
            }
        }
    }
    let parts = names.into_iter().map(|(name, both)| {
        let show = both.map(|b| b.map_or("–".into(), |b| format!("{:.0}%", b.0 * 100.0)));
        let diff = match both {
            [Some(a), Some(b)] => {
                // Lebih sibuk belum tentu jelek; yang jelek itu jadi penuh.
                let points = (b.0 - a.0) * 100.0;
                let v = match (a.1 == Level::Full, b.1 == Level::Full) {
                    (true, false) => Verdict::Better,
                    (false, true) => Verdict::Worse,
                    _ => Verdict::Same,
                };
                let same = points.abs() < 5.0;
                (
                    if same {
                        tr("About the same").into()
                    } else {
                        trf("{} points", &[&format!("{points:+.0}")])
                    },
                    v,
                )
            }
            [None, _] => (tr("Added").into(), Verdict::Same),
            [_, None] => (tr("Removed").into(), Verdict::Same),
        };
        line(&name, show, diff)
    });
    (figures, parts.collect())
}

fn table(ui: &mut Ui, id: &str, head: &str, lines: &[Line], t: &Theme) {
    Grid::new(id).num_columns(4).spacing(vec2(18.0, 7.0)).min_col_width(96.0).show(ui, |ui| {
        for h in [head, tr("Before"), tr("After"), tr("Change")] {
            ui.label(RichText::new(h).size(12.0).color(t.muted));
        }
        ui.end_row();
        for l in lines {
            for (i, cell) in l.cells.iter().enumerate() {
                let ink = match (i, l.ink) {
                    (3, Some(c)) => themed(c, t.dark),
                    (3, None) => t.muted,
                    _ => t.text,
                };
                ui.label(RichText::new(cell).color(ink));
            }
            ui.end_row();
        }
    });
}

impl App {
    pub fn open_compare(&mut self, load: f32) {
        let page = self.editor.page;
        let before = self.saved_design.as_ref().map(|_| Pick::Saved);
        // Tanpa yang disimpan, halaman sistem lain paling mungkin yang mau dibandingkan.
        let before = before.or_else(|| self.systems().find(|i| *i != page).map(Pick::Page));
        self.dialog = Some(Dialog::Compare(Compare { before, after: Pick::Page(page), load, result: None }));
    }

    /// Halaman yang bisa disimulasikan.
    fn systems(&self) -> impl Iterator<Item = usize> {
        let pages = self.editor.doc.pages.iter().enumerate();
        pages.filter(|p| Network::is_system(&p.1.elements)).map(|p| p.0)
    }

    fn design(&self, p: Pick) -> &[Element] {
        match p {
            Pick::Saved => self.saved_design.as_ref().map_or(&[], |s| &s.elems),
            Pick::Page(i) => self.editor.doc.pages.get(i).map_or(&[], |p| &p.elements),
        }
    }

    fn pick_name(&self, p: Option<Pick>) -> String {
        match p {
            None => tr("Choose...").to_owned(),
            Some(Pick::Saved) => tr("The version you saved").to_owned(),
            Some(Pick::Page(i)) => self.editor.doc.pages.get(i).map_or(String::new(), |p| p.name.clone()),
        }
    }

    fn pick_row(&self, ui: &mut Ui, label: &str, cur: Option<Pick>, t: &Theme) -> Option<Pick> {
        let mut picked = cur;
        row(ui, label, t, |ui| {
            let combo = ComboBox::from_id_salt(label).width(260.0).selected_text(self.pick_name(cur));
            let r = combo.show_ui(ui, |ui| {
                let saved = self.saved_design.iter().map(|_| Pick::Saved);
                for p in saved.chain(self.systems().map(Pick::Page)) {
                    ui.push_id(format!("{p:?}"), |ui| {
                        ui.selectable_value(&mut picked, Some(p), self.pick_name(Some(p)));
                    });
                }
            });
            name(ui, r.response.id, label);
        });
        picked
    }

    /// Hitung kalau masukannya berubah dari yang terakhir.
    pub fn compare_now(&self, c: &mut Compare) {
        let Some(before) = c.before else { return };
        let of = (Network::read(self.design(before)), Network::read(self.design(c.after)), c.load);
        if c.result.as_ref().is_none_or(|r| r.of != of) {
            let figures = [measure(&of.0, c.load), measure(&of.1, c.load)];
            c.result = Some(Measured { of, figures });
        }
    }

    fn report(&self, c: &Compare) -> Option<Report> {
        let designs = [self.design(c.before?), self.design(c.after)];
        let (figures, parts) = lines(designs, &c.result.as_ref()?.figures);
        let note = trf(
            "Simulated at {} requests per second for {} seconds. Rough estimates, not measurements.",
            &[&format!("{:.0}", c.load), &MEASURED],
        );
        Some(Report { title: trf("{}: before and after", &[&self.doc_name()]), note, figures, parts })
    }

    /// Kedua diagram dan tabelnya sebagai elemen biasa.
    pub fn report_elements(&self, c: &Compare) -> Option<Vec<Element>> {
        Some(report::draw(self.design(c.before?), self.design(c.after), &self.report(c)?))
    }

    pub fn report_png(&self, ctx: &Context, elems: &[Element]) -> Result<Vec<u8>, String> {
        let mut scene = Scene::default();
        scene.update(ctx, elems);
        let all: Vec<&Element> = elems.iter().collect();
        let opt = Options { background: true, crop: None };
        let svg = self.exporter.svg(&all, &scene, &self.editor.doc.images, &opt);
        self.exporter.png(&svg.ok_or_else(|| tr("Nothing to export yet"))?.0, 2.0)
    }

    pub fn save_design(&mut self) {
        self.saved_design = Some(Saved { elems: self.editor.elems().to_vec() });
    }

    pub fn compare_dialog(&mut self, ctx: &Context, t: &Theme, mut c: Compare) {
        let (mut close, mut save, mut picture, mut page) = (false, false, false, false);
        let r = modal(ctx, "compare", |ui| {
            ui.set_width(560.0);
            ui.label(RichText::new(tr("Compare two designs")).size(16.0).strong());
            ui.label(tr("Both get the same load, so the difference comes from the design."));
            ui.add_space(8.0);
            c.before = self.pick_row(ui, "Before", c.before, t);
            c.after = self.pick_row(ui, "After", Some(c.after), t).unwrap_or(c.after);
            row(ui, "Load", t, |ui| {
                let drag = DragValue::new(&mut c.load).range(1.0..=HIGHEST).speed(2.0).max_decimals(0);
                let r = ui.add_sized(vec2(90.0, 26.0), drag.suffix(tr("/s")));
                name(ui, r.id, "Load to compare at");
            });
            // Selagi angkanya ditarik, hasil lama dibiarkan dulu.
            if !ui.input(|i| i.pointer.primary_down()) {
                self.compare_now(&mut c);
            }
            ui.add_space(8.0);
            if let Some(r) = self.report(&c) {
                ScrollArea::vertical().max_height(330.0).min_scrolled_height(330.0).show(ui, |ui| {
                    table(ui, "figures", tr("Result"), &r.figures, t);
                    if !r.parts.is_empty() {
                        ui.add_space(12.0);
                        table(ui, "parts", tr("How busy"), &r.parts, t);
                    }
                });
                if c.result.as_ref().is_some_and(|r| r.of.0 == r.of.1) {
                    ui.add_space(6.0);
                    ui.label(RichText::new(tr("Both are the same right now.")).color(t.muted));
                }
            } else {
                let how = "Save the diagram as it is now, change it, then compare again. Or draw the other version on its own page.";
                ui.label(tr(how));
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if c.result.is_some() {
                    let main = Button::new(RichText::new(tr("Save as picture...")).color(t.paper));
                    picture = ui.add(main.fill(t.accent)).clicked();
                    page = ui.button(tr("Add as a page")).clicked();
                }
                let tip = tr("Keeps a copy of this page to compare with later");
                save = ui.button(tr("Save this version as before")).on_hover_text(tip).clicked();
                close = ui.button(tr("Close")).clicked();
            });
        });
        if save {
            self.save_design();
            self.notify(tr("Saved. Change the diagram, then press Compare again."));
            return;
        }
        if page && let Some(elems) = self.report_elements(&c) {
            self.editor.add_page();
            self.editor.page_mut().name = tr("Comparison").into();
            self.editor.paste_elems(&elems, vec2(0.0, 0.0));
            self.editor.selection.clear();
            self.editor.fit_next = true;
            return;
        }
        if picture && let Some(elems) = self.report_elements(&c) {
            let png = self.report_png(ctx, &elems);
            self.save_export("PNG", "png", png);
        }
        if !(close || r.should_close()) {
            self.dialog = Some(Dialog::Compare(c));
        }
    }
}
