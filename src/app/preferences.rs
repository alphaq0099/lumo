use super::*;
use egui::{RichText, ScrollArea, Ui};
use icons::Icon;

fn heading(text: &str) -> RichText {
    RichText::new(text).family(desktop::heading_font()).strong()
}
const CATEGORIES: [(&str, Icon); 11] = [
    ("General", Icon::Settings),
    ("Appearance", Icon::Sun),
    ("Viewer", Icon::Image),
    ("Editor", Icon::Sliders),
    ("Reader", Icon::Book),
    ("Navigation", Icon::Next),
    ("Files & saving", Icon::Disk),
    ("Performance", Icon::Monitor),
    ("Shortcuts", Icon::Link),
    ("Integration", Icon::AddFolder),
    ("Updates", Icon::Refresh),
];
#[derive(Default)]
pub(super) struct Dialog {
    pub open: bool,
    category: usize,
    query: String,
    notice: String,
}
enum Kind {
    Toggle,
    Color,
    Choice(&'static [&'static str]),
    Number(f32, f32, &'static str),
}
use Kind::*;
struct Setting {
    group: usize,
    key: &'static str,
    name: &'static str,
    default: f32,
    kind: Kind,
}
impl Setting {
    fn normalize(&self, v: f32) -> f32 {
        if !v.is_finite() {
            return self.default;
        }
        match self.kind {
            Toggle => v.round().clamp(0., 1.),
            Color => v.round().clamp(0., 16777215.),
            Choice(items) => v.round().clamp(0., (items.len() - 1) as f32),
            Number(lo, hi, _) => v.clamp(lo, hi),
        }
    }
    fn draw(&self, ui: &mut Ui, value: &mut f32) {
        ui.push_id(self.key, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(32.);
                ui.label(self.name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if *value != self.default {
                        if desktop::tool(ui, Icon::Undo, "Restore default", false, 24.) {
                            *value = self.default
                        }
                    } else {
                        ui.allocate_exact_size(Vec2::splat(24.), egui::Sense::hover());
                    }
                    match self.kind {
                        Toggle => {
                            let mut on = *value >= 0.5;
                            let (r, toggle) =
                                ui.allocate_exact_size(Vec2::new(32., 18.), egui::Sense::click());
                            if toggle.clicked() {
                                on = !on;
                                *value = on as u8 as f32;
                            }
                            let v = ui.style().interact(&toggle);
                            let accent = desktop::accent(ui);
                            ui.painter()
                                .rect_filled(r, 9., if on { accent } else { v.bg_fill });
                            ui.painter().rect_stroke(
                                r,
                                9.,
                                if toggle.hovered() || toggle.has_focus() {
                                    egui::Stroke::new(1., accent)
                                } else {
                                    v.bg_stroke
                                },
                                egui::StrokeKind::Inside,
                            );
                            let x = if on { r.right() - 9. } else { r.left() + 9. };
                            ui.painter().circle_filled(
                                Pos2::new(x, r.center().y),
                                6.,
                                if on {
                                    ui.visuals().window_fill
                                } else {
                                    ui.visuals().weak_text_color()
                                },
                            );
                        }
                        Choice(items) => {
                            let mut i = *value as usize;
                            egui::ComboBox::from_id_salt("choice")
                                .width(130.)
                                .show_index(ui, &mut i, items.len(), |j| items[j]);
                            *value = i as f32;
                        }
                        Color => {
                            let mut col = Lumo::bg_color(*value as u32);
                            if ui.color_edit_button_srgba(&mut col).changed() {
                                *value = (((col.r() as u32) << 16)
                                    | ((col.g() as u32) << 8)
                                    | col.b() as u32)
                                    as f32;
                            }
                        }
                        Number(lo, hi, unit) => {
                            ui.add_sized(
                                [92., 26.],
                                egui::DragValue::new(value)
                                    .range(lo..=hi)
                                    .speed(if hi <= 10. { 0.01 } else { 1. })
                                    .suffix(unit),
                            );
                        }
                    }
                });
            });
        });
    }
}
macro_rules! read {
    ($v:expr,bool) => {
        $v as u8 as f32
    };
    ($v:expr,$t:ident) => {
        $v as f32
    };
}
macro_rules! cast {
    ($v:expr,bool) => {
        $v >= 0.5
    };
    ($v:expr,$t:ident) => {
        $v as $t
    };
}
macro_rules! preferences {
 ($($group:literal $field:ident : $ty:ident = $default:expr, $label:literal, $kind:expr;)*)=>{
 #[derive(Clone,PartialEq,Debug)]
 pub(super) struct Settings {$(pub $field:$ty,)*}
 const ITEMS:&[Setting]=&[$(Setting{group:$group,key:stringify!($field),name:$label,default:$default,kind:$kind},)*];
 impl Default for Settings{fn default()->Self{Self{$($field:cast!($default,$ty),)*}}}
 impl Settings{
 fn get(&self,key:&str)->f32{match key{$(stringify!($field)=>read!(self.$field,$ty),)*_=>unreachable!()}}
 fn set(&mut self,item:&Setting,v:f32){let v=item.normalize(v);match item.key{$(stringify!($field)=>self.$field=cast!(v,$ty),)*_=>unreachable!()}}
 }
 };
}
preferences! {
0 reopen_last:bool=0.,"Reopen previous session",Toggle;
0 remember_win:bool=1.,"Remember window position and size",Toggle;
0 start_fs:bool=0.,"Start in fullscreen",Toggle;
0 history_limit:usize=50.,"Session history limit",Number(1.,500.," images");
1 theme:usize=0.,"Color scheme",Choice(&["Graphite","Light","System","Midnight","Black","Frosted Glass"]);
1 light_accent:u32=1662620.,"Light theme accent",Color;
1 accent_color:u32=9357823.,"Dark theme accent",Color;
1 view_bg:u32=0.,"Image background · dark",Color;
1 light_view_bg:u32=0xe7ecf2 as f32,"Image background · light",Color;
1 ui_scale:f32=100.,"Interface scale",Number(80.,150.," %");
1 fade_ms:f32=200.,"Theme transition",Number(0.,500.," ms");
1 animation_ms:f32=200.,"Panel animation",Number(0.,500.," ms");
1 filenames:bool=1.,"Show filmstrip labels",Toggle;
1 status_visible:bool=1.,"Show status bar",Toggle;
2 fit_mode:i32=0.,"Default zoom",Choice(&["Fit to screen","Fit width","Fit height"]);
2 remember_zoom:bool=0.,"Remember zoom across images",Toggle;
2 upscale:bool=1.,"Enlarge small images to fit",Toggle;
2 smooth_scale:bool=1.,"Smooth image scaling",Toggle;
2 zoom_indicator:bool=1.,"Zoom indicator",Toggle;
2 zoom_overlay_size:f32=70.,"Indicator size",Number(30.,150.," %");
2 indicator_time:f32=0.85,"Indicator hold time",Number(0.,5.," s");
2 chrome_hide_secs:f32=2.5,"Fullscreen toolbar delay",Number(0.,10.," s");
2 hide_cursor_secs:f32=0.,"Hide idle cursor after (0 disables)",Number(0.,10.," s");
2 fs_mask:bool=if cfg!(windows){1.}else{0.},"Mask fullscreen transitions",Toggle;
2 slide_secs:f32=4.,"Slideshow interval",Number(0.5,120.," s");
2 slide_loop:bool=0.,"Loop slideshow",Toggle;
3 linked:bool=1.,"Lock resize aspect ratio",Toggle;
3 crop_grid:usize=1.,"Crop guide",Choice(&["None","Thirds","Golden ratio"]);
3 luminance:bool=0.,"Luminance histogram",Toggle;
4 resume:bool=1.,"Resume last archive page",Toggle;
4 read_mode:usize=0.,"Reading mode",Choice(reader::MODES);
4 rtl:bool=0.,"Right-to-left navigation",Toggle;
4 cover:bool=1.,"Separate cover in double page",Toggle;
4 chapters:bool=1.,"Turn to next archive at end",Toggle;
4 auto_reader:bool=1.,"Open comic archives in Reader",Toggle;
4 reader_fit:usize=0.,"Fit pages",Choice(reader::FITS);
4 reader_width:f32=85.,"Page width",Number(30.,100.," %");
4 max_width:f32=0.,"Maximum width (0 disables)",Number(0.,8192.," px");
4 gap:f32=4.,"Page gap",Number(0.,100.," px");
4 progress_edge:usize=0.,"Progress bar",Choice(reader::EDGES);
4 paper:usize=0.,"Reader theme",Choice(reader::PAPER);
4 reader_bg:u32=1184534.,"Page background · dark",Color;
4 light_reader_bg:u32=0xe7ecf2 as f32,"Page background · light",Color;
4 autoscroll_speed:f32=0.7,"Scroll speed",Number(0.05,5.," ×");
4 smooth_scroll:bool=1.,"Smooth scrolling",Toggle;
4 preload:bool=1.,"Preload next page",Toggle;
5 wheel_pages:bool=0.,"Mouse wheel turns pages",Toggle;
5 wheel_zoom_pct:f32=13.,"Zoom per wheel step",Number(1.,80.," %");
5 cursor_zoom:bool=1.,"Zoom toward cursor",Toggle;
5 dbl_fs:bool=1.,"Double-click for fullscreen",Toggle;
5 edges:bool=1.,"Show edge navigation arrows",Toggle;
5 wrap:bool=1.,"Wrap at end of selection",Toggle;
5 sort_mode:i32=0.,"File order",Choice(&["Selection","Name A–Z","Name Z–A","Newest","Oldest"]);
6 jpeg_q:f32=92.,"JPEG quality",Number(1.,100.," %");
6 export_format:usize=0.,"Save a copy as",Choice(&["Original","PNG","JPEG","WebP","TIFF","BMP"]);
6 copy_suffix:bool=1.,"Add –copy to exported names",Toggle;
6 confirm_save:bool=1.,"Confirm before overwriting",Toggle;
6 backup:bool=1.,"Back up original before overwrite",Toggle;
7 low_memory:bool=0.,"Low memory mode",Toggle;
7 cache_mb:f32=128.,"Image cache",Number(16.,2048.," MB");
7 thumbnails:usize=64.,"Cached thumbnails",Number(8.,512.,"");
7 reader_cache:usize=6.,"Cached reader pages",Number(6.,32.,"");
7 prefetch:bool=1.,"Preload adjacent images",Toggle;
8 key_prefs:usize=19.,"Preferences",Choice(SHORTCUTS);
8 key_open:usize=12.,"Open images",Choice(SHORTCUTS);
8 key_save:usize=20.,"Save",Choice(SHORTCUTS);
8 key_copy_as:usize=21.,"Save a copy",Choice(SHORTCUTS);
8 key_copy:usize=22.,"Copy image",Choice(SHORTCUTS);
8 key_fit:usize=26.,"Fit to screen",Choice(SHORTCUTS);
8 key_actual:usize=27.,"Actual size",Choice(SHORTCUTS);
8 key_full:usize=28.,"Fullscreen",Choice(SHORTCUTS);
8 key_panel:usize=0.,"Adjustments panel",Choice(SHORTCUTS);
8 key_left:usize=9.,"Rotate left",Choice(SHORTCUTS);
8 key_right:usize=14.,"Rotate right",Choice(SHORTCUTS);
8 key_flip_h:usize=5.,"Flip horizontally",Choice(SHORTCUTS);
8 key_flip_v:usize=17.,"Flip vertically",Choice(SHORTCUTS);
8 key_crop:usize=25.,"Crop",Choice(SHORTCUTS);
8 key_undo:usize=23.,"Undo",Choice(SHORTCUTS);
8 key_redo:usize=24.,"Redo",Choice(SHORTCUTS);
8 key_next:usize=29.,"Next page",Choice(SHORTCUTS);
8 key_prev:usize=30.,"Previous page",Choice(SHORTCUTS);
8 key_next_doc:usize=32.,"Next file",Choice(SHORTCUTS);
8 key_prev_doc:usize=31.,"Previous file",Choice(SHORTCUTS);
8 key_exit:usize=33.,"Exit Reader",Choice(SHORTCUTS);
10 update_check:bool=1.,"Check for updates at launch",Toggle;
}

