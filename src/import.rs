//! Baca file Excalidraw dan draw.io jadi `Doc`. Yang nggak punya padanan dilewati dan dihitung.
use crate::geom::{Geo, catmull};
use crate::images;
use crate::model::*;
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use egui::{Pos2, Rect, Vec2, pos2, vec2};
use resvg::usvg::roxmltree::{Document, Node, ParsingOptions};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;

pub struct Imported {
    pub doc: Doc,
    /// Elemen yang dilewati karena nggak didukung.
    pub skipped: usize,
}

pub const EXTENSIONS: &[&str] = &["excalidraw", "drawio", "dio", "xml"];

/// `None` kalau isinya bukan format luar (berarti coba sebagai file Coretan).
pub fn detect(s: &str) -> Option<Result<Imported, String>> {
    let t = s.trim_start_matches('\u{feff}').trim_start();
    if t.starts_with('<') {
        return Some(drawio(t));
    }
    let v: Value = serde_json::from_str(t).ok()?;
    (v.get("type")?.as_str()? == "excalidraw").then(|| excalidraw(&v))
}

fn finite(v: f32) -> f32 {
    if v.is_finite() { v.clamp(-1e6, 1e6) } else { 0.0 }
}

fn seed(id: Id) -> u64 {
    id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 12
}

fn hex(s: &str) -> Option<Rgb> {
    let h = s.trim().strip_prefix('#')?;
    if !h.is_ascii() {
        return None;
    }
    let one = |i: usize| u8::from_str_radix(h.get(i..i + 1)?, 16).ok().map(|v| v * 17);
    let two = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    match h.len() {
        3 | 4 => Some([one(0)?, one(1)?, one(2)?]),
        6 | 8 => Some([two(0)?, two(2)?, two(4)?]),
        _ => None,
    }
}

fn data_url(s: &str) -> Option<Vec<u8>> {
    let (head, body) = s.strip_prefix("data:")?.split_once(',')?;
    // draw.io membuang ";base64" karena titik koma dipakai pemisah style.
    if head.contains("base64") || !body.contains(['<', '%']) {
        B64.decode(body.trim().trim_end_matches('=').to_owned() + pad(body)).ok()
    } else {
        Some(percent(body))
    }
}

fn pad(body: &str) -> &'static str {
    ["", "", "==", "="][body.trim().trim_end_matches('=').len() % 4]
}

