//! State aplikasi + interaksi kanvas. Panel dan toolbar ada di `ui.rs`.
use crate::export::{self, Exporter};
use crate::fonts::Fonts;
use crate::geom;
use crate::import;
use crate::images::{self, Images, Textures};
use crate::model::*;
use crate::scene::{self, Scene, View};
use egui::{
    Align, Context, emath::Rot2, CursorIcon, Event, FontId, Id as UiId, Key, Modifiers, Pos2, Rect, Sense,
    Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use std::f32::consts::FRAC_PI_4;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Select,
    Hand,
    Shape(ShapeKind),
    Arrow,
    Line,
    Draw,
    Eraser,
}

enum Drag {
    None,
    Pan,
    Move { start: Pos2, orig: Vec<Element>, bounds: Rect, moved: bool, clicked: Id },
    Resize { handle: Vec2, orig: Vec<Element>, bounds: Rect, angle: f32 },
    Rotate { orig: Vec<Element>, center: Pos2, from: f32, angle: f32 },
    Create { id: Id, start: Pos2 },
    End { id: Id, first: bool, fresh: bool },
    Via { id: Id, ix: usize, insert: bool, start: Pos2 },
    Marquee { start: Pos2, base: Vec<Id> },
    Draw { id: Id },
    Erase,
    Quick { from: Id, side: Side, start: Pos2 },
}

