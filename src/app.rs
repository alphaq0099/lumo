//! The egui application: single window, selection-bounded navigation,
//! zoom/pan, crop/rotate/flip/adjust editing, saving.

use crate::decode::{self, PageKey};
use crate::doc::{self, Document};
use crate::edit::{self, EditOp};
use crate::icons;
use crate::save::Adjust;
use egui::{Align2, Area, CentralPanel, Color32, ColorImage, Frame, Key, Panel, Pos2, Rect, Vec2};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::Instant;

type Tex = egui::TextureHandle;

/// In-flight wheel-zoom animation: scale/pan blend from the old value to the
/// current target (`self.zoom` / `self.pan`).
#[derive(Clone, Copy, Debug)]
struct ZoomAnim {
    from_scale: f32,
    from_pan: Vec2,
    t: f32,
}

const ZOOM_ANIM_SPEED: f32 = 16.0; // ~0.19 s to settle

#[derive(Clone, Copy, Debug, PartialEq)]
enum Zoom {
    Fit,
    Scale(f32),
}

struct Entry {
    original: Option<Arc<image::DynamicImage>>,
    failed: Option<String>,
    #[allow(dead_code)] // rebuilt on demand in prepare(); cached for speed
    edited: Option<(String, Arc<image::DynamicImage>)>,
    texture: Option<Tex>,
    tex_sig: Option<String>,
    /// Pixel size of the uploaded texture (may be a downscaled preview while
    /// the image is displayed small; see `prepare`).
    tex_dims: Option<(u32, u32)>,
    /// Decoded pixel dimensions, for memory accounting.
    dims: Option<(u32, u32)>,
    /// Where the pixels came from, so a dropped `original` can be re-decoded.
    source: Option<doc::PageSource>,
}

impl Entry {
    fn empty() -> Self {
        Self {
            original: None,
            failed: None,
            edited: None,
            texture: None,
            tex_sig: None,
            tex_dims: None,
            dims: None,
            source: None,
        }
    }

    /// Rough resident cost: the decoded pixels (if still held), the edited
    /// copy (if cached) and the GPU texture (at its *uploaded* size — a
    /// preview is far smaller than the source image).
    fn approx_bytes(&self) -> usize {
        let bytes = |w: u32, h: u32| (w as usize) * (h as usize) * 4;
        let mut b = 64;
        if let Some((w, h)) = self.dims {
            if self.original.is_some() {
                b += bytes(w, h);
            }
        }
        if let Some((_, img)) = self.edited.as_ref() {
            b += bytes(img.width(), img.height());
        }
        if let Some((w, h)) = self.tex_dims {
            if self.texture.is_some() {
                b += bytes(w, h);
            }
        }
        b
    }
}

/// Soft ceiling for the decoded-page cache. Pages are cheap to re-decode from
/// local files, so evict rather than grow without bound.

/// Largest useful texture size for the current screen scale: next power of
/// two (≥128) covering `need_w` physical pixels, keeping the aspect ratio and
/// never exceeding the source. Used so a 4096×4096 photo shown in a 900 px
/// window uploads/keeps a ~1024 px texture instead of a 67 MB one.
fn preview_tex_dims(base: (u32, u32), need_w: f32) -> (u32, u32) {
    let (w, h) = base;
    if w <= 1 || h <= 1 || !need_w.is_finite() {
        return base;
    }
    // At (or near) 1:1 and beyond: use the real pixels.
    if need_w >= w as f32 * 0.85 {
        return base;
    }
    let mut p = 128u32;
    while (p as f32) < need_w && p < w {
        p = p.saturating_mul(2);
    }
    if p >= w {
        return base;
    }
    let th = ((h as f64) * (p as f64) / (w as f64)).round().max(1.0) as u32;
    (p, th.min(h))
}

/// Build the egui texture buffer for `img` at `target` size. Avoids the extra
/// full-size RGBA copy `DynamicImage::to_rgba8` makes for the common 8-bit
/// formats; downscaling uses the fast integer box filter.
fn color_image_for(img: &image::DynamicImage, target: (u32, u32)) -> ColorImage {
    let (w, h) = (img.width().max(1), img.height().max(1));
    let (tw, th) = (target.0.max(1).min(w), target.1.max(1).min(h));
    if tw != w || th != h {
        let small = image::imageops::thumbnail(img, tw, th);
        let (sw, sh) = (small.width(), small.height());
        return rgba_to_color_image(sw, sh, small.as_raw());
    }
    match img {
        image::DynamicImage::ImageRgb8(buf) => {
            let raw = buf.as_raw();
            let n = (w as usize) * (h as usize);
            let mut pixels: Vec<Color32> = Vec::with_capacity(n);
            for p in raw.chunks_exact(3) {
                pixels.push(Color32::from_rgb(p[0], p[1], p[2]));
            }
            ColorImage::new([w as usize, h as usize], pixels)
        }
        image::DynamicImage::ImageRgba8(buf) => rgba_to_color_image(w, h, buf.as_raw()),
        _ => {
            let rgba = img.to_rgba8();
            ColorImage::from_rgba_unmultiplied(
                [rgba.width() as usize, rgba.height() as usize],
                rgba.as_raw().as_slice(),
            )
        }
    }
}

fn rgba_to_color_image(w: u32, h: u32, raw: &[u8]) -> ColorImage {
    let n = (w as usize) * (h as usize);
    let mut pixels: Vec<Color32> = Vec::with_capacity(n);
    for p in raw.chunks_exact(4) {
        if p[3] == 255 {
            pixels.push(Color32::from_rgb(p[0], p[1], p[2]));
        } else {
            pixels.push(Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3]));
        }
    }
    ColorImage::new([w as usize, h as usize], pixels)
}

/// Version of the on-disk settings layout. Older configs have no version
/// line, which lets changed defaults apply once after an update.
const CONFIG_REV: f32 = 1.0;

/// Shorten a file name without splitting UTF-8 characters.
fn truncate_file_name(name: &str, limit: usize) -> String {
    let mut chars = name.chars();
    let prefix: String = chars.by_ref().take(limit).collect();
    if chars.next().is_some() {
        format!("{prefix}...")
    } else {
        prefix
    }
}

mod desktop;
mod preferences;
mod reader;
mod style;
mod window;

#[derive(Clone, Copy)]
enum Reapply {
    Op(EditOp),
    Preview(Adjust),
}

pub struct Lumo {
    redo: HashMap<PageKey, Vec<Reapply>>,
    prefs: preferences::Settings,
    dialog: preferences::Dialog,
    fade: Option<Box<style::Fade>>,
    light: bool,
    desktop: desktop::Desktop,
    docs: Vec<Document>,
    cur_doc: usize,
    cur_page: usize,

    worker_tx: mpsc::Sender<decode::Request>,
    worker_rx: mpsc::Receiver<decode::Reply>,
    pending: HashSet<PageKey>,
    cache: HashMap<PageKey, Entry>,
    cache_order: Vec<PageKey>,
    cache_bytes: usize,
    /// Pages dropped by the cache cap. Prefetching them again would just
    /// decode them into an immediate eviction, so skip them until the page
    /// changes (or the cache setting is adjusted).
    prefetch_blocked: HashSet<PageKey>,

    edits: HashMap<PageKey, Vec<EditOp>>,
    adjust: Adjust, // live-preview slider values

    zoom: Zoom,
    pan: Vec2,
    zoom_anim: Option<ZoomAnim>,
    /// When the big zoom-percentage overlay was last triggered (it fades
    /// out after a moment).
    zoom_flash: Option<Instant>,
    last_avail: Rect,
    fullscreen: bool,
    fs_was_maximized: bool,
    fs_pending: Option<(bool, u8)>,
    /// Fullscreen chrome auto-hide: show bars until this instant after the
    /// last mouse move (None while not fullscreen).
    chrome_until: Option<std::time::Instant>,
    last_pointer: Option<Pos2>,
    /// Animated bar visibility 1 = shown, 0 = hidden (fullscreen only).
    chrome_anim: f32,
    /// While set and in the future, keep repainting every frame to flush
    /// stale/torn frames after a window resize (e.g. fullscreen toggles).
    repaint_until: Option<std::time::Instant>,
    /// View size of the previous frame, to detect viewport resizes.
    last_view_size: Vec2,
    // --- slideshow ---
    sliding: bool,
    slide_next: Option<Instant>,
    /// Wheel-line accumulator for the wheel-pages mode.
    wheel_page_acc: f32,
    cursor_until: Option<Instant>,
    startup_done: bool,
    /// Window rect to persist (windowed mode only).
    win_rect: Option<Rect>,
    /// Close-time save has already happened.
    exit_saved: bool,
    update_rx: Option<std::sync::mpsc::Receiver<crate::update::Msg>>,
    update_state: UpdateState,
    /// Exe path the new binary was written to (captured before the swap).
    update_exe: Option<std::path::PathBuf>,

    /// Natural panel heights, measured in windowed mode, used to animate.
    top_full_h: f32,
    status_full_h: f32,

    panel_open: bool,
    crop_mode: bool,
    crop_start: Option<Pos2>, // drag start in image coords
    crop_rect: Option<Rect>,  // finalized, image coords

    toast: Option<(String, Instant)>,
    flash: Option<(String, Instant)>,
    /// Window has been fitted to the monitor at least once.
    mon_clamped: bool,
    /// The lumo logo, uploaded lazily the first time it is drawn.
    logo_tex: Option<Tex>,
}

/// Progress of the update check / download, shown in the ⚙ menu.
#[derive(Clone, PartialEq)]
enum UpdateState {
    Idle,
    Checking,
    Latest,
    Available {
        version: String,
        url: String,
        size: u64,
    },
    Downloading {
        done: u64,
        total: u64,
    },
    Ready,
    Failed(String),
}

enum Prepared {
    /// Nothing open: show the app-name splash.
    Empty,
    Loading,
    Failed(String),
    Ready {
        texture: Tex,
        #[allow(dead_code)] // future: overlays while the image is under adjustment
        edited: bool,
    },
}

impl Lumo {
    /// Read the remembered window rect from the config for main.rs to apply
    /// when CREATING the window (applied there, not via commands, because the
    /// viewport builder re-asserts its own size every frame otherwise).
    pub fn win_rect_from_conf() -> Option<(Pos2, Vec2)> {
        if Lumo::load_setting("remember_win", 1.0) < 0.5 {
            return None;
        }
        let x = Lumo::load_setting("win_x", 0.0);
        let y = Lumo::load_setting("win_y", 0.0);
        let w = Lumo::load_setting("win_w", 0.0);
        let h = Lumo::load_setting("win_h", 0.0);
        if w > 100.0 && h > 100.0 {
            Some((Pos2::new(x, y), Vec2::new(w, h)))
        } else {
            None
        }
    }

