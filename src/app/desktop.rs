use super::*;
use egui::{RichText, ScrollArea, Sense, Stroke, Ui};
use icons::Icon;
use std::collections::VecDeque;

type PreviewKey = (PageKey, bool);
type PreviewResult = (PreviewKey, Result<ColorImage, String>);

#[derive(Default)]
pub(super) struct Desktop {
    pub(super) library: bool,
    pub(super) strip: bool,
    history: bool,
    pub(super) reader_history: bool,

    switch: Option<(Instant, bool)>,
    pub(super) bookmarks: Vec<PageKey>,
    pub(super) compare: bool,
    pub(super) linked: bool,
    pub(super) recent: Vec<PageKey>,
    favorites: Vec<PageKey>,
    reveal: Option<&'static str>,
    pub(super) resize: Option<(PageKey, u32, u32)>,
    pub(super) histogram: Option<(PageKey, usize, [[u32; 128]; 3])>,
    pub(super) reader: bool,
    pub(super) shelf: bool,
    pub(super) shelf_query: String,
    pub(super) shelf_status: usize,
    pub(super) starred_only: bool,
    pub(super) comics: reader::Library,
    pub(super) viewer_position: Option<PageKey>,
    pub(super) reader_only: std::collections::HashSet<std::path::PathBuf>,
    pub(super) sent_to_image: std::collections::HashSet<std::path::PathBuf>,
    glass: Option<((Option<PageKey>, u32), Tex)>,
    pub(super) zen: bool,
    pub(super) was_fullscreen: bool,
    pub(super) page_pan: Vec2,
    pub(super) pan_key: Option<(PageKey, usize, usize)>,
    pub(super) pages: bool,
    pub(super) settings: bool,
    pub(super) width: f32,
    pub(super) gap: f32,
    pub(super) anchor: Option<PageKey>,
    pub(super) fraction: f32,
    pub(super) previews: VecDeque<(PreviewKey, Result<Tex, String>)>,
    pub(super) pending: Option<mpsc::Receiver<PreviewResult>>,
    last_strip: Option<PageKey>,
}
impl Desktop {
    pub(super) fn new(docs: &[Document]) -> Self {
        let reader = docs.first().is_some_and(|d| d.kind == doc::DocKind::Album);
        Self {
            library: docs.is_empty(),
            strip: docs.len() != 1,
            reader,
            linked: true,
            width: 0.85,
            gap: 4.,
            ..Self::default()
        }
    }
}
fn scaled(n: u32, to: u32, from: u32) -> u32 {
    (n as f64 * to as f64 / from.max(1) as f64)
        .round()
        .clamp(1., 65535.) as u32
}
#[test]
fn resize_keeps_ratio() {
    assert_eq!(scaled(480, 640, 960), 320);
    assert_eq!(scaled(320, 960, 640), 480);
    assert_eq!(scaled(1, 1, 500), 1);
}
fn uv() -> Rect {
    Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.))
}
pub(super) fn heading_font() -> egui::FontFamily {
    egui::FontFamily::Name("desktop-heading".into())
}

