use super::*;
use egui::{CursorIcon, ResizeDirection as Dir, Sense, Stroke, ViewportCommand as Cmd};

const HEIGHT: f32 = 33.;
const BUTTON: f32 = 44.;
const EDGE: f32 = 5.;

fn resize_edge(r: Rect, p: Pos2) -> Option<(Dir, CursorIcon)> {
    if !r.contains(p) {
        return None;
    }
    let x = p.x - r.left();
    let y = p.y - r.top();
    let w = r.width();
    let h = r.height();
    if x.min(w - x).min(y).min(h - y) >= EDGE {
        return None;
    }
    let corner = EDGE * 2.;
    Some(
        match (x < corner, x > w - corner, y < corner, y > h - corner) {
            (true, _, true, _) => (Dir::NorthWest, CursorIcon::ResizeNwSe),
            (_, true, true, _) => (Dir::NorthEast, CursorIcon::ResizeNeSw),
            (true, _, _, true) => (Dir::SouthWest, CursorIcon::ResizeNeSw),
            (_, true, _, true) => (Dir::SouthEast, CursorIcon::ResizeNwSe),
            (true, _, _, _) => (Dir::West, CursorIcon::ResizeHorizontal),
            (_, true, _, _) => (Dir::East, CursorIcon::ResizeHorizontal),
            (_, _, true, _) => (Dir::North, CursorIcon::ResizeVertical),
            _ => (Dir::South, CursorIcon::ResizeVertical),
        },
    )
}

impl Lumo {
    pub(super) fn window_bar(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let edge = ctx
            .input(|i| {
                i.pointer
                    .hover_pos()
                    .and_then(|p| resize_edge(i.viewport_rect(), p))
            })
            .filter(|_| !maximized);
        if let Some((direction, cursor)) = edge {
            ctx.set_cursor_icon(cursor);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(Cmd::BeginResize(direction));
            }
        }
        let logo = self.logo_texture(&ctx);
        let bg = root.visuals().extreme_bg_color;
        Panel::top("window-title")
            .resizable(false)
            .exact_size(HEIGHT)
            .frame(Frame::NONE.fill(bg))
            .show(root, |ui| {
                let r = ui.available_rect_before_wrap();
                let y = r.center().y;
                let fg = ui.visuals().text_color();
                let paint = ui.painter();
                if let Some(id) = logo {
                    paint.image(
                        id,
                        Rect::from_center_size(Pos2::new(r.left() + 19., y), Vec2::splat(24.)),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                        Color32::WHITE.lerp_to_gamma(Color32::BLACK, self.light_mix()),
                    );
                }
                paint.text(
                    Pos2::new(r.left() + 34., y),
                    Align2::LEFT_CENTER,
                    "lumo",
                    egui::FontId::proportional(14.),
                    fg,
                );
                let mut drag = r;
                drag.max.x -= 3. * BUTTON;
                let response =
                    ui.interact(drag, ui.scope_id().with("drag"), Sense::click_and_drag());
                if edge.is_none() {
                    if response.double_clicked() {
                        ctx.send_viewport_cmd(Cmd::Maximized(!maximized));
                    } else if response.drag_started() {
                        ctx.send_viewport_cmd(Cmd::StartDrag);
                    }
                }
                if let Some(doc) = self.doc().filter(|d| {
                    !self.desktop.shelf && (self.desktop.reader || !self.is_reader_only(&d.path))
                }) {
                    let max_width = (r.width() - 2. * (3. * BUTTON + 12.)).max(1.);
                    let mut job = egui::text::LayoutJob::simple_singleline(
                        if self.desktop.reader
                            && let Some(series) = doc.path.parent().and_then(|p| p.file_name())
                        {
                            format!("{}  ·  {}", series.to_string_lossy(), doc.label)
                        } else {
                            doc.label.clone()
                        },
                        egui::FontId::proportional(13.),
                        fg,
                    );
                    job.wrap.max_width = max_width;
                    job.wrap.max_rows = 1;
                    job.wrap.break_anywhere = true;
                    let text = paint.layout_job(job);
                    paint.galley(r.center() - text.size() * 0.5, text, fg);
                    response.on_hover_text(doc.path.display().to_string());
                }
                for (i, (name, cmd)) in [
                    ("Minimize", Cmd::Minimized(true)),
                    (
                        if maximized { "Restore" } else { "Maximize" },
                        Cmd::Maximized(!maximized),
                    ),
                    ("Close", Cmd::Close),
                ]
                .into_iter()
                .enumerate()
                {
                    let c = Pos2::new(r.right() - (2.5 - i as f32) * BUTTON, y);
                    let b = Rect::from_center_size(c, Vec2::new(BUTTON, HEIGHT));
                    let resp = ui.interact(b, ui.scope_id().with(i), Sense::click());
                    let hot = resp.hovered() && edge.is_none();
                    if hot {
                        paint.rect_filled(
                            b,
                            0.,
                            if i == 2 {
                                Color32::from_rgb(196, 43, 48)
                            } else {
                                ui.visuals().widgets.hovered.bg_fill
                            },
                        );
                    }
                    let stroke = Stroke::new(1., if hot && i == 2 { Color32::WHITE } else { fg });
                    if i == 0 {
                        paint.hline(c.x - 5. ..=c.x + 5., c.y, stroke);
                    } else if i == 1 {
                        let rect = Rect::from_center_size(
                            c,
                            Vec2::splat(if maximized { 9. } else { 10. }),
                        );
                        if maximized {
                            paint.rect_stroke(
                                rect.translate(Vec2::new(2., -2.)),
                                1.,
                                stroke,
                                egui::StrokeKind::Inside,
                            );
                            paint.rect_filled(rect, 1., bg);
                        }
                        paint.rect_stroke(rect, 1., stroke, egui::StrokeKind::Inside);
                    } else {
                        for d in [Vec2::new(5., 5.), Vec2::new(5., -5.)] {
                            paint.line_segment([c - d, c + d], stroke);
                        }
                    }
                    if resp.on_hover_text(name).clicked() && edge.is_none() {
                        ctx.send_viewport_cmd(cmd);
                    }
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resize_only_on_edges() {
        let r = Rect::from_min_size(Pos2::ZERO, Vec2::new(800., 600.));
        assert_eq!(resize_edge(r, r.left_top()).unwrap().0, Dir::NorthWest);
        assert_eq!(resize_edge(r, r.right_bottom()).unwrap().0, Dir::SouthEast);
        assert_eq!(resize_edge(r, r.right_center()).unwrap().0, Dir::East);
        assert!(resize_edge(r, r.center()).is_none());
        assert!(resize_edge(r, Pos2::new(400., 16.)).is_none());
    }
}
