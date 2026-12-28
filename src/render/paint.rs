//! Lukis primitif ke layar lewat egui.
use super::scene::{Cached, Paint, Prim};
use super::text::family;
use super::{Textures, View, logo_color, themed};
use crate::domain::Rgb;
use egui::epaint::{Mesh, PathShape, PathStroke, TextShape};
use egui::{Color32, FontId, Painter, Pos2, Rect, Shape, TextureId, pos2};
use std::f32::consts::FRAC_PI_2;

/// Sudut `rect` di layar, ikut miring bareng shape-nya.
fn corners(c: &Cached, rect: Rect, v: View) -> [Pos2; 4] {
    let (angle, pivot) = (egui::emath::Rot2::from_angle(c.rot.0), c.rot.1);
    [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()]
        .map(|q| v.to_screen(pivot + angle * (q - pivot)))
}

fn textured(p: &Painter, corners: [Pos2; 4], texture: TextureId, color: Color32) {
    let mut m = Mesh::with_texture(texture);
    let uv = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    for (pos, uv) in corners.into_iter().zip(uv) {
        m.vertices.push(egui::epaint::Vertex { pos, uv: uv.into(), color });
    }
    m.indices = vec![0, 1, 2, 0, 2, 3];
    p.add(Shape::mesh(m));
}

/// `hidden` = daerah yang tulisannya lagi disunting, jadi nggak perlu dilukis.
pub fn paint(
    p: &Painter,
    c: &Cached,
    v: View,
    dark: bool,
    paper: Color32,
    hidden: Option<Rect>,
    tex: &Textures,
) {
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
                let pts = corners(c, *rect, v);
                if let Some(t) = tex.get(key) {
                    textured(p, pts, t.id(), Color32::WHITE.gamma_multiply(alpha));
                } else {
                    // Gambar rusak atau hilang: kotak silang, jangan diam-diam kosong.
                    let s = egui::Stroke::new(1.0, col([134, 142, 150]));
                    p.line_segment([pts[0], pts[2]], s);
                    p.line_segment([pts[1], pts[3]], s);
                    p.add(Shape::closed_line(pts.to_vec(), s));
                }
            }
            Prim::Logo { brand, rect } => {
                let side = rect.width() * v.zoom * p.ctx().pixels_per_point();
                if let Some(t) = tex.loaded_logo(brand, side) {
                    let color = logo_color(brand.color, dark).gamma_multiply(alpha);
                    textured(p, corners(c, *rect, v), t.id(), color);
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
            Prim::Text { line, x, top, center, size, font, color, up, .. } => {
                let px = size * v.zoom;
                let skip = hidden.is_some_and(|r| r.expand(1.0).contains(pos2(*x, *top)));
                if !skip && px > 2.0 {
                    let id = FontId::new(px, family(*font));
                    let g = p.layout_no_wrap(line.clone(), id, col(*color));
                    let mut at = v.to_screen(pos2(*x, *top));
                    if *center {
                        at.x -= g.size().x / 2.0;
                    }
                    let (angle, pivot) = up.map_or(c.rot, |p| (-FRAC_PI_2, p));
                    let pivot = v.to_screen(pivot);
                    let at = pivot + egui::emath::Rot2::from_angle(angle) * (at - pivot);
                    p.add(TextShape::new(at, g, col(*color)).with_angle(angle));
                }
            }
        }
    }
}
