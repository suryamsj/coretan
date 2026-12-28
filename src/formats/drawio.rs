//! Baca file draw.io: `.drawio`, XML polos, dan SVG hasil export-nya.
use super::html::strip_html;
use super::values::{boundary_side, data_url, finite, fix_self_loop, hex, percent};
use super::{Imported, image_file};
use crate::domain::*;
use crate::lang::{tr, trf};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use egui::{Pos2, Rect, Vec2, pos2, vec2};
use resvg::usvg::roxmltree::{Document, Node, ParsingOptions};
use std::collections::HashMap;
use std::io::Read;

struct Cell<'a> {
    id: &'a str,
    node: Node<'a, 'a>,
    label: String,
    style: HashMap<String, String>,
    kids: Vec<usize>,
}

impl Cell<'_> {
    fn get(&self, k: &str) -> Option<&str> {
        self.style.get(k).map(String::as_str)
    }
    fn on(&self, k: &str) -> bool {
        self.get(k) == Some("1")
    }
    fn num(&self, k: &str) -> Option<f32> {
        self.get(k)?.parse::<f32>().ok().map(finite)
    }
    fn is(&self, attr: &str) -> bool {
        self.node.attribute(attr) == Some("1")
    }
    fn geometry(&self) -> Option<Node<'_, '_>> {
        self.node.children().find(|n| n.has_tag_name("mxGeometry"))
    }
}

fn xml(s: &str) -> Result<Document<'_>, String> {
    let opt = ParsingOptions { allow_dtd: true, ..Default::default() };
    Document::parse_with_options(s, opt).map_err(|e| trf("Not a readable draw.io file: {}", &[&e]))
}

pub fn read(s: &str) -> Result<Imported, String> {
    let doc = xml(s)?;
    let root = doc.root_element();
    // SVG hasil export draw.io menyimpan diagram aslinya di atribut `content`.
    if root.has_tag_name("svg") || root.tag_name().name() == "svg" {
        let inner = root.attribute("content").ok_or_else(|| tr("This SVG has no draw.io diagram inside"))?;
        let inner = if inner.trim_start().starts_with('<') {
            inner.to_owned()
        } else {
            String::from_utf8_lossy(&percent(inner)).into_owned()
        };
        if xml(&inner)?.root_element().tag_name().name() == "svg" {
            return Err(tr("This SVG has no draw.io diagram inside").into());
        }
        return read(&inner);
    }
    let mut out = Imported { doc: Doc { pages: vec![], ..Doc::default() }, skipped: 0 };
    let mut next = 0;
    if root.tag_name().name() == "mxGraphModel" {
        page(root, "Page 1", &mut out, &mut next);
    }
    for (i, d) in root.children().filter(|n| n.has_tag_name("diagram")).enumerate() {
        let name = d.attribute("name").map_or_else(|| trf("Page {}", &[&(i + 1)]), str::to_owned);
        if let Some(m) = d.children().find(|n| n.has_tag_name("mxGraphModel")) {
            page(m, &name, &mut out, &mut next);
        } else if let Some(t) = d.text().map(str::trim).filter(|t| !t.is_empty()) {
            let text = inflate(t)?;
            page(xml(&text)?.root_element(), &name, &mut out, &mut next);
        } else {
            out.doc.pages.push(Page { name, elements: vec![] });
        }
    }
    if out.doc.pages.is_empty() { Err(tr("No draw.io diagram in this file").into()) } else { Ok(out) }
}

/// Halaman terkompresi: base64 -> deflate mentah -> percent-encoding.
fn inflate(t: &str) -> Result<String, String> {
    let bad = |_| tr("The compressed page in this draw.io file is damaged").to_string();
    let raw = B64.decode(t.split_whitespace().collect::<String>()).map_err(|_| bad(()))?;
    const LIMIT: u64 = 200 << 20;
    let mut buf = vec![];
    flate2::read::DeflateDecoder::new(&raw[..]).take(LIMIT).read_to_end(&mut buf).map_err(|_| bad(()))?;
    if buf.len() as u64 == LIMIT {
        return Err(tr("This draw.io file is too large").into());
    }
    Ok(String::from_utf8_lossy(&percent(&String::from_utf8_lossy(&buf))).into_owned())
}

