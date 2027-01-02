mod home;
mod series;
use super::*;
use egui::{RichText, Sense, Ui};
use icons::Icon;

pub(super) const FITS: &[&str] = &["Fit width", "Fit height", "Fit both"];
pub(super) const EDGES: &[&str] = &["Bottom", "Left", "Right", "Top", "Hidden"];
pub(super) const PAPER: &[&str] = &["Follow app", "Black", "Paper", "Sepia", "Dark slate"];

pub(super) fn fit_size(size: Vec2, width: f32, height: f32, fit: usize) -> Vec2 {
    let x = width / size.x;
    let y = height / size.y;
    size * match fit {
        0 => x,
        1 => y,
        _ => x.min(y),
    }
}

fn choice(ui: &mut Ui, title: &str, value: &mut usize, options: &[&str]) {
    ui.label(title);
    let current = options.get(*value).copied().unwrap_or("");
    let btn = dropdown_button(ui, current, ui.available_width(), 27., false, None);
    let mut picked = None;
    egui::Popup::from_toggle_button_response(&btn)
        .width(btn.rect.width().max(130.))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
        .show(|ui| {
            popup_frame(ui, btn.rect.width().max(130.) - 12., |ui, w| {
                for (i, &opt) in options.iter().enumerate() {
                    if popup_select_row(ui, opt, *value == i, w).clicked() {
                        picked = Some(i);
                    }
                }
            });
        });
    if let Some(i) = picked {
        *value = i;
    }
}

pub(super) fn draw_pen(painter: &egui::Painter, center: Pos2, color: Color32) {
    // Crisp angled pencil (hollow barrel + top eraser cap + pointed nib)
    let stroke = egui::Stroke::new(1.25, color);
    let u = Vec2::new(1., -1.).normalized();
    let v = Vec2::new(1., 1.).normalized();
    let p = |a: f32, b: f32| center + u * a + v * b;
    let tip = p(-5.4, 0.);
    let neck_top = p(-2.2, -1.9);
    let neck_bot = p(-2.2, 1.9);
    let cap_top = p(2.8, -1.9);
    let cap_bot = p(2.8, 1.9);
    let end_top = p(4.5, -1.9);
    let end_bot = p(4.5, 1.9);
    painter.add(egui::Shape::closed_line(
        vec![tip, neck_top, end_top, end_bot, neck_bot],
        stroke,
    ));
    painter.line_segment([neck_top, neck_bot], egui::Stroke::new(1.0, color));
    painter.line_segment([cap_top, cap_bot], egui::Stroke::new(1.0, color));
}

pub(super) fn draw_grid_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let s = 4.6;
    let g = 1.6;
    for dx in [-1., 1.] {
        for dy in [-1., 1.] {
            let r = Rect::from_center_size(
                center + Vec2::new(dx * (s + g) * 0.5, dy * (s + g) * 0.5),
                Vec2::splat(s),
            );
            painter.rect_stroke(
                r,
                1.2,
                egui::Stroke::new(1.3, color),
                egui::StrokeKind::Inside,
            );
        }
    }
}

pub(super) fn draw_list_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = egui::Stroke::new(1.5, color);
    for dy in [-3.8, 0., 3.8] {
        painter.line_segment(
            [center + Vec2::new(-5.2, dy), center + Vec2::new(5.2, dy)],
            stroke,
        );
    }
}

pub(super) fn draw_search_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let c = center + Vec2::new(-1.1, -1.1);
    let stroke = egui::Stroke::new(1.4, color);
    painter.circle_stroke(c, 4.3, stroke);
    painter.line_segment([c + Vec2::new(3.1, 3.1), c + Vec2::new(6.2, 6.2)], stroke);
}

#[derive(Clone, Copy)]
pub(super) enum PillIcon {
    Glyph(Icon),
    Grid,
    List,
}

#[derive(Clone, Copy)]
pub(super) struct PillItem<'a> {
    pub(super) label: &'a str,
    pub(super) width: f32,
    pub(super) icon: Option<PillIcon>,
}

#[derive(Clone, Copy)]
struct SlideState {
    from_x: f32,
    from_w: f32,
    to_x: f32,
    to_w: f32,
    target: usize,
    started: Option<f64>,
}

/// Shared fluid segmented pill with cubic ease-out sliding thumb, accent border,
/// hover tint on inactive segments, and overlap-blended icon/label colors.
pub(super) fn sliding_pill(
    ui: &mut Ui,
    id: egui::Id,
    items: &[PillItem<'_>],
    height: f32,
    active: usize,
    bg: Option<Color32>,
) -> Option<usize> {
    const GAP: f32 = 2.;
    const PAD: f32 = 3.;
    const DUR: f64 = 0.20;
    if items.is_empty() {
        return None;
    }
    let active = active.min(items.len() - 1);
    let total_w: f32 =
        items.iter().map(|it| it.width).sum::<f32>() + GAP * (items.len().saturating_sub(1) as f32);
    let (outer, _) = ui.allocate_exact_size(
        Vec2::new(total_w + PAD * 2., height + PAD * 2.),
        Sense::hover(),
    );
    let inner = outer.shrink(PAD);
    let accent = desktop::accent(ui);
    ui.painter()
        .rect_filled(outer, 7., bg.unwrap_or(ui.visuals().faint_bg_color));
    ui.painter().rect_stroke(
        outer,
        7.,
        ui.visuals().window_stroke,
        egui::StrokeKind::Inside,
    );

    let mut offsets = Vec::with_capacity(items.len());
    let mut x = 0.;
    for it in items {
        offsets.push((x, it.width));
        x += it.width + GAP;
    }
    let (target_x, target_w) = offsets[active];
    let now = ui.ctx().input(|i| i.time);
    let mut state = ui
        .ctx()
        .data(|d| d.get_temp::<SlideState>(id))
        .unwrap_or(SlideState {
            from_x: target_x,
            from_w: target_w,
            to_x: target_x,
            to_w: target_w,
            target: active,
            started: None,
        });
    let eased_now = |st: SlideState| -> (f32, f32, bool) {
        if let Some(t0) = st.started {
            let p = ((now - t0) / DUR).clamp(0., 1.);
            let e = (1. - (1. - p).powi(3)) as f32;
            (
                st.from_x + (st.to_x - st.from_x) * e,
                st.from_w + (st.to_w - st.from_w) * e,
                p < 1.,
            )
        } else {
            (st.to_x, st.to_w, false)
        }
    };
    if state.target != active {
        let (cur_x, cur_w, _) = eased_now(state);
        state = SlideState {
            from_x: cur_x,
            from_w: cur_w,
            to_x: target_x,
            to_w: target_w,
            target: active,
            started: Some(now),
        };
    } else if state.started.is_none() {
        state.from_x = target_x;
        state.from_w = target_w;
        state.to_x = target_x;
        state.to_w = target_w;
    } else if (state.to_x - target_x).abs() > 0.5 || (state.to_w - target_w).abs() > 0.5 {
        state.to_x = target_x;
        state.to_w = target_w;
    }
    let (thumb_x, thumb_w, animating) = eased_now(state);
    if animating {
        ui.ctx().request_repaint();
    } else {
        state.started = None;
        state.from_x = target_x;
        state.from_w = target_w;
        state.to_x = target_x;
        state.to_w = target_w;
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, state));

    let thumb_r = Rect::from_min_size(
        Pos2::new(inner.left() + thumb_x, inner.top()),
        Vec2::new(thumb_w, height),
    );
    ui.painter()
        .rect_filled(thumb_r, 5., accent.gamma_multiply(0.20));
    ui.painter().rect_stroke(
        thumb_r,
        5.,
        egui::Stroke::new(1., accent.gamma_multiply(0.32)),
        egui::StrokeKind::Inside,
    );

    let base_fg = ui.visuals().text_color();
    let font = egui::FontId::proportional(13.);
    let mut clicked = None;
    for (idx, it) in items.iter().enumerate() {
        let (sx, sw) = offsets[idx];
        let seg_r = Rect::from_min_size(
            Pos2::new(inner.left() + sx, inner.top()),
            Vec2::new(sw, height),
        );
        let resp = ui.interact(seg_r, id.with(("seg", idx)), Sense::click());
        if resp.hovered() && idx != active {
            ui.painter().rect_filled(
                seg_r,
                5.,
                ui.visuals()
                    .widgets
                    .hovered
                    .weak_bg_fill
                    .gamma_multiply(0.65),
            );
        }
        let overlap = ((thumb_x + thumb_w).min(sx + sw) - thumb_x.max(sx)).max(0.);
        let mix = (overlap / sw.max(1.)).clamp(0., 1.);
        let fg = base_fg.lerp_to_gamma(accent, mix);
        if let Some(ic) = it.icon {
            let text_w = ui
                .painter()
                .layout_no_wrap(it.label.into(), font.clone(), fg)
                .size()
                .x;
            let start_x = seg_r.center().x - (14. + 6. + text_w) * 0.5;
            let ic_center = Pos2::new(start_x + 7., seg_r.center().y);
            match ic {
                PillIcon::Glyph(g) => desktop::glyph(ui, ic_center, g, 14., fg),
                PillIcon::Grid => draw_grid_icon(ui.painter(), ic_center, fg),
                PillIcon::List => draw_list_icon(ui.painter(), ic_center, fg),
            }
            ui.painter().text(
                Pos2::new(start_x + 20., seg_r.center().y),
                Align2::LEFT_CENTER,
                it.label,
                font.clone(),
                fg,
            );
        } else {
            ui.painter().text(
                seg_r.center(),
                Align2::CENTER_CENTER,
                it.label,
                font.clone(),
                fg,
            );
        }
        if resp.clicked() {
            clicked = Some(idx);
        }
    }
    clicked
}

pub(super) fn is_hidden_chapter(lib: &Library, path: &Path) -> bool {
    lib.series_key(path).is_some_and(|f| lib.is_hidden(&f))
}

pub(super) fn draw_bookmark_icon(
    painter: &egui::Painter,
    center: Pos2,
    color: Color32,
    filled: bool,
) {
    let pts = vec![
        center + Vec2::new(-4.3, -5.8),
        center + Vec2::new(4.3, -5.8),
        center + Vec2::new(4.3, 5.8),
        center + Vec2::new(0., 2.5),
        center + Vec2::new(-4.3, 5.8),
    ];
    let stroke = egui::Stroke::new(1.35, color);
    if filled {
        // Draw concave ribbon as two convex shapes sharing the notch point.
        let top_l = pts[0];
        let top_r = pts[1];
        let bot_r = pts[2];
        let notch = pts[3];
        let bot_l = pts[4];
        painter.add(egui::Shape::convex_polygon(
            vec![top_l, top_r, notch, bot_l],
            color,
            egui::Stroke::NONE,
        ));
        painter.add(egui::Shape::convex_polygon(
            vec![top_r, bot_r, notch],
            color,
            egui::Stroke::NONE,
        ));
    }
    painter.add(egui::Shape::closed_line(pts, stroke));
}

pub(super) fn draw_folder_cog_icon(
    p: &egui::Painter,
    c: Pos2,
    bg: Color32,
    fg: Color32,
    scale: f32,
) {
    let stroke = egui::Stroke::new((1.45 * scale).max(1.2), fg);
    let folder_pts = vec![
        c + Vec2::new(-7.0, -4.4) * scale,
        c + Vec2::new(-6.6, -5.4) * scale,
        c + Vec2::new(-5.6, -5.8) * scale,
        c + Vec2::new(-2.4, -5.8) * scale,
        c + Vec2::new(-1.5, -5.3) * scale,
        c + Vec2::new(-0.3, -3.9) * scale,
        c + Vec2::new(0.6, -3.5) * scale,
        c + Vec2::new(5.1, -3.5) * scale,
        c + Vec2::new(6.1, -3.1) * scale,
        c + Vec2::new(6.5, -2.1) * scale,
        c + Vec2::new(6.5, 4.0) * scale,
        c + Vec2::new(6.1, 5.0) * scale,
        c + Vec2::new(5.1, 5.4) * scale,
        c + Vec2::new(-5.6, 5.4) * scale,
        c + Vec2::new(-6.6, 5.0) * scale,
        c + Vec2::new(-7.0, 4.0) * scale,
    ];
    p.add(egui::Shape::closed_line(folder_pts, stroke));
    let gc = c + Vec2::new(4.3, 3.3) * scale;
    let cog_stroke = egui::Stroke::new((1.2 * scale).max(1.05), fg);
    p.circle_filled(gc, 4.0 * scale, bg);
    p.circle_stroke(gc, 2.05 * scale, cog_stroke);
    for k in 0..6 {
        let ang = k as f32 * std::f32::consts::TAU / 6. + std::f32::consts::FRAC_PI_6;
        let dir = Vec2::new(ang.cos(), ang.sin());
        p.line_segment(
            [gc + dir * (2.05 * scale), gc + dir * (3.35 * scale)],
            cog_stroke,
        );
    }
}

