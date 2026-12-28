//! Menjalankan perintah, dari mana pun datangnya.
use super::{App, Pending};
use crate::command::{Command, Status};
use egui::{Context, Event, ViewportCommand};

/// Ketukan tombol yang setara, untuk perintah yang dimengerti kotak teks.
pub fn as_typing(c: Command) -> Option<Event> {
    match c {
        Command::Undo | Command::Redo | Command::SelectAll => {
            let s = c.shortcut()?;
            Some(Event::Key {
                key: s.logical_key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: s.modifiers,
            })
        }
        _ => None,
    }
}

impl App {
    fn is_typing(&self, ctx: &Context) -> bool {
        self.editor.editing.is_some() || ctx.egui_wants_keyboard_input()
    }

    pub fn has_dialog(&self) -> bool {
        self.session.pending.is_some() || self.show_help
    }

    pub fn status(&self, ctx: &Context, c: Command) -> Status {
        let ed = &self.editor;
        let selected = !ed.selection.is_empty();
        let typing = self.is_typing(ctx);
        let usable = match c {
            Command::Undo | Command::Redo | Command::Cut | Command::Copy if typing => true,
            Command::Undo => ed.can_undo(),
            Command::Redo => ed.can_redo(),
            Command::Cut
            | Command::Copy
            | Command::Duplicate
            | Command::Delete
            | Command::Group
            | Command::Ungroup
            | Command::ToFront
            | Command::Forward
            | Command::Backward
            | Command::ToBack
            | Command::FitSelection => selected,
            Command::ExportPng | Command::ExportPngTransparent | Command::ExportSvg => !ed.elems().is_empty(),
            _ => true,
        };
        let checked = match c {
            Command::LeftSidebar => self.prefs.left,
            Command::RightSidebar => self.prefs.right,
            Command::DarkMode => self.prefs.dark,
            Command::Snap => ed.snap,
            _ => false,
        };
        let enabled = usable && (!typing || c.while_typing()) && !self.has_dialog();
        Status { enabled, checked }
    }

    pub fn run(&mut self, ctx: &Context, c: Command) {
        if !self.status(ctx, c).enabled {
            return;
        }
        let center = self.editor.viewport.center();
        let ed = &mut self.editor;
        match c {
            Command::New => self.request(ctx, Pending::New),
            Command::Open => self.request(ctx, Pending::Open(None)),
            Command::Save => {
                self.save_file(false);
            }
            Command::SaveAs => {
                self.save_file(true);
            }
            Command::InsertImage => self.pick_images(),
            Command::ExportPng => self.export(true, true),
            Command::ExportPngTransparent => self.export(true, false),
            Command::ExportSvg => self.export(false, true),
            Command::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            Command::Undo if self.canvas.is_idle() => ed.step_history(true),
            Command::Redo if self.canvas.is_idle() => ed.step_history(false),
            Command::Undo | Command::Redo => {}
            // Lewat sistem, jadi jalannya sama untuk kanvas maupun kotak teks.
            Command::Cut => ctx.send_viewport_cmd(ViewportCommand::RequestCut),
            Command::Copy => ctx.send_viewport_cmd(ViewportCommand::RequestCopy),
            Command::Paste => ctx.send_viewport_cmd(ViewportCommand::RequestPaste),
            Command::Duplicate => ed.duplicate(),
            Command::Delete => ed.delete_selection(),
            Command::SelectAll => ed.select_all(),
            Command::Group => ed.group(true),
            Command::Ungroup => ed.group(false),
            Command::ToFront => ed.reorder(2),
            Command::Forward => ed.reorder(1),
            Command::Backward => ed.reorder(-1),
            Command::ToBack => ed.reorder(-2),
            Command::ZoomIn => ed.zoom_by(1.2, center),
            Command::ZoomOut => ed.zoom_by(1.0 / 1.2, center),
            Command::ZoomReset => ed.zoom_by(1.0 / ed.view().zoom, center),
            Command::FitPage => ed.fit(false),
            Command::FitSelection => ed.fit(true),
            Command::Snap => ed.snap = !ed.snap,
            Command::LeftSidebar => self.prefs.left = !self.prefs.left,
            Command::RightSidebar => self.prefs.right = !self.prefs.right,
            Command::DarkMode => self.set_dark(ctx, !self.prefs.dark),
            Command::Shortcuts => self.show_help = true,
        }
    }
}
