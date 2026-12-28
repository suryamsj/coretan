//! Diagram jadi teks Mermaid, kebalikan dari `formats::text`.
use crate::domain::*;
use egui::Rect;
use std::collections::HashMap;
use std::fmt::Write;

pub struct Written {
    pub text: String,
    /// Yang nggak punya padanan: coretan, teks lepas, dan garis yang ujungnya nggak menempel.
    pub skipped: usize,
}

struct Link<'a> {
    elem: &'a Element,
    c: &'a Connector,
    a: Id,
    b: Id,
}

struct Page<'a> {
    shapes: Vec<&'a Element>,
    texts: Vec<&'a Element>,
    links: Vec<Link<'a>>,
    /// Garis yang ujungnya nggak menempel.
    loose: Vec<&'a Element>,
    skipped: usize,
}

fn rect(e: &Element) -> Rect {
    e.geo().map_or(Rect::NOTHING, |g| g.aabb())
}

/// `None` kalau nggak ada shape sama sekali.
pub fn write(elems: &[Element]) -> Option<Written> {
    if let Some(w) = gantt(elems) {
        return Some(w);
    }
    let elems = &lanes_as_boxes(elems);
    let mut page = Page { shapes: vec![], texts: vec![], links: vec![], loose: vec![], skipped: 0 };
    let bound = |b: Option<Bind>| b.map(|b| b.id).filter(|id| elems.iter().any(|e| e.id == *id));
    for e in elems {
        match &e.kind {
            Kind::Shape { shape: ShapeKind::Text, .. } => page.texts.push(e),
            Kind::Shape { .. } => page.shapes.push(e),
            Kind::Connector(c) => match (bound(c.a.bind), bound(c.b.bind)) {
                (Some(a), Some(b)) => page.links.push(Link { elem: e, c, a, b }),
                _ => {
                    page.loose.push(e);
                    page.skipped += 1;
                }
            },
            Kind::Draw { .. } => page.skipped += 1,
        }
    }
    if page.shapes.is_empty() {
        None
    } else if page.shapes.iter().any(|e| e.is_lifeline()) {
        Some(sequence(page))
    } else if page.shapes.iter().all(|e| e.is_table()) {
        let class = |e: &&Element| {
            e.text.starts_with('«') || rows(&e.text).any(|r| is_divider(r) || Column::parse(r).is_none())
        };
        let uml = |l: &Link| {
            let head = |h| matches!(h, Head::Hollow | Head::Diamond | Head::OpenDiamond);
            head(l.c.a.head) || head(l.c.b.head)
        };
        let classes = page.shapes.iter().any(class) || page.links.iter().any(uml);
        Some(if classes { class_diagram(page) } else { er(page) })
    } else {
        Some(flowchart(page))
    }
}

/// Cuma kalau nggak ada diagram lain di situ, karena satu teks Mermaid cuma memuat satu diagram.
fn gantt(elems: &[Element]) -> Option<Written> {
    let shapes = || elems.iter().filter(|e| e.shape().is_some() && !e.is_text());
    let e = shapes().next().filter(|e| e.is_gantt() && shapes().count() == 1)?;
    let g = e.gantt.as_ref()?;
    // Titik dua memisahkan nama dan jadwalnya; titik koma dan pagar mengakhiri baris.
    let clean = |s: &str| s.replace([':', ';', '#', '\n'], " ").trim().to_owned();
    let mut out = String::from("gantt\n");
    if !e.text.trim().is_empty() {
        let _ = writeln!(out, "    title {}", clean(&e.text));
    }
    out += "    dateFormat YYYY-MM-DD\n";
    if g.workdays {
        out += "    excludes weekends\n";
    }
    for (i, t) in g.tasks.iter().enumerate() {
        let name = Some(clean(&t.name)).filter(|n| !n.is_empty()).unwrap_or_else(|| "-".into());
        if t.section {
            let _ = writeln!(out, "    section {name}");
            continue;
        }
        let tags = [
            (t.critical, "crit, "),
            (t.done >= 100, "done, "),
            ((1..100).contains(&t.done), "active, "),
            (t.days == 0, "milestone, "),
        ];
        let tags: String = tags.iter().filter(|t| t.0).map(|t| t.1).collect();
        let start = t.after.map_or(t.start.to_string(), |a| format!("after t{}", a + 1));
        let _ = writeln!(out, "    {name} :{tags}t{}, {start}, {}d", i + 1, t.days);
    }
    Some(Written { text: out, skipped: elems.len() - 1 })
}