pub(super) fn menu_custom_item(
    ui: &mut Ui,
    label: &str,
    width: f32,
    active: bool,
    draw_icon: impl FnOnce(&egui::Painter, Pos2, Color32, Color32),
) -> egui::Response {
    let (r, response) = ui.allocate_exact_size(Vec2::new(width, 27.), Sense::click());
    let v = ui.style().interact_selectable(&response, active);
    if active || response.hovered() {
        ui.painter().rect_filled(r, 5., v.weak_bg_fill);
    }
    let color = if active {
        desktop::accent(ui)
    } else {
        v.fg_stroke.color
    };
    let icon_fg = if !active && !response.hovered() {
        ui.visuals().weak_text_color()
    } else {
        color
    };
    let icon_bg = if active || response.hovered() {
        v.weak_bg_fill
    } else {
        ui.visuals().window_fill
    };
    let center = r.left_center();
    draw_icon(ui.painter(), center + Vec2::new(16., 0.), icon_bg, icon_fg);
    ui.painter()
        .with_clip_rect(r.intersect(ui.clip_rect()))
        .text(
            center + Vec2::new(32., 0.),
            Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.),
            color,
        );
    response
}

pub(super) fn folder_settings_tool(ui: &mut Ui, active: bool, size: f32) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let style = ui.style().interact_selectable(&resp, active);
    if active || resp.hovered() {
        ui.painter().rect_filled(r, 6., style.weak_bg_fill);
    }
    let fg = if active {
        desktop::accent(ui)
    } else if resp.hovered() {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().text_color()
    };
    let bg = if active || resp.hovered() {
        style.weak_bg_fill
    } else {
        ui.visuals().panel_fill
    };
    draw_folder_cog_icon(ui.painter(), r.center(), bg, fg, 1.0);
    resp.on_hover_text("Manage folders").clicked()
}

pub(super) fn arrow_button(
    ui: &mut Ui,
    right: bool,
    enabled: bool,
    size: f32,
    hover: &str,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), sense);
    let accent = desktop::accent(ui);
    let hovered = enabled && resp.hovered();
    let active = enabled && resp.is_pointer_button_down_on();
    let fill = if active {
        accent.gamma_multiply(0.24)
    } else if hovered {
        ui.visuals().widgets.hovered.weak_bg_fill
    } else if enabled {
        ui.visuals().widgets.inactive.weak_bg_fill
    } else {
        ui.visuals().faint_bg_color
    };
    let stroke = if hovered {
        egui::Stroke::new(1.1, accent.gamma_multiply(0.75))
    } else {
        ui.visuals().window_stroke
    };
    ui.painter().rect_filled(r, 6., fill);
    ui.painter()
        .rect_stroke(r, 6., stroke, egui::StrokeKind::Inside);
    let fg = if !enabled {
        ui.visuals().weak_text_color().gamma_multiply(0.45)
    } else if hovered {
        accent
    } else {
        ui.visuals().text_color()
    };
    // Optically centered bold chevron vector stroke (no font baseline shift)
    let c = r.center() + Vec2::new(if right { 0.7 } else { -0.7 }, 0.);
    let d = size * 0.165;
    let dx = if right { d * 0.72 } else { -d * 0.72 };
    let pts = vec![
        Pos2::new(c.x - dx, c.y - d),
        Pos2::new(c.x + dx, c.y),
        Pos2::new(c.x - dx, c.y + d),
    ];
    ui.painter()
        .add(egui::Shape::line(pts, egui::Stroke::new(2.0, fg)));
    if enabled {
        resp.on_hover_text(hover)
    } else {
        resp
    }
}

pub(super) fn draw_card_progress(
    painter: &egui::Painter,
    card: Rect,
    stats: Option<(usize, usize)>,
    accent: Color32,
) {
    let Some((read, total)) = stats else { return };
    if total == 0 || read == 0 {
        return;
    }
    let frac = (read as f32 / total as f32).clamp(0., 1.);
    let done = read >= total;
    let h = 3.;
    let inset_x = 9.;
    let inset_bottom = 5.;
    if card.width() <= inset_x * 2. + 4. {
        return;
    }
    let track = Rect::from_min_max(
        Pos2::new(card.left() + inset_x, card.bottom() - inset_bottom - h),
        Pos2::new(card.right() - inset_x, card.bottom() - inset_bottom),
    );
    painter.rect_filled(track, h * 0.5, Color32::from_white_alpha(28));
    let fill = Rect::from_min_max(
        track.min,
        Pos2::new(track.left() + (track.width() * frac).max(h), track.bottom()),
    );
    painter.rect_filled(
        fill,
        h * 0.5,
        if done {
            Color32::from_rgb(56, 211, 132)
        } else {
            accent
        },
    );
}

pub(super) fn accent_ink(accent: Color32) -> Color32 {
    if accent.r() as u32 * 3 + accent.g() as u32 * 6 + accent.b() as u32 > 1400 {
        Color32::from_rgb(16, 20, 28)
    } else {
        Color32::WHITE
    }
}

pub(super) fn dropdown_button(
    ui: &mut Ui,
    label: &str,
    min_width: f32,
    height: f32,
    active: bool,
    leading: Option<Icon>,
) -> egui::Response {
    let font = egui::FontId::proportional(13.);
    let text_w = ui
        .painter()
        .layout_no_wrap(label.into(), font.clone(), ui.visuals().text_color())
        .size()
        .x;
    let left_pad = if leading.is_some() { 28. } else { 11. };
    let right_pad = 24.;
    let desired_w = (text_w + left_pad + right_pad).max(min_width);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(desired_w, height), Sense::click());
    let is_open = active || egui::Popup::is_id_open(ui.ctx(), resp.id);
    let v = ui.style().interact_selectable(&resp, is_open);
    let fill = if is_open || resp.hovered() {
        v.weak_bg_fill
    } else {
        ui.visuals().faint_bg_color
    };
    let stroke = if is_open || resp.hovered() {
        v.bg_stroke
    } else {
        ui.visuals().window_stroke
    };
    ui.painter().rect_filled(r, 7., fill);
    ui.painter()
        .rect_stroke(r, 7., stroke, egui::StrokeKind::Inside);
    let fg = if is_open {
        desktop::accent(ui)
    } else {
        ui.visuals().text_color()
    };
    if let Some(icon) = leading {
        desktop::glyph(ui, r.left_center() + Vec2::new(14., 0.), icon, 14., fg);
    }
    ui.painter()
        .with_clip_rect(r.shrink2(Vec2::new(4., 0.)).intersect(ui.clip_rect()))
        .text(
            r.left_center() + Vec2::new(left_pad, 0.),
            Align2::LEFT_CENTER,
            label,
            font,
            fg,
        );
    desktop::glyph(
        ui,
        r.right_center() - Vec2::new(12., 0.),
        Icon::Down,
        13.,
        if is_open || resp.hovered() {
            fg
        } else {
            ui.visuals().weak_text_color()
        },
    );
    resp
}

pub(super) fn popup_frame(ui: &mut Ui, inner_width: f32, body: impl FnOnce(&mut Ui, f32)) {
    egui::Frame::NONE
        .inner_margin(egui::Margin::same(3))
        .show(ui, |ui| {
            ui.set_width(inner_width);
            ui.set_max_width(inner_width);
            ui.spacing_mut().item_spacing.y = 2.;
            body(ui, inner_width);
        });
}

pub(super) fn popup_row(
    ui: &mut Ui,
    label: &str,
    checked: Option<bool>,
    trailing: Option<&str>,
    width: f32,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 28.), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.painter()
            .rect_filled(r, 5., ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let accent = desktop::accent(ui);
    let mut text_x = r.left() + 9.;
    if let Some(on) = checked {
        let box_r = Rect::from_center_size(r.left_center() + Vec2::new(14., 0.), Vec2::splat(15.));
        ui.painter().rect_filled(
            box_r,
            4.,
            if on {
                accent.gamma_multiply(0.22)
            } else {
                ui.visuals().widgets.inactive.bg_fill
            },
        );
        ui.painter().rect_stroke(
            box_r,
            4.,
            egui::Stroke::new(
                1.,
                if on {
                    accent
                } else {
                    ui.visuals().window_stroke.color
                },
            ),
            egui::StrokeKind::Inside,
        );
        if on {
            desktop::glyph(ui, box_r.center(), Icon::Check, 11., accent);
        }
        text_x = r.left() + 29.;
    }
    let right_reserve = if trailing.is_some() { 34. } else { 8. };
    let text_color = if checked == Some(true) && !hovered {
        accent
    } else {
        ui.visuals().text_color()
    };
    ui.painter()
        .with_clip_rect(
            Rect::from_min_max(
                Pos2::new(text_x, r.top()),
                Pos2::new(r.right() - right_reserve, r.bottom()),
            )
            .intersect(ui.clip_rect()),
        )
        .text(
            Pos2::new(text_x, r.center().y),
            Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.),
            text_color,
        );
    if let Some(t) = trailing {
        ui.painter().text(
            r.right_center() - Vec2::new(9., 0.),
            Align2::RIGHT_CENTER,
            t,
            egui::FontId::proportional(12.),
            ui.visuals().weak_text_color(),
        );
    }
    resp
}

pub(super) fn popup_select_row(
    ui: &mut Ui,
    label: &str,
    selected: bool,
    width: f32,
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 28.), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(r, 5., ui.visuals().widgets.hovered.weak_bg_fill);
    } else if selected {
        ui.painter()
            .rect_filled(r, 5., desktop::accent(ui).gamma_multiply(0.12));
    }
    let accent = desktop::accent(ui);
    if selected {
        desktop::glyph(
            ui,
            r.left_center() + Vec2::new(15., 0.),
            Icon::Check,
            13.,
            accent,
        );
    }
    let text_x = r.left() + 30.;
    ui.painter()
        .with_clip_rect(
            Rect::from_min_max(
                Pos2::new(text_x, r.top()),
                Pos2::new(r.right() - 8., r.bottom()),
            )
            .intersect(ui.clip_rect()),
        )
        .text(
            Pos2::new(text_x, r.center().y),
            Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.),
            if selected && !resp.hovered() {
                accent
            } else {
                ui.visuals().text_color()
            },
        );
    resp
}

pub(super) fn popup_action_row(
    ui: &mut Ui,
    icon: Option<Icon>,
    label: &str,
    width: f32,
    danger: bool,
) -> egui::Response {
    if let Some(ic) = icon {
        popup_action_row_custom(ui, label, width, danger, true, |ui, c, col| {
            desktop::glyph(ui, c, ic, 14., col);
        })
    } else {
        popup_action_row_custom(ui, label, width, danger, false, |_, _, _| {})
    }
}

