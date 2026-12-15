//! Small vector-drawn icons (no external assets), matching the edge-chevron
//! style. Every icon is painted from primitives into an arbitrary rect.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Prev,
    Next,
    RotateL,
    RotateR,
    FlipH,
    FlipV,
    Crop,
    Undo,
    Gear,
    Open,
    Save,
}

/// Map normalized coords [-1..1] (y down) into `rect`.
struct Glyph {
    c_x: f32,
    c_y: f32,
    s: f32,
}

impl Glyph {
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(self.c_x + x * self.s, self.c_y + y * self.s)
    }
}

/// Paint `icon` nicely inside `rect`.
pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let g = Glyph {
        c_x: rect.center().x,
        c_y: rect.center().y,
        s: rect.width().min(rect.height()) * 0.40,
    };
    let w = rect.height() * 0.085;
    let stroke = Stroke::new(w, color);

    match icon {
        Icon::Prev | Icon::Next => chevron(p, &g, stroke, if icon == Icon::Prev { -1.0 } else { 1.0 }, 0.0),
        Icon::RotateL | Icon::RotateR => {
            // Both heads sit at the BOTTOM, mirrored across the vertical
            // axis (angle a -> π - a maps RotateL's arc onto RotateR's):
            // left icon's head at bottom-right pointing CCW, right icon's at
            // bottom-left pointing CW. In egui's y-down coords, increasing
            // angle sweeps CLOCKWISE on screen.
            let dir = if icon == Icon::RotateL { -1.0 } else { 1.0 };
            let a0 = if dir < 0.0 {
                std::f32::consts::PI * 1.70
            } else {
                -std::f32::consts::PI * 0.70
            };
            let a1 = a0 + dir * std::f32::consts::PI * 1.30;
            let n = 28;
            let pts: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let a = a0 + (a1 - a0) * (i as f32 / n as f32);
                    g.pt(0.55 * a.cos(), 0.55 * a.sin())
                })
                .collect();
            p.add(Shape::line(pts, Stroke::new(w * 0.9, color)));
            // Arrowhead at the arc end: tip pushed forward along the motion
            // tangent, base spread along the radial direction (perpendicular
            // to the tangent). Using the tangent for the base too would make
            // the triangle degenerate (zero area) — that tessellates into a
            // huge screen-spanning sliver, so never do that.
            let (t_x, t_y) = if dir > 0.0 {
                (-a1.sin(), a1.cos())
            } else {
                (a1.sin(), -a1.cos())
            };
            let base = g.pt(0.55 * a1.cos(), 0.55 * a1.sin());
            let tip = Pos2::new(
                base.x + t_x * 0.55 * g.s,
                base.y + t_y * 0.55 * g.s,
            );
            let b0 = Pos2::new(
                base.x + a1.cos() * 0.30 * g.s,
                base.y + a1.sin() * 0.30 * g.s,
            );
            let b1 = Pos2::new(
                base.x - a1.cos() * 0.30 * g.s,
                base.y - a1.sin() * 0.30 * g.s,
            );
            p.add(Shape::convex_polygon(vec![tip, b0, b1], color, Stroke::NONE));
        }
        Icon::FlipH | Icon::FlipV => {
            // A solid triangle and its outlined mirror across a gap — no
            // axis line, which at button size just read as a plus sign.
            // Flat/wide pair for FlipH, tall pair for FlipV.
            let along_h = icon == Icon::FlipH;
            let tri = |s: f32| -> Vec<Pos2> {
                if along_h {
                    vec![g.pt(s * 0.10, -0.60), g.pt(s * 0.10, 0.60), g.pt(s * 0.92, 0.0)]
                } else {
                    vec![g.pt(-0.60, s * 0.10), g.pt(0.60, s * 0.10), g.pt(0.0, s * 0.92)]
                }
            };
            p.add(Shape::convex_polygon(tri(1.0), color, Stroke::NONE));
            p.add(Shape::convex_polygon(
                tri(-1.0),
                Color32::TRANSPARENT,
                Stroke::new(w * 0.9, color),
            ));
        }
        Icon::Crop => {
            // two crossing L-brackets, the classic crop glyph
            p.add(Shape::line(
                vec![g.pt(-0.35, -0.85), g.pt(-0.35, 0.35), g.pt(0.85, 0.35)],
                stroke,
            ));
            p.add(Shape::line(
                vec![g.pt(0.35, 0.85), g.pt(0.35, -0.35), g.pt(-0.85, -0.35)],
                stroke,
            ));
        }
        Icon::Undo => {
            // "Return" arrow: a horizontal shaft with a big left-pointing
            // head, whose tail hooks up and back to the right. Built from a
            // straight segment + a quarter arc (centered at 0.15/0.55), then
            // shifted so the whole glyph is optically centered in the box —
            // the old arch sat in the top half and its head was too small to
            // read at button size.
            const DX: f32 = 0.16;
            const DY: f32 = -0.17;
            // shaft
            p.add(Shape::line(
                vec![g.pt(-0.60 + DX, 0.10 + DY), g.pt(0.15 + DX, 0.10 + DY)],
                Stroke::new(w * 0.95, color),
            ));
            // hook: arc of radius 0.45 about (0.15, 0.55), from 12 o'clock
            // (where the shaft ends) clockwise round to 3 o'clock.
            let n = 16;
            let pts: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2
                        + std::f32::consts::FRAC_PI_2 * (i as f32 / n as f32);
                    g.pt(
                        0.15 + DX + 0.45 * a.cos(),
                        0.55 + DY + 0.45 * a.sin(),
                    )
                })
                .collect();
            p.add(Shape::line(pts, Stroke::new(w * 0.95, color)));
            // head
            p.add(Shape::convex_polygon(
                vec![
                    g.pt(-0.94 + DX, 0.10 + DY),
                    g.pt(-0.52 + DX, -0.16 + DY),
                    g.pt(-0.52 + DX, 0.36 + DY),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Open => {
            let mut pts = vec![
                g.pt(-0.75, -0.35),
                g.pt(-0.75, 0.5),
                g.pt(0.75, 0.5),
                g.pt(0.75, -0.1),
                g.pt(-0.05, -0.1),
                g.pt(-0.25, -0.35),
            ];
            pts.push(pts[0]);
            p.add(Shape::line(pts, stroke));
        }
        Icon::Gear => {
            // Ring + eight teeth; drawn as vectors so the glyph is
            // centered identically everywhere (a text "⚙" has different
            // metrics in every fallback font).
            let n = 32;
            let ring: Vec<Pos2> = (0..=n)
                .map(|i| {
                    let a = i as f32 / n as f32 * std::f32::consts::TAU;
                    g.pt(0.50 * a.cos(), 0.50 * a.sin())
                })
                .collect();
            p.add(Shape::line(ring, Stroke::new(w * 0.95, color)));
            for k in 0..8 {
                let a = k as f32 / 8.0 * std::f32::consts::TAU
                    + std::f32::consts::TAU / 16.0;
                let (c, s) = (a.cos(), a.sin());
                let tooth = vec![
                    g.pt(0.48 * c - 0.20 * s, 0.48 * s + 0.20 * c),
                    g.pt(0.88 * c - 0.15 * s, 0.88 * s + 0.15 * c),
                    g.pt(0.88 * c + 0.15 * s, 0.88 * s - 0.15 * c),
                    g.pt(0.48 * c + 0.20 * s, 0.48 * s - 0.20 * c),
                ];
                p.add(Shape::convex_polygon(tooth, color, Stroke::NONE));
            }
            // Center stays empty (the ring already reads as a hole).
        }
        Icon::Save => {
            p.add(Shape::line(
                vec![
                    g.pt(-0.55, -0.55),
                    g.pt(0.55, -0.55),
                    g.pt(0.55, 0.55),
                    g.pt(-0.55, 0.55),
                    g.pt(-0.55, -0.55),
                ],
                stroke,
            ));
            p.add(Shape::line(
                vec![
                    g.pt(-0.05, -0.55),
                    g.pt(-0.05, -0.2),
                    g.pt(0.35, -0.2),
                    g.pt(0.35, -0.55),
                ],
                stroke,
            ));
            p.rect_filled(
                Rect::from_min_max(g.pt(-0.32, 0.08), g.pt(0.32, 0.55)),
                1.0,
                color,
            );
        }
    }
}

fn chevron(p: &Painter, g: &Glyph, stroke: Stroke, dir: f32, x_off: f32) {
    let color = stroke.color;
    let pts = vec![
        g.pt(x_off - dir * 0.30, -0.62),
        g.pt(x_off + dir * 0.30, 0.0),
        g.pt(x_off - dir * 0.30, 0.62),
    ];
    p.add(Shape::line(pts.clone(), stroke));
    for pt in pts {
        p.add(Shape::circle_filled(pt, stroke.width * 0.5, color));
    }
}
