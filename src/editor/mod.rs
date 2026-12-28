//! Semua yang bisa dilakukan ke dokumen, lepas dari mouse, menu, dan file.
mod arrange;
mod clipboard;
mod connect;
mod grow;
mod history;
mod labels;
mod pages;
mod stack;
mod stamp;
mod table;
mod tidy;
mod viewport;

pub use connect::SIDES;
pub use labels::{Editing, Part};
pub use viewport::GRID;

use crate::domain::images::{self, Blob};
use crate::domain::sim::Role;
use crate::domain::*;
use crate::lang::{Lang, current, tr, trf};
use crate::render::{Scene, View};
pub use arrange::Edit;
use egui::{Pos2, Rect, Vec2, vec2};
use history::History;

pub const DEFAULT_VIEW: View = View { pan: vec2(420.0, 320.0), zoom: 1.0 };

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Select,
    Hand,
    Shape(ShapeKind),
    /// Kartu berisi logo; isinya id di katalog.
    Logo(&'static str),
    /// Komponen yang siap disimulasikan.
    Part(Role),
    Arrow,
    Line,
    Draw,
    Eraser,
}

pub struct Editor {
    pub doc: Doc,
    pub page: usize,
    pub views: Vec<View>,
    /// Seluruh kanvas di layar, termasuk yang ada di balik panel.
    pub canvas: Rect,
    /// Bagian kanvas yang nggak ketutup panel.
    pub viewport: Rect,
    /// Paskan halaman ke layar setelah scene berikutnya jadi.
    pub fit_next: bool,
    pub scene: Scene,
    pub selection: Vec<Id>,
    pub tool: Tool,
    /// Tetap di alat yang sama setelah menggambar.
    pub lock: bool,
    pub snap: bool,
    /// Bawaan untuk elemen berikutnya.
    pub style: Style,
    pub route: Route,
    pub heads: (Head, Head),
    pub editing: Option<Editing>,
    history: History,
    next_id: Id,
}

impl Editor {
    pub fn new(doc: Doc) -> Self {
        Self {
            page: 0,
            views: vec![DEFAULT_VIEW; doc.pages.len()],
            canvas: Rect::ZERO,
            viewport: Rect::ZERO,
            fit_next: false,
            scene: Scene::default(),
            selection: vec![],
            tool: Tool::Select,
            lock: false,
            snap: true,
            style: Style::default(),
            route: Route::Elbow,
            heads: (Head::None, Head::Arrow),
            editing: None,
            history: History::new(&doc),
            next_id: doc.max_id(),
            doc,
        }
    }

    /// Ganti dokumennya; preferensi seperti gaya dan snap dipertahankan.
    pub fn load(&mut self, doc: Doc, saved: bool) {
        self.next_id = doc.max_id();
        self.views = vec![DEFAULT_VIEW; doc.pages.len()];
        self.page = 0;
        self.doc = doc;
        self.selection.clear();
        self.editing = None;
        self.tool = Tool::Select;
        self.fit_next = true;
        self.restart_history(saved);
    }

    pub fn elems(&self) -> &[Element] {
        &self.doc.pages[self.page].elements
    }

    pub fn elems_mut(&mut self) -> &mut Vec<Element> {
        &mut self.doc.pages[self.page].elements
    }

    pub fn get(&self, id: Id) -> Option<&Element> {
        self.doc.pages[self.page].get(id)
    }

    pub fn get_mut(&mut self, id: Id) -> Option<&mut Element> {
        self.doc.pages[self.page].get_mut(id)
    }

    pub fn selected(&self) -> impl Iterator<Item = &Element> {
        self.elems().iter().filter(|e| self.selection.contains(&e.id))
    }

    pub fn single(&self) -> Option<&Element> {
        match self.selection[..] {
            [id] => self.get(id),
            _ => None,
        }
    }

    pub fn new_id(&mut self) -> Id {
        self.next_id += 1;
        self.next_id
    }