fn parse_style(s: &str) -> HashMap<String, String> {
    s.split(';')
        .filter(|p| !p.trim().is_empty())
        .enumerate()
        .map(|(i, p)| match p.split_once('=') {
            Some((k, v)) => (k.trim().to_owned(), v.trim().to_owned()),
            // Nama tanpa nilai di depan ("ellipse;...") adalah bentuk dasarnya.
            None if i == 0 => ("base".to_owned(), p.trim().to_owned()),
            None => (p.trim().to_owned(), "1".to_owned()),
        })
        .collect()
}

/// `none` -> Some(None), tidak ada/`default` -> None.
fn color(c: Option<&str>) -> Option<Option<Rgb>> {
    let c = c?;
    let c = c.strip_prefix("light-dark(").and_then(|c| c.split(',').next()).unwrap_or(c).trim();
    match c.to_lowercase().as_str() {
        "none" | "transparent" => Some(None),
        "white" => Some(Some([255, 255, 255])),
        "black" => Some(Some([0, 0, 0])),
        "red" => Some(Some([255, 0, 0])),
        _ => {
            if let Some(v) = c.strip_prefix("rgb(").and_then(|c| c.strip_suffix(')')) {
                let n: Vec<u8> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                return n.try_into().ok().map(Some);
            }
            hex(c).map(Some)
        }
    }
}

/// Shape bawaan draw.io yang namanya cocok persis dengan punya kita.
fn exact_kind(name: &str) -> Option<ShapeKind> {
    let known = name.strip_prefix("mxgraph.flowchart.").or(name.strip_prefix("mxgraph.basic."));
    Some(match known.unwrap_or(name) {
        "terminator" => ShapeKind::Terminator,
        "multi-document" => ShapeKind::MultiDocument,
        "manual_input" | "manualinput" => ShapeKind::ManualInput,
        "manual_operation" => ShapeKind::ManualOperation,
        "trapezoid" => ShapeKind::Trapezoid,
        "delay" => ShapeKind::Delay,
        "display" => ShapeKind::Display,
        "internal_storage" | "internalstorage" => ShapeKind::InternalStorage,
        "card" => ShapeKind::PunchedCard,
        "merge_or_storage" => ShapeKind::Merge,
        "or" | "orellipse" => ShapeKind::Or,
        "summing_function" | "sumellipse" => ShapeKind::Junction,
        "on-page_reference" => ShapeKind::OnPage,
        "off-page_reference" | "offpageconnector" => ShapeKind::OffPage,
        "stored_data" | "datastorage" => ShapeKind::StoredData,
        "step" => ShapeKind::Chevron,
        "singlearrow" => ShapeKind::BlockArrow,
        "doublearrow" => ShapeKind::DoubleArrow,
        "callout" => ShapeKind::Speech,
        "cross" => ShapeKind::Plus,
        "cube" => ShapeKind::Cube,
        "folder" => ShapeKind::Package,
        "component" | "module" => ShapeKind::Component,
        "pentagon" => ShapeKind::Pentagon,
        "octagon" | "octagon2" => ShapeKind::Octagon,
        "star" => ShapeKind::Star,
        "heart" => ShapeKind::Heart,
        _ => return None,
    })
}

/// BPMN draw.io cuma punya beberapa nama shape; bedanya di atribut gayanya.
fn bpmn_kind(c: &Cell, shape: &str) -> Option<ShapeKind> {
    let get = |k| c.get(k).unwrap_or_default();
    Some(match shape.strip_prefix("mxgraph.bpmn.")? {
        "event" | "shape" if get("outline") == "end" => match get("symbol") {
            "terminate" => ShapeKind::TerminateEvent,
            _ => ShapeKind::EndEvent,
        },
        "event" | "shape" => match (get("symbol"), get("outline")) {
            ("message", _) => ShapeKind::MessageStart,
            ("timer", _) => ShapeKind::TimerStart,
            (_, "standard" | "eventNonint" | "") => ShapeKind::StartEvent,
            _ => ShapeKind::IntermediateEvent,
        },
        "gateway2" | "gateway" => match (get("gwType"), get("symbol")) {
            ("parallel", _) => ShapeKind::Parallel,
            (_, "general") => ShapeKind::Inclusive,
            (_, "multiple" | "parallelMultiple") => ShapeKind::EventGateway,
            _ => ShapeKind::Exclusive,
        },
        "task2" | "task" => match get("taskMarker") {
            _ if get("isLoopSub") == "1" => ShapeKind::Collapsed,
            "user" => ShapeKind::UserTask,
            "service" => ShapeKind::ServiceTask,
            _ => ShapeKind::Task,
        },
        "data2" | "data" => ShapeKind::DataObject,
        _ => return None,
    })
}

