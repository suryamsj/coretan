//! Halaman pengaturan. Tiap perubahan langsung dipakai, jadi nggak ada tombol simpan.
use super::dialogs::{Dialog, modal};
use super::{App, Prefs, updates};
use crate::agent::ARGUMENT;
use crate::domain::Font;
use crate::lang::{Lang, tr, trf};
use crate::platform::update::VERSION;
use crate::ui::theme::{Skin, Theme, theme};
use crate::ui::widgets::{heading, text_choices};
use egui::{
    Align, Align2, Checkbox, Context, FontId, Layout, Rect, RichText, Role, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Appearance,
    Drawing,
    Language,
    Agents,
    Updates,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Appearance, Tab::Drawing, Tab::Language, Tab::Agents, Tab::Updates];

    fn label(self) -> &'static str {
        match self {
            Tab::Appearance => tr("Appearance"),
            Tab::Drawing => tr("Drawing"),
            Tab::Language => tr("Language"),
            Tab::Agents => tr("AI agents"),
            Tab::Updates => tr("Updates"),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    System,
    Light,
    Dark,
}

const NAV: f32 = 140.0;
const GAP: f32 = 24.0;

impl App {
    pub fn settings(&mut self, ctx: &Context, t: &Theme, mut tab: Tab) {
        self.prefs.snap = self.editor.snap;
        let old = self.prefs;
        let mut new = old;
        let status = self.agents_can_enter().then(|| self.agent_status());
        let status = status.or(self.agents.problem.is_some().then(|| self.agent_status()));
        let mut copied = false;
        let (state, mut asked) = (self.updates.as_ref().map(|u| u.state()), None);
        let program = self.agents.program.display().to_string();
        let screen = ctx.content_rect().size();
        let size = vec2(640f32.min(screen.x - 80.0), 400f32.min(screen.y - 80.0));
        let r = modal(ctx, "settings", |ui| {
            let (area, _) = ui.allocate_exact_size(size, Sense::hover());
            let split = area.min.x + NAV;
            let left = Rect::from_min_max(area.min, pos2(split, area.max.y));
            let right = Rect::from_min_max(pos2(split + GAP, area.min.y), area.max);
            ui.painter().vline(split + GAP / 2.0, area.y_range(), Stroke::new(1.0, t.line));
            let part = |r: Rect, id: &'static str| egui::UiBuilder::new().max_rect(r).id_salt(id);
            let close = ui.scope_builder(part(left, "nav"), |ui| nav(ui, &mut tab, t)).inner;
            ui.scope_builder(part(right, "page"), |ui| {
                ScrollArea::vertical().id_salt(tab.label()).auto_shrink(false).show(ui, |ui| {
                    ui.label(RichText::new(tab.label()).size(16.0).strong());
                    match tab {
                        Tab::Appearance => appearance(ui, &mut new, t),
                        Tab::Drawing => drawing(ui, &mut new, t),
                        Tab::Language => language(ui, &mut new, t),
                        Tab::Agents => copied = agents(ui, &mut new, status.as_deref(), &program, t),
                        Tab::Updates => asked = updates::page(ui, &mut new, state.as_ref(), t),
                    }
                });
            });
            close
        });
        if copied {
            self.notify(tr("Copied"));
        }
        if new != old {
            self.change_prefs(ctx, new);
        }
        if !(r.inner || r.should_close()) {
            self.dialog = Some(Dialog::Settings(tab));
        }
        if let Some(a) = asked {
            self.answer_updates(ctx, a);
        }
    }

    /// Pilihan alat gambar yang lagi dipakai cuma diganti kalau pengaturannya memang diubah.
    fn change_prefs(&mut self, ctx: &Context, new: Prefs) {
        let old = self.prefs;
        let style = (self.editor.style.sketch, self.editor.style.font);
        self.set_prefs(ctx, new);
        if new.sketch == old.sketch {
            self.editor.style.sketch = style.0;
        }
        if new.font == old.font {
            self.editor.style.font = style.1;
        }
    }
}