pub(super) fn fonts(ctx: &egui::Context) {
    let path = if cfg!(windows) {
        r"C:\Windows\Fonts\segoeui.ttf"
    } else {
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "lucide".into(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../../assets/lucide.ttf"
        ))),
    );
    fonts
        .families
        .insert(icons::family(), vec!["lucide".into()]);
    if let Ok(data) = std::fs::read(path) {
        fonts
            .font_data
            .insert("desktop".into(), Arc::new(egui::FontData::from_owned(data)));
        fonts
            .families
            .get_mut(&egui::FontFamily::Proportional)
            .unwrap()
            .insert(0, "desktop".into());
    }
    let bold_path = if cfg!(windows) {
        r"C:\Windows\Fonts\seguisb.ttf"
    } else {
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
    };
    let mut headings = fonts.families[&egui::FontFamily::Proportional].clone();
    if let Ok(data) = std::fs::read(bold_path) {
        fonts.font_data.insert(
            "desktop-heading".into(),
            Arc::new(egui::FontData::from_owned(data)),
        );
        headings.insert(0, "desktop-heading".into());
    }
    fonts.families.insert(heading_font(), headings);
    ctx.set_fonts(fonts);
    ctx.global_style_mut(|style| {
        style.visuals.weak_text_color = Some(if style.visuals.dark_mode {
            Color32::from_rgb(163, 174, 188)
        } else {
            Color32::from_rgb(82, 90, 102)
        });
        if style.visuals.dark_mode {
            style.visuals.window_fill = Color32::from_rgb(34, 37, 43);
            style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(52, 59, 68);
        }
        style.animation_time = 0.20;
        style.spacing.menu_margin = egui::Margin::same(6);
        style.spacing.button_padding = Vec2::new(8., 5.);
        style.spacing.scroll.bar_width = 5.;
        style.spacing.scroll.floating = false;
        style.spacing.scroll.foreground_color = false;
        style.spacing.scroll.floating_width = 2.;
        style.visuals.menu_corner_radius = egui::CornerRadius::same(8);
        for t in [egui::TextStyle::Button, egui::TextStyle::Body] {
            style
                .text_styles
                .insert(t, egui::FontId::proportional(13.5));
        }
    });
}
pub(super) fn accent(ui: &Ui) -> Color32 {
    ui.visuals().hyperlink_color
}
pub(super) fn glyph(ui: &Ui, center: Pos2, icon: Icon, size: f32, color: Color32) {
    icons::paint(
        ui.painter(),
        Rect::from_center_size(center, Vec2::splat(size)),
        icon,
        color,
    );
}
pub(super) fn tool(ui: &mut Ui, icon: Icon, label: &str, active: bool, size: f32) -> bool {
    let (r, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let style = ui.style().interact_selectable(&response, active);
    if active || response.hovered() {
        ui.painter().rect_filled(r, 6., style.weak_bg_fill);
    }
    glyph(
        ui,
        r.center(),
        icon,
        (size * 0.58).round(),
        if active {
            accent(ui)
        } else {
            style.fg_stroke.color
        },
    );
    response.on_hover_text(label).clicked()
}
pub(super) fn panel_button(ui: &mut Ui, side: usize, label: &str, active: bool) -> bool {
    tool(
        ui,
        [Icon::Left, Icon::Bottom, Icon::Right][side],
        label,
        active,
        30.,
    )
}
pub(super) fn item(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    width: f32,
    active: bool,
    boxed: bool,
) -> egui::Response {
    let (r, response) = ui.allocate_exact_size(Vec2::new(width, 27.), Sense::click());
    let v = ui.style().interact_selectable(&response, active);
    if boxed || active || response.hovered() {
        ui.painter().rect_filled(r, 5., v.weak_bg_fill);
        if boxed {
            ui.painter()
                .rect_stroke(r, 5., v.bg_stroke, egui::StrokeKind::Inside);
        }
    }
    let color = if active {
        accent(ui)
    } else {
        v.fg_stroke.color
    };
    let center = r.left_center();
    glyph(
        ui,
        center + Vec2::new(16., 0.),
        icon,
        15.,
        if !boxed && !active && !response.hovered() {
            ui.visuals().weak_text_color()
        } else {
            color
        },
    );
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
const GUTTER: f32 = 7.;
pub(super) fn section(ui: &mut Ui, title: &str, default: bool, body: impl FnOnce(&mut Ui)) {
    card(ui, |ui| section_body(ui, title, default, body));
}
pub(super) fn card(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    egui::Frame::NONE
        .fill(
            ui.visuals()
                .widgets
                .inactive
                .weak_bg_fill
                .gamma_multiply(0.42),
        )
        .stroke(ui.visuals().window_stroke)
        .corner_radius(8.)
        .inner_margin(5.)
        .show(ui, body);
    ui.add_space(3.);
}
fn section_body(ui: &mut Ui, title: &str, default: bool, body: impl FnOnce(&mut Ui)) {
    ui.push_id(title, |ui| {
        let id = ui.scope_id();
        let mut open = ui.data_mut(|d| d.get_temp::<bool>(id).unwrap_or(default));
        let (r, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 27.), Sense::click());
        let reveal = egui::Id::unique("reveal");
        if ui.data(|d| d.get_temp::<&'static str>(reveal)) == Some(title) {
            open = true;
            ui.data_mut(|d| {
                d.remove::<&'static str>(reveal);
                d.insert_temp(id, true);
            });
            ui.scroll_to_rect(r, Some(egui::Align::Min));
        }
        if response.clicked() {
            open = !open;
            ui.data_mut(|d| d.insert_temp(id, open));
        }
        if response.hovered() {
            ui.painter()
                .rect_filled(r, 4., ui.visuals().widgets.hovered.weak_bg_fill);
        }
        ui.painter().text(
            r.left_center() + Vec2::new(GUTTER, 0.),
            Align2::LEFT_CENTER,
            title,
            egui::FontId::proportional(13.5),
            ui.visuals().strong_text_color(),
        );
        glyph(
            ui,
            r.right_center() - Vec2::new(12., 0.),
            if open { Icon::Down } else { Icon::Next },
            14.,
            ui.visuals().weak_text_color(),
        );
        if open {
            body(ui);
            ui.add_space(3.);
        }
    });
}
fn row(ui: &mut Ui, label: &str, value: &mut i32) {
    ui.push_id(label, |ui| {
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 80.).max(48.);
            let (r, response) =
                ui.allocate_exact_size(Vec2::new(width, 40.), Sense::click_and_drag());
            let y = r.bottom() - 9.;
            let x = r.left() + GUTTER;
            let w = width - GUTTER - 4.;
            if let Some(pos) = response.interact_pointer_pos() {
                *value = (((pos.x - x) / w * 200. - 100.).round() as i32).clamp(-100, 100);
            }
            if response.double_clicked() {
                *value = 0;
            }
            let paint = ui.painter();
            paint.text(
                r.min + Vec2::new(GUTTER, 0.),
                Align2::LEFT_TOP,
                label,
                egui::FontId::proportional(12.5),
                ui.visuals().text_color(),
            );
            let (a, b) = match label {
                "Temperature" => ([80, 142, 252], [244, 161, 49]),
                "Tint" => ([91, 187, 115], [209, 81, 208]),
                "Vibrance" | "Saturation" => ([68, 158, 181], [219, 123, 94]),
                _ => ([52, 58, 66], [52, 58, 66]),
            };
            let track_h = 6.5;
            let track_rect = Rect::from_min_max(
                Pos2::new(x, y - track_h * 0.5),
                Pos2::new(x + w, y + track_h * 0.5),
            );
            let is_gradient = matches!(label, "Temperature" | "Tint" | "Vibrance" | "Saturation");
            if is_gradient {
                let mut track = egui::Mesh::default();
                for (pos, rgb) in [(x, a), (x + w, b)] {
                    for dy in [-track_h * 0.45, track_h * 0.45] {
                        track.colored_vertex(
                            Pos2::new(pos, y + dy),
                            Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                        );
                    }
                }
                track.add_triangle(0, 1, 2);
                track.add_triangle(1, 2, 3);
                paint.add(egui::Shape::mesh(track));
                paint.rect_stroke(
                    track_rect,
                    4.,
                    Stroke::new(1., Color32::from_black_alpha(60)),
                    egui::StrokeKind::Inside,
                );
            } else {
                paint.rect_filled(
                    track_rect,
                    track_h * 0.5,
                    ui.visuals().widgets.inactive.bg_fill,
                );
            }
            let knob_x = x + w * (*value + 100) as f32 / 200.;
            if *value != 0 && !is_gradient {
                let mid = x + w * 0.5;
                let fill_rect = Rect::from_min_max(
                    Pos2::new(mid.min(knob_x), y - track_h * 0.5),
                    Pos2::new(mid.max(knob_x), y + track_h * 0.5),
                );
                paint.rect_filled(fill_rect, track_h * 0.5, accent(ui));
            }
            let handle = Rect::from_center_size(Pos2::new(knob_x, y), Vec2::new(11., 15.));
            let active = response.hovered() || response.dragged();
            paint.rect_filled(handle, 4., ui.visuals().panel_fill);
            paint.rect_stroke(
                handle,
                4.,
                Stroke::new(
                    1.5,
                    if active {
                        accent(ui)
                    } else {
                        ui.visuals().text_color().gamma_multiply(0.85)
                    },
                ),
                egui::StrokeKind::Inside,
            );
            ui.add(egui::DragValue::new(value).range(-100..=100));
            if tool(ui, Icon::RotateL, "Reset value", false, 22.) {
                *value = 0;
            }
        });
    });
}
fn command(ui: &mut Ui, kind: usize, name: &str, boxed: bool) -> bool {
    let icon = match name {
        "Pictures" => Icon::Images,
        "Documents" => Icon::File,
        "Desktop" => Icon::Monitor,
        "Downloads" => Icon::Save,
        "Open folder…" => Icon::AddFolder,
        "Natural" => Icon::Leaf,
        "Warm light" => Icon::Sun,
        "Cool tones" => Icon::Snow,
        "Monochrome" => Icon::Mono,
        "Add to favorites" | "Remove favorite" => Icon::Star,
        _ => [Icon::Image, Icon::Open, Icon::Book][kind],
    };
    let w = if boxed {
        match kind {
            0 => 121.,
            1 => 121.,
            _ => 120.,
        }
    } else {
        ui.available_width()
    };
    item(ui, icon, name, w, false, boxed).clicked()
}
fn close(ui: &mut Ui) -> bool {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        tool(ui, Icon::Close, "Close panel", false, 24.)
    })
    .inner
}
impl Lumo {
    pub(super) fn choose_folder(&mut self) {
        self.browse_folder(rfd::FileDialog::new());
    }
    fn browse_folder(&mut self, dialog: rfd::FileDialog) {
        if let Some(p) = dialog.pick_folder() {
            let mut paths: Vec<_> = std::fs::read_dir(p)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(doc::is_image_ext)
                })
                .collect();
            paths.sort_by(|a, b| nat_cmp(&a.to_string_lossy(), &b.to_string_lossy()));
            if paths.is_empty() {
                self.toast = Some(("No supported images in this folder".into(), Instant::now()));
                return;
            }
            self.open_paths(paths);
            self.desktop.strip = true;
        }
    }
    pub(super) fn reveal_section(&mut self, title: &'static str) {
        self.panel_open = true;
        self.desktop.reveal = Some(title);
    }
    pub(super) fn toggle_reader(&mut self) {
        if self.prefs.animation_ms == 0. {
            self.swap_workspace();
        } else if self.desktop.switch.is_none() {
            self.desktop.switch = Some((Instant::now(), false));
        }
    }
    pub(super) fn workspace_transition(&mut self, ui: &mut Ui) {
        if let Some((start, swapped)) = self.desktop.switch {
            let t = (start.elapsed().as_secs_f32()
                / (self.prefs.animation_ms * 0.001).clamp(0.12, 0.30))
            .min(1.);
            if t >= 0.45 && !swapped {
                self.swap_workspace();
                self.desktop.switch = Some((start, true));
            }
            if t >= 1. {
                self.desktop.switch = None;
                return;
            }
            let k = if t < 0.45 { t / 0.45 } else { (1. - t) / 0.55 };
            let mask = ui
                .visuals()
                .extreme_bg_color
                .gamma_multiply(k * k * (3. - 2. * k) * 0.88);
            ui.ctx()
                .layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::unique("workspace-fade"),
                ))
                .rect_filled(ui.max_rect(), 0., mask);
            ui.ctx().request_repaint();
        }
    }
    pub(super) fn is_reader_only(&self, path: &Path) -> bool {
        self.desktop.reader_only.contains(path)
            || (!self.desktop.sent_to_image.contains(path)
                && reader::is_hidden_chapter(&self.desktop.comics, path))
    }
    pub(super) fn current_is_reader_only(&self) -> bool {
        self.doc().is_some_and(|d| self.is_reader_only(&d.path))
    }
    fn swap_workspace(&mut self) {
        self.remember_page();
        self.leave_layout();
        if self.desktop.reader {
            self.desktop.reader = false;
            self.desktop.shelf = false;
            if let Some((d, p)) = self.desktop.viewer_position.take()
                && d < self.docs.len()
                && !self.is_reader_only(&self.docs[d].path)
            {
                self.goto(d, p);
            }
        } else {
            self.desktop.viewer_position = self
                .doc()
                .filter(|d| !self.is_reader_only(&d.path))
                .map(|_| self.key());
            self.desktop.reader = true;
            self.desktop.shelf = true;
            self.load_library();
            self.desktop.pages = true;
        }
        self.crop_mode = false;
        self.sliding = false;
        if !self.desktop.reader {
            self.desktop.previews.retain(|((_, large), _)| !*large);
        }
    }
    pub(super) fn backdrop(&mut self, ui: &Ui) {
        let rect = ui.max_rect();
        if self.prefs.theme != 5 {
            self.desktop.glass = None;
            ui.painter().rect_filled(rect, 0., ui.visuals().panel_fill);
            return;
        }
        let key = self.key();
        let photo = if self.desktop.reader {
            None
        } else {
            self.cache.get(&key).and_then(|c| c.original.as_ref())
        };
        let stamp = (photo.map(|_| key), self.prefs.accent_color);
        if self.desktop.glass.as_ref().map(|g| g.0) != Some(stamp) {
            use image::GenericImageView;
            let accent = Self::bg_color(stamp.1);
            let source = image::RgbaImage::from_fn(80, 48, |x, y| {
                let glow = if (x < 33 && y < 24) || (x > 60 && y > 24) {
                    accent
                } else if x > 50 && y < 18 {
                    Color32::from_rgb(156, 131, 228)
                } else {
                    Color32::from_rgb(20, 40, 62)
                };
                let color = if let Some(im) = photo {
                    let [r, g, b, _] = im.get_pixel(x * im.width() / 80, y * im.height() / 48).0;
                    glow.lerp_to_gamma(Color32::from_rgb(r, g, b), 0.65)
                } else {
                    glow
                };
                image::Rgba(color.to_array())
            });
            let blurred = image::imageops::blur(&source, 9.);
            let img = ColorImage::from_rgba_unmultiplied([80, 48], blurred.as_raw());
            self.desktop.glass = Some((
                stamp,
                ui.ctx()
                    .load_texture("frost", img, egui::TextureOptions::LINEAR),
            ));
        }
        if let Some((_, tex)) = &self.desktop.glass {
            ui.painter().image(tex.id(), rect, uv(), Color32::WHITE);
        }
    }
    pub(super) fn welcome(&mut self, ui: &mut Ui) {
        let avail = ui.available_rect_before_wrap();
        ui.painter()
            .rect_filled(avail, 0., ui.visuals().extreme_bg_color);
        let logo = self.logo_texture(ui.ctx());
        let compact = avail.height() < 395. || avail.width() < 400.;
        ui.vertical_centered(|ui| {
            let h = avail.height();
            ui.add_space(((h - if compact { 230. } else { 405. }) / 2.).max(0.));
            if h > 200. {
                if let Some(id) = logo {
                    let size = if compact { 64. } else { 136. };
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
                    if ui.visuals().dark_mode {
                        for n in 1..=14 {
                            for j in 0..8 {
                                let d = Vec2::angled(j as f32 * 0.7853982 + n as f32 * 0.3);
                                ui.painter().image(
                                    id,
                                    r.translate(d * n as f32),
                                    uv(),
                                    Color32::from_white_alpha((15 - n) / 3),
                                );
                            }
                        }
                    }
                    ui.painter().image(
                        id,
                        r,
                        uv(),
                        Color32::WHITE.lerp_to_gamma(Color32::BLACK, self.light_mix()),
                    );
                }
                ui.label(
                    RichText::new("lumo")
                        .strong()
                        .size(if compact { 34. } else { 56. }),
                );
                if !compact {
                    ui.label(
                        RichText::new(if self.desktop.reader {
                            "Comic Library & Reader"
                        } else {
                            "Image Viewer & Adjustments"
                        })
                        .size(16.)
                        .weak(),
                    );
                }
                ui.add_space(if compact { 5. } else { 22. });
            }
            Frame::group(ui.style())
                .fill(ui.visuals().panel_fill)
                .inner_margin(16.)
                .corner_radius(10.)
                .show(ui, |ui| {
                    ui.set_max_width((avail.width() - 40.).clamp(110., 400.));
                    ui.label(format!(
                        "{}  ({})",
                        if self.desktop.reader {
                            "Drop a series folder or open a comic"
                        } else {
                            "Drag and drop an image, or open a file"
                        },
                        self.prefs.binding(Action::Open).unwrap_or("Ctrl+O")
                    ));
                    ui.add_space(9.);
                    ui.horizontal_wrapped(|ui| {
                        if self.desktop.reader {
                            ui.add_space(((ui.available_width() - 282.) / 2.).max(0.));
                            if item(ui, Icon::Book, "Open comic", 130., true, true).clicked() {
                                self.pick_comics(true);
                            }
                            if item(ui, Icon::AddFolder, "Add folder", 130., false, true).clicked()
                            {
                                self.add_series();
                            }
                            return;
                        }
                        ui.add_space(((ui.available_width() - 380.) * 0.5).max(0.));
                        if command(ui, 0, "Open image", true) {
                            self.open_dialog();
                        }
                        if command(ui, 1, "Open folder", true) {
                            self.choose_folder();
                        }
                        if command(ui, 2, "Read comic", true) {
                            self.toggle_reader();
                        }
                    });
                    if !compact {
                        ui.add_space(10.);
                        let (r, response) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 96.),
                            Sense::click(),
                        );
                        let p = ui.painter();
                        p.rect_filled(
                            r,
                            6.,
                            if response.hovered() {
                                ui.visuals().widgets.hovered.weak_bg_fill
                            } else {
                                ui.visuals().extreme_bg_color
                            },
                        );
                        p.extend(egui::Shape::dashed_line(
                            &[
                                r.left_top(),
                                r.right_top(),
                                r.right_bottom(),
                                r.left_bottom(),
                                r.left_top(),
                            ],
                            Stroke::new(1., ui.visuals().weak_text_color().gamma_multiply(0.65)),
                            5.,
                            4.,
                        ));
                        let c = r.center() - Vec2::new(0., 12.);
                        let stroke = Stroke::new(1.6, ui.visuals().weak_text_color());
                        if self.desktop.reader {
                            glyph(ui, c, Icon::Book, 32., ui.visuals().weak_text_color());
                        } else {
                            p.rect_stroke(
                                Rect::from_center_size(c, Vec2::new(29., 25.)),
                                4.,
                                stroke,
                                egui::StrokeKind::Inside,
                            );
                            p.circle_stroke(c + Vec2::new(-6., -5.), 2.4, stroke);
                            p.add(egui::Shape::line(
                                vec![
                                    c + Vec2::new(-13., 10.),
                                    c + Vec2::new(-4., 2.),
                                    c + Vec2::new(0., 6.),
                                    c + Vec2::new(7., -2.),
                                    c + Vec2::new(14., 5.),
                                ],
                                stroke,
                            ));
                        }
                        p.text(
                            c + Vec2::new(0., 33.),
                            Align2::CENTER_CENTER,
                            if self.desktop.reader {
                                "CBZ · CBR · ZIP · RAR · EPUB · PDF"
                            } else {
                                "Drop Zone"
                            },
                            egui::FontId::proportional(15.),
                            ui.visuals().weak_text_color(),
                        );
                        if response.clicked() {
                            if self.desktop.reader {
                                self.pick_comics(true);
                            } else {
                                self.open_dialog();
                            }
                        }
                    }
                });
        });
    }
    pub(super) fn library_panel(&mut self, root: &mut Ui, allowed: bool) {
        let reading = self.desktop.reader;
        let want = allowed
            && if reading {
                self.desktop.pages
            } else {
                self.desktop.library
            };
        let mut open = want;
        Panel::left("library")
            .show_separator_line(false)
            .default_size(210.)
            .min_size(150.)
            .max_size(320.)
            .show_collapsible(root, &mut open, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6., 3.);
                ui.horizontal(|ui| {
                    ui.set_min_height(32.);
                    if reading && !self.desktop.shelf {
                        ui.add_space(GUTTER);
                        ui.label(RichText::new("Chapters").family(heading_font()).size(16.));
                    } else {
                        let tab_state = if reading {
                            &mut self.desktop.reader_history
                        } else {
                            &mut self.desktop.history
                        };
                        ui.add_space(GUTTER);
                        egui::Frame::NONE
                            .fill(ui.visuals().faint_bg_color)
                            .stroke(ui.visuals().window_stroke)
                            .corner_radius(7.)
                            .inner_margin(egui::Margin::same(3))
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.x = 2.;
                                let compact = ui.available_width() < 150.;
                                for (history, name, w) in [
                                    (false, "Library", if compact { 56. } else { 66. }),
                                    (true, "History", if compact { 56. } else { 66. }),
                                ] {
                                    if reader::pill_segment(
                                        ui,
                                        None,
                                        name,
                                        w,
                                        22.,
                                        *tab_state == history,
                                    )
                                    .clicked()
                                    {
                                        *tab_state = history;
                                    }
                                }
                            });
                    }
                    if close(ui) {
                        if reading {
                            self.desktop.pages = false
                        } else {
                            self.desktop.library = false
                        }
                    }
                });
                ui.separator();
                if reading {
                    if self.desktop.shelf {
                        if self.desktop.reader_history {
                            self.reader_history(ui);
                        } else {
                            self.shelf_panel(ui);
                        }
                    } else {
                        self.chapter_panel(ui);
                    }
                    return;
                }
                let image_docs: Vec<usize> = (0..self.docs.len())
                    .filter(|&i| !self.is_reader_only(&self.docs[i].path))
                    .collect();
                let recent_docs: Vec<PageKey> = self
                    .desktop
                    .recent
                    .iter()
                    .copied()
                    .filter(|k| k.0 < self.docs.len() && !self.is_reader_only(&self.docs[k.0].path))
                    .collect();
                if !self.desktop.history {
                    ScrollArea::vertical()
                        .id_salt("places")
                        .max_height(if image_docs.is_empty() {
                            ui.available_height()
                        } else {
                            (ui.available_height() - (image_docs.len().min(4) as f32 * 30. + 45.))
                                .max(96.)
                        })
                        .show(ui, |ui| {
                            section(ui, "Folders", true, |ui| {
                                if command(ui, 1, "Open folder…", false) {
                                    self.choose_folder();
                                }
                                if let Some(home) = std::env::var_os(if cfg!(windows) {
                                    "USERPROFILE"
                                } else {
                                    "HOME"
                                }) {
                                    for folder in ["Pictures", "Documents", "Desktop", "Downloads"]
                                    {
                                        if command(ui, 1, folder, false) {
                                            self.browse_folder(
                                                rfd::FileDialog::new()
                                                    .set_directory(Path::new(&home).join(folder)),
                                            );
                                        }
                                    }
                                }
                            });
                            section(ui, "Favorites", false, |ui| {
                                if self.desktop.favorites.is_empty() {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.add_space(GUTTER);
                                        ui.weak("No favorites yet");
                                    });
                                }
                                for key in self.desktop.favorites.clone() {
                                    if key.0 < self.docs.len()
                                        && !self.is_reader_only(&self.docs[key.0].path)
                                    {
                                        self.doc_link(ui, key);
                                    }
                                }
                            });
                        });
                    if !image_docs.is_empty() {
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.add_space(GUTTER);
                            ui.strong("Images");
                            ui.weak(format!("({})", image_docs.len()));
                        });
                    }
                }
                let count = if self.desktop.history {
                    if recent_docs.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(GUTTER);
                            ui.weak("No recently viewed images");
                        });
                    }
                    recent_docs.len()
                } else {
                    image_docs.len()
                };
                // A changing scrollbar must not feed its animated width back into
                // the resizable panel. Each tab also keeps its own scroll offset.
                if count == 0 {
                    return;
                }
                card(ui, |ui| {
                    let bounds = ui.available_rect_before_wrap();
                    ui.set_min_size(bounds.size());
                    let mut list = ui.new_child(egui::UiBuilder::new().max_rect(bounds));
                    list.shrink_clip_rect(bounds);
                    ScrollArea::vertical()
                        .id_salt(("documents", self.desktop.history))
                        .show_rows(&mut list, 27., count, |ui, range| {
                            for j in range {
                                let key = if self.desktop.history {
                                    recent_docs[j]
                                } else {
                                    (image_docs[j], 0)
                                };
                                self.doc_link(ui, key);
                            }
                        });
                });
            });
        if want != open {
            if reading {
                self.desktop.pages = open;
            } else {
                self.desktop.library = open;
            }
        }
    }
    fn doc_link(&mut self, ui: &mut Ui, key: PageKey) {
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 27.), Sense::hover());
        let mut main = r;
        main.max.x -= 28.;
        let mut end = r;
        end.min.x = main.max.x;
        let row = ui
            .interact(main, ui.scope_id().with(("image", key)), Sense::click())
            .on_hover_text(self.docs[key.0].path.display().to_string());
        let active = self.desktop.favorites.contains(&key);
        let star = ui
            .interact(end, ui.scope_id().with(("favorite", key)), Sense::click())
            .on_hover_text(if active {
                "Remove favorite"
            } else {
                "Add to favorites"
            });
        let selected = self.cur_doc == key.0;
        if selected || row.hovered() || star.hovered() {
            ui.painter().rect_filled(
                r,
                5.,
                ui.style()
                    .interact_selectable(if star.hovered() { &star } else { &row }, selected)
                    .weak_bg_fill,
            );
        }
        let c = if selected {
            accent(ui)
        } else {
            ui.visuals().text_color()
        };
        glyph(
            ui,
            r.left_center() + Vec2::new(16., 0.),
            Icon::Image,
            15.,
            c,
        );
        glyph(
            ui,
            end.center(),
            Icon::Star,
            15.,
            if active || star.hovered() {
                accent(ui)
            } else {
                ui.visuals().weak_text_color()
            },
        );
        let name = truncate_file_name(
            &self.docs[key.0].label,
            ((main.width() - 33.) / 7.5).max(5.) as usize,
        );
        ui.painter()
            .with_clip_rect(main.intersect(ui.clip_rect()))
            .text(
                main.left_center() + Vec2::new(31., 0.),
                Align2::LEFT_CENTER,
                name,
                egui::FontId::proportional(13.),
                c,
            );
        if row.clicked() {
            self.goto(key.0, key.1);
        }
        if star.clicked() {
            if active {
                self.desktop.favorites.retain(|k| *k != key);
            } else {
                self.desktop.favorites.push(key);
            }
        }
    }
    fn histogram(&mut self, ui: &mut Ui) {
        use image::GenericImageView;
        let key = self.key();
        let (r, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 94.), Sense::hover());
        let paint = ui.painter();
        paint.rect_filled(r, 6., ui.visuals().window_fill);
        for i in 1..4 {
            paint.vline(
                r.left() + r.width() * i as f32 / 4.,
                r.y_range(),
                ui.visuals().widgets.noninteractive.bg_stroke,
            );
        }
        paint.rect_stroke(r, 6., ui.visuals().window_stroke, egui::StrokeKind::Inside);
        let Some(img) = (!self.current_is_reader_only())
            .then_some(())
            .and_then(|()| {
                self.cache
                    .get(&key)
                    .and_then(|e| e.edited.as_ref().map(|v| &v.1).or(e.original.as_ref()))
            })
        else {
            response.on_hover_text("Open an image to see the RGB histogram");
            return;
        };
        let id = Arc::as_ptr(img) as usize;
        if self.desktop.histogram.as_ref().map(|v| (v.0, v.1)) != Some((key, id)) {
            let mut bins = [[0u32; 128]; 3];
            let w = img.width().min(256);
            let h = img.height().min(192);
            for y in 0..h {
                for x in 0..w {
                    let pixel = img.get_pixel(x * img.width() / w, y * img.height() / h);
                    if pixel[3] != 0 {
                        if self.prefs.luminance {
                            let l = (2126 * pixel[0] as usize
                                + 7152 * pixel[1] as usize
                                + 722 * pixel[2] as usize)
                                / 20000;
                            bins[0][l] += 1;
                        } else {
                            for c in 0..3 {
                                bins[c][pixel[c] as usize / 2] += 1;
                            }
                        }
                    }
                }
            }
            self.desktop.histogram = Some((key, id, bins));
        }
        let bins = &self.desktop.histogram.as_ref().unwrap().2;
        let mut smoothed = [[0.; 128]; 3];
        let mut peak = 1f32;
        for (src, dst) in bins.iter().zip(&mut smoothed) {
            for (i, v) in dst.iter_mut().enumerate() {
                for (j, k) in [1., 6., 15., 20., 15., 6., 1.].iter().enumerate() {
                    *v += src[(i + j).saturating_sub(3).min(127)] as f32 * k;
                }
                peak = peak.max(*v);
            }
        }
        let plot = r.shrink(3.);
        for (data, [red, green, blue]) in smoothed
            .iter()
            .zip(if self.prefs.luminance {
                if ui.visuals().dark_mode {
                    [[206, 210, 218]; 3]
                } else {
                    [[63, 76, 95]; 3]
                }
            } else {
                if ui.visuals().dark_mode {
                    [[231, 100, 87], [103, 198, 129], [80, 157, 251]]
                } else {
                    [[202, 55, 52], [26, 134, 70], [30, 102, 200]]
                }
            })
            .take(if self.prefs.luminance { 1 } else { 3 })
        {
            let mut points = Vec::with_capacity(128);
            let mut fill = egui::Mesh::default();
            for (i, n) in data.iter().enumerate() {
                let x = plot.left() + plot.width() * i as f32 / 127.;
                let point = Pos2::new(
                    x,
                    plot.bottom() - plot.height() * 0.94 * (n / peak).powf(0.8),
                );
                points.push(point);
                fill.colored_vertex(point, Color32::from_rgba_unmultiplied(red, green, blue, 52));
                fill.colored_vertex(
                    Pos2::new(x, plot.bottom()),
                    Color32::from_rgba_unmultiplied(red, green, blue, 26),
                );
                if i > 0 {
                    let a = i as u32 * 2;
                    fill.add_triangle(a - 2, a - 1, a);
                    fill.add_triangle(a, a - 1, a + 1);
                }
            }
            paint.add(egui::Shape::mesh(fill));
            paint.add(egui::Shape::line(
                points,
                Stroke::new(1.2, Color32::from_rgb(red, green, blue)),
            ));
        }
    }
    pub(super) fn studio(&mut self, root: &mut Ui) {
        let reading = self.desktop.reader;
        let want = if reading {
            self.desktop.settings
        } else {
            self.panel_open
        };
        let mut open = want;
        Panel::right("studio")
            .show_separator_line(false)
            .default_size(238.)
            .min_size(208.)
            .max_size(340.)
            .show_collapsible(root, &mut open, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6., 3.);
                ui.horizontal(|ui| {
                    ui.set_min_height(32.);
                    ui.add_space(GUTTER);
                    ui.label(
                        RichText::new(if reading {
                            "Reader settings"
                        } else {
                            "Adjustments"
                        })
                        .family(heading_font())
                        .size(16.)
                        .strong(),
                    );
                    if close(ui) {
                        if reading {
                            self.desktop.settings = false
                        } else {
                            self.panel_open = false
                        }
                    }
                });
                ui.separator();
                if reading {
                    let scroll = &mut ui.spacing_mut().scroll;
                    scroll.floating = false;
                    scroll.bar_width = 4.;
                    scroll.bar_inner_margin = 4.;
                    scroll.bar_outer_margin = 0.;
                    scroll.dormant_background_opacity = 0.;
                    scroll.dormant_handle_opacity = 0.25;
                }
                ScrollArea::vertical().show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.;
                    ui.visuals_mut().disabled_alpha = 0.78;
                    if reading {
                        self.reading_settings(ui);
                        return;
                    }
                    if let Some(title) = self.desktop.reveal.take() {
                        ui.data_mut(|d| d.insert_temp(egui::Id::unique("reveal"), title));
                    }
                    section(ui, "Histogram", true, |ui| self.histogram(ui));
                    ui.separator();
                    section(ui, "Presets", false, |ui| {
                        ui.add_enabled_ui(!self.docs.is_empty(), |ui| {
                            let choices = [
                                ("Natural", Icon::Leaf, [117, 198, 162], 0, 0, 0),
                                ("Warm light", Icon::Sun, [255, 184, 95], 25, 12, 0),
                                ("Cool tones", Icon::Snow, [120, 190, 255], -25, 8, 0),
                                ("Monochrome", Icon::Mono, [180, 185, 199], 0, 0, -100),
                            ];
                            for pair in choices.chunks(2) {
                                ui.horizontal(|ui| {
                                    let width =
                                        (ui.available_width() - ui.spacing().item_spacing.x) * 0.5;
                                    for &(label, icon, [r, g, b], temp, vibrance, sat) in pair {
                                        let preset = Adjust {
                                            tone: [0, 0, temp, 0, vibrance],
                                            saturation: sat,
                                            ..Default::default()
                                        };
                                        let active = self.adjust == preset && ui.is_enabled();
                                        let (rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(width, 36.),
                                            Sense::click(),
                                        );
                                        let color = if ui.visuals().dark_mode {
                                            Color32::from_rgb(r, g, b)
                                        } else {
                                            Color32::from_rgb(r / 2, g / 2, b / 2)
                                        };
                                        let paint = ui.painter();
                                        paint.rect_filled(
                                            rect,
                                            6.,
                                            color.gamma_multiply(if active {
                                                0.18
                                            } else if resp.hovered() {
                                                0.15
                                            } else {
                                                0.075
                                            }),
                                        );
                                        paint.rect_stroke(
                                            rect,
                                            6.,
                                            Stroke::new(
                                                1.,
                                                color.gamma_multiply(if active {
                                                    0.8
                                                } else {
                                                    0.24
                                                }),
                                            ),
                                            egui::StrokeKind::Inside,
                                        );
                                        glyph(
                                            ui,
                                            rect.left_center() + Vec2::new(14., 0.),
                                            icon,
                                            15.,
                                            color,
                                        );
                                        paint.text(
                                            rect.left_center() + Vec2::new(26., 0.),
                                            Align2::LEFT_CENTER,
                                            label,
                                            egui::FontId::proportional(
                                                ((width - 34.) / 6.55).clamp(9., 12.),
                                            ),
                                            ui.visuals().text_color(),
                                        );
                                        if resp.clicked() {
                                            self.adjust = preset;
                                            self.desktop.compare = false;
                                        }
                                    }
                                });
                            }
                        });
                    });

                    ui.separator();
                    ui.scope(|ui| {
                        if self.docs.is_empty() {
                            ui.disable();
                        }
                        section(ui, "Light", true, |ui| {
                            row(ui, "Brightness", &mut self.adjust.brightness);
                            row(ui, "Contrast", &mut self.adjust.contrast);
                            row(ui, "Highlights", &mut self.adjust.tone[0]);
                            row(ui, "Shadows", &mut self.adjust.tone[1]);
                        });
                        ui.separator();
                        section(ui, "Color", true, |ui| {
                            row(ui, "Temperature", &mut self.adjust.tone[2]);
                            row(ui, "Tint", &mut self.adjust.tone[3]);
                            row(ui, "Vibrance", &mut self.adjust.tone[4]);
                            row(ui, "Saturation", &mut self.adjust.saturation);
                            ui.horizontal(|ui| {
                                if item(
                                    ui,
                                    Icon::Check,
                                    "Apply",
                                    ui.available_width() * 0.48,
                                    true,
                                    true,
                                )
                                .clicked()
                                {
                                    self.commit_adjust();
                                }
                                if item(
                                    ui,
                                    Icon::RotateL,
                                    "Reset",
                                    ui.available_width(),
                                    false,
                                    true,
                                )
                                .clicked()
                                {
                                    self.adjust = Adjust::default();
                                }
                            });
                        });
                        ui.separator();
                        section(ui, "Tools", true, |ui| {
                            for pair in [
                                [
                                    (Icon::Crop, "Crop", Action::Crop),
                                    (Icon::RotateR, "Rotate", Action::RotateR),
                                ],
                                [
                                    (Icon::Detail, "Sharpen", Action::Sharpen),
                                    (
                                        Icon::Focus,
                                        if self.desktop.compare {
                                            "Edited"
                                        } else {
                                            "Compare"
                                        },
                                        Action::Compare,
                                    ),
                                ],
                            ] {
                                ui.horizontal(|ui| {
                                    let w =
                                        (ui.available_width() - ui.spacing().item_spacing.x) / 2.;
                                    for (icon, label, a) in pair {
                                        let compare = matches!(a, Action::Compare);
                                        let mut response = item(
                                            ui,
                                            icon,
                                            label,
                                            w,
                                            compare && self.desktop.compare,
                                            true,
                                        );
                                        if compare {
                                            response = response
                                                .on_hover_text("Toggle original and edited image");
                                        }
                                        if response.clicked() {
                                            self.do_action(ui.ctx(), a);
                                        }
                                    }
                                });
                            }
                        });
                        ui.separator();
                        section(ui, "Resize", false, |ui| {
                            let key = self.key();
                            if let Some((w, h)) = self.cache.get(&key).and_then(|e| {
                                e.edited
                                    .as_ref()
                                    .map(|(_, img)| (img.width(), img.height()))
                                    .or(e.dims)
                            }) {
                                let v = self.desktop.resize.get_or_insert((key, w, h));
                                if v.0 != key {
                                    *v = (key, w, h);
                                }
                                let linked = &mut self.desktop.linked;
                                ui.horizontal(|ui| {
                                    let width = ((ui.available_width() - 44.) / 2.).max(44.);
                                    let field = |ui: &mut Ui, name: &str, val: &mut u32| {
                                        ui.vertical(|ui| {
                                            ui.set_width(width);
                                            ui.weak(name);
                                            ui.add_sized(
                                                [width, 26.],
                                                egui::DragValue::new(val)
                                                    .range(1..=65535)
                                                    .suffix(" px"),
                                            )
                                            .changed()
                                        })
                                        .inner
                                    };
                                    if field(ui, "Width", &mut v.1) && *linked {
                                        v.2 = scaled(v.1, h, w);
                                    }
                                    ui.vertical(|ui| {
                                        ui.add_space(18.);
                                        if tool(
                                            ui,
                                            if *linked { Icon::Link } else { Icon::Unlink },
                                            "Keep aspect ratio",
                                            *linked,
                                            27.,
                                        ) {
                                            *linked = !*linked;
                                            if *linked {
                                                v.2 = scaled(v.1, h, w);
                                            }
                                        }
                                    });
                                    if field(ui, "Height", &mut v.2) && *linked {
                                        v.1 = scaled(v.2, w, h);
                                    }
                                });
                                ui.add_space(4.);
                                if item(
                                    ui,
                                    Icon::Max,
                                    "Apply resize",
                                    ui.available_width(),
                                    true,
                                    true,
                                )
                                .clicked()
                                {
                                    let (_, w, h) = *v;
                                    self.push_op(EditOp::Resize { w, h });
                                }
                            } else {
                                ui.horizontal_wrapped(|ui| {
                                    ui.add_space(GUTTER);
                                    ui.weak("Open an image to resize it");
                                });
                            }
                        });
                        ui.separator();
                        if item(
                            ui,
                            Icon::Save,
                            "Save a copy…",
                            ui.available_width(),
                            true,
                            true,
                        )
                        .clicked()
                        {
                            self.save_dialog();
                        }
                    });
                });
            });
        if want != open {
            if reading {
                self.desktop.settings = open;
            } else {
                self.panel_open = open;
            }
        }
    }
    // An album is its own sequence. Individual images follow the explicit selection.
    pub(super) fn sequence_len(&self) -> usize {
        if self.doc().is_some_and(|d| d.kind == doc::DocKind::Image) {
            self.docs.len()
        } else {
            self.pages()
        }
    }
    pub(super) fn sequence_index(&self) -> usize {
        if self.doc().is_some_and(|d| d.kind == doc::DocKind::Image) {
            self.cur_doc
        } else {
            self.cur_page
        }
    }
    pub(super) fn sequence_key(&self, i: usize) -> PageKey {
        if self.doc().is_some_and(|d| d.kind == doc::DocKind::Image) {
            (i, 0)
        } else {
            (self.cur_doc, i)
        }
    }
    pub(super) fn jump_sequence(&mut self, i: usize) {
        let k = self.sequence_key(i);
        self.goto(k.0, k.1);
        self.desktop.anchor = None;
    }
    pub(super) fn desktop_tick(&mut self, ctx: &egui::Context) {
        let k = self.key();
        if !self.desktop.reader
            && self.doc().is_some_and(|d| !self.is_reader_only(&d.path))
            && self.desktop.recent.first() != Some(&k)
        {
            let label = &self.docs[k.0].label;
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("lumo — {label}")));
            self.desktop.recent.retain(|x| *x != k);
            self.desktop.recent.insert(0, k);
            self.desktop.recent.truncate(self.prefs.history_limit);
        }
        if let Some(rx) = &self.desktop.pending {
            match rx.try_recv() {
                Ok((key, img)) => {
                    self.desktop.pending = None;
                    let t =
                        img.map(|i| ctx.load_texture("preview", i, egui::TextureOptions::LINEAR));
                    self.desktop.previews.push_front((key, t));
                    let mut big = 0;
                    let mut small = 0;
                    self.desktop.previews.retain(|((_, large), _)| {
                        if *large {
                            big += 1;
                            big <= self.prefs.reader_cache
                        } else {
                            small += 1;
                            small <= self.prefs.thumbnails
                        }
                    });
                }
                Err(mpsc::TryRecvError::Disconnected) => self.desktop.pending = None,
                _ => {}
            }
        }
    }
    pub(super) fn preview(
        &mut self,
        ctx: &egui::Context,
        k: PageKey,
        large: bool,
    ) -> Option<Result<Tex, String>> {
        let key = (k, large);
        if let Some(i) = self.desktop.previews.iter().position(|v| v.0 == key) {
            let v = self.desktop.previews.remove(i).unwrap();
            let result = v.1.clone();
            self.desktop.previews.push_front(v);
            return Some(result);
        }
        if self.desktop.pending.is_some() {
            return None;
        }
        // Shelf covers have stable catalog indices, independent of open viewer documents.
        let cover = if k.0 >= usize::MAX - 1 {
            self.cover_source(k)
        } else {
            None
        };
        let src = self.docs.get(k.0).and_then(|d| d.pages.get(k.1)).cloned();
        let orig = self.cache.get(&k).and_then(|e| e.original.clone());
        let (tx, rx) = mpsc::channel();
        self.desktop.pending = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(|| {
                if k.0 == usize::MAX - 1
                    && let Some((path, page)) = &cover
                {
                    let doc = doc::expand(path);
                    let src = doc.pages.get(*page).ok_or("No readable pages")?;
                    let first = decode::decode_now(src)
                        .map_err(|e| e.to_string())?
                        .resize_to_fill(156, 164, image::imageops::FilterType::Triangle)
                        .to_rgba8();
                    let mut pair = image::RgbaImage::new(312, 164);
                    image::imageops::replace(&mut pair, &first, 0, 0);
                    if let Some(next) = doc
                        .pages
                        .get(page + 1)
                        .and_then(|src| decode::decode_now(src).ok())
                    {
                        let second = next
                            .resize_to_fill(156, 164, image::imageops::FilterType::Triangle)
                            .to_rgba8();
                        image::imageops::replace(&mut pair, &second, 156, 0);
                        return Ok(egui::ColorImage::from_rgba_unmultiplied(
                            [312, 164],
                            pair.as_raw(),
                        ));
                    }
                    return Ok(egui::ColorImage::from_rgba_unmultiplied(
                        [156, 164],
                        first.as_raw(),
                    ));
                }
                let img = match orig {
                    Some(img) => img,
                    None => {
                        let src = src
                            .or_else(|| {
                                cover.and_then(|(p, page)| {
                                    doc::expand(&p).pages.into_iter().nth(page)
                                })
                            })
                            .ok_or("No readable pages")?;
                        Arc::new(decode::decode_now(&src).map_err(|e| e.to_string())?)
                    }
                };
                let (w, h) = (img.width() as f32, img.height() as f32);
                let scale = if large {
                    (1536. / w).min(4096. / h).min((3000000. / (w * h)).sqrt())
                } else if k.0 == usize::MAX {
                    (300. / w).min(380. / h)
                } else {
                    (180. / w).min(120. / h)
                };
                let scale = scale.min(1.);
                Ok(color_image_for(
                    &img,
                    ((w * scale).round() as u32, (h * scale).round() as u32),
                ))
            })
            .unwrap_or_else(|_| Err("Could not decode page".into()));
            let _ = tx.send((key, result));
            ctx.request_repaint();
        });
        None
    }
    pub(super) fn filmstrip(&mut self, root: &mut Ui) {
        if self.desktop.reader
            || self.current_is_reader_only()
            || self.sequence_len() == 0
            || root.available_height() < 260.
        {
            return;
        }
        let mut open = self.desktop.strip;
        Panel::bottom("filmstrip")
            .exact_size(96.)
            .resizable(false)
            .show_collapsible(root, &mut open, |ui| {
                let len = self.sequence_len();
                let current = self.sequence_index();
                let step = 106.;
                let total = step * len as f32;
                let mut scroll = ScrollArea::horizontal();
                if self.desktop.last_strip != Some(self.key()) {
                    scroll = scroll.horizontal_scroll_offset(
                        (current as f32 * step - ui.available_width() / 2. + step / 2.).max(0.),
                    );
                    self.desktop.last_strip = Some(self.key());
                }
                scroll.show_viewport(ui, |ui, v| {
                    let (bounds, _) = ui.allocate_exact_size(Vec2::new(total, 82.), Sense::hover());
                    for j in (v.left() / step) as usize..len.min((v.right() / step) as usize + 1) {
                        let key = self.sequence_key(j);
                        let rect = Rect::from_min_size(
                            bounds.min + Vec2::new(j as f32 * step, 0.),
                            Vec2::new(100., 80.),
                        );
                        let resp = ui.interact(rect, ui.scope_id().with(j), Sense::click());
                        let fill = if j == current {
                            ui.visuals().selection.bg_fill
                        } else if resp.hovered() {
                            ui.visuals().widgets.hovered.bg_fill
                        } else {
                            ui.visuals().widgets.inactive.bg_fill
                        };
                        ui.painter().rect_filled(
                            rect,
                            6.,
                            if j != current && !resp.hovered() {
                                ui.visuals().widgets.inactive.weak_bg_fill
                            } else {
                                fill
                            },
                        );
                        if j == current {
                            ui.painter().rect_stroke(
                                rect,
                                6.,
                                Stroke::new(1.5, accent(ui)),
                                egui::StrokeKind::Inside,
                            );
                        }
                        if let Some(Ok(t)) = self.preview(ui.ctx(), key, false) {
                            let size = t.size_vec2();
                            let size = size * (91. / size.x).min(54. / size.y);
                            ui.painter().image(
                                t.id(),
                                Rect::from_center_size(rect.center() - Vec2::new(0., 9.), size),
                                uv(),
                                Color32::WHITE,
                            );
                        }
                        let label = if !self.prefs.filenames {
                            String::new()
                        } else if self.docs[key.0].kind == doc::DocKind::Image {
                            truncate_file_name(&self.docs[key.0].label, 13)
                        } else {
                            format!("Page {}", key.1 + 1)
                        };
                        ui.painter().text(
                            rect.center() + Vec2::new(0., 29.),
                            Align2::CENTER_CENTER,
                            label,
                            egui::FontId::proportional(11.),
                            ui.visuals().text_color(),
                        );
                        if resp.clicked() {
                            self.jump_sequence(j);
                            break;
                        }
                    }
                });
            });
    }
    pub(super) fn reading_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.set_min_height(30.);
            ui.spacing_mut().item_spacing.x = 4.;
            let w = ui.available_width();
            let shelf = self.desktop.shelf;
            let detail = self.desktop.comics.in_series();
            if !shelf || detail {
                let label = if shelf { "Library" } else { "Back to manga" };
                if if w > 620. {
                    item(
                        ui,
                        Icon::Back,
                        label,
                        if shelf { 96. } else { 136. },
                        false,
                        false,
                    )
                    .clicked()
                } else {
                    tool(ui, Icon::Back, label, false, 30.)
                } {
                    self.reader_back();
                }
            } else {
                if tool(ui, Icon::Open, "Open comic", false, 30.) {
                    self.pick_comics(true);
                }
                if tool(ui, Icon::AddFolder, "Add folder", false, 30.) {
                    self.add_series();
                }
            }
            if shelf {
                if reader::folder_settings_tool(ui, self.manage_folders_open(), 30.) {
                    self.open_manage_folders();
                }
                if tool(
                    ui,
                    Icon::Refresh,
                    "Rescan folders and reload covers",
                    false,
                    30.,
                ) {
                    self.refresh_library(ui.ctx());
                }
            }
            let left = ui.next_widget_position().x;
            let end = ui.max_rect().right() - 73.;
            let center = ui.max_rect().center().x;
            let width = (if shelf {
                if detail { 316. } else { 446. }
            } else {
                228.0_f32
            })
            .min((end - left).max(0.));
            ui.add_space((center - width / 2. - left).min(end - left - width).max(0.));
            if shelf && width > 145. {
                let sort_w = if !detail && width >= 220. { 150. } else { 0. };
                let box_w = (width - sort_w - 8.).max(110.);
                let adv_count = self.desktop.comics.advanced_count();
                let adv_open = self.desktop.comics.advanced_open();
                let search_id = ui.scope_id().with("toolbar-search-input");
                let has_focus = ui.memory(|m| m.has_focus(search_id));
                let border = if has_focus {
                    Stroke::new(1., accent(ui).gamma_multiply(0.85))
                } else {
                    ui.visuals().window_stroke
                };
                egui::Frame::NONE
                    .fill(ui.visuals().extreme_bg_color)
                    .stroke(border)
                    .corner_radius(7.)
                    .inner_margin(egui::Margin {
                        left: 8,
                        right: if detail { 6 } else { 3 },
                        top: 0,
                        bottom: 0,
                    })
                    .show(ui, |ui| {
                        ui.set_width(box_w);
                        ui.set_height(28.);
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.;
                            let (ic_r, _) =
                                ui.allocate_exact_size(Vec2::splat(16.), Sense::hover());
                            reader::draw_search_icon(
                                ui.painter(),
                                ic_r.center(),
                                if has_focus {
                                    accent(ui)
                                } else {
                                    ui.visuals().weak_text_color()
                                },
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 4.;
                                    if !detail {
                                        let tip = if adv_count > 0 {
                                            format!("Advanced search ({adv_count} active)")
                                        } else {
                                            "Advanced search".into()
                                        };
                                        let (ar, aresp) = ui
                                            .allocate_exact_size(Vec2::splat(22.), Sense::click());
                                        let active = adv_open || adv_count > 0;
                                        if active || aresp.hovered() {
                                            ui.painter().rect_filled(
                                                ar,
                                                5.,
                                                if active {
                                                    accent(ui).gamma_multiply(0.24)
                                                } else {
                                                    ui.visuals().widgets.hovered.weak_bg_fill
                                                },
                                            );
                                        }
                                        glyph(
                                            ui,
                                            ar.center(),
                                            Icon::Sliders,
                                            14.,
                                            if active {
                                                accent(ui)
                                            } else {
                                                ui.visuals().weak_text_color()
                                            },
                                        );
                                        if adv_count > 0 {
                                            ui.painter().circle_filled(
                                                ar.right_top() + Vec2::new(-3., 3.),
                                                3.,
                                                accent(ui),
                                            );
                                        }
                                        if aresp.on_hover_text(tip).clicked() {
                                            self.desktop.comics.toggle_advanced();
                                        }
                                    }
                                    if !self.desktop.shelf_query.is_empty()
                                        && tool(ui, Icon::Close, "Clear search", false, 20.)
                                    {
                                        self.desktop.shelf_query.clear();
                                    }
                                    let input_w = ui.available_width().max(40.);
                                    ui.add_sized(
                                        [input_w, 24.],
                                        egui::TextEdit::singleline(&mut self.desktop.shelf_query)
                                            .id(search_id)
                                            .frame(egui::Frame::NONE)
                                            .hint_text(if detail {
                                                "Find chapter"
                                            } else {
                                                "Search series or chapter"
                                            })
                                            .align(egui::Align2::LEFT_CENTER),
                                    );
                                },
                            );
                        });
                    });
                if !detail && width >= 220. {
                    ui.add_space(4.);
                    self.home_sort(ui);
                }
            } else if !shelf && width >= 105. {
                if tool(ui, Icon::Prev, "Previous page", false, 30.) {
                    self.turn(false);
                }
                if tool(ui, Icon::Next, "Next page", false, 30.) {
                    self.turn(true);
                }
                if width >= 220. {
                    ui.separator();
                    self.fit_button(ui, 112.);
                }
                if tool(ui, Icon::Max, "Zen mode (Z)", false, 30.) {
                    self.toggle_zen(ui.ctx());
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if panel_button(ui, 2, "Reader settings", self.desktop.settings) {
                    self.desktop.settings ^= true;
                    if w < 710. && self.desktop.settings {
                        self.desktop.pages = false;
                    }
                }
                if panel_button(
                    ui,
                    0,
                    if shelf { "Library" } else { "Chapters" },
                    self.desktop.pages,
                ) {
                    self.desktop.pages ^= true;
                    if w < 710. && self.desktop.pages {
                        self.desktop.settings = false;
                    }
                }
            });
        });
        ui.add_space(2.);
    }
    pub(super) fn reader_paper_color(&self) -> Color32 {
        match self.prefs.paper {
            1 => Color32::BLACK,
            2 => Self::bg_color(0xf7f6f2),
            3 => Self::bg_color(0xead9b8),
            4 => Self::bg_color(0x202934),
            _ => Self::bg_color(self.prefs.reader_bg)
                .lerp_to_gamma(Self::bg_color(self.prefs.light_reader_bg), self.light_mix()),
        }
    }
    pub(super) fn read_pages(&mut self, ui: &mut Ui) {
        let bounds = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(bounds, Sense::drag());
        let pan_key = (self.key(), self.prefs.reader_fit, self.prefs.read_mode);
        if self.desktop.pan_key != Some(pan_key) {
            self.desktop.pan_key = Some(pan_key);
            self.desktop.page_pan = Vec2::ZERO;
        }
        self.desktop.page_pan += response.drag_delta();
        if self.prefs.read_mode == 0 {
            self.desktop.page_pan.y = 0.;
        }
        let paper = self.reader_paper_color();
        ui.painter().rect_filled(bounds, 0., paper);
        if self.prefs.read_mode != 0 {
            self.paged_reader(ui, bounds, response);
            return;
        }
        let mut column = (bounds.width() * self.desktop.width).max(1.);
        if self.prefs.max_width > 0. {
            column = column.min(self.prefs.max_width);
        }
        let gap = self.desktop.gap;
        let mut i = self.sequence_index();
        if self.desktop.anchor != Some(self.key()) {
            self.desktop.fraction = 0.;
            self.desktop.anchor = Some(self.key());
        }
        let scroll_mult = wheel_speed_multiplier(self.prefs.autoscroll_speed);
        let mut movement = if response.hovered() {
            ui.input(|i| {
                let raw = if self.prefs.smooth_scroll {
                    i.smooth_scroll_delta().y
                } else {
                    i.events
                        .iter()
                        .filter_map(|e| {
                            if let egui::Event::MouseWheel { delta, .. } = e {
                                Some(delta.y.signum() * 54.)
                            } else {
                                None
                            }
                        })
                        .sum()
                };
                raw * scroll_mult
            })
        } else {
            0.
        };
        movement += response.drag_delta().y;
        let keyboard = ui.input(|i| {
            (i.key_down(Key::ArrowUp) as i32 - i.key_down(Key::ArrowDown) as i32) as f32
                * i.stable_dt
        });
        if keyboard != 0. && !self.dialog.open {
            movement += keyboard * self.prefs.autoscroll_speed * bounds.height();
            ui.ctx().request_repaint();
        }
        let mut top = bounds.top();
        let mut anchored = false;
        for _ in 0..6 {
            let key = self.sequence_key(i);
            let Some(tex) = self.preview(ui.ctx(), key, true) else {
                ui.painter().text(
                    Pos2::new(bounds.center().x, top + 24.),
                    Align2::CENTER_CENTER,
                    "Loading page…",
                    egui::FontId::proportional(14.),
                    Color32::GRAY,
                );
                break;
            };
            let fit = self.prefs.reader_fit;
            let page_width =
                |t: &Tex| reader::fit_size(t.size_vec2(), column, bounds.height(), fit).x;
            let width = tex.as_ref().map(&page_width).unwrap_or(column);
            let h = tex
                .as_ref()
                .map(|t| width * t.size_vec2().y / t.size_vec2().x)
                .unwrap_or(120.)
                .max(1.);
            if !anchored {
                let mut offset = self.desktop.fraction * (h + gap) - movement;
                if offset < 0. && i > 0 {
                    let prev = self.sequence_key(i - 1);
                    if let Some(t) = self.preview(ui.ctx(), prev, true) {
                        let ph = t
                            .map(|t| page_width(&t) * t.size_vec2().y / t.size_vec2().x)
                            .unwrap_or(120.)
                            + gap;
                        self.jump_sequence(i - 1);
                        self.desktop.anchor = Some(prev);
                        self.desktop.fraction = (1. + offset / ph).clamp(0., 0.99999);
                        i -= 1;
                        movement = 0.;
                        continue;
                    }
                }
                if offset >= h + gap && i + 1 < self.sequence_len() {
                    if self
                        .preview(ui.ctx(), self.sequence_key(i + 1), true)
                        .is_some()
                    {
                        self.jump_sequence(i + 1);
                        self.desktop.anchor = Some(self.key());
                        self.desktop.fraction = 0.;
                        movement = -(offset - h - gap);
                        i += 1;
                        continue;
                    }
                    offset = h * 0.95;
                }
                if self.prefs.chapters
                    && i + 1 == self.sequence_len()
                    && movement < 0.
                    && self.desktop.fraction * (h + gap) >= (h - bounds.height()).max(0.) - 0.1
                    && (keyboard < 0.
                        || response.drag_delta().y < 0.
                        || (response.hovered()
                            && ui.input(|input| {
                                input.raw.events.iter().any(
                                    |e| matches!(e,egui::Event::MouseWheel{delta,..} if delta.y<0.),
                                )
                            })))
                {
                    let old = self.cur_doc;
                    self.change_chapter(true);
                    if old != self.cur_doc {
                        return;
                    }
                }
                offset = offset.clamp(
                    0.,
                    if i + 1 == self.sequence_len() {
                        (h - bounds.height()).max(0.)
                    } else {
                        h + gap
                    },
                );
                self.desktop.fraction = offset / (h + gap);
                top -= offset;
                anchored = true;
            }
            let overflow = ((width - bounds.width()) / 2.).max(0.);
            if key == self.key() {
                self.desktop.page_pan.x = self.desktop.page_pan.x.clamp(-overflow, overflow);
            }
            let rect = Rect::from_min_size(
                Pos2::new(
                    bounds.center().x - width / 2.
                        + self.desktop.page_pan.x.clamp(-overflow, overflow),
                    top,
                ),
                Vec2::new(width, h),
            );
            match tex {
                Ok(t) => {
                    ui.painter().image(t.id(), rect, uv(), Color32::WHITE);
                }
                Err(err) => {
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        err,
                        egui::FontId::proportional(13.),
                        Color32::LIGHT_RED,
                    );
                }
            }
            top += h + gap;
            i += 1;
            if i >= self.sequence_len() {
                break;
            }
            if top >= bounds.bottom() {
                if self.prefs.preload {
                    let _ = self.preview(ui.ctx(), self.sequence_key(i), true);
                }
                break;
            }
        }
    }
}

fn wheel_speed_multiplier(speed: f32) -> f32 {
    (speed.clamp(0.05, 5.0) / 0.7).clamp(0.07, 7.2)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wheel_speed_scales_from_default() {
        assert!((wheel_speed_multiplier(0.7) - 1.0).abs() < 0.01);
        assert!(wheel_speed_multiplier(0.05) < 0.1);
        assert!(wheel_speed_multiplier(5.0) > 7.0);
    }
    fn doc(kind: doc::DocKind) -> Document {
        Document {
            kind,
            path: "sample".into(),
            label: "sample".into(),
            pages: vec![],
            error: None,
        }
    }
    #[test]
    fn launch_layout_depends_on_selection() {
        let home = Desktop::new(&[]);
        assert!(home.library && !home.reader);
        let photo = Desktop::new(&[doc(doc::DocKind::Image)]);
        assert!(!photo.library && !photo.strip && !photo.reader);
        let album = Desktop::new(&[doc(doc::DocKind::Album)]);
        assert!(album.reader && !album.pages && !album.settings);
        assert!(Desktop::new(&[doc(doc::DocKind::Image), doc(doc::DocKind::Image)]).strip);
    }
}
