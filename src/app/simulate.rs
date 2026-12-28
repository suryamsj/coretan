//! Mode simulasi: request mengalir di sepanjang konektor, dan tiap komponen menampilkan bebannya.
//! Diagramnya tetap bisa disunting selagi jalan.
use super::dialogs::modal;
use super::panels::pill;
use super::{App, Dialog};
use crate::command::Command;
use crate::domain::sim::{Engine, HIGHEST, Level, Limit, Network, NodeState, Role, Sim, Stats, flow, limit};
use crate::domain::{Element, Id, Rgb, geometry};
use crate::editor::Editor;
use crate::lang::{tr, trf};
use crate::render::themed;
use crate::templates;
use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::widgets::{IconButton, name, row, text_choices};
use egui::{
    Align2, Button, Color32, ComboBox, Context, DragValue, FontId, Label, Painter, Rect, RichText, Shape,
    Slider, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use std::collections::{HashMap, VecDeque};

/// Banyaknya titik di grafik kecil, dan jarak waktunya.
const TREND: usize = 40;
const SAMPLE: f64 = 0.2;
/// Kecepatan titik di sepanjang garis, dalam unit dunia per detik.
const DOT_SPEED: f32 = 150.0;

const SPEEDS: [(f32, &str); 4] = [(0.1, "0.1×"), (0.5, "0.5×"), (1.0, "1×"), (4.0, "4×")];

pub struct Run {
    pub engine: Engine,
    pub playing: bool,
    speed: f32,
    nodes: Vec<(Id, NodeState)>,
    lines: HashMap<Id, Stats>,
    trend: HashMap<Id, VecDeque<f32>>,
    sampled: f64,
    /// Jarak yang sudah ditempuh titik-titiknya.
    travelled: f32,
    limit: Option<Limit>,
    page: usize,
}

impl Run {
    fn new(net: Network, load: f32, speed: f32, page: usize) -> Self {
        Self {
            page,
            engine: Engine::new(net, load),
            playing: true,
            speed,
            nodes: vec![],
            lines: HashMap::new(),
            trend: HashMap::new(),
            sampled: 0.0,
            travelled: 0.0,
            limit: None,
        }
    }

    pub fn state(&self, id: Id) -> Option<&NodeState> {
        self.nodes.iter().find(|n| n.0 == id).map(|n| &n.1)
    }

    fn tick(&mut self, net: Network, dt: f32) {
        if self.engine.follow(net) {
            self.limit = None;
        }
        if self.playing {
            self.engine.advance((dt * self.speed) as f64);
            self.travelled += dt * DOT_SPEED * self.speed.clamp(0.25, 1.5);
        }
        self.nodes = self.engine.nodes().collect();
        self.lines = self.engine.lines();
        if self.engine.now < self.sampled {
            self.trend.clear();
            self.sampled = 0.0;
        }
        if self.engine.now - self.sampled >= SAMPLE {
            self.sampled = self.engine.now;
            for (id, s) in &self.nodes {
                let t = self.trend.entry(*id).or_default();
                t.push_back(s.fullness().unwrap_or(s.stats.done));
                if t.len() > TREND {
                    t.pop_front();
                }
            }
        }
    }
}

fn level_color(l: Level, t: &Theme) -> Color32 {
    let rgb: Rgb = match l {
        Level::Fine => [43, 138, 62],
        Level::Busy => [217, 119, 6],
        Level::Full => [201, 42, 42],
    };
    themed(rgb, t.dark)
}

pub fn count(v: f32) -> String {
    if v > 0.0 && v < 9.95 { format!("{v:.1}") } else { format!("{v:.0}") }
}

pub fn duration(ms: f32) -> String {
    if ms < 999.5 { format!("{} ms", count(ms)) } else { format!("{:.1} s", ms / 1000.0) }
}

pub fn title(e: &Element) -> String {
    let role = || Sim::of(e).map_or("", |s| tr(s.role.label()));
    if e.title().trim().is_empty() { role().to_owned() } else { e.title().trim().to_owned() }
}

fn paint_dots(ed: &Editor, run: &Run, p: &Painter, t: &Theme) {
    let v = ed.view();
    for e in ed.elems() {
        let Some(s) = run.lines.get(&e.id).filter(|s| s.done + s.failed > 0.0) else { continue };
        let Some(mut path) = ed.scene.get(e.id).map(|c| c.path.clone()) else { continue };
        let starts = e.connector().and_then(|c| c.a.bind).map(|b| b.id);
        if flow(e).map(|f| f.0) != starts {
            path.reverse();
        }
        let length: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
        if length < 1.0 {
            continue;
        }
        // Makin ramai makin rapat. Dibulatkan ke kelipatan dua, supaya titiknya nggak loncat terus.
        let rate = s.done + s.failed;
        let gap = 128.0 / 2f32.powf((rate.max(1.0).log10() * 1.1).round().min(2.0));
        let first = ((run.travelled - length) / gap).ceil().max(0.0) as i64;
        for k in first..=(run.travelled / gap) as i64 {
            let at = (run.travelled - k as f32 * gap) / length;
            let q = v.to_screen(geometry::along(&path, at));
            // Bagian yang merah sama dengan bagian yang gagal, tersebar rata.
            let failed = (k as f32 * 0.618_034).fract() < s.fail_share();
            let color = if failed { level_color(Level::Full, t) } else { t.accent };
            let r = (3.6 * v.zoom).clamp(2.0, 6.0);
            p.circle(q, r, color, Stroke::new(1.0, t.paper));
        }
    }
}

const CARD: Vec2 = vec2(132.0, 52.0);

/// Di bawah komponennya; kalau ada yang ketutup, pindah ke atas atau ke samping.
fn card_spot(of: Rect, size: Vec2, gap: f32, taken: &[Rect]) -> Rect {
    let (c, away) = (of.center(), (of.size() + size) / 2.0 + Vec2::splat(gap));
    let spots = [vec2(0.0, away.y), vec2(0.0, -away.y), vec2(away.x, 0.0), vec2(-away.x, 0.0)]
        .map(|d| Rect::from_center_size(c + d, size));
    spots.into_iter().find(|r| !taken.iter().any(|t| t.intersects(*r))).unwrap_or(spots[0])
}

fn paint_card(p: &Painter, t: &Theme, r: Rect, k: f32, s: &NodeState, trend: Option<&VecDeque<f32>>) {
    let level = if s.dead() { Level::Full } else { s.level() };
    let ink = level_color(level, t);
    p.rect(r, 7.0 * k, t.panel, Stroke::new(1.0, t.line), StrokeKind::Inside);
    let inner = r.shrink2(vec2(8.0, 6.0) * k);
    let font = |size: f32| FontId::proportional(size * k);
    let main = match (s.sim.role, s.fullness()) {
        _ if s.dead() => tr("Down").to_owned(),
        (Role::Queue, _) => trf("{} waiting", &[&s.waiting]),
        (_, Some(g)) => trf("{}% busy", &[&format!("{:.0}", g * 100.0)]),
        _ => trf("{}/s", &[&count(s.stats.done)]),
    };
    p.text(inner.left_top(), Align2::LEFT_TOP, main, font(12.5), ink);
    if let Some(trend) = trend.filter(|t| t.len() > 1) {
        let area = Rect::from_min_max(pos2(inner.max.x - 34.0 * k, inner.min.y + 1.0), inner.max)
            .intersect(Rect::everything_above(inner.min.y + 14.0 * k));
        let floor = if s.fullness().is_some() { 1.0 } else { 0.001 };
        let top = trend.iter().copied().fold(floor, f32::max);
        let x = |i: usize| area.min.x + area.width() * i as f32 / (TREND - 1) as f32;
        let pts = trend.iter().enumerate().map(|(i, v)| pos2(x(i), area.max.y - area.height() * v / top));
        p.add(Shape::line(pts.collect(), Stroke::new(1.3 * k, ink)));
    }
    let line = inner.min.y + 18.0 * k;
    let (left, right) = match s.sim.role {
        _ if s.stats.failed > 0.0 => (
            duration(s.stats.p99),
            (trf("{}/s failing", &[&count(s.stats.failed)]), level_color(Level::Full, t)),
        ),
        Role::Queue => (String::new(), (trf("{}/s", &[&count(s.stats.done)]), t.muted)),
        _ if s.waiting > 0 => (duration(s.stats.p99), (trf("{} waiting", &[&s.waiting]), t.muted)),
        _ => (duration(s.stats.p99), (trf("{}/s", &[&count(s.stats.done)]), t.muted)),
    };
    p.text(pos2(inner.min.x, line), Align2::LEFT_TOP, left, font(10.5), t.muted);
    p.text(pos2(inner.max.x, line), Align2::RIGHT_TOP, right.0, font(10.5), right.1);
    if let Some(g) = s.fullness() {
        let bar = Rect::from_min_max(pos2(inner.min.x, inner.max.y - 4.0 * k), inner.max);
        p.rect_filled(bar, 2.0 * k, t.line);
        let full = Rect::from_min_size(bar.min, vec2(bar.width() * g, bar.height()));
        p.rect_filled(full, 2.0 * k, ink);
    }
}

impl App {
    pub fn toggle_simulation(&mut self) {
        if self.sim.take().is_none() {
            self.start_simulation();
        }
    }

    /// Yang lagi jalan selalu boleh dihentikan.
    pub fn can_simulate(&self) -> bool {
        self.sim.is_some() || Network::is_system(self.editor.elems())
    }

    fn start_simulation(&mut self) {
        // Petunjuk "tekan ini untuk menyimulasikan" sudah nggak perlu.
        self.toast = None;
        self.panels.style_tab = false;
        let net = Network::read(self.editor.elems());
        self.sim = Some(Run::new(net, 50.0, 1.0, self.editor.page));
        // Sisakan tempat untuk panelnya.
        self.editor.fit_next = true;
    }

    /// Buka contoh di halaman baru, supaya gambar orangnya nggak tersentuh.
    fn simulate_example(&mut self) {
        if !self.editor.elems().is_empty() {
            self.editor.add_page();
        }
        let elems = templates::online_store(&self.editor.style);
        self.insert_diagram(&elems);
        self.editor.selection.clear();
        self.start_simulation();
    }

    pub fn simulation_help(&mut self, ctx: &Context, t: &Theme) {
        let steps = [
            "Draw a client, like a user, a laptop, or a browser. It sends the requests.",
            "Point arrows from it to your servers, databases, and queues.",
            "Press Simulate, then raise the load until something turns red. That part breaks first.",
        ];
        let (mut example, mut close) = (false, false);
        let r = modal(ctx, "simulation-help", |ui| {
            ui.set_width(420.0);
            ui.label(RichText::new(tr("How simulating works")).size(16.0).strong());
            ui.label(tr("Simulating shows what happens to an app when many people use it at once."));
            ui.add_space(8.0);
            for (i, step) in steps.iter().enumerate() {
                ui.horizontal_top(|ui| {
                    ui.label(RichText::new(format!("{}.", i + 1)).strong().color(t.accent));
                    ui.add(Label::new(tr(step)).wrap());
                });
            }
            ui.add_space(4.0);
            let dots = tr("Moving dots are requests. Red ones failed.");
            ui.label(RichText::new(dots).size(12.0).color(t.muted));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let try_it = RichText::new(tr("Try the example")).color(t.paper);
                example = ui.add(Button::new(try_it).fill(t.accent)).clicked();
                close = ui.button(tr("Close")).clicked();
            });
        });
        if example {
            self.simulate_example();
        } else if !(close || r.should_close()) {
            self.dialog = Some(Dialog::Simulation);
        }
    }

    /// Jalankan satu frame, lalu lukis titik dan kartunya di atas kanvas.
    pub fn show_simulation(&mut self, ui: &Ui, t: &Theme) {
        // Tiap halaman diagramnya sendiri, jadi pindah halaman berarti selesai.
        self.sim.take_if(|run| run.page != self.editor.page);
        let Some(run) = &mut self.sim else { return };
        let ed = &self.editor;
        run.tick(Network::read(ed.elems()), ui.input(|i| i.stable_dt.min(0.1)));
        let p = &ui.painter_at(ed.canvas);
        let v = ed.view();
        paint_dots(ed, run, p, t);
        let k = v.zoom.clamp(0.85, 1.4);
        let mut taken: Vec<Rect> =
            ed.elems().iter().filter(|e| Sim::of(e).is_some()).map(|e| v.rect(ed.box_of(e))).collect();
        for (id, s) in &run.nodes {
            let (Some(e), Some(c)) = (ed.get(*id), ed.scene.get(*id)) else { continue };
            if let Some(g) = e.geo().filter(|_| s.dead() || s.level() > Level::Fine) {
                let pts = g.outline().iter().map(|q| v.to_screen(*q)).collect();
                let level = if s.dead() { Level::Full } else { s.level() };
                p.add(Shape::closed_line(pts, Stroke::new(3.0 * k, level_color(level, t))));
            }
            let bounds = v.rect(c.bounds);
            let card = card_spot(bounds, CARD * k, 7.0 * k, &taken);
            taken.push(card);
            paint_card(p, t, card, k, s, run.trend.get(id));
        }
        if run.playing {
            ui.ctx().request_repaint();
        }
    }

    pub fn simulation_panel(&mut self, ctx: &Context, t: &Theme) {
        let room = self.panel_room();
        let Some(mut run) = self.sim.take() else { return };
        let clear = self.editor.viewport;
        let at = pos2(clear.center().x, clear.max.y + room);
        let width = (clear.width() - 20.0).clamp(300.0, 640.0);
        let (mut stop, mut show, mut help) = (false, None, false);
        pill(ctx, "simulation", at, Align2::CENTER_BOTTOM, t, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let (icon, label) = if run.playing { (Icon::Pause, "Pause") } else { (Icon::Play, "Resume") };
                if IconButton::new(icon, label).show(ui, t).clicked() {
                    run.playing = !run.playing;
                }
                if IconButton::new(Icon::RotateLeft, "Start over").show(ui, t).clicked() {
                    run = Run::new(Network::read(self.editor.elems()), run.engine.load, run.speed, run.page);
                }
                ui.scope(|ui| {
                    ui.set_width(140.0);
                    if let Some(v) = text_choices(ui, &SPEEDS, Some(run.speed), t) {
                        run.speed = v;
                    }
                });
                ui.label(RichText::new(tr("Load")).size(12.0).color(t.muted));
                ui.spacing_mut().slider_width = (ui.available_width() - 158.0).max(40.0);
                let load = &mut run.engine.load;
                let bar = ui.add(Slider::new(load, 1.0..=HIGHEST).logarithmic(true).show_value(false));
                let drag = DragValue::new(load).range(1.0..=HIGHEST).speed(1.0).max_decimals(0);
                let value = ui.add_sized(vec2(70.0, 26.0), drag.suffix(tr("/s")));
                name(ui, bar.id, "Load");
                name(ui, value.id, "Requests per second");
                help = IconButton::new(Icon::Help, "How simulating works").show(ui, t).clicked();
                stop = IconButton::new(Icon::Close, "Stop simulating").show(ui, t).clicked();
            });
            let total = run.engine.total();
            let bad = level_color(Level::Full, t);
            let red = |v: f32| if v > 0.0 { bad } else { t.text };
            let lost = run.engine.lost();
            let numbers = [
                ("Finished", trf("{}/s", &[&count(total.done)]), t.text),
                ("Slowest 1%", duration(total.p99), t.text),
                ("Failing", trf("{}/s", &[&count(total.failed)]), red(total.failed)),
                ("Lost from queues", trf("{}/s", &[&count(lost)]), red(lost)),
            ];
            ui.columns(numbers.len(), |ui| {
                for (ui, (label, value, ink)) in ui.iter_mut().zip(numbers) {
                    ui.vertical_centered(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new(value).size(15.0).strong().color(ink));
                        ui.label(RichText::new(tr(label)).size(11.0).color(t.muted));
                    });
                }
            });
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                let find = Button::new(tr("Find the limit"));
                let find = ui.add(find).on_hover_text(tr("Raise the load until something gives"));
                if find.clicked() {
                    run.limit = Some(limit(&Network::read(self.editor.elems())));
                }
                let compare = ui.button(tr("Compare..."));
                let tip = tr("See what a change does, before and after");
                if compare.on_hover_text(tip).clicked() {
                    self.open_compare(run.engine.load);
                }
                let (text, about) = verdict(&self.editor, &run);
                if let Some(id) = about
                    && ui.button(tr("Show")).clicked()
                {
                    show = Some(id);
                }
                ui.add(egui::Label::new(RichText::new(text).size(12.0)).truncate());
            });
        });
        if let Some(id) = show {
            self.editor.selection = vec![id];
            self.editor.look_at(id);
        }
        if help {
            self.dialog = Some(Dialog::Simulation);
        }
        self.sim = (!stop).then_some(run);
    }

    /// Tinggi panel simulasi, yang nggak boleh ketutup diagram.
    pub fn panel_room(&self) -> f32 {
        if self.sim.is_some() { 124.0 } else { 0.0 }
    }

    /// Pengaturan simulasi untuk satu komponen.
    pub fn sim_form(&mut self, ui: &mut Ui, e: &Element, t: &Theme) {
        let Some(old) = Sim::of(e) else { return };
        let mut s = old;
        ui.label(RichText::new(title(e)).size(14.0).strong());
        row(ui, "Role", t, |ui| {
            let combo = ComboBox::from_id_salt("role").width(ui.available_width());
            let combo = combo.selected_text(tr(s.role.label())).show_ui(ui, |ui| {
                for r in Role::ALL {
                    if ui.selectable_label(s.role == *r, tr(r.label())).clicked() && s.role != *r {
                        s = r.defaults();
                    }
                }
            });
            name(ui, combo.response.id, "Role");
        });
        let number = |ui: &mut Ui, label: &str, tip: &str, drag: DragValue| {
            row(ui, label, t, |ui| {
                let r = ui.add_sized(vec2(84.0, 26.0), drag);
                name(ui, r.id, label);
                r.on_hover_text(tr(tip));
            })
        };
        if s.role != Role::Client {
            let copies = DragValue::new(&mut s.copies).range(1..=1000).speed(0.05);
            number(ui, "Copies", "How many of it there are", copies);
            let down = DragValue::new(&mut s.down).range(0..=s.copies).speed(0.05);
            number(ui, "Down", "How many copies are broken right now", down);
            s.down = s.down.min(s.copies);
        }
        if s.role.passes() {
            let pace = DragValue::new(&mut s.pace).range(1.0..=1_000_000.0).speed(10.0).max_decimals(0);
            number(ui, "Handles", "Requests one copy can pass on per second", pace.suffix(tr("/s")));
        }
        if s.role.works() {
            let slots = DragValue::new(&mut s.slots).range(1..=10_000).speed(0.1);
            number(ui, "Slots", "How much one copy can work on at the same time", slots);
            let ms = DragValue::new(&mut s.ms).range(0.1..=60_000.0).speed(0.5).max_decimals(1);
            number(ui, "Time", "Its own work for one request, on average", ms.suffix(" ms"));
        }
        if s.role.caches() {
            let mut percent = s.hit * 100.0;
            let hit = DragValue::new(&mut percent).range(0.0..=100.0).speed(0.5).max_decimals(0);
            number(ui, "Found", "Share of requests it can answer without going further", hit.suffix("%"));
            s.hit = percent / 100.0;
        }
        if s.role.works() || s.role == Role::Queue {
            let room = DragValue::new(&mut s.room).range(0..=1_000_000).speed(1.0);
            number(ui, "Room", "How many can wait before the rest are turned away", room);
        }
        if s.role == Role::Limiter {
            let rate = DragValue::new(&mut s.rate).range(1.0..=100_000.0).speed(1.0).max_decimals(0);
            number(
                ui,
                "Lets in",
                "Requests let through per second, by all copies together",
                rate.suffix(tr("/s")),
            );
        }
        if s.role == Role::Client {
            let rate = DragValue::new(&mut s.rate).range(0.0..=1000.0).speed(0.5).max_decimals(0);
            number(ui, "Share", "How much of the load this client sends, compared to the others", rate);
            let patience = DragValue::new(&mut s.patience).range(0.1..=600.0).speed(0.05).max_decimals(1);
            number(ui, "Waits", "Seconds before it gives up on an answer", patience.suffix(tr(" s")));
            let retries = DragValue::new(&mut s.retries).range(0..=10).speed(0.05);
            number(ui, "Retries", "How many times it tries again after a failure", retries);
        }
        if let Some(c) = s.capacity() {
            ui.add_space(4.0);
            let text = trf("Can finish about {} per second.", &[&count(c)]);
            ui.label(RichText::new(text).size(12.0).color(t.muted));
        }
        if e.sim.is_some_and(|s| s != s.role.defaults())
            && ui.button(tr("Back to the usual numbers")).clicked()
        {
            s = s.role.defaults();
        }
        if s != old
            && let Some(e) = self.editor.get_mut(e.id)
        {
            e.sim = Some(s);
        }
    }

    pub fn simulate_button(&mut self, ui: &mut Ui, t: &Theme) {
        if self.can_simulate() {
            self.command_icon(ui, t, Command::Simulate, Icon::Pulse);
        } else {
            let why = "Only for system diagrams: point an arrow from a client to a server or database";
            IconButton::new(Icon::Pulse, Command::Simulate.label()).disabled(why).show(ui, t);
        }
    }
}