/// Shape yang punya arah, jadi ikut berputar mengikuti `direction` draw.io.
fn has_direction(k: ShapeKind) -> bool {
    use ShapeKind::*;
    matches!(k, BlockArrow | DoubleArrow | Chevron | Trapezoid | Delay | Display | OffPage)
}

fn shape_kind(c: &Cell) -> ShapeKind {
    let base = c.get("base").unwrap_or_default();
    let shape = c.get("shape").unwrap_or(base).to_lowercase();
    if let Some(k) = exact_kind(&shape).or_else(|| bpmn_kind(c, &shape)) {
        return k;
    }
    // Urutannya penting: nama yang lebih khusus duluan.
    let table = [
        ("umlactor", ShapeKind::Actor),
        ("decision", ShapeKind::Diamond),
        ("rhombus", ShapeKind::Diamond),
        ("sort", ShapeKind::Diamond),
        ("ellipse", ShapeKind::Ellipse),
        ("endstate", ShapeKind::Ellipse),
        ("start_", ShapeKind::Ellipse),
        ("cylinder", ShapeKind::Cylinder),
        ("database", ShapeKind::Cylinder),
        ("datastore", ShapeKind::Cylinder),
        ("direct_data", ShapeKind::Queue),
        ("cloud", ShapeKind::Cloud),
        ("document", ShapeKind::Document),
        ("note", ShapeKind::Note),
        ("parallelogram", ShapeKind::Parallelogram),
        ("flowchart.data", ShapeKind::Parallelogram),
        ("hexagon", ShapeKind::Hexagon),
        ("preparation", ShapeKind::Hexagon),
        ("predefined", ShapeKind::Process),
        ("process", ShapeKind::Process),
        ("triangle", ShapeKind::Triangle),
        ("actor", ShapeKind::Actor),
    ];
    // Ikon AWS dkk. namanya bisa mengandung kata di atas; jangan salah tebak.
    let library = shape.starts_with("mxgraph.") && !shape.contains("flowchart");
    match table.iter().find(|(k, _)| !library && shape.contains(k)) {
        Some((_, k)) => *k,
        None if c.on("rounded") || library => ShapeKind::Rounded,
        None => ShapeKind::Rect,
    }
}

fn arrow_head(c: &Cell, k: &str, fill: &str, default: &str) -> Head {
    let hollow = c.get(fill) == Some("0");
    match c.get(k).unwrap_or(default) {
        "none" | "" | "dash" | "cross" => Head::None,
        "ERone" | "ERmandOne" => Head::One,
        "ERzeroToOne" => Head::ZeroOne,
        "ERoneToMany" => Head::OneMany,
        "ERzeroToMany" => Head::ZeroMany,
        "block" | "blockThin" if hollow => Head::Hollow,
        "classic" | "classicThin" | "block" | "blockThin" => Head::Triangle,
        "diamond" | "diamondThin" => Head::Diamond,
        "oval" | "circle" | "circlePlus" => Head::Dot,
        s if s.starts_with("ER") => Head::Many,
        _ => Head::Arrow,
    }
}

struct Ctx<'c, 'a> {
    cells: &'c [Cell<'a>],
    ids: HashMap<&'a str, Id>,
    /// Sel yang jadi baris tabel.
    rows: HashMap<&'a str, usize>,
    out: Vec<Element>,
    images: images::Images,
    skipped: usize,
}

