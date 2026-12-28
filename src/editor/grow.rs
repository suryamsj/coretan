//! Menumbuhkan diagram: shape baru yang langsung tersambung.
use super::{Editor, SIDES};
use crate::domain::geometry::{self, Geo};
use crate::domain::*;
use egui::{Pos2, Rect, vec2};

impl Editor {
    /// Klik titik cepat: gandakan shape ke arah itu dan langsung sambungkan.
    pub fn quick_clone(&mut self, from: Id, side: Side) {
        self.grow(from, side, from, None);
    }

    /// Shape baru di sisi `side` dari `from`, penampilannya meniru `like`, konektornya meniru `link`.
    fn grow(&mut self, from: Id, side: Side, like: Id, link: Option<Id>) -> Option<Id> {
        let g = self.get(from)?.geo()?;
        let like = self.get(like)?.clone();
        let size = like.shape()?.1.size();
        let gap = 80.0;
        let off = side.dir() * (g.rect.size() / 2.0 + size / 2.0 + vec2(gap, gap));
        let base = Rect::from_center_size(g.rect.center() + g.turn(off), size);
        let across = g.turn(side.dir().rot90().abs() * (size + vec2(30.0, 30.0)));
        let busy = |c: Rect| {
            let c = Geo { rect: c, ..g }.aabb();
            self.elems().iter().filter_map(Element::geo).any(|s| {
                let s = s.aabb();
                // Kotak pengelompok di belakangnya bukan halangan.
                s.intersects(c) && !(s.contains_rect(c) && s.area() > c.area() * 1.5)
            })
        };
        let slots = std::iter::once(0.0).chain((1..=20).flat_map(|k| [k as f32, -(k as f32)]));
        let rect = slots.map(|k| base.translate(across * k)).find(|c| !busy(*c)).unwrap_or(base);

        let link = link.and_then(|id| self.get(id)).cloned();
        let id = self.add_shape(like.shape()?.0, rect);
        let new = self.get_mut(id)?;
        (new.style, new.angle, new.image) = (like.style.clone(), g.angle, like.image.clone());
        let (route, heads) = link
            .as_ref()
            .and_then(Element::connector)
            .map_or((self.route, self.heads), |c| (c.route, (c.a.head, c.b.head)));
        let end = |id, side, head| End { pos: Pos2::ZERO, bind: Some(Bind::new(id, Some(side))), head };
        let con = self.add_connector(end(from, side, heads.0), end(id, side.opposite(), heads.1));
        let con = self.get_mut(con)?;
        if let Some(c) = con.connector_mut() {
            c.route = route;
        }
        match link {
            Some(l) => con.style = l.style,
            None => {
                let (st, s) = (&mut con.style, &like.style);
                (st.stroke, st.width, st.sketch, st.font) = (s.stroke, s.width, s.sketch, s.font);
            }
        }
        self.join_stack(id, from, matches!(side, Side::Left | Side::Top));
        self.selection = vec![id];
        Some(id)
    }

    /// Konektor yang masuk ke `id`, dan shape asalnya.
    fn parent(&self, id: Id) -> Option<(Id, Id)> {
        self.elems().iter().find_map(|e| {
            let c = e.connector()?;
            let from = c.a.bind?.id;
            (c.b.bind?.id == id && from != id && self.get(from)?.geo().is_some()).then_some((e.id, from))
        })
    }

    fn side_towards(&self, from: Id, to: Id) -> Option<Side> {
        let (a, b) = (self.get(from)?.geo()?.aabb(), self.get(to)?.geo()?.aabb());
        let d = geometry::exit_dir(a, b);
        SIDES.into_iter().find(|s| s.dir() == d)
    }

    /// Tab: cabang baru dari shape terpilih, meneruskan arah alurnya. Langsung siap diketik.
    pub fn add_child(&mut self) -> bool {
        self.finish_edit();
        let Some(id) = self.growable() else { return false };
        let parent = self.parent(id);
        let child = self.elems().iter().find_map(|e| {
            let c = e.connector()?;
            (c.a.bind?.id == id).then_some((e.id, c.b.bind?.id))
        });
        let onward = parent.and_then(|p| self.side_towards(p.1, id));
        let side = onward.or_else(|| self.side_towards(id, child?.1)).unwrap_or(Side::Right);
        let link = child.or(parent).map(|l| l.0);
        let like = child.map(|c| c.1).filter(|c| self.get(*c).is_some_and(|e| e.shape().is_some()));
        self.grow_and_edit(id, side, like.unwrap_or(id), link)
    }

    /// Shift+Tab: saudara baru, dari induk yang sama.
    pub fn add_sibling(&mut self) -> bool {
        self.finish_edit();
        let Some(id) = self.growable() else { return false };
        let Some((link, from)) = self.parent(id) else { return self.add_child() };
        let side = self.side_towards(from, id).unwrap_or(Side::Right);
        self.grow_and_edit(from, side, id, Some(link))
    }

    pub fn add_towards(&mut self, side: Side) -> bool {
        self.finish_edit();
        self.growable().is_some_and(|id| self.grow_and_edit(id, side, id, None))
    }

    /// Shape terpilih, kalau bisa punya cabang.
    pub fn growable(&self) -> Option<Id> {
        self.single()
            .filter(|e| {
                e.shape().is_some() && !e.is_text() && !e.is_lifeline() && !e.is_pool() && !e.is_gantt()
            })
            .map(|e| e.id)
    }

    fn grow_and_edit(&mut self, from: Id, side: Side, like: Id, link: Option<Id>) -> bool {
        let Some(id) = self.grow(from, side, like, link) else { return false };
        if let Some(r) = self.get(id).and_then(|e| Some(e.geo()?.aabb())) {
            self.reveal(r);
        }
        self.start_edit(id);
        true
    }
}