/// Daftar bagian di kiri. Return true kalau tombol tutup diklik.
fn nav(ui: &mut Ui, tab: &mut Tab, t: &Theme) -> bool {
    ui.label(RichText::new(tr("Settings")).size(16.0).strong());
    ui.add_space(6.0);
    for item in Tab::ALL {
        let on = *tab == item;
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
        let (bg, ink) = match (on, resp.hovered()) {
            (true, _) => (t.tint, t.accent),
            (_, true) => (t.raised, t.text),
            _ => (egui::Color32::TRANSPARENT, t.text),
        };
        let line = if resp.has_focus() { Stroke::new(1.5, t.accent) } else { Stroke::NONE };
        ui.painter().rect(r, 8.0, bg, line, StrokeKind::Inside);
        let at = r.left_center() + vec2(10.0, 0.0);
        ui.painter().text(at, Align2::LEFT_CENTER, item.label(), FontId::proportional(13.5), ink);
        resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, item.label()));
        if resp.clicked() {
            *tab = item;
        }
    }
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        let close = ui.button(tr("Close")).clicked();
        let version = trf("Version {}", &[&VERSION]);
        ui.label(RichText::new(version).size(12.0).color(t.muted));
        close
    })
    .inner
}

pub fn note(ui: &mut Ui, text: &str, t: &Theme) {
    ui.add_space(4.0);
    ui.add(egui::Label::new(RichText::new(text).size(12.0).color(t.muted)).wrap());
}

fn appearance(ui: &mut Ui, p: &mut Prefs, t: &Theme) {
    heading(ui, "Mode", t);
    let modes = [(Mode::System, tr("System")), (Mode::Light, tr("Light")), (Mode::Dark, tr("Dark"))];
    let now = match (p.follow_system, p.dark) {
        (true, _) => Mode::System,
        (_, true) => Mode::Dark,
        (_, false) => Mode::Light,
    };
    if let Some(m) = text_choices(ui, &modes, Some(now), t) {
        p.follow_system = m == Mode::System;
        // Untuk "ikut sistem", keadaannya dibaca di awal frame berikutnya.
        p.dark = if p.follow_system { p.dark } else { m == Mode::Dark };
    }
    heading(ui, "Theme", t);
    const COLUMNS: usize = 3;
    let gap = 10.0;
    let width = (ui.available_width() - gap * (COLUMNS - 1) as f32) / COLUMNS as f32;
    for line in Skin::ALL.chunks(COLUMNS) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for skin in line {
                if skin_card(ui, *skin, p.skin == *skin, width, t) {
                    p.skin = *skin;
                }
            }
        });
    }
    note(ui, tr("Theme colors change the app, not your exported files."), t);
}

/// Contoh kecil: kanvas, panel, dan warna utamanya.
fn skin_card(ui: &mut Ui, skin: Skin, on: bool, width: f32, t: &Theme) -> bool {
    const PICTURE: f32 = 74.0;
    let (r, resp) = ui.allocate_exact_size(vec2(width, PICTURE + 26.0), Sense::click());
    let s = theme(skin, t.dark);
    let area = Rect::from_min_size(r.min, vec2(width, PICTURE));
    let line = match (on, resp.hovered() || resp.has_focus()) {
        (true, _) => Stroke::new(2.0, t.accent),
        (_, true) => Stroke::new(1.5, t.muted),
        _ => Stroke::new(1.0, t.line),
    };
    let p = ui.painter().with_clip_rect(area);
    p.rect_filled(area, 9.0, s.paper);
    let thin = Stroke::new(1.0, s.line);
    let rail = Rect::from_min_size(area.min + vec2(8.0, 10.0), vec2(16.0, PICTURE - 20.0));
    p.rect(rail, 4.0, s.panel, thin, StrokeKind::Inside);
    p.rect_filled(Rect::from_min_size(rail.min + vec2(3.0, 3.0), vec2(10.0, 10.0)), 3.0, s.accent);
    for i in 0..2 {
        let at = rail.min + vec2(4.0, 19.0 + i as f32 * 12.0);
        p.rect_filled(Rect::from_min_size(at, vec2(8.0, 6.0)), 2.0, s.raised);
    }
    let middle = area.center() + vec2(12.0, 0.0);
    let a = Rect::from_center_size(middle - vec2(30.0, 0.0), vec2(32.0, 24.0));
    let b = Rect::from_center_size(middle + vec2(30.0, 0.0), vec2(32.0, 24.0));
    p.rect(a, 5.0, s.tint, Stroke::new(1.5, s.accent), StrokeKind::Inside);
    p.line_segment([a.right_center(), b.left_center()], Stroke::new(1.5, s.text));
    p.rect_stroke(b, 5.0, Stroke::new(1.5, s.text), StrokeKind::Inside);
    ui.painter().rect_stroke(area, 9.0, line, StrokeKind::Inside);
    let ink = if on { t.accent } else { t.text };
    let at = pos2(area.center().x, area.max.y + 12.0);
    ui.painter().text(at, Align2::CENTER_CENTER, tr(skin.label()), FontId::proportional(12.5), ink);
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, tr(skin.label())));
    resp.clicked()
}