/// Mermaid nggak kenal swimlane, jadi tiap lajur yang ada isinya ditulis sebagai kotak pengelompok.
fn lanes_as_boxes(elems: &[Element]) -> Vec<Element> {
    let mut next = elems.iter().map(|e| e.id).max().unwrap_or(0);
    let mut out = vec![];
    for e in elems {
        let Some(lanes) = e.lanes.as_ref().filter(|_| e.is_pool()) else {
            out.push(e.clone());
            continue;
        };
        for (i, lane) in lanes.list.iter().enumerate() {
            let Some(rect) = e.lane_rect(i) else { continue };
            let inside = |o: &Element| o.id != e.id && o.shape().is_some_and(|s| rect.contains_rect(s.1));
            if elems.iter().any(inside) {
                next += 1;
                let kind = Kind::Shape { shape: ShapeKind::Rect, rect, wrap: false };
                out.push(Element::new(next, e.style.clone(), &lane.name, kind));
            }
        }
    }
    out
}

/// Teks dalam tanda kutip.
fn quoted(s: &str) -> String {
    let s = s.trim().replace('"', "#quot;").replace('<', "#lt;").replace('>', "#gt;");
    format!("\"{}\"", s.replace('\n', "<br/>"))
}

/// A, B, ... Z, AA, AB, ...
fn letters(mut i: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (i % 26) as u8) as char);
        if i < 26 {
            return s;
        }
        i = i / 26 - 1;
    }
}

// ---- flowchart ----

fn brackets(k: ShapeKind) -> (&'static str, &'static str) {
    match k {
        ShapeKind::Rounded => ("(", ")"),
        ShapeKind::Terminator => ("([", "])"),
        ShapeKind::Process => ("[[", "]]"),
        ShapeKind::Cylinder | ShapeKind::Stack => ("[(", ")]"),
        ShapeKind::Ellipse | ShapeKind::OnPage => ("((", "))"),
        ShapeKind::Hexagon => ("{{", "}}"),
        ShapeKind::Diamond => ("{", "}"),
        ShapeKind::Parallelogram => ("[/", "/]"),
        ShapeKind::Trapezoid => ("[/", "\\]"),
        ShapeKind::ManualOperation => ("[\\", "/]"),
        ShapeKind::Step | ShapeKind::Chevron => (">", "]"),
        _ => ("[", "]"),
    }
}

/// Garis tanpa ujung, dan kepala di tiap sisinya.
fn arrow(l: &Link) -> (String, bool) {
    let (mut a, mut b) = (l.c.a.head, l.c.b.head);
    let flip = b == Head::None && a != Head::None;
    if flip {
        (a, b) = (b, a);
    }
    let mark = |h: Head, plain: &'static str| match h {
        Head::None | Head::One | Head::ZeroOne => "",
        Head::Dot => "o",
        Head::Diamond | Head::OpenDiamond => "x",
        _ => plain,
    };
    let line = match l.elem.style.dash {
        _ if l.elem.style.width >= 3.0 => ["==", "==="],
        Dash::Solid => ["--", "---"],
        _ => ["-.-", "-.-"],
    };
    let line = if b == Head::None { line[1] } else { line[0] };
    // Flowchart nggak punya tulisan di ujung, jadi digabung dengan yang di tengah.
    let [start, end] = &l.c.ends;
    let (start, end) = if flip { (end, start) } else { (start, end) };
    let text = [start, &l.elem.text, end].map(|t| t.trim()).into_iter().filter(|t| !t.is_empty());
    let text = text.collect::<Vec<_>>().join(" ");
    let text = if text.is_empty() { text } else { format!("|{}|", quoted(&text)) };
    (format!("{}{line}{}{text}", mark(a, "<"), mark(b, ">")), flip)
}

