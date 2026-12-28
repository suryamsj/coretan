//! Tulis `.excalidraw`. Kotak, elips, dan belah ketupat jadi shape aslinya; sisanya jadi garis
//! yang dikelompokkan, karena Excalidraw nggak punya shape lain.
use super::super::image_file::data_url;
use super::super::picture::Painter;
use super::super::values::as_rect;
use crate::domain::geometry::{Geo, simplify};
use crate::domain::*;
use crate::render::Scene;
use crate::render::scene::{Paint, Prim};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use egui::{Pos2, Rect, emath::Rot2, pos2, vec2};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

pub struct Written {
    pub text: String,
    /// Shape yang jadi garis lepas.
    pub loose: usize,
}

/// Shape yang juga ada di Excalidraw: jenisnya, dan apakah sudutnya tumpul.
fn native(k: ShapeKind) -> Option<(&'static str, bool)> {
    Some(match k {
        ShapeKind::Rect => ("rectangle", false),
        ShapeKind::Rounded | ShapeKind::Terminator | ShapeKind::Task => ("rectangle", true),
        ShapeKind::Ellipse | ShapeKind::OnPage | ShapeKind::StartEvent => ("ellipse", false),
        ShapeKind::Diamond => ("diamond", false),
        _ => return None,
    })
}

fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn family(f: Font) -> u32 {
    match f {
        Font::Hand => 5,
        Font::Sans => 2,
        Font::Mono => 3,
    }
}

fn arrowhead(h: Head) -> Value {
    json!(match h {
        Head::None => return Value::Null,
        Head::Arrow => "arrow",
        Head::Triangle => "triangle",
        Head::Hollow => "triangle_outline",
        Head::Diamond => "diamond",
        Head::OpenDiamond => "diamond_outline",
        Head::Dot => "circle",
        // Excalidraw nggak punya tanda "nol atau ...", jadi dipakai yang paling dekat.
        Head::One | Head::ZeroOne => "crowfoot_one",
        Head::OneMany => "crowfoot_one_or_many",
        Head::ZeroMany | Head::Many => "crowfoot_many",
    })
}

struct Writer<'a> {
    paint: &'a Painter<'a>,
    scene: &'a Scene,
    out: Vec<Value>,
    files: Map<String, Value>,
    loose: usize,
    /// Shape asli yang bisa ditempeli panah.
    hosts: HashMap<Id, Rect>,
    count: usize,
}

pub fn write(elems: &[&Element], scene: &Scene, paint: &Painter) -> Written {
    let mut w =
        Writer { paint, scene, out: vec![], files: Map::new(), loose: 0, hosts: HashMap::new(), count: 0 };
    for e in elems {
        if let Some((k, r)) = e.shape()
            && (native(k).is_some() || matches!(k, ShapeKind::Text | ShapeKind::Image))
        {
            w.hosts.insert(e.id, r);
        }
    }
    for e in elems {
        match &e.kind {
            Kind::Shape { shape, rect, wrap } => w.shape(e, *shape, *rect, *wrap),
            Kind::Connector(c) => w.connector(e, c),
            Kind::Draw { pts } => {
                let mut v = w.line("freedraw", e, pts);
                v["strokeWidth"] = json!(e.style.width / super::PEN);
                v["pressures"] = json!([]);
                v["simulatePressure"] = json!(true);
                w.out.push(v);
            }
        }
    }
    w.tie();
    let doc = json!({
        "type": "excalidraw",
        "version": 2,
        "source": "Coretan",
        "elements": w.out,
        "appState": { "viewBackgroundColor": "#ffffff", "gridSize": null },
        "files": w.files,
    });
    Written { text: serde_json::to_string_pretty(&doc).unwrap_or_default(), loose: w.loose }
}

