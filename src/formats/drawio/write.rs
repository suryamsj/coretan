//! Tulis `.drawio`. Shape yang punya padanan ditulis sebagai shape aslinya, jadi tetap bisa disunting.
use super::super::image_file::data_url;
use super::super::picture::Painter;
use crate::domain::geometry::Geo;
use crate::domain::*;
use crate::render::Scene;
use crate::render::scene::label_layout;
use egui::{Rect, Vec2, pos2, vec2};
use std::collections::HashMap;
use std::fmt::Write;

pub struct Written {
    pub text: String,
    /// Shape yang disimpan sebagai gambar karena draw.io nggak punya.
    pub pictures: usize,
}

/// Gaya draw.io untuk tiap shape. `None` = nggak ada padanannya.
fn native(k: ShapeKind) -> Option<&'static str> {
    use ShapeKind::*;
    Some(match k {
        Rect => "",
        Rounded => "rounded=1;",
        Ellipse => "ellipse;",
        Triangle => "triangle;direction=north;",
        Trapezoid => "shape=trapezoid;perimeter=trapezoidPerimeter;",
        Pentagon => "shape=mxgraph.basic.pentagon;",
        Octagon => "shape=mxgraph.basic.octagon2;",
        Star => "shape=mxgraph.basic.star;",
        Heart => "shape=mxgraph.basic.heart;",
        Plus => "shape=cross;size=0.33;",
        BlockArrow => "shape=singleArrow;",
        DoubleArrow => "shape=doubleArrow;",
        Chevron => "shape=step;perimeter=stepPerimeter;",
        Step => "shape=mxgraph.arrows2.arrow;dy=0;dx=30;notch=0;",
        Speech => "shape=callout;perimeter=calloutPerimeter;",
        Text => "text;align=left;verticalAlign=top;spacing=0;",
        Image => "shape=image;imageAspect=0;",
        Terminator => "shape=mxgraph.flowchart.terminator;",
        Diamond => "rhombus;",
        Parallelogram => "shape=parallelogram;perimeter=parallelogramPerimeter;fixedSize=1;",
        Process => "shape=process;",
        Document => "shape=document;boundedLbl=1;",
        MultiDocument => "shape=mxgraph.flowchart.multi-document;",
        Hexagon => "shape=hexagon;perimeter=hexagonPerimeter2;fixedSize=1;",
        ManualInput => "shape=manualInput;",
        ManualOperation => "shape=mxgraph.flowchart.manual_operation;",
        Delay => "shape=delay;",
        Display => "shape=mxgraph.flowchart.display;",
        InternalStorage => "shape=internalStorage;",
        PunchedCard => "shape=card;",
        Merge => "shape=mxgraph.flowchart.merge_or_storage;",
        Junction => "shape=sumEllipse;perimeter=ellipsePerimeter;",
        Or => "shape=orEllipse;perimeter=ellipsePerimeter;",
        OnPage => "shape=mxgraph.flowchart.on-page_reference;",
        OffPage => "shape=offPageConnector;",
        StartEvent => "shape=mxgraph.bpmn.event;perimeter=ellipsePerimeter;outline=standard;symbol=general;",
        MessageStart => {
            "shape=mxgraph.bpmn.event;perimeter=ellipsePerimeter;outline=standard;symbol=message;"
        }
        TimerStart => "shape=mxgraph.bpmn.event;perimeter=ellipsePerimeter;outline=standard;symbol=timer;",
        IntermediateEvent => {
            "shape=mxgraph.bpmn.event;perimeter=ellipsePerimeter;outline=throwing;symbol=general;"
        }
        EndEvent => "shape=mxgraph.bpmn.event;perimeter=ellipsePerimeter;outline=end;symbol=general;",
        TerminateEvent => "shape=mxgraph.bpmn.event;perimeter=ellipsePerimeter;outline=end;symbol=terminate;",
        Task => "shape=mxgraph.bpmn.task2;rectStyle=rounded;size=10;taskMarker=abstract;",
        UserTask => "shape=mxgraph.bpmn.task2;rectStyle=rounded;size=10;taskMarker=user;",
        ServiceTask => "shape=mxgraph.bpmn.task2;rectStyle=rounded;size=10;taskMarker=service;",
        Collapsed => "shape=mxgraph.bpmn.task2;rectStyle=rounded;size=10;taskMarker=abstract;isLoopSub=1;",
        Exclusive => {
            "shape=mxgraph.bpmn.gateway2;perimeter=rhombusPerimeter;outline=none;symbol=none;gwType=exclusive;"
        }
        Parallel => {
            "shape=mxgraph.bpmn.gateway2;perimeter=rhombusPerimeter;outline=none;symbol=none;gwType=parallel;"
        }
        Inclusive => "shape=mxgraph.bpmn.gateway2;perimeter=rhombusPerimeter;outline=end;symbol=general;",
        EventGateway => {
            "shape=mxgraph.bpmn.gateway2;perimeter=rhombusPerimeter;outline=standard;symbol=multiple;"
        }
        DataObject => "shape=mxgraph.bpmn.data2;size=15;",
        Message => "shape=message;",
        Annotation => "shape=mxgraph.flowchart.annotation_1;align=left;spacingLeft=8;",
        Cylinder => "shape=cylinder3;boundedLbl=1;backgroundOutline=1;size=15;",
        Queue => "shape=mxgraph.flowchart.direct_data;",
        StoredData => "shape=dataStorage;fixedSize=1;",
        Stack => "shape=datastore;",
        Actor => "shape=umlActor;",
        Note => "shape=note;size=20;",
        Package => "shape=folder;tabWidth=60;tabHeight=20;tabPosition=left;",
        Component => "shape=component;",
        Cube => "shape=cube;size=20;",
        Lifeline => "shape=umlLifeline;perimeter=lifelinePerimeter;container=0;collapsible=0;",
        Cloud => "ellipse;shape=cloud;",
        _ => return None,
    })
}