impl Settings {
    pub fn serialize(&self) -> String {
        ITEMS
            .iter()
            .map(|item| format!("{} = {}\n", item.key, self.get(item.key)))
            .collect()
    }
    pub fn parse(text: &str) -> Option<Self> {
        let mut out = Self::default();
        let mut count = 0;
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = if key.trim() == "theme_light" {
                "theme"
            } else {
                key.trim()
            };
            if let Some(item) = ITEMS.iter().find(|i| i.key == key) {
                let number = value.trim().parse::<f32>().ok()?;
                if !number.is_finite() {
                    return None;
                }
                out.set(item, number);
                count += 1;
            }
        }
        (count > 0 && !out.clash()).then_some(out)
    }
}
impl Lumo {
    pub(super) fn show_prefs(&mut self, group: usize) {
        self.dialog = Dialog {
            open: true,
            category: group,
            ..Default::default()
        };
        self.sliding = false;
    }
    fn transfer(&mut self, export: bool) {
        let picker = rfd::FileDialog::new().add_filter("Lumo preferences", &["conf"]);
        if export {
            if let Some(path) = picker.set_file_name("lumo-settings.conf").save_file() {
                self.dialog.notice = match std::fs::write(path, self.prefs.serialize()) {
                    Ok(_) => "Settings exported".into(),
                    Err(e) => e.to_string(),
                };
            }
        } else if let Some(path) = picker.pick_file() {
            if let Some(new) = std::fs::read_to_string(path)
                .ok()
                .and_then(|t| Settings::parse(&t))
            {
                self.prefs = new;
                self.dialog.notice = "Settings imported".into();
            } else {
                self.dialog.notice = "Invalid settings file".into()
            }
        }
    }
    pub(super) fn preferences(&mut self, ctx: &egui::Context) {
        if !self.dialog.open {
            return;
        }
        let before = self.prefs.clone();
        let w = (ctx.content_rect().width() - 48.).clamp(300., 720.);
        let h = (ctx.content_rect().height() - 155.).clamp(140., 436.);
        let modal = egui::Modal::new(egui::Id::unique("preferences"))
            .backdrop_color(Color32::from_black_alpha(58))
            .show(ctx, |outer| {
                // Center the frame on its own width, independent of child layout
                // rounding and the animated scrollbar at fractional display scales.
                let mut body = outer.new_child(egui::UiBuilder::new().max_rect(
                    Rect::from_min_size(outer.cursor().min, Vec2::new(w, h + 128.)),
                ));
                let ui = &mut body;
                ui.set_width(w);
                ui.spacing_mut().button_padding = Vec2::new(10., 5.);
                ui.spacing_mut().interact_size.y = 26.;
                ui.spacing_mut().item_spacing = Vec2::new(8., 6.);
                ui.horizontal(|ui| {
                    ui.label(heading("Preferences").heading());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.dialog.query)
                                .desired_width(190.)
                                .hint_text("Search settings…"),
                        );
                    });
                });
                ui.separator();
                let query = self.dialog.query.trim().to_lowercase();
                if w < 580. {
                    egui::ComboBox::from_id_salt("section").show_index(
                        ui,
                        &mut self.dialog.category,
                        CATEGORIES.len(),
                        |i| CATEGORIES[i].0,
                    );
                }
                ui.horizontal_top(|ui| {
                    ui.set_height(h);
                    if w >= 580. {
                        ui.allocate_ui_with_layout(
                            Vec2::new(166., h),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ScrollArea::vertical()
                                    .id_salt("categories")
                                    .max_height(h)
                                    .show(ui, |ui| {
                                        for (idx, &(name, icon)) in CATEGORIES.iter().enumerate() {
                                            if desktop::item(
                                                ui,
                                                icon,
                                                name,
                                                156.,
                                                self.dialog.category == idx && query.is_empty(),
                                                false,
                                            )
                                            .clicked()
                                            {
                                                self.dialog.category = idx;
                                                self.dialog.query.clear();
                                                self.dialog.notice.clear();
                                            }
                                        }
                                    });
                            },
                        );
                        ui.separator();
                    }
                    ui.vertical(|ui| {
                        ui.set_min_height(h);
                        // Overlay the bar in a permanent gutter, even on short pages.
                        ui.spacing_mut().scroll.floating = true;
                        ui.spacing_mut().scroll.floating_allocated_width = 0.;
                        ui.spacing_mut().scroll.floating_width = 4.;
                        let mut matches = 0;
                        ScrollArea::vertical()
                            .id_salt(("page", self.dialog.category, !query.is_empty()))
                            .max_height(h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.set_width((ui.available_width() - 12.).max(1.));
                                ui.spacing_mut().item_spacing.y = 4.;
                                for (g, &(name, _)) in CATEGORIES.iter().enumerate() {
                                    if query.is_empty() && g != self.dialog.category {
                                        continue;
                                    }
                                    let group_match =
                                        query.is_empty() || name.to_lowercase().contains(&query);
                                    let mut has_heading = false;
                                    for item in ITEMS.iter().filter(|i| {
                                        i.group == g
                                            && (group_match
                                                || i.name.to_lowercase().contains(&query))
                                    }) {
                                        if !has_heading {
                                            ui.label(heading(name).size(17.));
                                            ui.separator();
                                            has_heading = true;
                                        }
                                        matches += 1;
                                        if query.is_empty() {
                                            let section = match item.key {
                                                "fit_mode" => "Zoom options",
                                                "chrome_hide_secs" => "Fullscreen",
                                                "slide_secs" => "Slideshow",
                                                "reader_fit" => "Page layout",
                                                "progress_edge" => "Appearance",
                                                "theme" => "Theme",
                                                "ui_scale" => "Interface",
                                                "autoscroll_speed" => "Scrolling",
                                                "edges" => "Browsing",
                                                "confirm_save" => "Original files",
                                                "key_fit" => "Viewer",
                                                "key_left" => "Editing",
                                                "key_next" => "Navigation",
                                                _ => "",
                                            };
                                            if !section.is_empty() {
                                                ui.add_space(15.);
                                                ui.label(heading(section));
                                                ui.separator();
                                            }
                                        }
                                        if item.key=="light_accent" {
                                            ui.horizontal_wrapped(|ui|{
                                                ui.label("Accent palette");
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                                                    ui.add_space(30.);
                                                    for (name,light,dark) in [
                                                        ("Rose",0xa32353,0xff92b8),("Amber",0x915300,0xffc268),
                                                        ("Mint",0x006958,0x60dfbc),("Teal",0x006886,0x64d5ed),
                                                        ("Violet",0x6737bd,0xc4a1ff),("Sky",0x195e9c,0x8ec9ff)
                                                    ] {
                                                        let (r,res)=ui.allocate_exact_size(Vec2::splat(26.),egui::Sense::click());
                                                        let selected=self.prefs.light_accent==light && self.prefs.accent_color==dark;
                                                        ui.painter().circle_filled(r.center(),9.,Self::bg_color(if ui.visuals().dark_mode {dark}else{light}));
                                                        if selected || res.hovered() {ui.painter().circle_stroke(r.center(),12.,egui::Stroke::new(if selected {2.}else{1.},ui.visuals().text_color()));}
                                                        if res.on_hover_text(format!("{name} · Set light and dark accents")).clicked(){
                                                            self.prefs.light_accent=light;
                                                            self.prefs.accent_color=dark;
                                                        }
                                                    }
                                                });
                                            });
                                        }
                                        let mut v = self.prefs.get(item.key);
                                        let enabled = match item.key {
                                            "zoom_overlay_size" | "indicator_time" => {
                                                self.prefs.zoom_indicator
                                            }
                                            "cover" => self.prefs.read_mode == 2,
                                            _ => true,
                                        };
                                        ui.add_enabled_ui(enabled, |ui| item.draw(ui, &mut v));
                                        self.prefs.set(item, v);
                                    }
                                    if group_match {
                                        matches += 1;
                                        if !has_heading {
                                            ui.label(heading(name).size(17.));
                                            ui.separator();
                                        }
                                        self.extra_settings(ui, g);
                                    }
                                }
                                if matches == 0 {
                                    ui.weak("No matching settings");
                                }
                            });
                    });
                });
                let (_, divider) = ui.allocate_space(Vec2::new(w, 1.));
                ui.painter().hline(
                    divider.x_range(),
                    divider.center().y,
                    ui.visuals().window_stroke,
                );
                ui.add_space(2.);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(query.is_empty(), egui::Button::new("Reset category"))
                        .clicked()
                    {
                        for i in ITEMS.iter().filter(|i| i.group == self.dialog.category) {
                            self.prefs.set(i, i.default);
                        }
                        self.dialog.query.clear();
                    }
                    if w > 580. && ui.button("Restore defaults").clicked() {
                        self.prefs = Settings::default();
                        self.dialog.notice = "Defaults restored".into();
                    }
                    if ui.button("Import…").clicked() {
                        self.transfer(false);
                    }
                    if ui.button("Export…").clicked() {
                        self.transfer(true);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if desktop::item(ui, Icon::Check, "Done", 86., true, true).clicked() {
                            self.dialog.open = false;
                        }
                    });
                });
                outer.allocate_space(Vec2::new(w, ui.min_rect().height() + 2.));
            });
        if !self.dialog.notice.is_empty() {
            egui::Area::new(egui::Id::unique("prefs-notice"))
                .order(egui::Order::Tooltip)
                .anchor(Align2::CENTER_BOTTOM, [0., -8.])
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.label(&self.dialog.notice);
                    });
                });
        }
        if modal.should_close() {
            self.dialog.open = false;
        }
        if self.prefs.clash() {
            self.prefs = before.clone();
            self.dialog.notice = "Shortcut already in use".into();
        }
        if before != self.prefs {
            if self.dialog.notice == "Shortcut already in use" {
                self.dialog.notice.clear();
            }
            self.desktop.histogram = None;
            self.desktop.recent.truncate(self.prefs.history_limit);
            if before.reader_width != self.prefs.reader_width {
                self.desktop.width = self.prefs.reader_width / 100.;
            }
            if before.gap != self.prefs.gap {
                self.desktop.gap = self.prefs.gap;
            }
            if before.linked != self.prefs.linked {
                self.desktop.linked = self.prefs.linked;
            }
            self.configure_theme(ctx, before.theme != self.prefs.theme);
        }
        if !self.dialog.open {
            self.save_settings();
        }
    }
    fn extra_settings(&mut self, ui: &mut Ui, g: usize) {
        ui.add_space(8.);
        match g {
            0 => {
                if ui.button("Clear session history").clicked() {
                    self.desktop.recent.clear();
                }
            }
            1 => {
                if ui.button("Reset workspace layout").clicked() {
                    self.desktop.library = true;
                    self.panel_open = true;
                    self.desktop.strip = true;
                }
            }
            4 => {
                ui.weak(
                    "Hold ↑ or ↓ to scroll. Changes to width and gap also apply to the open comic.",
                );
            }
            7 => {
                ui.add_space(14.);
                ui.label(heading("Performance presets"));
                ui.separator();
                ui.add_space(8.);
                ui.horizontal_wrapped(|ui| {
                    for (name, mb, low) in [
                        ("Eco", 64., true),
                        ("Balanced", 128., false),
                        ("Performance", 512., false),
                    ] {
                        let selected = self.prefs.low_memory == low && self.prefs.cache_mb == mb;
                        if ui
                            .add(egui::Button::new(name).selected(selected))
                            .on_hover_text(format!("{mb} MB image cache"))
                            .clicked()
                        {
                            self.prefs.low_memory = low;
                            self.prefs.cache_mb = mb;
                        }
                    }
                });
                ui.add_space(16.);
                ui.label(heading("Cache usage"));
                ui.separator();
                ui.label(format!(
                    "Decoded images · {:.1} MB",
                    self.cache_bytes as f32 / 1048576.
                ));
                ui.add_space(6.);
                if ui.button("Clear thumbnail cache").clicked() {
                    self.desktop.previews.clear();
                }
            }
            9 => {
                if let Some(path) = Self::config_path() {
                    ui.weak("Settings file");
                    ui.label(path.display().to_string());
                    if ui.button("Copy path").clicked() {
                        ui.ctx().copy_text(path.display().to_string());
                    }
                }
                ui.separator();
                ui.label(heading("Supported image formats"));
                ui.label(crate::archive::ALL_EXTS.join(" · "));
                #[cfg(windows)]
                if ui.button("Open Windows Default Apps").clicked() {
                    let _ = std::process::Command::new("explorer.exe")
                        .arg("ms-settings:defaultapps")
                        .spawn();
                }
            }
            10 => {
                ui.label(format!("lumo {}", env!("CARGO_PKG_VERSION")));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Check now").clicked() {
                        self.start_update_check(ui.ctx());
                        self.dialog.open = false;
                    }
                    if ui.button("Release notes").clicked() {
                        crate::update::open_releases_page();
                    }
                });
            }
            _ => {}
        }
    }
}
#[test]
fn preferences_round_trip() {
    let mut a = Settings::default();
    a.autoscroll_speed = 0.45;
    a.theme = 1;
    assert_eq!(Settings::parse(&a.serialize()), Some(a));
    assert!(Settings::parse("cache_mb = NaN").is_none());
    assert_eq!(Settings::parse("cache_mb = 99999").unwrap().cache_mb, 2048.);
}