fn page(model: Node, name: &str, out: &mut Imported, next: &mut Id) {
    let Some(root) = model.children().find(|n| n.has_tag_name("root")) else {
        out.doc.pages.push(Page { name: name.into(), elements: vec![] });
        return;
    };
    let mut cells: Vec<Cell> = vec![];
    for n in root.children().filter(|n| n.is_element()) {
        // <object label id><mxCell/></object> untuk sel yang punya metadata.
        let cell =
            if n.has_tag_name("mxCell") { Some(n) } else { n.children().find(|c| c.has_tag_name("mxCell")) };
        let Some(cell) = cell else { continue };
        let style = parse_style(cell.attribute("style").unwrap_or_default());
        let raw = n.attribute("label").or(cell.attribute("value")).unwrap_or_default();
        let label =
            if style.get("html").is_some_and(|v| v == "1") { strip_html(raw) } else { raw.trim().to_owned() };
        let id = n.attribute("id").or(cell.attribute("id")).unwrap_or_default();
        cells.push(Cell { id, node: cell, label, style, kids: vec![] });
    }
    let index: HashMap<&str, usize> = cells.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
    let mut tops = vec![];
    for i in 0..cells.len() {
        match cells[i].node.attribute("parent").and_then(|p| index.get(p)) {
            Some(&p) if p != i => cells[p].kids.push(i),
            _ => tops.push(i),
        }
    }
    let mut ids = HashMap::new();
    for c in &cells {
        *next += 1;
        ids.insert(c.id, *next);
    }
    let images = std::mem::take(&mut out.doc.images);
    let mut cx = Ctx { cells: &cells, ids, rows: HashMap::new(), out: vec![], images, skipped: 0 };
    for i in tops {
        cx.walk(i, Vec2::ZERO, None, next, 0);
    }
    // Konektor ke sel yang akhirnya nggak digambar (grup, layer) dilepas.
    let drawn: std::collections::HashSet<Id> =
        cx.out.iter().filter(|e| e.shape().is_some()).map(|e| e.id).collect();
    for e in &mut cx.out {
        if let Some(c) = e.connector_mut() {
            for end in [&mut c.a, &mut c.b] {
                end.bind = end.bind.filter(|b| drawn.contains(&b.id));
            }
        }
        fix_self_loop(e);
    }
    out.doc.images = cx.images;
    out.skipped += cx.skipped;
    out.doc.pages.push(Page { name: name.into(), elements: cx.out });
}