pub(super) fn popup_action_row_custom(
    ui: &mut Ui,
    label: &str,
    width: f32,
    danger: bool,
    has_icon: bool,
    draw_icon: impl FnOnce(&Ui, Pos2, Color32),
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 28.), Sense::click());
    let hovered = resp.hovered();
    let danger_c = Color32::from_rgb(245, 110, 110);
    if hovered {
        ui.painter().rect_filled(
            r,
            5.,
            if danger {
                danger_c.gamma_multiply(0.16)
            } else {
                ui.visuals().widgets.hovered.weak_bg_fill
            },
        );
    }
    let fg = if danger && hovered {
        danger_c
    } else if danger {
        danger_c.gamma_multiply(0.9)
    } else {
        ui.visuals().text_color()
    };
    let mut text_x = r.left() + 9.;
    if has_icon {
        let icon_color = if hovered || danger {
            fg
        } else {
            ui.visuals().weak_text_color()
        };
        draw_icon(ui, r.left_center() + Vec2::new(15., 0.), icon_color);
        text_x = r.left() + 30.;
    }
    ui.painter()
        .with_clip_rect(
            Rect::from_min_max(
                Pos2::new(text_x, r.top()),
                Pos2::new(r.right() - 8., r.bottom()),
            )
            .intersect(ui.clip_rect()),
        )
        .text(
            Pos2::new(text_x, r.center().y),
            Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.),
            fg,
        );
    resp
}

pub(super) const MODES: &[&str] = &["Continuous", "Single page", "Double page"];

fn spread(index: usize, cover: bool) -> usize {
    if index == 0 {
        return 0;
    }
    let first = cover as usize;
    first + (index - first) / 2 * 2
}
impl Lumo {
    pub(super) fn toggle_zen(&mut self, ctx: &egui::Context) {
        if !self.desktop.zen {
            self.desktop.was_fullscreen = self.fullscreen;
        }
        self.desktop.zen = !self.desktop.zen;
        if self.fullscreen != (self.desktop.zen || self.desktop.was_fullscreen) {
            self.do_action(ctx, Action::Fullscreen);
        }
    }

    pub(super) fn fit_button(&mut self, ui: &mut Ui, width: f32) -> bool {
        let next = (self.prefs.reader_fit + 1) % FITS.len();
        if desktop::item(
            ui,
            Icon::Fit,
            FITS[self.prefs.reader_fit],
            width,
            false,
            true,
        )
        .on_hover_text(format!("Switch to {}", FITS[next]))
        .clicked()
        {
            self.prefs.reader_fit = next;

            true
        } else {
            false
        }
    }

    pub(super) fn load_library(&mut self) {
        let lib = &mut self.desktop.comics;
        if !lib.loaded {
            if let Some(file) = Self::config_path().map(|p| p.with_extension("library")) {
                match std::fs::read_to_string(file) {
                    Ok(data) => lib.parse(&data),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => {
                        self.toast = Some((format!("Cannot load library: {e}"), Instant::now()));
                        return;
                    }
                }
            }
            lib.loaded = true;
        }
        if lib.runtime.scan.is_none() {
            for path in lib.files.clone().into_iter().filter(|p| p.is_file()) {
                lib.index(path);
            }
        }
        for d in &self.docs {
            if d.kind != doc::DocKind::Image {
                lib.index(d.path.clone());
            }
        }
    }

    fn save_library(&mut self) {
        let Some(path) = Self::config_path().map(|p| p.with_extension("library")) else {
            return;
        };
        if !self.desktop.comics.loaded {
            return;
        }
        let save = || -> std::io::Result<()> {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let tmp = path.with_extension(format!("library.{}.tmp", std::process::id()));
            std::fs::write(&tmp, self.desktop.comics.serialize())?;
            std::fs::rename(tmp, path)
        };
        if let Err(e) = save() {
            self.toast = Some((format!("Cannot save library: {e}"), Instant::now()));
        }
    }

    pub(super) fn set_hidden(&mut self, path: PathBuf, hide: bool) {
        let lib = &mut self.desktop.comics;
        if hide {
            lib.hidden.insert(path.clone());
        } else {
            lib.hidden.remove(&path);
        }
        if !lib.show_hidden && lib.selected.as_deref().is_some_and(|s| lib.is_hidden(s)) {
            lib.selected = None;
        }
        self.save_library();
        if hide && !self.desktop.comics.show_hidden {
            self.toast = Some((
                "Hidden from library · enable Show hidden items in Customize to view".into(),
                Instant::now(),
            ));
        }
    }

    pub(super) fn toggle_show_hidden(&mut self) {
        let lib = &mut self.desktop.comics;
        lib.show_hidden = !lib.show_hidden;
        if !lib.show_hidden {
            if self.desktop.shelf_status == 7 {
                self.desktop.shelf_status = 0;
            }
            if lib.selected.as_deref().is_some_and(|s| lib.is_hidden(s)) {
                lib.selected = None;
            }
        }
    }

    pub(super) fn hidden_menu(&mut self, ui: &mut Ui, folder: &Path, width: f32) {
        let direct = self.desktop.comics.hidden.contains(folder);
        let parent = self.desktop.comics.parent_root(folder);
        let label = if direct {
            "Unhide series"
        } else {
            "Hide series"
        };
        if popup_action_row(ui, Some(Icon::Focus), label, width, false)
            .on_hover_text("Keeps files on disk and in your library")
            .clicked()
        {
            self.set_hidden(folder.to_owned(), !direct);
            ui.close();
        }
        if let Some(root) = parent {
            let root_hidden = self.desktop.comics.hidden.contains(&root);
            let root_label = format!(
                "{} folder: {}",
                if root_hidden { "Unhide" } else { "Hide" },
                series_name(&root)
            );
            if popup_action_row(ui, Some(Icon::Focus), &root_label, width, false)
                .on_hover_text(root.display().to_string())
                .clicked()
            {
                self.set_hidden(root, !root_hidden);
                ui.close();
            }
        }
        if let Some(split_root) = self.desktop.comics.can_split_oneshot(folder)
            && popup_action_row(ui, Some(Icon::Book), "Split into oneshots", width, false)
                .on_hover_text(format!(
                    "Treat each archive in {} as a standalone oneshot",
                    series_name(&split_root)
                ))
                .clicked()
        {
            self.desktop
                .comics
                .set_oneshot_mode(split_root.clone(), true);
            self.save_library();
            self.toast = Some((
                format!(
                    "{} switched to Oneshot folder mode",
                    series_name(&split_root)
                ),
                Instant::now(),
            ));
            ui.close();
        }
    }

    pub(super) fn change_chapter(&mut self, forward: bool) {
        let Some(d) = self.doc() else { return };
        let Some(folder) = self.desktop.comics.series_key(&d.path) else {
            return;
        };
        let chapters = self.desktop.comics.chapters(&folder);
        let Some(pos) = chapters
            .iter()
            .position(|&i| self.desktop.comics.paths[i] == d.path)
        else {
            return;
        };
        let n = chapters.len();
        if forward && self.cur_page + 1 >= self.pages() {
            self.finish_chapter();
        }
        if n < 2 || (!self.prefs.wrap && if forward { pos + 1 == n } else { pos == 0 }) {
            return;
        }

        self.open_entry(
            chapters[if forward {
                (pos + 1) % n
            } else {
                (pos + n - 1) % n
            }],
            false,
        );
    }

    fn open_entry(&mut self, i: usize, resume: bool) {
        let path = &self.desktop.comics.paths[i];
        if !path.is_file() {
            self.toast = Some(("Chapter file unavailable".into(), Instant::now()));
            return;
        }
        let j = self
            .docs
            .iter()
            .position(|d| d.path == *path)
            .unwrap_or_else(|| {
                if !self.desktop.sent_to_image.contains(path) {
                    self.desktop.reader_only.insert(path.clone());
                }
                self.docs.push(doc::expand(path));
                self.docs.len() - 1
            });
        self.remember_page();
        self.read_chapter(j, resume);
    }
    pub(super) fn pick_comics(&mut self, open: bool) {
        let mut picker = rfd::FileDialog::new()
            .set_title(if open { "Open comic" } else { "Add chapters" })
            .add_filter("Comics", &["cbz", "cbr", "zip", "rar", "epub", "pdf"]);
        if let Some(parent) = self.doc().and_then(|d| series_folder(&d.path)) {
            picker = picker.set_directory(parent);
        }
        if let Some(paths) = picker.pick_files() {
            self.import_comics(paths, open);
        }
    }

    pub(super) fn add_series(&mut self) {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Add a series or library folder")
            .pick_folder()
        {
            self.import_comics(vec![folder], false);
        }
    }

    pub(super) fn import_comics(&mut self, paths: Vec<std::path::PathBuf>, open: bool) {
        let lib = &mut self.desktop.comics;
        let mut added = Vec::new();
        let mut scanning = false;
        for path in paths {
            if path.is_dir() {
                lib.removed.remove(&path);
                lib.folders.insert(path.clone());
                lib.runtime.scan = None;
                lib.pending_roots.insert(path);
                scanning = true;
            } else if comic(&path) && path.is_file() {
                if let Some(f) = lib.series_key(&path) {
                    lib.removed.remove(&f);
                }
                lib.files.insert(path.clone());
                added.push(path);
            }
        }
        added.sort_by(|a, b| nat_cmp(&a.to_string_lossy(), &b.to_string_lossy()));
        let first = added.first().cloned();
        for path in added {
            lib.index(path);
        }
        if first.is_some() && lib.runtime.scanner.is_none() {
            lib.record_arrivals();
            lib.repair_progress();
        }
        lib.selected = None;
        lib.list.clear();
        self.desktop.starred_only = false;
        self.desktop.shelf_status = 0;
        self.desktop.shelf_query.clear();
        self.save_library();
        if let Some(path) = first {
            if open {
                let i = self
                    .desktop
                    .comics
                    .paths
                    .iter()
                    .position(|p| p == &path)
                    .unwrap();
                self.open_entry(i, true);
            }
        } else if !scanning {
            self.toast = Some((
                "No comic archives or PDFs found in this folder".into(),
                Instant::now(),
            ));
        }
    }

    fn read_chapter(&mut self, j: usize, resume: bool) {
        if self.docs[j].pages.is_empty() {
            self.toast = Some(("This chapter has no readable pages".into(), Instant::now()));
            return;
        }
        self.desktop.comics.selected = self.desktop.comics.series_key(&self.docs[j].path);
        self.desktop.shelf = false;
        self.goto(j, 0);
        self.desktop.anchor = None;
        self.desktop.fraction = 0.;
        if resume {
            self.resume_page();
        }
    }