const SHORTCUTS: &[&str] = &[
    "Ctrl+A",
    "Ctrl+B",
    "Ctrl+D",
    "Ctrl+E",
    "Ctrl+G",
    "Ctrl+H",
    "Ctrl+I",
    "Ctrl+J",
    "Ctrl+K",
    "Ctrl+L",
    "Ctrl+M",
    "Ctrl+N",
    "Ctrl+O",
    "Ctrl+P",
    "Ctrl+R",
    "Ctrl+T",
    "Ctrl+U",
    "Ctrl+V",
    "Ctrl+W",
    "Ctrl+,",
    "Ctrl+S",
    "Ctrl+Shift+S",
    "Ctrl+C",
    "Ctrl+Z",
    "Ctrl+Y",
    "Ctrl+Shift+X",
    "0",
    "1",
    "F11",
    "Right",
    "Left",
    "Ctrl+Up",
    "Ctrl+Down",
    "Esc",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F12",
];
impl Settings {
    pub(super) fn bindings(&self) -> [(Action, usize); 21] {
        [
            (Action::Preferences, self.key_prefs),
            (Action::Save, self.key_save),
            (Action::SaveAs, self.key_copy_as),
            (Action::Copy, self.key_copy),
            (Action::Undo, self.key_undo),
            (Action::Redo, self.key_redo),
            (Action::Crop, self.key_crop),
            (Action::Fit, self.key_fit),
            (Action::Zoom100, self.key_actual),
            (Action::Fullscreen, self.key_full),
            (Action::Next, self.key_next),
            (Action::Prev, self.key_prev),
            (Action::PrevDoc, self.key_prev_doc),
            (Action::NextDoc, self.key_next_doc),
            (Action::LeaveReader, self.key_exit),
            (Action::Panel, self.key_panel),
            (Action::FlipH, self.key_flip_h),
            (Action::RotateL, self.key_left),
            (Action::Open, self.key_open),
            (Action::RotateR, self.key_right),
            (Action::FlipV, self.key_flip_v),
        ]
    }
    pub(super) fn binding(&self, a: Action) -> Option<&'static str> {
        self.bindings()
            .into_iter()
            .find(|(action, _)| *action == a)
            .map(|(_, i)| SHORTCUTS[i])
    }
    pub(super) fn pressed(&self, input: &egui::InputState) -> Option<Action> {
        input.events.iter().find_map(|event| {
            let egui::Event::Key {
                key,
                pressed: true,
                modifiers: m,
                ..
            } = event
            else {
                return None;
            };
            if m.alt {
                return None;
            }
            self.bindings().into_iter().find_map(|(action, index)| {
                let name = SHORTCUTS[index];
                if name.contains("Ctrl+") != (m.ctrl || m.command)
                    || name.contains("Shift+") != m.shift
                {
                    return None;
                }
                (*key == Key::from_name(name.rsplit('+').next()?)?).then_some(action)
            })
        })
    }
    fn clash(&self) -> bool {
        let keys = self.bindings();
        keys.iter()
            .enumerate()
            .any(|(i, (_, k))| keys[..i].iter().any(|(_, v)| v == k))
    }
}
#[test]
fn key_conflicts() {
    let mut p = Settings::default();
    assert!(!p.clash());
    p.key_panel = p.key_open;
    assert!(p.clash());
    assert!(Settings::parse(&p.serialize()).is_none());
}

#[test]
fn shortcut_choices_are_valid() {
    for chord in SHORTCUTS {
        assert!(
            Key::from_name(chord.rsplit('+').next().unwrap()).is_some(),
            "{chord}"
        );
    }
    assert_eq!(Settings::parse("theme_light = 1").unwrap().theme, 1);
}

#[test]
fn frosted_palette_round_trip() {
    let settings =
        Settings::parse("theme = 5\nlight_accent = 6764477\naccent_color = 12886527").unwrap();
    assert_eq!(settings.theme, 5);
    assert_eq!(Settings::parse(&settings.serialize()), Some(settings));
}