    pub fn new(docs: Vec<Document>) -> Self {
        let (worker_tx, worker_rx) = decode::spawn();
        // Reopening the previous session is opt-in and off by default. Configs
        // written before CONFIG_REV existed had the old default saved as on,
        // so ignore their reopen_last value once and start with it off.
        let reopen_last = Self::load_setting("config_rev", 0.0) >= CONFIG_REV
            && Self::load_setting("reopen_last", 0.0) >= 0.5;
        let mut prefs = Self::config_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| preferences::Settings::parse(&s))
            .unwrap_or_default();
        prefs.reopen_last = reopen_last;
        let docs = if docs.is_empty() && reopen_last {
            Self::load_last_session()
        } else {
            docs
        };
        if !reopen_last {
            // Disabled (or ignored from an older config): drop any stale
            // saved session so it cannot resurface later.
            Self::clear_last_session();
        }
        // Window geometry is applied in main.rs before the window is created
        // (win_rect_from_conf); no restore commands needed here.
        let win_rect = Self::win_rect_from_conf().map(|(pos, size)| Rect::from_min_size(pos, size));
        Self {
            desktop: {
                let mut d = desktop::Desktop::new(&docs);
                d.reader &= prefs.auto_reader;
                d.width = prefs.reader_width / 100.;
                d.gap = prefs.gap;
                d.linked = prefs.linked;
                d
            },
            prefs,
            dialog: Default::default(),
            fade: None,
            light: false,
            panel_open: docs.is_empty(),
            docs,
            cur_doc: 0,
            cur_page: 0,
            worker_tx,
            worker_rx,
            pending: HashSet::new(),
            cache: HashMap::new(),
            cache_order: Vec::new(),
            cache_bytes: 0,
            prefetch_blocked: HashSet::new(),
            edits: HashMap::new(),
            redo: HashMap::new(),
            adjust: Adjust::default(),
            zoom: Zoom::Fit,
            pan: Vec2::ZERO,
            zoom_anim: None,
            zoom_flash: None,
            last_avail: Rect::from_min_size(Pos2::ZERO, Vec2::splat(600.0)),
            fullscreen: false,
            fs_was_maximized: false,
            fs_pending: None,
            chrome_until: None,
            last_pointer: None,
            chrome_anim: 1.0,
            repaint_until: None,
            last_view_size: Vec2::ZERO,
            sliding: false,
            slide_next: None,
            wheel_page_acc: 0.0,
            cursor_until: None,
            startup_done: false,

            win_rect,
            exit_saved: false,
            update_rx: None,
            update_state: UpdateState::Idle,
            update_exe: None,
            top_full_h: 88.0,
            status_full_h: 30.0,
            crop_mode: false,
            crop_start: None,
            crop_rect: None,
            toast: None,
            flash: None,
            mon_clamped: false,
            logo_tex: None,
        }
    }

    /// Upload the embedded lumo logo once and reuse the texture.
    fn logo_texture(&mut self, ctx: &egui::Context) -> Option<egui::TextureId> {
        if self.logo_tex.is_none() {
            if let Ok(icon) =
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo-256.png"))
            {
                // The welcome mark sits directly on the canvas. Keep the OS icon untouched.
                let mut icon = icon;
                for px in icon.rgba.chunks_exact_mut(4) {
                    px[3] = px[3].min(px[0]);
                    px[..3].fill(255);
                }
                let img = ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                );
                self.logo_tex =
                    Some(ctx.load_texture("lumo-logo", img, egui::TextureOptions::LINEAR));
            }
        }
        self.logo_tex.as_ref().map(|t| t.id())
    }

    // ------------------------------------------------------- navigation

    fn doc(&self) -> Option<&Document> {
        self.docs.get(self.cur_doc)
    }

    fn key(&self) -> PageKey {
        (self.cur_doc, self.cur_page)
    }

    fn pages(&self) -> usize {
        self.doc().map(|d| d.pages.len()).unwrap_or(0)
    }

    /// Cleanup when the shown page changes (keeps zoom when the setting says so).
    fn page_changed(&mut self) {
        self.desktop.compare = false;
        self.zoom_flash = None;
        self.desktop.histogram = None;
        self.desktop.resize = None;
        // A new page means new neighbours: pages the cache cap blocked for
        // prefetching may be worth a fresh attempt now.
        self.prefetch_blocked.clear();
        if self.prefs.remember_zoom {
            self.crop_mode = false;
            self.crop_start = None;
            self.crop_rect = None;
            self.adjust = Adjust::default();
        } else {
            self.reset_view();
        }
        // Manual navigation restarts the slideshow timer.
        if self.sliding {
            self.slide_next = Some(
                Instant::now() + std::time::Duration::from_secs_f32(self.prefs.slide_secs.max(0.5)),
            );
        }
    }

    fn goto(&mut self, doc: usize, page: usize) {
        self.commit_adjust();
        self.cur_doc = doc.min(self.docs.len().saturating_sub(1));
        let pmax = self
            .docs
            .get(self.cur_doc)
            .map(|d| d.pages.len())
            .unwrap_or(1);
        self.cur_page = if pmax == 0 { 0 } else { page.min(pmax - 1) };
        self.page_changed();
    }

    fn reset_view(&mut self) {
        self.zoom = Zoom::Fit;
        self.pan = Vec2::ZERO;
        self.zoom_anim = None;
        self.zoom_flash = None;
        self.crop_mode = false;
        self.crop_start = None;
        self.crop_rect = None;
    }

    /// Switch to 100% with the image centered in the viewport (the pan is
    /// then within the clamp range either way: centered when it fits,
    /// mid-range when it overflows).
    fn enter_zoom100(&mut self, ctx: &egui::Context) {
        self.zoom = Zoom::Scale(1.0);
        self.zoom_anim = None;
        self.zoom_flash = Some(Instant::now());
        let avail = self.last_avail;
        if let Some(px) = self.best_texture_size(ctx) {
            self.pan = (avail.size() - Vec2::new(px.x, px.y)) / 2.0;
        } else {
            self.pan = Vec2::ZERO;
        }
    }

    // ------------------------------------------------------- smooth zoom

    /// Advance the wheel-zoom animation one frame and returns nothing;
    /// the displayed values are read through `zoom_display`.
    fn zoom_tick(&mut self, ctx: &egui::Context) {
        if let Some(a) = self.zoom_anim.as_mut() {
            let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.05);
            a.t += dt * ZOOM_ANIM_SPEED;
            if a.t >= 1.0 {
                self.zoom_anim = None;
            }
        }
        // The animation needs frames to advance even while the zoom-percentage
        // overlay is simply holding still.
        if self.zoom_anim.is_some() {
            ctx.request_repaint();
        }
    }

    /// Displayed (scale, pan), blending the animation if one is running.
    fn zoom_display(&self, fit: f32) -> (f32, Vec2) {
        let (ts, tp) = match self.zoom {
            Zoom::Fit => (fit, Vec2::ZERO),
            Zoom::Scale(s) => (s, self.pan),
        };
        let Some(a) = self.zoom_anim else {
            return (ts, tp);
        };
        // ease-out cubic for a natural settle
        let t = 1.0 - (1.0 - a.t).powi(3);
        (
            a.from_scale + (ts - a.from_scale) * t,
            a.from_pan + (tp - a.from_pan) * t,
        )
    }

    /// Start a new animation from wherever we are displayed right now.
    fn zoom_anim_start(&mut self, fit: f32) {
        let (s, p) = self.zoom_display(fit);
        self.zoom_anim = Some(ZoomAnim {
            from_scale: s,
            from_pan: p,
            t: 0.0,
        });
    }

    // ------------------------------------------------------- settings

    fn config_path() -> Option<std::path::PathBuf> {
        if let Some(v) = std::env::var_os("LUMO_CONFIG") {
            if !v.is_empty() {
                return Some(std::path::PathBuf::from(v));
            }
        }
        if cfg!(windows) {
            let appdata = std::env::var_os("APPDATA")?;
            return Some(
                std::path::PathBuf::from(appdata)
                    .join("lumo")
                    .join("lumo.conf"),
            );
        }
        let dir = match std::env::var_os("XDG_CONFIG_HOME") {
            Some(v) if !v.is_empty() => std::path::PathBuf::from(v),
            _ => match std::env::var_os("HOME") {
                Some(h) => std::path::PathBuf::from(h).join(".config"),
                None => return None,
            },
        };
        Some(std::path::PathBuf::from(dir).join("lumo").join("lumo.conf"))
    }

    fn load_setting(key: &str, default: f32) -> f32 {
        let Some(path) = Self::config_path() else {
            return default;
        };
        match std::fs::read_to_string(&path) {
            Ok(txt) => {
                for line in txt.lines() {
                    if let Some(v) = line.strip_prefix(key) {
                        let v = v.trim().trim_start_matches('=').trim();
                        if let Ok(p) = v.parse::<f32>() {
                            return p;
                        }
                    }
                }
                default
            }
            Err(_) => default,
        }
    }

    fn save_settings(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let r = self.win_rect.unwrap_or(Rect::ZERO);
        let txt = format!(
            "config_rev = {CONFIG_REV}\nwin_x = {}\nwin_y = {}\nwin_w = {}\nwin_h = {}\n{}",
            r.left(),
            r.top(),
            r.width(),
            r.height(),
            self.prefs.serialize()
        );
        let _ = std::fs::write(&path, txt);
    }

    /// Save the currently open files for the next session (one path per line).
    fn save_last_session(&self) {
        let Some(cfg) = Self::config_path() else {
            return;
        };
        let Some(dir) = cfg.parent() else { return };
        let _ = std::fs::create_dir_all(dir);
        let mut txt = String::new();
        let mut seen = std::collections::HashSet::new();
        for d in &self.docs {
            if self.is_reader_only(&d.path) {
                continue;
            }
            let p = d.path.to_string_lossy().to_string();
            if !p.is_empty() && seen.insert(p.clone()) {
                txt.push_str(&p);
                txt.push('\n');
            }
        }
        let _ = std::fs::write(dir.join("last.txt"), txt);
    }

    /// Drop the saved session once reopening is disabled.
    fn clear_last_session() {
        let Some(cfg) = Self::config_path() else {
            return;
        };
        let Some(dir) = cfg.parent() else { return };
        let _ = std::fs::remove_file(dir.join("last.txt"));
    }

    fn load_last_session() -> Vec<Document> {
        let Some(cfg) = Self::config_path() else {
            return Vec::new();
        };
        let Some(dir) = cfg.parent() else {
            return Vec::new();
        };
        let Ok(txt) = std::fs::read_to_string(dir.join("last.txt")) else {
            return Vec::new();
        };
        txt.lines()
            .filter_map(|l| {
                let p = Path::new(l);
                (p.is_file()).then(|| p.to_path_buf())
            })
            .take(2000)
            .map(|p| doc::expand(&p))
            .collect()
    }

    fn next_page(&mut self) {
        self.commit_adjust();
        if self.cur_page + 1 < self.pages() {
            self.cur_page += 1;
            self.page_changed();
        } else if self.cur_doc + 1 < self.docs.len() {
            self.goto(self.cur_doc + 1, 0);
        } else if self.prefs.wrap && !self.docs.is_empty() {
            self.goto(0, 0);
        }
    }

    fn prev_page(&mut self) {
        self.commit_adjust();
        if self.cur_page > 0 {
            self.cur_page -= 1;
            self.page_changed();
        } else if !self.docs.is_empty() && (self.cur_doc > 0 || self.prefs.wrap) {
            let d = (self.cur_doc + self.docs.len() - 1) % self.docs.len();
            let n = self.docs.get(d).map(|x| x.pages.len()).unwrap_or(1);
            self.goto(d, n.saturating_sub(1));
        }
    }

    fn next_doc(&mut self) {
        if self.docs.is_empty() {
            return;
        }
        if !self.prefs.wrap && self.cur_doc + 1 >= self.docs.len() {
            return;
        }
        self.goto((self.cur_doc + 1) % self.docs.len(), 0);
    }

    fn prev_doc(&mut self) {
        if self.docs.is_empty() {
            return;
        }
        if !self.prefs.wrap && self.cur_doc == 0 {
            return;
        }
        self.goto((self.cur_doc + self.docs.len() - 1) % self.docs.len(), 0);
    }

    // ------------------------------------------------------- opening

    pub fn open_paths(&mut self, paths: Vec<std::path::PathBuf>) {
        let mut paths = paths;
        if self.prefs.sort_mode != 0 {
            paths.sort_by(|a, b| {
                let ord = match self.prefs.sort_mode {
                    1 | 2 => nat_cmp(
                        &a.file_name()
                            .map(|f| f.to_string_lossy().to_string())
                            .unwrap_or_default(),
                        &b.file_name()
                            .map(|f| f.to_string_lossy().to_string())
                            .unwrap_or_default(),
                    ),
                    3 | 4 => a
                        .metadata()
                        .and_then(|m| m.modified())
                        .ok()
                        .cmp(&b.metadata().and_then(|m| m.modified()).ok()),
                    _ => std::cmp::Ordering::Equal,
                };
                if self.prefs.sort_mode == 2 || self.prefs.sort_mode == 3 {
                    ord.reverse()
                } else {
                    ord
                }
            });
        }
        let newdocs: Vec<Document> = paths
            .iter()
            .filter(|p| p.is_file())
            .map(|p| doc::expand(p))
            .collect();
        if newdocs.is_empty() {
            return;
        }
        self.remember_page();
        self.leave_layout();
        let jump = self.docs.len();
        self.desktop.shelf = false;
        self.desktop.reader = self.prefs.auto_reader && newdocs[0].kind == doc::DocKind::Album;
        self.docs.extend(newdocs);
        if self.desktop.reader {
            self.load_library();
        }
        self.goto(jump, 0);
        self.resume_page();
    }

    fn open_dialog(&mut self) {
        if let Some(paths) = rfd::FileDialog::new()
            .set_title("Open images, albums or PDFs")
            .add_filter("All supported", crate::archive::ALL_EXTS)
            .add_filter("Comics", &["cbz", "cbr", "zip", "rar", "epub", "pdf"])
            .pick_files()
        {
            self.open_paths(paths);
        }
    }

    fn incoming_files(&mut self, ctx: &egui::Context) {
        let files = ctx.input(|i| i.raw.dropped_files.clone());
        let paths: Vec<_> = files
            .into_iter()
            .filter_map(|f| f.path().to_path_buf().into())
            .collect();
        if !paths.is_empty() {
            if self.desktop.shelf {
                self.import_comics(paths, false);
            } else {
                self.open_paths(paths);
            }
        }
    }

    // ------------------------------------------------------- decoding

    fn request(&mut self, key: PageKey, source: &doc::PageSource) {
        if self.pending.insert(key) {
            let _ = self.worker_tx.send(decode::Request::Fetch {
                key,
                source: source.clone(),
            });
        }
    }

    fn ensure_current(&mut self) {
        if self.cache.contains_key(&self.key()) || self.pending.contains(&self.key()) {
            return;
        }
        if let Some(src) = self.doc().and_then(|d| d.pages.get(self.cur_page)).cloned() {
            self.request(self.key(), &src);
        }
    }

    fn prefetch(&mut self) {
        if !self.prefs.prefetch {
            return;
        }
        let cur = self.cur_doc;
        let curp = self.cur_page;
        let mut wants: Vec<(PageKey, doc::PageSource)> = Vec::new();

        if let Some(d) = self.docs.get(cur) {
            // In low-memory mode only the immediate neighbours are kept, so
            // there is no point decoding further ahead.
            let offsets: &[usize] = if self.prefs.low_memory {
                &[curp.wrapping_sub(1), curp + 1]
            } else {
                &[curp + 1, curp + 2, curp.wrapping_sub(1)]
            };
            for dp in offsets {
                let dp = *dp;
                if dp < d.pages.len() {
                    if let Some(src) = d.pages.get(dp) {
                        wants.push(((cur, dp), src.clone()));
                    }
                }
            }
            if curp == 0 {
                if let Some(nd) = self.docs.get(cur + 1) {
                    if let Some(first) = nd.pages.first() {
                        wants.push(((cur + 1, 0), first.clone()));
                    }
                }
            }
        }

        for (k, src) in wants {
            if !self.cache.contains_key(&k) && !self.prefetch_blocked.contains(&k) {
                self.request(k, &src);
            }
        }
    }

    fn poll_worker(&mut self) {
        while let Ok((key, res)) = self.worker_rx.try_recv() {
            self.pending.remove(&key);
            let source = self
                .docs
                .get(key.0)
                .and_then(|d| d.pages.get(key.1))
                .cloned();
            let res = match res {
                Ok(decode::DecodedImage { image }) => {
                    let dims = (image.width(), image.height());
                    (Some(Arc::new(image)), dims, None)
                }
                Err(e) => (None, (0, 0), Some(format!("{e}"))),
            };
            if let Some(e) = self.cache.get_mut(&key) {
                // Re-decode of a page we already had: keep the GPU texture
                // on screen until the fresh pixels are uploaded.
                e.original = res.0;
                if res.1.0 > 0 {
                    e.dims = Some(res.1);
                }
                e.failed = res.2;
                e.edited = None;
                e.source = source;
            } else {
                let entry = match res {
                    (Some(orig), dims, _) => Entry {
                        original: Some(orig),
                        dims: Some(dims),
                        source,
                        ..Entry::empty()
                    },
                    (_, _, Some(err)) => Entry {
                        failed: Some(err),
                        source,
                        ..Entry::empty()
                    },
                    _ => unreachable!(),
                };
                self.cache.insert(key, entry);
                self.cache_order.push(key);
            }
            self.evict();
        }
    }

    fn evict(&mut self) {
        self.cache_bytes = self.cache.values().map(|e| e.approx_bytes()).sum();
        let cap = (self.prefs.cache_mb.clamp(16.0, 2048.0) * 1024.0 * 1024.0) as usize;
        let cur = self.key();
        while self.cache_bytes > cap && self.cache_order.len() > 1 {
            // Evict the entry furthest from the current page (LRU-ish), but
            // never the page on screen.
            let Some(idx) = self
                .cache_order
                .iter()
                .enumerate()
                .filter(|(_, k)| **k != cur)
                .max_by_key(|(_, k)| {
                    let (d, p) = (k.0 as i64, k.1 as i64);
                    let (cd, cp) = (cur.0 as i64, cur.1 as i64);
                    (d - cd).abs() + (p - cp).abs()
                })
                .map(|(i, _)| i)
            else {
                break;
            };
            let k = self.cache_order.remove(idx);
            // Don't let prefetch immediately re-decode what did not fit.
            self.prefetch_blocked.insert(k);
            if let Some(e) = self.cache.remove(&k) {
                self.cache_bytes = self.cache_bytes.saturating_sub(e.approx_bytes());
            }
        }
    }

    /// Drop the full-resolution `original` of pages we're not looking at and
    /// can't edit right now. The GPU texture stays, so flipping back is still
    /// instant; the pixels are re-decoded only if an edit is requested.
    /// Is `k` close enough to the current page to keep decoded in low-memory
    /// mode? Current page ±1, plus the page you'd land on in a neighbouring
    /// document (its first page going forward, its last page going back).
    fn in_low_memory_window(&self, k: PageKey) -> bool {
        let cur = self.key();
        if k == cur {
            return true;
        }
        if k.0 == cur.0 {
            return (k.1 as i64 - cur.1 as i64).abs() <= 1;
        }
        if k.0 + 1 == cur.0 {
            return self
                .docs
                .get(k.0)
                .is_some_and(|d| d.pages.len().saturating_sub(1) == k.1);
        }
        if k.0 == cur.0 + 1 {
            return k.1 == 0;
        }
        false
    }

    fn trim_cache(&mut self) {
        let cur = self.key();
        let keys: Vec<PageKey> = self.cache.keys().copied().collect();
        let mut removed: Vec<PageKey> = Vec::new();
        for k in keys {
            // The page on screen, and anything with unsaved edits, always stay.
            if k == cur || !self.effective_ops(k).is_empty() {
                continue;
            }
            if self.prefs.low_memory && !self.in_low_memory_window(k) {
                removed.push(k);
                continue;
            }
            let drop = self
                .cache
                .get(&k)
                .is_some_and(|e| e.original.is_some() && e.texture.is_some());
            if drop {
                if let Some(e) = self.cache.get_mut(&k) {
                    e.original = None;
                }
            }
        }
        for k in removed {
            self.cache.remove(&k);
            self.cache_order.retain(|x| *x != k);
        }
        self.cache_bytes = self.cache.values().map(|e| e.approx_bytes()).sum();
    }

    /// Keep the window inside the monitor (and out from under the taskbar).
    /// Runs until the window fits; the user can still resize afterwards.
    fn clamp_to_monitor(&mut self, ctx: &egui::Context) {
        if self.mon_clamped || self.fullscreen || self.fs_pending.is_some() {
            return;
        }
        let vp = ctx.input(|i| i.viewport().clone());
        let Some(mon) = vp.monitor_size else {
            return;
        };
        if vp.maximized == Some(true) || vp.fullscreen == Some(true) {
            self.mon_clamped = true;
            return;
        }
        let Some(rect) = vp.inner_rect else {
            return;
        };
        // Reserve a strip for the taskbar/dock.
        let max_size = Vec2::new(mon.x, (mon.y - 48.0).max(240.0));
        let mut size = rect.size();
        let mut pos = rect.min;
        let mut changed = false;
        if size.x > max_size.x {
            size.x = max_size.x;
            changed = true;
        }
        if size.y > max_size.y {
            size.y = max_size.y;
            changed = true;
        }
        if pos.x < 0.0 {
            pos.x = 0.0;
            changed = true;
        }
        if pos.y < 0.0 {
            pos.y = 0.0;
            changed = true;
        }
        if pos.x + size.x > mon.x {
            pos.x = (mon.x - size.x).max(0.0);
            changed = true;
        }
        if pos.y + size.y > mon.y {
            pos.y = (mon.y - size.y).max(0.0);
            changed = true;
        }
        if changed {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }
        self.mon_clamped = true;
    }

    // ------------------------------------------------------- editing

    fn ops(&self, key: PageKey) -> Vec<EditOp> {
        self.edits.get(&key).cloned().unwrap_or_default()
    }

    /// Committed ops, plus the live slider values as a display-only tail.
    fn effective_ops(&self, key: PageKey) -> Vec<EditOp> {
        let mut ops = self.ops(key);
        if key != self.key() {
            return ops;
        }
        let a = self.adjust;
        if a.tone != [0; 5] {
            ops.push(EditOp::Tone(a.tone));
        }
        if a.brightness != 0 {
            ops.push(EditOp::Brightness(a.brightness));
        }
        if a.contrast != 0 {
            ops.push(EditOp::Contrast(a.contrast));
        }
        if a.saturation != 0 {
            ops.push(EditOp::Saturation(a.saturation));
        }
        ops
    }

    fn push_op(&mut self, op: EditOp) {
        let key = self.key();
        if self
            .cache
            .get(&key)
            .map(|e| e.failed.is_some())
            .unwrap_or(true)
        {
            return;
        }
        self.redo.remove(&key);
        self.desktop.resize = None;
        self.edits.entry(key).or_default().push(op);
        if let Some(e) = self.cache.get_mut(&key) {
            e.edited = None;
            e.tex_sig = None;
            // Keep `texture` until the rebuilt one replaces it: if the decoded
            // pixels were dropped to save RAM, the stale frame stays visible
            // (no flash to a spinner) while the page is re-decoded in the
            // background.
        }
    }

    fn invalidate_edit(&mut self, key: PageKey) {
        self.desktop.resize = None;
        self.desktop.histogram = None;
        if let Some(e) = self.cache.get_mut(&key) {
            e.edited = None;
            e.tex_sig = None;
        }
    }

    fn undo(&mut self) {
        let key = self.key();
        let change = if !self.adjust.is_neutral() {
            Reapply::Preview(std::mem::take(&mut self.adjust))
        } else if let Some(op) = self.edits.get_mut(&key).and_then(Vec::pop) {
            if self.edits[&key].is_empty() {
                self.edits.remove(&key);
            }
            Reapply::Op(op)
        } else {
            return;
        };
        self.redo.entry(key).or_default().push(change);
        self.invalidate_edit(key);
    }

    fn redo(&mut self) {
        let key = self.key();
        if !self.adjust.is_neutral() {
            return;
        }
        let Some(change) = self.redo.get_mut(&key).and_then(Vec::pop) else {
            return;
        };
        match change {
            Reapply::Op(op) => self.edits.entry(key).or_default().push(op),
            Reapply::Preview(a) => self.adjust = a,
        }
        if self.redo[&key].is_empty() {
            self.redo.remove(&key);
        }
        self.invalidate_edit(key);
    }

    fn commit_adjust(&mut self) {
        let a = self.adjust;
        if !a.is_neutral() {
            let key = self.key();
            self.redo.remove(&key);
            let list = self.edits.entry(key).or_default();
            if a.tone != [0; 5] {
                list.push(EditOp::Tone(a.tone));
            }
            if a.brightness != 0 {
                list.push(EditOp::Brightness(a.brightness));
            }
            if a.contrast != 0 {
                list.push(EditOp::Contrast(a.contrast));
            }
            if a.saturation != 0 {
                list.push(EditOp::Saturation(a.saturation));
            }
            if let Some(e) = self.cache.get_mut(&key) {
                e.edited = None;
                e.tex_sig = None;
            }
        }
        self.adjust = Adjust::default();
    }

    fn current_image(&mut self) -> Option<Arc<image::DynamicImage>> {
        let key = self.key();
        let missing = self.cache.get(&key).is_some_and(|e| e.original.is_none());
        if missing {
            // Save / copy / edit want the real pixels: re-decode right now
            // (the page's source is known). A single one-off decode is cheap
            // compared to keeping every viewed page's pixels resident.
            if let Some(src) = self.doc().and_then(|d| d.pages.get(self.cur_page)).cloned() {
                if let Ok(img) = decode::decode_now(&src) {
                    if let Some(e) = self.cache.get_mut(&key) {
                        let dims = (img.width(), img.height());
                        e.original = Some(Arc::new(img));
                        e.dims = Some(dims);
                        e.failed = None;
                    }
                }
            }
        }
        let e = self.cache.get(&key)?;
        let o = e.original.as_ref()?;
        let ops = self.effective_ops(key);
        if ops.is_empty() {
            Some(o.clone())
        } else {
            Some(Arc::new(edit::apply_ops(o, &ops)))
        }
    }

    // ------------------------------------------------------- saving / clipboard

    fn save_dialog(&mut self) {
        let Some(src) = self.doc().and_then(|d| d.pages.get(self.cur_page)).cloned() else {
            return;
        };
        let Some(image) = self.current_image() else {
            return;
        };
        let name = Path::new(&src.describe())
            .file_name()
            .map(|f| f.to_string_lossy().to_string())
            .unwrap_or_else(|| "image.png".into());
        let mut name = std::path::PathBuf::from(name);
        if self.prefs.copy_suffix {
            let ext = name.extension().map(|e| e.to_owned());
            name.set_file_name(format!(
                "{}-copy",
                name.file_stem().unwrap_or_default().to_string_lossy()
            ));
            if let Some(ext) = ext {
                name.as_mut_os_string().push(".");
                name.as_mut_os_string().push(ext);
            }
        }
        if self.prefs.export_format > 0 {
            name.set_extension(["", "png", "jpg", "webp", "tiff", "bmp"][self.prefs.export_format]);
        }
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Save As")
            .set_file_name(name.to_string_lossy())
            .add_filter("Images", crate::archive::ALL_EXTS)
            .save_file()
        {
            match crate::save::save_as(&image, &path, self.prefs.jpeg_q.clamp(1.0, 100.0) as u8) {
                Ok(()) => self.flash = Some((format!("Saved {}", path.display()), Instant::now())),
                Err(e) => self.toast = Some((format!("Save failed: {e}"), Instant::now())),
            }
        }
    }

    fn save_overwrite(&mut self) {
        let Some(src) = self.doc().and_then(|d| d.pages.get(self.cur_page)).cloned() else {
            return;
        };
        let Some(image) = self.current_image() else {
            return;
        };
        let path = match &src {
            doc::PageSource::File(p) => p.clone(),
            _ => {
                self.toast = Some((
                    "Use File → Save As to export an archive or PDF page.".into(),
                    Instant::now(),
                ));
                return;
            }
        };
        let has_edits = !self.effective_ops(self.key()).is_empty();
        if has_edits
            && self.prefs.confirm_save
            && rfd::MessageDialog::new()
                .set_title("Overwrite image?")
                .set_description(path.display().to_string())
                .set_buttons(rfd::MessageButtons::OkCancel)
                .show()
                != rfd::MessageDialogResult::Ok
        {
            return;
        }
        match crate::save::overwrite(
            &image,
            &path,
            has_edits,
            self.prefs.backup,
            self.prefs.jpeg_q.clamp(1.0, 100.0) as u8,
        ) {
            Ok(()) => self.flash = Some((format!("Saved {}", path.display()), Instant::now())),
            Err(e) => self.toast = Some((format!("{e}"), Instant::now())),
        }
    }

    fn copy_to_clipboard(&mut self) {
        let Some(image) = self.current_image() else {
            return;
        };
        let rgba = image.to_rgba8();
        match arboard::Clipboard::new().and_then(|mut cb| {
            cb.set_image(arboard::ImageData {
                width: rgba.width() as usize,
                height: rgba.height() as usize,
                bytes: std::borrow::Cow::Owned(rgba.into_raw()),
            })
        }) {
            Ok(()) => self.flash = Some(("Copied to clipboard".into(), Instant::now())),
            Err(e) => self.toast = Some((format!("Clipboard failed: {e}"), Instant::now())),
        }
    }

    // ------------------------------------------------------- input

    fn handle_input(&mut self, ctx: &egui::Context) {
        let bound = ctx.input(|i| self.prefs.pressed(i));
        if self.desktop.shelf && !ctx.egui_wants_keyboard_input() {
            match bound {
                Some(Action::LeaveReader) => self.reader_back(),
                Some(Action::Open) => self.pick_comics(true),
                Some(Action::Preferences) => self.show_prefs(4),
                Some(Action::Fullscreen) => self.do_action(ctx, Action::Fullscreen),
                _ => {}
            }
            return;
        }
        if self.desktop.reader && !self.dialog.open && !ctx.egui_wants_keyboard_input() {
            let z = ctx.input(|i| i.modifiers.is_none() && i.key_pressed(Key::Z));
            if z || (self.desktop.zen
                && (ctx.input(|i| i.key_pressed(Key::Escape))
                    || matches!(bound, Some(Action::LeaveReader | Action::Fullscreen))))
            {
                self.toggle_zen(ctx);
                return;
            }
            if self.desktop.zen && bound == Some(Action::Preferences) {
                return;
            }
        }
        if bound == Some(Action::Preferences) {
            self.show_prefs(0);
            return;
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        if self.desktop.reader {
            match bound {
                Some(Action::LeaveReader) => self.reader_back(),
                Some(Action::Next) => self.turn(!self.prefs.rtl),
                Some(Action::Prev) => self.turn(self.prefs.rtl),
                Some(Action::NextDoc)
                    if self.doc().is_some_and(|d| d.kind != doc::DocKind::Image) =>
                {
                    self.change_chapter(true)
                }
                Some(Action::PrevDoc)
                    if self.doc().is_some_and(|d| d.kind != doc::DocKind::Image) =>
                {
                    self.change_chapter(false)
                }
                Some(Action::NextDoc) => self.next_doc(),
                Some(Action::PrevDoc) => self.prev_doc(),
                Some(Action::Fullscreen) => self.do_action(ctx, Action::Fullscreen),
                _ => {
                    if ctx.input(|i| i.key_pressed(Key::PageDown) || i.key_pressed(Key::Space)) {
                        self.turn(true);
                    }
                    if ctx.input(|i| i.key_pressed(Key::PageUp)) {
                        self.turn(false);
                    }
                }
            }
            return;
        }
        let mut actions = Vec::new();
        let crop_mode = self.crop_mode;
        if let Some(action) = bound.filter(|a| *a != Action::LeaveReader) {
            if !ctx.input(|i| {
                i.key_pressed(Key::Escape) && (crop_mode || self.fullscreen || self.sliding)
            }) {
                actions.push(action);
            }
        }
        ctx.input(|i| {
            let ctrl = i.modifiers.ctrl;
            for (key, action) in [
                (Key::Space, Action::Next),
                (Key::Backspace, Action::Prev),
                (Key::PageDown, Action::NextDoc),
                (Key::PageUp, Action::PrevDoc),
                (Key::Home, Action::First),
                (Key::End, Action::Last),
                (Key::Equals, Action::ZoomIn),
                (Key::Minus, Action::ZoomOut),
                (Key::F, Action::Fullscreen),
                (Key::S, Action::Slideshow),
            ] {
                if i.key_pressed(key) && !ctrl && bound.is_none() {
                    actions.push(action);
                }
            }
            if ctrl && i.modifiers.shift && i.key_pressed(Key::Z) {
                actions.push(Action::Redo);
            }
            if i.key_pressed(Key::Enter) && crop_mode {
                actions.push(Action::CropApply);
            }
            if i.key_pressed(Key::Escape) && crop_mode {
                actions.push(Action::CropCancel);
            }
            if i.key_pressed(Key::Escape) && !crop_mode && self.fullscreen {
                actions.push(Action::Fullscreen);
            }
            if i.key_pressed(Key::Escape) && !crop_mode && !self.fullscreen && self.sliding {
                actions.push(Action::Slideshow);
            }
        });

        for a in actions {
            self.do_action(ctx, a);
        }
    }

    fn do_action(&mut self, ctx: &egui::Context, a: Action) {
        if !matches!(a, Action::Compare) {
            self.desktop.compare = false;
        }
        match a {
            Action::Next => self.next_page(),
            Action::Prev => self.prev_page(),
            Action::NextDoc => self.next_doc(),
            Action::PrevDoc => self.prev_doc(),
            Action::First => {
                self.commit_adjust();
                self.cur_page = 0;
                self.reset_view();
            }
            Action::Last => {
                self.commit_adjust();
                self.cur_page = self.pages().saturating_sub(1);
                self.reset_view();
            }
            Action::ZoomIn => self.zoom_by(1.25, None, ctx),
            Action::ZoomOut => self.zoom_by(1.0 / 1.25, None, ctx),
            Action::Fit => self.reset_view(),
            Action::Zoom100 => self.enter_zoom100(ctx),
            Action::Open => self.open_dialog(),
            Action::Save => self.save_overwrite(),
            Action::SaveAs => self.save_dialog(),
            Action::Copy => self.copy_to_clipboard(),
            Action::Undo => self.undo(),
            Action::Redo => self.redo(),
            Action::RotateL => self.push_op(EditOp::Rotate270),
            Action::RotateR => self.push_op(EditOp::Rotate90),
            Action::FlipH => self.push_op(EditOp::FlipH),
            Action::FlipV => self.push_op(EditOp::FlipV),
            Action::Compare => {
                self.desktop.compare = !self.desktop.compare;
                self.crop_mode = false;
            }
            Action::Sharpen => self.push_op(EditOp::Sharpen),
            Action::Crop => {
                self.crop_mode = !self.crop_mode;
                self.crop_rect = None;
                self.crop_start = None;
            }
            Action::CropApply => {
                if let Some(r) = self.crop_rect {
                    self.push_op(EditOp::Crop {
                        x: r.min.x.round() as i32,
                        y: r.min.y.round() as i32,
                        w: (r.width().round() as i32).max(1),
                        h: (r.height().round() as i32).max(1),
                    });
                    self.crop_mode = false;
                    self.crop_rect = None;
                }
            }
            Action::CropCancel => {
                self.crop_mode = false;
                self.crop_rect = None;
                self.crop_start = None;
            }
            Action::Panel => self.panel_open = !self.panel_open,
            Action::Fullscreen => {
                self.fullscreen = !self.fullscreen;
                if self.fullscreen {
                    let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    if cfg!(windows) && is_max {
                        self.fs_was_maximized = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                        self.fs_pending = Some((true, 2));
                        ctx.request_repaint();
                    } else {
                        self.fs_was_maximized = false;
                        self.apply_fullscreen(ctx, true);
                    }
                    self.chrome_until = Some(
                        std::time::Instant::now()
                            + std::time::Duration::from_secs_f32(
                                self.prefs.chrome_hide_secs.max(0.0),
                            ),
                    );
                } else {
                    self.apply_fullscreen(ctx, false);
                    if cfg!(windows) && self.fs_was_maximized {
                        self.fs_pending = Some((false, 2));
                        ctx.request_repaint();
                    }
                    self.chrome_until = None;
                }
                self.chrome_anim = 1.0;
            }
            Action::Slideshow => {
                self.sliding = !self.sliding;
                if self.sliding {
                    let secs = self.prefs.slide_secs.clamp(0.5, 120.0);
                    self.slide_next =
                        Some(Instant::now() + std::time::Duration::from_secs_f32(secs));
                    self.flash = Some((
                        format!("Slideshow on — every {:.0} s (S or Esc to stop)", secs),
                        Instant::now(),
                    ));
                } else {
                    self.slide_next = None;
                    self.flash = Some(("Slideshow off".into(), Instant::now()));
                }
            }
            Action::CheckUpdates => {
                self.start_update_check(ctx);
                self.flash = Some(("Checking for updates…".into(), Instant::now()));
            }
            Action::Preferences => self.show_prefs(0),
            Action::LeaveReader => self.toggle_reader(),
            Action::Exit => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Zoom around `anchor` (screen coords), or around the view center.
    fn zoom_by(&mut self, factor: f32, anchor: Option<Pos2>, ctx: &egui::Context) {
        let avail = self.last_avail;
        let fit = self.fit_scale(avail.size(), ctx);
        let new_scale = match self.zoom {
            Zoom::Fit => {
                if factor < 1.0 {
                    return;
                }
                fit
            }
            Zoom::Scale(s) => s,
        };
        let s = (new_scale * factor).clamp(0.02, 40.0);
        self.zoom_flash = Some(Instant::now());
        if s <= fit * 1.02 {
            self.zoom = Zoom::Fit;
            self.pan = Vec2::ZERO;
            self.zoom_anim = None;
            return;
        }
        self.zoom = Zoom::Scale(s);
        // Keep the anchored point stable in image space.
        let a = anchor.unwrap_or_else(|| avail.center());
        let old_origin = self.view_origin(avail, ctx);
        let delta = a - old_origin;
        // After zooming, the point under `anchor` shifts by delta*(1 - new/old);
        // compensate via pan.
        let ratio = s / new_scale;
        self.pan += delta - delta * ratio;
        self.zoom_anim = None;
    }

    fn fit_scale(&self, avail: Vec2, ctx: &egui::Context) -> f32 {
        let Some(tex) = self.best_texture_size(ctx) else {
            return 1.0;
        };
        if tex.x <= 0.0 || tex.y <= 0.0 {
            return 1.0;
        }
        let fx = avail.x / tex.x;
        let fy = avail.y / tex.y;
        let fit = match self.prefs.fit_mode {
            1 => fx,         // fit width
            2 => fy,         // fit height
            _ => fx.min(fy), // fit whole image
        };
        if self.prefs.upscale { fit } else { fit.min(1.) }
    }

    fn best_texture_size(&self, _ctx: &egui::Context) -> Option<Vec2> {
        let key = self.key();
        let e = self.cache.get(&key)?;
        if self.desktop.compare {
            return e.dims.map(|(w, h)| Vec2::new(w as f32, h as f32));
        }
        if let Some((_, img)) = e.edited.as_ref() {
            return Some(Vec2::new(img.width() as f32, img.height() as f32));
        }
        if let Some(img) = e.original.as_ref() {
            return Some(Vec2::new(img.width() as f32, img.height() as f32));
        }
        // The decoded CPU copy was dropped to save RAM and only the GPU
        // texture remains — use the dimensions recorded at decode time.
        e.dims.map(|(w, h)| Vec2::new(w as f32, h as f32))
    }

    /// Pan clamped per axis: center when the image fits, else keep an edge
    /// reachable (0 = left/top edge, negative = right/bottom content).
    fn clamp_pan(pan: Vec2, vp: Vec2, size: Vec2) -> Vec2 {
        let axis = |p: f32, vp_v: f32, size_v: f32| -> f32 {
            if size_v <= vp_v {
                (vp_v - size_v) / 2.0
            } else {
                p.clamp(vp_v - size_v, 0.0)
            }
        };
        Vec2::new(axis(pan.x, vp.x, size.x), axis(pan.y, vp.y, size.y))
    }

    fn view_origin(&self, avail: Rect, ctx: &egui::Context) -> Pos2 {
        let Some(size_px) = self.best_texture_size(ctx) else {
            return avail.center();
        };
        let scale = match self.zoom {
            Zoom::Fit => self.fit_scale(avail.size(), ctx),
            Zoom::Scale(s) => s,
        };
        let size = Vec2::new(size_px.x * scale, size_px.y * scale);
        avail.min + Self::clamp_pan(self.pan, avail.size(), size)
    }

    // ------------------------------------------------------- prepared image

    fn prepare(&mut self, ctx: &egui::Context) -> Prepared {
        let key = self.key();

        // Nothing open at all: show the app-name splash instead of an error.
        if self.docs.is_empty() {
            return Prepared::Empty;
        }

        // A document with no pages (or a position outside it) can never be
        // decoded; say so instead of spinning forever.
        let has_page = self.doc().is_some_and(|d| self.cur_page < d.pages.len());
        if !has_page {
            let msg = self
                .doc()
                .and_then(|d| d.error.clone())
                .unwrap_or_else(|| "This document has no pages.".to_string());
            return Prepared::Failed(msg);
        }

        if !self.cache.contains_key(&key) {
            self.ensure_current();
            return Prepared::Loading;
        }
        let entry = self.cache.get(&key).unwrap();
        if let Some(f) = entry.failed.clone() {
            return Prepared::Failed(f);
        }

        let ops = if self.desktop.compare {
            Vec::new()
        } else {
            self.effective_ops(key)
        };
        let sig = edit::signature(&ops);

        // On a clean view (no edits, Adjust panel closed) the decoded pixels
        // are released once the texture is uploaded. Take ownership now so
        // they can be freed *before* the upload rather than after it — that
        // halves the transient peak while a big image loads.
        let release_original = ops.is_empty() && !self.panel_open;
        let taken = if release_original {
            self.cache.get_mut(&key).unwrap().original.take()
        } else {
            self.cache.get(&key).unwrap().original.clone()
        };
        let original = match taken {
            Some(o) => o,
            None => {
                // The decoded pixels were released to keep RAM low (only the
                // GPU texture remains). Showing it needs nothing; editing,
                // adjusting, or keeping the Adjust panel open re-decodes in
                // the background, and the stale frame stays up until it lands.
                let entry = self.cache.get(&key).unwrap();
                let stale = entry.texture.clone();
                // Does the current texture still fit what's on screen? Zooming
                // in needs a bigger one; zooming back out should shrink it so
                // the full-res copy doesn't stay resident. Ask for the pixels
                // again when the resolution bucket has to change.
                let base = entry.dims.unwrap_or((1, 1));
                let ew = entry.tex_dims.map(|d| d.0).unwrap_or(0);
                let need_w = self.needed_tex_width(base, ctx);
                // A texture can never be wider than the source, so cap the
                // requirement at the source width. Without this, zooming past
                // 1:1 (or a high-DPI fit) keeps asking for a texture that can
                // never "cover" the need, re-decoding and re-uploading every
                // frame.
                let need = need_w.min(base.0.max(1) as f32);
                let covers = ew > 0 && ew as f32 >= need * 0.999;
                let wasteful = ew as f32 > need * 2.2;
                let res_change = ops.is_empty() && !self.panel_open && (!covers || wasteful);
                let src = if !ops.is_empty() || self.panel_open || res_change {
                    entry.source.clone()
                } else {
                    None
                };
                if let Some(src) = src {
                    self.request(key, &src);
                }
                if let Some(tex) = stale {
                    return Prepared::Ready {
                        texture: tex,
                        edited: false,
                    };
                }
                return Prepared::Loading;
            }
        };

        let image: Arc<image::DynamicImage> = if ops.is_empty() {
            Arc::clone(&original)
        } else {
            let entry = self.cache.get(&key).unwrap();
            let cached = entry.edited.as_ref().is_some_and(|(s, _)| *s == sig);
            let cached_img = if cached {
                entry.edited.as_ref().map(|(_, i)| i.clone())
            } else {
                None
            };
            if let Some(img) = cached_img {
                img
            } else {
                let edited = Arc::new(edit::apply_ops(&original, &ops));
                let entry = self.cache.get_mut(&key).unwrap();
                entry.edited = Some((sig.clone(), Arc::clone(&edited)));
                edited
            }
        };

        // (Re)build the GPU texture when the pixels changed or when the
        // viewport's needs crossed a resolution bucket. A clean page shown
        // small uses a downscaled preview texture (next power of two); full
        // resolution is uploaded once you zoom in, and dropped back to a
        // preview when you zoom out again.
        let base = (image.width().max(1), image.height().max(1));
        let need_w = if ops.is_empty() {
            self.needed_tex_width(base, ctx)
        } else {
            f32::INFINITY
        };
        let tex_sig = format!("{sig}:{}", if self.prefs.smooth_scale { "s" } else { "n" });
        let entry = self.cache.get_mut(&key).unwrap();
        let want_dims: Option<(u32, u32)> = if ops.is_empty() {
            let bucket = preview_tex_dims(base, need_w);
            match entry.tex_dims {
                None => Some(bucket),
                Some((ew, _)) => {
                    // The source width is the hard upper bound (see the
                    // re-decode branch above): at zoom ≥ 1:1 the full-res
                    // texture already covers every request.
                    let need = need_w.min(base.0.max(1) as f32);
                    let covers = ew as f32 >= need * 0.999;
                    let wasteful = ew as f32 > need * 2.2;
                    if !covers || wasteful {
                        Some(bucket)
                    } else {
                        None
                    }
                }
            }
        } else if entry.tex_dims != Some(base) {
            Some(base)
        } else {
            None
        };
        let sig_same =
            entry.tex_sig.as_deref() == Some(tex_sig.as_str()) && entry.texture.is_some();
        let rebuild = !sig_same || want_dims.is_some();
        let build_dims = want_dims.or(entry.tex_dims).unwrap_or(base);

        if rebuild {
            let col = color_image_for(&image, build_dims);
            let built_dims = (col.size[0] as u32, col.size[1] as u32);
            // Release the decoded pixels before uploading so the source,
            // the texture buffer and the GPU copy never all coexist.
            drop(image);
            drop(original);
            let tex = ctx.load_texture(
                "lumo-page",
                col,
                if self.prefs.smooth_scale {
                    egui::TextureOptions::LINEAR
                } else {
                    egui::TextureOptions::NEAREST
                },
            );
            let entry = self.cache.get_mut(&key).unwrap();
            entry.texture = Some(tex);
            entry.tex_sig = Some(tex_sig);
            entry.tex_dims = Some(built_dims);
        } else {
            drop(image);
            drop(original);
        }

        let tex = self
            .cache
            .get(&key)
            .and_then(|e| e.texture.clone())
            .unwrap();
        Prepared::Ready {
            texture: tex,
            edited: !ops.is_empty(),
        }
    }

    /// Width (in physical pixels) the current view needs from the texture.
    fn needed_tex_width(&self, base: (u32, u32), ctx: &egui::Context) -> f32 {
        let avail = self.last_avail;
        if avail.width() < 2.0 || avail.height() < 2.0 {
            return f32::INFINITY;
        }
        let fx = avail.width() / base.0.max(1) as f32;
        let fy = avail.height() / base.1.max(1) as f32;
        let fit = match self.prefs.fit_mode {
            1 => fx,
            2 => fy,
            _ => fx.min(fy),
        };
        let s = match self.zoom {
            Zoom::Fit => fit,
            Zoom::Scale(z) => z,
        };
        base.0 as f32 * s * ctx.pixels_per_point()
    }

    // ------------------------------------------------------- panels

    /// Top bar: title row (logo, lumo, current file name), menu row
    /// (File / View / Edit / Adjustments / Tools / About), then the slim
    /// row of vector-icon buttons for frequent actions.
    /// Smoothed bar visibility for animation (0..1), windowed mode is always 1.
    fn chrome_vis(&self) -> f32 {
        if !self.fullscreen {
            return 1.0;
        }
        let p = self.chrome_anim.clamp(0.0, 1.0);
        p * p * (3.0 - 2.0 * p) // smoothstep
    }

    /// View background color from the stored 0xRRGGBB value.
    fn bg_color(v: u32) -> Color32 {
        Color32::from_rgb(
            ((v >> 16) & 0xFF) as u8,
            ((v >> 8) & 0xFF) as u8,
            (v & 0xFF) as u8,
        )
    }

    fn topbar(&mut self, ui: &mut egui::Ui) {
        if self.fullscreen {
            // Overlay, not a panel: the image keeps the whole window, so it
            // never rescales when the bars appear or hide. The bar floats
            // above the image and slides out through the top edge.
            let vis = self.chrome_vis();
            if vis <= 0.005 {
                return;
            }
            let style = ui.style().clone();
            let slide = (self.top_full_h + 2.0) * (1.0 - vis);
            let win_w = ui.ctx().input(|i| i.viewport_rect().width());
            Area::new(egui::Id::unique("lumo-fs-top"))
                .anchor(Align2::CENTER_TOP, [0.0, -slide])
                .show(ui.ctx(), |ui| {
                    ui.set_min_width(win_w);
                    Frame::central_panel(&style).show(ui, |ui| self.topbar_body(ui));
                });
        } else {
            let r = Panel::top("lumo-topbar").show(ui, |ui| self.topbar_body(ui));
            // Remember the natural height so the fullscreen animation
            // starts from the right size.
            let h = r.response.rect.height();
            if h > 10.0 {
                self.top_full_h = h;
            }
        }
    }

    fn topbar_body(&mut self, ui: &mut egui::Ui) {
        {
            ui.add_space(2.0);

            ui.add_space(1.);
            let reading = self.desktop.reader;
            egui::MenuBar::new()
                .config(Self::menu_config())
                .ui(ui, |ui| {
                    let compact = ui.available_width() < 720.;
                    ui.spacing_mut().item_spacing.x = 2.;
                    ui.spacing_mut().button_padding = Vec2::new(if compact { 4. } else { 9. }, 5.);
                    ui.spacing_mut().interact_size.y = 28.;
                    let width = ui.available_width();
                    if reading {
                        Self::menu_button(ui, "File", |ui| {
                            if desktop::item(
                                ui,
                                icons::Icon::Open,
                                "Open comic…",
                                222.,
                                false,
                                false,
                            )
                            .clicked()
                            {
                                ui.close();
                                self.pick_comics(true);
                            }
                            if desktop::item(
                                ui,
                                icons::Icon::AddFolder,
                                "Add folder…",
                                222.,
                                false,
                                false,
                            )
                            .clicked()
                            {
                                ui.close();
                                self.add_series();
                            }
                            if reader::menu_custom_item(
                                ui,
                                "Manage folders…",
                                222.,
                                false,
                                |p, c, bg, fg| reader::draw_folder_cog_icon(p, c, bg, fg, 0.85),
                            )
                            .clicked()
                            {
                                ui.close();
                                self.open_manage_folders();
                            }
                            if desktop::item(
                                ui,
                                icons::Icon::Refresh,
                                "Refresh library",
                                222.,
                                false,
                                false,
                            )
                            .clicked()
                            {
                                ui.close();
                                self.refresh_library(ui.ctx());
                            }
                            ui.separator();
                            self.preference_link(ui, 4, "Preferences…");
                        });
                        if width > 560. {
                            self.menu_reader_library(ui);
                            self.menu_reader_view(ui);
                        }
                        self.menu_reader(ui);
                        if width > 480. {
                            self.menu_about(ui);
                        }
                    } else {
                        self.menu_file(ui);
                        if width > 475. {
                            self.menu_edit(ui);
                        }
                        self.menu_view(ui);
                        if width > 570. {
                            self.menu_image(ui);
                            self.menu_adjustments(ui);
                        }

                        if width > 570. {
                            self.menu_tools(ui);
                            self.menu_about(ui);
                        } else {
                            Self::menu_button(ui, "…", |ui| {
                                if width <= 475. {
                                    self.menu_edit(ui);
                                }
                                self.menu_image(ui);
                                self.menu_adjustments(ui);

                                self.menu_tools(ui);
                                self.menu_about(ui);
                            });
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut next_reader = reading;
                        let pill_w = 72. + 2. + 78.;
                        let (outer, _) = ui
                            .allocate_exact_size(Vec2::new(pill_w + 6., 28.), egui::Sense::hover());
                        let accent = desktop::accent(ui);
                        ui.painter()
                            .rect_filled(outer, 7., ui.visuals().faint_bg_color);
                        ui.painter().rect_stroke(
                            outer,
                            7.,
                            ui.visuals().window_stroke,
                            egui::StrokeKind::Inside,
                        );
                        let inner = outer.shrink(3.);
                        let t_raw = ui.ctx().animate_bool_with_time(
                            egui::Id::unique("mode-pill-slide"),
                            reading,
                            0.20,
                        );
                        let t = 1. - (1. - t_raw).powi(3);
                        let thumb_x = inner.left() + 74. * t;
                        let thumb_w = 72. + 6. * t;
                        let thumb_r = Rect::from_min_size(
                            Pos2::new(thumb_x, inner.top()),
                            Vec2::new(thumb_w, 22.),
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
                        for (mode, icon, label, sx, sw, mix) in [
                            (
                                false,
                                icons::Icon::Image,
                                "Image",
                                inner.left(),
                                72.,
                                1. - t,
                            ),
                            (
                                true,
                                icons::Icon::Book,
                                "Reader",
                                inner.left() + 74.,
                                78.,
                                t,
                            ),
                        ] {
                            let seg_r =
                                Rect::from_min_size(Pos2::new(sx, inner.top()), Vec2::new(sw, 22.));
                            let resp = ui.interact(
                                seg_r,
                                egui::Id::unique(("mode-pill-btn", mode)),
                                egui::Sense::click(),
                            );
                            if resp.hovered() && mode != reading {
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
                            let fg = base_fg.lerp_to_gamma(accent, mix.clamp(0., 1.));
                            let text_w = ui
                                .painter()
                                .layout_no_wrap(label.into(), font.clone(), fg)
                                .size()
                                .x;
                            let start_x = seg_r.center().x - (14. + 6. + text_w) * 0.5;
                            desktop::glyph(
                                ui,
                                Pos2::new(start_x + 7., seg_r.center().y),
                                icon,
                                14.,
                                fg,
                            );
                            ui.painter().text(
                                Pos2::new(start_x + 20., seg_r.center().y),
                                Align2::LEFT_CENTER,
                                label,
                                font.clone(),
                                fg,
                            );
                            if resp.clicked() {
                                next_reader = mode;
                            }
                        }
                        if next_reader != reading {
                            self.toggle_reader();
                        }
                    });
                });
            let (_, line) = ui.allocate_space(Vec2::new(ui.available_width(), 1.));
            ui.painter().hline(
                ui.clip_rect().x_range(),
                line.center().y,
                ui.visuals().widgets.noninteractive.bg_stroke,
            );
            if self.desktop.reader {
                self.reading_bar(ui);
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.add_space(2.0);
                // (icon buttons are a method on Self below — borrowing self
                // only per call, so plain button actions can interleave)

                // One pair of arrows does both jobs: within a multi-page album
                // they step page by page, and at the ends they cross into the
                // neighbouring file. PgUp/PgDn jump files directly.
                self.icon_btn(
                    ui,
                    icons::Icon::Prev,
                    "Previous (← / Space; PgUp = previous file)",
                    Action::Prev,
                );
                self.icon_btn(
                    ui,
                    icons::Icon::Next,
                    "Next (→ / Space; PgDn = next file)",
                    Action::Next,
                );
                ui.separator();

                let padding = ((ui.max_rect().width() - 728.) * 0.5).max(0.);
                ui.add_space(padding);
                // View mode: shows the current mode, click to switch.
                let mode_label: String = match self.zoom {
                    Zoom::Fit => "Fit to screen".into(),
                    Zoom::Scale(s) if (s - 1.0).abs() < 1e-3 => "1:1".into(),
                    Zoom::Scale(s) => format!("{}%", (s * 100.0).round() as i32),
                };
                let mode_tip = if matches!(self.zoom, Zoom::Fit) {
                    "View: fit to window — click to switch to 100% (0 / 1)"
                } else {
                    "View: 100% — click to switch to fit (0 / 1)"
                };
                if ui
                    .add_sized([94.0, 25.0], egui::Button::new(mode_label.as_str()).small())
                    .on_hover_text(mode_tip)
                    .clicked()
                {
                    if matches!(self.zoom, Zoom::Fit) {
                        self.do_action(ui.ctx(), Action::Zoom100);
                    } else {
                        self.do_action(ui.ctx(), Action::Fit);
                    }
                }
                ui.separator();
                self.icon_btn(ui, icons::Icon::Plus, "Zoom in (+)", Action::ZoomIn);
                self.icon_btn(ui, icons::Icon::Minus, "Zoom out (−)", Action::ZoomOut);
                ui.separator();
                self.icon_btn(
                    ui,
                    icons::Icon::RotateL,
                    "Rotate left (Ctrl+L)",
                    Action::RotateL,
                );
                self.icon_btn(
                    ui,
                    icons::Icon::RotateR,
                    "Rotate right (Ctrl+R)",
                    Action::RotateR,
                );
                self.icon_btn(
                    ui,
                    icons::Icon::FlipH,
                    "Flip horizontal (Ctrl+H)",
                    Action::FlipH,
                );
                self.icon_btn(
                    ui,
                    icons::Icon::FlipV,
                    "Flip vertical (Ctrl+V)",
                    Action::FlipV,
                );
                self.icon_btn_active(
                    ui,
                    icons::Icon::Crop,
                    "Crop (Ctrl+Shift+X): drag a box on the image, Enter applies",
                    Action::Crop,
                    self.crop_mode,
                );
                ui.separator();
                let can_undo = !self.adjust.is_neutral() || self.edits.contains_key(&self.key());
                let can_redo = self.adjust.is_neutral() && self.redo.contains_key(&self.key());
                ui.add_enabled_ui(can_undo, |ui| {
                    self.icon_btn(ui, icons::Icon::Undo, "Undo (Ctrl+Z)", Action::Undo)
                });
                ui.add_enabled_ui(can_redo, |ui| {
                    self.icon_btn(
                        ui,
                        icons::Icon::Redo,
                        "Redo (Ctrl+Y or Ctrl+Shift+Z)",
                        Action::Redo,
                    )
                });
                self.icon_btn(ui, icons::Icon::Open, "Open files (Ctrl+O)", Action::Open);
                self.icon_btn(ui, icons::Icon::Save, "Save a copy", Action::SaveAs);
                // Reserve exactly three buttons and the two intervening gaps.
                let group_width = 90. + 2. * ui.spacing().item_spacing.x;
                let space = ui.max_rect().right() - ui.next_widget_position().x - group_width;
                if space > 0. {
                    ui.add_space(space);
                }
                let narrow = ui.max_rect().width() < 710.;
                if desktop::panel_button(ui, 0, "Library", self.desktop.library) {
                    self.desktop.library = !self.desktop.library;
                    if narrow && self.desktop.library {
                        self.panel_open = false;
                    }
                }
                if desktop::panel_button(ui, 1, "Filmstrip", self.desktop.strip) {
                    self.desktop.strip = !self.desktop.strip;
                }
                if desktop::panel_button(ui, 2, "Adjustments", self.panel_open) {
                    self.panel_open = !self.panel_open;
                    if narrow && self.panel_open {
                        self.desktop.library = false;
                    }
                }
            });
            ui.add_space(2.0);
        }
    }

    // ------------------------------------------------------- menus

    /// Menus stay open while settings are changed; action items close them
    /// explicitly via `ui.close()`.
    fn menu_config() -> egui::containers::menu::MenuConfig {
        egui::containers::menu::MenuConfig::default()
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
    }

    fn menu_button(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
        let _ = egui::containers::menu::MenuButton::new(label)
            .config(Self::menu_config())
            .ui(ui, |ui| {
                ui.set_width(222.);
                ui.spacing_mut().item_spacing.y = 2.;
                add(ui);
            });
    }

    fn menu_action(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, action: Action) {
        use icons::Icon;
        let icon = match action {
            Action::Open => Icon::Open,
            Action::Save => Icon::Disk,
            Action::SaveAs => Icon::Save,
            Action::Copy => Icon::Copy,
            Action::Exit => Icon::Exit,
            Action::Fit => Icon::Fit,
            Action::ZoomIn => Icon::Plus,
            Action::ZoomOut => Icon::Minus,
            Action::Zoom100 => Icon::Focus,
            Action::Panel => Icon::Sliders,
            Action::Fullscreen => Icon::Max,
            Action::Slideshow => Icon::Play,
            Action::CheckUpdates => Icon::Refresh,
            Action::RotateL => Icon::RotateL,
            Action::RotateR => Icon::RotateR,
            Action::FlipH => Icon::FlipH,
            Action::FlipV => Icon::FlipV,
            Action::Crop => Icon::Crop,
            Action::Compare => Icon::Focus,
            Action::Sharpen => Icon::Detail,
            Action::Redo => Icon::Redo,
            Action::Undo => Icon::Undo,
            _ => Icon::Settings,
        };
        let text = Self::menu_label(action);
        let (label, key) = text.split_once("  (").unwrap_or((text, ""));
        let key = self.prefs.binding(action).unwrap_or(key);
        let available = match action {
            Action::Preferences
            | Action::Open
            | Action::Exit
            | Action::Panel
            | Action::Fullscreen
            | Action::CheckUpdates => true,
            Action::Undo => {
                !self.adjust.is_neutral()
                    || self
                        .edits
                        .get(&self.key())
                        .is_some_and(|ops| !ops.is_empty())
            }
            Action::Redo => {
                self.adjust.is_neutral()
                    && self
                        .redo
                        .get(&self.key())
                        .is_some_and(|ops| !ops.is_empty())
            }
            _ => !self.docs.is_empty(),
        };
        ui.add_enabled_ui(available, |ui| {
            let response = desktop::item(ui, icon, label, 222., false, false);
            ui.painter().text(
                response.rect.right_center() - Vec2::new(9., 0.),
                Align2::RIGHT_CENTER,
                key.trim_end_matches(')'),
                egui::FontId::proportional(12.),
                ui.visuals().weak_text_color(),
            );
            if response.clicked() {
                self.do_action(ctx, action);
                ui.close();
            }
        });
    }

    fn menu_file(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        Self::menu_button(ui, "File", |ui| {
            self.menu_action(ui, &ctx, Action::Open);
            if desktop::item(
                ui,
                icons::Icon::AddFolder,
                "Open folder…",
                222.,
                false,
                false,
            )
            .clicked()
            {
                ui.close();
                self.choose_folder();
            }
            if desktop::item(ui, icons::Icon::Book, "Open comic…", 222., false, false).clicked() {
                let n = self.docs.len();
                self.open_dialog();
                if self.docs.len() > n {
                    self.desktop.reader = true;
                }
                ui.close();
            }
            style::submenu(ui, "Recently viewed", icons::Icon::Images, |ui| {
                let recents: Vec<_> = self
                    .desktop
                    .recent
                    .iter()
                    .copied()
                    .filter(|&(d, _)| {
                        d < self.docs.len() && !self.is_reader_only(&self.docs[d].path)
                    })
                    .take(12)
                    .collect();
                if recents.is_empty() {
                    ui.weak("No recent images");
                }
                for (d, p) in recents {
                    if desktop::item(
                        ui,
                        icons::Icon::Image,
                        &if self.docs[d].pages.len() > 1 {
                            format!(
                                "{} · {}",
                                truncate_file_name(&self.docs[d].label, 24),
                                p + 1
                            )
                        } else {
                            truncate_file_name(&self.docs[d].label, 23)
                        },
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
            ui.separator();
            self.menu_action(ui, &ctx, Action::Save);
            self.menu_action(ui, &ctx, Action::SaveAs);
            ui.separator();
            if let Some(d) = self.doc() {
                let path = d.path.clone();
                if desktop::item(ui, icons::Icon::Copy, "Copy file path", 222., false, false)
                    .clicked()
                {
                    ctx.copy_text(path.display().to_string());
                    ui.close();
                }
                if desktop::item(ui, icons::Icon::Open, "Show in folder", 222., false, false)
                    .clicked()
                {
                    if let Some(parent) = path.parent() {
                        let _ = std::process::Command::new(if cfg!(windows) {
                            "explorer.exe"
                        } else {
                            "xdg-open"
                        })
                        .arg(parent)
                        .spawn();
                    }
                    ui.close();
                }
            }
            ui.separator();
            self.menu_action(ui, &ctx, Action::Exit);
        });
    }

    fn menu_view(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        Self::menu_button(ui, "View", |ui| {
            self.menu_action(ui, &ctx, Action::Fit);
            self.menu_action(ui, &ctx, Action::ZoomIn);
            self.menu_action(ui, &ctx, Action::ZoomOut);
            self.menu_action(ui, &ctx, Action::Zoom100);
            ui.separator();
            self.menu_action(ui, &ctx, Action::Fullscreen);
            self.menu_action(ui, &ctx, Action::Slideshow);
            ui.separator();
            style::submenu(ui, "Panels", icons::Icon::Left, |ui| {
                style::option(
                    ui,
                    &mut self.desktop.library,
                    "Library",
                    icons::Icon::Monitor,
                );
                style::option(
                    ui,
                    &mut self.desktop.strip,
                    "Filmstrip",
                    icons::Icon::Monitor,
                );
                style::option(
                    ui,
                    &mut self.panel_open,
                    "Adjustments",
                    icons::Icon::Monitor,
                );
                style::option(
                    ui,
                    &mut self.prefs.status_visible,
                    "Status bar",
                    icons::Icon::Monitor,
                );
            });
            if desktop::item(ui, icons::Icon::Monitor, "Hide panels", 222., false, false).clicked()
            {
                self.desktop.library = false;
                self.panel_open = false;
                self.desktop.strip = false;
                ui.close();
            }
            self.preference_link(ui, 2, "Viewer preferences…");
        });
    }

    fn menu_edit(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        Self::menu_button(ui, "Edit", |ui| {
            self.menu_action(ui, &ctx, Action::Undo);
            self.menu_action(ui, &ctx, Action::Redo);
            ui.separator();
            self.menu_action(ui, &ctx, Action::Copy);
            if !self.docs.is_empty() {
                style::submenu(ui, "Edit history", icons::Icon::Undo, |ui| {
                    let ops = self.effective_ops(self.key());
                    if ops.is_empty() {
                        ui.weak("No edits yet");
                    }
                    for (i, op) in ops.iter().enumerate() {
                        ui.label(format!("{}. {op:?}", i + 1));
                    }
                    if desktop::item(
                        ui,
                        icons::Icon::Undo,
                        "Undo all changes",
                        222.,
                        false,
                        false,
                    )
                    .clicked()
                    {
                        for _ in 0..ops.len() {
                            self.undo();
                        }
                        ui.close();
                    }
                });
            }
            self.menu_action(ui, &ctx, Action::Preferences);
        });
    }
    fn menu_image(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        Self::menu_button(ui, "Image", |ui| {
            self.menu_action(ui, &ctx, Action::RotateL);
            self.menu_action(ui, &ctx, Action::RotateR);
            self.menu_action(ui, &ctx, Action::FlipH);
            self.menu_action(ui, &ctx, Action::FlipV);
            self.menu_action(ui, &ctx, Action::Crop);
            if desktop::item(ui, icons::Icon::Width, "Resize…", 222., false, false).clicked() {
                self.reveal_section("Resize");
                ui.close();
            }
            ui.separator();
            if let Some((w, h)) = self.cache.get(&self.key()).and_then(|e| e.dims) {
                ui.weak(format!("{w} × {h} px"));
            }
            self.preference_link(ui, 3, "Editor preferences…");
        });
    }

    fn menu_adjustments(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        Self::menu_button(ui, "Adjustments", |ui| {
            self.menu_action(ui, &ctx, Action::Panel);
            ui.separator();

            for section in ["Histogram", "Presets", "Light", "Color"] {
                if desktop::item(ui, icons::Icon::Sliders, section, 222., false, false).clicked() {
                    self.reveal_section(section);
                    ui.close();
                }
            }
            self.menu_action(ui, &ctx, Action::Sharpen);
            self.menu_action(ui, &ctx, Action::Compare);
            if desktop::item(
                ui,
                icons::Icon::Refresh,
                "Reset adjustments",
                222.,
                false,
                false,
            )
            .clicked()
            {
                self.adjust = Adjust::default();
                self.invalidate_edit(self.key());
                ui.close();
            }
        });
    }

    fn preference_link(&mut self, ui: &mut egui::Ui, index: usize, label: &str) {
        if desktop::item(ui, icons::Icon::Settings, label, 222., false, false).clicked() {
            self.show_prefs(index);
            ui.close();
        }
    }
    fn menu_tools(&mut self, ui: &mut egui::Ui) {
        Self::menu_button(ui, "Tools", |ui| {
            self.menu_action(ui, &ui.ctx().clone(), Action::Compare);
            self.preference_link(ui, 7, "Performance…");
            self.preference_link(ui, 9, "System integration…");
        });
    }
    fn menu_about(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        Self::menu_button(ui, "Help", |ui| {
            self.preference_link(ui, 8, "Keyboard shortcuts");
            self.preference_link(ui, 10, "Update preferences…");
            style::link(
                ui,
                "Report a bug",
                "https://github.com/alphaq0099/lumo/issues/new",
                icons::Icon::Link,
            );
            style::link(
                ui,
                "GitHub repository",
                "https://github.com/alphaq0099/lumo",
                icons::Icon::Link,
            );
            ui.separator();

            ui.label(
                egui::RichText::new(concat!("lumo   ", env!("CARGO_PKG_VERSION")))
                    .strong()
                    .size(15.0),
            );
            ui.label(
                egui::RichText::new("MIT · © 2026 alphaq0099")
                    .weak()
                    .size(11.),
            );
            ui.separator();
            match self.update_state.clone() {
                UpdateState::Idle => self.menu_action(ui, &ctx, Action::CheckUpdates),
                UpdateState::Checking => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Checking…");
                    });
                }
                UpdateState::Latest => {
                    ui.label("You have the latest version ✓");
                    if desktop::item(ui, icons::Icon::Refresh, "Check again", 222., false, false)
                        .clicked()
                    {
                        self.start_update_check(ui.ctx());
                    }
                }
                UpdateState::Available { version, url, size } => {
                    if url.is_empty() {
                        ui.label(format!(
                            "Update {version} is available (no {} build — install it manually).",
                            crate::update::asset_name()
                        ));
                        if desktop::item(
                            ui,
                            icons::Icon::Open,
                            "Open the releases page",
                            222.,
                            false,
                            false,
                        )
                        .clicked()
                        {
                            crate::update::open_releases_page();
                            ui.close();
                        }
                    } else {
                        ui.label(format!(
                            "Update {} available ({:.1} MB)",
                            version,
                            size as f32 / 1024.0 / 1024.0
                        ));
                        if desktop::item(
                            ui,
                            icons::Icon::Save,
                            &format!("Download & install {version}"),
                            222.,
                            false,
                            false,
                        )
                        .clicked()
                        {
                            self.start_update_download(ui.ctx(), url, size);
                        }
                        ui.label(
                            egui::RichText::new(
                                "Replaces lumo.exe in place; you then restart lumo.",
                            )
                            .weak()
                            .size(11.0),
                        );
                    }
                }
                UpdateState::Downloading { done, total } => {
                    let frac = if total > 0 {
                        done as f32 / total as f32
                    } else {
                        0.0
                    };
                    ui.add(egui::ProgressBar::new(frac.clamp(0.0, 1.0)).show_percentage());
                    ui.label(egui::RichText::new("Downloading update…").weak().size(11.0));
                }
                UpdateState::Ready => {
                    ui.label("Update installed ✓");
                    ui.label(
                        egui::RichText::new("Restart lumo to run the new version.")
                            .weak()
                            .size(11.0),
                    );
                    if desktop::item(ui, icons::Icon::Refresh, "Restart now", 222., false, false)
                        .clicked()
                    {
                        self.restart_into_update(ui.ctx());
                        ui.close();
                    }
                }
                UpdateState::Failed(e) => {
                    ui.colored_label(egui::Color32::LIGHT_RED, format!("Update failed: {e}"));
                    if desktop::item(ui, icons::Icon::Refresh, "Try again", 222., false, false)
                        .clicked()
                    {
                        self.update_state = UpdateState::Idle;
                    }
                }
            }
            ui.separator();
            if desktop::item(
                ui,
                icons::Icon::Open,
                "Open releases page",
                222.,
                false,
                false,
            )
            .clicked()
            {
                crate::update::open_releases_page();
                ui.close();
            }
        });
    }

    /// One 26-px vector-icon button in the slim actions row. Borrows `self`
    /// only for the call, so it may be interleaved with other `self` uses.
    fn icon_btn(&mut self, ui: &mut egui::Ui, icon: icons::Icon, tip: &str, action: Action) {
        self.icon_btn_active(ui, icon, tip, action, false);
    }

    /// Same button, but `selected` pins the hover shade on so the user can
    /// see the mode is active (crop while a selection is being drawn).
    fn icon_btn_active(
        &mut self,
        ui: &mut egui::Ui,
        icon: icons::Icon,
        tip: &str,
        action: Action,
        selected: bool,
    ) {
        let custom = self
            .prefs
            .binding(action)
            .map(|key| format!("{} ({key})", tip.split(" (").next().unwrap_or(tip)));
        if desktop::tool(ui, icon, custom.as_deref().unwrap_or(tip), selected, 30.) {
            self.do_action(ui.ctx(), action);
        }
    }

    /// Menu item label: action name + its keyboard shortcut.
    fn menu_label(action: Action) -> &'static str {
        match action {
            Action::Preferences => "Preferences…",
            Action::Open => "Open…  (Ctrl+O)",
            Action::Save => "Save  (Ctrl+S)",
            Action::SaveAs => "Save As…  (Ctrl+Shift+S)",
            Action::Copy => "Copy image  (Ctrl+C)",
            Action::Exit => "Exit  (Alt+F4)",
            Action::Fit => "Fit  (0)",
            Action::ZoomIn => "Zoom in  (+)",
            Action::ZoomOut => "Zoom out  (-)",
            Action::Zoom100 => "100%  (1)",
            Action::Panel => "Adjustments  (Ctrl+A)",
            Action::Fullscreen => "Fullscreen  (F11)",
            Action::Slideshow => "Slideshow  (S)",
            Action::CheckUpdates => "Check for updates…",
            Action::RotateL => "Rotate left  (Ctrl+L)",
            Action::RotateR => "Rotate right  (Ctrl+R)",
            Action::FlipH => "Flip horizontal  (Ctrl+H)",
            Action::FlipV => "Flip vertical  (Ctrl+V)",
            Action::Crop => "Crop  (Ctrl+Shift+X)",
            Action::Compare => "Compare with original",
            Action::Sharpen => "Sharpen",
            Action::Undo => "Undo  (Ctrl+Z)",
            Action::Redo => "Redo  (Ctrl+Y)",
            _ => "???",
        }
    }

    fn status(&mut self, ui: &mut egui::Ui) {
        if self.fullscreen {
            // Overlay, same as the top bar: floats above the image, slides
            // down out of view.
            let vis = self.chrome_vis();
            if vis <= 0.005 {
                return;
            }
            let style = ui.style().clone();
            let slide = (self.status_full_h + 2.0) * (1.0 - vis);
            let win_w = ui.ctx().input(|i| i.viewport_rect().width());
            Area::new(egui::Id::unique("lumo-fs-status"))
                .anchor(Align2::CENTER_BOTTOM, [0.0, slide])
                .show(ui.ctx(), |ui| {
                    ui.set_min_width(win_w);
                    Frame::central_panel(&style).show(ui, |ui| self.status_body(ui));
                });
        } else {
            let r = Panel::bottom("lumo-status").show(ui, |ui| self.status_body(ui));
            let h = r.response.rect.height();
            if h > 10.0 {
                self.status_full_h = h;
            }
        }
    }

    fn status_body(&mut self, ui: &mut egui::Ui) {
        {
            ui.horizontal(|ui| {
                let mut detail = String::from("Ready");
                if let Some(d) = self.doc().filter(|d| !self.is_reader_only(&d.path)) {
                    let pos = if self.pages() > 1 {
                        format!("Page {} of {}", self.cur_page + 1, self.pages())
                    } else {
                        format!("Image {} of {}", self.cur_doc + 1, self.docs.len())
                    };
                    let dims = self
                        .cache
                        .get(&self.key())
                        .and_then(|e| e.dims)
                        .map(|(w, h)| format!("    ·    {w} × {h} px"))
                        .unwrap_or_default();
                    detail = format!("{pos}{dims}");
                    if ui.available_width() > 660. {
                        if let Some(ext) = d.path.extension().and_then(|x| x.to_str()) {
                            detail.push_str(&format!(
                                "    ·    {}",
                                truncate_file_name(ext, 8).to_uppercase()
                            ));
                        }
                    }
                }
                let status = ui.label(egui::RichText::new(detail).size(12.).weak());
                if let Some(d) = self.doc().filter(|d| !self.is_reader_only(&d.path)) {
                    status.on_hover_text(d.path.display().to_string());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Updater chip: the whole update flow is one click away,
                    // no need to open the gear menu.
                    match self.update_state.clone() {
                        UpdateState::Available { version, url, size } => {
                            if url.is_empty() {
                                if ui
                                    .button(format!("⬆ Update {version}"))
                                    .on_hover_text(
                                        "No build for this platform — opens the releases page",
                                    )
                                    .clicked()
                                {
                                    crate::update::open_releases_page();
                                }
                            } else if ui
                                .button(
                                    egui::RichText::new(format!("⬆ Install update {version}"))
                                        .strong(),
                                )
                                .on_hover_text(format!(
                                    "Download {:.1} MB and replace lumo in place — then restart",
                                    size as f32 / 1024.0 / 1024.0
                                ))
                                .clicked()
                            {
                                self.start_update_download(ui.ctx(), url, size);
                            }
                        }
                        UpdateState::Downloading { done, total } => {
                            let frac = if total > 0 {
                                done as f32 / total as f32
                            } else {
                                0.0
                            };
                            ui.add(
                                egui::ProgressBar::new(frac.clamp(0.0, 1.0))
                                    .desired_width(120.0)
                                    .show_percentage(),
                            );
                        }
                        UpdateState::Ready => {
                            if ui
                                .button(egui::RichText::new("⟳ Restart to update").strong())
                                .on_hover_text("The new version is installed — restart to run it")
                                .clicked()
                            {
                                self.restart_into_update(ui.ctx());
                            }
                        }
                        _ => {}
                    }
                    // Lazy mutable state cleanup
                    if let Some((m, t)) = self.flash.clone() {
                        if t.elapsed().as_secs_f32() < 3.0 {
                            ui.label(egui::RichText::new(m).size(12.).weak());
                            ui.separator();
                        }
                    }
                    if let Some((m, t)) = self.toast.clone() {
                        if t.elapsed().as_secs_f32() < 6.0 {
                            ui.colored_label(Color32::LIGHT_RED, m);
                        }
                    }
                    if let Some(e) = self.cache.get(&self.key()) {
                        if let Some(f) = &e.failed {
                            ui.colored_label(Color32::RED, f);
                        }
                    }
                    let zoom_label = match self.zoom {
                        Zoom::Fit => "Fit to screen".to_string(),
                        Zoom::Scale(s) => format!("{}%", (s * 100.0).round() as i32),
                    };
                    let edits_suffix = if self.edits.contains_key(&self.key()) {
                        format!(
                            " · {} edits",
                            self.edits.get(&self.key()).map(|v| v.len()).unwrap_or(0)
                        )
                    } else {
                        String::new()
                    };
                    ui.label(
                        egui::RichText::new(format!("{zoom_label}{edits_suffix}"))
                            .weak()
                            .size(12.),
                    )
                    .on_hover_text(format!(
                        "current zoom · each wheel notch steps {:.0}%",
                        self.prefs.wheel_zoom_pct.clamp(1.0, 80.0).round()
                    ));
                });
            });

            // clean expired state notifications
            if let Some((_, t)) = self.flash.clone() {
                if t.elapsed().as_secs_f32() >= 3.0 {
                    self.flash = None;
                }
            }
            if let Some((_, t)) = self.toast.clone() {
                if t.elapsed().as_secs_f32() >= 6.0 {
                    self.toast = None;
                }
            }
        }
    }

    // ------------------------------------------------------- image view

    fn view_ui(&mut self, ui: &mut egui::Ui) {
        if self.desktop.shelf {
            self.comic_home(ui);
            return;
        }
        if self.docs.is_empty() || (!self.desktop.reader && self.current_is_reader_only()) {
            self.welcome(ui);
            return;
        }
        if self.desktop.reader && self.pages() > 0 {
            let bounds = ui.available_rect_before_wrap();
            self.read_pages(ui);
            if !self.desktop.zen {
                self.progress(ui, bounds);
            }
            return;
        }
        let avail = ui.available_rect_before_wrap();
        // A viewport resize (entering/leaving fullscreen, dragging an edge) can
        // leave one or more frames painted with the old geometry — stretched or
        // torn content. Don't carry a zoom animation through the size change,
        // and keep repainting briefly so the settled frame shows fast.
        if (avail.size() - self.last_view_size).length() > 0.5 {
            self.last_view_size = avail.size();
            self.zoom_anim = None;
            self.repaint_until =
                Some(std::time::Instant::now() + std::time::Duration::from_secs_f32(0.6));
        }
        self.last_avail = avail;
        let resp = ui.allocate_rect(avail, egui::Sense::click_and_drag());
        let ctx = ui.ctx().clone();

        // View background (configurable; also carries the theme).
        ui.painter().rect_filled(
            avail,
            0.0,
            Self::bg_color(self.prefs.view_bg)
                .lerp_to_gamma(Self::bg_color(self.prefs.light_view_bg), self.light_mix()),
        );

        let prepared = self.prepare(&ctx);
        if self.desktop.compare {
            let badge = Rect::from_min_size(avail.min + Vec2::splat(12.), Vec2::new(83., 28.));
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("original-badge"),
            ));
            painter.rect_filled(badge, 6., Color32::from_black_alpha(195));
            painter.text(
                badge.center(),
                Align2::CENTER_CENTER,
                "Original",
                egui::FontId::proportional(13.),
                Color32::WHITE,
            );
        }
        let mut repainted_hints = false;
        let _ = &mut repainted_hints;

        match prepared {
            Prepared::Empty => self.welcome(ui),
            Prepared::Loading => {
                let center = avail.center();
                ui.put(
                    Rect::from_center_size(center - Vec2::new(0.0, 14.0), Vec2::splat(56.0)),
                    egui::Spinner::new().size(56.0),
                );
                ui.put(
                    Rect::from_center_size(center + Vec2::new(0.0, 48.0), Vec2::new(320.0, 22.0)),
                    egui::Label::new(egui::RichText::new("Loading…").size(14.0).weak()),
                );
                // keep polling the decode thread
                ctx.request_repaint();
            }
            Prepared::Failed(msg) => {
                ui.put(
                    avail,
                    egui::Label::new(
                        egui::RichText::new(format!("⚠ {msg}"))
                            .color(Color32::LIGHT_RED)
                            .size(15.0),
                    )
                    .wrap(),
                );
            }
            Prepared::Ready { texture, .. } => {
                let key = self.key();
                let img_size = self
                    .best_texture_size(&ctx)
                    .unwrap_or_else(|| Vec2::splat(1.0));
                let fit = self.fit_scale(avail.size(), &ctx);
                // Advance the smooth-zoom animation, then use displayed values.
                self.zoom_tick(&ctx);
                let (scale, mut pan) = self.zoom_display(fit);

                // Clamp pan per axis: when the image fits, center it; when it
                // overflows, keep an edge reachable (0 = left/top, negative =
                // right/bottom content).
                let size = Vec2::new(img_size.x * scale, img_size.y * scale);
                pan = Self::clamp_pan(pan, avail.size(), size);
                if self.zoom_anim.is_none() {
                    self.pan = pan;
                }
                let origin = avail.min + pan;
                let rect = Rect::from_min_size(origin, size);
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                ui.painter().image(texture.id(), rect, uv, Color32::WHITE);

                // ---- wheel zoom (raw events, proportional & consistent).
                // Gate on the pointer being over the image rect, NOT on
                // `resp.hovered()`: on Windows the later-registered edge-arrow
                // click zones can invalidate the response hover, which made
                // the wheel dead. Also ignore the wheel while the pointer is
                // over an overlay of ours (menu popup, fullscreen bars) —
                // egui paints those on their own layer, so scrolling the ⚙
                // menu used to zoom the image behind it.
                let pointer = ctx.input(|i| i.pointer.hover_pos());
                let over_img = pointer.is_some_and(|p| avail.contains(p));
                let over_overlay = pointer.is_some_and(|p| {
                    ctx.layer_id_at(p)
                        .is_some_and(|l| l != egui::LayerId::background())
                }) || ctx.any_popup_open();
                if !self.dialog.open && over_img && !over_overlay {
                    // Sum the raw wheel events of this frame, normalized to lines.
                    // (egui's smooth_scroll_delta keeps decaying for several
                    // frames after the wheel stops, which made zoom erratic.)
                    let wheel_lines = ctx.input(|i| {
                        i.raw
                            .events
                            .iter()
                            .filter_map(|e| match e {
                                egui::Event::MouseWheel { unit, delta, .. } => Some(match unit {
                                    egui::MouseWheelUnit::Line => delta.y,
                                    egui::MouseWheelUnit::Point => delta.y / 16.0,
                                    egui::MouseWheelUnit::Page => delta.y * 16.0,
                                }),
                                _ => None,
                            })
                            .sum::<f32>()
                    });
                    // Wheel = page turning (setting); Ctrl+wheel still zooms.
                    // A "burst" = the frames while wheel events keep coming;
                    // when a frame brings none, the burst ends and exactly
                    // one page turn happens (one notch = one page, whether
                    // the OS sends 1 or 2 raw events per notch). A long
                    // touchpad gesture flips at most every ~8 lines.
                    let ctrl = ctx.input(|i| i.modifiers.ctrl);
                    if self.prefs.wheel_pages && !ctrl && !self.crop_mode {
                        if wheel_lines.abs() > 0.01 {
                            self.wheel_page_acc += wheel_lines;
                            if self.wheel_page_acc.abs() >= 8.0 {
                                let next = self.wheel_page_acc < 0.0;
                                self.wheel_page_acc = 0.0;
                                self.do_action(
                                    &ctx,
                                    if next { Action::Next } else { Action::Prev },
                                );
                            }
                        } else if self.wheel_page_acc != 0.0 {
                            let next = self.wheel_page_acc < 0.0;
                            self.wheel_page_acc = 0.0;
                            self.do_action(&ctx, if next { Action::Next } else { Action::Prev });
                        }
                    } else if wheel_lines.abs() > 0.01 {
                        if let Some(p) = ctx.input(|i| i.pointer.hover_pos()) {
                            self.zoom_wheel(&ctx, wheel_lines, p);
                        }
                    }
                }

                // ---- hold ↓/↑ to scroll steadily (autoscroll)
                if self.prefs.autoscroll_speed > 0.01 && !self.crop_mode {
                    let down = ctx.input(|i| i.key_down(Key::ArrowDown));
                    let up = ctx.input(|i| i.key_down(Key::ArrowUp));
                    if down || up {
                        let dir: f32 = if down { 1.0 } else { -1.0 };
                        let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.05);
                        let v = self.prefs.autoscroll_speed.clamp(0.05, 5.0) * avail.size().y * dt;
                        // In Fit mode the painted pan is zero by definition —
                        // materialize the current fit scale so panning applies.
                        if self.zoom == Zoom::Fit {
                            self.zoom = Zoom::Scale(self.fit_scale(avail.size(), &ctx));
                        }
                        self.pan.y -= dir * v;
                        self.zoom_anim = None;
                        ctx.request_repaint();
                    }
                }

                // ---- drag pan (content follows the cursor)
                if resp.dragged() && !self.crop_mode {
                    self.pan += resp.drag_delta();
                    self.zoom_anim = None;
                }

                // ---- double click: fullscreen toggle (setting), else fit ↔ 100%
                if !self.crop_mode && resp.double_clicked() {
                    if self.prefs.dbl_fs {
                        self.do_action(&ctx, Action::Fullscreen);
                    } else if self.zoom == Zoom::Scale(1.0) {
                        self.reset_view();
                    } else {
                        self.enter_zoom100(&ctx);
                    }
                }

                // ---- edge hover arrows (appear at the window ends only
                //      when there is a previous/next page and the cursor
                //      is near that end)
                if !self.crop_mode {
                    if self.prefs.edges {
                        self.edge_arrows(ui, &ctx, avail);
                    }
                }

                // ---- overlay scrollbars when the image overflows
                if !self.crop_mode {
                    self.scrollbars(ui, avail, size);
                }

                // ---- crop
                if self.crop_mode {
                    self.crop_ui(ui, &ctx, rect, &resp, img_size);
                } else {
                    self.crop_start = None;
                    self.crop_rect = None;
                }

                // ---- zoom percentage overlay: big and bold at the bottom,
                //      low opacity, gone after a moment so it never gets in
                //      the way.
                if !self.crop_mode {
                    if !self.prefs.zoom_indicator || matches!(self.zoom, Zoom::Fit) {
                        self.zoom_flash = None;
                    }
                    if let Some(t) = self.zoom_flash {
                        let hold = self.prefs.indicator_time;
                        const FADE: f32 = 0.55;
                        let el = t.elapsed().as_secs_f32();
                        if el >= hold + FADE {
                            self.zoom_flash = None;
                        } else {
                            let vis = if el < hold {
                                1.0
                            } else {
                                1.0 - (el - hold) / FADE
                            };
                            let text = match self.zoom {
                                Zoom::Fit => "fit".to_string(),
                                Zoom::Scale(s) => {
                                    format!("{}%", (s * 100.0).round() as i32)
                                }
                            };
                            let size = ((avail.height() * 0.10).clamp(22.0, 100.0)
                                * (self.prefs.zoom_overlay_size.clamp(30.0, 150.0) / 100.0))
                                .clamp(14.0, 160.0);
                            let alpha = (vis.clamp(0.0, 1.0) * 0.40 * 255.0) as u8;
                            let color = if !ui.visuals().dark_mode {
                                Color32::from_black_alpha(alpha)
                            } else {
                                Color32::from_white_alpha(alpha)
                            };
                            let pos = Pos2::new(avail.center().x, avail.max.y - 16.0);
                            let font = egui::FontId::new(size, egui::FontFamily::Proportional);
                            let painter = ui.painter();
                            // egui's default font has no bold face: fake the
                            // weight by drawing the glyphs with a small offset.
                            let off = (size * 0.016).max(1.0);
                            for d in [
                                Vec2::new(0.0, 0.0),
                                Vec2::new(off, 0.0),
                                Vec2::new(-off, 0.0),
                                Vec2::new(0.0, off * 0.5),
                                Vec2::new(0.0, -off * 0.5),
                            ] {
                                painter.text(
                                    pos + d,
                                    Align2::CENTER_BOTTOM,
                                    &text,
                                    font.clone(),
                                    color,
                                );
                            }
                            // Holding the overlay still needs no frames at
                            // all; only wake up when the fade starts, and
                            // step the fade at 30 fps instead of burning a
                            // 60 fps redraw on a static image.
                            if el < hold {
                                ctx.request_repaint_after(std::time::Duration::from_secs_f32(
                                    (hold - el).max(0.005),
                                ));
                            } else {
                                ctx.request_repaint_after(std::time::Duration::from_secs_f32(
                                    1.0 / 30.0,
                                ));
                            }
                        }
                    }
                }
                let _ = key;
            }
        }
    }

    /// Big soft-edge chevron arrows at the window ends: a gentle gradient
    /// strip that fades out toward the image, an angular chevron in the
    /// flaticon "right arrow" style, and a quick fade + slide animation
    /// when it appears on hover. Only drawn while the cursor hovers the
    /// strip, and only when a previous/next page exists in the selection.
    /// Overlay scrollbars (right = vertical, bottom = horizontal) shown only
    /// when the zoomed image overflows the viewport. Dragging a thumb pans
    /// the image; they are painted last so they win interaction over the
    /// pan gesture underneath.
    fn scrollbars(&mut self, ui: &mut egui::Ui, avail: Rect, content: Vec2) {
        let vp = avail.size();
        if content.x <= vp.x && content.y <= vp.y {
            return;
        }
        let hover_col = ui.visuals().widgets.hovered.fg_stroke.color;
        let idle_col = Color32::from_white_alpha(90);
        let p = ui.painter();

        let v_show = content.y > vp.y + 1.0;
        let h_show = content.x > vp.x + 1.0;

        if v_show {
            let track = Rect::from_min_max(
                Pos2::new(avail.max.x - 12.0, avail.min.y + 2.0),
                Pos2::new(
                    avail.max.x - 4.0,
                    avail.max.y - if h_show { 12.0 } else { 2.0 },
                ),
            );
            let resp = ui.interact(track, egui::Id::unique("lumo-vscroll"), egui::Sense::drag());
            let frac = (vp.y / content.y).clamp(0.05, 1.0);
            let thumb_len = track.height() * frac;
            let scrollable = content.y - vp.y;
            let t = (-self.pan.y / scrollable).clamp(0.0, 1.0);
            let thumb = Rect::from_min_size(
                Pos2::new(track.min.x, track.min.y + t * (track.height() - thumb_len)),
                Vec2::new(track.width(), thumb_len),
            );
            if resp.hovered() || resp.dragged() {
                p.rect_filled(track, 4., Color32::from_black_alpha(55));
            }
            let inset = if resp.hovered() || resp.dragged() {
                0.
            } else {
                1.5
            };
            let thumb = thumb.shrink(inset);
            p.rect_filled(
                thumb,
                4.,
                if resp.hovered() || resp.dragged() {
                    hover_col
                } else {
                    idle_col
                },
            );
            p.rect_stroke(
                thumb,
                4.,
                egui::Stroke::new(1., Color32::from_black_alpha(85)),
                egui::StrokeKind::Outside,
            );
            if resp.dragged() {
                // Thumb down = view moves down = pan.y decreases (origin up).
                self.pan.y -= resp.drag_delta().y * (content.y / vp.y);
                self.zoom_anim = None;
            }
        }

        if h_show {
            let track = Rect::from_min_max(
                Pos2::new(avail.min.x + 2.0, avail.max.y - 12.0),
                Pos2::new(
                    avail.max.x - if v_show { 12.0 } else { 4.0 },
                    avail.max.y - 4.0,
                ),
            );
            let resp = ui.interact(track, egui::Id::unique("lumo-hscroll"), egui::Sense::drag());
            let frac = (vp.x / content.x).clamp(0.05, 1.0);
            let thumb_len = track.width() * frac;
            let scrollable = content.x - vp.x;
            let t = (-self.pan.x / scrollable).clamp(0.0, 1.0);
            let thumb = Rect::from_min_size(
                Pos2::new(track.min.x + t * (track.width() - thumb_len), track.min.y),
                Vec2::new(thumb_len, track.height()),
            );
            if resp.hovered() || resp.dragged() {
                p.rect_filled(track, 4., Color32::from_black_alpha(55));
            }
            let inset = if resp.hovered() || resp.dragged() {
                0.
            } else {
                1.5
            };
            let thumb = thumb.shrink(inset);
            p.rect_filled(
                thumb,
                4.,
                if resp.hovered() || resp.dragged() {
                    hover_col
                } else {
                    idle_col
                },
            );
            p.rect_stroke(
                thumb,
                4.,
                egui::Stroke::new(1., Color32::from_black_alpha(85)),
                egui::StrokeKind::Outside,
            );
            if resp.dragged() {
                self.pan.x -= resp.drag_delta().x * (content.x / vp.x);
                self.zoom_anim = None;
            }
        }
    }

    fn edge_arrows(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, avail: Rect) {
        let size = 40.0_f32.min(avail.width() * 0.28).min(avail.height());
        if size < 20. {
            return;
        }
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        for (left, available, icon, action) in [
            (
                true,
                self.selection_has_prev(),
                icons::Icon::Prev,
                Action::Prev,
            ),
            (
                false,
                self.selection_has_next(),
                icons::Icon::Next,
                Action::Next,
            ),
        ] {
            if !available {
                continue;
            }
            let inset = 18. + size / 2.;
            let center = Pos2::new(
                if left {
                    avail.left() + inset
                } else {
                    avail.right() - inset
                },
                avail.center().y,
            );
            let rect = Rect::from_center_size(center, Vec2::splat(size));
            let id = ui.scope_id().with(("edge-nav", left));
            let near = pointer
                .is_some_and(|pos| avail.contains(pos) && (pos.x - center.x).abs() < size * 1.35);
            let fade = ctx.animate_value_with_time(id, if near { 1. } else { 0. }, 0.12);
            if fade < 0.01 && !near {
                continue;
            }
            let response = ui
                .interact(rect, id, egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if response.clicked() {
                self.do_action(ctx, action);
            }
            let p = ui.painter();
            let alpha = if response.hovered() { 236. } else { 185. };
            p.circle_filled(
                center,
                size / 2.,
                Color32::from_rgba_unmultiplied(22, 26, 32, (alpha * fade) as u8),
            );
            p.circle_stroke(
                center,
                size / 2.,
                egui::Stroke::new(1., Color32::from_white_alpha((70. * fade) as u8)),
            );
            icons::paint(
                p,
                rect.shrink(size * 0.22),
                icon,
                Color32::from_white_alpha((255. * fade) as u8),
            );
        }
    }

    /// Is there a page before the current one anywhere in the selection?
    fn selection_has_prev(&self) -> bool {
        self.cur_doc > 0 || self.cur_page > 0
    }

    /// Is there a page after the current one anywhere in the selection?
    fn selection_has_next(&self) -> bool {
        let more_pages = self.cur_page + 1 < self.pages();
        let more_docs = self.cur_doc + 1 < self.docs.len();
        more_pages || more_docs
    }

    /// Wheel zoom: one ratio per wheel distance traveled, identical for mouse
    /// notches (Line unit) and trackpad pixels (Point unit). Percent per notch
    /// is user-configurable. Anchored at the cursor and animated smoothly.
    fn zoom_wheel(&mut self, ctx: &egui::Context, wheel_lines: f32, pointer: Pos2) {
        let avail = self.last_avail;
        if avail.is_negative() {
            return;
        }
        let fit = self.fit_scale(avail.size(), ctx);
        let old_scale = match self.zoom {
            Zoom::Fit => {
                if wheel_lines <= 0.0 {
                    return; // can't zoom out from fit
                }
                fit
            }
            Zoom::Scale(s) => s,
        };
        // positive wheel = zoom in; `wheel_zoom_pct`% per notch.
        let pct = self.prefs.wheel_zoom_pct.clamp(1.0, 80.0);
        let factor = (wheel_lines * (1.0 + pct / 100.0).ln())
            .exp()
            .clamp(0.80, 1.30);
        let new = (old_scale * factor).clamp(0.02, 40.0);
        self.zoom_flash = Some(Instant::now());

        // Anchor point is always computed from the *target* values below.
        let origin = self.view_origin(avail, ctx);
        let delta = if self.prefs.cursor_zoom {
            pointer
        } else {
            avail.center()
        } - origin;

        // animate from wherever we are displayed right now
        self.zoom_anim_start(fit);

        if new <= fit * 1.02 {
            self.zoom = Zoom::Fit;
            self.pan = Vec2::ZERO;
            return;
        }
        self.zoom = Zoom::Scale(new);
        // Keep the point under the cursor stable in image space (target pan).
        let ratio = new / old_scale;
        self.pan += delta - delta * ratio;
    }

    fn crop_ui(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        rect: Rect,
        resp: &egui::Response,
        img_size: Vec2,
    ) {
        let sx = rect.width() / img_size.x.max(1.0);
        let sy = rect.height() / img_size.y.max(1.0);
        let to_img = |p: Pos2| Pos2::new((p.x - rect.min.x) / sx, (p.y - rect.min.y) / sy);

        if resp.drag_started() {
            if let Some(p) = ctx.input(|i| i.pointer.press_origin()) {
                let p_img = to_img(p);
                if rect.contains(p) {
                    self.crop_start = Some(p_img);
                    self.crop_rect = None;
                }
            }
        }
        if let Some(start) = self.crop_start {
            if resp.dragged() {
                if let Some(p) = ctx.input(|i| i.pointer.hover_pos()) {
                    let p_img = to_img(rect.clamp(p));
                    self.crop_rect = Some(Rect::from_two_pos(start, p_img));
                }
            }
            if resp.drag_stopped() {
                if let Some(r) = self.crop_rect {
                    if r.width() < 4.0 || r.height() < 4.0 {
                        // too small to be a real selection: discard it
                        self.crop_rect = None;
                    }
                }
                // The box is finalized either way; the next drag starts a
                // fresh one and the apply/cancel bar may now appear.
                self.crop_start = None;
            }
        }

        // Overlay: dim everything outside the crop box, then park the
        // apply/cancel bar just under the selection (flipped above it when
        // there isn't room below).
        if let Some(cr) = self.crop_rect {
            let screen = Rect::from_min_size(
                rect.min + Vec2::new(cr.min.x * sx, cr.min.y * sy),
                Vec2::new(cr.width() * sx, cr.height() * sy),
            );
            let p = ui.painter();
            // Dim only what is outside the box: four strips around it.
            let left = Rect::from_min_max(
                Pos2::new(rect.min.x, rect.min.y),
                Pos2::new(screen.min.x, rect.max.y),
            );
            let right = Rect::from_min_max(
                Pos2::new(screen.max.x, rect.min.y),
                Pos2::new(rect.max.x, rect.max.y),
            );
            let top = Rect::from_min_max(
                Pos2::new(screen.min.x, rect.min.y),
                Pos2::new(screen.max.x, screen.min.y),
            );
            let bottom = Rect::from_min_max(
                Pos2::new(screen.min.x, screen.max.y),
                Pos2::new(screen.max.x, rect.max.y),
            );
            for r in [left, right, top, bottom] {
                if r.width() > 0.0 && r.height() > 0.0 {
                    p.rect_filled(r, 0.0, Color32::from_black_alpha(140));
                }
            }
            p.rect_stroke(
                screen,
                0.0,
                egui::Stroke::new(2.0, Color32::WHITE),
                egui::StrokeKind::Middle,
            );

            if self.prefs.crop_grid != 0 {
                let t = if self.prefs.crop_grid == 1 {
                    1. / 3.
                } else {
                    0.382
                };
                let guide = egui::Stroke::new(1., Color32::from_white_alpha(150));
                for f in [t, 1. - t] {
                    p.hline(screen.x_range(), screen.top() + screen.height() * f, guide);
                    p.vline(screen.left() + screen.width() * f, screen.y_range(), guide);
                }
            }
            // The bar only shows once the box is finalized (drag released).
            if self.crop_start.is_none() {
                let rect = rect.intersect(ui.clip_rect());
                let bar_w = 224.0;
                let bar_h = 40.0;
                let mut origin = Pos2::new(screen.center().x - bar_w / 2.0, screen.max.y + 10.0);
                if origin.y + bar_h > rect.max.y {
                    origin.y = (screen.min.y - bar_h - 10.0).max(rect.min.y);
                }
                origin.y = origin
                    .y
                    .clamp(rect.top(), (rect.bottom() - bar_h).max(rect.top()));
                origin.x = origin
                    .x
                    .clamp(rect.min.x, (rect.max.x - bar_w).max(rect.min.x));

                Area::new(egui::Id::unique("lumo-crop"))
                    .fixed_pos(origin)
                    .show(ctx, |ui| {
                        Frame::popup(ui.style())
                            .inner_margin(5.)
                            .corner_radius(9.)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.;
                                    if desktop::item(
                                        ui,
                                        icons::Icon::Check,
                                        "Apply crop",
                                        110.,
                                        true,
                                        true,
                                    )
                                    .on_hover_text("Apply crop · Enter")
                                    .clicked()
                                    {
                                        self.do_action(ctx, Action::CropApply);
                                    }
                                    if desktop::item(
                                        ui,
                                        icons::Icon::Close,
                                        "Cancel",
                                        96.,
                                        false,
                                        true,
                                    )
                                    .on_hover_text("Cancel · Esc")
                                    .clicked()
                                    {
                                        self.do_action(ctx, Action::CropCancel);
                                    }
                                });
                            });
                    });
            }
        }
    }
}

