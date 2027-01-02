//! Panel catatan halaman. Yang diketik teks biasa; formatnya langsung kelihatan di tempat.
use crate::app::App;
use crate::domain::notes::{self, Block, Look, Mark};
use crate::editor;
use crate::lang::tr;
use crate::render::text::bold;
use crate::ui::icons::{self, Icon};
use crate::ui::theme::Theme;
use crate::ui::widgets::{IconButton, name};
use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use egui::text_edit::TextEditState;
use egui::{
    Align, Color32, Context, CursorIcon, FontFamily, FontId, Frame, Galley, Id, Key, KeyboardShortcut,
    Layout, Modifiers, Pos2, Rect, RichText, ScrollArea, Stroke, StrokeKind, TextEdit, Ui, pos2, vec2,
};
use std::ops::Range;

#[derive(Clone, Copy, PartialEq)]
pub enum Tool {
    Heading,
    Block(Block),
    Mark(Mark),
    Divider,
}

#[derive(Default)]
pub struct Writing {
    /// Halaman, jumlah halaman, dan isi yang terakhir tampil. Kalau beda dari dokumennya, berarti
    /// diganti dari luar, dan undo milik kotak teksnya sudah nggak berlaku.
    shown: Option<(usize, usize, String)>,
    /// Kapan terakhir diketik, selama belum jadi langkah undo.
    typed: Option<f64>,
    /// Diminta lewat shortcut.
    pub tool: Option<Tool>,
    /// Baru dibuka, langsung siap diketik.
    focus: bool,
}

/// Selama mengetik, langkah undo dan cadangannya menunggu jeda sepanjang ini, dalam detik.
const PAUSE: f64 = 1.0;
const SIZE: f32 = 13.5;

fn byte(text: &str, at: usize) -> usize {
    text.char_indices().nth(at).map_or(text.len(), |c| c.0)
}

fn cursors(text: &str, r: &Range<usize>) -> CCursorRange {
    let at = |byte: usize| CCursor::new(text[..byte].chars().count());
    CCursorRange::two(at(r.start), at(r.end))
}

/// Warna dan ukuran tiap potongan teksnya. Jumlah hurufnya selalu sama dengan aslinya, karena letak
/// kursor dihitung per huruf; yang disembunyikan cuma dibuat sangat kecil.
struct Styler<'a> {
    t: &'a Theme,
    /// Baris yang lagi ditulis, tempat tanda formatnya kelihatan.
    active: Option<usize>,
}

