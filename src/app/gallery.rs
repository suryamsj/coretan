//! Dialog pilih template: bawaan dan buatan sendiri.
use super::App;
use super::dialogs::{Dialog, modal};
use super::preview::Preview;
use crate::command::Command;
use crate::domain::images::Images;
use crate::domain::{Doc, Page};
use crate::lang::{tr, trf};
use crate::platform::library::tidy_name;
use crate::templates::{self, Topic};
use crate::ui::icons::Icon;
use crate::ui::theme::Theme;
use crate::ui::widgets::{IconButton, name};
use egui::{
    Button, Context, FontId, Key, Rect, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, TextEdit,
    TextWrapMode, Ui, UiBuilder, WidgetInfo, vec2,
};

struct Card {
    name: String,
    /// `None` = buatan sendiri.
    topic: Option<Topic>,
    preview: Preview,
    images: Images,
}

pub struct Gallery {
    cards: Vec<Card>,
    /// Template yang lagi ditanya "yakin mau dihapus?".
    removing: Option<usize>,
}

enum Click {
    Use(usize),
    AskRemove(usize),
    Remove(usize),
    Keep,
}

const CARD: egui::Vec2 = vec2(210.0, 150.0);
const NAME: f32 = 28.0;

impl App {
    pub fn open_gallery(&mut self, ctx: &Context) {
        let mut cards = vec![];
        for (name, mut doc) in self.library.iter().flat_map(|l| l.list()) {
            let elems = std::mem::take(&mut doc.pages[0].elements);
            let preview = Preview::with_images(ctx, elems, &doc.images);
            cards.push(Card { name, topic: None, preview, images: doc.images });
        }
        let look = &self.editor.style;
        cards.extend(templates::ALL.iter().map(|t| Card {
            name: tr(t.name).into(),
            topic: Some(t.topic),
            preview: Preview::new(ctx, (t.build)(look)),
            images: Images::new(),
        }));
        self.dialog = Some(Dialog::Templates(Gallery { cards, removing: None }));
    }

    pub fn gallery(&mut self, ctx: &Context, t: &Theme, mut g: Gallery) {
        let mut click = None;
        let dark = self.prefs.dark;
        let r = modal(ctx, "templates", |ui| {
            let screen = ctx.content_rect();
            // Tiga kolom, atau dua kalau jendelanya sempit.
            let columns = if screen.width() > 760.0 { 3 } else { 2 };
            ui.set_width(columns as f32 * (CARD.x + 12.0));
            ui.label(RichText::new(tr("Start from a template")).size(16.0).strong());
            ui.label(tr("It goes on this page if it's empty, or on a new page."));
            let tall = (screen.height() - 190.0).max(200.0);
            ScrollArea::vertical()
                .auto_shrink([false, true])
                .min_scrolled_height(tall)
                .max_height(tall)
                .show(ui, |ui| {
                    for topic in [None].into_iter().chain(Topic::ALL.map(Some)) {
                        let of_topic: Vec<usize> =
                            (0..g.cards.len()).filter(|i| g.cards[*i].topic == topic).collect();
                        if of_topic.is_empty() {
                            continue;
                        }
                        ui.add_space(10.0);
                        ui.label(RichText::new(tr(topic.map_or("Yours", Topic::label))).color(t.muted));
                        for row in of_topic.chunks(columns) {
                            ui.horizontal(|ui| {
                                for i in row {
                                    click = card(ui, t, *i, &g, dark).or(click.take());
                                }
                            });
                        }
                    }
                });
            ui.add_space(10.0);
            ui.button(tr("Cancel")).clicked()
        });
        match click {
            Some(Click::Use(i)) => {
                self.use_template(&g.cards[i]);
                if let (Some(Topic::System), Some(key)) = (g.cards[i].topic, Command::Simulate.shortcut()) {
                    self.notify(trf("Press {} to simulate it", &[&ctx.format_shortcut(&key)]));
                }
                return;
            }
            Some(Click::AskRemove(i)) => g.removing = Some(i),
            Some(Click::Keep) => g.removing = None,
            Some(Click::Remove(i)) => {
                g.removing = None;
                match self.library.as_ref().map(|l| l.remove(&g.cards[i].name)) {
                    Some(Err(e)) => self.notify(trf("Could not delete the template: {}", &[&e])),
                    _ => drop(g.cards.remove(i)),
                }
            }
            None => {}
        }
        if !(r.inner || r.should_close()) {
            self.dialog = Some(Dialog::Templates(g));
        }
    }

    fn use_template(&mut self, card: &Card) {
        let ed = &mut self.editor;
        if !ed.elems().is_empty() {
            ed.add_page();
        }
        // Nama yang sudah diganti orangnya jangan ditimpa.
        let taken = |name: &str| ed.doc.pages.iter().any(|p| p.name == name);
        let base = &card.name;
        let name = (2..).map(|n| format!("{base} {n}")).find(|n| !taken(n)).filter(|_| taken(base));
        let page = &mut ed.doc.pages[ed.page];
        if page.has_default_name() {
            page.name = name.unwrap_or(base.clone());
        }
        ed.doc.images.extend(card.images.clone());
        ed.paste_at(&card.preview.elems, egui::Pos2::ZERO);
        ed.selection.clear();
        ed.fit_next = true;
    }

