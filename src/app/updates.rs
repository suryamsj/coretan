//! Pembaruan dari sisi tampilan: kapan dicari, diberitahukan, dan dipasang.
use super::settings::note;
use super::{App, Dialog, Pending, Prefs, Tab};
use crate::lang::{tr, trf};
use crate::platform::recovery::Recovery;
use crate::platform::update::{RELEASES, State};
use crate::ui::theme::Theme;
use egui::{Align2, Area, Button, Checkbox, Context, Frame, Id, Margin, Order, RichText, Stroke, Ui};

/// Yang diklik orangnya.
#[derive(Clone, Copy, PartialEq)]
pub enum Ask {
    Check,
    Restart,
    Page,
}

pub fn state_text(s: &State) -> String {
    match s {
        State::Idle => String::new(),
        State::Checking => tr("Checking...").into(),
        State::Current => tr("You have the latest version.").into(),
        State::Downloading(v, part) => {
            trf("Downloading version {}: {}%", &[v, &((part * 100.0).round() as u32)])
        }
        State::Ready(v, _) => trf("Version {} is ready. It installs when you close Coretan.", &[v]),
        State::ByHand(v) => trf("Version {} is out, but this copy of Coretan can't replace itself.", &[v]),
        State::Failed(e) => trf("Could not check for updates: {}", &[e]),
    }
}

/// Isi tab Updates di pengaturan.
pub fn page(ui: &mut Ui, p: &mut Prefs, state: Option<&State>, t: &Theme) -> Option<Ask> {
    ui.add_space(8.0);
    ui.add(Checkbox::new(&mut p.updates, tr("Update Coretan automatically")));
    note(
        ui,
        tr(
            "Coretan asks GitHub once a day if there is a new version, downloads it, and installs it when you close the app. Your diagrams are never sent.",
        ),
        t,
    );
    ui.add_space(10.0);
    let text = state.map(state_text).unwrap_or_default();
    if !text.is_empty() {
        ui.add(egui::Label::new(text).wrap());
        ui.add_space(6.0);
    }
    let (label, ask) = match state {
        None | Some(State::ByHand(_)) => ("Open the download page", Ask::Page),
        Some(State::Ready(..)) => ("Restart and update", Ask::Restart),
        _ => ("Check now", Ask::Check),
    };
    let busy = matches!(state, Some(State::Checking | State::Downloading(..)));
    ui.add_enabled(!busy, Button::new(tr(label))).clicked().then_some(ask)
}

impl App {
    /// Dipanggil tiap frame.
    pub fn keep_updated(&mut self, ctx: &Context) {
        if self.prefs.updates && self.updates.as_ref().is_some_and(|u| u.is_due()) {
            self.check_updates(ctx);
        }
    }

    pub fn check_updates(&mut self, ctx: &Context) {
        if let Some(u) = &mut self.updates {
            let waker = ctx.clone();
            u.check(move || waker.request_repaint());
        }
    }

    pub fn open_updates(&mut self, ctx: &Context) {
        self.check_updates(ctx);
        self.dialog = Some(Dialog::Settings(Tab::Updates));
    }

    pub fn answer_updates(&mut self, ctx: &Context, ask: Ask) {
        match ask {
            Ask::Check => self.check_updates(ctx),
            Ask::Page => ctx.open_url(egui::OpenUrl::new_tab(format!("{RELEASES}/latest"))),
            Ask::Restart if !self.only_window() => {
                self.notify(tr("Close the other Coretan windows first"));
            }
            Ask::Restart => {
                self.dialog = None;
                self.relaunch = true;
                self.request(ctx, Pending::Close);
            }
        }
    }

    fn only_window(&self) -> bool {
        self.session.recovery.as_ref().is_none_or(Recovery::alone)
    }

    /// Kartu kecil di atas kanvas, sampai dijawab.
    pub fn show_update(&mut self, ctx: &Context, t: &Theme) {
        let Some(State::Ready(version, _)) = self.updates.as_ref().map(|u| u.state()) else { return };
        if self.later || self.has_dialog() || self.find.is_some() {
            return;
        }
        let at = egui::pos2(self.editor.viewport.center().x, self.editor.canvas.min.y + 12.0);
        let area = Area::new(Id::unique("update")).order(Order::Foreground).pivot(Align2::CENTER_TOP);
        let asked = area.fixed_pos(at).show(ctx, |ui| {
            let frame = Frame::new().fill(t.panel).stroke(Stroke::new(1.0, t.line)).corner_radius(10);
            let inside = frame.inner_margin(Margin::symmetric(14, 8)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(trf("Coretan {} is ready", &[&version]));
                    ui.add_space(6.0);
                    let go =
                        Button::new(RichText::new(tr("Restart and update")).color(t.paper)).fill(t.accent);
                    let go = ui.add(go).clicked();
                    let later = ui.button(tr("Later")).on_hover_text(tr("Installs when you close Coretan"));
                    (go, later.clicked())
                })
            });
            inside.inner.inner
        });
        match asked.inner {
            (true, _) => self.answer_updates(ctx, Ask::Restart),
            (_, true) => self.later = true,
            _ => {}
        }
    }

    /// Paling akhir, setelah kerjaannya aman di disk. Jendela lain yang masih terbuka jangan diganggu;
    /// nanti giliran yang terakhir ditutup.
    pub fn install_update(&mut self) {
        if let Some(u) = self.updates.as_ref().filter(|_| self.only_window())
            && let Err(e) = u.install(self.relaunch)
        {
            eprintln!("{e}");
        }
    }
}
