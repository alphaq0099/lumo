use super::*;
use egui::{CollapsingHeader, RichText, ScrollArea, Sense, Stroke, Ui};
use std::collections::VecDeque;

type PreviewKey = (PageKey, bool);
type PreviewResult = (PreviewKey, Result<ColorImage, String>);

#[derive(Default)]
pub(super) struct Desktop {
    pub(super) library: bool,
    pub(super) strip: bool,
    history: bool,
    recent: Vec<PageKey>,
    favorites: Vec<PageKey>,
    pub(super) resize: Option<(PageKey, u32, u32)>,
    pub(super) histogram: Option<(PageKey, usize, [[u32; 64]; 3])>,
    pub(super) reader: bool,
    pages: bool,
    pub(super) settings: bool,
    width: f32,
    gap: f32,
    anchor: Option<PageKey>,
    fraction: f32,
    previews: VecDeque<(PreviewKey, Result<Tex, String>)>,
    pending: Option<mpsc::Receiver<PreviewResult>>,
    last_strip: Option<PageKey>,
}
impl Desktop {
    pub(super) fn new(docs: &[Document]) -> Self {
        let reader = docs.first().is_some_and(|d| d.kind == doc::DocKind::Album);
        Self {
            library: docs.is_empty(),
            strip: docs.len() != 1,
            reader,
            width: 0.85,
            gap: 4.,
            ..Self::default()
        }
    }
}
fn uv() -> Rect {
    Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.))
}
pub(super) fn fonts(ctx: &egui::Context) {
    let path = if cfg!(windows) {
        r"C:\Windows\Fonts\segoeui.ttf"
    } else {
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
    };
    if let Ok(data) = std::fs::read(path) {
        let mut fonts = egui::FontDefinitions::default();
        fonts
            .font_data
            .insert("desktop".into(), Arc::new(egui::FontData::from_owned(data)));
        fonts
            .families
            .get_mut(&egui::FontFamily::Proportional)
            .unwrap()
            .insert(0, "desktop".into());
        ctx.set_fonts(fonts);
    }
    ctx.global_style_mut(|style| {
        for t in [egui::TextStyle::Button, egui::TextStyle::Body] {
            style
                .text_styles
                .insert(t, egui::FontId::proportional(13.5));
        }
    });
}
pub(super) fn panel_button(ui: &mut Ui, side: usize, label: &str, active: bool) -> bool {
    let (r, response) = ui.allocate_exact_size(Vec2::splat(29.), Sense::click());
    let canvas = ui.painter();
    if active || response.hovered() {
        canvas.rect_filled(r, 5., ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let line = Stroke::new(1.4, ui.visuals().text_color());
    let b = r.shrink2(Vec2::new(6., 7.));
    canvas.rect_stroke(b, 2., line, egui::StrokeKind::Inside);
    if side == 1 {
        canvas.hline(b.x_range(), b.bottom() - 5., line);
    } else {
        canvas.vline(
            if side == 0 {
                b.left() + 5.
            } else {
                b.right() - 5.
            },
            b.y_range(),
            line,
        );
    }
    response.on_hover_text(label).clicked()
}
fn row(ui: &mut Ui, label: &str, value: &mut i32) {
    ui.push_id(label, |ui| {
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 79.).max(48.);
            let (r, response) =
                ui.allocate_exact_size(Vec2::new(width, 29.), Sense::click_and_drag());
            let y = r.bottom() - 6.;
            let x = r.left() + 4.;
            let w = width - 8.;
            if let Some(pos) = response.interact_pointer_pos() {
                *value = (((pos.x - x) / w * 200. - 100.).round() as i32).clamp(-100, 100);
            }
            if response.double_clicked() {
                *value = 0;
            }
            let paint = ui.painter();
            paint.text(
                r.min,
                Align2::LEFT_TOP,
                label,
                egui::FontId::proportional(12.),
                ui.visuals().text_color(),
            );
            let (a, b) = match label {
                "Temperature" => ([80, 142, 252], [244, 161, 49]),
                "Tint" => ([91, 187, 115], [209, 81, 208]),
                "Vibrance" | "Saturation" => ([68, 158, 181], [219, 123, 94]),
                _ => ([105; 3], [130; 3]),
            };
            let mut track = egui::Mesh::default();
            for (pos, rgb) in [(x, a), (x + w, b)] {
                for dy in [-1.3, 1.3] {
                    track.colored_vertex(
                        Pos2::new(pos, y + dy),
                        Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                    );
                }
            }
            track.add_triangle(0, 1, 2);
            track.add_triangle(1, 2, 3);
            paint.add(egui::Shape::mesh(track));
            paint.circle_filled(
                Pos2::new(x + w * (*value + 100) as f32 / 200., y),
                5.,
                Color32::from_gray(184),
            );
            ui.add(egui::DragValue::new(value).range(-100..=100));
            if ui
                .add(egui::Button::new("↺").frame(false))
                .on_hover_text("Reset")
                .clicked()
            {
                *value = 0;
            }
        });
    });
}
fn command(ui: &mut Ui, icon: usize, name: &str, boxed: bool) -> bool {
    let button = egui::Button::new(format!("      {name}")).frame(boxed);
    let response = ui.add(button);
    let paint = ui.painter();
    let c = Pos2::new(response.rect.left() + 14., response.rect.center().y);
    let stroke = Stroke::new(1.25, ui.visuals().text_color());
    let r = Rect::from_center_size(c, Vec2::new(14., 11.));
    if icon == 1 {
        paint.add(egui::Shape::line(
            vec![
                c + Vec2::new(-7., 5.),
                c + Vec2::new(-7., -6.),
                c + Vec2::new(-2., -6.),
                c + Vec2::new(0., -4.),
                c + Vec2::new(7., -4.),
                c + Vec2::new(7., 5.),
                c + Vec2::new(-7., 5.),
            ],
            stroke,
        ));
    } else {
        paint.rect_stroke(r, 2., stroke, egui::StrokeKind::Inside);
        if icon == 2 {
            paint.vline(c.x, r.y_range(), stroke);
        } else {
            paint.circle_filled(c + Vec2::new(-3., -2.), 1., stroke.color);
            paint.add(egui::Shape::line(
                vec![r.left_bottom(), c + Vec2::new(2., -1.), r.right_bottom()],
                stroke,
            ));
        }
    }
    response.clicked()
}
fn close(ui: &mut Ui) -> bool {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.add(egui::Button::new("×").frame(false)).clicked()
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
    pub(super) fn toggle_reader(&mut self) {
        if self.docs.is_empty() {
            self.open_dialog();
            if self.docs.is_empty() {
                return;
            }
            self.desktop.reader = true;
        } else {
            self.desktop.reader = !self.desktop.reader;
        }
        self.crop_mode = false;
        self.sliding = false;
        if !self.desktop.reader {
            self.desktop.previews.retain(|((_, large), _)| !*large);
        }
    }
    pub(super) fn welcome(&mut self, ui: &mut Ui) {
        let avail = ui.available_rect_before_wrap();
        if !self.theme_light {
            ui.painter()
                .rect_filled(avail, 0., Color32::from_rgb(18, 19, 23));
        }
        let logo = self.logo_texture(ui.ctx());
        let compact = avail.height() < 395. || avail.width() < 400.;
        ui.vertical_centered(|ui| {
            let h = avail.height();
            ui.add_space(((h - if compact { 230. } else { 405. }) / 2.).max(0.));
            if h > 200. {
                if let Some(id) = logo {
                    let size = if compact { 64. } else { 136. };
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
                    if !self.theme_light {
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
                        if self.theme_light {
                            Color32::BLACK
                        } else {
                            Color32::WHITE
                        },
                    );
                }
                ui.label(
                    RichText::new("lumo")
                        .strong()
                        .size(if compact { 34. } else { 56. }),
                );
                if !compact {
                    ui.label(RichText::new("Image Viewer & Adjustments").size(16.).weak());
                }
                ui.add_space(if compact { 5. } else { 22. });
            }
            Frame::group(ui.style())
                .fill(ui.visuals().panel_fill)
                .inner_margin(16.)
                .corner_radius(10.)
                .show(ui, |ui| {
                    ui.set_max_width((avail.width() - 40.).clamp(110., 400.));
                    ui.label("Drag and drop an image, or open a file  (Ctrl+O)");
                    ui.add_space(9.);
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(((ui.available_width() - 392.) * 0.5).max(0.));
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
                            Color32::from_white_alpha(if response.hovered() { 18 } else { 6 }),
                        );
                        p.extend(egui::Shape::dashed_line(
                            &[
                                r.left_top(),
                                r.right_top(),
                                r.right_bottom(),
                                r.left_bottom(),
                                r.left_top(),
                            ],
                            Stroke::new(1., Color32::from_gray(94)),
                            5.,
                            4.,
                        ));
                        let c = r.center() - Vec2::new(0., 12.);
                        let stroke = Stroke::new(1.6, Color32::GRAY);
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
                        p.text(
                            c + Vec2::new(0., 33.),
                            Align2::CENTER_CENTER,
                            "Drop Zone",
                            egui::FontId::proportional(15.),
                            Color32::from_gray(170),
                        );
                        if response.clicked() {
                            self.open_dialog();
                        }
                    }
                });
        });
    }
    pub(super) fn library_panel(&mut self, root: &mut Ui) {
        let reading = self.desktop.reader;
        if !(if reading {
            self.desktop.pages
        } else {
            self.desktop.library
        }) {
            return;
        }
        Panel::left("library")
            .default_size(212.)
            .min_size(150.)
            .max_size(320.)
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    if reading {
                        ui.heading("Pages");
                    } else {
                        for (history, name) in [(false, "Library"), (true, "History")] {
                            let tab = ui
                                .add(egui::Button::new(RichText::new(name).size(14.)).frame(false));
                            if tab.clicked() {
                                self.desktop.history = history;
                            }
                            if self.desktop.history == history {
                                ui.painter().hline(
                                    tab.rect.x_range(),
                                    tab.rect.bottom() + 3.,
                                    Stroke::new(1.5, ui.visuals().text_color()),
                                );
                            }
                        }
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
                    let count = self.sequence_len();
                    ScrollArea::vertical().show_rows(ui, 24., count, |ui, range| {
                        for j in range {
                            if ui
                                .selectable_label(
                                    self.sequence_index() == j,
                                    format!("Page {}", j + 1),
                                )
                                .clicked()
                            {
                                self.jump_sequence(j);
                            }
                        }
                    });
                    return;
                }
                if !self.desktop.history {
                    ScrollArea::vertical()
                        .id_salt("places")
                        .max_height(if self.docs.is_empty() {
                            ui.available_height()
                        } else {
                            ui.available_height() * 0.65
                        })
                        .show(ui, |ui| {
                            CollapsingHeader::new("Folders")
                                .default_open(true)
                                .show(ui, |ui| {
                                    if command(ui, 1, "Open folder…", false) {
                                        self.choose_folder();
                                    }
                                    if let Some(home) = std::env::var_os(if cfg!(windows) {
                                        "USERPROFILE"
                                    } else {
                                        "HOME"
                                    }) {
                                        for folder in
                                            ["Pictures", "Documents", "Desktop", "Downloads"]
                                        {
                                            if command(ui, 1, folder, false) {
                                                self.browse_folder(
                                                    rfd::FileDialog::new().set_directory(
                                                        Path::new(&home).join(folder),
                                                    ),
                                                );
                                            }
                                        }
                                    }
                                });
                            CollapsingHeader::new("Quick Access")
                                .default_open(true)
                                .show(ui, |ui| {
                                    if command(ui, 0, "Add files…", false) {
                                        self.open_dialog();
                                    }
                                    if let Some(p) = self.doc().and_then(|d| d.path.parent()) {
                                        ui.small(p.display().to_string());
                                    }
                                    if command(ui, 2, "Read comic…", false) {
                                        let before = self.docs.len();
                                        self.open_dialog();
                                        if self.docs.len() > before {
                                            self.desktop.reader = true;
                                        }
                                    }
                                    let key = self.key();
                                    if self.doc().is_some() {
                                        if let Some(i) =
                                            self.desktop.favorites.iter().position(|k| *k == key)
                                        {
                                            if ui.button("Remove favorite").clicked() {
                                                self.desktop.favorites.remove(i);
                                            }
                                        } else if ui.button("Add to favorites").clicked() {
                                            self.desktop.favorites.push(key);
                                        }
                                    }
                                });
                            ui.collapsing("Favorites", |ui| {
                                for key in self.desktop.favorites.clone() {
                                    self.doc_link(ui, key);
                                }
                            });
                            ui.separator();
                            CollapsingHeader::new("Presets")
                                .default_open(true)
                                .show(ui, |ui| {
                                    ui.add_enabled_ui(!self.docs.is_empty(), |ui| {
                                        for (label, temp, vibrance, sat) in [
                                            ("Natural", 0, 0, 0),
                                            ("Warm light", 25, 12, 0),
                                            ("Cool tones", -25, 8, 0),
                                            ("Monochrome", 0, 0, -100),
                                        ] {
                                            if command(ui, 0, label, false) {
                                                self.adjust = Adjust {
                                                    tone: [0, 0, temp, 0, vibrance],
                                                    saturation: sat,
                                                    ..Default::default()
                                                };
                                            }
                                        }
                                    });
                                });
                        });
                    if !self.docs.is_empty() {
                        ui.separator();
                        ui.strong("Images");
                    }
                }
                let count = if self.desktop.history {
                    self.desktop.recent.len()
                } else {
                    self.docs.len()
                };
                ScrollArea::vertical().show_rows(ui, 23., count, |ui, range| {
                    for j in range {
                        let key = if self.desktop.history {
                            self.desktop.recent[j]
                        } else {
                            (j, 0)
                        };
                        self.doc_link(ui, key);
                    }
                });
            });
    }
    fn doc_link(&mut self, ui: &mut Ui, key: PageKey) {
        let label = &self.docs[key.0].label;
        if ui
            .selectable_label(self.cur_doc == key.0, truncate_file_name(label, 22))
            .on_hover_text(label)
            .clicked()
        {
            self.goto(key.0, key.1);
        }
    }
    fn histogram(&mut self, ui: &mut Ui) {
        use image::GenericImageView;
        let key = self.key();
        let Some(img) = self
            .cache
            .get(&key)
            .and_then(|e| e.edited.as_ref().map(|v| &v.1).or(e.original.as_ref()))
        else {
            let (r, response) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 83.), Sense::hover());
            ui.painter()
                .rect_filled(r, 4., Color32::from_rgb(24, 26, 30));
            for i in 1..8 {
                ui.painter().vline(
                    r.left() + r.width() * i as f32 / 8.,
                    r.y_range(),
                    Stroke::new(1., Color32::from_gray(45)),
                );
            }
            for i in 1..4 {
                ui.painter().hline(
                    r.x_range(),
                    r.top() + r.height() * i as f32 / 4.,
                    Stroke::new(1., Color32::from_gray(45)),
                );
            }
            response.on_hover_text("Open a photo to see the RGB histogram");
            return;
        };
        let id = Arc::as_ptr(img) as usize;
        if self.desktop.histogram.as_ref().map(|v| (v.0, v.1)) != Some((key, id)) {
            let mut bins = [[0u32; 64]; 3];
            for y in 0..96 {
                for x in 0..128 {
                    let p = img.get_pixel(x * img.width() / 128, y * img.height() / 96);
                    for i in 0..3 {
                        bins[i][p[i] as usize / 4] += 1;
                    }
                }
            }
            self.desktop.histogram = Some((key, id, bins));
        }
        let bins = &self.desktop.histogram.as_ref().unwrap().2;
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 76.), Sense::hover());
        ui.painter()
            .rect_filled(r, 5., Color32::from_rgb(23, 25, 29));
        let max = (*bins.iter().flatten().max().unwrap()).max(1) as f32;
        for (b, c) in bins
            .iter()
            .zip([[246, 118, 105], [114, 201, 139], [99, 169, 240]])
        {
            let points = b
                .iter()
                .enumerate()
                .map(|(i, n)| {
                    Pos2::new(
                        r.left() + r.width() * i as f32 / 63.,
                        r.bottom() - 3. - 70. * (*n as f32 / max).sqrt(),
                    )
                })
                .collect();
            ui.painter().add(egui::Shape::line(
                points,
                Stroke::new(1.2, Color32::from_rgb(c[0], c[1], c[2])),
            ));
        }
    }
    pub(super) fn studio(&mut self, root: &mut Ui) {
        let reading = self.desktop.reader;
        if !(if reading {
            self.desktop.settings
        } else {
            self.panel_open
        }) {
            return;
        }
        Panel::right("studio")
            .default_size(230.)
            .min_size(195.)
            .max_size(340.)
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if reading { "Reading" } else { "Adjustments" })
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
                ScrollArea::vertical().show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.;
                    ui.visuals_mut().disabled_alpha = 0.78;
                    if reading {
                        ui.label("Continuous scroll");
                        ui.label("Page width");
                        ui.add(egui::Slider::new(&mut self.desktop.width, 0.3..=1.));
                        if ui.button("Fit width").clicked() {
                            self.desktop.width = 1.;
                        }
                        ui.label("Page spacing");
                        ui.add(egui::Slider::new(&mut self.desktop.gap, 0.0..=48.));
                        return;
                    }
                    CollapsingHeader::new("Histogram")
                        .default_open(true)
                        .show(ui, |ui| self.histogram(ui));
                    ui.separator();
                    ui.scope(|ui| {
                        if self.docs.is_empty() {
                            ui.disable();
                        }
                        CollapsingHeader::new("Basic")
                            .default_open(true)
                            .show(ui, |ui| {
                                row(ui, "Brightness", &mut self.adjust.brightness);
                                row(ui, "Contrast", &mut self.adjust.contrast);
                                row(ui, "Highlights", &mut self.adjust.tone[0]);
                                row(ui, "Shadows", &mut self.adjust.tone[1]);
                            });
                        ui.separator();
                        CollapsingHeader::new("Color")
                            .default_open(true)
                            .show(ui, |ui| {
                                row(ui, "Temperature", &mut self.adjust.tone[2]);
                                row(ui, "Tint", &mut self.adjust.tone[3]);
                                row(ui, "Vibrance", &mut self.adjust.tone[4]);
                                row(ui, "Saturation", &mut self.adjust.saturation);
                                ui.horizontal(|ui| {
                                    if ui.button("Apply").clicked() {
                                        self.commit_adjust();
                                    }
                                    if ui.button("Reset").clicked() {
                                        self.adjust = Adjust::default();
                                    }
                                });
                            });
                        ui.separator();
                        CollapsingHeader::new("Quick Crop & Rotate")
                            .default_open(true)
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    for (label, a) in [
                                        ("Crop", Action::Crop),
                                        ("Rotate", Action::RotateR),
                                        ("Sharpen", Action::Sharpen),
                                        ("Grayscale", Action::Grayscale),
                                    ] {
                                        if ui.button(label).clicked() {
                                            self.do_action(ui.ctx(), a);
                                        }
                                    }
                                });
                            });
                        ui.separator();
                        ui.collapsing("Resize", |ui| {
                            let key = self.key();
                            if let Some((w, h)) = self.cache.get(&key).and_then(|e| e.dims) {
                                let v = self.desktop.resize.get_or_insert((key, w, h));
                                if v.0 != key {
                                    *v = (key, w, h);
                                }
                                ui.add(
                                    egui::DragValue::new(&mut v.1)
                                        .range(1..=65535)
                                        .prefix("W  "),
                                );
                                ui.add(
                                    egui::DragValue::new(&mut v.2)
                                        .range(1..=65535)
                                        .prefix("H  "),
                                );
                                let (_, w, h) = *v;
                                if ui.button("Apply resize").clicked() {
                                    self.push_op(EditOp::Resize { w, h });
                                }
                            }
                        });
                        ui.separator();
                        if ui.button("Save a copy…").clicked() {
                            self.save_dialog();
                        }
                    });
                });
            });
    }
    // An album is its own sequence. Individual images follow the explicit selection.
    fn sequence_len(&self) -> usize {
        if self.doc().is_some_and(|d| d.kind == doc::DocKind::Image) {
            self.docs.len()
        } else {
            self.pages()
        }
    }
    fn sequence_index(&self) -> usize {
        if self.doc().is_some_and(|d| d.kind == doc::DocKind::Image) {
            self.cur_doc
        } else {
            self.cur_page
        }
    }
    fn sequence_key(&self, i: usize) -> PageKey {
        if self.doc().is_some_and(|d| d.kind == doc::DocKind::Image) {
            (i, 0)
        } else {
            (self.cur_doc, i)
        }
    }
    fn jump_sequence(&mut self, i: usize) {
        let k = self.sequence_key(i);
        self.goto(k.0, k.1);
        self.desktop.anchor = None;
    }
    pub(super) fn desktop_tick(&mut self, ctx: &egui::Context) {
        let k = self.key();
        if self.doc().is_some() && self.desktop.recent.first() != Some(&k) {
            self.desktop.recent.retain(|x| *x != k);
            self.desktop.recent.insert(0, k);
            self.desktop.recent.truncate(50);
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
                            big <= 6
                        } else {
                            small += 1;
                            small <= 64
                        }
                    });
                }
                Err(mpsc::TryRecvError::Disconnected) => self.desktop.pending = None,
                _ => {}
            }
        }
    }
    fn preview(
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
        let Some(src) = self.docs[k.0].pages.get(k.1).cloned() else {
            return Some(Err("No readable pages".into()));
        };
        let orig = self.cache.get(&k).and_then(|e| e.original.clone());
        let (tx, rx) = mpsc::channel();
        self.desktop.pending = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(|| {
                let img = match orig {
                    Some(img) => img,
                    None => Arc::new(decode::decode_now(&src).map_err(|e| e.to_string())?),
                };
                let (w, h) = (img.width() as f32, img.height() as f32);
                let scale = if large {
                    (1536. / w).min(4096. / h).min((3000000. / (w * h)).sqrt())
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
            || !self.desktop.strip
            || self.sequence_len() == 0
            || root.available_height() < 260.
        {
            return;
        }
        Panel::bottom("filmstrip")
            .exact_size(96.)
            .resizable(false)
            .show(root, |ui| {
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
                        ui.painter().rect_filled(rect, 6., fill);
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
                        let label = if self.docs[key.0].kind == doc::DocKind::Image {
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
        ui.horizontal_wrapped(|ui| {
            if ui.toggle_value(&mut self.desktop.pages, "Pages").clicked()
                && ui.max_rect().width() < 710.
            {
                self.desktop.settings = false;
            }
            if ui.button("Previous").clicked() {
                self.prev_page();
            }
            if ui.button("Next").clicked() {
                self.next_page();
            }
            ui.separator();
            ui.label("Continuous");
            if ui.button("Fit width").clicked() {
                self.desktop.width = 1.;
            }
            if ui
                .toggle_value(&mut self.desktop.settings, "Reading settings")
                .clicked()
                && ui.max_rect().width() < 710.
            {
                self.desktop.pages = false;
            }
        });
    }
    pub(super) fn progress(&mut self, ui: &mut Ui) {
        let n = self.sequence_len();
        if n == 0 {
            return;
        }
        let mut p = self.sequence_index() + 1;
        ui.horizontal(|ui| {
            ui.label(format!("Page {p} of {n}"));
            ui.spacing_mut().slider_width = (ui.available_width() - 100.).max(60.);
            if ui
                .add(egui::Slider::new(&mut p, 1..=n).show_value(false))
                .changed()
            {
                self.jump_sequence(p - 1);
            }
            ui.label("Esc to exit");
        });
    }
    pub(super) fn read_pages(&mut self, ui: &mut Ui) {
        let bounds = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(bounds, Sense::drag());
        ui.painter()
            .rect_filled(bounds, 0., Color32::from_rgb(18, 19, 22));
        let width = (bounds.width() * self.desktop.width).max(1.);
        let gap = self.desktop.gap;
        let mut i = self.sequence_index();
        if self.desktop.anchor != Some(self.key()) {
            self.desktop.fraction = 0.;
            self.desktop.anchor = Some(self.key());
        }
        let mut movement = if response.hovered() {
            ui.input(|i| i.smooth_scroll_delta().y)
        } else {
            0.
        };
        movement += response.drag_delta().y;
        let keyboard = ui.input(|i| {
            (i.key_down(Key::ArrowUp) as i32 - i.key_down(Key::ArrowDown) as i32) as f32
                * i.stable_dt
        });
        if keyboard != 0. {
            movement += keyboard * self.autoscroll_speed * bounds.height();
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
                            .map(|t| width * t.size_vec2().y / t.size_vec2().x)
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
            let rect = Rect::from_min_size(
                Pos2::new(bounds.center().x - width / 2., top),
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
                let _ = self.preview(ui.ctx(), self.sequence_key(i), true);
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
