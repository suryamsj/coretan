//! Alat yang mengubah diagram. Yang dikunci orangnya nggak disentuh.
use super::arguments::{AddPage, Delete, Draw, Fields, FromText, Target, Tidy, Update, pick, read};
use crate::app::App;
use crate::domain::brand::{BRANDS, Brand};
use crate::domain::layout::Flow;
use crate::domain::sim::{Role, Sim};
use crate::domain::{
    Bind, Dash, Element, End, Head, Id, Kind, RELATIONS, Rgb, Route, ShapeKind, Style, new_lanes,
};
use crate::editor::Editor;
use crate::formats::text::{self, diagram::fit_label};
use egui::{Context, Pos2, Rect, Vec2, pos2, vec2};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// Sekali panggil paling banyak segini.
const MOST: usize = 300;
const LONGEST: usize = 20_000;
const FAR: f32 = 1_000_000.0;
const GAP: f32 = 80.0;

fn flow(name: &str) -> Result<Flow, String> {
    match name {
        "down" => Ok(Flow::Down),
        "right" => Ok(Flow::Right),
        _ => Err(format!("direction must be down or right, not \"{name}\".")),
    }
}

fn color(text: &str) -> Result<Rgb, String> {
    let hex = text.trim().trim_start_matches('#');
    let part = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    let all = || Some([part(0)?, part(2)?, part(4)?]);
    let valid = hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit());
    all().filter(|_| valid).ok_or_else(|| format!("\"{text}\" is not a color. Write it as #rrggbb."))
}

fn color_or_none(text: &str) -> Result<Option<Rgb>, String> {
    if text.eq_ignore_ascii_case("none") { Ok(None) } else { color(text).map(Some) }
}

fn checked(text: &str) -> Result<String, String> {
    if text.chars().count() > LONGEST {
        return Err(format!("A text can be at most {LONGEST} characters."));
    }
    Ok(text.replace("\r\n", "\n").replace('\t', "    "))
}

fn style(st: &mut Style, f: &Fields) -> Result<(), String> {
    if let Some(c) = &f.stroke {
        st.stroke = color(c)?;
    }
    if let Some(c) = &f.fill {
        st.fill = color_or_none(c)?;
    }
    if let Some(c) = &f.text_color {
        st.text = color_or_none(c)?;
    }
    if let Some(l) = &f.line {
        st.dash = pick(Dash::ALL, Dash::label, l)?;
    }
    if let Some(s) = f.font_size {
        st.font_size = s.clamp(8.0, 96.0);
    }
    Ok(())
}

/// Yang nggak disebut tetap seperti sebelumnya, atau bawaan perannya kalau perannya diganti.
fn simulation(now: Option<Sim>, changes: &Map<String, Value>) -> Result<Sim, String> {
    let mut changes = changes.clone();
    let role = match changes.remove("role") {
        Some(r) => Some(pick(Role::ALL, Role::label, r.as_str().unwrap_or_default())?),
        None => None,
    };
    let base = match (role, now) {
        (Some(r), Some(s)) if s.role == r => s,
        (Some(r), _) => r.defaults(),
        (None, Some(s)) => s,
        (None, None) => return Err("This shape can't take part in a simulation.".into()),
    };
    let mut all = json!(base);
    for (k, v) in changes {
        match all.get_mut(&k) {
            Some(slot) => *slot = v,
            None => return Err(format!("simulation has no field \"{k}\".")),
        }
    }
    let s: Sim = serde_json::from_value(all).map_err(|e| format!("simulation: {e}"))?;
    // Batasnya sama dengan yang ada di panel pengaturan.
    let copies = s.copies.clamp(1, 1000);
    Ok(Sim {
        copies,
        down: s.down.min(copies),
        slots: s.slots.clamp(1, 10_000),
        ms: s.ms.clamp(0.0, 60_000.0),
        hit: s.hit.clamp(0.0, 1.0),
        room: s.room.min(1_000_000),
        rate: s.rate.clamp(0.0, 100_000.0),
        pace: s.pace.clamp(1.0, 1_000_000.0),
        patience: s.patience.clamp(0.1, 600.0),
        retries: s.retries.min(10),
        role: s.role,
    })
}