fn drawing(ui: &mut Ui, p: &mut Prefs, t: &Theme) {
    heading(ui, "New shapes", t);
    let looks = [(0, tr("Clean")), (1, tr("Sketch")), (2, tr("Messy"))];
    if let Some(v) = text_choices(ui, &looks, Some(p.sketch), t) {
        p.sketch = v;
    }
    heading(ui, "Font", t);
    let fonts = [(Font::Hand, tr("Handwriting")), (Font::Sans, tr("Regular")), (Font::Mono, tr("Monospace"))];
    if let Some(v) = text_choices(ui, &fonts, Some(p.font), t) {
        p.font = v;
    }
    note(ui, tr("Used for what you draw next. Shapes you already have stay as they are."), t);
    ui.add_space(6.0);
    heading(ui, "Canvas", t);
    ui.add(Checkbox::new(&mut p.grid, tr("Show grid dots")));
    ui.add(Checkbox::new(&mut p.snap, tr("Snap to grid")));
}

fn language(ui: &mut Ui, p: &mut Prefs, t: &Theme) {
    ui.add_space(8.0);
    let all = [(Lang::English, "English"), (Lang::Indonesian, "Bahasa Indonesia")];
    if let Some(v) = text_choices(ui, &all, Some(p.lang), t) {
        p.lang = v;
    }
}

/// Return true kalau ada yang disalin.
fn agents(ui: &mut Ui, p: &mut Prefs, status: Option<&str>, program: &str, t: &Theme) -> bool {
    ui.add_space(8.0);
    ui.add(Checkbox::new(&mut p.agents, tr("Let AI agents work in Coretan")));
    note(
        ui,
        tr(
            "An agent such as Claude can then read, draw, and change the diagram you have open. You see it happen, and Undo takes it back. Only apps on this computer can connect, but the agent may send what it reads to its AI provider.",
        ),
        t,
    );
    if let Some(s) = status.filter(|_| p.agents) {
        note(ui, s, t);
    }
    if !p.agents || program.is_empty() {
        return false;
    }
    let config =
        serde_json::json!({ "mcpServers": { "coretan": { "command": program, "args": [ARGUMENT] } } });
    let config = serde_json::to_string_pretty(&config).unwrap_or_default();
    let command = format!("claude mcp add --scope user coretan \"{program}\" {ARGUMENT}");
    heading(ui, "Claude Code", t);
    let place = match std::env::consts::OS {
        "macos" => tr("Paste this once in the Terminal app."),
        "windows" => tr("Paste this once in PowerShell or Command Prompt."),
        _ => tr("Paste this once in a terminal."),
    };
    note(ui, place, t);
    let first = snippet(ui, &command, "Copy the command", t);
    heading(ui, "Other apps", t);
    note(ui, tr("Add this to the app's MCP settings, then restart the app."), t);
    let second = snippet(ui, &config, "Copy the settings", t);
    first || second
}

fn snippet(ui: &mut Ui, text: &str, copy: &str, t: &Theme) -> bool {
    ui.add_space(4.0);
    egui::Frame::new().fill(t.raised).corner_radius(8).inner_margin(10).show(ui, |ui| {
        ui.set_width(ui.available_width() - 14.0);
        ui.add(egui::Label::new(RichText::new(text).monospace().size(12.0)).wrap().selectable(true));
    });
    ui.add_space(4.0);
    let clicked = ui.button(tr(copy)).clicked();
    if clicked {
        ui.ctx().copy_text(text.to_owned());
    }
    ui.add_space(6.0);
    clicked
}