/// `coretan=...` cuma ditulis kalau shape-nya nggak bisa ditebak lagi dari gayanya.
fn needs_name(k: ShapeKind) -> bool {
    native(k).is_none() || matches!(k, ShapeKind::Text | ShapeKind::Annotation)
}

fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn attr(s: &str) -> String {
    let s = s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    s.replace('\n', "&#10;").replace(|c: char| c.is_control(), "")
}

/// Label ditulis sebagai HTML, supaya draw.io membungkus barisnya.
fn label(s: &str) -> String {
    let s = s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    attr(&s.replace('\n', "<br>"))
}

fn common(st: &Style) -> String {
    let mut s = format!("html=1;whiteSpace=wrap;fontSize={};", st.font_size);
    s += match st.font {
        // Yang kedua dipakai kalau font pertamanya nggak ada di komputer itu.
        Font::Hand => "fontFamily=Architects Daughter,Comic Sans MS;",
        Font::Sans => "fontFamily=Helvetica;",
        Font::Mono => "fontFamily=Courier New;",
    };
    let _ = write!(s, "fontColor={};", hex(st.text.unwrap_or(st.stroke)));
    if st.width > 0.0 {
        let _ = write!(s, "strokeColor={};strokeWidth={};", hex(st.stroke), st.width);
    } else {
        s += "strokeColor=none;";
    }
    s += match st.dash {
        Dash::Solid => "",
        Dash::Dashed => "dashed=1;",
        Dash::Dotted => "dashed=1;dashPattern=1 3;",
    };
    if st.sketch > 0 {
        let _ = write!(s, "sketch=1;jiggle={};", st.sketch);
    }
    if st.opacity < 1.0 {
        let _ = write!(s, "opacity={:.0};", st.opacity * 100.0);
    }
    s
}