fn logo(e: &mut Element, name: &str) -> Result<(), String> {
    if name.eq_ignore_ascii_case("none") {
        e.brand = None;
        return Ok(());
    }
    if !e.takes_logo() {
        return Err("This kind of shape can't have a logo.".into());
    }
    // Tiap kumpulan ikon menulis id-nya beda-beda: "apachekafka", "apache-kafka", "Apache Kafka".
    let plain = |s: &str| s.to_lowercase().replace(|c: char| !(c.is_alphanumeric() || "+#".contains(c)), "");
    let wanted = plain(name);
    let same = |b: &&Brand| plain(b.id) == wanted || plain(b.title) == wanted;
    let found = BRANDS.iter().find(same).or_else(|| Brand::named_in(name));
    let found = found.ok_or_else(|| format!("There is no logo \"{name}\". Search list_shapes for it."))?;
    e.brand = Some(found.id.to_owned());
    Ok(())
}

/// Isian yang cuma ada artinya di shape atau di konektor. Kalau tertukar, bilang saja.
fn misplaced(f: &Fields, on_line: bool) -> Result<(), String> {
    let shape = [
        ("shape", f.shape.is_some()),
        ("text", f.text.is_some()),
        ("x", f.x.is_some()),
        ("y", f.y.is_some()),
        ("width", f.width.is_some()),
        ("height", f.height.is_some()),
        ("logo", f.logo.is_some()),
        ("simulation", f.simulation.is_some()),
        ("lanes", f.lanes.is_some()),
    ];
    let line = [
        ("from", f.from.is_some()),
        ("to", f.to.is_some()),
        ("label", f.label.is_some()),
        ("from_label", f.from_label.is_some()),
        ("to_label", f.to_label.is_some()),
        ("from_head", f.from_head.is_some()),
        ("to_head", f.to_head.is_some()),
        ("relation", f.relation.is_some()),
        ("route", f.route.is_some()),
    ];
    let (wrong, on): (&[_], _) = if on_line { (&shape, "connection") } else { (&line, "shape") };
    match wrong.iter().find(|w| w.1) {
        Some((name, _)) => Err(format!("\"{name}\" does not work on a {on}.")),
        None => Ok(()),
    }
}

/// Ukuran yang muat tulisannya.
fn roomy(kind: ShapeKind, e: &Element) -> Vec2 {
    if matches!(kind, ShapeKind::Card | ShapeKind::Text | ShapeKind::Pool | ShapeKind::Gantt) {
        // Tabel dan teks menyesuaikan diri sendiri.
        return kind.default_size();
    }
    kind.default_size().max(fit_label(kind, &e.text, e.brand.is_some(), e.style.font_size))
}

/// Terapkan isian ke shape yang sudah ada.
fn change_shape(e: &mut Element, f: &Fields) -> Result<(), String> {
    misplaced(f, false)?;
    style(&mut e.style, f)?;
    if let Some(t) = &f.text {
        e.text = checked(t)?;
    }
    if let Some(name) = &f.shape {
        let new = pick(ShapeKind::ALL, ShapeKind::label, name)?;
        let special = |k| matches!(k, ShapeKind::Image | ShapeKind::Pool | ShapeKind::Gantt);
        let old = e.shape().map(|s| s.0);
        if Some(new) != old && (special(new) || old.is_some_and(special)) {
            return Err(format!("This element can't be turned into {new:?}."));
        }
        if let Kind::Shape { shape, .. } = &mut e.kind {
            *shape = new;
        }
    }
    if let Some(name) = &f.logo {
        logo(e, name)?;
    }
    if let Some(changes) = &f.simulation {
        e.sim = Some(simulation(Sim::of(e), changes)?);
    }
    if let Some(names) = &f.lanes {
        if !e.is_pool() || names.is_empty() {
            return Err("lanes needs a Pool and at least one name.".into());
        }
        let down = e.lanes.as_ref().is_none_or(|l| l.down);
        e.lanes = Some(new_lanes(down, &names.iter().map(String::as_str).collect::<Vec<_>>()));
    }
    let (kind, now) = e.shape().ok_or("Freehand drawings can only be recolored or deleted.")?;
    let need = if f.text.is_some() || f.logo.is_some() { roomy(kind, e).max(now.size()) } else { now.size() };
    let side = |v: Option<f32>, usual: f32| v.map_or(usual, |v| v.clamp(10.0, 20_000.0));
    let at = |v: Option<f32>, usual: f32| v.map_or(usual, |v| v.clamp(-FAR, FAR));
    // Teks biasa sudah mengukur dirinya sendiri; ukuran lamanya nggak boleh dipaksakan.
    let need = if kind == ShapeKind::Text { now.size() } else { need };
    let size = vec2(side(f.width, need.x), side(f.height, need.y));
    if let Kind::Shape { rect, wrap, .. } = &mut e.kind {
        *rect = Rect::from_min_size(pos2(at(f.x, now.min.x), at(f.y, now.min.y)), size);
        *wrap |= kind == ShapeKind::Text && f.width.is_some();
    }
    Ok(())
}

