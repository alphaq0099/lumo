use super::*;
use egui::Ui;
use icons::Icon;

pub(super) fn submenu(ui: &mut Ui, label: &str, icon: Icon, body: impl FnOnce(&mut Ui)) {
    let r = desktop::item(ui, icon, label, 222., false, false);
    let center = r.rect.right_center() - Vec2::new(14., 0.);
    icons::paint(
        ui.painter(),
        Rect::from_center_size(center, Vec2::splat(13.)),
        Icon::Next,
        ui.visuals().weak_text_color(),
    );
    egui::containers::menu::SubMenu::new().show(ui, &r, |ui| {
        ui.set_width(222.);
        ui.spacing_mut().item_spacing.y = 2.;
        body(ui);
    });
}
pub(super) fn option(ui: &mut Ui, on: &mut bool, name: &str, icon: Icon) {
    if desktop::item(
        ui,
        if *on { Icon::Check } else { icon },
        name,
        222.,
        *on,
        false,
    )
    .clicked()
    {
        *on = !*on;
    }
}
pub(super) fn link(ui: &mut Ui, label: &str, url: &str, icon: Icon) {
    if desktop::item(ui, icon, label, 222., false, false).clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        ui.close();
    }
}
pub(super) fn theme(ctx: &egui::Context, p: &preferences::Settings) {
    ctx.set_theme(match p.theme {
        1 => egui::ThemePreference::Light,
        2 => egui::ThemePreference::System,
        _ => egui::ThemePreference::Dark,
    });
    ctx.set_zoom_factor(p.ui_scale / 100.);
    for mode in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(mode, |s| {
            s.animation_time = p.animation_ms / 1000.;
            s.spacing.scroll.bar_width = 5.;
            s.spacing.scroll.floating = false;
            s.spacing.scroll.foreground_color = false;
            s.spacing.menu_margin = egui::Margin::same(5);
            s.spacing.interact_size.y = 25.;
            for t in [egui::TextStyle::Body, egui::TextStyle::Button] {
                s.text_styles.insert(t, egui::FontId::proportional(13.5));
            }
            let v = &mut s.visuals;
            let dark = v.dark_mode;
            let (panel, window, field, hover, border, fg, weak, base) = if !dark {
                (
                    0xf6f7f9, 0xffffff, 0xedf1f6, 0xe2eaf4, 0xd2dae5, 0x202a38, 0x536379, 0xe7ecf2,
                )
            } else if p.theme == 3 {
                (
                    0x182236, 0x1c2840, 0x263551, 0x314563, 0x354864, 0xe3edff, 0xa5b8d6, 0x121b2c,
                )
            } else if p.theme == 5 {
                (
                    0x142132, 0x202e42, 0x35475e, 0x425c76, 0x50637c, 0xf2f8ff, 0xc3d4e6, 0x111b2a,
                )
            } else if p.theme == 4 {
                (
                    0x101113, 0x151619, 0x222327, 0x313237, 0x33353a, 0xf0f1f4, 0xb1b5bf, 0x08090b,
                )
            } else {
                (
                    0x1e2126, 0x22262d, 0x2e343e, 0x373f4b, 0x3b434f, 0xe0e6ee, 0xaab6c6, 0x171a20,
                )
            };
            let c = Lumo::bg_color;
            let accent = c(if dark { p.accent_color } else { p.light_accent });
            v.panel_fill = if dark && p.theme == 5 {
                c(panel).gamma_multiply(0.77)
            } else {
                c(panel)
            };
            v.window_fill = c(window);
            v.extreme_bg_color = c(base);
            v.hyperlink_color = accent;
            v.weak_text_color = Some(c(weak));
            v.window_stroke = egui::Stroke::new(1., c(border));
            v.selection.bg_fill = c(window).lerp_to_gamma(accent, if dark { 0.19 } else { 0.12 });
            v.selection.stroke = egui::Stroke::new(1., accent);
            v.window_shadow = egui::epaint::Shadow {
                offset: [0, 3],
                blur: 13,
                spread: 0,
                color: Color32::from_black_alpha(40),
            };
            v.popup_shadow = egui::epaint::Shadow {
                offset: [0, 3],
                blur: 10,
                spread: 0,
                color: Color32::from_black_alpha(34),
            };
            for state in [
                &mut v.widgets.inactive,
                &mut v.widgets.active,
                &mut v.widgets.hovered,
                &mut v.widgets.open,
                &mut v.widgets.noninteractive,
            ] {
                state.fg_stroke.color = c(fg);
                state.bg_stroke = egui::Stroke::new(1., c(border));
                state.bg_fill = c(field);
                state.weak_bg_fill = c(field);
                state.corner_radius = egui::CornerRadius::same(5);
                state.expansion = 0.;
            }
            v.widgets.noninteractive.bg_fill = c(panel);
            for state in [
                &mut v.widgets.hovered,
                &mut v.widgets.active,
                &mut v.widgets.open,
            ] {
                let tint = c(hover).lerp_to_gamma(accent, if dark { 0.32 } else { 0.21 });
                state.bg_fill = tint;
                state.weak_bg_fill = tint;
                state.bg_stroke.color = c(border).lerp_to_gamma(accent, 0.65);
            }
            v.widgets.active.bg_stroke.color = accent;
        });
    }
}