/// Natural-ish compare: runs of digits compare by value ("img2" < "img10").
fn nat_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut ai, mut bi) = (0, 0);
    let bytes = |s: &str, i: usize| s.as_bytes().get(i).copied().unwrap_or(0);
    loop {
        let ca = bytes(a, ai);
        let cb = bytes(b, bi);
        if ca == 0 && cb == 0 {
            return std::cmp::Ordering::Equal;
        }
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            // take the whole digit run on both sides
            let a0 = ai;
            let b0 = bi;
            while bytes(a, ai).is_ascii_digit() {
                ai += 1;
            }
            while bytes(b, bi).is_ascii_digit() {
                bi += 1;
            }
            let na: u64 = a[a0..ai].parse().unwrap_or(u64::MAX);
            let nb: u64 = b[b0..bi].parse().unwrap_or(u64::MAX);
            if na != nb {
                return na.cmp(&nb);
            }
        } else {
            let la = a[ai..].chars().next().unwrap_or('\0');
            let lb = b[bi..].chars().next().unwrap_or('\0');
            let fla = la.to_ascii_lowercase();
            let flb = lb.to_ascii_lowercase();
            match fla.cmp(&flb) {
                std::cmp::Ordering::Equal => {}
                other => return other,
            }
            ai += la.len_utf8().max(1);
            bi += lb.len_utf8().max(1);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Preferences,
    LeaveReader,
    Next,
    Prev,
    NextDoc,
    PrevDoc,
    First,
    Last,
    ZoomIn,
    ZoomOut,
    Fit,
    Zoom100,
    Open,
    Save,
    SaveAs,
    Copy,
    Undo,
    Redo,
    RotateL,
    RotateR,
    FlipH,
    FlipV,
    Compare,
    Sharpen,
    Crop,
    CropApply,
    CropCancel,
    Panel,
    Fullscreen,
    Slideshow,
    CheckUpdates,
    Exit,
}