fn change_line(
    e: &mut Element,
    f: &Fields,
    find: impl Fn(&Target) -> Result<Id, String>,
) -> Result<(), String> {
    misplaced(f, true)?;
    style(&mut e.style, f)?;
    if let Some(t) = &f.label {
        e.text = checked(t)?;
    }
    let mut dash = e.style.dash;
    let c = e.connector_mut().ok_or("This element is not a connection.")?;
    for (target, end) in [(&f.from, &mut c.a), (&f.to, &mut c.b)] {
        if let Some(t) = target {
            end.bind = Some(Bind::new(find(t)?, None));
            c.via.clear();
        }
    }
    if let Some(name) = &f.relation {
        let found = RELATIONS.iter().find(|r| r.label.eq_ignore_ascii_case(name.trim()));
        found.ok_or_else(|| format!("There is no relation \"{name}\"."))?.apply(c, &mut dash);
    }
    for (name, end) in [(&f.from_head, &mut c.a), (&f.to_head, &mut c.b)] {
        if let Some(n) = name {
            end.head = pick(Head::ALL, Head::label, n)?;
        }
    }
    for (text, end) in [&f.from_label, &f.to_label].into_iter().zip(&mut c.ends) {
        if let Some(t) = text {
            *end = checked(t)?;
        }
    }
    if let Some(r) = &f.route {
        c.route = pick(Route::ALL, Route::label, r)?;
        c.via.clear();
    }
    // Jenis garis yang disebut langsung menang dari yang dibawa relasinya.
    if f.line.is_none() {
        e.style.dash = dash;
    }
    Ok(())
}

fn existing(ed: &Editor, id: Id) -> Result<&Element, String> {
    let e = ed.get(id).ok_or_else(|| format!("There is no element {id} on this page."))?;
    if e.locked {
        return Err(format!("Element {id} is locked by the person. Ask them to unlock it first."));
    }
    Ok(e)
}

/// Yang boleh jadi ujung konektor. Yang dikunci boleh, karena dia sendiri nggak berubah.
fn attachable(ed: &Editor, id: Id) -> Result<Id, String> {
    let fits = ed.get(id).is_some_and(|e| e.shape().is_some());
    fits.then_some(id).ok_or_else(|| format!("There is no shape {id} on this page to connect to."))
}

impl App {
    pub fn agent_edit(&mut self, ctx: &Context, tool: &str, args: Value) -> Result<Value, String> {
        match tool {
            "insert_diagram" => self.agent_insert(ctx, read(args)?),
            "draw" => self.agent_draw(ctx, read(args)?),
            "update" => self.agent_update(ctx, read(args)?),
            "delete" => self.agent_delete(ctx, read(args)?),
            "tidy" => self.agent_tidy(ctx, read(args)?),
            "add_page" => self.agent_add_page(read(args)?),
            _ => Err(format!("Unknown tool: {tool}")),
        }
    }

    /// Bawa orangnya ke halaman yang mau diubah, supaya dia lihat.
    fn agent_go_to(&mut self, ctx: &Context, page: Option<usize>) -> Result<(), String> {
        let page = self.agent_page(page)?;
        if page != self.editor.page {
            self.editor.go_to_page(page);
            self.editor.refresh_scene(ctx);
        }
        Ok(())
    }

    fn agent_insert(&mut self, ctx: &Context, a: FromText) -> Result<Value, String> {
        self.agent_go_to(ctx, a.page)?;
        let parsed = text::read(&a.text).ok_or(
            "This is not Mermaid or SQL. Start with a header such as \"flowchart TD\", or CREATE TABLE.",
        )??;
        let before: Vec<Id> = self.editor.elems().iter().map(|e| e.id).collect();
        let elems = parsed.elements(&self.editor.style);
        self.insert_diagram(&elems);
        let ed = &mut self.editor;
        // Kosong berarti sehalaman, jadi pastikan cuma yang baru.
        ed.selection = ed.elems().iter().map(|e| e.id).filter(|i| !before.contains(i)).collect();
        if a.logos.unwrap_or(true) && !ed.selection.is_empty() {
            ed.logos_by_name();
        }
        let new: Vec<Value> = ed
            .selected()
            .filter(|e| e.connector().is_none())
            .map(|e| json!({ "id": e.id, "text": e.title() }))
            .collect();
        Ok(json!({ "kind": parsed.kind, "added": new, "connections": ed.selection.len() - new.len() }))
    }

