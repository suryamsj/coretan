//! Lukis primitif ke layar lewat egui.
use super::scene::{Cached, Paint, Prim};
use super::text::family;
use super::{Textures, View, themed};
use crate::domain::geometry::Geo;
use crate::domain::{Rgb, ShapeKind};
use egui::epaint::{Mesh, PathShape, PathStroke, TextShape};
use egui::{Color32, FontId, Painter, Pos2, Shape, pos2};

pub fn paint(p: &Painter, c: &Cached, v: View, dark: bool, paper: Color32, skip_text: bool, tex: &Textures) {
    let alpha = c.elem.style.opacity;
    let col = |rgb: Rgb| themed(rgb, dark).gamma_multiply(alpha);
    for prim in &c.prims {
        match prim {
            Prim::Fill { pts, tris, paint } => {
                let color = match paint {
                    Paint::Rgb(c) => col(*c),
                    Paint::Paper => paper,
                };
                let mut m = Mesh::default();
                for q in pts {
                    m.colored_vertex(v.to_screen(*q), color);
                }
                m.indices = tris.clone();
                p.add(Shape::mesh(m));
            }
            Prim::Image { rect, key } => {
                let g = Geo { kind: ShapeKind::Image, rect: *rect, angle: c.rot.0 };
                let pts: Vec<Pos2> = g.outline().iter().map(|q| v.to_screen(*q)).collect();
                if let Some(t) = tex.get(key) {
                    let mut m = Mesh::with_texture(t.id());
                    let uv = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
                    for (pos, uv) in pts.into_iter().zip(uv) {
                        let color = Color32::WHITE.gamma_multiply(alpha);
                        m.vertices.push(egui::epaint::Vertex { pos, uv: uv.into(), color });
                    }
                    m.indices = vec![0, 1, 2, 0, 2, 3];
                    p.add(Shape::mesh(m));
                } else {
                    // Gambar rusak atau hilang: kotak silang, jangan diam-diam kosong.
                    let s = egui::Stroke::new(1.0, col([134, 142, 150]));
                    p.line_segment([pts[0], pts[2]], s);
                    p.line_segment([pts[1], pts[3]], s);
                    p.add(Shape::closed_line(pts, s));
                }
            }
            Prim::Stroke { pts, closed, width, color } => {
                p.add(PathShape {
                    points: pts.iter().map(|q| v.to_screen(*q)).collect(),
                    closed: *closed,
                    fill: Color32::TRANSPARENT,
                    stroke: PathStroke::new((width * v.zoom).max(0.6), col(*color)),
                });
            }
            Prim::Text { line, x, top, center, size, font, color, .. } => {
                let px = size * v.zoom;
                if !skip_text && px > 2.0 {
                    let id = FontId::new(px, family(*font));
                    let g = p.layout_no_wrap(line.clone(), id, col(*color));
                    let mut at = v.to_screen(pos2(*x, *top));
                    if *center {
                        at.x -= g.size().x / 2.0;
                    }
                    let (angle, pivot) = (c.rot.0, v.to_screen(c.rot.1));
                    let at = pivot + egui::emath::Rot2::from_angle(angle) * (at - pivot);
                    p.add(TextShape::new(at, g, col(*color)).with_angle(angle));
                }
            }
        }
    }
}