impl Lumo {
    /// Capture the window rect and save settings + session once on close.
    // ------------------------------------------------------- updates

    /// Kick off a "is there a newer release?" check on a worker thread.
    fn start_update_check(&mut self, ctx: &egui::Context) {
        if self.update_rx.is_some() {
            return;
        }
        self.update_state = UpdateState::Checking;
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        crate::update::spawn_check(ctx.clone(), tx);
    }

    /// Start downloading + installing the offered version.
    fn start_update_download(&mut self, ctx: &egui::Context, url: String, size: u64) {
        if self.update_rx.is_some() {
            return;
        }
        self.update_state = UpdateState::Downloading {
            done: 0,
            total: size,
        };
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        crate::update::spawn_download(ctx.clone(), tx, url, size);
    }

    /// Consume finished worker messages.
    fn poll_update(&mut self) {
        let Some(rx) = self.update_rx.take() else {
            return;
        };
        // Terminal message arrived? (Downloading progress is not terminal —
        // more progress messages follow.)
        let mut done = false;
        while let Ok(m) = rx.try_recv() {
            match m {
                crate::update::Msg::Latest => {
                    done = true;
                    self.update_state = UpdateState::Latest;
                    self.flash = Some((
                        format!("Up to date  ·  v{}", env!("CARGO_PKG_VERSION")),
                        Instant::now(),
                    ));
                }
                crate::update::Msg::Available { version, url, size } => {
                    done = true;
                    self.update_state = UpdateState::Available {
                        version: version.clone(),
                        url,
                        size,
                    };
                    self.flash = Some((
                        format!(
                            "Update {version} available — click Install update in the status bar"
                        ),
                        Instant::now(),
                    ));
                }
                crate::update::Msg::Downloading { done: d, total } => {
                    self.update_state = UpdateState::Downloading { done: d, total };
                }
                crate::update::Msg::Ready(exe) => {
                    done = true;
                    self.update_state = UpdateState::Ready;
                    self.update_exe = Some(exe);
                    self.flash = Some((
                        "Update installed — restart lumo to apply".into(),
                        Instant::now(),
                    ));
                }
                crate::update::Msg::Failed(e) => {
                    done = true;
                    self.update_state = UpdateState::Failed(e);
                }
            }
        }
        if !done {
            // Worker still running — keep the receiver for the next frames.
            self.update_rx = Some(rx);
        }
    }