    fn agent_draw(&mut self, ctx: &Context, a: Draw) -> Result<Value, String> {
        if a.shapes.is_empty() && a.connections.is_empty() {
            return Err("Give at least one shape or connection.".into());
        }
        if a.shapes.len() > MOST || a.connections.len() > MOST {
            return Err(format!("At most {MOST} shapes and {MOST} connections per call."));
        }
        let wanted = a.direction.as_deref().map(flow).transpose()?;
        self.agent_go_to(ctx, a.page)?;
        let ed = &mut self.editor;
        let used = ed.elems().iter().map(|e| ed.box_of(e)).reduce(|a, b| a.union(b));
        let start = used.map_or(Pos2::ZERO, |u| u.right_top() + vec2(GAP, 0.0));
        let mut keys: HashMap<Target, Id> = HashMap::new();
        let (mut shapes, mut loose) = (vec![], vec![]);
        let (mut next, mut tallest) = (start, 0f32);
        for (i, f) in a.shapes.iter().enumerate() {
            let place = |e: String| format!("shapes[{i}]: {e}");
            let kind = pick(ShapeKind::ALL, ShapeKind::label, f.shape.as_deref().unwrap_or_default());
            let kind = kind.map_err(place)?;
            if matches!(kind, ShapeKind::Image | ShapeKind::Gantt) {
                return Err(place(format!("{kind:?} can't be drawn. For a Gantt chart use insert_diagram.")));
            }
            let id = ed.add_shape(kind, Rect::from_min_size(next, kind.default_size()));
            let Some(e) = ed.get_mut(id) else { continue };
            change_shape(e, f).map_err(place)?;
            if f.x.is_none() || f.y.is_none() {
                loose.push(id);
                // Sementara berjajar empat-empat; yang tersambung dirapikan di bawah.
                let size = e.shape().map_or(Vec2::ZERO, |s| s.1.size());
                tallest = tallest.max(size.y);
                next.x += size.x + GAP;
                if loose.len() % 4 == 0 {
                    next = pos2(start.x, next.y + tallest + GAP);
                    tallest = 0.0;
                }
            }
            if let Some(k) = &f.key
                && keys.insert(Target::Key(k.clone()), id).is_some()
            {
                return Err(place(format!("the key \"{k}\" is used twice.")));
            }
            shapes.push(json!({ "id": id, "key": f.key, "text": f.text }));
        }
        let mut lines = vec![];
        for (i, f) in a.connections.iter().enumerate() {
            let place = |e: String| format!("connections[{i}]: {e}");
            if f.from.is_none() || f.to.is_none() {
                return Err(place("from and to are both needed.".into()));
            }
            let blank = |head| End { pos: Pos2::ZERO, bind: None, head };
            let id = ed.add_connector(blank(Head::None), blank(Head::Arrow));
            let mut e = ed.get(id).cloned().ok_or("The connection got lost.")?;
            let find = |t: &Target| match (keys.get(t), t) {
                (Some(id), _) => Ok(*id),
                (None, Target::Id(id)) => attachable(ed, *id),
                (None, Target::Key(k)) => match k.parse() {
                    Ok(id) => attachable(ed, id),
                    Err(_) => Err(format!("no shape in this call has the key \"{k}\".")),
                },
            };
            change_line(&mut e, f, find).map_err(place)?;
            if let Some(slot) = ed.get_mut(id) {
                *slot = e;
            }
            lines.push(id);
        }
        // Yang posisinya disebut agent-nya dibiarkan, kecuali dia minta dirapikan.
        let tidy = if wanted.is_some() { keys_of(&shapes) } else { loose };
        if tidy.len() > 1 && !lines.is_empty() {
            self.agent_arrange(ctx, &tidy, wanted.unwrap_or(Flow::Down), used);
        }
        self.editor.fit_next = true;
        Ok(json!({ "shapes": shapes, "connections": lines }))
    }

