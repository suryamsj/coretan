//! Baca file `.excalidraw`.
mod write;
pub use write::{Written, write};

use super::values::{as_rect, boundary_side, data_url, finite, fix_self_loop, hex};
use super::{Imported, image_file};
use crate::domain::geometry::{Geo, catmull};
use crate::domain::*;
use egui::{Pos2, Rect, Vec2, pos2, vec2};
use serde_json::Value;
use std::collections::HashMap;

/// Garis pensil Excalidraw sekian kali lebih tebal dari angkanya.
const PEN: f32 = 3.5;

pub fn read(v: &Value) -> Result<Imported, String> {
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
                    Some(
                        "rectangle"
                            | "diamond"
                            | "ellipse"
                            | "text"
                            | "image"
                            | "embeddable"
                            | "iframe"
                            | "frame"
                            | "magicframe"
                    )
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
                w if matches!(kind, "freedraw" | "draw") => (finite(w) * PEN).clamp(0.5, 40.0),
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
            locked: e["locked"] == true,
            link: e["link"].as_str().filter(|l| !l.trim().is_empty()).map(|l| Goto::Web(l.trim().into())),
            ..Element::new(0, Style::default(), "", shape(ShapeKind::Rect))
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
                    let rect = rect.expand2(vec2(el.style.font_size, el.style.font_size * 0.5));
                    el.kind = Kind::Shape { shape: ShapeKind::Rect, rect, wrap: false };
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
                match file.and_then(data_url).and_then(|b| image_file::load(&b).ok()) {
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
                    Some(Bind::new(ids[id], side.filter(|_| e["elbowed"] == true)))
                };
                let head = |k: &str| match e[k].as_str() {
                    None => Head::None,
                    Some("triangle") => Head::Triangle,
                    Some("triangle_outline") => Head::Hollow,
                    Some("diamond_outline") => Head::OpenDiamond,
                    Some(s) if s.starts_with("diamond") => Head::Diamond,
                    Some("cardinality_one" | "crowfoot_one" | "cardinality_exactly_one") => Head::One,
                    Some("cardinality_zero_or_one") => Head::ZeroOne,
                    Some("cardinality_one_or_many" | "crowfoot_one_or_many") => Head::OneMany,
                    Some("cardinality_zero_or_many") => Head::ZeroMany,
                    Some(s) if s.contains("many") || s == "crowfoot" => Head::Many,
                    Some(s) if s == "dot" || s.starts_with("circle") => Head::Dot,
                    Some(_) => Head::Arrow,
                };
                let elbow = e["elbowed"] == true;
                let closed = p.len() > 3 && p[0].distance(p[p.len() - 1]) < 1.0;
                if let Some(rect) = as_rect(&p).filter(|_| closed && kind == "line") {
                    el.style.width = if stroke.is_some() { el.style.width } else { 0.0 };
                    el.kind = Kind::Shape { shape: ShapeKind::Rect, rect, wrap: false };
                    out.push(el);
                    continue;
                }
                if closed && el.style.fill.take().is_some() {
                    skipped += 1; // Isian poligon bebas belum ada, garisnya tetap masuk.
                    if stroke.is_none() {
                        continue;
                    }
                }
                if p.len() > 40 && kind == "line" {
                    el.kind = Kind::Draw { pts: if rounded { catmull(&p) } else { p } };
                } else {
                    let (a, b) = (p.remove(0), p.pop().unwrap());
                    el.kind = Kind::Connector(Connector {
                        a: End { pos: a, bind: bind("startBinding"), head: head("startArrowhead") },
                        b: End { pos: b, bind: bind("endBinding"), head: head("endArrowhead") },
                        ends: Default::default(),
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