fn flowchart(p: Page) -> Written {
    let ids: HashMap<Id, String> = p.shapes.iter().enumerate().map(|(i, e)| (e.id, letters(i))).collect();
    // Kotak terkecil yang memuat `e` seluruhnya.
    let holder = |e: &Element| {
        let r = rect(e);
        let holds = |b: &&&Element| b.id != e.id && rect(b).contains_rect(r) && rect(b).area() > r.area();
        let size = |b: &&&Element| rect(b).area();
        p.shapes.iter().filter(holds).min_by(|a, b| size(a).total_cmp(&size(b))).map(|b| b.id)
    };
    let linked = |id: Id| p.links.iter().any(|l| l.a == id || l.b == id);
    let parents: HashMap<Id, Option<Id>> = p.shapes.iter().map(|e| (e.id, holder(e))).collect();
    let is_box = |id: Id| {
        let mut inner = p.shapes.iter().filter(|e| parents[&e.id] == Some(id)).peekable();
        inner.peek().is_some() && (!linked(id) || inner.any(|e| linked(e.id)))
    };
    // Judul kotak biasanya teks lepas di dalamnya.
    let mut titles: HashMap<Id, &str> = HashMap::new();
    let mut loose = 0;
    for t in &p.texts {
        match holder(t).filter(|b| is_box(*b) && !titles.contains_key(b)) {
            Some(b) => drop(titles.insert(b, &t.text)),
            None => loose += 1,
        }
    }

    let (mut across, mut down) = (0.0, 0.0);
    for l in &p.links {
        let find = |id| p.shapes.iter().find(|e| e.id == id).map_or(Rect::ZERO, |e| rect(e));
        let d = find(l.b).center() - find(l.a).center();
        across += d.x.abs();
        down += d.y.abs();
    }
    let mut out = format!("flowchart {}\n", if across > down { "LR" } else { "TD" });
    let mut styles = String::new();

    // Tumpukan (shape, kedalaman); kotak ditulis sebelum isinya.
    fn block(
        out: &mut String,
        scope: Option<Id>,
        depth: usize,
        shapes: &[&Element],
        parents: &HashMap<Id, Option<Id>>,
        line: &dyn Fn(&Element) -> (String, bool),
    ) {
        let pad = "    ".repeat(depth);
        for e in shapes.iter().filter(|e| parents[&e.id] == scope) {
            let (text, opens) = line(e);
            let _ = writeln!(out, "{pad}{text}");
            let inner = if opens { depth + 1 } else { depth };
            block(out, Some(e.id), inner, shapes, parents, line);
            if opens {
                let _ = writeln!(out, "{pad}end");
            }
        }
    }
    let line = |e: &Element| {
        let id = &ids[&e.id];
        if is_box(e.id) {
            let title = titles.get(&e.id).copied().unwrap_or(&e.text);
            return (format!("subgraph {id} [{}]", quoted(if title.is_empty() { " " } else { title })), true);
        }
        let (open, close) = brackets(e.shape().map_or(ShapeKind::Rect, |s| s.0));
        let text = if e.text.trim().is_empty() { " " } else { &e.text };
        let text = if text == " " { "\" \"".into() } else { quoted(text) };
        (format!("{id}{open}{text}{close}"), false)
    };
    block(&mut out, None, 1, &p.shapes, &parents, &line);
    for l in &p.links {
        let (arrow, flip) = arrow(l);
        let (a, b) = if flip { (l.b, l.a) } else { (l.a, l.b) };
        let _ = writeln!(out, "    {} {arrow} {}", ids[&a], ids[&b]);
    }
    for e in p.shapes.iter().filter(|e| !is_box(e.id)) {
        if let Some([r, g, b]) = e.style.fill {
            let _ = writeln!(styles, "    style {} fill:#{r:02x}{g:02x}{b:02x}", ids[&e.id]);
        }
    }
    out += &styles;
    Written { text: out, skipped: p.skipped + loose }
}

// ---- tabel dan class ----

fn title(e: &Element) -> &str {
    e.text.split('\n').next().unwrap_or_default().trim()
}

/// Nama yang boleh dipakai Mermaid, beda untuk tiap shape.
fn names(shapes: &[&Element]) -> HashMap<Id, String> {
    let mut used: Vec<String> = vec![];
    let mut out = HashMap::new();
    for (i, e) in shapes.iter().enumerate() {
        let plain = |c: char| if c.is_ascii_alphanumeric() { c } else { '_' };
        let title = title(e);
        let title = title.split_once("» ").map_or(title, |t| t.1);
        let title = title.split('<').next().unwrap_or(title);
        let base: String = title.trim().chars().map(plain).collect();
        let base = base.trim_matches('_');
        let fine = base.starts_with(|c: char| c.is_ascii_alphabetic());
        let mut name = if fine { base.to_owned() } else { format!("T{}", i + 1) };
        if used.contains(&name) {
            name = format!("{name}_{}", i + 1);
        }
        used.push(name.clone());
        out.insert(e.id, name);
    }
    out
}