    pub(super) fn reader_back(&mut self) {
        if self.desktop.comics.close_modal() {
            return;
        }
        if !self.desktop.shelf {
            self.remember_page();
            self.leave_layout();
            self.desktop.comics.selected = self
                .doc()
                .filter(|d| d.kind != doc::DocKind::Image)
                .and_then(|d| self.desktop.comics.series_key(&d.path));
            self.desktop.shelf = true;
            self.desktop.reader_history = false;
        } else if self.desktop.comics.selected.take().is_none() {
            self.toggle_reader();
        }
        self.desktop.shelf_query.clear();
    }
    pub(super) fn shelf_panel(&mut self, ui: &mut Ui) {
        let panel_w = ui.available_width();
        let avail_h = ui.available_height();
        let pill_h = 32.;
        let footer_h = 78.;
        let gap = 7.;
        let mid_h = (avail_h - pill_h - footer_h - gap * 2.).max(52.);

        // 1. Pill tabs: Browse | Lists | Series
        let mut tab = self.desktop.comics.runtime.sidebar_tab.min(2);
        let seg_w = ((panel_w - 6. - 4.) / 3.).max(30.);
        if let Some(next) = sliding_pill(
            ui,
            egui::Id::unique("sidebar-browse-pill"),
            &[
                PillItem {
                    label: "Browse",
                    width: seg_w,
                    icon: None,
                },
                PillItem {
                    label: "Lists",
                    width: seg_w,
                    icon: None,
                },
                PillItem {
                    label: "Series",
                    width: seg_w,
                    icon: None,
                },
            ],
            24.,
            tab,
            None,
        ) {
            tab = next;
        }
        self.desktop.comics.runtime.sidebar_tab = tab;
        ui.add_space(gap);

        // 2. Flexible middle rounded card (never pushes footer off screen)
        let (mid_rect, _) = ui.allocate_exact_size(Vec2::new(panel_w, mid_h), Sense::hover());
        ui.scope_builder(egui::UiBuilder::new().max_rect(mid_rect), |ui| {
            let paint = ui.painter();
            paint.rect_filled(mid_rect, 8., ui.visuals().widgets.inactive.weak_bg_fill);
            paint.rect_stroke(
                mid_rect,
                8.,
                ui.visuals().window_stroke,
                egui::StrokeKind::Inside,
            );
            let inner = mid_rect.shrink2(Vec2::new(7., 7.));
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                ui.set_clip_rect(inner.intersect(ui.clip_rect()));
                {
                    let scroll = &mut ui.spacing_mut().scroll;
                    scroll.floating = false;
                    scroll.bar_width = 4.;
                    scroll.bar_inner_margin = 5.;
                    scroll.bar_outer_margin = 0.;
                    scroll.dormant_background_opacity = 0.;
                    scroll.dormant_handle_opacity = 0.25;
                }
                match tab {
                    0 => {
                        egui::ScrollArea::vertical()
                            .id_salt("sidebar-browse")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let lib = &self.desktop.comics;
                                let show_hidden = lib.show_hidden;
                                let mut counts = [0usize; 6];
                                let mut total = 0usize;
                                let mut stars = 0usize;
                                let mut hidden = 0usize;
                                for folder in lib.groups.keys() {
                                    if lib.is_hidden(folder) {
                                        hidden += 1;
                                        continue;
                                    }
                                    total += 1;
                                    if lib.stars.contains(folder) {
                                        stars += 1;
                                    }
                                    counts[lib.book(folder).status.min(5)] += 1;
                                }
                                ui.spacing_mut().item_spacing.y = 2.;
                                let accent = desktop::accent(ui);
                                for (idx, (status, icon, label, count)) in [
                                    (0, Icon::Images, "All comics", total),
                                    (6, Icon::Star, "Favorites", stars),
                                    (1, Icon::Book, "Reading", counts[1]),
                                    (2, Icon::Check, "Completed", counts[2]),
                                    (4, Icon::Plus, "Plan to read", counts[4]),
                                    (3, Icon::Minus, "On hold", counts[3]),
                                    (5, Icon::Close, "Dropped", counts[5]),
                                    (7, Icon::Focus, "Hidden", hidden),
                                ]
                                .into_iter()
                                .enumerate()
                                {
                                    if status == 7 && !show_hidden {
                                        continue;
                                    }
                                    if idx == 2 || status == 7 {
                                        ui.add_space(3.);
                                        let sep_y = ui.cursor().top();
                                        ui.painter().line_segment(
                                            [
                                                Pos2::new(ui.max_rect().left() + 8., sep_y),
                                                Pos2::new(ui.max_rect().right() - 8., sep_y),
                                            ],
                                            ui.visuals().window_stroke,
                                        );
                                        ui.add_space(4.);
                                    }
                                    let active = self.desktop.comics.list.is_empty()
                                        && self.desktop.comics.selected.is_none()
                                        && if self.desktop.starred_only {
                                            status == 6
                                        } else {
                                            self.desktop.shelf_status == status
                                        };
                                    let (rr, row) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 28.),
                                        Sense::click(),
                                    );
                                    if active {
                                        ui.painter().rect_filled(
                                            rr,
                                            6.,
                                            accent.gamma_multiply(0.16),
                                        );
                                    } else if row.hovered() {
                                        ui.painter().rect_filled(
                                            rr,
                                            6.,
                                            ui.visuals().widgets.hovered.weak_bg_fill,
                                        );
                                    }
                                    let fg = if active {
                                        accent
                                    } else {
                                        ui.visuals().text_color()
                                    };
                                    desktop::glyph(
                                        ui,
                                        rr.left_center() + Vec2::new(15., 0.),
                                        icon,
                                        15.,
                                        if active {
                                            accent
                                        } else {
                                            ui.visuals().weak_text_color()
                                        },
                                    );
                                    ui.painter().text(
                                        rr.left_center() + Vec2::new(32., 0.),
                                        Align2::LEFT_CENTER,
                                        label,
                                        egui::FontId::new(13., desktop::heading_font()),
                                        fg,
                                    );
                                    ui.painter().text(
                                        rr.right_center() - Vec2::new(10., 0.),
                                        Align2::RIGHT_CENTER,
                                        count,
                                        egui::FontId::new(12., desktop::heading_font()),
                                        if active {
                                            accent
                                        } else {
                                            ui.visuals().weak_text_color()
                                        },
                                    );
                                    if row.clicked() {
                                        self.desktop.comics.tag.clear();
                                        self.desktop.comics.type_filter = None;
                                        self.desktop.comics.rating_filter = None;
                                        self.desktop.comics.list.clear();
                                        self.desktop.starred_only = status == 6;
                                        self.desktop.shelf_status =
                                            if status == 6 { 0 } else { status };
                                        self.desktop.comics.selected = None;
                                        self.desktop.shelf_query.clear();
                                    }
                                }
                            });
                    }
                    1 => {
                        let lists = self.desktop.comics.all_collections();
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Collections")
                                    .family(desktop::heading_font())
                                    .size(13.)
                                    .strong(),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if desktop::tool(
                                        ui,
                                        Icon::Plus,
                                        "Create collection",
                                        false,
                                        22.,
                                    ) {
                                        self.desktop.comics.runtime.creating_collection = true;
                                        self.desktop.comics.runtime.new_collection.clear();
                                        self.desktop.comics.runtime.focus_input = true;
                                    }
                                },
                            );
                        });
                        ui.add_space(4.);
                        if lists.is_empty() {
                            ui.weak("No collections yet");
                        } else {
                            let mut remove_col = None;
                            egui::ScrollArea::vertical()
                                .id_salt("collections-list")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for name in lists {
                                        let count = self.desktop.comics.collection_count(&name);
                                        let active = self.desktop.comics.list == name
                                            && self.desktop.comics.selected.is_none();
                                        let accent = desktop::accent(ui);
                                        let (rr, row) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 28.),
                                            Sense::click(),
                                        );
                                        if active {
                                            ui.painter().rect_filled(
                                                rr,
                                                6.,
                                                accent.gamma_multiply(0.16),
                                            );
                                        } else if row.hovered() {
                                            ui.painter().rect_filled(
                                                rr,
                                                6.,
                                                ui.visuals().widgets.hovered.weak_bg_fill,
                                            );
                                        }
                                        desktop::glyph(
                                            ui,
                                            rr.left_center() + Vec2::new(15., 0.),
                                            Icon::Book,
                                            14.,
                                            if active {
                                                accent
                                            } else {
                                                ui.visuals().weak_text_color()
                                            },
                                        );
                                        ui.painter()
                                            .with_clip_rect(
                                                rr.shrink2(Vec2::new(4., 0.))
                                                    .intersect(ui.clip_rect()),
                                            )
                                            .text(
                                                rr.left_center() + Vec2::new(32., 0.),
                                                Align2::LEFT_CENTER,
                                                &name,
                                                egui::FontId::new(13., desktop::heading_font()),
                                                if active {
                                                    accent
                                                } else {
                                                    ui.visuals().text_color()
                                                },
                                            );
                                        ui.painter().text(
                                            rr.right_center() - Vec2::new(10., 0.),
                                            Align2::RIGHT_CENTER,
                                            count,
                                            egui::FontId::new(12., desktop::heading_font()),
                                            if active {
                                                accent
                                            } else {
                                                ui.visuals().weak_text_color()
                                            },
                                        );
                                        if row.clicked() {
                                            self.desktop.comics.tag.clear();
                                            self.desktop.comics.type_filter = None;
                                            self.desktop.comics.rating_filter = None;
                                            self.desktop.comics.list = name.clone();
                                            self.desktop.shelf_status = 0;
                                            self.desktop.starred_only = false;
                                            self.desktop.comics.selected = None;
                                            self.desktop.shelf_query.clear();
                                        }
                                        row.context_menu(|ui| {
                                            popup_frame(ui, 168., |ui, w| {
                                                if popup_action_row(
                                                    ui,
                                                    Some(Icon::Close),
                                                    "Delete collection",
                                                    w,
                                                    true,
                                                )
                                                .clicked()
                                                {
                                                    remove_col = Some(name.clone());
                                                    ui.close();
                                                }
                                            });
                                        });
                                    }
                                });
                            if let Some(name) = remove_col {
                                self.desktop.comics.delete_collection(&name);
                                self.save_library();
                            }
                        }
                    }
                    _ => {
                        let show_hidden_list =
                            self.desktop.comics.show_hidden && self.desktop.shelf_status == 7;
                        let folders = self.desktop.comics.filtered_series(show_hidden_list);
                        ui.label(
                            RichText::new(if show_hidden_list {
                                "Hidden series"
                            } else {
                                "Series in library"
                            })
                            .family(desktop::heading_font())
                            .size(13.)
                            .strong(),
                        );
                        ui.add_space(4.);
                        if folders.is_empty() {
                            ui.weak("No series added yet");
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("folders")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for folder in folders {
                                        let active =
                                            self.desktop.comics.selected.as_ref() == Some(&folder);
                                        let (r, row) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 68.),
                                            Sense::click(),
                                        );
                                        if row.hovered() || active {
                                            ui.painter().rect_filled(
                                                r,
                                                5.,
                                                ui.style()
                                                    .interact_selectable(&row, active)
                                                    .weak_bg_fill,
                                            );
                                        }
                                        let thumb = Rect::from_min_size(
                                            r.min + Vec2::new(5., 4.),
                                            Vec2::new(42., 60.),
                                        );
                                        let ids = self.desktop.comics.chapters(&folder);
                                        let stats = self.desktop.comics.series_pages(&ids);
                                        let accent = desktop::accent(ui);
                                        if ui.is_rect_visible(r)
                                            && let Some(&i) = ids.first()
                                            && let Some(Ok(t)) =
                                                self.preview(ui.ctx(), (usize::MAX, i), false)
                                        {
                                            let size = fit_size(t.size_vec2(), 42., 60., 2);
                                            let dst = Rect::from_center_size(thumb.center(), size);
                                            ui.painter().image(
                                                t.id(),
                                                dst,
                                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                                                Color32::WHITE,
                                            );
                                            let _ = dst;
                                        }
                                        let mut desc = format!(
                                            "{} chapter{}",
                                            ids.len(),
                                            if ids.len() == 1 { "" } else { "s" }
                                        );
                                        if let Some(n) = self.desktop.comics.page_total(&ids) {
                                            desc.push_str(&format!(" · {n} pp."));
                                        }
                                        let text = ui
                                            .painter()
                                            .with_clip_rect(r.shrink(4.).intersect(ui.clip_rect()));
                                        let mut job = egui::text::LayoutJob::simple(
                                            series_name(&folder).into(),
                                            egui::FontId::new(12.5, desktop::heading_font()),
                                            ui.visuals().text_color(),
                                            (r.width() - 56.).max(20.),
                                        );
                                        job.wrap.max_rows = 2;
                                        text.galley(
                                            r.min + Vec2::new(54., 8.),
                                            text.layout_job(job),
                                            ui.visuals().text_color(),
                                        );
                                        text.text(
                                            r.min + Vec2::new(54., 46.),
                                            Align2::LEFT_TOP,
                                            desc,
                                            egui::FontId::proportional(11.),
                                            ui.visuals().weak_text_color(),
                                        );
                                        draw_card_progress(ui.painter(), r, stats, accent);
                                        if row.on_hover_text(series_name(&folder)).clicked() {
                                            self.desktop.comics.selected = Some(folder);
                                            self.desktop.shelf_query.clear();
                                        }
                                    }
                                });
                        }
                    }
                }
            });
        });
        ui.add_space(gap);

        // 3. Pinned Local storage footer (always reachable at every window height)
        let (foot_rect, _) = ui.allocate_exact_size(Vec2::new(panel_w, footer_h), Sense::hover());
        ui.scope_builder(egui::UiBuilder::new().max_rect(foot_rect), |ui| {
            let paint = ui.painter();
            paint.rect_filled(foot_rect, 8., ui.visuals().widgets.inactive.weak_bg_fill);
            paint.rect_stroke(
                foot_rect,
                8.,
                ui.visuals().window_stroke,
                egui::StrokeKind::Inside,
            );
            let inner = foot_rect.shrink2(Vec2::new(9., 8.));
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                let mb = self.desktop.comics.runtime.bytes as f64 / 1048576.;
                let size_str = if mb >= 1024. {
                    format!("{:.1} GB offline", mb / 1024.)
                } else {
                    format!("{mb:.1} MB offline")
                };
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(size_str)
                            .size(11.5)
                            .color(ui.visuals().weak_text_color()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let accent = desktop::accent(ui);
                        let (mr, manage) =
                            ui.allocate_exact_size(Vec2::new(62., 22.), Sense::click());
                        let fill = if manage.is_pointer_button_down_on() {
                            accent.gamma_multiply(0.28)
                        } else if manage.hovered() {
                            accent.gamma_multiply(0.20)
                        } else {
                            accent.gamma_multiply(0.10)
                        };
                        let stroke = egui::Stroke::new(
                            1.,
                            if manage.hovered() {
                                accent
                            } else {
                                accent.gamma_multiply(0.35)
                            },
                        );
                        ui.painter().rect_filled(mr, 6., fill);
                        ui.painter()
                            .rect_stroke(mr, 6., stroke, egui::StrokeKind::Inside);
                        ui.painter().text(
                            mr.center(),
                            Align2::CENTER_CENTER,
                            "Manage",
                            egui::FontId::new(11.5, desktop::heading_font()),
                            accent,
                        );
                        if manage
                            .on_hover_text("Add, hide, remove, or toggle Oneshot folders")
                            .clicked()
                        {
                            self.desktop.comics.runtime.managing_folders = true;
                        }
                    });
                });
                ui.add_space(5.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.;
                    let bw = ((ui.available_width() - 6.) / 2.).max(40.);
                    if ui
                        .add(
                            egui::Button::new(RichText::new("+ Chapters").size(12.))
                                .min_size(Vec2::new(bw, 26.))
                                .corner_radius(6.),
                        )
                        .on_hover_text("Add individual comic archives or PDFs")
                        .clicked()
                    {
                        self.pick_comics(false);
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("+ Folder").size(12.))
                                .min_size(Vec2::new(bw, 26.))
                                .corner_radius(6.),
                        )
                        .on_hover_text("Add a series or parent library folder")
                        .clicked()
                    {
                        self.add_series();
                    }
                });
            });
        });
    }

    pub(super) fn comic_home(&mut self, ui: &mut Ui) {
        self.reader_modals(ui.ctx());
        if self.desktop.comics.groups.is_empty() && !self.desktop.comics.in_series() {
            if !self.desktop.comics.folders.is_empty()
                && (self.desktop.comics.runtime.scan.is_none()
                    || self.desktop.comics.runtime.scanner.is_some())
            {
                ui.centered_and_justified(|ui| ui.spinner());
                return;
            }
            self.welcome(ui);
            return;
        }
        let bounds = ui.available_rect_before_wrap();
        ui.painter()
            .rect_filled(bounds, 0., ui.visuals().extreme_bg_color);
        if let Some(folder) = self.desktop.comics.selected.clone() {
            egui::Frame::NONE.inner_margin(20.).show(ui, |ui| {
                self.series_detail(ui, folder);
            });
            return;
        }
        self.homepage(ui);
    }

    pub(super) fn chapter_panel(&mut self, ui: &mut Ui) {
        if desktop::item(
            ui,
            Icon::Plus,
            "Add chapters…",
            ui.available_width(),
            false,
            true,
        )
        .clicked()
        {
            self.pick_comics(false);
        }
        ui.horizontal(|ui| {
            let w = (ui.available_width() - ui.spacing().item_spacing.x) / 2.;
            if ui
                .add_sized([w, 27.], egui::Button::new("Previous"))
                .clicked()
            {
                self.change_chapter(false);
            }
            if ui.add_sized([w, 27.], egui::Button::new("Next")).clicked() {
                self.change_chapter(true);
            }
        });
        ui.add_space(5.);
        egui::ScrollArea::vertical()
            .id_salt("chapter-list")
            .show(ui, |ui| {
                let Some(folder) = self.doc().and_then(|d| series_folder(&d.path)) else {
                    return;
                };
                for i in self.desktop.comics.chapters(folder) {
                    let p = &self.desktop.comics.paths[i];
                    let active = self.doc().is_some_and(|d| d.path == *p);
                    let ch_label = self.desktop.comics.chapter_label(i);
                    let (r, resp) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 29.), Sense::click());
                    if active || resp.hovered() {
                        ui.painter().rect_filled(
                            r,
                            6.,
                            ui.style().interact_selectable(&resp, active).weak_bg_fill,
                        );
                    }
                    let fg = if active {
                        desktop::accent(ui)
                    } else {
                        ui.visuals().text_color()
                    };
                    let mut job = egui::text::LayoutJob::simple_singleline(
                        ch_label,
                        egui::FontId::proportional(13.5),
                        fg,
                    );
                    job.wrap.max_width = (r.width() - 20.).max(20.);
                    job.wrap.max_rows = 1;
                    job.wrap.break_anywhere = true;
                    let galley = ui.painter().layout_job(job);
                    ui.painter().galley(
                        Pos2::new(r.left() + 10., r.center().y - galley.size().y * 0.5),
                        galley,
                        fg,
                    );
                    if resp.clicked() && !active {
                        self.open_entry(i, true);
                    }
                }
            });
    }

    pub(super) fn reading_settings(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 4.;
        reader_section(ui, "Reading mode", |ui| {
            mode_choices(ui, &mut self.prefs.read_mode, false);
        });
        reader_section(ui, "Page fit", |ui| {
            mode_choices(ui, &mut self.prefs.reader_fit, true);
            ui.spacing_mut().slider_width = ui.available_width();
            let accent = desktop::accent(ui);
            ui.visuals_mut().selection.bg_fill = accent;
            ui.add_enabled_ui(self.prefs.reader_fit != 1, |ui| {
                ui.label(format!("Column width  {:.0}%", self.prefs.reader_width));
                if ui
                    .add(
                        egui::Slider::new(&mut self.prefs.reader_width, 30.0..=100.)
                            .show_value(false)
                            .trailing_fill(true),
                    )
                    .changed()
                {
                    self.desktop.width = self.prefs.reader_width / 100.;
                }
            });
            ui.label(format!("Page gap  {:.0} px", self.prefs.gap));
            if ui
                .add(
                    egui::Slider::new(&mut self.prefs.gap, 0.0..=100.)
                        .show_value(false)
                        .trailing_fill(true),
                )
                .changed()
            {
                self.desktop.gap = self.prefs.gap;
            }
            if self.prefs.read_mode == 2 {
                reader_toggle(ui, &mut self.prefs.cover, "Separate cover");
            }
        });
        reader_section(ui, "Manga navigation", |ui| {
            reader_toggle(ui, &mut self.prefs.rtl, "Right to left");
            reader_toggle(ui, &mut self.prefs.chapters, "Auto-load chapter");
            reader_toggle(ui, &mut self.prefs.resume, "Resume last page");
            if self.prefs.read_mode == 0 {
                reader_toggle(ui, &mut self.prefs.smooth_scroll, "Smooth scrolling");
            }
            if !self.desktop.shelf {
                let mut zen = self.desktop.zen;
                reader_toggle(ui, &mut zen, "Zen mode (Z)");
                if zen != self.desktop.zen {
                    self.toggle_zen(ui.ctx());
                }
            }
        });
        reader_section(ui, "Theme & appearance", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                let w = (ui.available_width() - 12.) / 4.;
                for (j, label, color) in [
                    (2, "Paper", 0xf7f6f2),
                    (3, "Sepia", 0xead9b8),
                    (4, "Slate", 0x202934),
                    (1, "Black", 0),
                ] {
                    let (r, res) = ui.allocate_exact_size(Vec2::new(w, 38.), Sense::click());
                    let swatch = Rect::from_min_size(r.min, Vec2::new(w, 22.)).shrink(2.);
                    ui.painter().rect_filled(swatch, 4., Self::bg_color(color));
                    ui.painter().rect_stroke(
                        swatch.expand(2.),
                        5.,
                        if self.prefs.paper == j || res.hovered() {
                            egui::Stroke::new(1.5, desktop::accent(ui))
                        } else {
                            ui.visuals().window_stroke
                        },
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        r.center() + Vec2::new(0., 11.),
                        Align2::CENTER_CENTER,
                        label,
                        egui::FontId::proportional(11.),
                        ui.visuals().text_color(),
                    );
                    if res.clicked() {
                        self.prefs.paper = j;
                    }
                }
            });
            let mut follow = self.prefs.paper == 0;
            reader_toggle(ui, &mut follow, "Follow app");
            if follow {
                self.prefs.paper = 0;
            } else if self.prefs.paper == 0 {
                self.prefs.paper = 4;
            }

            choice(ui, "Progress bar", &mut self.prefs.progress_edge, EDGES);
        });
    }

    pub(super) fn progress(&mut self, ui: &mut Ui, bounds: Rect) {
        let n = self.sequence_len();
        let edge = self.prefs.progress_edge;
        if n == 0 || edge == 4 {
            return;
        }
        let vertical = matches!(edge, 1 | 2);
        let length = ((if vertical {
            bounds.height()
        } else {
            bounds.width()
        }) - 48.)
            .min(720.);
        if length < 60. {
            return;
        }
        let center = match edge {
            1 => bounds.left_center() + Vec2::new(18., 0.),
            2 => bounds.right_center() - Vec2::new(18., 0.),
            3 => bounds.center_top() + Vec2::new(0., 18.),
            _ => bounds.center_bottom() - Vec2::new(0., 18.),
        };
        let axis = |a, b| {
            if vertical {
                Vec2::new(b, a)
            } else {
                Vec2::new(a, b)
            }
        };
        let hit = Rect::from_center_size(center, axis(length, 32.));
        let response = ui.interact(
            hit,
            ui.scope_id().with("page-scrubber"),
            Sense::click_and_drag(),
        );
        let active = response.hovered() || response.dragged();
        let t = ui.ctx().animate_bool(response.id, active);
        let track = length - 58.;
        let start = center - axis(length / 2. - 8., 0.);
        let painter = ui.painter();
        let fg = Color32::WHITE;
        let accent = desktop::accent(ui);
        painter.rect_filled(
            Rect::from_center_size(center, axis(length, 16. + 12. * t)),
            8.,
            Color32::from_black_alpha((145. + 75. * t) as u8),
        );
        let current = self.sequence_index() + 1;
        let thickness = 3. + 7. * t;
        let bar =
            |len: f32| Rect::from_center_size(start + axis(len / 2., 0.), axis(len, thickness));
        painter.rect_filled(bar(track), 4., Color32::from_gray(100));
        painter.rect_filled(bar(track * current as f32 / n as f32), 4., accent);
        if track / n as f32 > 4. {
            for i in 1..n {
                painter.rect_filled(
                    Rect::from_center_size(
                        start + axis(track * i as f32 / n as f32, 0.),
                        axis(1., thickness),
                    ),
                    0.,
                    Color32::from_black_alpha(135),
                );
            }
        }
        painter.text(
            start + axis(track + 24., 0.),
            Align2::CENTER_CENTER,
            if vertical {
                format!("{current}")
            } else {
                format!("{current}/{n}")
            },
            egui::FontId::proportional(10.),
            fg,
        );
        if let Some(pos) = response
            .hover_pos()
            .or_else(|| response.interact_pointer_pos())
        {
            let delta = pos - start;
            let f = (if vertical { delta.y } else { delta.x }) / track;
            let index = ((f.clamp(0., 1.) * n as f32) as usize).min(n - 1);
            let label = start
                + axis(
                    track * f.clamp(0., 1.),
                    if matches!(edge, 1 | 3) { 34. } else { -34. },
                );
            painter.rect_filled(
                Rect::from_center_size(label, Vec2::new(46., 24.)),
                8.,
                Color32::from_black_alpha(225),
            );
            painter.text(
                label,
                Align2::CENTER_CENTER,
                (index + 1).to_string(),
                egui::FontId::proportional(13.),
                fg,
            );
            if (response.clicked() || response.dragged()) && index != self.sequence_index() {
                self.jump_sequence(index);
            }
        }
    }

    pub(super) fn turn(&mut self, forward: bool) {
        let n = self.sequence_len();
        if n == 0 {
            return;
        }
        let current = self.sequence_index();
        let double = self.prefs.read_mode == 2;
        let start = if double {
            spread(current, self.prefs.cover)
        } else {
            current
        };
        let step = if double && !(self.prefs.cover && start == 0) {
            2
        } else {
            1
        };
        if forward && start + step < n {
            self.jump_sequence(start + step);
        } else if !forward && start > 0 {
            self.jump_sequence(if double {
                spread(start - 1, self.prefs.cover)
            } else {
                start - 1
            });
        } else if self.prefs.chapters && self.doc().is_some_and(|d| d.kind != doc::DocKind::Image) {
            self.change_chapter(forward);
        } else if self.prefs.wrap {
            self.jump_sequence(if forward { 0 } else { n - 1 });
        }
    }
    pub(super) fn paged_reader(&mut self, ui: &mut Ui, bounds: Rect, response: egui::Response) {
        if response.hovered() && !self.dialog.open {
            let direction = ui.input(|i| {
                i.raw.events.iter().find_map(|e| match e {
                    egui::Event::MouseWheel { delta, .. } if delta.y != 0. => Some(delta.y < 0.),
                    _ => None,
                })
            });
            if let Some(next) = direction {
                self.turn(next);
            }
        }
        let index = self.sequence_index();
        let double = self.prefs.read_mode == 2;
        let first = if double {
            spread(index, self.prefs.cover)
        } else {
            index
        };
        let pair = double && !(first == 0 && self.prefs.cover) && first + 1 < self.sequence_len();
        let width = (bounds.width() * self.desktop.width).min(if self.prefs.max_width > 0. {
            self.prefs.max_width
        } else {
            f32::INFINITY
        });
        let gap = self.desktop.gap.min(width / 2.);
        let slot = if pair { (width - gap) / 2. } else { width };
        let mut spread_pan = 0.;
        if pair && self.prefs.reader_fit == 1 {
            let mut limits = [0.; 2];
            for offset in 0..2 {
                if let Some(Ok(t)) = self.preview(ui.ctx(), self.sequence_key(first + offset), true)
                {
                    let w = fit_size(t.size_vec2(), slot, bounds.height(), 1).x;
                    limits[offset ^ self.prefs.rtl as usize] =
                        (w + gap / 2. - bounds.width() / 2.).max(0.);
                }
            }
            spread_pan = self.desktop.page_pan.x.clamp(-limits[1], limits[0]);
            self.desktop.page_pan.x = spread_pan;
        }
        for offset in 0..=pair as usize {
            let mut center = bounds.center();
            if pair {
                center.x += if (offset == 0) ^ self.prefs.rtl {
                    -(slot + gap) / 2.
                } else {
                    (slot + gap) / 2.
                };
            }
            match self.preview(ui.ctx(), self.sequence_key(first + offset), true) {
                Some(Ok(t)) => {
                    let size = t.size_vec2();
                    let fitted = fit_size(size, slot, bounds.height(), self.prefs.reader_fit);
                    let overflow =
                        ((fitted - Vec2::new(slot, bounds.height())) * 0.5).max(Vec2::ZERO);
                    let mut shift = self.desktop.page_pan.clamp(-overflow, overflow);
                    shift.y = self.desktop.page_pan.y.clamp(-2. * overflow.y, 0.) + overflow.y;
                    if pair {
                        shift.x = spread_pan
                            + (center.x - bounds.center().x).signum() * (fitted.x - slot) / 2.;
                    } else {
                        let limit = ((fitted.x - bounds.width()) / 2.).max(0.);
                        shift.x = self.desktop.page_pan.x.clamp(-limit, limit);
                        self.desktop.page_pan.x = shift.x;
                        self.desktop.page_pan.y = shift.y - overflow.y;
                    }
                    let rect = Rect::from_center_size(center + shift, fitted);
                    ui.painter().image(
                        t.id(),
                        rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                        Color32::WHITE,
                    );
                }
                other => {
                    let msg = match other {
                        Some(Err(e)) => e,
                        _ => "Loading page…".into(),
                    };
                    ui.painter().text(
                        center,
                        Align2::CENTER_CENTER,
                        msg,
                        egui::FontId::proportional(14.),
                        Color32::GRAY,
                    );
                }
            }
        }
        let next = first + 1 + pair as usize;
        if self.prefs.preload && next < self.sequence_len() {
            let _ = self.preview(ui.ctx(), self.sequence_key(next), true);
        }
    }
    pub(super) fn open_manage_folders(&mut self) {
        self.desktop.comics.runtime.managing_folders = true;
    }
    pub(super) fn manage_folders_open(&self) -> bool {
        self.desktop.comics.runtime.managing_folders
    }
    pub(super) fn menu_reader_library(&mut self, ui: &mut Ui) {
        Self::menu_button(ui, "Library", |ui| {
            for (status, icon, label) in [
                (0, Icon::Images, "All comics"),
                (6, Icon::Star, "Favorites"),
                (1, Icon::Book, "Reading"),
                (2, Icon::Check, "Completed"),
                (4, Icon::Plus, "Plan to read"),
                (3, Icon::Minus, "On hold"),
                (5, Icon::Close, "Dropped"),
            ] {
                let active = self.desktop.shelf
                    && self.desktop.comics.list.is_empty()
                    && self.desktop.comics.selected.is_none()
                    && if self.desktop.starred_only {
                        status == 6
                    } else {
                        self.desktop.shelf_status == status
                    };
                if desktop::item(ui, icon, label, 222., active, false).clicked() {
                    self.desktop.comics.tag.clear();
                    self.desktop.comics.type_filter = None;
                    self.desktop.comics.rating_filter = None;
                    self.desktop.comics.list.clear();
                    self.desktop.starred_only = status == 6;
                    self.desktop.shelf_status = if status == 6 { 0 } else { status };
                    self.desktop.comics.selected = None;
                    self.desktop.shelf = true;
                    self.desktop.reader_history = false;
                    self.desktop.shelf_query.clear();
                    ui.close();
                }
            }
            ui.separator();
            if desktop::item(ui, Icon::Plus, "New collection…", 222., false, false).clicked() {
                self.desktop.comics.runtime.creating_collection = true;
                self.desktop.comics.runtime.new_collection.clear();
                self.desktop.comics.runtime.focus_input = true;
                ui.close();
            }
            if menu_custom_item(ui, "Manage folders…", 222., false, |p, c, bg, fg| {
                draw_folder_cog_icon(p, c, bg, fg, 0.85);
            })
            .clicked()
            {
                self.desktop.comics.runtime.managing_folders = true;
                ui.close();
            }
            if desktop::item(ui, Icon::Refresh, "Refresh library", 222., false, false).clicked() {
                self.refresh_library(ui.ctx());
                ui.close();
            }
            ui.separator();
            if desktop::item(ui, Icon::Sliders, "Advanced search…", 222., false, false).clicked()
            {
                self.desktop.shelf = true;
                self.desktop.comics.selected = None;
                self.desktop.comics.toggle_advanced();
                ui.close();
            }
            let mut show_hidden = self.desktop.comics.show_hidden;
            style::option(ui, &mut show_hidden, "Show hidden items", Icon::Focus);
            if show_hidden != self.desktop.comics.show_hidden {
                self.toggle_show_hidden();
                ui.close();
            }
        });
    }
    pub(super) fn menu_reader_view(&mut self, ui: &mut Ui) {
        Self::menu_button(ui, "View", |ui| {
            let is_list = self.desktop.comics.runtime.data.home.list_view;
            if menu_custom_item(ui, "Grid view", 222., !is_list, |p, c, _, fg| {
                draw_grid_icon(p, c, fg);
            })
            .clicked()
            {
                self.desktop.comics.runtime.data.home.list_view = false;
                self.save_library();
                ui.close();
            }
            if menu_custom_item(ui, "List view", 222., is_list, |p, c, _, fg| {
                draw_list_icon(p, c, fg);
            })
            .clicked()
            {
                self.desktop.comics.runtime.data.home.list_view = true;
                self.save_library();
                ui.close();
            }
            ui.separator();
            style::option(ui, &mut self.desktop.pages, "Left panel", Icon::Left);
            style::option(ui, &mut self.desktop.settings, "Right panel", Icon::Right);
            if !self.desktop.shelf {
                let mut zen = self.desktop.zen;
                style::option(ui, &mut zen, "Zen mode (Z)", Icon::Focus);
                if zen != self.desktop.zen {
                    self.toggle_zen(ui.ctx());
                    ui.close();
                }
            }
            if desktop::item(ui, Icon::Max, "Fullscreen", 222., self.fullscreen, false).clicked() {
                self.do_action(ui.ctx(), Action::Fullscreen);
                ui.close();
            }
            ui.separator();
            style::submenu(ui, "Sidebar tab", Icon::Book, |ui| {
                for (i, label) in [(0, "Browse"), (1, "Lists"), (2, "Series")] {
                    let active = self.desktop.comics.runtime.sidebar_tab == i;
                    if desktop::item(ui, Icon::Book, label, 180., active, false).clicked() {
                        self.desktop.comics.runtime.sidebar_tab = i;
                        self.desktop.pages = true;
                        self.desktop.reader_history = false;
                        ui.close();
                    }
                }
            });
            style::submenu(ui, "Homepage sections", Icon::Sliders, |ui| {
                let mut changed = false;
                for (i, label) in [
                    (0, "Continue reading"),
                    (1, "Recently added"),
                    (2, "My collections"),
                    (3, "Updated series"),
                ] {
                    let mut on = !self.desktop.comics.runtime.data.home.disabled[i];
                    style::option(ui, &mut on, label, Icon::Check);
                    if on == self.desktop.comics.runtime.data.home.disabled[i] {
                        self.desktop.comics.runtime.data.home.disabled[i] = !on;
                        changed = true;
                    }
                }
                ui.separator();
                if desktop::item(ui, Icon::Undo, "Restore layout", 222., false, false).clicked() {
                    self.desktop.comics.runtime.data.home.disabled = [false; 4];
                    self.desktop.comics.runtime.data.home.size = 156;
                    self.desktop.comics.runtime.data.home.list_view = false;
                    changed = true;
                    ui.close();
                }
                if changed {
                    self.save_library();
                }
            });
        });
    }
    pub(super) fn menu_reader(&mut self, ui: &mut Ui) {
        Self::menu_button(ui, "Reader", |ui| {
            for (i, name) in MODES.iter().enumerate() {
                if desktop::item(
                    ui,
                    icons::Icon::Book,
                    name,
                    222.,
                    self.prefs.read_mode == i,
                    false,
                )
                .clicked()
                {
                    self.prefs.read_mode = i;
                    ui.close();
                }
            }
            style::option(
                ui,
                &mut self.prefs.rtl,
                "Right to left",
                icons::Icon::Monitor,
            );
            if self.desktop.reader && !self.desktop.shelf {
                ui.separator();
                style::option(
                    ui,
                    &mut self.desktop.pages,
                    "Show chapters",
                    icons::Icon::Monitor,
                );
                style::option(
                    ui,
                    &mut self.desktop.settings,
                    "Reading settings",
                    icons::Icon::Monitor,
                );
                if self.fit_button(ui, 222.) {
                    ui.close();
                }
                ui.horizontal(|ui| {
                    let mut page = self.sequence_index() + 1;
                    ui.label("Go to page");
                    if ui
                        .add(egui::DragValue::new(&mut page).range(1..=self.sequence_len().max(1)))
                        .changed()
                    {
                        self.jump_sequence(page - 1);
                    }
                });
                if let Some(path) = self
                    .doc()
                    .filter(|d| d.kind != doc::DocKind::Image)
                    .map(|d| d.path.clone())
                {
                    if ui.button("Use page as series cover").clicked() {
                        if let Some(folder) = self.desktop.comics.series_key(&path) {
                            self.set_cover(path.clone(), self.cur_page, folder);
                        }
                        ui.close();
                    }
                    if ui.button("Use page as thumbnail").clicked() {
                        self.set_thumbnail(path, self.cur_page);
                        ui.close();
                    }
                }
                let key = self.key();
                let marked = self.desktop.bookmarks.contains(&key);
                if desktop::item(
                    ui,
                    icons::Icon::Star,
                    if marked {
                        "Remove bookmark"
                    } else {
                        "Bookmark page"
                    },
                    222.,
                    false,
                    false,
                )
                .clicked()
                {
                    if marked {
                        self.desktop.bookmarks.retain(|&k| k != key)
                    } else {
                        self.desktop.bookmarks.push(key)
                    }
                    ui.close();
                }
                style::submenu(ui, "Session bookmarks", icons::Icon::Star, |ui| {
                    if self.desktop.bookmarks.is_empty() {
                        ui.weak("No bookmarks yet");
                    }
                    for (d, p) in self.desktop.bookmarks.clone() {
                        if desktop::item(
                            ui,
                            icons::Icon::Star,
                            &format!(
                                "{} · {}",
                                truncate_file_name(&self.docs[d].label, 24),
                                p + 1
                            ),
                            222.,
                            false,
                            false,
                        )
                        .clicked()
                        {
                            self.goto(d, p);
                            ui.close();
                        }
                    }
                });
            }
            ui.separator();
            self.preference_link(ui, 4, "Reader preferences…");
        });
    }
}
#[test]
fn cover_has_its_own_spread() {
    assert_eq!(
        (0..6).map(|i| spread(i, true)).collect::<Vec<_>>(),
        [0, 1, 1, 3, 3, 5]
    );
    assert_eq!(
        (0..6).map(|i| spread(i, false)).collect::<Vec<_>>(),
        [0, 0, 2, 2, 4, 4]
    );
}