impl Styler<'_> {
    fn format(&self, size: f32, look: Look, color: Color32) -> TextFormat {
        let family = if look.bold { bold() } else { FontFamily::Proportional };
        let mut f = TextFormat::simple(FontId::new(size, family), color);
        f.line_height = Some(size * 1.45);
        f.italics = look.italic;
        if look.strike {
            f.strikethrough = Stroke::new(1.0, color);
        }
        f
    }

    fn hidden(&self, size: f32) -> TextFormat {
        let line_height = self.format(size, Look::default(), self.t.text).line_height;
        let font_id = FontId::new(1.0, FontFamily::Proportional);
        TextFormat { line_height, ..TextFormat::simple(font_id, Color32::TRANSPARENT) }
    }

    fn marker(&self, job: &mut LayoutJob, line: &notes::Line, size: f32, active: bool) {
        let look = Look::default();
        let clear = self.format(size, look, Color32::TRANSPARENT);
        let shown = self.format(size, look, self.t.muted);
        let mark = line.marker;
        match line.block {
            Block::Text => {}
            Block::Bullet => {
                job.append("\u{2022}", 2.0, shown.clone());
                job.append(&mark[1..], 3.0, shown);
            }
            Block::Number => job.append(mark, 0.0, shown),
            // Kotaknya digambar di atas tempat kosong ini.
            Block::Check(_) => {
                job.append(&mark[..2], 0.0, self.hidden(size));
                // Selalu selebar yang tercentang, supaya isinya lurus.
                job.append("[x]", 2.0, clear.clone());
                job.append(&mark[5..], 3.0, clear);
            }
            Block::Quote => job.append(mark, 2.0, clear),
            Block::Heading(_) | Block::Divider if active => job.append(mark, 0.0, shown),
            Block::Heading(_) => job.append(mark, 0.0, self.hidden(size)),
            Block::Divider => job.append(mark, 0.0, clear),
        }
    }

    fn job(&self, ui: &Ui, text: &str) -> LayoutJob {
        let mut job = LayoutJob::default();
        for (i, raw) in text.split_inclusive('\n').enumerate() {
            let line = notes::read(raw.trim_end_matches('\n'));
            let active = self.active == Some(i);
            let size = match line.block {
                Block::Heading(1) => 19.0,
                Block::Heading(2) => 16.5,
                Block::Heading(_) => 14.5,
                _ => SIZE,
            };
            let heading = matches!(line.block, Block::Heading(_));
            let soft = matches!(line.block, Block::Check(true) | Block::Quote);
            let ink = if soft { self.t.muted } else { self.t.text };
            let plain = self.format(size, Look::default(), ink);

            let mut front = LayoutJob::default();
            front.append(line.indent, 0.0, plain.clone());
            self.marker(&mut front, &line, size, active);
            front.sections.retain(|s| !s.byte_range.is_empty());
            // Baris lanjutannya lurus dengan isinya, bukan dengan penandanya.
            let listed = !heading && !front.text.is_empty();
            let hang = if listed { ui.fonts_mut(|f| f.layout_job(front.clone())).size().x } else { 0.0 };
            let first = job.sections.len();
            for s in &front.sections {
                let part = &front.text[s.byte_range.start.0..s.byte_range.end.0];
                job.append(part, s.leading_space, s.format.clone());
            }
            for s in notes::spans(line.body) {
                let look = Look { bold: s.look.bold || heading, ..s.look };
                let format = match s.mark {
                    true if active => self.format(size, Look::default(), self.t.muted),
                    true => self.hidden(size),
                    false => self.format(size, look, ink),
                };
                job.append(s.text, 0.0, format);
            }
            if raw.ends_with('\n') {
                job.append("\n", 0.0, plain);
            }
            if let Some(s) = job.sections.get_mut(first) {
                s.wrap_indent = hang;
            }
        }
        job
    }

    /// Kotak checklist, garis kutipan, dan garis pemisah.
    fn decorate(&self, ui: &Ui, text: &str, galley: &Galley, origin: Pos2) {
        let (p, t) = (ui.painter(), self.t);
        let mut at = 0;
        for (i, raw) in text.split('\n').enumerate() {
            let line = notes::read(raw);
            let len = raw.chars().count();
            let place = |n: usize| galley.pos_from_cursor(CCursor::new(at + n)).translate(origin.to_vec2());
            let lead = line.indent.chars().count();
            match line.block {
                Block::Check(done) => {
                    let (a, b) = (place(lead + 2), place(lead + 5));
                    let center = pos2(a.min.x.midpoint(b.min.x) + 1.0, a.center().y);
                    let r = Rect::from_center_size(center, vec2(13.0, 13.0));
                    if done {
                        p.rect_filled(r, 3.0, t.accent);
                        icons::paint(p, Icon::Tick, r.shrink(1.0), t.panel);
                    } else {
                        p.rect_stroke(r, 3.0, Stroke::new(1.3, t.muted), StrokeKind::Inside);
                    }
                }
                Block::Quote => {
                    let (a, b) = (place(lead), place(len));
                    p.vline(a.min.x + 1.5, a.min.y..=b.max.y, Stroke::new(2.5, t.line));
                }
                Block::Divider if self.active != Some(i) => {
                    let a = place(0);
                    let right = ui.max_rect().max.x;
                    p.hline(a.min.x..=right, a.center().y, Stroke::new(1.0, t.muted.gamma_multiply(0.6)));
                }
                _ => {}
            }
            at += len + 1;
        }
    }
}

fn page_notes() -> Id {
    Id::unique("page-notes")
}

pub fn is_writing(ctx: &Context) -> bool {
    ctx.memory(|m| m.has_focus(page_notes()))
}

impl App {
    pub fn toggle_notes(&mut self) {
        self.prefs.notes = !self.prefs.notes;
        if self.prefs.notes {
            self.editor.finish_edit();
            self.panels.writing.focus = true;
            // Di jendela sempit tempatnya lagi dipakai panel gaya.
            if !self.side_by_side(self.editor.canvas) {
                self.editor.selection.clear();
                self.editor.tool = editor::Tool::Select;
            }
        }
    }