fn er(p: Page) -> Written {
    let names = names(&p.shapes);
    let mut out = String::from("erDiagram\n");
    let word = |s: &str, empty: &str| {
        let fine = |c: char| if c.is_ascii_alphanumeric() || "_()[]".contains(c) { c } else { '_' };
        let s: String = s.trim().chars().map(fine).collect();
        if s.is_empty() { empty.to_owned() } else { s }
    };
    for e in &p.shapes {
        let name = &names[&e.id];
        let shown = if title(e) == name { String::new() } else { format!("[{}]", quoted(title(e))) };
        let columns: Vec<Column> = rows(&e.text).filter_map(Column::parse).collect();
        if columns.is_empty() {
            let _ = writeln!(out, "    {name}{shown}");
            continue;
        }
        let _ = writeln!(out, "    {name}{shown} {{");
        for c in columns {
            let marks = c.marks().replace(' ', ", ");
            let line = format!("{} {} {marks}", word(&c.kind, "text"), word(&c.name, "column"));
            let _ = writeln!(out, "        {}", line.trim_end());
        }
        out += "    }\n";
    }
    for l in &p.links {
        // Tandanya dibaca dari garis ke tabel, jadi sisi kiri dan kanannya bercermin.
        let mark = |h: Head| match h {
            Head::ZeroOne => ["|o", "o|"],
            Head::OneMany => ["}|", "|{"],
            Head::ZeroMany | Head::Many => ["}o", "o{"],
            _ => ["||", "||"],
        };
        let (a, b) = (mark(l.c.a.head)[0], mark(l.c.b.head)[1]);
        let line = if l.elem.style.dash == Dash::Solid { "--" } else { ".." };
        let _ = writeln!(out, "    {} {a}{line}{b} {} : {}", names[&l.a], names[&l.b], quoted(&l.elem.text));
    }
    Written { text: out, skipped: p.skipped + p.texts.len() }
}

fn class_diagram(p: Page) -> Written {
    let names = names(&p.shapes);
    let mut out = String::from("classDiagram\n");
    let generic = |s: &str| s.replace(['<', '>'], "~");
    for e in &p.shapes {
        let name = &names[&e.id];
        let whole = title(e);
        let (kind, shown) = match whole.strip_prefix('«').and_then(|t| t.split_once("» ")) {
            Some((k, t)) => (Some(k), t),
            None => (None, whole),
        };
        let label = if shown == name { String::new() } else { format!("[{}]", quoted(shown)) };
        let mut body: Vec<String> = kind.iter().map(|k| format!("<<{k}>>")).collect();
        body.extend(
            rows(&e.text).filter(|r| !r.trim().is_empty() && !is_divider(r)).map(|r| generic(r.trim())),
        );
        if body.is_empty() {
            let _ = writeln!(out, "    class {name}{label}");
        } else {
            let _ = writeln!(out, "    class {name}{label} {{");
            for r in &body {
                let _ = writeln!(out, "        {r}");
            }
            out += "    }\n";
        }
    }
    for l in &p.links {
        let mark = |h: Head, [hollow, arrow]: [&'static str; 2]| match h {
            Head::None => "",
            Head::Hollow => hollow,
            Head::Diamond => "*",
            Head::OpenDiamond => "o",
            _ => arrow,
        };
        let line = if l.elem.style.dash == Dash::Solid { "--" } else { ".." };
        let (a, b) = (mark(l.c.a.head, ["<|", "<"]), mark(l.c.b.head, ["|>", ">"]));
        let text = l.elem.text.trim().replace('\n', " ");
        let text = if text.is_empty() { text } else { format!(" : {text}") };
        let [many_a, many_b] = l.c.ends.each_ref().map(|t| match t.trim() {
            "" => String::new(),
            t => format!("\"{}\" ", t.replace('"', "'").replace('\n', " ")),
        });
        let _ = writeln!(out, "    {} {many_a}{a}{line}{b} {many_b}{}{text}", names[&l.a], names[&l.b]);
    }
    Written { text: out, skipped: p.skipped + p.texts.len() }
}

// ---- sequence ----