pub struct Editing {
    pub id: Id,
    pub text: String,
    focus: bool,
    rect: Rect,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Pending {
    Close,
    New,
    Open(Option<PathBuf>),
}

/// File cadangan supaya kerjaan nggak hilang kalau app ditutup paksa (termasuk Cmd+Q).
pub struct Recovery {
    file: PathBuf,
    _lock: std::fs::File,
}

impl Recovery {
    /// Tiap instance app dapat slot sendiri, dijaga file lock.
    pub fn open(dir: &Path) -> Option<Self> {
        std::fs::create_dir_all(dir).ok()?;
        (0..32).find_map(|n| {
            let lock = std::fs::File::create(dir.join(format!("recovery-{n}.lock"))).ok()?;
            lock.try_lock().ok()?;
            Some(Self { file: dir.join(format!("recovery-{n}.json")), _lock: lock })
        })
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Clip(#[serde(with = "images::as_base64")] Images);

pub struct App {
    pub doc: Doc,
    pub page: usize,
    pub views: Vec<View>,
    pub scene: Scene,
    textures: Textures,
    exporter: Exporter,
    pub selection: Vec<Id>,
    pub tool: Tool,
    pub lock: bool,
    pub style: Style,
    pub route: Route,
    pub heads: (Head, Head),
    drag: Drag,
    pub editing: Option<Editing>,
    undo: Vec<Doc>,
    redo: Vec<Doc>,
    last: Doc,
    saved: Doc,
    /// Setelah buka file, ukuran teks dihitung ulang dulu baru dijadikan patokan "tersimpan".
    rebase: Option<bool>,
    fit_next: bool,
    pub dirty: bool,
    pub path: Option<PathBuf>,
    /// Nama awal untuk hasil import yang belum disimpan.
    suggested: Option<String>,
    pub dark: bool,
    pub snap: bool,
    next_id: Id,
    guides: Vec<[Pos2; 2]>,
    pub palette_drag: Option<ShapeKind>,
    pub toast: Option<(String, Instant)>,
    pub pending: Option<Pending>,
    allow_close: bool,
    pub canvas: Rect,
    title: String,
    pub recovery: Option<Recovery>,
    recovered_at: Option<Instant>,
    pub renaming: Option<(usize, String)>,
    pub show_help: bool,
}

const SIDES: [Side; 4] = [Side::Top, Side::Right, Side::Bottom, Side::Left];
const HANDLES: [Vec2; 8] = [
    vec2(-1., -1.),
    vec2(0., -1.),
    vec2(1., -1.),
    vec2(1., 0.),
    vec2(1., 1.),
    vec2(0., 1.),
    vec2(-1., 1.),
    vec2(-1., 0.),
];
const GRID: f32 = 10.0;
const CLIP_KEY: &str = "coretan_clip";
const DEFAULT_VIEW: View = View { pan: vec2(420.0, 320.0), zoom: 1.0 };

pub fn default_size(k: ShapeKind) -> Vec2 {
    // Kelipatan 20, jadi titik tengahnya selalu pas di grid dan konektor antar shape lurus.
    match k {
        ShapeKind::Actor => vec2(60.0, 100.0),
        ShapeKind::Diamond => vec2(160.0, 120.0),
        ShapeKind::Card => vec2(180.0, 160.0),
        ShapeKind::Note | ShapeKind::Triangle => vec2(140.0, 120.0),
        ShapeKind::Cylinder => vec2(120.0, 120.0),
        ShapeKind::Text => vec2(10.0, 25.0),
        _ => vec2(160.0, 80.0),
    }
}

impl App {
    pub fn new(ctx: &Context, doc: Doc) -> Self {
        let fonts = Fonts::load();
        ctx.set_fonts(fonts.defs.clone());
        let dark = false;
        crate::ui::apply_theme(ctx, dark);
        Self {
            page: 0,
            views: vec![DEFAULT_VIEW; doc.pages.len()],
            scene: Scene::default(),
            textures: Textures::default(),
            exporter: Exporter::new(&fonts),
            selection: vec![],
            tool: Tool::Select,
            lock: false,
            style: Style::default(),
            route: Route::Elbow,
            heads: (Head::None, Head::Arrow),
            drag: Drag::None,
            editing: None,
            undo: vec![],
            redo: vec![],
            last: doc.clone(),
            saved: doc.clone(),
            rebase: Some(true),
            fit_next: false,
            dirty: false,
            path: None,
            suggested: None,
            dark,
            snap: true,
            next_id: doc.max_id(),
            doc,
            guides: vec![],
            palette_drag: None,
            toast: None,
            pending: None,
            allow_close: false,
            canvas: Rect::ZERO,
            title: String::new(),
            recovery: None,
            recovered_at: None,
            renaming: None,
            show_help: false,
        }
    }

    // ---- akses dasar ----

    pub fn elems(&self) -> &[Element] {
        &self.doc.pages[self.page].elements
    }
    fn elems_mut(&mut self) -> &mut Vec<Element> {
        &mut self.doc.pages[self.page].elements
    }
    pub fn get(&self, id: Id) -> Option<&Element> {
        self.doc.pages[self.page].get(id)
    }
    fn get_mut(&mut self, id: Id) -> Option<&mut Element> {
        self.doc.pages[self.page].get_mut(id)
    }
    pub fn view(&self) -> View {
        self.views[self.page]
    }
    pub fn view_mut(&mut self) -> &mut View {
        &mut self.views[self.page]
    }
    pub fn selected(&self) -> impl Iterator<Item = &Element> {
        self.elems().iter().filter(|e| self.selection.contains(&e.id))
    }
    fn single(&self) -> Option<&Element> {
        match self.selection[..] {
            [id] => self.get(id),
            _ => None,
        }
    }
    pub fn notify(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }

    fn new_id(&mut self) -> Id {
        self.next_id += 1;
        self.next_id
    }

    fn add(&mut self, kind: Kind) -> Id {
        let id = self.new_id();
        let nanos = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos() as u64);
        let mut style = self.style.clone();
        if matches!(kind, Kind::Connector(_)) {
            style.font_size = style.font_size.min(16.0);
        }
        // JSON aman untuk integer sampai 2^53.
        let seed = (nanos ^ id.wrapping_mul(0x9E37_79B9_7F4A_7C15)) >> 12;
        self.elems_mut().push(Element { id, seed, group: None, style, text: String::new(), angle: 0.0, image: None, kind });
        id
    }

    pub fn add_shape(&mut self, shape: ShapeKind, rect: Rect) -> Id {
        self.add(Kind::Shape { shape, rect, wrap: false })
    }

    pub fn add_connector(&mut self, a: End, b: End) -> Id {
        let route = self.route;
        self.add(Kind::Connector(Connector { a, b, route, via: vec![] }))
    }

    fn box_of(&self, e: &Element) -> Rect {
        match e.geo() {
            Some(g) => g.aabb(),
            _ => self.scene.get(e.id).map_or(Rect::NOTHING, |c| Rect::from_points(&c.path)),
        }
    }

    fn selection_box(&self) -> Option<Rect> {
        self.selected().map(|e| self.box_of(e)).reduce(|a, b| a.union(b))
    }

    /// Bingkai pegangan: ikut miring kalau yang dipilih cuma satu shape.
    fn frame(&self) -> Option<(Rect, f32)> {
        match self.single().and_then(Element::geo) {
            Some(g) => Some((g.rect, g.angle)),
            None => Some((self.selection_box()?, 0.0)),
        }
    }

    pub fn rotate_selection(&mut self, by: f32) {
        let Some((r, _)) = self.frame() else { return };
        let ids = self.selection.clone();
        for e in self.elems_mut().iter_mut().filter(|e| ids.contains(&e.id)) {
            e.rotate(r.center(), by);
        }
    }

    /// Lengkapi pilihan dengan semua anggota grupnya.
    fn with_groups(&self, ids: &[Id]) -> Vec<Id> {
        let groups: Vec<Id> = ids.iter().filter_map(|i| self.get(*i)?.group).collect();
        self.elems()
            .iter()
            .filter(|e| ids.contains(&e.id) || e.group.is_some_and(|g| groups.contains(&g)))
            .map(|e| e.id)
            .collect()
    }

    // ---- riwayat ----

    fn reset_history(&mut self, saved: bool) {
        self.undo.clear();
        self.redo.clear();
        self.last = self.doc.clone();
        if saved {
            self.saved = self.doc.clone();
        }
        self.dirty = self.doc != self.saved;
    }

    /// Dipanggil tiap frame saat nggak ada interaksi: kalau dokumen berubah, jadikan satu langkah undo.
    fn commit(&mut self) {
        if let Some(saved) = self.rebase.take() {
            self.reset_history(saved);
        } else if self.doc != self.last {
            self.undo.push(std::mem::replace(&mut self.last, self.doc.clone()));
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.dirty = self.doc != self.saved;
        } else {
            return;
        }
        self.recovered_at = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn step_history(&mut self, back: bool) {
        if !matches!(self.drag, Drag::None) || self.editing.is_some() {
            return;
        }
        self.commit();
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some(doc) = from.pop() else { return };
        to.push(std::mem::replace(&mut self.doc, doc));
        self.last = self.doc.clone();
        self.dirty = self.doc != self.saved;
        self.recovered_at = None;
        self.views.resize(self.doc.pages.len(), DEFAULT_VIEW);
        self.page = self.page.min(self.doc.pages.len() - 1);
        let page = &self.doc.pages[self.page];
        self.selection.retain(|i| page.get(*i).is_some());
    }

    // ---- operasi ----

    pub fn select_all(&mut self) {
        self.selection = self.elems().iter().map(|e| e.id).collect();
        self.tool = Tool::Select;
    }

    pub fn delete(&mut self, ids: &[Id]) {
        // Konektor yang shape-nya dihapus tetap di tempat, cuma lepas.
        let ends: Vec<(Id, Pos2, Pos2)> = self
            .elems()
            .iter()
            .filter(|e| e.connector().is_some())
            .filter_map(|e| {
                let p = &self.scene.get(e.id)?.path;
                Some((e.id, *p.first()?, *p.last()?))
            })
            .collect();
        for (id, a, b) in ends {
            let Some(c) = self.get_mut(id).and_then(|e| e.connector_mut()) else { continue };
            for (end, p) in [(&mut c.a, a), (&mut c.b, b)] {
                if end.bind.is_some_and(|b| ids.contains(&b.id)) {
                    (end.bind, end.pos) = (None, p);
                }
            }
        }
        self.elems_mut().retain(|e| !ids.contains(&e.id));
        self.selection.retain(|i| !ids.contains(i));
    }

    pub fn delete_selection(&mut self) {
        let ids = std::mem::take(&mut self.selection);
        self.delete(&ids);
    }

    fn paste_elems(&mut self, elems: &[Element], offset: Vec2) {
        let mut new = remap(elems, &mut self.next_id);
        for e in &mut new {
            e.map_points(|p| p + offset);
        }
        self.selection = new.iter().map(|e| e.id).collect();
        self.elems_mut().extend(new);
        self.tool = Tool::Select;
    }

    pub fn duplicate(&mut self) {
        let e: Vec<_> = self.detached_selection();
        self.paste_elems(&e, vec2(20.0, 20.0));
    }

    /// Salinan pilihan; ujung konektor yang nempel ke shape di luar pilihan dilepas di posisinya.
    fn detached_selection(&self) -> Vec<Element> {
        let mut v: Vec<Element> = self.selected().cloned().collect();
        for e in &mut v {
            let Some(path) = self.scene.get(e.id).map(|c| c.path.clone()) else { continue };
            if let (Some(c), Some(a), Some(b)) = (e.connector_mut(), path.first(), path.last()) {
                (c.a.pos, c.b.pos) = (*a, *b);
                for end in [&mut c.a, &mut c.b] {
                    end.bind = end.bind.filter(|b| self.selection.contains(&b.id));
                }
            }
        }
        v
    }

    pub fn copy(&self, ctx: &Context) {
        if !self.selection.is_empty() {
            // Gambar ikut di clipboard supaya bisa ditempel ke jendela Coretan lain.
            let elems = self.detached_selection();
            let page = Page { name: String::new(), elements: elems.clone() };
            let images = Doc { pages: vec![page], ..self.doc.clone() }.pruned().images;
            ctx.copy_text(serde_json::json!({ CLIP_KEY: elems, "images": Clip(images) }).to_string());
        }
    }

    fn paste(&mut self, text: &str, at: Pos2) {
        let clip = serde_json::from_str::<serde_json::Value>(text).ok().and_then(|mut v| {
            let elems = serde_json::from_value::<Vec<Element>>(v.get_mut(CLIP_KEY)?.take()).ok()?;
            let images = v.get_mut("images").and_then(|i| serde_json::from_value::<Clip>(i.take()).ok());
            self.doc.images.extend(images.map(|c| c.0).unwrap_or_default());
            Some(elems)
        });
        if let Some(elems) = clip {
            let pts = elems.iter().flat_map(|e| match &e.kind {
                Kind::Shape { rect, .. } => vec![rect.min, rect.max],
                Kind::Draw { pts } => pts.clone(),
                Kind::Connector(c) => vec![c.a.pos, c.b.pos],
            });
            let c = pts.fold(Rect::NOTHING, |mut r, p| {
                r.extend_with(p);
                r
            });
            if c.is_finite() {
                self.paste_elems(&elems, self.snapped(at - c.center().to_vec2()).to_vec2());
            }
        } else if !text.trim().is_empty() {
            let id = self.add_shape(ShapeKind::Text, Rect::from_min_size(at, vec2(10.0, 25.0)));
            self.get_mut(id).unwrap().text = text.trim_end().replace("\r\n", "\n").replace('\t', "    ");
            self.selection = vec![id];
            self.tool = Tool::Select;
        }
    }

    /// Taruh gambar dengan tengah di `at`, maksimal 420 unit per sisi.
    pub fn add_image(&mut self, bytes: &[u8], at: Pos2) -> Result<Id, String> {
        let (blob, size) = images::load(bytes)?;
        let key = images::insert(&mut self.doc.images, blob);
        let size = (size * (420.0 / size.max_elem()).min(1.0)).max(vec2(8.0, 8.0));
        let id = self.add_shape(ShapeKind::Image, Rect::from_center_size(at, size));
        self.get_mut(id).unwrap().image = Some(key);
        self.selection = vec![id];
        self.tool = Tool::Select;
        Ok(id)
    }

    fn add_image_files(&mut self, paths: &[PathBuf], at: Pos2) {
        for (i, p) in paths.iter().enumerate() {
            let at = at + Vec2::splat(24.0 * i as f32);
            let res = std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| self.add_image(&b, at));
            if let Err(e) = res {
                let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                self.notify(format!("Could not add {name}: {e}"));
            }
        }
    }

    pub fn pick_images(&mut self) {
        self.finish_edit();
        if let Some(p) = rfd::FileDialog::new().add_filter("Images", images::EXTENSIONS).pick_files() {
            let at = self.view().to_world(self.canvas.center());
            self.add_image_files(&p, at);
        }
    }

    pub fn group(&mut self, on: bool) {
        let g = on.then(|| self.new_id());
        let ids = self.selection.clone();
        for e in self.elems_mut().iter_mut().filter(|e| ids.contains(&e.id)) {
            e.group = g;
        }
    }

    /// `to`: -2 paling belakang, -1 mundur, 1 maju, 2 paling depan.
    pub fn reorder(&mut self, to: i32) {
        let sel = self.selection.clone();
        let v = self.elems_mut();
        let is = |e: &Element| sel.contains(&e.id);
        match to {
            2 => v.sort_by_key(|e| is(e)),
            -2 => v.sort_by_key(|e| !is(e)),
            1 => (0..v.len().saturating_sub(1)).rev().for_each(|i| {
                if is(&v[i]) && !is(&v[i + 1]) {
                    v.swap(i, i + 1)
                }
            }),
            _ => (1..v.len()).for_each(|i| {
                if is(&v[i]) && !is(&v[i - 1]) {
                    v.swap(i, i - 1)
                }
            }),
        }
    }

    /// Unit yang diatur bareng: satu grup, atau satu elemen lepas (konektor nempel dilewati).
    fn units(&self) -> Vec<(Vec<Id>, Rect)> {
        let mut out: Vec<(Option<Id>, Vec<Id>, Rect)> = vec![];
        for e in self.selected() {
            if e.connector().is_some_and(|c| c.a.bind.is_some() || c.b.bind.is_some()) {
                continue;
            }
            let b = self.box_of(e);
            match out.iter_mut().find(|u| u.0.is_some() && u.0 == e.group) {
                Some(u) => {
                    u.1.push(e.id);
                    u.2 = u.2.union(b);
                }
                None => out.push((e.group, vec![e.id], b)),
            }
        }
        out.into_iter().map(|u| (u.1, u.2)).collect()
    }

    fn shift(&mut self, ids: &[Id], d: Vec2) {
        for e in self.elems_mut().iter_mut().filter(|e| ids.contains(&e.id)) {
            e.map_points(|p| p + d);
        }
    }

    /// `at` -1/0/1 = kiri/tengah/kanan (atau atas/tengah/bawah kalau vertikal).
    pub fn align(&mut self, vertical: bool, at: i32) {
        let units = self.units();
        let Some(all) = units.iter().map(|u| u.1).reduce(|a, b| a.union(b)) else { return };
        let edge = |r: Rect| {
            let (lo, hi) = if vertical { (r.min.y, r.max.y) } else { (r.min.x, r.max.x) };
            lo + (hi - lo) * (at + 1) as f32 / 2.0
        };
        for (ids, r) in units {
            let d = edge(all) - edge(r);
            self.shift(&ids, if vertical { vec2(0.0, d) } else { vec2(d, 0.0) });
        }
    }

    pub fn distribute(&mut self, vertical: bool) {
        let span = |r: &Rect| if vertical { (r.min.y, r.max.y) } else { (r.min.x, r.max.x) };
        let mut units = self.units();
        if units.len() < 3 {
            return;
        }
        units.sort_by(|a, b| span(&a.1).0.total_cmp(&span(&b.1).0));
        let start = span(&units[0].1).0;
        let end = units.iter().map(|u| span(&u.1).1).fold(f32::MIN, f32::max);
        let used: f32 = units.iter().map(|u| span(&u.1).1 - span(&u.1).0).sum();
        let gap = (end - start - used) / (units.len() - 1) as f32;
        let mut at = start;
        for (ids, r) in units {
            let (lo, hi) = span(&r);
            let d = at - lo;
            self.shift(&ids, if vertical { vec2(0.0, d) } else { vec2(d, 0.0) });
            at += hi - lo + gap;
        }
    }

    pub fn set_sketch_all(&mut self, level: u8) {
        self.style.sketch = level;
        let font = if level == 0 { Font::Sans } else { Font::Hand };
        self.style.font = font;
        for e in self.elems_mut() {
            e.style.sketch = level;
            if e.style.font != Font::Mono {
                e.style.font = font;
            }
        }
    }

    pub fn fit(&mut self, selection: bool) {
        let ids: Vec<Id> =
            if selection { self.selection.clone() } else { self.elems().iter().map(|e| e.id).collect() };
        let Some(b) = self.scene.bounds(&ids).map(|b| b.expand(40.0)) else {
            *self.view_mut() = View { pan: self.canvas.center().to_vec2(), zoom: 1.0 };
            return;
        };
        let zoom = (self.canvas.width() / b.width()).min(self.canvas.height() / b.height()).clamp(0.05, 1.5);
        *self.view_mut() = View { pan: self.canvas.center() - b.center() * zoom, zoom };
    }

    pub fn zoom_by(&mut self, k: f32, at: Pos2) {
        let v = self.view_mut();
        let w = v.to_world(at);
        v.zoom = (v.zoom * k).clamp(0.05, 12.0);
        v.pan = at - w.to_vec2() * v.zoom - Pos2::ZERO;
    }

    pub fn go_to_page(&mut self, i: usize) {
        self.finish_edit();
        self.page = i;
        self.selection.clear();
    }

    pub fn add_page(&mut self) {
        let name = (1..)
            .map(|n| format!("Page {n}"))
            .find(|n| self.doc.pages.iter().all(|p| p.name != *n))
            .unwrap();
        self.doc.pages.push(Page { name, elements: vec![] });
        self.views.push(DEFAULT_VIEW);
        self.go_to_page(self.doc.pages.len() - 1);
    }

    pub fn remove_page(&mut self, i: usize) {
        if self.doc.pages.len() > 1 {
            self.finish_edit();
            self.doc.pages.remove(i);
            self.views.remove(i);
            let page = if self.page > i { self.page - 1 } else { self.page };
            self.go_to_page(page.min(self.doc.pages.len() - 1));
        }
    }

    // ---- file ----

    fn load(&mut self, doc: Doc, path: Option<PathBuf>, saved: bool) {
        self.next_id = doc.max_id();
        self.textures.clear();
        self.views = vec![DEFAULT_VIEW; doc.pages.len()];
        self.page = 0;
        self.doc = doc;
        if !saved {
            self.saved = Doc { coretan: 0, ..Doc::default() };
        }
        self.path = path;
        self.suggested = None;
        self.selection.clear();
        self.editing = None;
        self.drag = Drag::None;
        self.tool = Tool::Select;
        self.rebase = Some(saved);
        self.fit_next = true;
    }

    pub fn open_path(&mut self, path: &Path) {
        let res = std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|s| match import::detect(&s) {
            Some(r) => r.map(|i| (i.doc, Some(i.skipped))),
            None => Doc::from_json(&s).map(|d| (d, None)),
        });
        match res {
            Ok((doc, None)) => self.load(doc, Some(path.to_owned()), true),
            Ok((doc, Some(skipped))) => {
                // Hasil import jadi dokumen baru, file aslinya nggak pernah ditimpa.
                self.load(doc, None, false);
                self.suggested = path.file_stem().map(|s| s.to_string_lossy().trim_end_matches(".drawio").to_owned());
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                self.notify(match skipped {
                    0 => format!("Imported {name}"),
                    1 => format!("Imported {name}. 1 item could not be converted."),
                    n => format!("Imported {name}. {n} items could not be converted."),
                });
            }
            Err(e) => self.notify(format!("Could not open {}: {e}", path.display())),
        }
    }

    pub fn restore(&mut self) {
        let Some(r) = &self.recovery else { return };
        let Ok(s) = std::fs::read_to_string(&r.file) else { return };
        let parsed = serde_json::from_str::<(Option<PathBuf>, serde_json::Value)>(&s).ok();
        if let Some((path, Ok(doc))) = parsed.map(|(p, d)| (p, Doc::from_json(&d.to_string()))) {
            self.load(doc, path, false);
            self.notify("Restored unsaved work from last time");
        }
    }

    fn write_recovery(&mut self) {
        let Some(r) = &self.recovery else { return };
        if self.dirty {
            if let Ok(s) = serde_json::to_string(&(&self.path, &self.last)) {
                let _ = std::fs::write(&r.file, s);
            }
        } else {
            let _ = std::fs::remove_file(&r.file);
        }
        self.recovered_at = Some(Instant::now());
    }

    pub fn save(&mut self, save_as: bool) -> bool {
        self.finish_edit();
        let path = match (&self.path, save_as) {
            (Some(p), false) => p.clone(),
            _ => {
                let name = self.file_name();
                let Some(p) = rfd::FileDialog::new()
                    .add_filter("Coretan", &["coretan"])
                    .set_file_name(format!("{name}.coretan"))
                    .save_file()
                else {
                    return false;
                };
                p
            }
        };
        self.save_to(&path)
    }

    pub fn save_to(&mut self, path: &Path) -> bool {
        // Tulis ke file sementara dulu, jadi file lama nggak rusak kalau gagal di tengah jalan.
        let tmp = path.with_extension("coretan.tmp");
        let res = std::fs::write(&tmp, self.doc.pruned().to_json()).and_then(|()| std::fs::rename(&tmp, path));
        match res {
            Ok(()) => {
                self.saved = self.doc.clone();
                self.dirty = false;
                self.recovered_at = None;
                self.path = Some(path.to_owned());
                self.notify("Saved");
                true
            }
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                self.notify(format!("Could not save: {e}"));
                false
            }
        }
    }