    pub fn notes(&mut self, ui: &mut Ui, t: &Theme) {
        let id = page_notes();
        let page = self.editor.page;
        let count = self.editor.doc.pages.len();
        let mut text = self.editor.doc.pages[page].notes.clone();
        let writing = &mut self.panels.writing;
        if !writing.shown.as_ref().is_some_and(|s| (s.0, s.1, &s.2) == (page, count, &text)) {
            TextEditState::default().store(ui.ctx(), id);
        }
        // Di frame pertamanya panel baru diukur, dan fokus yang diminta saat itu hilang lagi.
        if !ui.is_sizing_pass() && std::mem::take(&mut writing.focus) {
            ui.memory_mut(|m| m.request_focus(id));
        }

        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Page notes")).size(15.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if IconButton::new(Icon::Close, "Close notes").size(vec2(26.0, 26.0)).show(ui, t).clicked() {
                    self.prefs.notes = false;
                }
            });
        });
        let writing = ui.memory(|m| m.has_focus(id));
        let range = TextEditState::load(ui.ctx(), id).and_then(|s| s.cursor.char_range());
        let range = range.map_or(text.len()..text.len(), |r| {
            let r = r.as_sorted_char_range();
            byte(&text, r.start.0)..byte(&text, r.end.0)
        });
        let now = notes::state_at(&text, range.end);
        let italic = KeyboardShortcut::new(Modifiers::COMMAND, Key::I);
        let typed = self.panels.writing.tool.take();
        let typed = typed.or((writing && ui.input_mut(|i| i.consume_shortcut(&italic))).then_some(ITALIC));
        let picked = note_tools(ui, t, now).or(typed);
        ui.add_space(4.0);

        // Perubahan dari tombol dan keyboard, beserta pilihan barunya.
        let mut select = None;
        if let Some(tool) = picked {
            select = Some(match tool {
                Tool::Heading => notes::set_block(&mut text, range, notes::next_heading(now.0)),
                Tool::Block(block) => notes::set_block(&mut text, range, block),
                Tool::Mark(mark) => notes::toggle_mark(&mut text, range, mark),
                Tool::Divider => {
                    let at = notes::add_divider(&mut text, range.end);
                    at..at
                }
            });
        } else if writing {
            let shift = Modifiers::SHIFT;
            if ui.input_mut(|i| i.consume_key(shift, Key::Tab)) {
                select = Some(notes::indent(&mut text, range, true));
            } else if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
                select = Some(notes::indent(&mut text, range, false));
            } else if range.is_empty() && ui.input(|i| i.modifiers.is_none() && i.key_pressed(Key::Backspace))
            {
                select = notes::drop_marker(&mut text, range.end).map(|at| at..at);
                if select.is_some() {
                    ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Backspace));
                }
            }
        }
        // Dipasang sebelum kotak teksnya tampil, supaya ketikan di frame yang sama jatuh di tempatnya.
        let formatted = select.is_some();
        if let Some(r) = select.take() {
            put_cursor(ui, id, &text, &r);
        }
        let line_of = |text: &str, at: usize| text[..at].matches('\n').count();
        let cursor = TextEditState::load(ui.ctx(), id).and_then(|s| s.cursor.char_range());
        let active = cursor.filter(|_| writing).map(|r| line_of(&text, byte(&text, r.primary.index.0)));
        let styler = Styler { t, active };

        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let room = ui.available_size();
            let hint = tr("Explain this diagram, or jot something down. Notes go into the PDF too.");
            let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, wrap: f32| {
                let mut job = styler.job(ui, text.as_str());
                job.wrap.max_width = wrap;
                ui.fonts_mut(|f| f.layout_job(job))
            };
            let edit = TextEdit::multiline(&mut text)
                .id(id)
                .font(FontId::proportional(SIZE))
                .hint_text(hint)
                .frame(Frame::NONE)
                .desired_width(f32::INFINITY)
                // Tab menjorokkan baris; Esc untuk keluar.
                .lock_focus(true)
                .min_size(vec2(room.x, room.y - 4.0))
                .layouter(&mut layouter);
            let out = edit.show(ui);
            name(ui, id, "Notes for this page");
            // Klik di tombol format dianggap klik di luar, yang melepas fokusnya.
            if formatted {
                out.response.request_focus();
            }
            styler.decorate(ui, &text, &out.galley, out.galley_pos);

            let enter = ui.input(|i| i.key_pressed(Key::Enter));
            let cursor = out.cursor_range.map(|r| byte(&text, r.primary.index.0));
            // Kursornya baru saja pindah baris, jadi tanda formatnya ikut pindah.
            if out.response.has_focus() && cursor.map(|at| line_of(&text, at)) != active {
                ui.ctx().request_repaint();
            }
            if let Some(at) = cursor.filter(|_| enter && out.response.changed())
                && let Some(to) = notes::after_enter(&mut text, at)
            {
                select = Some(to..to);
            }
            // Kotak checklist di bawah kursor mouse.
            if let Some(p) = out.response.hover_pos() {
                let at = byte(&text, out.galley.cursor_from_pos(p - out.galley_pos).index.0);
                let mut ticked = text.clone();
                if out.galley.rect.contains(p - out.galley_pos.to_vec2())
                    && notes::toggle_check(&mut ticked, at)
                {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    if out.response.clicked() {
                        text = ticked;
                    }
                }
            }
        });

        if let Some(r) = select {
            put_cursor(ui, id, &text, &r);
        }
        self.keep_notes(ui, page, count, text);
    }

    fn keep_notes(&mut self, ui: &Ui, page: usize, count: usize, text: String) {
        let now = ui.input(|i| i.time);
        let writing = &mut self.panels.writing;
        let notes = &mut self.editor.doc.pages[page].notes;
        if *notes != text {
            notes.clone_from(&text);
            writing.typed = Some(now);
        }
        writing.shown = Some((page, count, text));
        // Kanvas nggak mencatat apa-apa selama ada yang mengetik. Tanpa ini, catatan yang panjang
        // baru dicadangkan setelah kotaknya ditinggal.
        let Some(typed) = writing.typed else { return };
        if now - typed < PAUSE {
            ui.ctx().request_repaint_after_secs((PAUSE - (now - typed)) as f32 + 0.05);
        } else if self.canvas.is_idle() && self.editor.editing.is_none() {
            writing.typed = None;
            self.editor.commit();
        }
    }
}