// Only interpolate UI colors. Photos and page textures retain their original pixels.
pub(super) struct Fade {
    start: Instant,
    duration: f32,
    from: egui::Visuals,
    to: egui::Visuals,
    light: f32,
}
impl Lumo {
    pub(super) fn light_mix(&self) -> f32 {
        if let Some(f) = &self.fade {
            return f.light + (self.light as u8 as f32 - f.light) * f.amount();
        }
        self.light as u8 as f32
    }
    pub(super) fn configure_theme(&mut self, ctx: &egui::Context, animate: bool) {
        let previous = if self.light {
            egui::Theme::Light
        } else {
            egui::Theme::Dark
        };
        let from = ctx.style_of(previous).visuals.clone();
        let light = self.light_mix();
        theme(ctx, &self.prefs);
        self.light = ctx.theme() == egui::Theme::Light;
        self.fade = if animate && self.prefs.fade_ms > 0. {
            Some(Box::new(Fade {
                start: Instant::now(),
                duration: self.prefs.fade_ms / 1000.,
                from,
                to: ctx.global_style().visuals.clone(),
                light,
            }))
        } else {
            None
        };
        self.animate_theme(ctx);
        ctx.request_repaint();
    }
    pub(super) fn animate_theme(&mut self, ctx: &egui::Context) {
        let Some(f) = self.fade.as_ref() else { return };
        let t = f.amount();
        ctx.global_style_mut(|s| {
            let a = &f.from;
            let b = &f.to;
            let v = &mut s.visuals;
            let mix = |x: Color32, y| x.lerp_to_gamma(y, t);
            v.panel_fill = mix(a.panel_fill, b.panel_fill);
            v.window_fill = mix(a.window_fill, b.window_fill);
            v.extreme_bg_color = mix(a.extreme_bg_color, b.extreme_bg_color);
            v.hyperlink_color = mix(a.hyperlink_color, b.hyperlink_color);
            v.window_stroke.color = mix(a.window_stroke.color, b.window_stroke.color);
            v.weak_text_color = Some(mix(a.weak_text_color(), b.weak_text_color()));
            v.selection.bg_fill = mix(a.selection.bg_fill, b.selection.bg_fill);
            v.selection.stroke.color = mix(a.selection.stroke.color, b.selection.stroke.color);
            for (out, x, y) in [
                (
                    &mut v.widgets.inactive,
                    a.widgets.inactive,
                    b.widgets.inactive,
                ),
                (&mut v.widgets.active, a.widgets.active, b.widgets.active),
                (&mut v.widgets.hovered, a.widgets.hovered, b.widgets.hovered),
                (&mut v.widgets.open, a.widgets.open, b.widgets.open),
                (
                    &mut v.widgets.noninteractive,
                    a.widgets.noninteractive,
                    b.widgets.noninteractive,
                ),
            ] {
                out.bg_fill = mix(x.bg_fill, y.bg_fill);
                out.weak_bg_fill = mix(x.weak_bg_fill, y.weak_bg_fill);
                out.fg_stroke.color = mix(x.fg_stroke.color, y.fg_stroke.color);
                out.bg_stroke.color = mix(x.bg_stroke.color, y.bg_stroke.color);
            }
        });
        if t >= 1. {
            self.fade = None;
        } else {
            ctx.request_repaint();
        }
    }
}
impl Fade {
    fn amount(&self) -> f32 {
        let t = (self.start.elapsed().as_secs_f32() / self.duration).min(1.);
        t * t * (3. - 2. * t)
    }
}
