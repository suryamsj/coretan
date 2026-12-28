//! Alat yang cuma membaca: isi halaman, gambarnya, daftar shape, dan hasil simulasi.
use super::arguments::{Load, OnPage, Search, read};
use crate::agent::text_part;
use crate::app::App;
use crate::domain::brand::BRANDS;
use crate::domain::sim::{HIGHEST, Level, Network, Role, Sim, measure};
use crate::domain::{Category, Connector, Element, End, Head, INK, Id, Kind, Page, Route, ShapeKind};
use crate::formats::export::Options;
use crate::render::Scene;
use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use egui::Context;
use serde_json::{Map, Value, json};

/// Sisi terpanjang gambar untuk agent, dalam piksel.
const PICTURE: f32 = 1600.0;

fn round(v: f32) -> Value {
    json!((v * 10.0).round() as f64 / 10.0)
}

fn color([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn put(out: &mut Map<String, Value>, key: &str, v: impl Into<Value>) {
    out.insert(key.into(), v.into());
}

/// Yang biasa-biasa saja nggak ditulis, supaya jawabannya pendek.
fn describe(e: &Element, page: &Page) -> Value {
    let mut out = Map::new();
    put(&mut out, "id", e.id);
    match &e.kind {
        Kind::Shape { shape, rect, .. } => {
            put(&mut out, "shape", format!("{shape:?}"));
            for (key, v) in
                [("x", rect.min.x), ("y", rect.min.y), ("width", rect.width()), ("height", rect.height())]
            {
                put(&mut out, key, round(v));
            }
        }
        Kind::Connector(c) => describe_connector(&mut out, c, &e.text),
        Kind::Draw { .. } => put(&mut out, "freehand", true),
    }
    if !e.text.is_empty() && e.connector().is_none() {
        put(&mut out, "text", e.text.as_str());
    }
    if e.style.stroke != INK {
        put(&mut out, "stroke", color(e.style.stroke));
    }
    if let Some(c) = e.style.fill {
        put(&mut out, "fill", color(c));
    }
    if let Some(b) = &e.brand {
        put(&mut out, "logo", b.as_str());
    }
    if let Some(s) = &e.sim {
        put(&mut out, "simulation", json!(s));
    }
    if let Some(l) = &e.lanes {
        put(&mut out, "lanes", l.list.iter().map(|l| l.name.as_str()).collect::<Vec<_>>());
    }
    if let Some(g) = &e.gantt {
        put(&mut out, "tasks", json!(g.tasks.iter().map(|t| &t.name).collect::<Vec<_>>()));
    }
    if let Some(g) = e.group {
        put(&mut out, "group", g);
    }
    if let Some(s) = &e.stack {
        put(&mut out, "contains", s.items.clone());
    }
    if e.is_pool() {
        put(&mut out, "contains", page.pool_contents(e.id).iter().map(|c| c.0).collect::<Vec<Id>>());
    }
    if e.locked {
        put(&mut out, "locked", true);
    }
    Value::Object(out)
}

fn describe_connector(out: &mut Map<String, Value>, c: &Connector, label: &str) {
    let place = |e: &End| match e.bind {
        Some(b) => json!(b.id),
        None => json!({ "x": round(e.pos.x), "y": round(e.pos.y) }),
    };
    put(out, "from", place(&c.a));
    put(out, "to", place(&c.b));
    if !label.is_empty() {
        put(out, "label", label);
    }
    for (key, head, usual) in [("from_head", c.a.head, Head::None), ("to_head", c.b.head, Head::Arrow)] {
        if head != usual {
            put(out, key, format!("{head:?}"));
        }
    }
    for (key, text) in ["from_label", "to_label"].into_iter().zip(&c.ends) {
        if !text.is_empty() {
            put(out, key, text.as_str());
        }
    }
    if c.route != Route::Elbow {
        put(out, "route", format!("{:?}", c.route));
    }
}

pub fn list_shapes(args: Value) -> Result<Value, String> {
    let search = read::<Search>(args)?.search.unwrap_or_default().trim().to_lowercase();
    let fits = |k: &ShapeKind| {
        let names = [format!("{k:?}").to_lowercase(), k.label().to_lowercase()];
        names.iter().any(|n| n.contains(&search))
    };
    let mut shapes = Map::new();
    for c in Category::ALL {
        let found: Vec<String> = ShapeKind::in_category(*c)
            .filter(fits)
            .map(|k| match format!("{k:?}") {
                name if name.eq_ignore_ascii_case(k.label()) => name,
                name => format!("{name} ({})", k.label()),
            })
            .collect();
        if !found.is_empty() {
            put(&mut shapes, c.label(), found);
        }
    }
    if fits(&ShapeKind::Text) {
        put(&mut shapes, "Plain text", vec!["Text"]);
    }
    let logos: Vec<&str> = BRANDS.iter().filter(|b| b.matches(&search)).map(|b| b.id).collect();
    Ok(json!({ "shapes": shapes, "logos": logos }))
}

impl App {
    /// Nomor halaman dari agent dimulai dari 1.
    pub fn agent_page(&self, page: Option<usize>) -> Result<usize, String> {
        let count = self.editor.doc.pages.len();
        match page {
            None => Ok(self.editor.page),
            Some(n) if (1..=count).contains(&n) => Ok(n - 1),
            Some(n) => Err(format!("There is no page {n}. This document has {count}.")),
        }
    }

    pub fn agent_read(&self, args: Value) -> Result<Value, String> {
        let i = self.agent_page(read::<OnPage>(args)?.page)?;
        let ed = &self.editor;
        let page = &ed.doc.pages[i];
        let (lines, shapes): (Vec<&Element>, Vec<_>) =
            page.elements.iter().partition(|e| e.connector().is_some());
        let all = |list: Vec<&Element>| list.iter().map(|e| describe(e, page)).collect::<Vec<_>>();
        let names: Vec<&str> = ed.doc.pages.iter().map(|p| p.name.as_str()).collect();
        let selected = if i == ed.page { ed.selection.clone() } else { vec![] };
        Ok(json!({
            "document": self.doc_name(),
            "pages": names,
            "page": i + 1,
            "on_screen": ed.page + 1,
            "selected": selected,
            "shapes": all(shapes),
            "connections": all(lines),
        }))
    }

    pub fn agent_see(&self, ctx: &Context, args: Value) -> Result<Vec<Value>, String> {
        let i = self.agent_page(read::<OnPage>(args)?.page)?;
        let elems = &self.editor.doc.pages[i].elements;
        let mut scene = Scene::default();
        scene.update(ctx, elems);
        let all: Vec<&Element> = elems.iter().collect();
        let opt = Options { background: true, crop: None };
        let Some((svg, area)) = self.exporter.svg(&all, &scene, &self.editor.doc.images, &opt) else {
            return Ok(vec![text_part("This page is empty.")]);
        };
        let scale = (PICTURE / area.size().max_elem()).min(2.0);
        let png = self.exporter.png(&svg, scale)?;
        let about = format!(
            "The picture covers x {:.0} to {:.0} and y {:.0} to {:.0}.",
            area.min.x, area.max.x, area.min.y, area.max.y
        );
        let picture =
            json!({ "type": "image", "data": BASE64_STANDARD.encode(png), "mimeType": "image/png" });
        Ok(vec![picture, text_part(about)])
    }

    pub fn agent_simulate(&self, args: Value) -> Result<Value, String> {
        let args: Load = read(args)?;
        let page = &self.editor.doc.pages[self.agent_page(args.page)?];
        if !Network::is_system(&page.elements) {
            return Err("This page is not a system Coretan can simulate. It needs a client (role Client) with arrows leading to known components, such as a service or a database.".into());
        }
        let load = args.requests_per_second.unwrap_or(100.0).clamp(1.0, HIGHEST);
        let name = |id: Id| page.get(id).map(|e| e.title().to_owned()).unwrap_or_default();
        let f = measure(&Network::read(&page.elements), load);
        let parts: Vec<Value> = f
            .parts
            .iter()
            .filter_map(|p| {
                let sim = Sim::of(page.get(p.id)?)?;
                let state = match p.level {
                    Level::Fine => "fine",
                    Level::Busy => "busy",
                    Level::Full => "overloaded",
                };
                let mut part = json!({ "id": p.id, "name": name(p.id), "role": format!("{:?}", sim.role) });
                if sim.role != Role::Client {
                    part["state"] = state.into();
                    part["busy_percent"] = p.busy.map_or(Value::Null, |b| round(b * 100.0));
                    part["copies"] = sim.copies.into();
                }
                Some(part)
            })
            .collect();
        Ok(json!({
            "requests_per_second": round(load),
            "answered_per_second": round(f.done),
            "failed_per_second": round(f.failed),
            "lost_per_second": round(f.lost),
            "slowest_1_percent_ms": round(f.p99),
            "holds_up_to_per_second": round(f.limit.load),
            "gives_out_first": f.limit.gives.map(|id| json!({ "id": id, "name": name(id) })),
            "parts": parts,
            "note": "Rough estimates from a model, not measurements.",
        }))
    }
}