    /// Swap in the new exe and relaunch.
    fn restart_into_update(&mut self, ctx: &egui::Context) {
        // Prefer the path the new binary was written to. current_exe() would
        // resolve to the `.old` backup after the rename-swap (Linux).
        let exe = self
            .update_exe
            .clone()
            .or_else(|| std::env::current_exe().ok());
        if let Some(exe) = exe {
            // Reopen the same files: hand the original command line to the
            // new process (a bare restart would show an empty window).
            let args: Vec<_> = std::env::args_os().skip(1).collect();
            let _ = std::process::Command::new(exe).args(&args).spawn();
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn apply_fullscreen(&mut self, ctx: &egui::Context, enter: bool) {
        if self.prefs.fs_mask {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if enter {
            egui::viewport::WindowLevel::AlwaysOnTop
        } else {
            egui::viewport::WindowLevel::Normal
        }));
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(enter));
        if self.prefs.fs_mask {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        // The OS window resize arrives asynchronously; repaint for a
        // moment so no stale-geometry frame lingers on screen.
        self.repaint_until =
            Some(std::time::Instant::now() + std::time::Duration::from_secs_f32(1.2));
        ctx.request_repaint();
    }

    fn save_on_exit(&mut self, ctx: &egui::Context) {
        if self.exit_saved {
            return;
        }
        self.exit_saved = true;
        self.remember_page();
        self.leave_layout();
        if self.prefs.remember_win && !self.fullscreen {
            let vp = ctx.input(|i| i.viewport().clone());
            let rect = vp.inner_rect.or(vp.outer_rect);
            if let Some(r) = rect {
                if r.width() > 100.0 && r.height() > 100.0 {
                    self.win_rect = Some(r);
                }
            }
        }
        self.save_settings();
        if self.prefs.reopen_last {
            self.save_last_session();
        } else {
            Self::clear_last_session();
        }
    }

    /// Slideshow: advance on the timer, wrap or stop at the end.
    fn slideshow_tick(&mut self, ctx: &egui::Context) {
        if !self.sliding || self.docs.is_empty() {
            return;
        }
        let now = Instant::now();
        let secs = self.prefs.slide_secs.clamp(0.5, 120.0);
        let due = self
            .slide_next
            .unwrap_or(now + std::time::Duration::from_secs_f32(secs));
        if now >= due {
            self.slide_next = Some(now + std::time::Duration::from_secs_f32(secs));
            let last_doc = self.cur_doc + 1 >= self.docs.len();
            let last_page = self.cur_page + 1 >= self.pages();
            if last_doc && last_page && !self.prefs.slide_loop {
                self.sliding = false;
                self.slide_next = None;
                self.flash = Some(("Slideshow ended".into(), Instant::now()));
            } else {
                self.next_page();
            }
        }
        // egui sleeps while idle — wake it for the next slide.
        if let Some(t) = self.slide_next {
            let wait = (t - Instant::now()).as_secs_f32();
            if wait > 0.0 {
                ctx.request_repaint_after(std::time::Duration::from_secs_f32(wait + 0.01));
            }
        }
    }
}

impl eframe::App for Lumo {
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        let c = if self.desktop.reader && !self.desktop.shelf {
            self.reader_paper_color()
        } else {
            visuals.panel_fill
        };
        Color32::from_rgb(c.r(), c.g(), c.b()).to_normalized_gamma_f32()
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // One-time startup: theme, remembered window, launch state.
        if !self.startup_done {
            self.startup_done = true;
            desktop::fonts(ctx);
            if self.desktop.reader {
                self.load_library();
            }
            self.resume_page();
            crate::update::cleanup_backup();
            self.configure_theme(ctx, false);
            if self.prefs.update_check {
                self.start_update_check(ctx);
            }
            if self.prefs.start_fs && !self.fullscreen {
                self.do_action(ctx, Action::Fullscreen);
            }
        }
        if self.light != (ctx.theme() == egui::Theme::Light) {
            self.configure_theme(ctx, true);
        }
        self.animate_theme(ctx);
        // Persist window geometry and the open files when closing.
        if ctx.input(|i| i.viewport().close_requested()) {
            self.save_on_exit(ctx);
        }

