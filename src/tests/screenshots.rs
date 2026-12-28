//! Tangkapan layar ke `target/shots`, untuk diperiksa mata.
use super::*;

#[test]
fn screenshots_light_and_dark() {
    let mut h = harness(demo());
    h.state_mut().editor.fit(false);
    h.state_mut().editor.selection = vec![2];
    h.run_steps(2);
    shot(&mut h, "light.png");
    h.state_mut().queue.push(crate::command::Command::DarkMode);
    h.run_steps(3);
    h.state_mut().editor.selection = vec![12];
    h.run_steps(2);
    shot(&mut h, "dark.png");
}

#[test]
fn screenshots_empty_and_clean() {
    let mut h = harness(Doc::default());
    shot(&mut h, "empty.png");
    h.state_mut().dialog = Some(crate::app::Dialog::Help);
    h.run_steps(3);
    shot(&mut h, "help.png");
    let mut h = harness(demo());
    h.state_mut().editor.set_sketch_all(0);
    h.state_mut().editor.fit(false);
    h.state_mut().editor.select_all();
    h.run_steps(2);
    shot(&mut h, "clean.png");
}

#[test]
fn screenshot_rotation() {
    let mut h = harness(demo());
    for (id, a) in [(2, 0.35), (3, -0.3), (4, 0.6), (7, -0.2), (8, -0.12)] {
        h.state_mut().editor.selection = vec![id];
        h.state_mut().editor.rotate_selection(a);
    }
    h.state_mut().editor.selection = vec![2];
    h.run_steps(2);
    h.state_mut().editor.fit(false);
    h.run_steps(2);
    shot(&mut h, "rotated.png");
    let png = h.state().render_png(false, true).unwrap();
    std::fs::write(shots().join("rotated-export.png"), png).unwrap();
}

/// Seluruh katalog, supaya bentuk yang aneh langsung kelihatan.
#[test]
fn screenshot_every_shape() {
    let mut h = harness(Doc::default());
    // Yang selebar halaman punya gambarnya sendiri.
    let wide = |k: &ShapeKind| matches!(k, ShapeKind::Pool | ShapeKind::Gantt);
    let shapes = ShapeKind::ALL.iter().filter(|k| k.category().is_some() && !wide(k));
    for (i, k) in shapes.enumerate() {
        let cell = pos2((i % 10) as f32 * 220.0, (i / 10) as f32 * 200.0);
        let id = h.state_mut().editor.add_shape(*k, Rect::from_center_size(cell, k.default_size()));
        let e = h.state_mut().editor.get_mut(id).unwrap();
        e.text = k.label().into();
        e.style.font_size = 14.0;
        e.style.fill = Some([210, 222, 255]);
        e.style.sketch = (i / 10 % 2) as u8;
    }
    h.run_steps(2);
    h.state_mut().editor.fit(false);
    h.run_steps(3);
    shot(&mut h, "shapes.png");
}
