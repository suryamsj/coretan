//! Menjalankan perintah, dari mana pun datangnya.
use super::panels::{self, notes::Tool};
use super::{App, Dialog, Pending, Tab};
use crate::command::{Command, Status};
use crate::domain::layout::Flow;
use crate::domain::notes::Mark;
use crate::lang::{Lang, tr, trf};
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
        self.session.pending.is_some() || self.dialog.is_some() || self.show.is_some()
    }

    pub fn tidy(&mut self, flow: Flow) {
        let whole = self.editor.selection.len() < 2;
        if self.editor.tidy(flow) {
            // Bentuk halamannya bisa berubah jauh, jadi tampilkan semuanya lagi.
            self.editor.fit_next |= whole;
        } else {
            self.notify(tr("Connect some shapes first, then tidy up"));
        }
    }

    pub fn status(&self, ctx: &Context, c: Command) -> Status {
        let ed = &self.editor;
        let selected = !ed.selection.is_empty();
        let typing = self.is_typing(ctx);
        let usable = match c {
            Command::Undo | Command::Redo | Command::Cut | Command::Copy if typing => true,
            Command::Recent(i) => usize::from(i) < self.session.recent.len(),
            Command::ClearRecent => !self.session.recent.is_empty(),
            Command::Undo => ed.can_undo(),
            Command::Redo => ed.can_redo(),
            Command::AutoLayout => ed.selected().any(crate::domain::stackable),
            Command::RemoveAutoLayout => ed.selected().any(|e| e.stack.is_some()),
            Command::TidyDown | Command::TidyAcross => ed.elems().iter().any(|e| e.connector().is_some()),
            Command::Simulate => self.can_simulate(),
            Command::LogosByName => !ed.elems().is_empty(),
            Command::Locked => selected,
            Command::UnlockAll => ed.elems().iter().any(|e| e.locked),
            Command::Delete => !ed.movable().is_empty(),
            Command::SaveTemplate => self.library.is_some() && !ed.elems().is_empty(),
            Command::Versions | Command::Recover => self.versions.is_some(),
            Command::Updates => self.updates.is_some(),
            Command::CopyImage | Command::CopyMermaid => !ed.elems().is_empty(),
            Command::ExportPdf => ed.doc.pages.iter().any(|p| !p.is_blank()),
            Command::ExportDrawio | Command::Present | Command::PresentSteps => {
                ed.doc.pages.iter().any(|p| !p.elements.is_empty())
            }
            Command::Cut
            | Command::Copy
            | Command::Duplicate
            | Command::Group
            | Command::Ungroup
            | Command::ToFront
            | Command::Forward
            | Command::Backward
            | Command::ToBack
            | Command::FitSelection => selected,
            Command::ExportPng
            | Command::ExportPngTransparent
            | Command::ExportSvg
            | Command::ExportExcalidraw => !ed.elems().is_empty(),
            _ => true,
        };
        let checked = match c {
            Command::Locked => selected && ed.selected().all(|e| e.locked),
            Command::LeftSidebar => self.prefs.left,
            Command::RightSidebar => self.prefs.right,
            Command::Notes => self.prefs.notes,
            Command::DarkMode => self.prefs.dark,
            Command::English => self.prefs.lang == Lang::English,
            Command::Indonesian => self.prefs.lang == Lang::Indonesian,
            Command::Snap => ed.snap,
            Command::Simulate => self.sim.is_some(),
            _ => false,
        };
        // Kotak teks di dalam dialog tetap butuh copy dan paste.
        let free = !self.has_dialog() || typing && c.edits_text() || c == Command::Quit;
        let enabled = usable && (!typing || c.while_typing()) && free;
        Status { enabled, checked }
    }

    pub fn run(&mut self, ctx: &Context, c: Command) {
        if !self.status(ctx, c).enabled {
            return;
        }
        // Cmd+B di catatan artinya tebal. Kalau Cmd-nya nggak ditekan, perintahnya diklik dari menu.
        if c == Command::LeftSidebar && ctx.input(|i| i.modifiers.command) && panels::notes::is_writing(ctx) {
            self.panels.writing.tool = Some(Tool::Mark(Mark::Bold));
            return;
        }
        let center = self.editor.viewport.center();
        let ed = &mut self.editor;
        match c {
            Command::New => self.request(ctx, Pending::New),
            Command::Open => self.request(ctx, Pending::Open(None)),
            Command::Recent(i) => self.open_recent(ctx, i.into()),
            Command::ClearRecent => self.session.recent.clear(),
            Command::Tour => self.start_tour(),
            Command::Updates => self.open_updates(ctx),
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
            Command::Locked => {
                let all = ed.selected().all(|e| e.locked);
                ed.set_locked(!all);
            }
            Command::UnlockAll => ed.unlock_all(),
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
            Command::Notes => self.toggle_notes(),
            Command::DarkMode => self.set_dark(ctx, !self.prefs.dark),
            Command::English => self.set_lang(Lang::English),
            Command::Indonesian => self.set_lang(Lang::Indonesian),
            Command::Settings => self.dialog = Some(Dialog::Settings(Tab::Appearance)),
            Command::Shortcuts => self.dialog = Some(Dialog::Help),
            Command::SaveTemplate => self.open_save_template(),
            Command::Versions => self.open_versions(),
            Command::Recover => self.open_drafts(),
            Command::Find => self.open_find(),
            Command::Templates => self.open_gallery(ctx),
            Command::FromText => self.open_text_box(),
            Command::CopyImage => self.copy_image(ctx),
            Command::CopyMermaid => self.copy_mermaid(ctx),
            Command::ExportPdf => self.export_pdf(ctx),
            Command::ExportDrawio => self.export_drawio(ctx),
            Command::ExportExcalidraw => self.export_excalidraw(ctx),
            Command::Present => self.start_show(ctx, false),
            Command::PresentSteps => self.start_show(ctx, true),
            Command::Simulate => self.toggle_simulation(),
            Command::LogosByName => {
                let text = match self.editor.logos_by_name() {
                    0 => tr("No shape is named after a logo Coretan knows").to_owned(),
                    1 => tr("Added 1 logo").to_owned(),
                    n => trf("Added {} logos", &[&n]),
                };
                self.notify(text);
            }
            Command::AutoLayout => {
                self.editor.wrap_in_stack();
            }
            Command::RemoveAutoLayout => ed.unstack(),
            Command::TidyDown => self.tidy(Flow::Down),
            Command::TidyAcross => self.tidy(Flow::Right),
        }
    }
}