fn put_cursor(ui: &Ui, id: Id, text: &str, r: &Range<usize>) {
    let mut state = TextEditState::load(ui.ctx(), id).unwrap_or_default();
    state.cursor.set_char_range(Some(cursors(text, r)));
    state.store(ui.ctx(), id);
    ui.memory_mut(|m| m.request_focus(id));
    ui.ctx().request_repaint();
}

const BOLD: Tool = Tool::Mark(Mark::Bold);
const ITALIC: Tool = Tool::Mark(Mark::Italic);

/// Tombol format; yang berlaku di kursor ditandai.
fn note_tools(ui: &mut Ui, t: &Theme, (block, look): (Block, Look)) -> Option<Tool> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        for (icon, label, tool) in [
            (Icon::Heading, "Heading, click again for a smaller one", Tool::Heading),
            (Icon::Bold, "Bold", BOLD),
            (Icon::Italic, "Italic", ITALIC),
            (Icon::Strike, "Strikethrough", Tool::Mark(Mark::Strike)),
            (Icon::Bullets, "Bulleted list", Tool::Block(Block::Bullet)),
            (Icon::Numbers, "Numbered list", Tool::Block(Block::Number)),
            (Icon::Checks, "Checklist", Tool::Block(Block::Check(false))),
            (Icon::Quote, "Quote", Tool::Block(Block::Quote)),
            (Icon::Divider, "Divider", Tool::Divider),
        ] {
            let on = match tool {
                Tool::Heading => matches!(block, Block::Heading(_)),
                Tool::Block(Block::Check(_)) => matches!(block, Block::Check(_)),
                Tool::Block(b) => b == block,
                Tool::Mark(m) => m.is_on(look),
                Tool::Divider => false,
            };
            let key = match tool {
                BOLD => Some(Key::B),
                ITALIC => Some(Key::I),
                _ => None,
            };
            let key = key.map(|k| ui.ctx().format_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, k)));
            let button = IconButton::new(icon, label).size(vec2(27.0, 27.0)).tinted(on);
            if button.key(&key.unwrap_or_default()).show(ui, t).clicked() {
                picked = Some(tool);
            }
        }
    });
    picked
}