fn sequence(p: Page) -> Written {
    let mut people: Vec<&Element> = p.shapes.iter().copied().filter(|e| e.is_lifeline()).collect();
    people.sort_by(|a, b| rect(a).center().x.total_cmp(&rect(b).center().x));
    let ids: HashMap<Id, String> = people.iter().enumerate().map(|(i, e)| (e.id, letters(i))).collect();
    let mut out = String::from("sequenceDiagram\n");
    for e in &people {
        let _ = writeln!(out, "    participant {} as {}", ids[&e.id], e.text.trim().replace('\n', "<br/>"));
    }
    let one_line = |s: &str| s.trim().replace('\n', "<br/>");

    /// Yang ditulis, dan perubahan kedalamannya.
    struct Event {
        y: f32,
        text: String,
        before: i32,
        after: i32,
    }
    let mut events: Vec<Event> = vec![];
    let mut skipped = p.skipped;
    let mut used: Vec<Id> = vec![];
    for l in &p.links {
        let y = |id: Id, b: Option<Bind>| {
            let e = people.iter().find(|e| e.id == id)?;
            e.row_middle(b?.row?)
        };
        let (Some(a), Some(b), Some(y)) = (ids.get(&l.a), ids.get(&l.b), y(l.a, l.c.a.bind)) else {
            skipped += 1;
            continue;
        };
        let arrow = match (l.c.b.head, l.elem.style.dash == Dash::Solid) {
            (Head::None, true) => "->",
            (Head::None, false) => "-->",
            (Head::Diamond, true) => "-x",
            (Head::Diamond, false) => "--x",
            (_, true) => "->>",
            (_, false) => "-->>",
        };
        let text = if l.elem.text.trim().is_empty() { " ".into() } else { one_line(&l.elem.text) };
        events.push(Event { y, text: format!("{a}{arrow}{b}: {text}"), before: 0, after: 0 });
    }
    // Kotak dulu, supaya judulnya nggak keburu dibaca sebagai catatan.
    let mut others: Vec<&Element> = p.shapes.iter().copied().filter(|e| !e.is_lifeline()).collect();
    others.sort_by_key(|e| !e.text.is_empty());
    let frames: Vec<Rect> = others.iter().filter(|e| e.text.is_empty()).map(|e| rect(e)).collect();
    // Garis pemisah `else` ikut tertulis lewat judulnya.
    let split = |e: &&&Element| {
        let Some(c) = e.connector() else { return false };
        let level = c.a.bind.is_none() && c.b.bind.is_none() && c.a.pos.y == c.b.pos.y;
        level && frames.iter().any(|f| f.contains(c.a.pos) && f.contains(c.b.pos))
    };
    skipped -= p.loose.iter().filter(split).count();
    for e in others.iter().copied() {
        if used.contains(&e.id) {
            continue;
        }
        let r = rect(e);
        let covers: Vec<&&Element> =
            people.iter().filter(|p| r.x_range().contains(rect(p).center().x)).collect();
        if e.text.is_empty() {
            // Judul kotak ada di sudut kiri atasnya, `else` di sepanjang tepi kirinya.
            let title = |t: &&&Element| {
                let at = rect(t);
                r.contains(at.left_top()) && at.min.x - r.min.x < 30.0 && at.height() < 40.0
            };
            let own = |t: &&&Element| !t.text.is_empty() && !used.contains(&t.id) && title(t);
            let mut texts: Vec<&&Element> = p.texts.iter().chain(&others).filter(own).collect();
            texts.sort_by(|a, b| rect(a).min.y.total_cmp(&rect(b).min.y));
            let mut texts = texts.into_iter();
            let title = texts.next().map(|t| {
                used.push(t.id);
                one_line(&t.text)
            });
            let title = title.unwrap_or_else(|| "opt".into());
            let word = title.split_whitespace().next().unwrap_or("opt");
            let known = ["loop", "alt", "opt", "par", "critical", "break"].contains(&word);
            let title = if known { title.replace(['[', ']'], "") } else { format!("opt {title}") };
            let split = if word == "par" { "and" } else { "else" };
            events.push(Event { y: r.min.y, text: title, before: 0, after: 1 });
            for t in texts {
                used.push(t.id);
                let text = format!("{split} {}", one_line(&t.text).replace(['[', ']'], ""));
                events.push(Event { y: rect(t).min.y, text, before: -1, after: 1 });
            }
            events.push(Event { y: r.max.y, text: "end".into(), before: -1, after: 0 });
        } else if let (Some(a), Some(b)) = (covers.first(), covers.last()) {
            let over =
                if a.id == b.id { ids[&a.id].clone() } else { format!("{},{}", ids[&a.id], ids[&b.id]) };
            let text = format!("Note over {over}: {}", one_line(&e.text));
            events.push(Event { y: r.center().y, text, before: 0, after: 0 });
        } else {
            skipped += 1;
        }
    }
    skipped += p.texts.iter().filter(|t| !used.contains(&t.id)).count();
    events.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut depth = 1;
    for e in events {
        depth = (depth + e.before).max(1);
        let _ = writeln!(out, "{}{}", "    ".repeat(depth as usize), e.text);
        depth += e.after;
    }
    Written { text: out, skipped }
}