    /// Rapikan shape baru, lalu pastikan nggak menimpa yang sudah ada.
    fn agent_arrange(&mut self, ctx: &Context, ids: &[Id], flow: Flow, used: Option<Rect>) {
        let ed = &mut self.editor;
        ed.fit_texts(ctx);
        ed.settle(&[]);
        ed.refresh_scene(ctx);
        ed.selection = ids.to_vec();
        ed.selection.extend(ed.doc.pages[ed.page].elements.iter().filter_map(|e| {
            let c = e.connector()?;
            let ours = |b: Option<Bind>| b.is_some_and(|b| ids.contains(&b.id));
            (ours(c.a.bind) && ours(c.b.bind)).then_some(e.id)
        }));
        if !ed.tidy(flow) {
            return;
        }
        ed.refresh_scene(ctx);
        let moved = ed.selection.clone();
        if let (Some(used), Some(now)) = (used, ed.selection_box())
            && now.intersects(used.expand(GAP / 2.0))
        {
            ed.shift(&moved, vec2(used.max.x + GAP - now.min.x, 0.0));
        }
    }

    fn agent_update(&mut self, ctx: &Context, a: Update) -> Result<Value, String> {
        self.agent_go_to(ctx, a.page)?;
        if a.changes.is_empty() || a.changes.len() > MOST {
            return Err(format!("Give 1 to {MOST} changes."));
        }
        let ed = &mut self.editor;
        let mut done = vec![];
        for (i, f) in a.changes.iter().enumerate() {
            let place = |e: String| format!("changes[{i}]: {e}");
            let id = f.id.ok_or_else(|| place("id is needed.".into()))?;
            if f.key.is_some() {
                return Err(place("key only works in draw; use id.".into()));
            }
            let mut e = existing(ed, id).map_err(place)?.clone();
            let before = e.text.clone();
            if e.connector().is_some() {
                let find = |t: &Target| match t {
                    Target::Id(id) => attachable(ed, *id),
                    Target::Key(k) => match k.parse() {
                        Ok(id) => attachable(ed, id),
                        Err(_) => Err(format!("\"{k}\" is not an element id.")),
                    },
                };
                change_line(&mut e, f, find).map_err(place)?;
            } else if matches!(e.kind, Kind::Draw { .. }) {
                style(&mut e.style, f).map_err(place)?;
            } else {
                change_shape(&mut e, f).map_err(place)?;
            }
            let table = e.is_table() && e.text != before;
            if let Some(slot) = ed.get_mut(id) {
                *slot = e;
            }
            if table {
                // Konektor yang menempel ke satu kolom ikut pindah bareng kolomnya.
                ed.retext_table(id, &before);
            }
            done.push(id);
        }
        Ok(json!({ "changed": done }))
    }

    fn agent_delete(&mut self, ctx: &Context, a: Delete) -> Result<Value, String> {
        self.agent_go_to(ctx, a.page)?;
        for id in &a.ids {
            existing(&self.editor, *id)?;
        }
        // Isi kotak auto layout ikut terhapus, jadi ikut dicek.
        for id in self.editor.page_ref().with_contents(&a.ids) {
            existing(&self.editor, id)?;
        }
        self.editor.delete(&a.ids);
        Ok(json!({ "deleted": a.ids }))
    }

    fn agent_tidy(&mut self, ctx: &Context, a: Tidy) -> Result<Value, String> {
        let flow = flow(&a.direction)?;
        self.agent_go_to(ctx, a.page)?;
        let ed = &mut self.editor;
        let ids = a.ids.unwrap_or_default();
        if ids.len() == 1 {
            return Err("Give at least two ids, or none for the whole page.".into());
        }
        let moving = if ids.is_empty() { ed.elems().iter().map(|e| e.id).collect() } else { ids.clone() };
        for id in moving {
            existing(ed, id)?;
        }
        ed.selection = ids;
        if !ed.tidy(flow) {
            return Err("Nothing there is connected, so there is nothing to arrange.".into());
        }
        ed.fit_next = true;
        Ok(json!({ "tidied": true }))
    }

    fn agent_add_page(&mut self, a: AddPage) -> Result<Value, String> {
        self.editor.add_page();
        let ed = &mut self.editor;
        if let Some(name) = a.name.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()) {
            ed.doc.pages[ed.page].name = name.chars().take(100).collect();
        }
        Ok(json!({ "page": ed.page + 1, "name": ed.doc.pages[ed.page].name }))
    }
}

fn keys_of(shapes: &[Value]) -> Vec<Id> {
    shapes.iter().filter_map(|s| s["id"].as_u64()).collect()
}