impl<'a> Ctx<'_, 'a> {
    fn walk(&mut self, i: usize, origin: Vec2, group: Option<Id>, next: &mut Id, depth: usize) {
        let c = &self.cells[i];
        if c.node.attribute("visible") == Some("0") || depth > 100 {
            return;
        }
        if c.is("edge") {
            self.edge(i, origin, group);
            return;
        }
        let (mut origin, mut group) = (origin, group);
        if c.is("vertex") {
            let Some(rect) = self.rect(c, origin) else { return };
            origin = rect.min.to_vec2();
            if c.get("base") == Some("group") {
                group = group.or(Some(self.ids[c.id]));
            } else if self.vertex(i, rect, group, next) {
                return; // Isinya sudah dilebur jadi satu tabel.
            }
        }
        for &k in &c.kids {
            self.walk(k, origin, group, next, depth + 1);
        }
    }

    fn rect(&self, c: &Cell, origin: Vec2) -> Option<Rect> {
        let g = c.geometry()?;
        let n = |k: &str| finite(g.attribute(k).and_then(|v| v.parse().ok()).unwrap_or(0.0));
        let size = vec2(n("width"), n("height")).max(Vec2::splat(1.0));
        let mut min = pos2(n("x"), n("y"));
        if g.attribute("relative") == Some("1") {
            // Posisi relatif terhadap ukuran induknya (port, badge).
            let p = c.node.attribute("parent").and_then(|p| self.cells.iter().find(|c| c.id == p))?;
            let pg = p.geometry();
            let pn = |k: &str| pg.and_then(|g| g.attribute(k)?.parse::<f32>().ok()).unwrap_or(0.0);
            min = pos2(min.x * finite(pn("width")), min.y * finite(pn("height")));
            if let Some(o) = g.children().find(|n| n.attribute("as") == Some("offset")) {
                min += point(o).to_vec2();
            }
        }
        Some(Rect::from_min_size(min + origin, size))
    }

    fn style(&self, c: &Cell, edge: bool) -> Style {
        let sketch = c.on("sketch");
        let stroke = color(c.get("strokeColor"));
        let is_text = c.get("base") == Some("text") || c.get("base") == Some("edgeLabel");
        let ink = stroke.flatten().unwrap_or([0, 0, 0]);
        let text = color(c.get("fontColor")).flatten().unwrap_or([0, 0, 0]);
        let family = c.get("fontFamily").unwrap_or_default().to_lowercase();
        Style {
            stroke: ink,
            // Bawaan draw.io: kotak putih, bukan transparan.
            fill: if edge || is_text && stroke.is_none() && c.get("fillColor").is_none() {
                None
            } else {
                color(c.get("fillColor")).unwrap_or(Some([255, 255, 255]))
            },
            fill_style: match c.get("fillStyle") {
                Some("cross-hatch") => FillStyle::Cross,
                Some("solid") => FillStyle::Solid,
                _ if sketch => FillStyle::Hachure,
                _ => FillStyle::Solid,
            },
            width: match stroke {
                Some(None) if !edge => 0.0,
                None if is_text => 0.0,
                _ => c.num("strokeWidth").unwrap_or(1.0).clamp(0.5, 40.0),
            },
            dash: match (c.on("dashed"), c.get("dashPattern")) {
                (true, Some(p)) if p.starts_with("1 ") || p.starts_with("2 ") => Dash::Dotted,
                (true, _) => Dash::Dashed,
                _ => Dash::Solid,
            },
            sketch: sketch as u8,
            opacity: (c.num("opacity").unwrap_or(100.0) / 100.0).clamp(0.0, 1.0),
            font: if family.contains("courier") || family.contains("mono") {
                Font::Mono
            } else if sketch || family.contains("daughter") || family.contains("comic") {
                Font::Hand
            } else {
                Font::Sans
            },
            font_size: c.num("fontSize").unwrap_or(if edge { 11.0 } else { 12.0 }).clamp(4.0, 400.0),
            text: (text != ink).then_some(text),
        }
    }

    fn element(&self, id: Id, style: Style, group: Option<Id>, kind: Kind) -> Element {
        Element { group, ..Element::new(id, style, "", kind) }
    }

    /// Return true kalau anak-anaknya sudah ikut ditangani.
    fn vertex(&mut self, i: usize, rect: Rect, group: Option<Id>, next: &mut Id) -> bool {
        let c = &self.cells[i];
        let id = self.ids[c.id];
        let mut style = self.style(c, false);
        let shape = c.get("shape").unwrap_or_default();
        let make = |shape| Kind::Shape { shape, rect, wrap: false };

        let is_table = shape == "table" || c.get("childLayout") == Some("stackLayout");
        if is_table && c.kids.iter().all(|k| self.cells[*k].is("vertex")) && !c.kids.is_empty() {
            let mut lines = vec![c.label.replace('\n', " ")];
            for &k in &c.kids {
                let text = self.row_text(k, 0);
                self.alias(k, id, 0, (!text.trim().is_empty()).then_some(lines.len() - 1));
                // Garis pemisah UML cuma sel kosong; nggak perlu jadi baris.
                if !text.trim().is_empty() {
                    lines.push(text);
                }
            }
            let mut e = self.element(id, style, group, make(ShapeKind::Card));
            e.text = lines.join("\n");
            let need =
                title_height(&e.style) + ROWS_PAD * 2.0 + (lines.len() as f32 - 1.0) * row_height(&e.style);
            if let Kind::Shape { rect, .. } = &mut e.kind {
                rect.max.y = rect.max.y.max(rect.min.y + need);
            }
            self.out.push(e);
            return true;
        }

        let image = c.get("image").or_else(|| shape.strip_prefix("image="));
        if let Some(src) = image {
            let mut e = self.element(id, style, group, make(ShapeKind::Image));
            e.text = c.label.clone();
            e.angle = angle(c);
            match data_url(src).and_then(|b| image_file::load(&b).ok()) {
                Some((blob, _)) => {
                    e.style.fill = None;
                    e.image = Some(images::insert(&mut self.images, blob));
                }
                None => {
                    // Gambar dari internet nggak diunduh; sisakan kotak penanda.
                    self.skipped += 1;
                    e.kind = make(ShapeKind::Rounded);
                    (e.style.width, e.style.dash) = (1.0, Dash::Dashed);
                }
            }
            self.out.push(e);
            return false;
        }

        let lane = c.get("base") == Some("swimlane") || shape == "swimlane";
        let kind = if lane { ShapeKind::Rect } else { shape_kind(c) };
        let mut e = self.element(id, style.clone(), group, make(kind));
        e.angle = angle(c);
        // Segitiga dan silinder draw.io diputar lewat `direction`; segitiganya bawaan menghadap kanan.
        let quarter = match (kind, c.get("direction").unwrap_or("east")) {
            (ShapeKind::Triangle, "east") | (ShapeKind::Cylinder, "south") => 1.0,
            (ShapeKind::Triangle, "south") | (ShapeKind::Cylinder, "west") => 2.0,
            (ShapeKind::Triangle, "west") | (ShapeKind::Cylinder, "north") => 3.0,
            (k, "south") if has_direction(k) => 1.0,
            (k, "west") if has_direction(k) => 2.0,
            (k, "north") if has_direction(k) => 3.0,
            _ => 0.0,
        };
        if quarter != 0.0 {
            let size = if quarter == 2.0 { rect.size() } else { rect.size().yx() };
            e.kind =
                Kind::Shape { shape: kind, rect: Rect::from_center_size(rect.center(), size), wrap: false };
            e.angle = norm_angle(e.angle + quarter * std::f32::consts::FRAC_PI_2);
        }

        let lines = c.label.lines().count().max(1) as f32;
        let h = lines * style.font_size * 1.35;
        let below = c.get("verticalLabelPosition") == Some("bottom") && !kind.label_below();
        let top = c.get("verticalAlign") == Some("top") && rect.height() > h * 2.0;
        let left = c.get("align") == Some("left");
        // Label shape ikon memang sudah digambar di bawahnya.
        let place = if c.label.is_empty() || kind.label_below() {
            None
        } else if lane && c.get("horizontal") == Some("0") {
            let w = c.num("startSize").unwrap_or(23.0).min(rect.width());
            Some(Rect::from_min_size(rect.min, vec2(w, rect.height())))
        } else if lane {
            Some(Rect::from_min_size(rect.min, vec2(rect.width(), c.num("startSize").unwrap_or(23.0))))
        } else if below {
            Some(Rect::from_min_size(
                rect.left_bottom() + vec2(-30.0, 2.0),
                vec2(rect.width() + 60.0, h + 8.0),
            ))
        } else if top {
            Some(Rect::from_min_size(rect.min + vec2(0.0, 4.0), vec2(rect.width(), h + 8.0)))
        } else if left || quarter != 0.0 {
            Some(rect)
        } else {
            None
        };
        let Some(area) = place else {
            e.text = c.label.clone();
            self.out.push(e);
            return false;
        };

        // Label yang nggak di tengah shape jadi elemen teks sendiri, dikelompokkan bareng shape-nya.
        *next += 1;
        let label_id = *next;
        // Kontainer jangan dikelompokkan: isinya nggak ikut, jadi malah bikin bingung.
        let tie = group.or((c.kids.is_empty() && !lane).then(|| {
            *next += 1;
            *next
        }));
        e.group = tie;
        style.stroke = style.text.take().unwrap_or(style.stroke);
        let invisible = e.style.width == 0.0 && e.style.fill.is_none();
        if lane {
            // Garis bawah judul.
            let vertical = c.get("horizontal") == Some("0");
            let from = if vertical { area.right_top() } else { area.left_bottom() };
            let end = |pos| End { pos, bind: None, head: Head::None };
            *next += 1;
            let line = Connector::new(end(from), end(area.max), Route::Straight);
            let sep =
                self.element(*next, Style { fill: None, ..e.style.clone() }, tie, Kind::Connector(line));
            self.out.push(e);
            self.out.push(sep);
        } else if !invisible {
            self.out.push(e);
        }
        let label_id = if invisible && !lane { id } else { label_id };
        let mut t = if left && !lane {
            let pad = c.num("spacingLeft").unwrap_or(0.0) + 4.0;
            let y = if top { area.min.y } else { area.center().y - h / 2.0 };
            let r = Rect::from_min_size(pos2(area.min.x + pad, y), vec2((area.width() - pad).max(8.0), h));
            let wrap = c.get("whiteSpace") == Some("wrap");
            self.element(label_id, style, tie, Kind::Shape { shape: ShapeKind::Text, rect: r, wrap })
        } else {
            let st = Style { width: 0.0, fill: None, ..style };
            let mut r = area;
            let mut turn = 0.0;
            if lane && c.get("horizontal") == Some("0") {
                r = Rect::from_center_size(area.center(), area.size().yx());
                turn = -std::f32::consts::FRAC_PI_2;
            }
            let mut t =
                self.element(label_id, st, tie, Kind::Shape { shape: ShapeKind::Rect, rect: r, wrap: false });
            t.angle = turn;
            t
        };
        t.text = c.label.clone();
        if !below && !lane && quarter == 0.0 {
            t.rotate(rect.center(), angle(c));
        }
        self.out.push(t);
        false
    }

    fn row_text(&self, i: usize, depth: usize) -> String {
        let c = &self.cells[i];
        let mut parts = vec![c.label.clone()];
        if depth < 20 {
            parts.extend(c.kids.iter().map(|k| self.row_text(*k, depth + 1)));
        }
        parts.retain(|p| !p.is_empty());
        parts.join("  ")
    }

    /// Konektor ke baris tabel dialihkan ke tabelnya.
    fn alias(&mut self, i: usize, to: Id, depth: usize, row: Option<usize>) {
        self.ids.insert(self.cells[i].id, to);
        self.rows.extend(row.map(|r| (self.cells[i].id, r)));
        if depth < 20 {
            for k in self.cells[i].kids.clone() {
                self.alias(k, to, depth + 1, row);
            }
        }
    }

    fn edge(&mut self, i: usize, origin: Vec2, group: Option<Id>) {
        let c = &self.cells[i];
        let g = c.geometry();
        let find = |name: &str| {
            g.and_then(|g| g.children().find(|n| n.attribute("as") == Some(name))).map(|n| point(n) + origin)
        };
        let end = |attr: &str, pos: &str, x: &str, y: &str, head| {
            let bind = c.node.attribute(attr).and_then(|t| self.ids.get(t)).map(|id| {
                let side = c.num(x).zip(c.num(y)).and_then(|(x, y)| boundary_side(x, y));
                Bind::new(*id, side).row(c.node.attribute(attr).and_then(|t| self.rows.get(t)).copied())
            });
            (bind.is_some() || find(pos).is_some()).then(|| End {
                pos: find(pos).unwrap_or_default(),
                bind,
                head,
            })
        };
        let a =
            end("source", "sourcePoint", "exitX", "exitY", arrow_head(c, "startArrow", "startFill", "none"));
        let b =
            end("target", "targetPoint", "entryX", "entryY", arrow_head(c, "endArrow", "endFill", "classic"));
        let (Some(a), Some(b)) = (a, b) else {
            self.skipped += 1;
            return;
        };
        let via: Vec<Pos2> = g
            .and_then(|g| g.children().find(|n| n.attribute("as") == Some("points")))
            .map(|n| n.children().filter(Node::is_element).map(|n| point(n) + origin).collect())
            .unwrap_or_default();
        let bent = matches!(
            c.get("edgeStyle"),
            Some(
                "orthogonalEdgeStyle"
                    | "elbowEdgeStyle"
                    | "entityRelationEdgeStyle"
                    | "segmentEdgeStyle"
                    | "isometricEdgeStyle"
            )
        );
        let route = if c.on("curved") {
            Route::Curved
        } else if bent {
            Route::Elbow
        } else {
            Route::Straight
        };
        let kind = Kind::Connector(Connector::new(a, b, route).via(via));
        let mut e = self.element(self.ids[c.id], self.style(c, true), group, kind);
        let mut labels = vec![c.label.clone()];
        for &k in &c.kids {
            let label = self.cells[k].label.clone();
            // Letaknya dari -1 (awal) sampai 1 (akhir); yang mepet ujung jadi tulisan ujung.
            let at = self.cells[k].geometry().and_then(|g| g.attribute("x")?.parse::<f32>().ok());
            let slot = match at {
                Some(x) if x <= -0.6 => Some(0),
                Some(x) if x >= 0.6 => Some(1),
                _ => None,
            };
            let ends = e.connector_mut().map(|c| &mut c.ends);
            match slot.and_then(|i| ends.map(|e| &mut e[i])).filter(|t| t.is_empty()) {
                Some(end) => *end = label,
                None => labels.push(label),
            }
            if let Some(s) = self.cells[k].num("fontSize") {
                e.style.font_size = s.clamp(4.0, 400.0);
            }
        }
        labels.retain(|l| !l.is_empty());
        e.text = labels.join(" ");
        self.out.push(e);
    }
}

fn angle(c: &Cell) -> f32 {
    norm_angle(c.num("rotation").unwrap_or(0.0).to_radians())
}

fn point(n: Node) -> Pos2 {
    let v = |k: &str| finite(n.attribute(k).and_then(|v| v.parse().ok()).unwrap_or(0.0));
    pos2(v("x"), v("y"))
}
