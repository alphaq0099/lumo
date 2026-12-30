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
fn row(ui: &mut Ui, label: &str, value: &mut i32) {
    ui.label(label);
    ui.horizontal(|ui| {
        ui.spacing_mut().slider_width = (ui.available_width() - 103.).max(50.);
        let response = ui.add(egui::Slider::new(value, -100..=100));
        if response.double_clicked() || ui.small_button("↺").on_hover_text("Reset").clicked() {
            *value = 0;
        }
    });
}
impl Lumo {
    pub(super) fn choose_folder(&mut self) {
        if let Some(p) = rfd::FileDialog::new().pick_folder() {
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
        ui.vertical_centered(|ui| {
            let h = avail.height();
            ui.add_space(((h - 300.) / 2.).max(0.));
            if h > 210. {
                if let Some(id) = logo {
                    ui.image((id, Vec2::splat(if h > 330. { 94. } else { 54. })));
                }
                ui.label(
                    RichText::new("lumo")
                        .size(if h > 330. { 52. } else { 32. })
                        .strong(),
                );
                ui.add_space(15.);
            }
            Frame::group(ui.style())
                .fill(ui.visuals().panel_fill)
                .inner_margin(14.)
                .corner_radius(10.)
                .show(ui, |ui| {
                    ui.set_max_width((avail.width() - 36.).clamp(120., 410.));
                    ui.label("Drop images or a comic here, or open a file");
                    ui.add_space(10.);
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(((ui.available_width() - 287.) / 2.).max(0.));
                        if ui.button("Open image").clicked() {
                            self.open_dialog();
                        }
                        if ui.button("Open folder").clicked() {
                            self.choose_folder();
                        }
                        if ui.button("Read comic").clicked() {
                            self.toggle_reader();
                        }
                    });
                    if h > 370. {
                        ui.add_space(12.);
                        if ui
                            .add_sized(
                                [ui.available_width(), 58.],
                                egui::Button::new("Drop files here  ·  Ctrl+O"),
                            )
                            .clicked()
                        {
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
                        ui.selectable_value(&mut self.desktop.history, false, "Library");
                        ui.selectable_value(&mut self.desktop.history, true, "History");
                    }
                    if ui.button("×").clicked() {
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
                    CollapsingHeader::new("Folders")
                        .default_open(true)
                        .show(ui, |ui| {
                            if ui.button("Open folder…").clicked() {
                                self.choose_folder();
                            }
                            if ui.button("Add files…").clicked() {
                                self.open_dialog();
                            }
                            if let Some(p) = self.doc().and_then(|d| d.path.parent()) {
                                ui.small(p.display().to_string());
                            }
                        });
                    CollapsingHeader::new("Quick Access")
                        .default_open(true)
                        .show(ui, |ui| {
                            if ui.button("Read comic…").clicked() {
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
                    ui.strong("Images");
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
            ui.weak("Open an image to see its histogram");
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
                    if ui.button("×").clicked() {
                        if reading {
                            self.desktop.settings = false
                        } else {
                            self.panel_open = false
                        }
                    }
                });
                ui.separator();
                ScrollArea::vertical().show(ui, |ui| {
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
                    ui.add_enabled_ui(!self.docs.is_empty(), |ui| {
                        CollapsingHeader::new("Basic")
                            .default_open(true)
                            .show(ui, |ui| {
                                row(ui, "Brightness", &mut self.adjust.brightness);
                                row(ui, "Contrast", &mut self.adjust.contrast);
                            });
                        ui.separator();
                        CollapsingHeader::new("Color")
                            .default_open(true)
                            .show(ui, |ui| {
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
                        CollapsingHeader::new("Quick crop & rotate")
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