// Store page numbers only for archives. Do not include this history in exported settings.
impl Lumo {
    fn archive_id(&self) -> Option<String> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let d = self.doc()?;
        if d.kind != doc::DocKind::Album {
            return None;
        }
        let mut hasher = DefaultHasher::new();
        d.path
            .canonicalize()
            .unwrap_or_else(|_| d.path.clone())
            .hash(&mut hasher);
        Some(format!("{:016x}", hasher.finish()))
    }
    pub(super) fn remember_page(&mut self) {
        self.capture_progress();
        if !self.prefs.resume || !self.desktop.reader || self.desktop.shelf {
            return;
        }
        let (Some(id), Some(config)) = (self.archive_id(), Self::config_path()) else {
            return;
        };
        let path = config.with_extension("progress");
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        let mut lines = format!("{id} {}\n", self.cur_page);
        for row in old.lines().filter(|s| !s.starts_with(&id)).take(99) {
            lines.push_str(row);
            lines.push('\n');
        }
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, lines);
    }
    pub(super) fn resume_page(&mut self) {
        if self.desktop.reader && !self.desktop.shelf && self.restore_series() {
            return;
        }
        if !self.prefs.resume || !self.desktop.reader || self.desktop.shelf {
            return;
        }
        let (Some(id), Some(config)) = (self.archive_id(), Self::config_path()) else {
            return;
        };
        let Ok(text) = std::fs::read_to_string(config.with_extension("progress")) else {
            return;
        };
        if let Some(page) = text
            .lines()
            .filter_map(|r| r.split_once(' '))
            .find(|(k, _)| *k == id)
            .and_then(|(_, p)| p.parse::<usize>().ok())
            .filter(|&p| p < self.pages())
        {
            self.goto(self.cur_doc, page);
        }
    }
}