impl Writer<'_> {
    /// Kolom yang dipunyai semua elemen Excalidraw.
    fn base(&mut self, kind: &str, e: &Element, r: Rect) -> Value {
        self.count += 1;
        let st = &e.style;
        let groups: Vec<String> = e.group.iter().map(|g| format!("g{g}")).collect();
        let link = match &e.link {
            Some(Goto::Web(url)) => json!(web_address(url)),
            _ => Value::Null,
        };
        json!({
            "id": format!("c{}-{}", e.id, self.count),
            "type": kind,
            "x": r.min.x, "y": r.min.y, "width": r.width(), "height": r.height(),
            "angle": e.angle,
            "strokeColor": if st.width > 0.0 { hex(st.stroke) } else { "transparent".into() },
            "backgroundColor": st.fill.map_or("transparent".into(), hex),
            "fillStyle": match st.fill_style {
                FillStyle::Solid => "solid",
                FillStyle::Hachure => "hachure",
                FillStyle::Cross => "cross-hatch",
            },
            // Lebar garis Excalidraw pilihannya 1, 2, dan 4.
            "strokeWidth": match st.width { 1.75 => 2.0, 3.5 => 4.0, w => w.max(0.5) },
            "strokeStyle": match st.dash {
                Dash::Solid => "solid",
                Dash::Dashed => "dashed",
                Dash::Dotted => "dotted",
            },
            "roughness": st.sketch,
            "opacity": (st.opacity * 100.0).round(),
            "groupIds": groups,
            "frameId": null,
            "roundness": null,
            "seed": e.seed % 2_147_483_647,
            "version": 1,
            "versionNonce": self.count,
            "isDeleted": false,
            "boundElements": [],
            "updated": 1,
            "link": link,
            "locked": e.locked,
        })
    }

    fn line(&mut self, kind: &str, e: &Element, pts: &[Pos2]) -> Value {
        let r = Rect::from_points(pts);
        let first = pts.first().copied().unwrap_or_default();
        let mut v = self.base(kind, e, r);
        // x/y itu titik pertamanya, bukan pojok kotaknya.
        (v["x"], v["y"], v["angle"]) = (json!(first.x), json!(first.y), json!(0.0));
        v["points"] = pts.iter().map(|p| json!([p.x - first.x, p.y - first.y])).collect();
        v["lastCommittedPoint"] = Value::Null;
        v
    }

    /// Bidang tertutup; yang bentuknya kotak jadi kotak sungguhan.
    fn area(&mut self, e: &Element, pts: &mut Vec<Pos2>) -> Value {
        if let Some(r) = as_rect(&simplify(pts)) {
            let mut v = self.base("rectangle", e, r);
            v["angle"] = json!(0.0);
            return v;
        }
        pts.extend(pts.first().copied());
        self.line("line", e, pts)
    }

    fn text(&mut self, e: &Element, text: &str, r: Rect, align: &str) -> Value {
        // Font mereka sedikit lebih lebar, dan yang keluar dari kotaknya kepotong.
        let more = r.width() * 0.15;
        let r = match align {
            "center" => r.expand2(vec2(more / 2.0, 0.0)),
            _ => Rect::from_min_size(r.min, r.size() + vec2(more, 0.0)),
        };
        let mut v = self.base("text", e, r);
        let st = &e.style;
        v["strokeColor"] = json!(hex(st.text.unwrap_or(st.stroke)));
        v["backgroundColor"] = json!("transparent");
        v["text"] = json!(text);
        v["originalText"] = json!(text);
        v["fontSize"] = json!(st.font_size);
        v["fontFamily"] = json!(family(st.font));
        v["textAlign"] = json!(align);
        v["verticalAlign"] = json!(if align == "center" { "middle" } else { "top" });
        v["containerId"] = Value::Null;
        v["autoResize"] = json!(true);
        v["lineHeight"] = json!(1.25);
        v
    }

    fn image(&mut self, e: &Element, r: Rect, mime: &str, url: String) -> Value {
        let mut v = self.base("image", e, r);
        let id = format!("f{}", self.count);
        v["fileId"] = json!(id);
        v["status"] = json!("saved");
        v["scale"] = json!([1, 1]);
        (v["strokeColor"], v["backgroundColor"]) = (json!("transparent"), json!("transparent"));
        let file = json!({ "mimeType": mime, "id": id, "dataURL": url, "created": 1, "lastRetrieved": 1 });
        self.files.insert(id, file);
        v
    }

    /// Tulisan di dalam (atau di tengah garis) `host`.
    fn bound_text(&mut self, host: &mut Value, e: &Element, r: Rect) {
        let mut t = self.text(e, &e.text, r, "center");
        t["containerId"] = host["id"].clone();
        // Lebarnya ikut shape-nya.
        t["autoResize"] = json!(true);
        host["boundElements"] = json!([{ "id": t["id"], "type": "text" }]);
        self.out.push(std::mem::take(host));
        self.out.push(t);
    }

    fn shape(&mut self, e: &Element, kind: ShapeKind, rect: Rect, wrap: bool) {
        match kind {
            ShapeKind::Text => {
                let mut v = self.text(e, &e.text, rect, "left");
                v["autoResize"] = json!(!wrap);
                self.out.push(v);
                return;
            }
            ShapeKind::Image => {
                if let Some(blob) = e.image.as_ref().and_then(|k| self.paint.images.get(k)) {
                    let url = data_url(blob);
                    let mime = url[5..].split(';').next().unwrap_or("image/png").to_owned();
                    let v = self.image(e, rect, &mime, url);
                    self.out.push(v);
                }
                return;
            }
            _ => {}
        }
        let mut e = e.clone();
        let Some((name, round)) = native(kind) else {
            self.loose += 1;
            self.lines(&mut e, true);
            return;
        };
        let mut v = self.base(name, &e, rect);
        if round {
            v["roundness"] = json!({ "type": 3 });
        }
        let copies = sim::Sim::copies_of(&e) > 1;
        if !e.text.is_empty() && e.logo().is_none() && e.stack.is_none() && !kind.label_below() && !copies {
            let r = self.scene.get(e.id).map_or(rect, |c| c.label);
            self.bound_text(&mut v, &e, r);
            return;
        }
        // Logo dan judul auto layout letaknya khusus, jadi ditaruh terpisah lalu dikelompokkan.
        if e.logo().is_some() || !e.text.is_empty() {
            let group = e.group.map_or_else(|| format!("s{}", e.id), |g| format!("g{g}"));
            v["groupIds"] = json!([group]);
        }
        self.out.push(v);
        self.lines(&mut e, false);
    }

    /// Gambar elemen dari garis dan tulisannya. Tanpa `outline`, cuma tulisan dan logonya.
    fn lines(&mut self, e: &mut Element, outline: bool) {
        let (prims, (angle, pivot)) = self.paint.prims(e);
        let start = self.out.len();
        let fill = e.style.fill;
        let place = |p: Pos2| pivot + Rot2::from_angle(angle) * (p - pivot);
        let mut texts: Vec<(Vec<String>, Prim)> = vec![];
        for p in prims {
            match p {
                Prim::Fill { mut pts, paint, .. } if outline => {
                    let color = match paint {
                        Paint::Rgb(c) => c,
                        Paint::Paper => [255, 255, 255],
                    };
                    let mut v = self.area(e, &mut pts);
                    v["strokeColor"] = json!("transparent");
                    v["backgroundColor"] = json!(hex(color));
                    if Some(color) != fill {
                        v["fillStyle"] = json!("solid");
                    }
                    self.out.push(v);
                }
                Prim::Stroke { mut pts, closed, width, color } if outline => {
                    let mut v =
                        if closed { self.area(e, &mut pts) } else { self.line("line", e, &simplify(&pts)) };
                    v["strokeColor"] = json!(hex(color));
                    v["strokeWidth"] = json!(if width == 1.75 { 2.0 } else { width });
                    v["backgroundColor"] = json!("transparent");
                    // Isian dan garis tepi yang bentuknya sama cukup satu elemen.
                    let same = |o: &Value| {
                        ["type", "x", "y", "width", "height", "points"].iter().all(|k| o[k] == v[k])
                            && o["strokeColor"] == "transparent"
                    };
                    if closed && self.out.len() > start && self.out.last().is_some_and(same) {
                        let old = self.out.pop().unwrap_or_default();
                        v["backgroundColor"] = old["backgroundColor"].clone();
                        v["fillStyle"] = old["fillStyle"].clone();
                    }
                    self.out.push(v);
                }
                Prim::Logo { brand, rect } => {
                    let svg = format!(
                        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {0} {0}\"><path fill=\"{1}\" d=\"{2}\"/></svg>",
                        brand.view,
                        hex(brand.color),
                        brand.path
                    );
                    let at = Rect::from_center_size(place(rect.center()), rect.size());
                    let url = format!("data:image/svg+xml;base64,{}", B64.encode(svg));
                    let v = self.image(e, at, "image/svg+xml", url);
                    self.out.push(v);
                }
                Prim::Text { ref line, x, top, size, center, up, .. } => {
                    // Baris yang bersambung digabung lagi jadi satu tulisan.
                    let joined = texts.last_mut().filter(|(lines, first)| match first {
                        Prim::Text { x: x0, top: t0, size: s0, center: c0, up: u0, .. } => {
                            let next = t0 + s0 * 1.35 * lines.len() as f32;
                            (*x0, *s0, *c0, *u0) == (x, size, center, up) && (top - next).abs() < size * 0.4
                        }
                        _ => false,
                    });
                    match joined {
                        Some((lines, _)) => lines.push(line.clone()),
                        None => texts.push((vec![line.clone()], p)),
                    }
                }
                _ => {}
            }
        }
        for (lines, first) in texts {
            let Prim::Text { x, top, center, size, font, color, up, .. } = first else { continue };
            let mut one = e.clone();
            (one.style.font_size, one.style.font, one.style.text) = (size, font, Some(color));
            let widest = lines.iter().map(|l| self.paint.width(&one.style, l)).fold(0.0, f32::max);
            let area = vec2(widest, size * 1.25 * lines.len() as f32);
            let min = pos2(if center { x - widest / 2.0 } else { x }, top);
            let mut r = Rect::from_min_size(min, area);
            match up {
                Some(p) => {
                    let quarter = -std::f32::consts::FRAC_PI_2;
                    r = Rect::from_center_size(p + Rot2::from_angle(quarter) * (r.center() - p), area);
                    one.angle = quarter;
                }
                None => r = Rect::from_center_size(place(r.center()), area),
            }
            let v = self.text(&one, &lines.join("\n"), r, if center { "center" } else { "left" });
            self.out.push(v);
        }
        if e.group.is_none() {
            for v in &mut self.out[start..] {
                v["groupIds"] = json!([format!("s{}", e.id)]);
            }
        }
    }

    fn connector(&mut self, e: &Element, c: &Connector) {
        let Some(cached) = self.scene.get(e.id) else { return };
        let (a, b) = (cached.path[0], cached.path[cached.path.len() - 1]);
        let pts: Vec<Pos2> = match c.route {
            Route::Elbow => simplify(&cached.corners),
            // Lengkung tanpa titik belok tetap perlu beberapa titik supaya melengkung di sana.
            Route::Curved if c.via.is_empty() => {
                let n = cached.path.len() - 1;
                (0..=4).map(|i| cached.path[n * i / 4]).collect()
            }
            _ => std::iter::once(a).chain(c.via.iter().copied()).chain([b]).collect(),
        };
        let (label, ends) = (cached.label, cached.ends);
        let bound = c.a.bind.is_some() || c.b.bind.is_some();
        let plain = !bound && c.a.head == Head::None && c.b.head == Head::None && e.text.is_empty();
        let mut v = self.line(if plain { "line" } else { "arrow" }, e, &pts);
        v["backgroundColor"] = json!("transparent");
        v["startArrowhead"] = arrowhead(c.a.head);
        v["endArrowhead"] = arrowhead(c.b.head);
        for (end, tip, key) in [(&c.a, a, "startBinding"), (&c.b, b, "endBinding")] {
            v[key] = self.binding(end, tip, c.route == Route::Elbow);
        }
        match c.route {
            Route::Curved => v["roundness"] = json!({ "type": 2 }),
            Route::Elbow if !plain => {
                v["elbowed"] = json!(true);
                v["fixedSegments"] = Value::Null;
                v["startIsSpecial"] = Value::Null;
                v["endIsSpecial"] = Value::Null;
            }
            _ => {}
        }
        if e.text.is_empty() {
            self.out.push(v);
        } else {
            self.bound_text(&mut v, e, label);
        }
        for (text, r) in c.ends.iter().zip(ends).filter(|t| !t.0.is_empty()) {
            let v = self.text(e, text, r, "center");
            self.out.push(v);
        }
    }

    fn binding(&self, end: &End, tip: Pos2, elbow: bool) -> Value {
        let Some(b) = end.bind else { return Value::Null };
        let Some(r) = self.hosts.get(&b.id) else { return Value::Null };
        let Some(cached) = self.scene.get(b.id) else { return Value::Null };
        let geo = Geo { kind: ShapeKind::Rect, rect: *r, angle: cached.elem.angle };
        let p = geo.local(tip) - r.min;
        let at = |v: f32, size: f32| (v / size.max(1.0)).clamp(0.0, 1.0);
        let fixed = json!([at(p.x, r.width()), at(p.y, r.height())]);
        json!({
            "elementId": format!("host{}", b.id),
            "focus": 0,
            "gap": 4,
            "fixedPoint": if elbow { fixed } else { Value::Null },
        })
    }

    /// Ganti nama sementara di `binding` dengan id aslinya, dan catat panahnya di shape-nya.
    fn tie(&mut self) {
        let mut names: HashMap<String, usize> = HashMap::new();
        for id in self.hosts.keys() {
            let start = format!("c{id}-");
            let at = self.out.iter().position(|v| v["id"].as_str().is_some_and(|s| s.starts_with(&start)));
            names.extend(at.map(|i| (format!("host{id}"), i)));
        }
        for i in 0..self.out.len() {
            for key in ["startBinding", "endBinding"] {
                let Some(name) = self.out[i][key]["elementId"].as_str().map(str::to_owned) else { continue };
                let Some(&host) = names.get(&name) else {
                    self.out[i][key] = Value::Null;
                    continue;
                };
                self.out[i][key]["elementId"] = self.out[host]["id"].clone();
                let me = json!({ "id": self.out[i]["id"], "type": "arrow" });
                if let Some(list) = self.out[host]["boundElements"].as_array_mut()
                    && !list.contains(&me)
                {
                    list.push(me);
                }
            }
        }
    }
}