fn percent(s: &str) -> Vec<u8> {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        let code = (b[i] == b'%')
            .then(|| std::str::from_utf8(b.get(i + 1..i + 3)?).ok())
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(code.unwrap_or(b[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    out
}

// ---------------------------------------------------------------- Excalidraw

pub fn excalidraw(v: &Value) -> Result<Imported, String> {
    let empty = vec![];
    let src: Vec<&Value> = v
        .get("elements")
        .and_then(Value::as_array)
        .unwrap_or(&empty)
        .iter()
        .filter(|e| !e["isDeleted"].as_bool().unwrap_or(false))
        .collect();
    let mut ids: HashMap<&str, Id> = HashMap::new();
    for e in &src {
        for id in std::iter::once(&e["id"]).chain(e["groupIds"].as_array().and_then(|g| g.last())) {
            let next = ids.len() as Id + 1;
            ids.entry(id.as_str().unwrap_or_default()).or_insert(next);
        }
    }
    let mut next = ids.len() as Id;
    let num = |e: &Value, k: &str| finite(e[k].as_f64().unwrap_or(0.0) as f32);
    let text = |e: &'_ Value| {
        let t = e["originalText"].as_str().or(e["text"].as_str()).unwrap_or_default();
        t.replace('\r', "")
    };
    let font = |e: &Value| match e["fontFamily"].as_u64() {
        Some(2 | 6 | 7 | 9) => Font::Sans,
        Some(3 | 8) => Font::Mono,
        _ => Font::Hand,
    };
    let labels: HashMap<&str, &Value> =
        src.iter().filter_map(|e| Some((e["containerId"].as_str()?, *e))).collect();
    let is_shape = |id: &str| {
        src.iter().any(|e| {
            e["id"] == id
                && matches!(
                    e["type"].as_str(),
                    Some("rectangle" | "diamond" | "ellipse" | "text" | "image" | "embeddable" | "iframe" | "frame" | "magicframe")
                )
        })
    };

    let mut doc = Doc::default();
    let mut out = vec![];
    let mut skipped = 0;
    for e in &src {
        let kind = e["type"].as_str().unwrap_or_default();
        let container = e["containerId"].as_str().filter(|c| ids.contains_key(c));
        if kind == "text" && container.is_some() {
            continue;
        }
        let rect = Rect::from_min_size(
            pos2(num(e, "x"), num(e, "y")),
            vec2(num(e, "width").abs(), num(e, "height").abs()).max(Vec2::splat(1.0)),
        );
        let label = labels.get(e["id"].as_str().unwrap_or_default());
        let words = label.unwrap_or(e);
        let stroke = hex(e["strokeColor"].as_str().unwrap_or_default());
        let style = Style {
            stroke: stroke.unwrap_or(INK),
            fill: hex(e["backgroundColor"].as_str().unwrap_or_default()),
            fill_style: match e["fillStyle"].as_str() {
                Some("solid") => FillStyle::Solid,
                Some("cross-hatch") => FillStyle::Cross,
                _ => FillStyle::Hachure,
            },
            width: match e["strokeWidth"].as_f64().unwrap_or(2.0) as f32 {
                _ if stroke.is_none() && !matches!(kind, "text" | "arrow" | "line") => 0.0,
                2.0 => 1.75,
                4.0 => 3.5,
                w => finite(w).clamp(0.5, 40.0),
            },
            dash: match e["strokeStyle"].as_str() {
                Some("dashed") => Dash::Dashed,
                Some("dotted") => Dash::Dotted,
                _ => Dash::Solid,
            },
            sketch: e["roughness"].as_f64().unwrap_or(1.0).round().clamp(0.0, 2.0) as u8,
            opacity: (e["opacity"].as_f64().unwrap_or(100.0) as f32 / 100.0).clamp(0.0, 1.0),
            font: font(words),
            font_size: match words["fontSize"].as_f64() {
                Some(s) => (s as f32).clamp(4.0, 400.0),
                None => 20.0,
            },
            text: label.and_then(|l| hex(l["strokeColor"].as_str()?)).filter(|c| Some(*c) != stroke),
        };
        let shape = |shape| Kind::Shape { shape, rect, wrap: false };
        let rounded = !e["roundness"].is_null();
        let mut el = Element {
            id: ids[e["id"].as_str().unwrap_or_default()],
            seed: e["seed"].as_u64().unwrap_or(1),
            group: e["groupIds"].as_array().and_then(|g| g.last()?.as_str()).map(|g| ids[g]),
            style,
            text: label.map(|l| text(l)).unwrap_or_default(),
            angle: norm_angle(num(e, "angle")),
            image: None,
            kind: shape(ShapeKind::Rect),
        };
        let pts = || -> Vec<Pos2> {
            let at = |p: &Value, i: usize| finite(p[i].as_f64().unwrap_or(0.0) as f32);
            let raw = e["points"].as_array().unwrap_or(&empty);
            let p: Vec<Pos2> = raw.iter().map(|p| rect.min + vec2(at(p, 0), at(p, 1))).collect();
            // Porosnya tengah kotak titik-titiknya, bukan x/y elemen.
            if p.is_empty() {
                return p;
            }
            let g = Geo { kind: ShapeKind::Rect, rect: Rect::from_points(&p), angle: num(e, "angle") };
            p.into_iter().map(|q| g.place(q)).collect()
        };
        match kind {
            "rectangle" if rounded => el.kind = shape(ShapeKind::Rounded),
            "rectangle" => {}
            "ellipse" => el.kind = shape(ShapeKind::Ellipse),
            "diamond" => el.kind = shape(ShapeKind::Diamond),
            "text" => {
                let wrap = e["autoResize"] == false;
                el.text = text(e);
                el.style.fill = None;
                el.kind = Kind::Shape { shape: ShapeKind::Text, rect, wrap };
                // Font kita beda lebar; teks rata tengah digeser supaya tengahnya tetap.
                if !wrap && e["textAlign"] == "center" && !el.text.is_empty() {
                    el.kind = shape(ShapeKind::Rect);
                    el.style.width = 0.0;
                }
            }
            "embeddable" | "iframe" => el.text = e["link"].as_str().unwrap_or("Embed").to_owned(),
            "frame" | "magicframe" => {
                next += 1;
                let title = Element {
                    id: next,
                    style: Style { width: 1.0, font: Font::Sans, font_size: 14.0, ..el.style.clone() },
                    text: e["name"].as_str().unwrap_or("Frame").to_owned(),
                    kind: Kind::Shape {
                        shape: ShapeKind::Text,
                        rect: rect.translate(vec2(0.0, -22.0)),
                        wrap: false,
                    },
                    ..el.clone()
                };
                out.push(title);
                el.style.sketch = 0;
            }
            "image" => {
                let file = v["files"][e["fileId"].as_str().unwrap_or_default()]["dataURL"].as_str();
                match file.and_then(data_url).and_then(|b| images::load(&b).ok()) {
                    Some((blob, _)) => el.image = Some(images::insert(&mut doc.images, blob)),
                    None => {
                        skipped += 1;
                        continue;
                    }
                }
                el.kind = shape(ShapeKind::Image);
                el.style.fill = None;
            }
            "freedraw" | "draw" => {
                let p = pts();
                if p.is_empty() {
                    continue;
                }
                el.angle = 0.0;
                el.kind = Kind::Draw { pts: p };
            }
            "arrow" | "line" => {
                let mut p = pts();
                if p.len() < 2 {
                    continue;
                }
                el.angle = 0.0;
                let bind = |k: &str| {
                    let b = &e[k];
                    let id = b["elementId"].as_str().filter(|i| is_shape(i))?;
                    let f = |i: usize| b["fixedPoint"][i].as_f64();
                    let side = f(0).zip(f(1)).and_then(|(x, y)| boundary_side(x as f32, y as f32));
                    Some(Bind { id: ids[id], side: side.filter(|_| e["elbowed"] == true) })
                };
                let head = |k: &str| match e[k].as_str() {
                    None => Head::None,
                    Some("triangle") => Head::Triangle,
                    Some("triangle_outline") => Head::Hollow,
                    Some(s) if s.starts_with("diamond") => Head::Diamond,
                    Some(s) if s.contains("many") || s == "crowfoot" => Head::Many,
                    Some(s) if s == "dot" || s.starts_with("circle") => Head::Dot,
                    Some(_) => Head::Arrow,
                };
                let elbow = e["elbowed"] == true;
                let closed = p.len() > 3 && p[0].distance(p[p.len() - 1]) < 1.0;
                if closed && el.style.fill.take().is_some() {
                    skipped += 1; // Isian poligon bebas belum ada, garisnya tetap masuk.
                }
                if p.len() > 40 && kind == "line" {
                    el.kind = Kind::Draw { pts: if rounded { catmull(&p) } else { p } };
                } else {
                    let (a, b) = (p.remove(0), p.pop().unwrap());
                    el.kind = Kind::Connector(Connector {
                        a: End { pos: a, bind: bind("startBinding"), head: head("startArrowhead") },
                        b: End { pos: b, bind: bind("endBinding"), head: head("endArrowhead") },
                        route: match (elbow, rounded && !p.is_empty()) {
                            (true, _) => Route::Elbow,
                            (_, true) => Route::Curved,
                            _ => Route::Straight,
                        },
                        via: if elbow { vec![] } else { p },
                    });
                    fix_self_loop(&mut el);
                }
            }
            _ => {
                skipped += 1;
                continue;
            }
        }
        out.push(el);
    }
    doc.pages[0].elements = out;
    Ok(Imported { doc, skipped })
}

/// Konektor kita nggak bisa nempel dua ujung ke shape yang sama tanpa sisi yang jelas.
fn fix_self_loop(e: &mut Element) {
    if let Some(c) = e.connector_mut() {
        let same = c.a.bind.zip(c.b.bind).is_some_and(|(a, b)| a.id == b.id);
        if same && (c.a.bind.unwrap().side.is_none() || c.b.bind.unwrap().side.is_none()) {
            c.a.bind = c.a.bind.map(|b| Bind { side: Some(Side::Right), ..b });
            c.b.bind = c.b.bind.map(|b| Bind { side: Some(Side::Bottom), ..b });
        }
    }
}

fn boundary_side(x: f32, y: f32) -> Option<Side> {
    let d = [(y, Side::Top), (1.0 - x, Side::Right), (1.0 - y, Side::Bottom), (x, Side::Left)];
    let m = d.into_iter().min_by(|a, b| a.0.total_cmp(&b.0))?;
    (m.0 < 0.02).then_some(m.1)
}

// ---------------------------------------------------------------- draw.io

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
    Document::parse_with_options(s, opt).map_err(|e| format!("Not a readable draw.io file: {e}"))
}

pub fn drawio(s: &str) -> Result<Imported, String> {
    let doc = xml(s)?;
    let root = doc.root_element();
    // SVG hasil export draw.io menyimpan diagram aslinya di atribut `content`.
    if root.has_tag_name("svg") || root.tag_name().name() == "svg" {
        let inner = root.attribute("content").ok_or("This SVG has no draw.io diagram inside")?;
        let inner = if inner.trim_start().starts_with('<') {
            inner.to_owned()
        } else {
            String::from_utf8_lossy(&percent(inner)).into_owned()
        };
        if xml(&inner)?.root_element().tag_name().name() == "svg" {
            return Err("This SVG has no draw.io diagram inside".into());
        }
        return drawio(&inner);
    }
    let mut out = Imported { doc: Doc { pages: vec![], ..Doc::default() }, skipped: 0 };
    let mut next = 0;
    if root.tag_name().name() == "mxGraphModel" {
        page(root, "Page 1", &mut out, &mut next);
    }
    for (i, d) in root.children().filter(|n| n.has_tag_name("diagram")).enumerate() {
        let name = d.attribute("name").map_or_else(|| format!("Page {}", i + 1), str::to_owned);
        if let Some(m) = d.children().find(|n| n.has_tag_name("mxGraphModel")) {
            page(m, &name, &mut out, &mut next);
        } else if let Some(t) = d.text().map(str::trim).filter(|t| !t.is_empty()) {
            let text = inflate(t)?;
            page(xml(&text)?.root_element(), &name, &mut out, &mut next);
        } else {
            out.doc.pages.push(Page { name, elements: vec![] });
        }
    }
    if out.doc.pages.is_empty() { Err("No draw.io diagram in this file".into()) } else { Ok(out) }
}

/// Halaman terkompresi: base64 -> deflate mentah -> percent-encoding.
fn inflate(t: &str) -> Result<String, String> {
    let bad = |_| "The compressed page in this draw.io file is damaged".to_string();
    let raw = B64.decode(t.split_whitespace().collect::<String>()).map_err(|_| bad(()))?;
    const LIMIT: u64 = 200 << 20;
    let mut buf = vec![];
    flate2::read::DeflateDecoder::new(&raw[..]).take(LIMIT).read_to_end(&mut buf).map_err(|_| bad(()))?;
    if buf.len() as u64 == LIMIT {
        return Err("This draw.io file is too large".into());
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

/// Buang tag HTML, sisakan teks dan baris barunya.
pub fn strip_html(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let tag = &rest[i + 1..];
        let Some(end) = tag.find('>').filter(|_| tag.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!'))
        else {
            out.push('<');
            rest = tag;
            continue;
        };
        let name = tag[..end].split([' ', '/', '\n']).find(|p| !p.is_empty()).unwrap_or("").to_lowercase();
        let close = tag.starts_with('/');
        let block = matches!(name.as_str(), "div" | "p" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "ul" | "ol" | "table");
        if name == "br" || name == "hr" || block && !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        } else if close && matches!(name.as_str(), "td" | "th") {
            out.push(' ');
        }
        rest = &tag[end + 1..];
    }
    out.push_str(rest);
    entities(&out).lines().map(str::trim_end).collect::<Vec<_>>().join("\n").trim().to_owned()
}

fn entities(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.char_indices().take(10).find(|c| c.1 == ';').map(|c| c.0);
        let c = end.and_then(|e| match &rest[1..e] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            n => {
                let n = n.strip_prefix('#')?;
                let code = match n.strip_prefix(['x', 'X']) {
                    Some(h) => u32::from_str_radix(h, 16),
                    None => n.parse(),
                };
                char::from_u32(code.ok()?)
            }
        });
        match (c, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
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

fn shape_kind(c: &Cell) -> ShapeKind {
    let base = c.get("base").unwrap_or_default();
    let shape = c.get("shape").unwrap_or(base).to_lowercase();
    // Urutannya penting: nama yang lebih khusus duluan.
    let table = [
        ("umlactor", ShapeKind::Actor),
        ("decision", ShapeKind::Diamond),
        ("rhombus", ShapeKind::Diamond),
        ("sort", ShapeKind::Diamond),
        ("ellipse", ShapeKind::Ellipse),
        ("endstate", ShapeKind::Ellipse),
        ("start_", ShapeKind::Ellipse),
        ("terminator", ShapeKind::Rounded),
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
        "none" | "" | "ERone" | "ERmandOne" | "ERzeroToOne" | "dash" | "cross" => Head::None,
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
        let cell = if n.has_tag_name("mxCell") { Some(n) } else { n.children().find(|c| c.has_tag_name("mxCell")) };
        let Some(cell) = cell else { continue };
        let style = parse_style(cell.attribute("style").unwrap_or_default());
        let raw = n.attribute("label").or(cell.attribute("value")).unwrap_or_default();
        let label = if style.get("html").is_some_and(|v| v == "1") { strip_html(raw) } else { raw.trim().to_owned() };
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
    let mut cx = Ctx { cells: &cells, ids, out: vec![], images, skipped: 0 };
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
        Element { id, seed: seed(id), group, style, text: String::new(), angle: 0.0, image: None, kind }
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
                lines.push(self.row_text(k, 0));
                self.alias(k, id, 0);
            }
            // Garis pemisah UML cuma sel kosong; nggak perlu jadi baris.
            let mut first = true;
            lines.retain(|l| std::mem::take(&mut first) || !l.trim().is_empty());
            let mut e = self.element(id, style, group, make(ShapeKind::Card));
            e.text = lines.join("\n");
            let need = crate::scene::title_height(&e.style) + 12.0 + (lines.len() as f32 - 1.0) * e.style.font_size * 1.3;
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
            match data_url(src).and_then(|b| images::load(&b).ok()) {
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
            _ => 0.0,
        };
        if quarter != 0.0 {
            let size = if quarter == 2.0 { rect.size() } else { rect.size().yx() };
            e.kind = Kind::Shape { shape: kind, rect: Rect::from_center_size(rect.center(), size), wrap: false };
            e.angle = norm_angle(e.angle + quarter * std::f32::consts::FRAC_PI_2);
        }

        let lines = c.label.lines().count().max(1) as f32;
        let h = lines * style.font_size * 1.35;
        let below = c.get("verticalLabelPosition") == Some("bottom") && kind != ShapeKind::Actor;
        let top = c.get("verticalAlign") == Some("top") && rect.height() > h * 2.0;
        let left = c.get("align") == Some("left");
        // Label Actor memang sudah digambar di bawahnya.
        let place = if c.label.is_empty() || kind == ShapeKind::Actor {
            None
        } else if lane && c.get("horizontal") == Some("0") {
            let w = c.num("startSize").unwrap_or(23.0).min(rect.width());
            Some(Rect::from_min_size(rect.min, vec2(w, rect.height())))
        } else if lane {
            Some(Rect::from_min_size(rect.min, vec2(rect.width(), c.num("startSize").unwrap_or(23.0))))
        } else if below {
            Some(Rect::from_min_size(rect.left_bottom() + vec2(-30.0, 2.0), vec2(rect.width() + 60.0, h + 8.0)))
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
            let line = Connector { a: end(from), b: end(area.max), route: Route::Straight, via: vec![] };
            let sep = self.element(*next, Style { fill: None, ..e.style.clone() }, tie, Kind::Connector(line));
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
    fn alias(&mut self, i: usize, to: Id, depth: usize) {
        self.ids.insert(self.cells[i].id, to);
        if depth < 20 {
            for k in self.cells[i].kids.clone() {
                self.alias(k, to, depth + 1);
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
            let bind = c.node.attribute(attr).and_then(|t| self.ids.get(t)).map(|id| Bind {
                id: *id,
                side: c.num(x).zip(c.num(y)).and_then(|(x, y)| boundary_side(x, y)),
            });
            (bind.is_some() || find(pos).is_some())
                .then(|| End { pos: find(pos).unwrap_or_default(), bind, head })
        };
        let a = end("source", "sourcePoint", "exitX", "exitY", arrow_head(c, "startArrow", "startFill", "none"));
        let b = end("target", "targetPoint", "entryX", "entryY", arrow_head(c, "endArrow", "endFill", "classic"));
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
            Some("orthogonalEdgeStyle" | "elbowEdgeStyle" | "entityRelationEdgeStyle" | "segmentEdgeStyle" | "isometricEdgeStyle")
        );
        let route = if c.on("curved") {
            Route::Curved
        } else if bent {
            Route::Elbow
        } else {
            Route::Straight
        };
        let kind = Kind::Connector(Connector { a, b, route, via });
        let mut e = self.element(self.ids[c.id], self.style(c, true), group, kind);
        let mut labels = vec![c.label.clone()];
        for &k in &c.kids {
            labels.push(self.cells[k].label.clone());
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