fn filled(st: &Style) -> String {
    let Some(c) = st.fill else { return "fillColor=none;".into() };
    let how = match st.fill_style {
        FillStyle::Solid => "solid",
        FillStyle::Hachure => "hachure",
        FillStyle::Cross => "cross-hatch",
    };
    format!("fillColor={};fillStyle={how};", hex(c))
}

fn extras(e: &Element) -> String {
    let mut s = String::new();
    if e.angle != 0.0 {
        let _ = write!(s, "rotation={:.2};", e.angle.to_degrees());
    }
    if e.locked {
        s += "locked=1;movable=0;resizable=0;rotatable=0;deletable=0;editable=0;connectable=0;";
    }
    s
}

/// Kepala panah: nama, terisi, dan ukurannya.
fn arrow(which: &str, h: Head) -> String {
    let (name, solid) = match h {
        Head::None => ("none", true),
        Head::Arrow => ("open", true),
        Head::Triangle => ("block", true),
        Head::Hollow => ("block", false),
        Head::Diamond => ("diamondThin", true),
        Head::OpenDiamond => ("diamondThin", false),
        Head::Dot => ("oval", true),
        Head::One => ("ERmandOne", true),
        Head::ZeroOne => ("ERzeroToOne", false),
        Head::OneMany => ("ERoneToMany", true),
        Head::ZeroMany => ("ERzeroToMany", false),
        Head::Many => ("ERmany", true),
    };
    let size = if matches!(h, Head::Hollow | Head::Diamond | Head::OpenDiamond) { 14 } else { 10 };
    format!("{which}Arrow={name};{which}Fill={};{which}Size={size};", solid as u8)
}

fn geometry(r: Rect) -> String {
    format!(
        "<mxGeometry x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" as=\"geometry\"/>",
        r.min.x,
        r.min.y,
        r.width(),
        r.height()
    )
}

/// Induk sebuah sel; koordinat draw.io dihitung dari pojok induknya.
#[derive(Clone)]
struct Parent {
    cell: String,
    at: Vec2,
}

struct Writer<'a> {
    paint: &'a Painter<'a>,
    page: &'a Page,
    out: String,
    pictures: usize,
    groups: HashMap<Id, Parent>,
    /// Swimlane terdalam yang memuatnya, dan nomor lajurnya.
    lanes: HashMap<Id, (Id, usize)>,
}

pub fn write(pages: &[&Page], paint: &Painter) -> Written {
    let mut text = String::from("<mxfile host=\"Coretan\">\n");
    let mut pictures = 0;
    for (i, page) in pages.iter().enumerate() {
        let _ = write!(
            text,
            "  <diagram id=\"page-{i}\" name=\"{}\">\n    <mxGraphModel grid=\"1\" gridSize=\"10\" page=\"0\" pageWidth=\"850\" pageHeight=\"1100\">\n      <root>\n        <mxCell id=\"0\"/>\n        <mxCell id=\"1\" parent=\"0\"/>\n",
            attr(&page.name)
        );
        let mut w = Writer {
            paint,
            page,
            out: String::new(),
            pictures: 0,
            groups: HashMap::new(),
            lanes: page.innermost_lanes(),
        };
        w.elements();
        text += &w.out;
        pictures += w.pictures;
        text += "      </root>\n    </mxGraphModel>\n  </diagram>\n";
    }
    text += "</mxfile>\n";
    Written { text, pictures }
}