#[test]
fn fit_modes_preserve_page_proportions() {
    let portrait = Vec2::new(400., 800.);
    assert_eq!(fit_size(portrait, 600., 600., 0), Vec2::new(600., 1200.));
    assert_eq!(fit_size(portrait, 600., 600., 1), Vec2::new(300., 600.));
    assert_eq!(fit_size(portrait, 600., 600., 2), Vec2::new(300., 600.));
    assert_eq!(
        fit_size(Vec2::new(800., 400.), 600., 600., 2),
        Vec2::new(600., 300.)
    );
}

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Library {
    pub(super) loaded: bool,
    runtime: series::Runtime,
    tag: String,
    list: String,
    type_filter: Option<usize>,
    rating_filter: Option<usize>,
    removed: BTreeSet<PathBuf>,
    hidden: BTreeSet<PathBuf>,
    show_hidden: bool,
    folders: BTreeSet<PathBuf>,
    oneshot_folders: BTreeSet<PathBuf>,
    pending_roots: BTreeSet<PathBuf>,
    files: BTreeSet<PathBuf>,
    stars: BTreeSet<PathBuf>,
    selected: Option<PathBuf>,
    pub(super) paths: Vec<PathBuf>,
    known: HashSet<PathBuf>,
    groups: BTreeMap<PathBuf, Vec<usize>>,
}
fn volume_dir(path: &Path) -> Option<&str> {
    let dir = path.parent()?.file_name()?.to_str()?;
    let n = dir.trim_start_matches(|c: char| !c.is_ascii_digit());
    let prefix = dir[..dir.len() - n.len()]
        .trim_end_matches([' ', '.', '-', '_'])
        .to_ascii_lowercase();
    (!n.is_empty()
        && n.bytes().all(|c| c.is_ascii_digit())
        && matches!(prefix.as_str(), "v" | "vol" | "volume"))
    .then_some(n)
}
fn series_folder(path: &Path) -> Option<&Path> {
    let dir = path.parent()?;
    if volume_dir(path).is_some() {
        dir.parent()
            .filter(|p| p.file_name().is_some())
            .or(Some(dir))
    } else {
        Some(dir)
    }
}
fn series_name(p: &Path) -> &str {
    if comic(p) && !p.is_dir() {
        p.file_stem().and_then(|s| s.to_str())
    } else {
        p.file_name().and_then(|s| s.to_str())
    }
    .unwrap_or("Comics")
}
fn comic(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(
            e.to_ascii_lowercase().as_str(),
            "cbz" | "cbr" | "zip" | "rar" | "epub" | "pdf"
        )
    })
}
fn comics_in(dir: &Path) -> Vec<PathBuf> {
    let mut pending = vec![dir.to_owned()];
    let mut found = Vec::new();
    while let Some(folder) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        for e in entries.flatten() {
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() {
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    if e.metadata()
                        .map_or(true, |m| m.file_attributes() & 0x400 != 0)
                    {
                        continue;
                    }
                }
                pending.push(e.path());
            } else if kind.is_file() && comic(&e.path()) {
                found.push(e.path());
            }
        }
    }
    found
}
impl Library {
    pub(super) fn in_series(&self) -> bool {
        self.selected.is_some()
    }
    pub(super) fn advanced_count(&self) -> usize {
        self.runtime.advanced.active_count()
    }
    pub(super) fn advanced_open(&self) -> bool {
        self.runtime.advanced_open
    }
    pub(super) fn toggle_advanced(&mut self) {
        self.runtime.advanced_open = !self.runtime.advanced_open;
        if self.runtime.advanced_open {
            self.runtime.adv_focus = true;
        }
    }
    pub(super) fn close_modal(&mut self) -> bool {
        let rt = &mut self.runtime;
        if rt.editing_tags.take().is_some()
            || rt.editing_collections.take().is_some()
            || rt.adding_to_collection.take().is_some()
            || std::mem::take(&mut rt.creating_collection)
            || std::mem::take(&mut rt.advanced_open)
            || std::mem::take(&mut rt.managing_folders)
        {
            rt.new_collection.clear();
            rt.add_series_query.clear();
            rt.add_series_status = 0;
            true
        } else {
            false
        }
    }
    pub(super) fn is_hidden(&self, path: &Path) -> bool {
        self.hidden.iter().any(|h| path.starts_with(h))
    }
    pub(super) fn parent_root(&self, folder: &Path) -> Option<PathBuf> {
        self.folders
            .iter()
            .filter(|root| folder != root.as_path() && folder.starts_with(root))
            .max_by_key(|root| root.components().count())
            .cloned()
    }
    pub(super) fn is_oneshot_root(&self, root: &Path) -> bool {
        self.oneshot_folders.contains(root)
    }
    pub(super) fn series_key(&self, path: &Path) -> Option<PathBuf> {
        if let Some(root) = self
            .folders
            .iter()
            .filter(|r| path.starts_with(r))
            .max_by_key(|r| r.components().count())
            && self.oneshot_folders.contains(root)
        {
            return Some(path.to_owned());
        }
        series_folder(path).map(Path::to_owned)
    }
    pub(super) fn can_split_oneshot(&self, folder: &Path) -> Option<PathBuf> {
        if comic(folder) && !folder.is_dir() {
            return None;
        }
        if let Some(root) = self.parent_root(folder) {
            return (!self.oneshot_folders.contains(&root)).then_some(root);
        }
        if self.folders.contains(folder)
            && !self.oneshot_folders.contains(folder)
            && self.groups.get(folder).is_some_and(|g| g.len() > 1)
        {
            return Some(folder.to_owned());
        }
        None
    }
    pub(super) fn set_oneshot_mode(&mut self, root: PathBuf, oneshot: bool) {
        if oneshot {
            self.oneshot_folders.insert(root);
        } else {
            self.oneshot_folders.remove(&root);
        }
        self.rebuild_groups();
    }
    pub(super) fn remove_root(&mut self, root: &Path) {
        self.folders.remove(root);
        self.oneshot_folders.remove(root);
        self.hidden.remove(root);
        self.pending_roots.remove(root);
        self.rebuild_groups();
    }
    pub(super) fn rebuild_groups(&mut self) {
        let old = std::mem::take(&mut self.paths);
        self.known.clear();
        self.groups.clear();
        for p in old {
            if !self.folders.iter().any(|r| p.starts_with(r)) && !self.files.contains(&p) {
                continue;
            }
            self.index(p);
        }
        if self
            .selected
            .as_deref()
            .is_some_and(|s| !self.groups.contains_key(s))
        {
            self.selected = None;
        }
        let _ = self.record_arrivals();
        let _ = self.repair_progress();
    }
    pub(super) fn filtered_series(&self, hidden_only: bool) -> Vec<PathBuf> {
        let mut v: Vec<_> = self
            .groups
            .keys()
            .filter(|p| {
                let h = self.is_hidden(p);
                if hidden_only {
                    self.show_hidden && h
                } else {
                    !h
                }
            })
            .cloned()
            .collect();
        v.sort_by(|a, b| nat_cmp(series_name(a), series_name(b)));
        v
    }
    pub(super) fn searchable_series(&self) -> Vec<PathBuf> {
        let mut v: Vec<_> = self
            .groups
            .keys()
            .filter(|p| self.show_hidden || !self.is_hidden(p))
            .cloned()
            .collect();
        v.sort_by(|a, b| nat_cmp(series_name(a), series_name(b)));
        v
    }
    fn remove_series(&mut self, folder: &Path) {
        self.list.clear();
        self.removed.insert(folder.to_owned());
        self.hidden.remove(folder);
        self.groups.remove(folder);
        self.runtime.data.home.activity.remove(folder);
        self.stars.remove(folder);
        self.folders.remove(folder);
        self.oneshot_folders.remove(folder);
        let folders = &self.folders;
        let oneshots = &self.oneshot_folders;
        let matches_folder = |p: &PathBuf| {
            let key = if let Some(root) = folders
                .iter()
                .filter(|r| p.starts_with(r))
                .max_by_key(|r| r.components().count())
                && oneshots.contains(root)
            {
                Some(p.as_path())
            } else {
                series_folder(p)
            };
            key == Some(folder)
        };
        self.files.retain(|p| !matches_folder(p));
        self.known.retain(|p| !matches_folder(p));
    }
    fn index(&mut self, path: PathBuf) {
        let Some(folder) = self.series_key(&path) else {
            return;
        };
        if self.removed.contains(&folder) {
            return;
        }
        if !self.known.insert(path.clone()) {
            return;
        }
        if folder == path {
            self.runtime
                .data
                .series
                .entry(folder.clone())
                .or_insert_with(|| {
                    let mut b = series::Book::default();
                    b.media_type = 3;
                    b
                });
        }
        let group = self.groups.entry(folder).or_default();
        let pos = group.partition_point(|&i| {
            nat_cmp(&self.paths[i].to_string_lossy(), &path.to_string_lossy()).is_lt()
        });
        group.insert(pos, self.paths.len());
        self.paths.push(path);
    }
    fn chapters(&self, folder: &Path) -> Vec<usize> {
        self.groups.get(folder).cloned().unwrap_or_default()
    }
    #[cfg(test)]
    fn series(&self) -> Vec<PathBuf> {
        self.filtered_series(false)
    }
    #[cfg(test)]
    fn refresh(&mut self) {
        let mut paths: Vec<_> = self.folders.iter().flat_map(|p| comics_in(p)).collect();
        paths.extend(self.files.iter().filter(|p| p.is_file()).cloned());
        for p in paths {
            self.index(p);
        }
    }
    fn serialize(&self) -> String {
        let mut out = String::new();
        for (tag, set) in [
            ("folder", &self.folders),
            ("file", &self.files),
            ("star", &self.stars),
            ("removed", &self.removed),
            ("hidden", &self.hidden),
            ("oneshot", &self.oneshot_folders),
        ] {
            for p in set {
                out.push_str(tag);
                out.push('\t');
                out.push_str(&p.to_string_lossy());
                out.push('\0');
            }
        }
        if let Ok(json) = serde_json::to_string(&self.runtime.data) {
            out.push_str("reading\t");
            out.push_str(&json);
            out.push('\0');
        }
        out
    }
    fn parse(&mut self, data: &str) {
        for record in data.split('\0') {
            if let Some((tag, p)) = record.split_once('\t') {
                let set = match tag {
                    "reading" => {
                        if let Ok(data) = serde_json::from_str(p) {
                            self.runtime.data = data;
                            self.repair_progress();
                        }
                        continue;
                    }
                    "folder" => &mut self.folders,
                    "file" => &mut self.files,
                    "removed" => &mut self.removed,
                    "hidden" => &mut self.hidden,
                    "oneshot" => &mut self.oneshot_folders,
                    "star" => &mut self.stars,
                    _ => continue,
                };
                set.insert(PathBuf::from(p));
            }
        }
    }
}
#[test]
fn library_restores_series_and_favorites() {
    let mut a = Library::default();
    a.folders.insert("My Manga/春".into());
    a.stars = a.folders.clone();
    a.files.insert("Other/a.cbz".into());
    let mut b = Library::default();
    b.parse(&a.serialize());
    assert_eq!(a.serialize(), b.serialize());
    for p in [
        "My Manga/春/c10.cbz",
        "Other/a.cbz",
        "My Manga/春/c2.cbz",
        "My Manga/春/c2.cbz",
    ] {
        b.index(p.into());
    }
    assert_eq!(b.series().len(), 2);
    assert_eq!(b.chapters(Path::new("My Manga/春")), vec![2, 0]);
}