/// Satu kalimat tentang keadaannya, dan komponen yang dimaksud.
fn verdict(ed: &Editor, run: &Run) -> (String, Option<Id>) {
    let called = |id: Id| ed.get(id).map(title).unwrap_or_default();
    if !run.engine.has_sources() {
        return (tr("Nothing sends requests yet. Point an arrow from a client to a service.").into(), None);
    }
    if let Some(l) = run.limit {
        let load = format!("{:.0}", l.load);
        return match l.gives {
            Some(id) => (
                trf("Holds up to about {} per second, then {} gives first.", &[&load, &called(id)]),
                Some(id),
            ),
            None => (trf("Nothing gives, even at {} per second.", &[&load]), None),
        };
    }
    if let Some((id, s)) = run.engine.culprit().and_then(|id| Some((id, run.state(id)?))) {
        let text = match s.sim.role {
            _ if s.dead() => trf("{} is down. Bring a copy back.", &[&called(id)]),
            r if r.passes() && s.busy > 0.97 => trf("{} can't keep up. Add copies.", &[&called(id)]),
            Role::Limiter => trf("{} is turning requests away on purpose.", &[&called(id)]),
            Role::Queue => trf("{} fills up faster than it empties. Add workers.", &[&called(id)]),
            _ => trf("{} is the bottleneck. Add copies or slots, or make it faster.", &[&called(id)]),
        };
        return (text, Some(id));
    }
    if let Some(id) = run.engine.too_slow() {
        let text = "Answers come after the client gives up. {} is the busiest.";
        return (trf(text, &[&called(id)]), Some(id));
    }
    let busiest = run
        .nodes
        .iter()
        .filter(|n| n.1.sim.role != Role::Client)
        .max_by(|a, b| a.1.busy.total_cmp(&b.1.busy));
    match busiest.filter(|n| n.1.level() == Level::Busy) {
        Some((id, _)) => (trf("Keeping up. {} is the busiest.", &[&called(*id)]), Some(*id)),
        None => (tr("Keeping up. Raise the load to see what gives first.").into(), None),
    }
}