impl Writer<'_> {
    fn elements(&mut self) {
        let page = self.page;
        let mut scene = Scene::default();
        scene.update(self.paint.ctx, &page.elements);
        for e in &page.elements {
            let parent = self.parent(e, &scene);
            match &e.kind {
                Kind::Connector(c) => self.connector(e, c, &parent, &scene),
                Kind::Draw { pts } => self.drawing(e, pts, &parent),
                Kind::Shape { shape, rect, wrap } => {
                    let r = rect.translate(-parent.at);
                    match shape {
                        ShapeKind::Card => self.table(e, r, &parent),
                        ShapeKind::Pool => self.pool(e, r, &parent),
                        _ => self.shape(e, *shape, *wrap, r, &parent),
                    }
                }
            }
        }
    }

    fn lane(&self, id: Id) -> Option<Parent> {
        let (pool, lane) = *self.lanes.get(&id)?;
        let at = self.page.get(pool)?.lane_rect(lane)?.min.to_vec2();
        Some(Parent { cell: format!("e{pool}l{lane}"), at })
    }

    /// Grupnya kalau ada, lalu lajur swimlane-nya, lalu lapisan dasar halaman.
    fn parent(&mut self, e: &Element, scene: &Scene) -> Parent {
        let base = Parent { cell: "1".into(), at: Vec2::ZERO };
        let Some(g) = e.group.filter(|_| !e.is_pool()) else {
            return self.lane(e.id).unwrap_or(base);
        };
        if let Some(p) = self.groups.get(&g) {
            return p.clone();
        }
        let members: Vec<Id> =
            self.page.elements.iter().filter(|o| o.group == Some(g) && !o.is_pool()).map(|o| o.id).collect();
        let lane = self.lanes.get(&e.id);
        let shapes = members.iter().filter(|m| self.page.get(**m).is_some_and(|m| m.shape().is_some()));
        let together = shapes.clone().all(|m| self.lanes.get(m) == lane);
        let outer = self.lane(e.id).filter(|_| together).unwrap_or(base);
        let area = |id: &Id| {
            self.page.get(*id).and_then(|e| Some(e.shape()?.1)).or_else(|| Some(scene.get(*id)?.bounds))
        };
        let Some(r) = members.iter().filter_map(area).reduce(|a, b| a.union(b)) else { return outer };
        let p = Parent { cell: format!("g{g}"), at: r.min.to_vec2() };
        let _ = writeln!(
            self.out,
            "        <mxCell id=\"{}\" value=\"\" style=\"group;connectable=0;\" vertex=\"1\" parent=\"{}\">{}</mxCell>",
            p.cell,
            outer.cell,
            geometry(r.translate(-outer.at))
        );
        self.groups.insert(g, p.clone());
        p
    }

    /// `more` = atribut dan isi selnya setelah gaya.
    fn cell(&mut self, e: &Element, value: &str, style: &str, more: &str) {
        let link = match &e.link {
            Some(Goto::Web(url)) => web_address(url).map(|u| attr(&u)),
            Some(Goto::Page(n)) => Some(format!("data:page/id,page-{n}")),
            None => None,
        };
        let link = match link {
            Some(l) => l,
            None => {
                let id = e.id;
                let _ = writeln!(
                    self.out,
                    "        <mxCell id=\"e{id}\" value=\"{value}\" style=\"{style}\" {more}</mxCell>"
                );
                return;
            }
        };
        let _ = writeln!(
            self.out,
            "        <UserObject id=\"e{}\" label=\"{value}\" link=\"{link}\"><mxCell style=\"{style}\" {more}</mxCell></UserObject>",
            e.id
        );
    }

    fn shape(&mut self, e: &Element, kind: ShapeKind, wrap: bool, r: Rect, parent: &Parent) {
        let place = format!("vertex=\"1\" parent=\"{}\">{}", parent.cell, geometry(r));
        let mut style = native(kind).unwrap_or("shape=image;imageAspect=0;").to_owned();
        if needs_name(kind) && kind != ShapeKind::Gantt {
            let _ = write!(style, "coretan={kind:?};");
        }
        // Kepala Gantt chart dan sebagainya sudah termasuk di gambarnya.
        let mut text = if kind == ShapeKind::Gantt { String::new() } else { label(&e.text) };
        let picture = match (&e.image, native(kind)) {
            (Some(key), _) => self.paint.images.get(key).map(|b| data_url(b).replace(";base64", "")),
            (None, None) => {
                self.pictures += 1;
                let bare = if kind == ShapeKind::Gantt {
                    e.clone()
                } else {
                    Element { text: String::new(), brand: None, sim: None, ..e.clone() }
                };
                let own = e.shape().map_or(r, |s| s.1);
                // Garis tepinya setengah di luar kotaknya.
                let room = own.expand(bare.style.width.max(1.0));
                Some(format!("data:image/svg+xml,{}", self.paint.svg(&bare, room)))
            }
            _ => None,
        };
        if let Some(src) = &picture {
            let _ = write!(style, "image={src};");
        }
        style += &common(&e.style);
        style += &filled(&e.style);
        if picture.is_some() {
            // Garis dan isinya sudah ada di gambar.
            style = style.replace("sketch=1;", "");
            style +=
                if kind.label_below() { "" } else { "verticalLabelPosition=middle;verticalAlign=middle;" };
        }
        if kind.label_below() {
            style += "verticalLabelPosition=bottom;verticalAlign=top;";
        }
        if kind == ShapeKind::Text {
            // Di sana teks juga digambar garis tepinya.
            style = style.replace(&format!("strokeColor={};", hex(e.style.stroke)), "strokeColor=none;");
        }
        if kind == ShapeKind::Text && !wrap {
            style = style.replace("whiteSpace=wrap;", "");
        }
        if e.stack.is_some() {
            style += "align=left;verticalAlign=top;spacingLeft=6;";
        }
        style += &extras(e);
        let logo = e.logo().and_then(|b| Some((b, label_layout(self.paint.ctx, e, &e.text)?)));
        if let Some((brand, (Some(_), words))) = &logo {
            let _ = write!(style, "coretanLogo={};", brand.id);
            // Tulisannya bergeser memberi tempat untuk logo.
            let own = e.shape().map_or(r, |s| s.1);
            let off = words.center() - own.center();
            if !kind.label_below() && !e.text.is_empty() && e.stack.is_none() {
                let _ = write!(style, "spacingLeft={:.0};spacingTop={:.0};", off.x * 2.0, off.y * 2.0);
            }
        }
        if e.text.is_empty() {
            text.clear();
        }
        self.cell(e, &text, &style, &place);
        self.logo(e, parent);
    }

    /// Logo jadi sel gambar sendiri di atas shape-nya.
    fn logo(&mut self, e: &Element, parent: &Parent) {
        let Some((kind, own)) = e.shape().filter(|_| e.logo().is_some()) else { return };
        let Some((Some(at), _)) = label_layout(self.paint.ctx, e, &e.text) else { return };
        let mark = Element {
            text: String::new(),
            style: Style { width: 0.0, fill: None, sketch: 0, ..e.style.clone() },
            kind: Kind::Shape { shape: ShapeKind::Rect, rect: at, wrap: false },
            stack: None,
            sim: None,
            ..e.clone()
        };
        let src = self.paint.svg(&logo_only(mark, at), at);
        let turned = Geo { kind, rect: own, angle: e.angle };
        let at = Rect::from_center_size(turned.place(at.center()), at.size()).translate(-parent.at);
        let _ = writeln!(
            self.out,
            "        <mxCell id=\"e{}logo\" value=\"\" style=\"shape=image;imageAspect=0;coretanPart=1;image=data:image/svg+xml,{src};{}\" vertex=\"1\" parent=\"{}\">{}</mxCell>",
            e.id,
            extras(e),
            parent.cell,
            geometry(at)
        );
    }

    /// Tabel dan class: tiap baris jadi sel sendiri, jadi panahnya bisa menempel ke satu baris.
    fn table(&mut self, e: &Element, r: Rect, parent: &Parent) {
        let head = title_height(&e.style) + ROWS_PAD;
        let mut style = format!(
            "swimlane;coretan=Card;fontStyle=0;childLayout=stackLayout;horizontal=1;startSize={head:.2};horizontalStack=0;resizeParent=1;resizeParentMax=0;collapsible=0;marginBottom=0;"
        );
        style += &common(&e.style);
        style += &filled(&e.style);
        style += &extras(e);
        if let Some(brand) = e.logo() {
            let _ = write!(style, "coretanLogo={};", brand.id);
        }
        let place = format!("vertex=\"1\" parent=\"{}\">{}", parent.cell, geometry(r));
        self.cell(e, &label(e.title()), &style, &place);
        let text = Style { width: 0.0, fill: None, dash: Dash::Solid, ..e.style.clone() };
        let h = row_height(&e.style);
        for (i, row) in rows(&e.text).enumerate() {
            let at = Rect::from_min_size(pos2(0.0, head + h * i as f32), vec2(r.width(), h));
            let (value, style) = if is_divider(row) {
                let line = Style { fill: None, ..e.style.clone() };
                (String::new(), format!("line;coretan=Divider;{}", common(&line)))
            } else {
                let place = "text;align=left;verticalAlign=middle;spacingLeft=6;fillColor=none;";
                (label(row), format!("{place}{}", common(&text)))
            };
            let _ = writeln!(
                self.out,
                "        <mxCell id=\"e{}r{i}\" value=\"{value}\" style=\"{style}\" vertex=\"1\" parent=\"e{}\">{}</mxCell>",
                e.id,
                e.id,
                geometry(at)
            );
        }
        self.logo(e, parent);
    }

    fn pool(&mut self, e: &Element, r: Rect, parent: &Parent) {
        let Some(lanes) = &e.lanes else { return };
        let look = format!("{}{}", common(&e.style), filled(&e.style));
        let base = format!("swimlane;fontStyle=0;collapsible=0;horizontal={};", !lanes.down as u8);
        let strip = title_height(&e.style);
        let title = if e.pool_title().is_some() { strip } else { 0.0 };
        let style = format!("{base}container=1;startSize={title:.2};{look}{}", extras(e));
        let place = format!("vertex=\"1\" parent=\"{}\">{}", parent.cell, geometry(r));
        self.cell(e, &label(&e.text), &style, &place);
        let origin = e.shape().map_or(Vec2::ZERO, |s| s.1.min.to_vec2());
        for (i, lane) in lanes.list.iter().enumerate() {
            let Some(at) = e.lane_rect(i) else { continue };
            let _ = writeln!(
                self.out,
                "        <mxCell id=\"e{}l{i}\" value=\"{}\" style=\"{base}startSize={strip:.2};{look}\" vertex=\"1\" parent=\"e{}\">{}</mxCell>",
                e.id,
                label(&lane.name),
                e.id,
                geometry(at.translate(-origin))
            );
        }
    }

    fn drawing(&mut self, e: &Element, pts: &[egui::Pos2], parent: &Parent) {
        let pts = crate::domain::geometry::simplify(pts);
        let style = format!("coretan=Draw;endArrow=none;curved=1;{}{}", common(&e.style), extras(e));
        let more = format!(
            "edge=\"1\" parent=\"{}\">{}",
            parent.cell,
            line(pts[0], pts[pts.len() - 1], &pts[1..pts.len() - 1], parent.at)
        );
        self.cell(e, "", &style, &more);
    }

    fn connector(&mut self, e: &Element, c: &Connector, parent: &Parent, scene: &Scene) {
        let mut style = match c.route {
            Route::Straight => String::new(),
            Route::Elbow => "edgeStyle=orthogonalEdgeStyle;rounded=1;".into(),
            Route::Curved if c.via.is_empty() => "edgeStyle=orthogonalEdgeStyle;curved=1;".into(),
            Route::Curved => "curved=1;".into(),
        };
        style += &arrow("start", c.a.head);
        style += &arrow("end", c.b.head);
        let mut ends = String::new();
        for (end, name, port) in [(&c.a, "source", "exit"), (&c.b, "target", "entry")] {
            let Some((b, target)) = end.bind.and_then(|b| Some((b, self.page.get(b.id)?))) else { continue };
            let rows = if target.is_table() { rows(&target.text).count() } else { 0 };
            let cell = match b.row.filter(|r| *r < rows) {
                Some(row) => format!("e{}r{row}", b.id),
                None => format!("e{}", b.id),
            };
            let _ = write!(ends, "{name}=\"{cell}\" ");
            let fixed = match b.side {
                _ if target.is_lifeline() => {
                    let r = target.shape().map_or(Rect::ZERO, |s| s.1);
                    let y = b.row.and_then(|r| target.row_middle(r)).unwrap_or(r.min.y);
                    Some((0.5, (y - r.min.y) / r.height().max(1.0)))
                }
                Some(Side::Top) => Some((0.5, 0.0)),
                Some(Side::Right) => Some((1.0, 0.5)),
                Some(Side::Bottom) => Some((0.5, 1.0)),
                Some(Side::Left) => Some((0.0, 0.5)),
                None => None,
            };
            if let Some((x, y)) = fixed {
                let _ = write!(style, "{port}X={x};{port}Y={y:.5};{port}Dx=0;{port}Dy=0;");
                if target.is_lifeline() {
                    let _ = write!(style, "{port}Perimeter=0;");
                }
            }
        }
        style += &common(&e.style);
        style += &extras(e);
        let path = scene.get(e.id).map(|c| c.path.as_slice()).unwrap_or_default();
        let (a, b) = path.first().zip(path.last()).map_or((c.a.pos, c.b.pos), |(a, b)| (*a, *b));
        let more = format!("{ends}edge=\"1\" parent=\"{}\">{}", parent.cell, line(a, b, &c.via, parent.at));
        self.cell(e, &label(&e.text), &style, &more);
        for (i, text) in c.ends.iter().enumerate().filter(|t| !t.1.is_empty()) {
            let look = Style { width: 0.0, fill: None, dash: Dash::Solid, ..e.style.clone() };
            let _ = writeln!(
                self.out,
                "        <mxCell id=\"e{}t{i}\" value=\"{}\" style=\"edgeLabel;resizable=0;align=center;verticalAlign=middle;{}\" connectable=\"0\" vertex=\"1\" parent=\"e{}\"><mxGeometry x=\"{}\" y=\"-12\" relative=\"1\" as=\"geometry\"/></mxCell>",
                e.id,
                label(text),
                common(&look).replace("whiteSpace=wrap;", ""),
                e.id,
                [-0.8, 0.8][i]
            );
        }
    }
}