    pub fn add(&mut self, kind: Kind) -> Id {
        let id = self.new_id();
        let nanos = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos() as u64);
        let mut style = self.style.clone();
        if matches!(kind, Kind::Connector(_)) {
            style.font_size = style.font_size.min(16.0);
        }
        let seed = seed_of(nanos ^ id);
        self.elems_mut().push(Element { seed, ..Element::new(id, style, "", kind) });
        id
    }

    pub fn add_shape(&mut self, shape: ShapeKind, rect: Rect) -> Id {
        let id = self.add(Kind::Shape { shape, rect, wrap: false });
        if shape == ShapeKind::Pool {
            let names = [1, 2, 3].map(|n| trf("Lane {}", &[&n]));
            let lanes = new_lanes(true, &names.each_ref().map(String::as_str));
            if let Some(e) = self.get_mut(id) {
                e.lanes = Some(lanes);
                e.style.font_size = e.style.font_size.min(16.0);
            }
            // Yang sudah ada di tempat itu langsung jadi isinya.
            self.elems_mut().rotate_right(1);
        }
        if shape == ShapeKind::Gantt
            && let Some(e) = self.get_mut(id)
        {
            let names = [tr("Plan"), tr("Build"), tr("Launch")];
            e.gantt = Some(Gantt::sample(names, current() == Lang::Indonesian));
            e.style.font_size = e.style.font_size.min(16.0);
        }
        id
    }

    pub fn add_connector(&mut self, a: End, b: End) -> Id {
        let route = self.route;
        self.add(Kind::Connector(Connector::new(a, b, route)))
    }

    /// Taruh gambar dengan tengah di `at`, maksimal 420 unit per sisi.
    pub fn add_image(&mut self, blob: Blob, size: Vec2, at: Pos2) -> Id {
        let key = images::insert(&mut self.doc.images, blob);
        let size = (size * (420.0 / size.max_elem()).min(1.0)).max(vec2(8.0, 8.0));
        let id = self.add_shape(ShapeKind::Image, Rect::from_center_size(at, size));
        self.get_mut(id).unwrap().image = Some(key);
        self.selection = vec![id];
        self.tool = Tool::Select;
        id
    }

    pub fn box_of(&self, e: &Element) -> Rect {
        match e.geo() {
            Some(g) => g.aabb(),
            _ => self.scene.get(e.id).map_or(Rect::NOTHING, |c| Rect::from_points(&c.path)),
        }
    }

    pub fn selection_box(&self) -> Option<Rect> {
        self.selected().map(|e| self.box_of(e)).reduce(|a, b| a.union(b))
    }

    /// Bingkai pegangan: ikut miring kalau yang dipilih cuma satu shape. Yang terkunci nggak punya.
    pub fn frame(&self) -> Option<(Rect, f32)> {
        if self.selected().any(|e| e.locked) {
            return None;
        }
        match self.single().and_then(Element::geo) {
            Some(g) => Some((g.rect, g.angle)),
            None => Some((self.selection_box()?, 0.0)),
        }
    }

    /// Pilihan tanpa yang terkunci.
    pub fn movable(&self) -> Vec<Id> {
        self.selected().filter(|e| !e.locked).map(|e| e.id).collect()
    }

    pub fn rotate_selection(&mut self, by: f32) {
        let Some((r, _)) = self.frame() else { return };
        let ids = self.selection.clone();
        for e in self.elems_mut().iter_mut().filter(|e| ids.contains(&e.id)) {
            e.rotate(r.center(), by);
        }
    }

    /// Lengkapi pilihan dengan semua anggota grupnya.
    pub fn with_groups(&self, ids: &[Id]) -> Vec<Id> {
        let groups: Vec<Id> = ids.iter().filter_map(|i| self.get(*i)?.group).collect();
        self.elems()
            .iter()
            .filter(|e| ids.contains(&e.id) || e.group.is_some_and(|g| groups.contains(&g)))
            .map(|e| e.id)
            .collect()
    }

    pub fn select_all(&mut self) {
        self.selection = self.elems().iter().filter(|e| !e.locked).map(|e| e.id).collect();
        self.tool = Tool::Select;
    }

    /// Kotak auto layout dihapus beserta isinya.
    pub fn delete(&mut self, ids: &[Id]) {
        let ids = &self.page_ref().with_contents(ids);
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
        self.delete(&self.movable());
    }
}