        self.poll_worker();
        self.desktop_tick(ctx);
        if !self.desktop.reader {
            self.ensure_current();
            self.prefetch();
        }
        self.trim_cache();
        if let Some((enter, frames)) = self.fs_pending {
            if frames > 1 {
                self.fs_pending = Some((enter, frames - 1));
            } else {
                self.fs_pending = None;
                if enter {
                    self.apply_fullscreen(ctx, true);
                } else {
                    self.fs_was_maximized = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                }
            }
            ctx.request_repaint();
        }
        self.clamp_to_monitor(ctx);
        self.slideshow_tick(ctx);
        self.poll_update();

        // expire old toasts while hidden
        if let Some((_, t)) = self.toast.clone() {
            if t.elapsed().as_secs_f32() >= 6.0 {
                self.toast = None;
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Cover subpixel seams between dock frames and the canvas at fractional DPI.
        self.workspace_transition(ui);
        self.backdrop(ui);
        if self.desktop.reader && !self.desktop.comics.loaded {
            self.load_library();
        }
        self.library_tick(&ctx);
        self.incoming_files(&ctx);
        if self.desktop.zen && !self.desktop.reader {
            self.toggle_zen(&ctx);
        }
        if !self.dialog.open {
            self.handle_input(&ctx);
        }

        // In fullscreen the image gets the whole window: the top bar and
        // status line slide away, and reappear whenever the mouse moves.
        if self.fullscreen {
            let pos = ctx.input(|i| i.pointer.latest_pos());
            if pos != self.last_pointer {
                self.last_pointer = pos;
                self.chrome_until = Some(
                    std::time::Instant::now()
                        + std::time::Duration::from_secs_f32(self.prefs.chrome_hide_secs.max(0.0)),
                );
                // cursor stays visible while the bars are up
                if self.prefs.hide_cursor_secs > 0.0 {
                    self.cursor_until = Some(
                        std::time::Instant::now()
                            + std::time::Duration::from_secs_f32(self.prefs.hide_cursor_secs),
                    );
                }
            }
            // egui sleeps while idle; without this the expiry instant would
            // never be painted and the bars would stay on screen.
            if let Some(t) = self.chrome_until {
                let wait = (t - std::time::Instant::now()).as_secs_f32();
                if wait > 0.0 {
                    ctx.request_repaint_after(std::time::Duration::from_secs_f32(wait + 0.02));
                }
            }
            if self.prefs.hide_cursor_secs > 0.0 {
                let cursor_due = self.cursor_until.unwrap_or_else(|| {
                    std::time::Instant::now()
                        + std::time::Duration::from_secs_f32(self.prefs.hide_cursor_secs)
                });
                let wait = (cursor_due - std::time::Instant::now()).as_secs_f32();
                if wait > 0.0 {
                    ctx.request_repaint_after(std::time::Duration::from_secs_f32(wait + 0.02));
                }
            }
        } else {
            self.chrome_until = None;
            self.cursor_until = None;
        }
        let show_chrome = !self.fullscreen
            || self
                .chrome_until
                .is_some_and(|t| std::time::Instant::now() < t);
        // Hide the mouse cursor after it has been idle in fullscreen a while.
        if self.fullscreen
            && self.prefs.hide_cursor_secs > 0.0
            && !show_chrome
            && self
                .cursor_until
                .is_some_and(|t| std::time::Instant::now() >= t)
        {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        }

        // Drive the slide animation: full travel in 0.3 s.
        let target: f32 = if show_chrome { 1.0 } else { 0.0 };
        let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.05);
        let step = dt / 0.30;
        self.chrome_anim = if self.chrome_anim < target {
            (self.chrome_anim + step).min(target)
        } else {
            (self.chrome_anim - step).max(target)
        };
        if self.fullscreen && self.chrome_anim != target {
            ctx.request_repaint(); // keep the animation running
        }

        // Flush stale frames after a window resize (fullscreen toggles).
        if let Some(t) = self.repaint_until {
            if std::time::Instant::now() < t {
                ctx.request_repaint();
            } else {
                self.repaint_until = None;
            }
        }

        ui.spacing_mut().button_padding = Vec2::new(7., 4.);
        ui.spacing_mut().item_spacing.y = 5.;
        if !self.fullscreen {
            self.window_bar(ui);
        }
        if self.desktop.zen {
            ctx.set_cursor_icon(egui::CursorIcon::None);
        } else {
            self.topbar(ui);
        }
        self.desktop.compare &= !self.desktop.reader && !self.fullscreen;
        if self.prefs.status_visible && !self.desktop.reader {
            self.status(ui);
        }
        if !self.fullscreen {
            let right = if self.desktop.reader {
                self.desktop.settings
            } else {
                self.panel_open
            };
            self.library_panel(ui, ui.available_width() >= 710. || !right);
            let previous = self.adjust;
            self.studio(ui);
            if previous != self.adjust {
                self.desktop.compare = false;
                let key = self.key();
                self.redo.remove(&key);
                self.invalidate_edit(key);
            }
            self.filmstrip(ui);
        }

        CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
            if self.dialog.open {
                ui.disable();
            }
            self.view_ui(ui)
        });
        self.preferences(&ctx);

