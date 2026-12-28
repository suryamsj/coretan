//! Geometri dan ukuran shape.
use super::*;
use crate::domain::geometry;

#[test]
fn elbow_never_cuts_through_its_shapes() {
    let a = Rect::from_min_size(pos2(0.0, 0.0), vec2(120.0, 80.0));
    let geo = |r, angle| geometry::Geo { kind: ShapeKind::Rect, rect: r, angle };
    let sides = [None, Some(Side::Top), Some(Side::Right), Some(Side::Bottom), Some(Side::Left)];
    for (dx, dy) in
        [(260., 0.), (260., 200.), (0., 220.), (-300., 40.), (-240., -200.), (30., 180.), (190., -30.)]
    {
        let b = a.translate(vec2(dx, dy));
        for sa in sides {
            for sb in sides {
                let c = Connector {
                    a: bound(1, sa, Head::None),
                    b: bound(2, sb, Head::Arrow),
                    route: Route::Elbow,
                    via: vec![],
                };
                // Shape miring: cukup nggak masuk ke outline-nya.
                for angle in [0.4, 1.2, 2.5] {
                    let (ga, gb) = (geo(a, angle), geo(b, -angle));
                    let (p, _) = geometry::connector_path(&c, Some(ga.into()), Some(gb.into()), &[]);
                    for g in [ga, gb] {
                        let core = geometry::Geo { rect: g.rect.shrink(4.0), ..g }.outline();
                        let hit = p.windows(2).any(|w| {
                            (0..=20).any(|i| geometry::inside(w[0].lerp(w[1], i as f32 / 20.0), &core))
                        });
                        assert!(
                            !hit || g.aabb().intersects(ga.aabb().intersect(gb.aabb())),
                            "{angle} {dx},{dy} {sa:?}->{sb:?}"
                        );
                    }
                }
                let (p, _) =
                    geometry::connector_path(&c, Some(geo(a, 0.0).into()), Some(geo(b, 0.0).into()), &[]);
                let hits = |r: Rect| {
                    let r = r.shrink(2.0);
                    p.windows(2).any(|w| (0..=20).any(|i| r.contains(w[0].lerp(w[1], i as f32 / 20.0))))
                };
                assert!(!hits(a) && !hits(b), "{dx},{dy} {sa:?}->{sb:?}: {p:?}");
                assert!(p.iter().all(|q| q.is_finite()));
            }
        }
    }
}

#[test]
fn geometry_is_finite_for_every_shape() {
    for k in ShapeKind::ALL {
        for size in [vec2(160.0, 90.0), vec2(10.0, 10.0), vec2(4.0, 300.0)] {
            let r = Rect::from_min_size(pos2(5.0, 5.0), size);
            let poly = k.outline(r);
            assert!(poly.iter().all(|p| p.is_finite()), "{k:?}");
            assert_eq!(geometry::triangulate(&poly).len(), (poly.len() - 2) * 3, "{k:?}");
            assert!(geometry::inside(r.center(), &poly), "{k:?} {size:?}");
        }
    }
}

#[test]
fn default_sizes_center_on_the_grid() {
    for k in ShapeKind::ALL.iter().filter(|k| **k != ShapeKind::Text) {
        let s = k.default_size();
        assert!(s.x % 20.0 == 0.0 && s.y % 20.0 == 0.0, "{k:?}");
    }
}