fn reader_section(ui: &mut Ui, label: &str, body: impl FnOnce(&mut Ui)) {
    desktop::section(ui, label, true, |ui| {
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(6, 1))
            .show(ui, body);
    });
}
fn reader_toggle(ui: &mut Ui, value: &mut bool, label: &str) {
    let (r, mut response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 23.), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *value, label)
    });
    let style = ui.style().interact(&response);
    let track = Rect::from_center_size(r.right_center() - Vec2::new(17., 0.), Vec2::new(32., 18.));
    ui.painter().text(
        r.left_center(),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(
            ((r.width() - 40.) / (label.len() as f32 * 0.51)).clamp(10., 13.),
        ),
        style.fg_stroke.color,
    );
    ui.painter().rect_filled(
        track,
        9.,
        if *value {
            desktop::accent(ui)
        } else {
            style.bg_fill
        },
    );
    ui.painter()
        .rect_stroke(track, 9., style.bg_stroke, egui::StrokeKind::Inside);
    let t = ui.ctx().animate_bool(response.id, *value);
    ui.painter().circle_filled(
        track.center() + Vec2::new(14. * t - 7., 0.),
        6.,
        if *value {
            ui.visuals().panel_fill
        } else {
            style.fg_stroke.color
        },
    );
}

#[test]
fn parent_scan_groups_chapters_without_container_or_duplicates() {
    let root = std::env::temp_dir().join(format!(
        "lumo-scan-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    for path in ["A/c10.cbz", "A/c2.cbz", "more/B/c1.CBZ", "empty/cover.jpg"] {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, []).unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&root, root.join("A/loop")).unwrap();
    let mut lib = Library::default();
    lib.folders.insert(root.clone());
    lib.folders.insert(root.join("A"));
    lib.refresh();
    lib.refresh();
    assert_eq!(lib.series(), vec![root.join("A"), root.join("more/B")]);
    assert_eq!(lib.paths.len(), 3);
    assert_eq!(
        lib.paths[lib.chapters(&root.join("A"))[0]],
        root.join("A/c2.cbz")
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn numbered_volumes_share_series() {
    let mut lib = Library::default();
    lib.index("Book/Vol. 2/c10.cbz".into());
    lib.index("Book/Vol. 1/c1.cbz".into());
    assert_eq!(lib.chapters(Path::new("Book")), vec![1, 0]);
}

fn mode_choices(ui: &mut Ui, value: &mut usize, fit: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.;
        let w = (ui.available_width() - 4.) / 3.;
        for (j, (icon, name)) in if fit {
            [
                (Icon::Width, "Fit width"),
                (Icon::Width, "Fit height"),
                (Icon::Fit, "Fit both"),
            ]
        } else {
            [
                (Icon::Width, "Continuous"),
                (Icon::File, "Single"),
                (Icon::Book, "Double"),
            ]
        }
        .into_iter()
        .enumerate()
        {
            let (r, res) = ui.allocate_exact_size(Vec2::new(w, 50.), Sense::click());
            let active = *value == j;
            if res.hovered() || active {
                ui.painter().rect_filled(
                    r,
                    5.,
                    ui.style().interact_selectable(&res, active).weak_bg_fill,
                );
            }
            let c = if active {
                desktop::accent(ui)
            } else {
                ui.visuals().text_color()
            };
            let center = r.center() - Vec2::new(0., 9.);
            let stroke = egui::Stroke::new(1.6, c);
            if !fit && j == 0 {
                for sign in [-1., 1.] {
                    let v = |x, y: f32| center + Vec2::new(x, y * sign);
                    ui.painter().add(egui::Shape::line(
                        vec![v(-6., 8.), v(-6., 2.), v(6., 2.), v(6., 8.)],
                        stroke,
                    ));
                }
            } else if fit && j == 1 {
                ui.painter().line_segment(
                    [center - Vec2::new(0., 7.), center + Vec2::new(0., 7.)],
                    stroke,
                );
                for sign in [-1., 1.] {
                    let tip = center + Vec2::new(0., 7. * sign);
                    ui.painter().add(egui::Shape::line(
                        vec![
                            tip + Vec2::new(-4., -4. * sign),
                            tip,
                            tip + Vec2::new(4., -4. * sign),
                        ],
                        stroke,
                    ));
                }
            } else {
                desktop::glyph(ui, center, icon, 16., c);
            }
            ui.painter().text(
                r.center() + Vec2::new(0., 11.),
                Align2::CENTER_CENTER,
                name,
                egui::FontId::proportional((w / 6.).clamp(8., 11.)),
                c,
            );
            if res
                .on_hover_text(if fit { FITS[j] } else { MODES[j] })
                .clicked()
            {
                *value = j;
            }
        }
    });
}

#[test]
fn removal_survives_parent_rescan() {
    let mut lib = Library::default();
    let p = PathBuf::from("Shelf/Book/01.cbz");
    lib.index(p.clone());
    lib.remove_series(Path::new("Shelf/Book"));
    let mut next = Library::default();
    next.parse(&lib.serialize());
    next.index(p);
    assert!(next.series().is_empty());
}

#[test]
fn hidden_series_and_folders_persist_and_filter() {
    let mut lib = Library::default();
    lib.folders.insert("Manga/Private".into());
    lib.index("Manga/Public/01.cbz".into());
    lib.index("Manga/Private/Alpha/01.cbz".into());
    lib.index("Manga/Private/Beta/01.cbz".into());
    lib.index("Manga/PrivateExtra/01.cbz".into());
    lib.runtime.data.last = Some("Manga/Private/Alpha/01.cbz".into());
    lib.runtime.data.history = vec![
        "Manga/Private/Alpha/01.cbz".into(),
        "Manga/Public/01.cbz".into(),
    ];

    lib.hidden.insert("Manga/Private".into());
    assert!(lib.is_hidden(Path::new("Manga/Private/Alpha")));
    assert!(lib.is_hidden(Path::new("Manga/Private/Beta")));
    assert!(!lib.is_hidden(Path::new("Manga/PrivateExtra")));
    assert!(!lib.is_hidden(Path::new("Manga/Public")));
    assert_eq!(
        lib.parent_root(Path::new("Manga/Private/Alpha")),
        Some(PathBuf::from("Manga/Private"))
    );
    assert_eq!(lib.parent_root(Path::new("Manga/Private")), None);

    // Normal series list omits hidden folder members but keeps similar-prefix sibling
    let visible = lib.filtered_series(false);
    assert_eq!(
        visible,
        vec![
            PathBuf::from("Manga/PrivateExtra"),
            PathBuf::from("Manga/Public"),
        ]
    );
    // Continue reading skips hidden series and falls back to visible history
    assert_eq!(lib.last_folder(), Some(PathBuf::from("Manga/Public")));

    // Hidden list is empty unless show_hidden is enabled for the session
    assert!(lib.filtered_series(true).is_empty());
    lib.show_hidden = true;
    assert_eq!(
        lib.filtered_series(true),
        vec![
            PathBuf::from("Manga/Private/Alpha"),
            PathBuf::from("Manga/Private/Beta"),
        ]
    );

    // Persistence keeps hidden paths but always restarts with show_hidden = false
    let mut restored = Library::default();
    restored.parse(&lib.serialize());
    assert!(!restored.show_hidden);
    assert!(restored.hidden.contains(Path::new("Manga/Private")));
    restored.index("Manga/Private/Gamma/01.cbz".into());
    assert!(restored.is_hidden(Path::new("Manga/Private/Gamma")));
}

#[test]
fn searchable_series_respects_show_hidden() {
    let mut lib = Library::default();
    for file in [
        "Manga/Public/01.cbz",
        "Manga/Secret/01.cbz",
        "Manga/Private/Alpha/01.cbz",
    ] {
        lib.index(file.into());
    }
    lib.hidden.insert(PathBuf::from("Manga/Secret"));
    lib.hidden.insert(PathBuf::from("Manga/Private"));

    assert!(!lib.show_hidden);
    assert_eq!(lib.searchable_series(), vec![PathBuf::from("Manga/Public")]);

    lib.show_hidden = true;
    assert_eq!(
        lib.searchable_series(),
        vec![
            PathBuf::from("Manga/Private/Alpha"),
            PathBuf::from("Manga/Public"),
            PathBuf::from("Manga/Secret"),
        ]
    );
}
