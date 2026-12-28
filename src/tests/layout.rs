//! Tata letak otomatis dan perintah rapikan.
use super::*;
use crate::command::Command;
use crate::domain::layout::{Flow, Layout, arrange};

const SIZE: Vec2 = vec2(100.0, 60.0);

fn down(n: usize, edges: &[(usize, usize)]) -> Layout {
    arrange(&vec![SIZE; n], edges, Flow::Down, 80.0)
}

fn apart(rects: &[Rect]) {
    for (i, a) in rects.iter().enumerate() {
        for (j, b) in rects.iter().enumerate().skip(i + 1) {
            assert!(!a.shrink(1.0).intersects(*b), "{i} dan {j} bertumpuk: {a:?} {b:?}");
        }
    }
}

#[test]
fn tree_is_centered_and_symmetric() {
    let l = down(7, &[(0, 1), (0, 2), (1, 3), (1, 4), (2, 5), (2, 6)]);
    apart(&l.rects);
    let x = |i: usize| l.rects[i].center().x;
    for (p, a, b) in [(0, 1, 2), (1, 3, 4), (2, 5, 6)] {
        assert!((x(p) - (x(a) + x(b)) / 2.0).abs() <= 10.0, "induk {p} nggak di tengah");
        assert!(l.rects[p].bottom() + 60.0 <= l.rects[a].top());
    }
    assert!(x(3) < x(4) && x(4) < x(5) && x(5) < x(6));
}

#[test]
fn loops_and_odd_edges_survive() {
    // Lingkaran, garis ke diri sendiri, garis ganda, dan shape sendirian.
    let edges = [(0, 1), (1, 2), (2, 0), (1, 1), (0, 1), (3, 4), (4, 3)];
    for flow in [Flow::Down, Flow::Right, Flow::Sides] {
        let l = arrange(&[SIZE; 6], &edges, flow, 80.0);
        apart(&l.rects);
        assert_eq!(l.tracks.len(), edges.len());
    }
    assert!(arrange(&[], &[], Flow::Down, 80.0).rects.is_empty());
}

#[test]
fn long_connectors_go_around_shapes() {
    let l = down(4, &[(0, 1), (1, 2), (2, 3), (0, 3)]);
    apart(&l.rects);
    let t = &l.tracks[3];
    assert!(t.via.len() >= 2, "harusnya memutar: {t:?}");
    for w in t.via.windows(2) {
        for k in 0..=20 {
            let p = w[0].lerp(w[1], k as f32 / 20.0);
            assert!(!l.rects[1].contains(p) && !l.rects[2].contains(p), "menembus shape di {p:?}");
        }
    }
}

#[test]
fn random_graphs_never_overlap() {
    let mut seed = 7u64;
    let mut roll = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for _ in 0..60 {
        let n = 2 + roll(24);
        let sizes: Vec<Vec2> =
            (0..n).map(|_| vec2(60.0 + 20.0 * roll(8) as f32, 40.0 + 20.0 * roll(6) as f32)).collect();
        let edges: Vec<_> = (0..roll(40)).map(|_| (roll(n), roll(n))).collect();
        for flow in [Flow::Down, Flow::Right, Flow::Sides] {
            apart(&arrange(&sizes, &edges, flow, 80.0).rects);
        }
    }
}

#[test]
fn big_graph_is_quick() {
    let edges: Vec<_> = (1..1000).map(|i| (i / 3, i)).chain((0..300).map(|i| (i, i + 500))).collect();
    let start = std::time::Instant::now();
    down(1000, &edges);
    let took = start.elapsed();
    assert!(took.as_secs() < 8, "{took:?}");
}

#[test]
fn tidy_moves_only_connected_shapes_and_undoes() {
    let mut h = harness(Doc::default());
    let a = shape(&mut h, ShapeKind::Rect, 0.0, 0.0, 120.0, 60.0);
    let b = shape(&mut h, ShapeKind::Rect, 37.0, 20.0, 120.0, 60.0);
    let c = shape(&mut h, ShapeKind::Rect, -90.0, 33.0, 120.0, 60.0);
    let alone = shape(&mut h, ShapeKind::Rect, 900.0, 900.0, 120.0, 60.0);
    let badge = shape(&mut h, ShapeKind::Ellipse, 10.0, 5.0, 10.0, 10.0);
    let ed = &mut h.state_mut().editor;
    let l1 = ed.add_connector(bound(a, None, Head::None), bound(b, None, Head::Arrow));
    ed.add_connector(bound(a, None, Head::None), bound(c, None, Head::Arrow));
    ed.selection.clear();
    h.run_steps(3);
    let rect = |h: &H, id: Id| h.state().editor.get(id).unwrap().shape().unwrap().1;
    let before = [a, b, c, alone, badge].map(|i| rect(&h, i));
    h.state_mut().queue.push(Command::TidyDown);
    h.run_steps(3);
    let now = [a, b, c, alone, badge].map(|i| rect(&h, i));
    apart(&now[..4]);
    assert_eq!(now[3], before[3]);
    assert!(now[1].top() > now[0].bottom() && now[2].top() > now[0].bottom());
    assert!((now[4].center() - now[0].center() - (before[4].center() - before[0].center())).length() < 1.0);
    assert_eq!(con(&h, l1).a.bind.unwrap().side, Some(Side::Bottom));
    h.state_mut().queue.push(Command::Undo);
    h.run_steps(3);
    assert_eq!([a, b, c, alone, badge].map(|i| rect(&h, i)), before);
}