    // ---- simpan template ----

    pub fn open_save_template(&mut self) {
        self.editor.finish_edit();
        let page = &self.editor.doc.pages[self.editor.page];
        let name = if page.has_default_name() { String::new() } else { page.name.clone() };
        self.dialog = Some(Dialog::SaveTemplate(name));
    }

    pub fn save_template_dialog(&mut self, ctx: &Context, t: &Theme, mut text: String) {
        let Some(library) = &self.library else { return };
        let mut save = false;
        let r = modal(ctx, "save-template", |ui| {
            ui.set_width(340.0);
            ui.label(RichText::new(tr("Save page as a template")).size(16.0).strong());
            ui.label(tr("You can start new pages from it, in any file."));
            ui.add_space(4.0);
            let r =
                ui.add(TextEdit::singleline(&mut text).hint_text(tr("Name")).desired_width(f32::INFINITY));
            name(ui, r.id, "Template name");
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if !enter && ui.memory(|m| m.focused().is_none()) {
                r.request_focus();
            }
            let ready = !tidy_name(&text).is_empty();
            let exists = ready && library.has(&text);
            // Tempatnya selalu ada, supaya tombolnya nggak lompat-lompat selagi mengetik.
            let note = if exists { tr("This replaces the template with the same name.") } else { "" };
            ui.label(RichText::new(note).size(12.5).color(t.guide));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let label = if exists { "Replace" } else { "Save" };
                let button = Button::new(RichText::new(tr(label)).color(t.paper)).fill(t.accent);
                save = ui.add_enabled(ready, button).clicked() || enter && ready;
                ui.button(tr("Cancel")).clicked()
            })
            .inner
        });
        if save {
            let name = tidy_name(&text);
            let elements = self.editor.elems().to_vec();
            let page = Page { name: name.clone(), elements, ..Page::default() };
            let doc = Doc { pages: vec![page], ..self.editor.doc.clone() }.pruned();
            match library.save(&name, &doc) {
                Ok(()) => self.notify(trf("Saved \"{}\". Find it under File, Templates.", &[&name])),
                Err(e) => {
                    self.notify(trf("Could not save the template: {}", &[&e]));
                    self.dialog = Some(Dialog::SaveTemplate(text));
                }
            }
        } else if !(r.inner || r.should_close()) {
            self.dialog = Some(Dialog::SaveTemplate(text));
        }
    }
}

fn card(ui: &mut Ui, t: &Theme, i: usize, g: &Gallery, dark: bool) -> Option<Click> {
    let card = &g.cards[i];
    let (r, resp) = ui.allocate_exact_size(CARD, Sense::click());
    let hot = resp.hovered() || resp.has_focus();
    let line = if hot { Stroke::new(1.5, t.accent) } else { Stroke::new(1.0, t.line) };
    ui.painter().rect(r, 8.0, t.paper, line, StrokeKind::Inside);
    if g.removing == Some(i) {
        return ask_remove(ui, r, &card.name, i);
    }
    let picture = Rect::from_min_max(r.min, r.max - vec2(0.0, NAME)).shrink(12.0);
    card.preview.show(ui, picture, dark, t.paper);
    let at = r.center_bottom() - vec2(0.0, NAME / 2.0 + 2.0);
    let label = RichText::new(&card.name).color(t.text);
    let font = FontId::proportional(13.5);
    let galley =
        egui::WidgetText::from(label).into_galley(ui, Some(TextWrapMode::Truncate), CARD.x - 16.0, font);
    ui.painter().galley(at - galley.size() / 2.0, galley, t.text);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, &card.name));
    if card.topic.is_none() {
        let corner = Rect::from_min_size(r.right_top() + vec2(-32.0, 4.0), vec2(28.0, 26.0));
        let mut inner = ui.new_child(UiBuilder::new().max_rect(corner).id_salt(("remove", i)));
        let label = trf("Delete {}", &[&card.name]);
        let button = IconButton::new(Icon::Delete, &label).size(corner.size()).filled();
        if button.show(&mut inner, t).clicked() {
            return Some(Click::AskRemove(i));
        }
    }
    let hit = resp.clicked();
    hit.then_some(Click::Use(i))
}

fn ask_remove(ui: &mut Ui, r: Rect, name: &str, i: usize) -> Option<Click> {
    let mut inner = ui.new_child(UiBuilder::new().max_rect(r.shrink(14.0)).id_salt("ask-remove"));
    inner.add(egui::Label::new(trf("Delete \"{}\"? This can't be undone.", &[&name])).wrap());
    inner.add_space(8.0);
    let sure = inner
        .horizontal(|ui| {
            let remove = ui.button(tr("Delete")).clicked().then_some(true);
            remove.or(ui.button(tr("Keep")).clicked().then_some(false))
        })
        .inner?;
    Some(if sure { Click::Remove(i) } else { Click::Keep })
}
