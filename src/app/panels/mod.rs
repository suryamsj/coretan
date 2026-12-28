//! Panel di sekeliling kanvas.
mod columns;
mod inspector;
mod menu_bar;
mod palette;
mod statusbar;
mod toolbar;

use super::App;
use crate::ui::theme::Theme;
use egui::{Frame, Margin, Panel, Ui};

/// State yang cuma dipakai panel.
#[derive(Default)]
pub struct Panels {
    /// Isi kotak pencarian shape.
    pub search: String,
    /// Halaman yang lagi diganti namanya.
    renaming: Option<(usize, String)>,
}

impl App {
    pub fn show_panels(&mut self, ui: &mut Ui, t: &Theme) {
        let bar = |x, y| Frame::new().fill(t.panel).inner_margin(Margin::symmetric(x, y));
        Panel::top("top").frame(bar(10, 6)).show(ui, |ui| self.toolbar(ui, t));
        Panel::bottom("bottom").frame(bar(10, 4)).show(ui, |ui| self.statusbar(ui, t));

        // Bisa dilebarkan, ditutup dengan menarik tepinya sampai mentok, dan dibuka lagi dari tepi layar.
        let (mut left, mut right) = (self.prefs.left, self.prefs.right);
        Panel::left("palette")
            .resizable(true)
            .default_size(166.0)
            .size_range(112.0..=420.0)
            .frame(bar(8, 6))
            .show_collapsible(ui, &mut left, |ui| self.palette(ui, t));
        Panel::right("inspector")
            .resizable(true)
            .default_size(236.0)
            .size_range(200.0..=420.0)
            .frame(bar(12, 4))
            .show_collapsible(ui, &mut right, |ui| self.inspector(ui, t));
        (self.prefs.left, self.prefs.right) = (left, right);
    }
}