/// Elemen yang isinya cuma logonya, memenuhi `at`.
fn logo_only(mut e: Element, at: Rect) -> Element {
    // Tanpa tulisan, logo digambar 80% dari area label, dan area label lebih kecil dari shape-nya.
    let mut size = at.size();
    for _ in 0..40 {
        let area = ShapeKind::Rect.label_rect(Rect::from_center_size(at.center(), size));
        size += Vec2::splat((at.width() - area.size().min_elem() * 0.8).max(0.0));
    }
    e.kind =
        Kind::Shape { shape: ShapeKind::Rect, rect: Rect::from_center_size(at.center(), size), wrap: false };
    e
}

fn line(a: egui::Pos2, b: egui::Pos2, via: &[egui::Pos2], origin: Vec2) -> String {
    let point = |p: egui::Pos2, tail: &str| {
        let p = p - origin;
        format!("<mxPoint x=\"{:.2}\" y=\"{:.2}\"{tail}/>", p.x, p.y)
    };
    let mut s = String::from("<mxGeometry relative=\"1\" as=\"geometry\">");
    s += &point(a, " as=\"sourcePoint\"");
    s += &point(b, " as=\"targetPoint\"");
    if !via.is_empty() {
        s += "<Array as=\"points\">";
        via.iter().for_each(|p| s += &point(*p, ""));
        s += "</Array>";
    }
    s + "</mxGeometry>"
}
