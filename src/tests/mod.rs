//! Tes lewat aplikasi utuh tanpa jendela, plus alat bantunya.
mod architecture;
mod canvas;
mod diagrams;
mod files;
mod find;
mod geometry;
mod import;
mod interface;
mod language;
mod layout;
mod present;
mod routing;
mod screenshots;
mod simulation;
mod stacks;
mod tables;

pub use crate::app::{App, Pending, Prefs};
pub use crate::domain::*;
pub use crate::editor::Tool;
pub use crate::platform::recovery::Recovery;
pub use crate::ui::theme::{Skin, theme};
pub use egui::{Event, Key, Modifiers, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::Harness;
pub use egui_kittest::kittest::Queryable;

pub type H = Harness<'static, App>;

pub fn harness(doc: Doc) -> H {
    let mut h = Harness::builder()
        .with_size(vec2(1280.0, 820.0))
        .with_step_dt(1.0 / 60.0)
        // Harness nggak punya font sistem untuk simbol seperti Command.
        .allow_missing_glyphs()
        .build_eframe(move |cc| App::new(&cc.egui_ctx, doc));
    h.run_steps(3);
    h
}

pub fn at(h: &H, p: Pos2) -> Pos2 {
    h.state().editor.view().to_screen(p)
}

pub fn drag(h: &mut H, a: Pos2, b: Pos2) {
    let (a, b) = (at(h, a), at(h, b));
    h.hover_at(a);
    h.step();
    h.drag_at(a);
    h.step();
    for i in 1..=4 {
        h.hover_at(a.lerp(b, i as f32 / 4.0));
        h.step();
    }
    h.drop_at(b);
    h.run_steps(2);
}

pub fn click(h: &mut H, p: Pos2) {
    let p = at(h, p);
    h.hover_at(p);
    h.step();
    h.drag_at(p);
    h.step();
    h.drop_at(p);
    h.step();
}

pub fn shape(h: &mut H, k: ShapeKind, x: f32, y: f32, w: f32, hh: f32) -> Id {
    let id = h.state_mut().editor.add_shape(k, Rect::from_min_size(pos2(x, y), vec2(w, hh)));
    h.run_steps(2);
    id
}

pub fn con(h: &H, id: Id) -> Connector {
    h.state().editor.get(id).unwrap().connector().unwrap().clone()
}

pub fn path(h: &H, id: Id) -> Vec<Pos2> {
    h.state().editor.scene.get(id).unwrap().path.clone()
}

pub fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("coretan-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

pub fn bound(id: Id, side: Option<Side>, head: Head) -> End {
    End { pos: Pos2::ZERO, bind: Some(Bind::new(id, side)), head }
}

pub fn shots() -> std::path::PathBuf {
    let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/shots");
    std::fs::create_dir_all(&d).unwrap();
    d
}

pub fn demo() -> Doc {
    let mut n = 0;
    let mut v: Vec<Element> = vec![];
    let mut add = |kind, text: &str, f: &dyn Fn(&mut Style)| {
        n += 1;
        let mut style = Style::default();
        f(&mut style);
        v.push(Element {
            id: n,
            seed: n * 7919,
            group: None,
            style,
            text: text.into(),
            angle: 0.0,
            image: None,
            step: None,
            stack: None,
            brand: None,
            sim: None,
            kind,
        });
        n
    };
    let s = |shape, x: f32, y: f32, w: f32, h: f32| Kind::Shape {
        shape,
        rect: Rect::from_min_size(pos2(x, y), Vec2::new(w, h)),
        wrap: false,
    };
    let fill = |c: Rgb, fs: FillStyle| {
        move |s: &mut Style| {
            s.fill = Some(c);
            s.fill_style = fs;
        }
    };
    let user = add(s(ShapeKind::Actor, 0., 150., 50., 90.), "Customer", &|_| ());
    let api = add(
        s(ShapeKind::Rounded, 160., 150., 170., 90.),
        "API gateway",
        &fill([210, 222, 255], FillStyle::Hachure),
    );
    let ok = add(
        s(ShapeKind::Diamond, 420., 130., 170., 130.),
        "Signed in?",
        &fill([255, 240, 173], FillStyle::Solid),
    );
    let db = add(
        s(ShapeKind::Cylinder, 700., 140., 130., 110.),
        "Orders",
        &fill([200, 240, 208], FillStyle::Cross),
    );
    let err = add(
        s(ShapeKind::Document, 425., 360., 160., 90.),
        "Login page",
        &fill([255, 214, 214], FillStyle::Solid),
    );
    let cloud = add(
        s(ShapeKind::Cloud, 670., 340., 190., 120.),
        "Payments",
        &fill([190, 236, 242], FillStyle::Solid),
    );
    add(s(ShapeKind::Card, 160., 330., 180., 140.), "orders\nid: uuid\ntotal: int\npaid: bool", &|s| {
        s.sketch = 0;
        s.font = Font::Mono;
        s.font_size = 14.0;
    });
    add(s(ShapeKind::Text, 160., 60., 10., 10.), "Checkout flow", &|s| s.font_size = 32.0);
    let mut c = |a, b, route, heads: (Head, Head), text: &str, f: &dyn Fn(&mut Style)| {
        let k = Connector { a: bound(a, None, heads.0), b: bound(b, None, heads.1), route, via: vec![] };
        add(Kind::Connector(k), text, &|s| {
            s.font_size = 16.0;
            f(s)
        })
    };
    let arrow = (Head::None, Head::Arrow);
    c(user, api, Route::Straight, arrow, "", &|_| ());
    c(api, ok, Route::Elbow, arrow, "", &|_| ());
    c(ok, db, Route::Elbow, arrow, "yes", &|_| ());
    c(ok, err, Route::Elbow, (Head::None, Head::Triangle), "no", &|s| s.stroke = [201, 42, 42]);
    c(err, api, Route::Curved, (Head::None, Head::Hollow), "", &|s| s.dash = Dash::Dashed);
    c(db, cloud, Route::Elbow, (Head::Many, Head::Dot), "", &|_| ());
    add(
        Kind::Draw {
            pts: (0..60).map(|i| pos2(160. + i as f32 * 3.4, 108. + (i as f32 * 0.7).sin() * 4.)).collect(),
        },
        "",
        &|s| s.stroke = [33, 85, 214],
    );
    Doc {
        coretan: FORMAT_VERSION,
        pages: vec![Page { name: "Checkout".into(), elements: v }],
        ..Doc::default()
    }
}

pub fn shot(h: &mut H, name: &str) {
    h.render().unwrap().save(shots().join(name)).unwrap();
}

pub fn quad_png(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_fn(w, h, |x, y| {
        image::Rgba(match (x < w / 2, y < h / 2) {
            (true, true) => [255, 0, 0, 255],
            (false, true) => [0, 255, 0, 255],
            (true, false) => [0, 0, 255, 255],
            _ => [255, 255, 0, 255],
        })
    });
    crate::formats::image_file::encode_png(&img.into()).unwrap()
}
