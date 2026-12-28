//! Keyboard dan clipboard saat kanvas yang aktif.
use super::{App, Dialog, text_box};
use crate::command::Command;
use crate::domain::{ShapeKind, Side};
use crate::editor::{GRID, Tool};
use crate::formats::{image_file, text};
use crate::lang::trf;
use egui::{Context, Event, Key, vec2};

/// Tombol tunggal untuk memilih alat.
fn tool_for(key: Key) -> Option<Tool> {
    Some(match key {
        Key::V | Key::Num1 => Tool::Select,
        Key::H => Tool::Hand,
        Key::R | Key::Num2 => Tool::Shape(ShapeKind::Rounded),
        Key::D | Key::Num3 => Tool::Shape(ShapeKind::Diamond),
        Key::O | Key::Num4 => Tool::Shape(ShapeKind::Ellipse),
        Key::A | Key::Num5 => Tool::Arrow,
        Key::L | Key::Num6 => Tool::Line,
        Key::P | Key::Num7 => Tool::Draw,
        Key::T | Key::Num8 => Tool::Shape(ShapeKind::Text),
        Key::E | Key::Num0 => Tool::Eraser,
        _ => return None,
    })
}

impl App {
    pub fn keyboard(&mut self, ctx: &Context) {
        if self.has_dialog() {
            return;
        }
        let typing = ctx.egui_wants_keyboard_input() || self.editor.editing.is_some();
        for event in ctx.input(|i| i.events.clone()) {
            match event {
                Event::Key { key, pressed: true, modifiers: m, repeat, .. } if m.command => {
                    let side = match key {
                        Key::ArrowUp => Some(Side::Top),
                        Key::ArrowRight => Some(Side::Right),
                        Key::ArrowDown => Some(Side::Bottom),
                        Key::ArrowLeft => Some(Side::Left),
                        _ => None,
                    };
                    if let Some(side) = side.filter(|_| !typing) {
                        if self.editor.add_towards(side) {
                            ctx.input_mut(|i| i.events.clear());
                        }
                        break;
                    }
                    if let Some(c) = Command::from_key(key, m.shift) {
                        self.command_key(ctx, c, typing, repeat);
                    }
                }
                // Fokusnya sudah keburu dipindah egui di awal frame, jadi yang dilihat keadaan sebelumnya:
                // Tab tetap untuk pindah tombol kalau orangnya lagi menyusuri panel.
                Event::Key { key: Key::Tab, pressed: true, modifiers: m, .. }
                    if !self.panel_focus && self.editor.editing.is_none() =>
                {
                    let ed = &mut self.editor;
                    let grown = if m.shift { ed.add_sibling() } else { ed.add_child() };
                    if grown {
                        // Jangan sampai ketukan yang sama dibaca lagi oleh kotak teks yang baru dibuka.
                        ctx.input_mut(|i| i.events.clear());
                        break;
                    }
                }
                _ if typing => {}
                Event::Key { key, pressed: true, modifiers, .. } => self.plain_key(key, modifiers.shift),
                Event::Copy => self.copy(ctx),
                Event::Cut => {
                    self.copy(ctx);
                    self.editor.delete_selection();
                }
                Event::Paste(text) => {
                    let at = self.paste_point(ctx);
                    self.paste_text(&text, at);
                }
                Event::PasteImage(img) => {
                    let at = self.paste_point(ctx);
                    let res = image_file::from_color_image(&img).and_then(|b| self.add_image(&b, at));
                    if let Err(e) = res {
                        self.notify(trf("Could not paste the image: {}", &[&e]));
                    }
                }
                _ => {}
            }
        }
    }

    fn command_key(&mut self, ctx: &Context, c: Command, typing: bool, repeat: bool) {
        // Clipboard datang sebagai event sendiri; saat mengetik, kotak teks yang mengurus sisanya.
        let clipboard = matches!(c, Command::Cut | Command::Copy | Command::Paste);
        let opens_dialog = matches!(c, Command::New | Command::Open | Command::Save | Command::SaveAs);
        if !(clipboard || typing && c.edits_text() || repeat && opens_dialog) {
            self.run(ctx, c);
        }
    }

    fn copy(&self, ctx: &Context) {
        if let Some(text) = self.editor.copy() {
            ctx.copy_text(text);
        }
    }

    /// Teks Mermaid atau SQL yang utuh langsung jadi diagram; selain itu ditempel apa adanya.
    fn paste_text(&mut self, pasted: &str, at: egui::Pos2) {
        match text::read(pasted) {
            Some(Ok(p)) => {
                self.insert_diagram(&p.elements(&self.editor.style));
                self.notify(trf("Pasted as {}", &[&text_box::summary(&p)]));
            }
            _ => self.editor.paste(pasted, at),
        }
    }

    /// Di bawah kursor, atau di tengah kanvas kalau kursornya di luar.
    fn paste_point(&self, ctx: &Context) -> egui::Pos2 {
        let area = self.editor.viewport;
        let p = ctx.input(|i| i.pointer.hover_pos()).filter(|p| self.editor.canvas.contains(*p));
        self.editor.view().to_world(p.unwrap_or(area.center()))
    }

    fn plain_key(&mut self, key: Key, shift: bool) {
        let ed = &mut self.editor;
        let step = match (shift, ed.snap) {
            (true, _) => 50.0,
            (_, true) => GRID,
            _ => 1.0,
        };
        let mut nudge = |x: f32, y: f32| {
            if ed.step_in_stack(x, y) {
                return;
            }
            let ids = ed.page_ref().with_contents(&ed.movable());
            ed.shift(&ids, vec2(x, y) * step);
        };
        match key {
            Key::ArrowLeft => nudge(-1.0, 0.0),
            Key::ArrowRight => nudge(1.0, 0.0),
            Key::ArrowUp => nudge(0.0, -1.0),
            Key::ArrowDown => nudge(0.0, 1.0),
            Key::Delete | Key::Backspace => ed.delete_selection(),
            Key::Escape => {
                ed.selection.clear();
                self.pick_tool(Tool::Select);
            }
            Key::Enter | Key::F2 => {
                if let Some(id) = ed.single().filter(|e| !e.locked).map(|e| e.id) {
                    ed.start_edit(id);
                }
            }
            // Dengan Shift, "1" bisa dilaporkan sebagai "!".
            Key::Exclamationmark => ed.fit(false),
            Key::Num1 if shift => ed.fit(false),
            Key::Num2 if shift => ed.fit(true),
            Key::Q => ed.lock = !ed.lock,
            Key::I | Key::Num9 => self.pick_images(),
            Key::Questionmark => self.dialog = Some(Dialog::Help),
            _ => {
                if let Some(t) = tool_for(key) {
                    self.pick_tool(t);
                }
            }
        }
    }

    fn pick_tool(&mut self, t: Tool) {
        if self.canvas.is_idle() {
            self.editor.tool = t;
        }
    }
}