    pub fn file_name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| Some(p.file_stem()?.to_string_lossy().into_owned()))
            .or_else(|| self.suggested.clone())
            .unwrap_or("Untitled".into())
    }

    pub fn request(&mut self, ctx: &Context, p: Pending) {
        self.finish_edit();
        if self.doc != self.saved && self.rebase.is_none() {
            self.pending = Some(p);
        } else {
            self.run_pending(ctx, p);
        }
    }

    pub fn run_pending(&mut self, ctx: &Context, p: Pending) {
        self.pending = None;
        match p {
            Pending::Close => {
                self.allow_close = true;
                self.dirty = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Pending::New => self.load(Doc::default(), None, true),
            Pending::Open(Some(p)) => self.open_path(&p),
            Pending::Open(None) => {
                let all: Vec<&str> = std::iter::once("coretan").chain(import::EXTENSIONS.iter().copied()).collect();
                if let Some(p) = rfd::FileDialog::new().add_filter("Diagrams", &all).pick_file() {
                    self.open_path(&p);
                }
            }
        }
    }

    pub fn render_svg(&self, only_selection: bool, background: bool) -> Option<String> {
        let elems: Vec<&Element> =
            if only_selection { self.selected().collect() } else { self.elems().iter().collect() };
        let opt = export::Options { background };
        Some(self.exporter.svg(&elems, &self.scene, &self.doc.images, &opt)?.0)
    }

    pub fn render_png(&self, only_selection: bool, background: bool) -> Result<Vec<u8>, String> {
        let svg = self.render_svg(only_selection, background).ok_or("Nothing to export yet")?;
        self.exporter.png(&svg, 2.0)
    }

    pub fn export(&mut self, png: bool, background: bool) {
        self.finish_edit();
        let sel = !self.selection.is_empty();
        let data = if png {
            self.render_png(sel, background)
        } else {
            self.render_svg(sel, background).map(String::into_bytes).ok_or("Nothing to export yet".into())
        };
        let (name, ext) = if png { ("PNG", "png") } else { ("SVG", "svg") };
        let msg = match data {
            Err(e) => e,
            Ok(bytes) => {
                let Some(p) = rfd::FileDialog::new()
                    .add_filter(name, &[ext])
                    .set_file_name(format!("{}.{ext}", self.file_name()))
                    .save_file()
                else {
                    return;
                };
                match std::fs::write(&p, bytes) {
                    Ok(()) => format!("Exported {}", p.file_name().unwrap_or_default().to_string_lossy()),
                    Err(e) => format!("Could not export: {e}"),
                }
            }
        };
        self.notify(msg);
    }

    // ---- hit test ----

    fn hit(&self, p: Pos2) -> Option<Id> {
        let tol = 7.0 / self.view().zoom;
        let mut fallback: Option<(f32, Id)> = None;
        for e in self.elems().iter().rev() {
            let Some(c) = self.scene.get(e.id) else { continue };
            if !c.bounds.expand(tol + e.style.width).contains(p) {
                continue;
            }
            let geo = e.geo();
            if c.label.is_positive() && c.label.contains(geo.map_or(p, |g| g.local(p))) {
                return Some(e.id);
            }
            match geo {
                Some(g) => {
                    let (k, r, poly) = (g.kind, g.rect, g.outline());
                    let is_in = geom::inside(p, &poly);
                    let near = geom::dist_polyline(p, &poly, true) < tol;
                    if near || is_in && (e.style.fill.is_some() || matches!(k, ShapeKind::Text | ShapeKind::Image)) {
                        return Some(e.id);
                    }
                    // Shape kosong tetap bisa diklik dalamnya, tapi mengalah sama isinya.
                    if is_in && fallback.is_none_or(|f| r.area() < f.0) {
                        fallback = Some((r.area(), e.id));
                    }
                }
                None if geom::dist_polyline(p, &c.path, false) < tol + e.style.width => return Some(e.id),
                None => {}
            }
        }
        fallback.map(|f| f.1)
    }

    /// Shape (dan titik jangkar) yang bakal ditempel konektor di posisi `p`.
    fn bind_at(&self, p: Pos2, exclude: Option<Id>) -> Option<Bind> {
        let z = self.view().zoom;
        self.elems()
            .iter()
            .filter(|e| Some(e.id) != exclude)
            .filter_map(|e| {
                let g = e.geo()?;
                let side = SIDES
                    .into_iter()
                    .map(|s| (g.anchor(s).distance(p), s))
                    .filter(|s| s.0 < 13.0 / z)
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|s| s.1);
                let poly = g.outline();
                (side.is_some() || geom::inside(p, &poly) || geom::dist_polyline(p, &poly, true) < 8.0 / z)
                    .then_some((g.rect.area(), Bind { id: e.id, side }))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    }

    fn snapped(&self, p: Pos2) -> Pos2 {
        if self.snap { pos2((p.x / GRID).round() * GRID, (p.y / GRID).round() * GRID) } else { p }
    }

    /// Titik "+" di luar tiap sisi untuk bikin sambungan cepat.
    fn quick_dots(&self, id: Id) -> Option<[(Side, Pos2); 4]> {
        let g = self.get(id)?.geo().filter(|g| g.kind != ShapeKind::Text)?;
        let v = self.view();
        Some(SIDES.map(|s| (s, v.to_screen(g.anchor(s)) + g.dir(s) * 22.0)))
    }

    /// Shape yang titik cepatnya sedang tampil.
    fn quick_target(&self, screen: Option<Pos2>) -> Option<Id> {
        if self.tool != Tool::Select || !matches!(self.drag, Drag::None) || self.editing.is_some() {
            return None;
        }
        if let Some(e) = self.single() {
            return (e.shape().is_some() && !e.is_text()).then_some(e.id);
        }
        let p = screen.filter(|_| self.selection.is_empty())?;
        let v = self.view();
        self.elems()
            .iter()
            .filter_map(|e| Some((e.id, e.geo().filter(|g| g.kind != ShapeKind::Text)?.aabb())))
            .filter(|(_, r)| v.rect(*r).expand(30.0).contains(p))
            .min_by(|a, b| a.1.area().total_cmp(&b.1.area()))
            .map(|x| x.0)
    }

    /// Pegangan konektor terpilih: (index via, posisi, sudah ada?).
    fn via_handles(&self, e: &Element) -> Vec<(usize, Pos2, bool)> {
        let (Some(c), Some(cached)) = (e.connector(), self.scene.get(e.id)) else { return vec![] };
        let path = &cached.path;
        // Pegangan tengah digeser kalau di situ ada label.
        let mid = if e.text.is_empty() { 0.5 } else { 0.22 };
        let mut out: Vec<_> = c.via.iter().enumerate().map(|(i, p)| (i, *p, true)).collect();
        let mut from = 0;
        for i in 0..=c.via.len() {
            let to = match c.via.get(i) {
                Some(v) => (from..path.len())
                    .min_by(|&a, &b| path[a].distance(*v).total_cmp(&path[b].distance(*v)))
                    .unwrap_or(from),
                None => path.len() - 1,
            };
            if to > from {
                out.push((i, geom::along(&path[from..=to], mid), false));
            }
            from = to;
        }
        out
    }

    // ---- teks ----

    pub fn start_edit(&mut self, id: Id) {
        self.finish_edit();
        if let Some(e) = self.get(id).filter(|e| !matches!(e.kind, Kind::Draw { .. })) {
            self.editing = Some(Editing { id, text: e.text.clone(), focus: true, rect: Rect::NOTHING });
            self.selection = vec![id];
            self.tool = Tool::Select;
        }
    }

    pub fn finish_edit(&mut self) {
        let Some(ed) = self.editing.take() else { return };
        let Some(e) = self.get_mut(ed.id) else { return };
        e.text = ed.text.trim_end().to_owned();
        if e.is_text() && e.text.trim().is_empty() {
            self.delete(&[ed.id]);
        }
    }

    fn fit_texts(&mut self, ctx: &Context) {
        for e in self.doc.pages.iter_mut().flat_map(|p| &mut p.elements) {
            if let Kind::Shape { shape: ShapeKind::Text, rect, wrap } = &mut e.kind {
                let size = scene::layout(ctx, &e.style, &e.text, if *wrap { rect.width() + 0.5 } else { f32::INFINITY })
                    .size();
                let w = if *wrap { rect.width() } else { size.x.max(4.0) };
                let new = vec2(w, size.y);
                if (new - rect.size()).length() > 0.01 {
                    // Sudut kiri atas yang kelihatan harus diam, juga saat teksnya miring.
                    let g = geom::Geo { kind: ShapeKind::Text, rect: *rect, angle: e.angle };
                    let c = g.place(rect.min) + g.turn(new / 2.0);
                    *rect = Rect::from_center_size(c, new);
                }
            }
        }
    }

    fn edit_overlay(&mut self, ui: &mut Ui) {
        let v = self.view();
        let Some(mut ed) = self.editing.take() else { return };
        let Some(e) = self.get(ed.id).cloned() else { return };
        let ctx = ui.ctx().clone();
        let size = |wrap: f32| {
            let t = if ed.text.is_empty() { " " } else { &ed.text };
            scene::layout(&ctx, &e.style, t, wrap).size()
        };
        let (area, halign) = match &e.kind {
            Kind::Shape { shape: ShapeKind::Text, rect, wrap } => {
                let w = if *wrap { rect.width() } else { size(f32::INFINITY).x + e.style.font_size };
                (Rect::from_min_size(rect.min, vec2(w, size(w).y)), Align::Min)
            }
            Kind::Shape { shape: ShapeKind::Card, rect, .. } => (rect.shrink2(vec2(10.0, 5.0)), Align::Min),
            Kind::Shape { shape, rect, .. } => {
                let a = geom::text_rect(*shape, *rect);
                let s = size(a.width());
                let y = if matches!(shape, ShapeKind::Actor | ShapeKind::Image) { a.min.y } else { a.center().y - s.y / 2.0 };
                (Rect::from_min_size(pos2(a.min.x, y), vec2(a.width(), s.y)), Align::Center)
            }
            _ => {
                let mid = self.scene.get(e.id).map_or(Pos2::ZERO, |c| geom::along(&c.path, 0.5));
                (Rect::from_center_size(mid, vec2(220.0, size(220.0).y)), Align::Center)
            }
        };
        let r = v.rect(area);
        ed.rect = r;
        let id = UiId::unique("coretan-edit");
        let out = ui
            .scope_builder(egui::UiBuilder::new().max_rect(r.expand2(vec2(1.0, 40.0))), |ui| {
                ui.set_clip_rect(self.canvas);
                ui.put(
                    r,
                    egui::TextEdit::multiline(&mut ed.text)
                        .id(id)
                        .frame(egui::Frame::NONE)
                        .margin(0)
                        .desired_rows(1)
                        .desired_width(r.width())
                        .align(egui::Align2([halign, Align::Min]))
                        .font(FontId::new(e.style.font_size * v.zoom, scene::family(e.style.font)))
                        .text_color(scene::themed(e.style.stroke, self.dark)),
                )
            })
            .inner;
        crate::ui::name(ui, id, "Label text");
        if ed.focus {
            out.request_focus();
            ed.focus = false;
            // Mulai dengan semua teks terpilih, jadi langsung ketimpa saat ngetik.
            let mut st = egui::TextEdit::load_state(&ctx, id).unwrap_or_default();
            let end = egui::text::CCursor::new(ed.text.chars().count());
            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), end)));
            egui::TextEdit::store_state(&ctx, id, st);
        }
        let done = ui.input(|i| i.key_pressed(Key::Escape) || i.modifiers.command && i.key_pressed(Key::Enter));
        self.editing = Some(ed);
        if done {
            self.finish_edit();
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
    }

    // ---- interaksi ----

    fn press(&mut self, screen: Pos2, m: Modifiers) {
        let v = self.view();
        let p = v.to_world(screen);
        match self.tool {
            Tool::Hand => self.drag = Drag::Pan,
            Tool::Eraser => self.drag = Drag::Erase,
            Tool::Draw => {
                let id = self.add(Kind::Draw { pts: vec![p] });
                self.selection.clear();
                self.drag = Drag::Draw { id };
            }
            Tool::Shape(ShapeKind::Text) => {
                let at = p - vec2(0.0, self.style.font_size * 0.6);
                let id = self.add_shape(ShapeKind::Text, Rect::from_min_size(at, vec2(4.0, 25.0)));
                self.start_edit(id);
            }
            Tool::Shape(k) => {
                let start = self.snapped(p);
                let id = self.add_shape(k, Rect::from_min_size(start, Vec2::ZERO));
                self.selection = vec![id];
                self.drag = Drag::Create { id, start };
            }
            Tool::Arrow | Tool::Line => {
                let bind = if m.command { None } else { self.bind_at(p, None) };
                let pos = if bind.is_some() { p } else { self.snapped(p) };
                let heads = if self.tool == Tool::Arrow { self.heads } else { (Head::None, Head::None) };
                let id = self.add_connector(
                    End { pos, bind, head: heads.0 },
                    End { pos, bind: None, head: heads.1 },
                );
                self.selection = vec![id];
                self.drag = Drag::End { id, first: false, fresh: true };
            }
            Tool::Select => self.press_select(screen, p, m),
        }
    }

    fn press_select(&mut self, screen: Pos2, p: Pos2, m: Modifiers) {
        let v = self.view();
        if let Some(e) = self.single().filter(|e| e.connector().is_some()) {
            let id = e.id;
            if let Some(path) = self.scene.get(id).map(|c| &c.path) {
                for (first, q) in [(true, path.first()), (false, path.last())] {
                    if q.is_some_and(|q| v.to_screen(*q).distance(screen) < 9.0) {
                        self.drag = Drag::End { id, first, fresh: false };
                        return;
                    }
                }
            }
            if let Some(h) =
                self.via_handles(e).into_iter().find(|h| v.to_screen(h.1).distance(screen) < 9.0)
            {
                self.drag = Drag::Via { id, ix: h.0, insert: !h.2, start: screen };
                return;
            }
        }
        if let (Some(q), Some((r, angle))) = (self.rotate_handle(), self.frame()) {
            if q.distance(screen) < 10.0 {
                let orig = self.selected().cloned().collect();
                let from = (p - r.center()).angle();
                self.drag = Drag::Rotate { orig, center: r.center(), from, angle };
                return;
            }
        }
        if let (Some(h), Some((bounds, angle))) = (self.handle_at(screen), self.frame()) {
            let orig = self.selected().cloned().collect();
            self.drag = Drag::Resize { handle: h, orig, bounds, angle };
            return;
        }
        if let Some(id) = self.quick_target(Some(screen)) {
            let hit = self
                .quick_dots(id)
                .and_then(|d| d.into_iter().find(|(_, q)| q.distance(screen) < 10.0));
            if let Some((side, _)) = hit {
                self.drag = Drag::Quick { from: id, side, start: screen };
                return;
            }
        }
        match self.hit(p) {
            Some(id) => {
                let unit = self.with_groups(&[id]);
                if m.shift {
                    if self.selection.contains(&id) {
                        self.selection.retain(|i| !unit.contains(i));
                        return;
                    }
                    self.selection.extend(unit);
                } else if !self.selection.contains(&id) {
                    self.selection = unit;
                }
                if m.alt {
                    let copies = self.detached_selection();
                    self.paste_elems(&copies, Vec2::ZERO);
                }
                // Konektor yang dua-duanya nempel ke shape yang digeser ikut geser titik beloknya.
                let sel = &self.selection;
                let orig: Vec<Element> = self
                    .elems()
                    .iter()
                    .filter(|e| {
                        let both = |c: &Connector| {
                            [c.a, c.b].iter().all(|x| x.bind.is_some_and(|b| sel.contains(&b.id)))
                        };
                        sel.contains(&e.id) || e.connector().is_some_and(both)
                    })
                    .cloned()
                    .collect();
                let bounds = self.selection_box().unwrap_or(Rect::NOTHING);
                self.drag = Drag::Move { start: p, orig, bounds, moved: false, clicked: id };
            }
            None => {
                let base = if m.shift { self.selection.clone() } else { vec![] };
                self.selection = base.clone();
                self.drag = Drag::Marquee { start: p, base };
            }
        }
    }

    fn resizable(&self) -> bool {
        self.editing.is_none() && self.selected().any(|e| e.connector().is_none())
    }

    fn handle_pos(&self, h: Vec2) -> Option<Pos2> {
        let (r, angle) = self.frame()?;
        let r = self.view().rect(r).expand(5.0);
        Some(r.center() + Rot2::from_angle(angle) * (h * r.size() / 2.0))
    }

    /// Pegangan putar, di luar sudut kanan atas supaya nggak rebutan sama titik sambung.
    fn rotate_handle(&self) -> Option<Pos2> {
        if !self.resizable() || self.tool != Tool::Select {
            return None;
        }
        let (_, angle) = self.frame()?;
        Some(self.handle_pos(vec2(1.0, -1.0))? + Rot2::from_angle(angle) * vec2(15.0, -15.0))
    }

    fn handle_at(&self, screen: Pos2) -> Option<Vec2> {
        if !self.resizable() || self.tool != Tool::Select {
            return None;
        }
        HANDLES.into_iter().find(|h| self.handle_pos(*h).is_some_and(|q| q.distance(screen) < 8.0))
    }

    /// Cari garis sejajar dengan tepi/tengah elemen lain.
    fn align_guides(&mut self, moving: Rect, skip: &[Id]) -> Vec2 {
        let tol = 6.0 / self.view().zoom;
        let screen = self.canvas;
        let v = self.view();
        let mut best = [(tol, 0.0f32, Rect::NOTHING), (tol, 0.0, Rect::NOTHING)];
        for e in self.elems() {
            if skip.contains(&e.id) || e.connector().is_some() {
                continue;
            }
            let r = self.box_of(e);
            if !v.rect(r).intersects(screen) {
                continue;
            }
            let cands = [
                ([moving.min.x, moving.center().x, moving.max.x], [r.min.x, r.center().x, r.max.x]),
                ([moving.min.y, moving.center().y, moving.max.y], [r.min.y, r.center().y, r.max.y]),
            ];
            for (b, (mine, theirs)) in best.iter_mut().zip(cands) {
                for a in mine {
                    for t in theirs {
                        if (t - a).abs() < b.0 {
                            *b = ((t - a).abs(), t - a, r);
                        }
                    }
                }
            }
        }
        let d = vec2(best[0].1, best[1].1);
        let now = moving.translate(d);
        for (i, b) in best.iter().enumerate() {
            if b.2 == Rect::NOTHING {
                continue;
            }
            let u = now.union(b.2);
            let (mine, theirs) = if i == 0 {
                ([now.min.x, now.center().x, now.max.x], [b.2.min.x, b.2.center().x, b.2.max.x])
            } else {
                ([now.min.y, now.center().y, now.max.y], [b.2.min.y, b.2.center().y, b.2.max.y])
            };
            if let Some(t) = theirs.iter().find(|t| mine.iter().any(|a| (*a - **t).abs() < 0.01)) {
                self.guides.push(if i == 0 {
                    [pos2(*t, u.min.y), pos2(*t, u.max.y)]
                } else {
                    [pos2(u.min.x, *t), pos2(u.max.x, *t)]
                });
            }
        }
        vec2(
            if best[0].2 == Rect::NOTHING { f32::NAN } else { d.x },
            if best[1].2 == Rect::NOTHING { f32::NAN } else { d.y },
        )
    }

    fn set_end(&mut self, id: Id, first: bool, p: Pos2, free: bool) {
        let Some(c) = self.get(id).and_then(|e| e.connector()) else { return };
        let other = if first { c.b } else { c.a };
        let bind = if free { None } else { self.bind_at(p, other.bind.map(|b| b.id)) };
        let pos = if bind.is_some() { p } else { self.snapped(p) };
        if let Some(c) = self.get_mut(id).and_then(|e| e.connector_mut()) {
            let end = if first { &mut c.a } else { &mut c.b };
            (end.pos, end.bind) = (pos, bind);
        }
    }

    fn drag_to(&mut self, screen: Pos2, delta: Vec2, m: Modifiers) {
        let v = self.view();
        let p = v.to_world(screen);
        self.guides.clear();
        let mut drag = std::mem::replace(&mut self.drag, Drag::None);
        match &mut drag {
            Drag::None => {}
            Drag::Pan => self.view_mut().pan += delta,
            Drag::Erase => {
                if let Some(id) = self.hit(p) {
                    self.delete(&[id]);
                }
            }
            Drag::Draw { id } => {
                if let Some(Kind::Draw { pts }) = self.get_mut(*id).map(|e| &mut e.kind) {
                    if pts.last().is_none_or(|l| l.distance(p) * v.zoom > 2.5) {
                        pts.push(p);
                    }
                }
            }
            Drag::Create { id, start } => {
                let mut q = self.snapped(p);
                if m.shift {
                    let d = q - *start;
                    let s = d.x.abs().max(d.y.abs());
                    q = *start + vec2(s * d.x.signum(), s * d.y.signum());
                }
                if let Some(Kind::Shape { rect, .. }) = self.get_mut(*id).map(|e| &mut e.kind) {
                    *rect = Rect::from_two_pos(*start, q);
                }
            }
            Drag::Marquee { start, base } => {
                let r = Rect::from_two_pos(*start, p);
                let mut ids = base.clone();
                ids.extend(
                    self.elems()
                        .iter()
                        .filter(|e| self.scene.get(e.id).is_some_and(|c| r.contains_rect(c.bounds)))
                        .map(|e| e.id),
                );
                self.selection = self.with_groups(&ids);
            }
            Drag::End { id, first, .. } => {
                let mut q = p;
                if m.shift {
                    // Kunci ke kelipatan 45 derajat dari ujung satunya.
                    if let Some(path) = self.scene.get(*id).map(|c| &c.path) {
                        let o = if *first { path[path.len() - 1] } else { path[0] };
                        let d = p - o;
                        let step = FRAC_PI_4;
                        let dir = Vec2::angled((d.angle() / step).round() * step);
                        q = o + dir * d.dot(dir);
                    }
                }
                self.set_end(*id, *first, q, m.command);
            }
            Drag::Via { id, ix, insert, start } => {
                if *insert && start.distance(screen) < 4.0 {
                    self.drag = drag;
                    return;
                }
                let q = self.snapped(p);
                if let Some(c) = self.get_mut(*id).and_then(|e| e.connector_mut()) {
                    if *insert {
                        c.via.insert(*ix, q);
                        *insert = false;
                    } else if let Some(x) = c.via.get_mut(*ix) {
                        *x = q;
                    }
                }
            }
            Drag::Quick { from, side, start } => {
                if start.distance(screen) > 5.0 {
                    let a = End { pos: p, bind: Some(Bind { id: *from, side: Some(*side) }), head: self.heads.0 };
                    let id = self.add_connector(a, End { pos: p, bind: None, head: self.heads.1 });
                    self.selection = vec![id];
                    drag = Drag::End { id, first: false, fresh: true };
                }
            }
            Drag::Move { start, orig, bounds, moved, .. } => {
                let mut d = p - *start;
                if !*moved && d.length() * v.zoom < 4.0 {
                    self.drag = drag;
                    return;
                }
                *moved = true;
                if m.shift {
                    if d.x.abs() > d.y.abs() { d.y = 0.0 } else { d.x = 0.0 }
                }
                if !m.command && bounds.is_finite() {
                    let ids: Vec<Id> = orig.iter().map(|e| e.id).collect();
                    let g = self.align_guides(bounds.translate(d), &ids);
                    let s = self.snapped(bounds.min + d) - (bounds.min + d);
                    d.x += if g.x.is_nan() { s.x } else { g.x };
                    d.y += if g.y.is_nan() { s.y } else { g.y };
                }
                for o in orig.iter() {
                    let mut e = o.clone();
                    e.map_points(|q| q + d);
                    if let Some(x) = self.get_mut(e.id) {
                        *x = e;
                    }
                }
            }
            Drag::Rotate { orig, center, from, angle } => {
                let mut to = *angle + (p - *center).angle() - *from;
                let step = if m.shift { 15f32 } else { 45.0 }.to_radians();
                let near = (to / step).round() * step;
                // Shift mengunci tiap 15 derajat; tanpa Shift cuma lengket di dekat 45 derajat.
                if m.shift || !m.command && (to - near).abs() < 2.5f32.to_radians() {
                    to = near;
                }
                for o in orig.iter() {
                    let mut e = o.clone();
                    e.rotate(*center, to - *angle);
                    if let Some(x) = self.get_mut(e.id) {
                        *x = e;
                    }
                }
            }
            Drag::Resize { handle, orig, bounds, angle } => {
                let h = *handle;
                let corner = h.x != 0.0 && h.y != 0.0;
                let has_text = orig.iter().any(Element::is_text);
                // Shape miring diubah ukurannya di koordinat lokalnya sendiri.
                let turn = geom::Geo { kind: ShapeKind::Rect, rect: *bounds, angle: *angle };
                let q = if *angle != 0.0 {
                    turn.local(p)
                } else if has_text {
                    p
                } else {
                    self.snapped(p)
                };
                let mut r = *bounds;
                let min = 10.0;
                if h.x > 0.0 { r.max.x = q.x.max(r.min.x + min) }
                if h.x < 0.0 { r.min.x = q.x.min(r.max.x - min) }
                if h.y > 0.0 { r.max.y = q.y.max(r.min.y + min) }
                if h.y < 0.0 { r.min.y = q.y.min(r.max.y - min) }
                let old = bounds.size().max(vec2(0.1, 0.1));
                // Sudut + ada teks (atau Shift) = proporsional, ukuran font ikut.
                let has_image = orig.iter().any(|e| e.image.is_some());
                if corner && (m.shift || has_text || has_image) {
                    let k = (r.width() / old.x).max(r.height() / old.y);
                    let s = old * k;
                    let fix = pos2(
                        if h.x > 0.0 { bounds.min.x } else { bounds.max.x },
                        if h.y > 0.0 { bounds.min.y } else { bounds.max.y },
                    );
                    r = Rect::from_two_pos(fix, fix + h * s);
                }
                let k = r.size() / old;
                for o in orig.iter() {
                    let mut e = o.clone();
                    if *angle != 0.0 {
                        if let Kind::Shape { rect, .. } = &mut e.kind {
                            *rect = Rect::from_center_size(turn.place(r.center()), r.size());
                        }
                    } else {
                        e.scale(*bounds, r);
                    }
                    if e.is_text() {
                        if corner {
                            e.style.font_size = (o.style.font_size * k.x).clamp(4.0, 400.0);
                        } else if let (Kind::Shape { wrap, .. }, true) = (&mut e.kind, h.x != 0.0) {
                            *wrap = true;
                        }
                    }
                    if let Some(x) = self.get_mut(e.id) {
                        *x = e;
                    }
                }
            }
        }
        self.drag = drag;
    }

    fn release(&mut self, screen: Pos2, m: Modifiers) {
        self.guides.clear();
        let z = self.view().zoom;
        let mut done = true;
        match std::mem::replace(&mut self.drag, Drag::None) {
            Drag::Create { id, start } => {
                let shape = self.get(id).and_then(Element::shape);
                if let Some((k, _)) = shape.filter(|s| s.1.width() * z < 8.0 && s.1.height() * z < 8.0) {
                    let s = default_size(k);
                    let new = Rect::from_min_size(self.snapped(start - s / 2.0), s);
                    if let Some(Kind::Shape { rect, .. }) = self.get_mut(id).map(|e| &mut e.kind) {
                        *rect = new;
                    }
                } else if let Some(Kind::Shape { rect, .. }) = self.get_mut(id).map(|e| &mut e.kind) {
                    // Tarikan yang gepeng total nggak bisa diklik lagi.
                    rect.max = rect.max.max(rect.min + vec2(GRID, GRID));
                }
            }
            Drag::End { id, fresh, .. } => {
                let len = self.scene.get(id).map_or(0.0, |c| {
                    c.path.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>()
                });
                let bound = self
                    .get(id)
                    .and_then(|e| e.connector())
                    .is_some_and(|c| c.a.bind.is_some() && c.b.bind.is_some());
                if fresh && !bound && len * z < 10.0 {
                    self.delete(&[id]);
                }
                done = fresh;
            }
            Drag::Via { id, ix, .. } => {
                // Titik belok yang balik lurus dibuang sendiri.
                let path = self.scene.get(id).map(|c| (c.path[0], c.path[c.path.len() - 1]));
                if let (Some((a, b)), Some(c)) = (path, self.get_mut(id).and_then(|e| e.connector_mut())) {
                    if let Some(&p) = c.via.get(ix) {
                        let prev = if ix == 0 { a } else { c.via[ix - 1] };
                        let next = c.via.get(ix + 1).copied().unwrap_or(b);
                        let near = if c.route == Route::Straight {
                            geom::dist_seg(p, prev, next)
                        } else {
                            p.distance(prev).min(p.distance(next))
                        };
                        if near * z < 7.0 {
                            c.via.remove(ix);
                        }
                    }
                }
                done = false;
            }
            Drag::Move { moved: false, clicked, .. } if !m.shift && !m.alt => {
                self.selection = self.with_groups(&[clicked]);
                done = false;
            }
            Drag::Quick { from, side, start } if start.distance(screen) <= 5.0 => {
                self.quick_clone(from, side);
                done = false;
            }
            _ => done = false,
        }
        if done && !self.lock {
            self.tool = Tool::Select;
        }
    }

    /// Klik titik cepat: gandakan shape ke arah itu dan langsung sambungkan.
    pub fn quick_clone(&mut self, from: Id, side: Side) {
        let Some(src) = self.get(from).cloned() else { return };
        let Some(g) = src.geo() else { return };
        let (shape, r) = (g.kind, g.rect);
        let gap = 80.0;
        let base = r.translate(g.turn(side.dir() * (r.size() + vec2(gap, gap))));
        let across = g.turn(side.dir().rot90() * (r.size() + vec2(30.0, 30.0)));
        let busy = |c: Rect| {
            let c = geom::Geo { rect: c, ..g }.aabb();
            self.elems().iter().filter_map(Element::geo).any(|s| s.aabb().intersects(c))
        };
        let rect = [0.0, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0]
            .into_iter()
            .map(|k| base.translate(across * k))
            .find(|c| !busy(*c))
            .unwrap_or(base);
        let id = self.add_shape(shape, rect);
        let new = self.get_mut(id).unwrap();
        (new.style, new.angle, new.image) = (src.style.clone(), src.angle, src.image.clone());
        let end = |id, side, head| End { pos: Pos2::ZERO, bind: Some(Bind { id, side: Some(side) }), head };
        let con = self
            .add_connector(end(from, side, self.heads.0), end(id, side.opposite(), self.heads.1));
        let st = &mut self.get_mut(con).unwrap().style;
        (st.stroke, st.width, st.sketch) = (src.style.stroke, src.style.width, src.style.sketch);
        st.font = src.style.font;
        self.selection = vec![id];
    }

    fn shortcuts(&mut self, ctx: &Context) {
        if ctx.egui_wants_keyboard_input() || self.editing.is_some() || self.pending.is_some() {
            return;
        }
        let (events, m) = ctx.input(|i| (i.events.clone(), i.modifiers));
        let at = ctx
            .input(|i| i.pointer.hover_pos())
            .filter(|p| self.canvas.contains(*p))
            .unwrap_or(self.canvas.center());
        for ev in events {
            match ev {
                Event::Copy => self.copy(ctx),
                Event::Cut => {
                    self.copy(ctx);
                    self.delete_selection();
                }
                Event::PasteImage(img) => {
                    let at = self.view().to_world(at);
                    let res = images::from_color_image(&img).and_then(|b| self.add_image(&b, at));
                    if let Err(e) = res {
                        self.notify(format!("Could not paste the image: {e}"));
                    }
                }
                Event::Paste(s) => self.paste(&s, self.view().to_world(at)),
                Event::Key { key, pressed: true, modifiers, repeat, .. } => {
                    if modifiers.command {
                        self.command_key(ctx, key, modifiers.shift, repeat);
                    } else if !m.command {
                        self.plain_key(key, modifiers.shift);
                    }
                }
                _ => {}
            }
        }
    }

    fn command_key(&mut self, ctx: &Context, key: Key, shift: bool, repeat: bool) {
        let c = self.canvas.center();
        match key {
            Key::Z => self.step_history(!shift),
            Key::Y => self.step_history(false),
            Key::A => self.select_all(),
            Key::D => self.duplicate(),
            Key::G => self.group(!shift),
            Key::CloseBracket => self.reorder(if shift { 2 } else { 1 }),
            Key::OpenBracket => self.reorder(if shift { -2 } else { -1 }),
            Key::Equals | Key::Plus => self.zoom_by(1.2, c),
            Key::Minus => self.zoom_by(1.0 / 1.2, c),
            Key::Num0 => self.zoom_by(1.0 / self.view().zoom, c),
            Key::S if !repeat => {
                self.save(shift);
            }
            Key::O if !repeat => self.request(ctx, Pending::Open(None)),
            Key::N if !repeat => self.request(ctx, Pending::New),
            _ => {}
        }
    }

    fn plain_key(&mut self, key: Key, shift: bool) {
        let step = if shift { 50.0 } else if self.snap { GRID } else { 1.0 };
        let mut tool = None;
        match key {
            Key::Delete | Key::Backspace => self.delete_selection(),
            Key::Escape => {
                self.selection.clear();
                tool = Some(Tool::Select);
            }
            Key::Enter | Key::F2 => {
                if let Some(id) = self.single().map(|e| e.id) {
                    self.start_edit(id);
                }
            }
            Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => {
                let d = match key {
                    Key::ArrowLeft => vec2(-step, 0.0),
                    Key::ArrowRight => vec2(step, 0.0),
                    Key::ArrowUp => vec2(0.0, -step),
                    _ => vec2(0.0, step),
                };
                let ids = self.selection.clone();
                self.shift(&ids, d);
            }
            Key::Num1 if shift => self.fit(false),
            Key::Num2 if shift => self.fit(true),
            Key::V | Key::Num1 => tool = Some(Tool::Select),
            Key::H => tool = Some(Tool::Hand),
            Key::R | Key::Num2 => tool = Some(Tool::Shape(ShapeKind::Rounded)),
            Key::D | Key::Num3 => tool = Some(Tool::Shape(ShapeKind::Diamond)),
            Key::O | Key::Num4 => tool = Some(Tool::Shape(ShapeKind::Ellipse)),
            Key::A | Key::Num5 => tool = Some(Tool::Arrow),
            Key::L | Key::Num6 => tool = Some(Tool::Line),
            Key::P | Key::Num7 => tool = Some(Tool::Draw),
            Key::T | Key::Num8 => tool = Some(Tool::Shape(ShapeKind::Text)),
            Key::E | Key::Num0 => tool = Some(Tool::Eraser),
            Key::I | Key::Num9 => self.pick_images(),
            Key::Q => self.lock = !self.lock,
            Key::Questionmark => self.show_help = true,
            _ => {}
        }
        if let Some(t) = tool.filter(|_| matches!(self.drag, Drag::None)) {
            self.tool = t;
        }
    }

    fn canvas(&mut self, ui: &mut Ui) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        self.canvas = rect;
        let ctx = ui.ctx().clone();
        self.shortcuts(&ctx);

        let (pos, delta, pressed, down, released, middle, m, space) = ctx.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.delta(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.middle_down(),
                i.modifiers,
                i.key_down(Key::Space),
            )
        });
        let over = resp.contains_pointer();
        let hover = pos.filter(|_| over);

        if over {
            let (zoom, scroll) = ctx.input(|i| (i.zoom_delta(), i.smooth_scroll_delta()));
            if let Some(p) = hover.filter(|_| zoom != 1.0) {
                self.zoom_by(zoom, p);
            } else if scroll != Vec2::ZERO {
                self.view_mut().pan += scroll;
            }
            if middle {
                self.view_mut().pan += delta;
            }
        }

        // Palet: lepas shape di kanvas = taruh di situ.
        if let Some(k) = self.palette_drag.filter(|_| !down) {
            self.palette_drag = None;
            if let Some(p) = pos.filter(|p| rect.contains(*p)) {
                let s = default_size(k);
                let min = self.snapped(self.view().to_world(p) - s / 2.0);
                let id = self.add_shape(k, Rect::from_min_size(min, s));
                self.selection = vec![id];
                self.tool = Tool::Select;
                if k == ShapeKind::Text {
                    self.start_edit(id);
                }
            }
        }

        let typing = space && self.editing.is_none() && !ctx.egui_wants_keyboard_input();
        if let Some(p) = pos {
            if pressed && over {
                let in_edit = self.editing.as_ref().is_some_and(|e| e.rect.expand(4.0).contains(p));
                if !in_edit {
                    let was_editing = self.editing.is_some();
                    self.finish_edit();
                    ctx.memory_mut(|m| {
                        if let Some(f) = m.focused() {
                            m.surrender_focus(f)
                        }
                    });
                    if typing {
                        self.drag = Drag::Pan;
                    } else if !(was_editing && self.tool != Tool::Select) {
                        self.press(p, m);
                    }
                }
            }
            if down {
                self.drag_to(p, delta, m);
            }
            if released {
                self.scene.update(&ctx, &self.doc.pages[self.page].elements);
                self.release(p, m);
            }
            if resp.double_clicked() && self.tool == Tool::Select && self.editing.is_none() {
                self.double_click(p);
            }
        }
        if !down && !released && !matches!(self.drag, Drag::None) {
            // Pointer keburu hilang (window pindah fokus): akhiri drag-nya.
            self.release(pos.unwrap_or_default(), m);
        }

        self.fit_texts(&ctx);
        self.scene.update(&ctx, &self.doc.pages[self.page].elements);
        if std::mem::take(&mut self.fit_next) {
            self.fit(false);
        }
        for e in &self.doc.pages[self.page].elements {
            if let Some(k) = &e.image {
                self.textures.ensure(&ctx, k, &self.doc.images);
            }
        }
        self.paint(ui, hover);
        self.edit_overlay(ui);

        let idle = matches!(self.drag, Drag::None) && self.editing.is_none() && !down;
        if idle {
            self.commit();
        }
        if over && self.palette_drag.is_none() {
            ctx.set_cursor_icon(self.cursor(hover, typing));
        }
    }

    fn double_click(&mut self, screen: Pos2) {
        let p = self.view().to_world(screen);
        let via = self.single().and_then(|e| {
            let hit = |h: &(usize, Pos2, bool)| h.2 && self.view().to_screen(h.1).distance(screen) < 9.0;
            Some((e.id, self.via_handles(e).into_iter().find(hit)?.0))
        });
        if let Some((id, ix)) = via {
            if let Some(c) = self.get_mut(id).and_then(|e| e.connector_mut()) {
                c.via.remove(ix);
            }
        } else if let Some(id) = self.hit(p) {
            self.start_edit(id);
        } else {
            self.tool = Tool::Shape(ShapeKind::Text);
            self.press(screen, Modifiers::NONE);
        }
    }

    fn cursor(&self, hover: Option<Pos2>, space: bool) -> CursorIcon {
        if matches!(self.drag, Drag::Pan) {
            return CursorIcon::Grabbing;
        }
        if space || self.tool == Tool::Hand {
            return CursorIcon::Grab;
        }
        let resize = |h: Vec2| match (h.x * h.y, h.x) {
            (k, _) if k > 0.0 => CursorIcon::ResizeNwSe,
            (k, _) if k < 0.0 => CursorIcon::ResizeNeSw,
            (_, 0.0) => CursorIcon::ResizeVertical,
            _ => CursorIcon::ResizeHorizontal,
        };
        // Kursor panah ikut arah pegangan yang sudah miring, dibulatkan ke 45 derajat.
        let turned = |h: Vec2, by: f32| {
            let d = Vec2::angled(((h.angle() + by) / FRAC_PI_4).round() * FRAC_PI_4);
            vec2(d.x.round(), d.y.round())
        };
        match (&self.drag, self.tool, hover) {
            (Drag::Resize { handle, angle, .. }, ..) => resize(turned(*handle, *angle)),
            (Drag::Rotate { .. }, ..) => CursorIcon::Grabbing,
            (Drag::Move { moved: true, .. }, ..) => CursorIcon::Move,
            (Drag::None, Tool::Select, Some(p)) => {
                let dot = self
                    .quick_target(Some(p))
                    .and_then(|id| self.quick_dots(id))
                    .is_some_and(|d| d.iter().any(|x| x.1.distance(p) < 10.0));
                if self.editing.as_ref().is_some_and(|e| e.rect.contains(p)) {
                    CursorIcon::Text
                } else if self.rotate_handle().is_some_and(|q| q.distance(p) < 10.0) {
                    CursorIcon::Grab
                } else if let (Some(h), Some((_, angle))) = (self.handle_at(p), self.frame()) {
                    resize(turned(h, angle))
                } else if dot {
                    CursorIcon::PointingHand
                } else if self.hit(self.view().to_world(p)).is_some() {
                    CursorIcon::Move
                } else {
                    CursorIcon::Default
                }
            }
            (Drag::None, Tool::Shape(ShapeKind::Text), _) => CursorIcon::Text,
            (Drag::None, Tool::Select, _) => CursorIcon::Default,
            _ => CursorIcon::Crosshair,
        }
    }

    // ---- gambar ----

    fn paint(&self, ui: &Ui, hover: Option<Pos2>) {
        let t = crate::ui::theme(self.dark);
        let v = self.view();
        let p = ui.painter_at(self.canvas);
        p.rect_filled(self.canvas, 0.0, t.paper);

        // Grid titik, jaraknya menyesuaikan zoom.
        let mut step = GRID * 2.0 * v.zoom;
        while step < 14.0 {
            step *= 2.0;
        }
        while step > 56.0 {
            step /= 2.0;
        }
        let start = |lo: f32, pan: f32| lo + (pan - lo).rem_euclid(step);
        let mut y = start(self.canvas.min.y, v.pan.y);
        while y < self.canvas.max.y {
            let mut x = start(self.canvas.min.x, v.pan.x);
            while x < self.canvas.max.x {
                p.rect_filled(Rect::from_center_size(pos2(x, y), Vec2::splat(1.5)), 0.0, t.dots);
                x += step;
            }
            y += step;
        }

        let editing = self.editing.as_ref().map(|e| e.id);
        for e in self.elems() {
            let Some(c) = self.scene.get(e.id) else { continue };
            if v.rect(c.bounds).expand(20.0 * v.zoom.max(1.0)).intersects(self.canvas) {
                scene::paint(&p, c, v, self.dark, t.paper, editing == Some(e.id), &self.textures);
            }
        }

        let thin = Stroke::new(1.0, t.accent);
        for e in self.selected() {
            match &e.kind {
                Kind::Connector(_) => {
                    if let Some(c) = self.scene.get(e.id) {
                        let pts = c.path.iter().map(|q| v.to_screen(*q)).collect();
                        p.add(Shape::line(pts, Stroke::new(1.0, t.accent.gamma_multiply(0.55))));
                    }
                }
                _ if self.selection.len() > 1 => {
                    let r = v.rect(self.box_of(e)).expand(3.0);
                    p.rect_stroke(r, 2.0, Stroke::new(1.0, t.accent.gamma_multiply(0.5)), StrokeKind::Middle);
                }
                _ => {}
            }
        }
        let knob = |q: Pos2, r: f32, solid: bool| {
            p.circle(q, r, if solid { t.accent } else { t.paper }, Stroke::new(1.5, t.accent));
        };
        let creating = matches!(self.drag, Drag::Create { .. } | Drag::Draw { .. });
        if self.resizable() && !creating {
            if self.frame().is_some() {
                let at = |h: Vec2| self.handle_pos(h).unwrap();
                p.add(Shape::closed_line([0, 2, 4, 6].map(|i| at(HANDLES[i])).to_vec(), thin));
                for h in HANDLES {
                    p.rect(Rect::from_center_size(at(h), Vec2::splat(7.0)), 2.0, t.paper, thin, StrokeKind::Middle);
                }
                if let Some(q) = self.rotate_handle() {
                    // Panah melingkar.
                    let hot = hover.is_some_and(|h| h.distance(q) < 10.0) || matches!(self.drag, Drag::Rotate { .. });
                    let ink = Stroke::new(1.5, if hot { t.paper } else { t.accent });
                    p.circle(q, 8.0, if hot { t.accent } else { t.paper }, Stroke::new(1.0, t.accent));
                    let arc: Vec<Pos2> =
                        (0..=12).map(|i| q + Vec2::angled(-3.6 + i as f32 / 12.0 * 4.2) * 4.0).collect();
                    let (tip, d) = (arc[12], Vec2::angled(0.6 + 1.3));
                    p.add(Shape::line(arc, ink));
                    p.add(Shape::line(vec![tip - d * 2.8 + d.rot90() * 2.6, tip, tip - d * 2.8 - d.rot90() * 2.6], ink));
                }
            }
        } else if let Some(e) = self.single().filter(|e| e.connector().is_some() && editing.is_none()) {
            for (_, q, real) in self.via_handles(e) {
                knob(v.to_screen(q), if real { 5.0 } else { 3.5 }, !real);
            }
            if let Some(path) = self.scene.get(e.id).map(|c| &c.path) {
                knob(v.to_screen(path[0]), 5.0, false);
                knob(v.to_screen(path[path.len() - 1]), 5.0, false);
            }
        }

        // Titik sambung cepat di sekitar shape.
        if let Some(d) = self.quick_target(hover).and_then(|id| self.quick_dots(id)) {
            for (side, q) in d {
                let hot = hover.is_some_and(|h| h.distance(q) < 10.0);
                let (r, col) = if hot { (9.0, t.accent) } else { (6.0, t.accent.gamma_multiply(0.35)) };
                p.circle_filled(q, r, col);
                let dir = self.quick_target(hover).and_then(|i| self.get(i)?.geo()).map_or(side.dir(), |g| g.dir(side));
                let (d, n) = (dir * r * 0.45, dir.rot90() * r * 0.45);
                p.add(Shape::line(vec![q - d * 0.4 + n, q + d * 0.7, q - d * 0.4 - n], Stroke::new(1.5, t.paper)));
            }
        }

        // Sorot shape yang bakal ditempel konektor.
        let target = match (&self.drag, self.tool, hover) {
            (Drag::End { id, first, .. }, ..) => {
                self.get(*id).and_then(|e| e.connector()).and_then(|c| if *first { c.a.bind } else { c.b.bind })
            }
            (Drag::None, Tool::Arrow | Tool::Line, Some(h)) => self.bind_at(v.to_world(h), None),
            _ => None,
        };
        if let Some((b, g)) = target.and_then(|b| Some((b, self.get(b.id)?.geo()?))) {
            let pts = g.outline().iter().map(|q| v.to_screen(*q)).collect();
            p.add(Shape::closed_line(pts, Stroke::new(4.0, t.accent.gamma_multiply(0.3))));
            for s in SIDES {
                let on = b.side == Some(s);
                knob(v.to_screen(g.anchor(s)), if on { 6.5 } else { 4.0 }, on);
            }
        }

        for g in &self.guides {
            p.line_segment(g.map(|q| v.to_screen(q)), Stroke::new(1.0, t.guide));
        }
        if let (Drag::Marquee { start, .. }, Some(h)) = (&self.drag, ui.input(|i| i.pointer.interact_pos())) {
            let r = Rect::from_two_pos(v.to_screen(*start), h);
            p.rect(r, 2.0, t.accent.gamma_multiply(0.08), thin, StrokeKind::Middle);
        }
        if let (Tool::Eraser, Some(h)) = (self.tool, hover) {
            p.circle_stroke(h, 8.0, Stroke::new(1.5, t.muted));
        }
        if self.elems().is_empty() && matches!(self.drag, Drag::None) {
            crate::ui::empty_hint(&p, self.canvas, &t);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let (close, dropped, at) = ctx.input(|i| {
            let files: Vec<PathBuf> = i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect();
            (i.viewport().close_requested(), files, i.pointer.latest_pos())
        });
        if close && !self.allow_close {
            self.finish_edit();
            if self.doc != self.saved && self.rebase.is_none() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.pending = Some(Pending::Close);
            }
        }
        let is_image = |p: &PathBuf| {
            let ext = p.extension().unwrap_or_default().to_string_lossy().to_lowercase();
            // SVG export draw.io masih menyimpan diagramnya: buka itu, bukan gambarnya.
            let diagram = ext == "svg"
                && std::fs::read_to_string(p).is_ok_and(|s| s.contains("mxfile") && import::drawio(&s).is_ok());
            images::EXTENSIONS.contains(&ext.as_str()) && !diagram
        };
        let (pics, docs): (Vec<_>, Vec<_>) = dropped.into_iter().partition(is_image);
        if !pics.is_empty() {
            let at = at.filter(|p| self.canvas.contains(*p)).unwrap_or(self.canvas.center());
            self.add_image_files(&pics, self.view().to_world(at));
        }
        if let Some(p) = docs.into_iter().next() {
            self.request(&ctx, Pending::Open(Some(p)));
        }

        self.panels(ui);
        egui::CentralPanel::no_frame().show(ui, |ui| self.canvas(ui));
        self.overlays(&ctx);

        // Cadangan ditulis paling sering tiap 2 detik setelah ada perubahan.
        let due = self.recovered_at.is_none();
        if due && self.rebase.is_none() && self.recovery.is_some() {
            let id = UiId::unique("recovery-timer");
            let now = ctx.input(|i| i.time);
            let since = ctx.data_mut(|d| *d.get_temp_mut_or(id, now));
            if !self.dirty || now - since > 2.0 {
                self.write_recovery();
                ctx.data_mut(|d| d.remove::<f64>(id));
            } else {
                ctx.request_repaint_after_secs(2.1);
            }
        }

        let title = format!("{}{} - Coretan", if self.dirty { "• " } else { "" }, self.file_name());
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn on_exit(&mut self) {
        if !self.allow_close {
            self.finish_edit();
            self.commit();
        }
        self.write_recovery();
    }
}