        if !self.desktop.zen
            && let Some((msg, _)) = self.toast.clone()
        {
            Area::new(egui::Id::unique("lumo-toast"))
                .anchor(Align2::LEFT_BOTTOM, [12.0, -12.0])
                .show(&ctx, |ui| {
                    ui.label(
                        egui::RichText::new(msg)
                            .color(Color32::LIGHT_RED)
                            .size(14.0),
                    );
                });
        }

        // Repaint while the current page's decode is in flight. (The live
        // adjust sliders already repaint on input; keeping a permanent
        // repaint loop whenever they are non-neutral burned 60 fps idle.)
        if self.pending.contains(&self.key()) {
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{nat_cmp, truncate_file_name};

    #[test]
    fn title_file_name_limit() {
        assert_eq!(truncate_file_name("short.png", 10), "short.png");
        assert_eq!(truncate_file_name("0123456789.png", 10), "0123456789...");
        // Counts characters, not bytes, and never splits a multi-byte char.
        assert_eq!(truncate_file_name("éééééé", 3), "ééé...");
        assert_eq!(truncate_file_name("ééé", 3), "ééé");
    }

    #[test]
    fn natural_order() {
        let mut names = vec!["img10.png", "img2.png", "Img1.png", "img20.png", "img3.png"];
        names.sort_by(|a, b| nat_cmp(a, b));
        assert_eq!(
            names,
            vec!["Img1.png", "img2.png", "img3.png", "img10.png", "img20.png"]
        );
    }

    #[test]
    fn natural_order_reversed() {
        let mut names = vec!["page 2", "page 10", "page 1"];
        names.sort_by(|a, b| nat_cmp(a, b));
        names.reverse();
        assert_eq!(names, vec!["page 10", "page 2", "page 1"]);
    }
}
