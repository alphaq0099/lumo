use super::*;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

pub(super) const STATUS: &[&str] = &[
    "Not started",
    "Reading",
    "Completed",
    "On hold",
    "Plan to read",
    "Dropped",
];
pub(super) const TYPES: &[&str] = &["Manga", "Manhwa", "Manhua", "Oneshot", "Comic"];
pub(super) const RATINGS: &[&str] = &["Safe", "Suggestive", "Erotica", "Pornographic"];
pub(super) fn rating_colors(rating: usize) -> (Color32, Color32) {
    match rating {
        1 => (
            Color32::from_rgb(245, 194, 66),
            Color32::from_rgba_unmultiplied(64, 52, 20, 225),
        ),
        2 => (
            Color32::from_rgb(255, 146, 72),
            Color32::from_rgba_unmultiplied(68, 38, 18, 225),
        ),
        3 => (
            Color32::from_rgb(255, 96, 96),
            Color32::from_rgba_unmultiplied(70, 24, 28, 225),
        ),
        _ => (
            Color32::from_rgb(56, 211, 132),
            Color32::from_rgba_unmultiplied(24, 58, 44, 225),
        ),
    }
}
const FILTER: &[&str] = &[
    "All chapters",
    "In progress",
    "Unread",
    "Completed",
    "Bookmarked",
];
#[derive(Default, Clone)]
pub(super) struct AdvancedFilter {
    pub(super) tag_state: BTreeMap<String, i8>, // 1 = include, -1 = exclude
    pub(super) type_state: [i8; 5],
    pub(super) rating_state: [i8; 4],
    pub(super) min_chapters: String,
    pub(super) max_chapters: String,
}
impl AdvancedFilter {
    pub(super) fn active_count(&self) -> usize {
        self.tag_state.values().filter(|&&v| v != 0).count()
            + self.type_state.iter().filter(|&&v| v != 0).count()
            + self.rating_state.iter().filter(|&&v| v != 0).count()
            + (!self.min_chapters.trim().is_empty()) as usize
            + (!self.max_chapters.trim().is_empty()) as usize
    }
    pub(super) fn clear(&mut self) {
        self.tag_state.clear();
        self.type_state = [0; 5];
        self.rating_state = [0; 4];
        self.min_chapters.clear();
        self.max_chapters.clear();
    }
    pub(super) fn matches(&self, book: &Book, chapters: usize) -> bool {
        let t = book.media_type.min(TYPES.len() - 1);
        if self.type_state[t] == -1 {
            return false;
        }
        if self.type_state.iter().any(|&v| v == 1) && self.type_state[t] != 1 {
            return false;
        }
        let r = book.rating.min(RATINGS.len() - 1);
        if self.rating_state[r] == -1 {
            return false;
        }
        if self.rating_state.iter().any(|&v| v == 1) && self.rating_state[r] != 1 {
            return false;
        }
        let tags: Vec<&str> = book
            .tags
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        for (name, &state) in &self.tag_state {
            let has = tags.iter().any(|v| v.eq_ignore_ascii_case(name));
            if state == 1 && !has {
                return false;
            }
            if state == -1 && has {
                return false;
            }
        }
        if let Ok(min) = self.min_chapters.trim().parse::<usize>()
            && chapters < min
        {
            return false;
        }
        if let Ok(max) = self.max_chapters.trim().parse::<usize>()
            && chapters > max
        {
            return false;
        }
        true
    }
}
fn cycle_tri_state(v: &mut i8) {
    *v = match *v {
        0 => 1,
        1 => -1,
        _ => 0,
    };
}
fn filter_chip_dot(ui: &mut Ui, label: &str, dot: Option<Color32>, state: &mut i8) {
    let (prefix, fg, bg, stroke) = match *state {
        1 => (
            "+ ",
            Color32::from_rgb(66, 214, 146),
            Color32::from_rgba_unmultiplied(24, 58, 44, 225),
            Color32::from_rgb(66, 214, 146).gamma_multiply(0.7),
        ),
        -1 => (
            "− ",
            Color32::from_rgb(255, 118, 118),
            Color32::from_rgba_unmultiplied(70, 24, 28, 225),
            Color32::from_rgb(255, 118, 118).gamma_multiply(0.7),
        ),
        _ => (
            "",
            ui.visuals().text_color(),
            ui.visuals().widgets.inactive.weak_bg_fill,
            ui.visuals().window_stroke.color,
        ),
    };
    let text = format!("{prefix}{label}");
    let font = egui::FontId::proportional(12.);
    let text_w = ui
        .painter()
        .layout_no_wrap(text.clone(), font.clone(), fg)
        .size()
        .x;
    let dot_space = if dot.is_some() && *state == 0 {
        12.
    } else {
        0.
    };
    let (r, resp) =
        ui.allocate_exact_size(Vec2::new(text_w + 18. + dot_space, 26.), Sense::click());
    let fill = if resp.hovered() && *state == 0 {
        ui.visuals().widgets.hovered.weak_bg_fill
    } else {
        bg
    };
    ui.painter().rect_filled(r, 6., fill);
    ui.painter().rect_stroke(
        r,
        6.,
        egui::Stroke::new(1., stroke),
        egui::StrokeKind::Inside,
    );
    let mut tx = r.left() + 9.;
    if let Some(d) = dot
        && *state == 0
    {
        ui.painter()
            .circle_filled(Pos2::new(tx + 3., r.center().y), 3.4, d);
        tx += dot_space;
    }
    ui.painter().text(
        Pos2::new(tx, r.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        fg,
    );
    if resp.clicked() {
        cycle_tri_state(state);
    }
}
fn filter_chip(ui: &mut Ui, label: &str, state: &mut i8) {
    filter_chip_dot(ui, label, None, state);
}
fn title_word_suggestions(titles: &[String], query: &str) -> Vec<String> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    let mut prefix = Vec::new();
    let mut other = Vec::new();
    for title in titles {
        for raw in title.split(|c: char| {
            c.is_whitespace()
                || matches!(c, '-' | '_' | ':' | '/' | '(' | ')' | '[' | ']' | ',' | '.')
        }) {
            let w = raw.trim();
            if w.len() < 2 {
                continue;
            }
            let wl = w.to_lowercase();
            if wl == q || !wl.contains(&q) || !seen.insert(wl.clone()) {
                continue;
            }
            if wl.starts_with(&q) {
                prefix.push(w.to_owned());
            } else {
                other.push(w.to_owned());
            }
        }
    }
    prefix.sort_by_key(|a| (a.len(), a.to_lowercase()));
    other.sort_by_key(|a| (a.len(), a.to_lowercase()));
    prefix.extend(other);
    prefix.truncate(8);
    prefix
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct State {
    pub(super) home: super::home::Home,
    pub(super) series: BTreeMap<PathBuf, Book>,
    chapters: BTreeMap<PathBuf, Mark>,
    pub(super) collections: BTreeSet<String>,
    pub(super) history: Vec<PathBuf>,
    pub(super) last: Option<PathBuf>,
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Book {
    pub(super) tags: String,
    pub(super) lists: String,
    pub(super) status: usize,
    pub(super) media_type: usize,
    pub(super) rating: usize,
    last: Option<PathBuf>,
    cover: Option<(PathBuf, usize)>,
    layout: Option<Layout>,
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Mark {
    read: bool,
    bookmark: bool,
    page: usize,
    count: usize,
    offset: f32,
    pan: [f32; 2],
    thumb: usize,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Layout {
    rtl: bool,
    mode: usize,
    fit: usize,
    width: f32,
    gap: f32,
}
impl Layout {
    fn current(l: &Lumo) -> Self {
        Self {
            rtl: l.prefs.rtl,
            mode: l.prefs.read_mode,
            fit: l.prefs.reader_fit,
            width: l.desktop.width,
            gap: l.desktop.gap,
        }
    }
    fn apply(self, l: &mut Lumo) {
        l.prefs.rtl = self.rtl;
        l.prefs.read_mode = self.mode.min(2);
        l.prefs.reader_fit = self.fit.min(2);
        l.desktop.width = self.width.clamp(0.3, 1.);
        l.desktop.gap = self.gap.clamp(0., 100.);
        l.prefs.reader_width = l.desktop.width * 100.;
        l.prefs.gap = l.desktop.gap;
    }
}
#[derive(Default)]
pub(super) struct Runtime {
    pub(super) data: State,
    filter: usize,
    desc: bool,
    jump: bool,
    active: Option<(PathBuf, Layout)>,
    pub(super) scan: Option<Instant>,
    pub(super) scanner: Option<mpsc::Receiver<(Vec<PathBuf>, u64)>>,
    pub(super) bytes: u64,
    metadata: BTreeMap<PathBuf, Info>,
    pending: Option<mpsc::Receiver<(PathBuf, Info)>>,
    background: Option<(PathBuf, usize, Tex)>,
    blur: Option<mpsc::Receiver<(PathBuf, usize, Option<ColorImage>)>>,
    failed: Option<(PathBuf, usize)>,
    hide_thumbs: bool,
    pub(super) editing_tags: Option<PathBuf>,
    pub(super) editing_collections: Option<PathBuf>,
    pub(super) adding_to_collection: Option<String>,
    pub(super) creating_collection: bool,
    pub(super) new_collection: String,
    pub(super) col_query: String,
    pub(super) col_focus: bool,
    pub(super) col_creating: bool,
    pub(super) col_new_name: String,
    pub(super) add_series_query: String,
    pub(super) add_series_status: usize,
    pub(super) focus_input: bool,
    pub(super) advanced: AdvancedFilter,
    pub(super) advanced_open: bool,
    pub(super) adv_show_all_tags: bool,
    pub(super) adv_focus: bool,
    pub(super) sidebar_tab: usize,
    pub(super) carousel_idx: usize,
    pub(super) carousel_dir: f32,
    pub(super) carousel_anim: Option<Instant>,
    pub(super) managing_folders: bool,
}
#[derive(Default, Debug)]
struct Info {
    pages: usize,
    bytes: u64,
    author: String,
    genre: String,
    summary: String,
    status: String,
    volume: String,
    number: String,
    title: String,
}
fn metadata(path: &Path) -> Option<Info> {
    use std::io::Read;
    if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("rar") || ext.eq_ignore_ascii_case("cbr"))
    {
        let listing = unrar::Archive::new(path).open_for_listing().ok()?;
        for item in listing.flatten() {
            if item.is_file()
                && item.unpacked_size <= 512 * 1024
                && item
                    .filename
                    .file_name()?
                    .to_str()?
                    .eq_ignore_ascii_case("ComicInfo.xml")
            {
                let bytes = crate::archive::read_rar_member(path, item.filename.to_str()?).ok()?;
                return parse_xml(std::str::from_utf8(&bytes).ok()?);
            }
        }
        return None;
    }
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
    let name = zip
        .file_names()
        .flatten()
        .find(|n| {
            n.rsplit('/')
                .next()
                .is_some_and(|n| n.eq_ignore_ascii_case("ComicInfo.xml"))
        })?
        .to_string();
    let mut xml = String::new();
    zip.by_name(&name)
        .ok()?
        .take(512 * 1024)
        .read_to_string(&mut xml)
        .ok()?;
    parse_xml(&xml)
}
fn parse_xml(xml: &str) -> Option<Info> {
    let tree = roxmltree::Document::parse(xml).ok()?;
    let field = |key: &str| {
        tree.root_element()
            .children()
            .find(|e| e.has_tag_name(key))
            .and_then(|e| e.text())
            .unwrap_or("")
            .trim()
            .to_owned()
    };
    Some(Info {
        pages: field("PageCount").parse().unwrap_or_default(),
        bytes: 0,
        author: field("Writer"),
        genre: field("Genre"),
        summary: field("Summary"),
        status: field("Status"),
        volume: field("Volume"),
        number: field("Number"),
        title: field("Title"),
    })
}
static NUM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[\s._\-])(?:chapter|ch|c|#)[\s._\-]*(\d+(?:\.\d+)?)").unwrap()
});
static VOL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:^|[\s._\-])v(?:ol(?:ume)?)?[\s._\-]*(\d+)").unwrap());
static PLAIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+(?:\.\d+)?)\b").unwrap());
fn clean(n: &str) -> String {
    let n = n.trim_start_matches('0');
    if n.is_empty() {
        "0".into()
    } else if n.starts_with('.') {
        format!("0{n}")
    } else {
        n.to_owned()
    }
}
fn label(path: &Path, info: Option<&Info>) -> (String, String, String) {
    let raw = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .replace('_', " ");
    let vol = info
        .map(|m| m.volume.clone())
        .filter(|s| !s.is_empty())
        .or_else(|| volume_dir(path).map(clean))
        .or_else(|| VOL.captures(&raw).map(|m| clean(&m[1])))
        .unwrap_or_default();
    let found = NUM.captures(&raw).or_else(|| PLAIN.captures(&raw));
    let number = info
        .map(|m| m.number.clone())
        .filter(|s| !s.is_empty())
        .or_else(|| found.as_ref().map(|m| clean(&m[1])))
        .unwrap_or_default();
    let tail = found
        .as_ref()
        .map(|m| {
            NUM.replace_all(&raw[m.get(0).unwrap().end()..], "")
                .to_string()
        })
        .unwrap_or_default();
    let text = info
        .map(|m| m.title.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&tail)
        .trim_matches([' ', '-', '[', ']', '.', ':']);
    let title = if number.is_empty() {
        raw
    } else if text.is_empty() {
        format!("Chapter {number}")
    } else {
        format!("Chapter {number} · {text}")
    };
    (vol, number, title)
}
fn missing(nums: &BTreeSet<u32>) -> Vec<String> {
    nums.iter()
        .zip(nums.iter().skip(1))
        .filter_map(|(&a, &b)| match b - a {
            0 | 1 => None,
            2 => Some((a + 1).to_string()),
            _ => Some(format!("{}–{}", a + 1, b - 1)),
        })
        .collect()
}
impl Library {
    pub(super) fn repair_progress(&mut self) -> bool {
        let mut changed = false;
        for m in self.runtime.data.chapters.values_mut() {
            if m.count > 0 && m.page == m.count - 1 && !m.read {
                m.read = true;
                changed = true;
            }
        }
        let folders: Vec<_> = self.groups.keys().cloned().collect();
        for folder in folders {
            changed |= self.sync_series_status(&folder);
        }
        changed
    }
    pub(super) fn sync_series_status(&mut self, folder: &Path) -> bool {
        let Some(ids) = self.groups.get(folder) else {
            return false;
        };
        if ids.is_empty() {
            return false;
        }
        let all_read = ids.iter().all(|&i| self.mark(i).read);
        let book = self
            .runtime
            .data
            .series
            .entry(folder.to_owned())
            .or_default();
        if all_read && matches!(book.status, 0 | 1 | 4) {
            book.status = 2;
            true
        } else if !all_read && book.status == 2 {
            book.status = 1;
            true
        } else {
            false
        }
    }
    fn suggested(&self, ids: &[usize], last: Option<&PathBuf>) -> usize {
        let pos = ids
            .iter()
            .position(|&i| Some(&self.paths[i]) == last)
            .unwrap_or(0);
        ids[pos..]
            .iter()
            .chain(&ids[..pos])
            .copied()
            .find(|&i| !self.mark(i).read)
            .unwrap_or(ids[0])
    }
    pub(super) fn page_total(&self, ids: &[usize]) -> Option<usize> {
        ids.iter()
            .map(|&i| {
                let n = self.mark(i).count.max(
                    self.runtime
                        .metadata
                        .get(&self.paths[i])
                        .map_or(0, |v| v.pages),
                );
                (n > 0).then_some(n)
            })
            .sum()
    }
    pub(super) fn series_pages(&self, ids: &[usize]) -> Option<(usize, usize)> {
        let total = self.page_total(ids)?;
        if total == 0 {
            return None;
        }
        let done = ids
            .iter()
            .map(|&i| {
                let m = self.mark(i);
                if m.read {
                    self.page_total(&[i]).unwrap_or_default()
                } else {
                    m.page.saturating_add(1).min(m.count)
                }
            })
            .sum();
        Some((done, total))
    }
    fn mark(&self, i: usize) -> Mark {
        self.runtime
            .data
            .chapters
            .get(&self.paths[i])
            .cloned()
            .unwrap_or_default()
    }
    pub(super) fn book(&self, p: &Path) -> Book {
        self.runtime.data.series.get(p).cloned().unwrap_or_default()
    }
    pub(super) fn all_collections(&self) -> BTreeSet<String> {
        let mut out = self.runtime.data.collections.clone();
        for p in self.groups.keys() {
            if !self.show_hidden && self.is_hidden(p) {
                continue;
            }
            for name in self
                .book(p)
                .lists
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty())
            {
                out.insert(name.to_owned());
            }
        }
        out
    }
    pub(super) fn series_collections(&self, folder: &Path) -> Vec<String> {
        self.book(folder)
            .lists
            .split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(String::from)
            .collect()
    }
    pub(super) fn collection_count(&self, name: &str) -> usize {
        self.groups
            .keys()
            .filter(|p| !self.is_hidden(p))
            .filter(|p| {
                self.book(p)
                    .lists
                    .split(',')
                    .map(str::trim)
                    .any(|v| v == name)
            })
            .count()
    }
    pub(super) fn set_series_collection(&mut self, folder: &Path, name: &str, member: bool) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let mut items: Vec<String> = self
            .series_collections(folder)
            .into_iter()
            .filter(|v| v != name)
            .collect();
        if member {
            items.push(name.to_owned());
            self.runtime.data.collections.insert(name.to_owned());
        }
        self.runtime
            .data
            .series
            .entry(folder.to_owned())
            .or_default()
            .lists = items.join(", ");
    }
    pub(super) fn create_collection(&mut self, name: &str, attach: Option<&Path>) -> bool {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return false;
        }
        self.runtime.data.collections.insert(trimmed.to_owned());
        if let Some(folder) = attach {
            self.set_series_collection(folder, trimmed, true);
        }
        true
    }
    pub(super) fn delete_collection(&mut self, name: &str) {
        self.runtime.data.collections.remove(name);
        for book in self.runtime.data.series.values_mut() {
            let items: Vec<&str> = book
                .lists
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty() && *v != name)
                .collect();
            book.lists = items.join(", ");
        }
        if self.list == name {
            self.list.clear();
        }
    }
    fn cover(&self, p: &Path, first: usize) -> (PathBuf, usize) {
        self.runtime
            .data
            .series
            .get(p)
            .and_then(|b| b.cover.clone())
            .unwrap_or_else(|| (self.paths[first].clone(), 0))
    }
    pub(super) fn fetch_info(&mut self, ids: &[usize], ctx: &egui::Context) {
        let rt = &mut self.runtime;
        if let Some(rx) = &rt.pending {
            match rx.try_recv() {
                Ok((p, m)) => {
                    rt.metadata.insert(p, m);
                    rt.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => return,
                _ => rt.pending = None,
            }
        }
        let Some(p) = ids
            .iter()
            .map(|&i| &self.paths[i])
            .find(|p| !rt.metadata.contains_key(*p))
            .cloned()
        else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        rt.pending = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut info = metadata(&p).unwrap_or_default();
            info.bytes = std::fs::metadata(&p).map_or(0, |f| f.len());
            if info.pages == 0
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "zip" | "cbz"))
            {
                if let Some(zip) = std::fs::File::open(&p)
                    .ok()
                    .and_then(|f| zip::ZipArchive::new(f).ok())
                {
                    info.pages = zip
                        .file_names()
                        .flatten()
                        .filter(|n| {
                            n.rsplit_once('.')
                                .is_some_and(|(_, ext)| doc::is_image_ext(ext))
                        })
                        .count();
                }
            }
            let _ = tx.send((p, info));
            ctx.request_repaint();
        });
    }
}
impl Lumo {
    pub(in crate::app) fn library_tick(&mut self, ctx: &egui::Context) {
        if !self.desktop.reader {
            return;
        }
        let lib = &mut self.desktop.comics;
        let mut changed = false;
        if let Some(rx) = &lib.runtime.scanner {
            match rx.try_recv() {
                Ok((paths, bytes)) => {
                    lib.runtime.bytes = bytes;
                    lib.runtime.scanner = None;
                    if lib.runtime.scan.is_some() {
                        for root in std::mem::take(&mut lib.pending_roots) {
                            if !paths.iter().any(|p| p.starts_with(&root)) {
                                self.toast = Some((
                                    format!(
                                        "No comic archives or PDFs found in {}",
                                        root.display()
                                    ),
                                    Instant::now(),
                                ));
                            }
                        }
                    }
                    for p in paths {
                        lib.index(p);
                    }
                    changed = lib.record_arrivals();
                    changed |= lib.repair_progress();
                }
                Err(mpsc::TryRecvError::Disconnected) => lib.runtime.scanner = None,
                _ => {}
            }
        }
        if (!lib.folders.is_empty() || !lib.files.is_empty())
            && lib.runtime.scanner.is_none()
            && lib
                .runtime
                .scan
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(6))
        {
            lib.runtime.scan = Some(Instant::now());
            let folders = lib.folders.clone();
            let files = lib.files.clone();
            let (tx, rx) = mpsc::channel();
            lib.runtime.scanner = Some(rx);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let mut found = files;
                found.extend(folders.iter().flat_map(|p| comics_in(p)));
                let mut bytes = 0;
                let paths = found
                    .into_iter()
                    .filter(|p| {
                        if let Ok(m) = p.metadata() {
                            bytes += m.len();
                            true
                        } else {
                            false
                        }
                    })
                    .collect();
                let _ = tx.send((paths, bytes));
                ctx.request_repaint();
            });
        }
        if !lib.folders.is_empty() {
            ctx.request_repaint_after(Duration::from_secs(6));
        }
        if changed {
            self.save_library();
        }
    }
    pub(super) fn capture_progress(&mut self) {
        if !self.desktop.reader || self.desktop.shelf {
            return;
        }
        let Some(d) = self.doc().filter(|d| d.kind != doc::DocKind::Image) else {
            return;
        };
        let path = d.path.clone();
        let Some(folder) = self.desktop.comics.series_key(&path) else {
            return;
        };
        let layout = Layout::current(self);
        let count = self.pages();
        let page = self.cur_page;
        let key = self.key();
        let lib = &mut self.desktop.comics;
        if !lib.folders.iter().any(|p| folder.starts_with(p)) {
            lib.files.insert(path.clone());
        }
        let book = lib.runtime.data.series.entry(folder.clone()).or_default();
        book.layout = Some(layout);
        if book.status == 0 || book.status == 4 {
            book.status = 1;
        }
        let history = &mut lib.runtime.data.history;
        if history.first() != Some(&path) {
            history.retain(|p| p != &path);
            history.insert(0, path.clone());
        }
        history.truncate(self.prefs.history_limit);
        if count > 0 && page + 1 == count {
            lib.runtime
                .data
                .chapters
                .entry(path.clone())
                .or_default()
                .read = true;
        }
        if self.prefs.resume && count > 0 {
            let b = lib.runtime.data.series.entry(folder.clone()).or_default();
            b.last = Some(path.clone());
            lib.runtime.data.last = Some(path.clone());
            let m = lib.runtime.data.chapters.entry(path).or_default();
            m.page = page;
            m.count = count;
            if page + 1 == count {
                m.read = true;
            }
            m.offset = if self.desktop.anchor == Some(key) {
                self.desktop.fraction
            } else {
                0.
            };
            m.pan = [self.desktop.page_pan.x, self.desktop.page_pan.y];
        }
        lib.sync_series_status(&folder);
        self.save_library();
    }
    pub(in crate::app) fn leave_layout(&mut self) {
        if let Some((_, layout)) = self.desktop.comics.runtime.active.take() {
            layout.apply(self);
        }
    }
    pub(super) fn restore_series(&mut self) -> bool {
        let Some(d) = self.doc().filter(|d| d.kind != doc::DocKind::Image) else {
            return false;
        };
        let path = d.path.clone();
        let Some(folder) = self.desktop.comics.series_key(&path) else {
            return false;
        };
        let same = self
            .desktop
            .comics
            .runtime
            .active
            .as_ref()
            .is_some_and(|(f, _)| *f == folder);
        if !same {
            self.leave_layout();
            self.desktop.comics.runtime.active = Some((folder.clone(), Layout::current(self)));
            if let Some(layout) = self.desktop.comics.book(&folder).layout {
                layout.apply(self);
            }
        }
        if !self.prefs.resume {
            return false;
        }
        let Some(m) = self
            .desktop
            .comics
            .runtime
            .data
            .chapters
            .get(&path)
            .cloned()
            .filter(|m| m.count > 0)
        else {
            return false;
        };
        self.goto(self.cur_doc, m.page);
        self.desktop.anchor = Some(self.key());
        self.desktop.fraction = m.offset.clamp(0., 1.);
        self.desktop.pan_key = Some((self.key(), self.prefs.reader_fit, self.prefs.read_mode));
        self.desktop.page_pan = Vec2::new(m.pan[0], m.pan[1]);
        true
    }
    pub(in crate::app) fn set_cover(&mut self, path: PathBuf, page: usize, folder: PathBuf) {
        self.desktop
            .comics
            .runtime
            .data
            .series
            .entry(folder)
            .or_default()
            .cover = Some((path, page));
        self.reset_covers();
    }
    pub(in crate::app) fn refresh_library(&mut self, ctx: &egui::Context) {
        let lib = &mut self.desktop.comics;
        for p in lib.files.clone() {
            if p.is_file() {
                lib.index(p);
            }
        }
        let rt = &mut lib.runtime;
        rt.scan = None;
        rt.scanner = None;
        rt.pending = None;
        rt.blur = None;
        rt.metadata.clear();
        self.desktop.pending = None;
        self.reset_covers();
        self.library_tick(ctx);
        self.toast = Some(("Refreshing library…".into(), Instant::now()));
        ctx.request_repaint();
    }
    fn reset_covers(&mut self) {
        self.desktop.comics.runtime.background = None;
        self.desktop.comics.runtime.failed = None;
        self.desktop
            .previews
            .retain(|((k, _), _)| k.0 < usize::MAX - 1);
        self.save_library();
    }
    pub(in crate::app) fn cover_source(&self, k: PageKey) -> Option<(PathBuf, usize)> {
        let lib = &self.desktop.comics;
        let p = lib.paths.get(k.1)?;
        if k.0 == usize::MAX {
            Some(lib.cover(&lib.series_key(p)?, k.1))
        } else {
            Some((p.clone(), lib.mark(k.1).thumb))
        }
    }
    fn blurred(&mut self, ctx: &egui::Context, p: PathBuf, page: usize) -> Option<Tex> {
        let rt = &mut self.desktop.comics.runtime;
        if let Some(rx) = &rt.blur {
            match rx.try_recv() {
                Ok((path, n, img)) => {
                    rt.blur = None;
                    if let Some(img) = img {
                        rt.background = Some((
                            path,
                            n,
                            ctx.load_texture("series-blur", img, egui::TextureOptions::LINEAR),
                        ));
                    } else {
                        rt.failed = Some((path, n));
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return None,
                _ => rt.blur = None,
            }
        }
        if let Some((path, n, t)) = &rt.background
            && *path == p
            && *n == page
        {
            return Some(t.clone());
        }
        if rt.failed.as_ref() == Some(&(p.clone(), page)) {
            return None;
        }
        let (tx, rx) = mpsc::channel();
        rt.blur = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let img = (|| {
                let d = doc::expand(&p);
                let img = decode::decode_now(d.pages.get(page)?).ok()?;
                let blur = img.thumbnail(180, 180).blur(5.).to_rgba8();
                Some(ColorImage::from_rgba_unmultiplied(
                    [blur.width() as usize, blur.height() as usize],
                    blur.as_raw(),
                ))
            })();
            let _ = tx.send((p, page, img));
            ctx.request_repaint();
        });
        None
    }

    pub(in crate::app) fn reader_history(&mut self, ui: &mut Ui) {
        let lib = &self.desktop.comics;
        let mut history = lib.runtime.data.history.clone();
        if history.is_empty() {
            history.extend(lib.runtime.data.last.clone());
        }
        history.retain(|p| {
            lib.series_key(p).is_some_and(|f| {
                lib.groups.contains_key(&f) && (lib.show_hidden || !lib.is_hidden(&f))
            })
        });
        if history.is_empty() {
            ui.weak("No chapters opened yet");
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("reader-history")
            .show(ui, |ui| {
                for path in history {
                    let lib = &self.desktop.comics;
                    let Some(i) = lib.paths.iter().position(|p| p == &path) else {
                        continue;
                    };
                    let name = lib
                        .series_key(&path)
                        .as_deref()
                        .map(series_name)
                        .unwrap_or_default()
                        .to_owned();
                    let mark = lib.mark(i);
                    let mut chapter = lib.chapter_label(i);
                    if mark.count > 0 {
                        chapter.push_str(&format!("  ·  p. {}", mark.page + 1));
                    }
                    let row = egui::Frame::NONE.inner_margin(6.).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(
                            egui::Label::new(RichText::new(name).family(desktop::heading_font()))
                                .truncate(),
                        );
                        ui.add(
                            egui::Label::new(RichText::new(chapter).weak().size(12.)).truncate(),
                        );
                    });
                    let response =
                        ui.interact(row.response.rect, ui.scope_id().with(i), Sense::click());
                    if response.hovered() {
                        ui.painter().rect_filled(
                            response.rect,
                            5.,
                            desktop::accent(ui).gamma_multiply(0.14),
                        );
                    }
                    if response.clicked() {
                        self.open_entry(i, true);
                    }
                    ui.separator();
                }
            });
    }
    pub(in crate::app) fn chapter_sort(&mut self, ui: &mut Ui) {
        let desc = self.desktop.comics.runtime.desc;
        let label = if desc { "Newest first" } else { "Oldest first" };
        let btn = dropdown_button(ui, label, 112., 30., false, None);
        let mut picked = None;
        egui::Popup::from_toggle_button_response(&btn)
            .width(146.)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
            .show(|ui| {
                popup_frame(ui, 134., |ui, w| {
                    if popup_select_row(ui, "Oldest first", !desc, w).clicked() {
                        picked = Some(false);
                    }
                    if popup_select_row(ui, "Newest first", desc, w).clicked() {
                        picked = Some(true);
                    }
                });
            });
        if let Some(d) = picked {
            self.desktop.comics.runtime.desc = d;
        }
    }
    fn modal_shell(
        ctx: &egui::Context,
        id: &str,
        title: &str,
        subtitle: Option<&str>,
        width: f32,
        mut header_right: impl FnMut(&mut Ui),
        body: impl FnOnce(&mut Ui, f32),
        footer: impl FnOnce(&mut Ui) -> bool,
    ) -> bool {
        let w = (ctx.content_rect().width() - 48.).clamp(300., width);
        let mut closed = false;
        let modal = egui::Modal::new(egui::Id::unique(id))
            .backdrop_color(Color32::from_black_alpha(58))
            .frame(
                egui::Frame::window(&ctx.global_style())
                    .inner_margin(egui::Margin::symmetric(22, 18))
                    .corner_radius(12.),
            )
            .show(ctx, |outer| {
                ui_modal_inner(
                    outer,
                    w,
                    title,
                    subtitle,
                    &mut header_right,
                    body,
                    footer,
                    &mut closed,
                );
            });
        closed || modal.should_close() || ctx.input(|i| i.key_pressed(egui::Key::Escape))
    }
    pub(super) fn reader_modals(&mut self, ctx: &egui::Context) {
        let mut dirty = false;
        if self.desktop.comics.runtime.managing_folders {
            let roots: Vec<PathBuf> = self.desktop.comics.folders.iter().cloned().collect();
            let mut action: Option<(PathBuf, &str)> = None;
            let mut add_folder = false;
            let close = Self::modal_shell(
                ctx,
                "manage-folders-modal",
                "Manage folders",
                Some("Add, hide, remove, or mark folders containing standalone oneshots"),
                680.,
                |_| {},
                |ui, w| {
                    if roots.is_empty() {
                        let (er, _) = ui.allocate_exact_size(Vec2::new(w, 120.), Sense::hover());
                        ui.painter().text(
                            er.center(),
                            Align2::CENTER_CENTER,
                            "No library folders added yet. Click '+ Add folder…' below to start.",
                            egui::FontId::proportional(13.),
                            ui.visuals().weak_text_color(),
                        );
                        return;
                    }
                    {
                        let scroll = &mut ui.spacing_mut().scroll;
                        scroll.floating = false;
                        scroll.bar_width = 5.;
                        scroll.bar_inner_margin = 6.;
                        scroll.bar_outer_margin = 0.;
                        scroll.dormant_background_opacity = 0.;
                        scroll.dormant_handle_opacity = 0.25;
                    }
                    let max_h = (ctx.content_rect().height() * 0.52).clamp(160., 380.);
                    egui::ScrollArea::vertical()
                        .id_salt("manage-folders-list")
                        .max_height(max_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.set_width((w - 14.).max(200.));
                            ui.spacing_mut().item_spacing.y = 8.;
                            let accent = desktop::accent(ui);
                            for root in &roots {
                                let lib = &self.desktop.comics;
                                let is_oneshot = lib.is_oneshot_root(root);
                                let is_hidden = lib.hidden.contains(root);
                                let entries_n = lib
                                    .groups
                                    .keys()
                                    .filter(|k| k.starts_with(root))
                                    .count();
                                let files_n =
                                    lib.paths.iter().filter(|p| p.starts_with(root)).count();
                                let size_cache_id = egui::Id::unique(("folder-bytes", root));
                                let bytes: u64 = ui
                                    .ctx()
                                    .data(|d| d.get_temp::<(usize, u64)>(size_cache_id))
                                    .filter(|(n, _)| *n == files_n)
                                    .map(|(_, b)| b)
                                    .unwrap_or_else(|| {
                                        let b: u64 = lib
                                            .paths
                                            .iter()
                                            .filter(|p| p.starts_with(root))
                                            .map(|p| {
                                                lib.runtime
                                                    .metadata
                                                    .get(p)
                                                    .map(|m| m.bytes)
                                                    .filter(|&v| v > 0)
                                                    .unwrap_or_else(|| {
                                                        std::fs::metadata(p).map_or(0, |m| m.len())
                                                    })
                                            })
                                            .sum();
                                        ui.ctx()
                                            .data_mut(|d| d.insert_temp(size_cache_id, (files_n, b)));
                                        b
                                    });
                                let size_txt = if bytes >= 1024 * 1024 * 1024 {
                                    format!("{:.1} GB", bytes as f64 / 1073741824.)
                                } else if bytes >= 1024 * 1024 {
                                    format!("{:.1} MB", bytes as f64 / 1048576.)
                                } else if bytes > 0 {
                                    format!("{:.0} KB", bytes as f64 / 1024.)
                                } else {
                                    format!("{files_n} files")
                                };
                                egui::Frame::NONE
                                    .fill(ui.visuals().faint_bg_color)
                                    .stroke(ui.visuals().window_stroke)
                                    .corner_radius(9.)
                                    .inner_margin(egui::Margin::symmetric(12, 10))
                                    .show(ui, |ui| {
                                        ui.set_width((w - 38.).max(180.));
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 2.;
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(series_name(root))
                                                            .family(desktop::heading_font())
                                                            .size(14.)
                                                            .strong(),
                                                    );
                                                    if is_hidden {
                                                        ui.label(
                                                            RichText::new("Hidden")
                                                                .size(11.)
                                                                .color(accent),
                                                        );
                                                    }
                                                });
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(root.display().to_string())
                                                            .size(11.5)
                                                            .color(ui.visuals().weak_text_color()),
                                                    )
                                                    .truncate(),
                                                );
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{entries_n} {} · {files_n} archive{} · {size_txt}",
                                                        if is_oneshot { "oneshots" } else { "series" },
                                                        if files_n == 1 { "" } else { "s" }
                                                    ))
                                                    .size(11.5)
                                                    .color(ui.visuals().weak_text_color()),
                                                );
                                            });
                                        });
                                        ui.add_space(6.);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.;
                                            egui::Frame::NONE
                                                .fill(ui.visuals().extreme_bg_color)
                                                .stroke(ui.visuals().window_stroke)
                                                .corner_radius(7.)
                                                .inner_margin(egui::Margin::same(2))
                                                .show(ui, |ui| {
                                                    ui.spacing_mut().item_spacing.x = 2.;
                                                    if pill_segment(
                                                        ui,
                                                        None,
                                                        "Series",
                                                        58.,
                                                        22.,
                                                        !is_oneshot,
                                                    )
                                                    .clicked()
                                                        && is_oneshot
                                                    {
                                                        action = Some((root.clone(), "series"));
                                                    }
                                                    if pill_segment(
                                                        ui,
                                                        None,
                                                        "Oneshot folder",
                                                        104.,
                                                        22.,
                                                        is_oneshot,
                                                    )
                                                    .clicked()
                                                        && !is_oneshot
                                                    {
                                                        action = Some((root.clone(), "oneshot"));
                                                    }
                                                });
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.;
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                RichText::new("Remove").size(12.).color(
                                                                    Color32::from_rgb(248, 113, 113),
                                                                ),
                                                            )
                                                            .min_size(Vec2::new(66., 26.))
                                                            .corner_radius(6.),
                                                        )
                                                        .on_hover_text("Remove from library (keeps files on disk)")
                                                        .clicked()
                                                    {
                                                        action = Some((root.clone(), "remove"));
                                                    }
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                RichText::new(if is_hidden {
                                                                    "Unhide"
                                                                } else {
                                                                    "Hide"
                                                                })
                                                                .size(12.),
                                                            )
                                                            .min_size(Vec2::new(58., 26.))
                                                            .corner_radius(6.),
                                                        )
                                                        .clicked()
                                                    {
                                                        action = Some((root.clone(), "hide"));
                                                    }
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                RichText::new("Rescan").size(12.),
                                                            )
                                                            .min_size(Vec2::new(62., 26.))
                                                            .corner_radius(6.),
                                                        )
                                                        .clicked()
                                                    {
                                                        action = Some((root.clone(), "rescan"));
                                                    }
                                                },
                                            );
                                        });
                                    });
                            }
                        });
                },
                |ui| {
                    let mut done = false;
                    let accent = desktop::accent(ui);
                    let ink = accent_ink(accent);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("+ Add folder…").size(12.5))
                                    .min_size(Vec2::new(116., 30.))
                                    .corner_radius(7.),
                            )
                            .clicked()
                        {
                            add_folder = true;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Done").size(12.5).strong().color(ink),
                                    )
                                    .fill(accent)
                                    .min_size(Vec2::new(82., 30.))
                                    .corner_radius(7.),
                                )
                                .clicked()
                            {
                                done = true;
                            }
                        });
                    });
                    done
                },
            );
            if add_folder {
                self.add_series();
            }
            if let Some((root, cmd)) = action {
                match cmd {
                    "series" => {
                        self.desktop.comics.set_oneshot_mode(root, false);
                        self.save_library();
                    }
                    "oneshot" => {
                        self.desktop.comics.set_oneshot_mode(root, true);
                        self.save_library();
                    }
                    "hide" => {
                        let hide = !self.desktop.comics.hidden.contains(&root);
                        self.set_hidden(root, hide);
                    }
                    "rescan" => {
                        self.refresh_library(ctx);
                    }
                    "remove" => {
                        self.desktop.comics.remove_root(&root);
                        self.save_library();
                    }
                    _ => {}
                }
            }
            if close {
                self.desktop.comics.runtime.managing_folders = false;
            }
        }
        if let Some(folder) = self.desktop.comics.runtime.editing_tags.clone() {
            let focus = std::mem::take(&mut self.desktop.comics.runtime.focus_input);
            let series_title = series_name(&folder).to_owned();
            let closed = Self::modal_shell(
                ctx,
                "lumo-edit-tags-modal",
                "Edit tags",
                Some(&series_title),
                480.,
                |_| {},
                |ui, w| {
                    let book = self
                        .desktop
                        .comics
                        .runtime
                        .data
                        .series
                        .entry(folder.clone())
                        .or_default();
                    let accent = desktop::accent(ui);
                    desktop::card(ui, |ui| {
                        ui.set_width((w - 12.).max(1.));
                        ui.label(
                            RichText::new("Type")
                                .family(desktop::heading_font())
                                .strong(),
                        );
                        ui.add_space(4.);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6., 6.);
                            for (idx, name) in TYPES.iter().enumerate() {
                                let selected = book.media_type.min(TYPES.len() - 1) == idx;
                                let ink = if accent.r() as u32 * 3
                                    + accent.g() as u32 * 6
                                    + accent.b() as u32
                                    > 1400
                                {
                                    Color32::from_rgb(10, 23, 34)
                                } else {
                                    Color32::WHITE
                                };
                                let btn = egui::Button::new(
                                    RichText::new(name.to_ascii_uppercase())
                                        .size(11.5)
                                        .strong()
                                        .color(if selected {
                                            ink
                                        } else {
                                            ui.visuals().text_color()
                                        }),
                                )
                                .fill(if selected {
                                    accent
                                } else {
                                    ui.visuals().widgets.inactive.weak_bg_fill
                                })
                                .corner_radius(5.);
                                if ui.add(btn).clicked() {
                                    book.media_type = idx;
                                    dirty = true;
                                }
                            }
                        });
                    });
                    ui.add_space(4.);
                    desktop::card(ui, |ui| {
                        ui.set_width((w - 12.).max(1.));
                        ui.label(
                            RichText::new("Content rating")
                                .family(desktop::heading_font())
                                .strong(),
                        );
                        ui.add_space(4.);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6., 6.);
                            for (idx, name) in RATINGS.iter().enumerate() {
                                let selected = book.rating.min(RATINGS.len() - 1) == idx;
                                let (fg, bg) = rating_colors(idx);
                                let btn = egui::Button::new(
                                    RichText::new(name.to_ascii_uppercase())
                                        .size(11.5)
                                        .strong()
                                        .color(if selected {
                                            fg
                                        } else {
                                            fg.gamma_multiply(0.75)
                                        }),
                                )
                                .fill(if selected {
                                    bg
                                } else {
                                    ui.visuals().widgets.inactive.weak_bg_fill
                                })
                                .stroke(if selected {
                                    egui::Stroke::new(1.5, fg)
                                } else {
                                    egui::Stroke::new(1., ui.visuals().window_stroke.color)
                                })
                                .corner_radius(5.);
                                if ui.add(btn).clicked() {
                                    book.rating = idx;
                                    dirty = true;
                                }
                            }
                        });
                    });
                    ui.add_space(4.);
                    desktop::card(ui, |ui| {
                        ui.set_width((w - 12.).max(1.));
                        ui.label(
                            RichText::new("Tags")
                                .family(desktop::heading_font())
                                .strong(),
                        );
                        ui.add_space(4.);
                        let edit = ui.add_sized(
                            [ui.available_width(), 28.],
                            egui::TextEdit::singleline(&mut book.tags)
                                .hint_text("Comedy, Adventure, Slice of life")
                                .align(egui::Align2::LEFT_CENTER),
                        );
                        if focus {
                            edit.request_focus();
                        }
                        if edit.changed() {
                            dirty = true;
                        }
                        ui.add_space(2.);
                        ui.weak("Separate tags with commas");
                        let preview_tags: Vec<&str> = book
                            .tags
                            .split(',')
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .collect();
                        if !preview_tags.is_empty() {
                            ui.add_space(6.);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(5., 5.);
                                for t in preview_tags {
                                    egui::Frame::NONE
                                        .fill(Color32::from_white_alpha(24))
                                        .stroke(egui::Stroke::new(
                                            1.,
                                            Color32::from_white_alpha(40),
                                        ))
                                        .corner_radius(4.)
                                        .inner_margin(egui::Margin::symmetric(7, 3))
                                        .show(ui, |ui| {
                                            ui.label(RichText::new(t).size(11.5));
                                        });
                                }
                            });
                        }
                    });
                },
                |ui| {
                    let mut done = false;
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if desktop::item(ui, Icon::Check, "Done", 88., true, true).clicked() {
                            done = true;
                        }
                    });
                    done
                },
            );
            if closed {
                self.desktop.comics.runtime.editing_tags = None;
            }
        }
        if let Some(folder) = self.desktop.comics.runtime.editing_collections.clone() {
            let series_title = series_name(&folder).to_owned();
            let all: Vec<(String, usize, bool)> = self
                .desktop
                .comics
                .all_collections()
                .into_iter()
                .map(|name| {
                    let cnt = self.desktop.comics.collection_count(&name);
                    let member = self
                        .desktop
                        .comics
                        .series_collections(&folder)
                        .iter()
                        .any(|v| v == &name);
                    (name, cnt, member)
                })
                .collect();
            let focus = std::mem::take(&mut self.desktop.comics.runtime.focus_input);
            let closed = Self::modal_shell(
                ctx,
                "lumo-series-collections-modal",
                "Collections",
                Some(&series_title),
                390.,
                |_| {},
                |ui, w| {
                    desktop::card(ui, |ui| {
                        let inner_w = (w - 10.).max(1.);
                        ui.set_width(inner_w);
                        if all.is_empty() {
                            ui.add_space(6.);
                            ui.weak("No collections yet. Create one below.");
                            ui.add_space(6.);
                        } else {
                            egui::ScrollArea::vertical()
                                .max_height(210.)
                                .show(ui, |ui| {
                                    for (name, cnt, member) in &all {
                                        if popup_row(
                                            ui,
                                            name,
                                            Some(*member),
                                            Some(&cnt.to_string()),
                                            inner_w,
                                        )
                                        .clicked()
                                        {
                                            self.desktop
                                                .comics
                                                .set_series_collection(&folder, name, !*member);
                                            dirty = true;
                                        }
                                    }
                                });
                        }
                    });
                    ui.add_space(4.);
                    desktop::card(ui, |ui| {
                        ui.set_width((w - 12.).max(1.));
                        ui.label(
                            RichText::new("New collection")
                                .family(desktop::heading_font())
                                .strong(),
                        );
                        ui.add_space(4.);
                        ui.horizontal(|ui| {
                            let edit = ui.add_sized(
                                [(ui.available_width() - 78.).max(120.), 28.],
                                egui::TextEdit::singleline(
                                    &mut self.desktop.comics.runtime.new_collection,
                                )
                                .hint_text("Colorized manga only")
                                .align(egui::Align2::LEFT_CENTER),
                            );
                            if focus {
                                edit.request_focus();
                            }
                            let enter = (edit.has_focus() || edit.lost_focus())
                                && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if desktop::item(ui, Icon::Plus, "Add", 70., true, true).clicked()
                                || enter
                            {
                                let name =
                                    std::mem::take(&mut self.desktop.comics.runtime.new_collection);
                                if self.desktop.comics.create_collection(&name, Some(&folder)) {
                                    dirty = true;
                                }
                            }
                        });
                    });
                },
                |ui| {
                    let mut done = false;
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if desktop::item(ui, Icon::Check, "Done", 88., true, true).clicked() {
                            done = true;
                        }
                    });
                    done
                },
            );
            if closed {
                self.desktop.comics.runtime.editing_collections = None;
                self.desktop.comics.runtime.new_collection.clear();
            }
        }
        if self.desktop.comics.runtime.creating_collection {
            let focus = std::mem::take(&mut self.desktop.comics.runtime.focus_input);
            let mut new_name = self.desktop.comics.runtime.new_collection.clone();
            let mut submit_enter = false;
            let mut submit_btn = false;
            let closed = Self::modal_shell(
                ctx,
                "lumo-new-collection-modal",
                "New collection",
                None,
                380.,
                |_| {},
                |ui, w| {
                    desktop::card(ui, |ui| {
                        ui.set_width((w - 12.).max(1.));
                        ui.label(
                            RichText::new("Collection name")
                                .family(desktop::heading_font())
                                .strong(),
                        );
                        ui.add_space(4.);
                        let edit = ui.add_sized(
                            [ui.available_width(), 28.],
                            egui::TextEdit::singleline(&mut new_name)
                                .hint_text("Colorized manga only")
                                .align(egui::Align2::LEFT_CENTER),
                        );
                        if focus {
                            edit.request_focus();
                        }
                        if (edit.has_focus() || edit.lost_focus())
                            && ui.input(|i| i.key_pressed(egui::Key::Enter))
                        {
                            submit_enter = true;
                        }
                        ui.add_space(2.);
                        ui.weak("Organize series across folders into custom shelves.");
                    });
                },
                |ui| {
                    let mut done = false;
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if desktop::item(ui, Icon::Plus, "Create", 92., true, true).clicked() {
                            submit_btn = true;
                        }
                        if desktop::item(ui, Icon::Close, "Cancel", 86., false, true).clicked() {
                            done = true;
                        }
                    });
                    done
                },
            );
            let mut created = false;
            if (submit_enter || submit_btn)
                && self.desktop.comics.create_collection(&new_name, None)
            {
                dirty = true;
                created = true;
            }
            if closed || created {
                self.desktop.comics.runtime.creating_collection = false;
                self.desktop.comics.runtime.new_collection.clear();
            } else {
                self.desktop.comics.runtime.new_collection = new_name;
            }
        }
        if let Some(col_name) = self.desktop.comics.runtime.adding_to_collection.clone() {
            let series_list = self.desktop.comics.filtered_series(false);
            let status_filter = self.desktop.comics.runtime.add_series_status;
            let mut add_query = self.desktop.comics.runtime.add_series_query.clone();
            let ql = add_query.trim().to_lowercase();
            let members: Vec<PathBuf> = series_list
                .iter()
                .filter(|p| {
                    self.desktop
                        .comics
                        .series_collections(p)
                        .iter()
                        .any(|v| v == &col_name)
                })
                .cloned()
                .collect();
            let filtered: Vec<PathBuf> = series_list
                .iter()
                .filter(|p| {
                    if status_filter != 0
                        && self.desktop.comics.book(p).status.min(5) != status_filter
                    {
                        return false;
                    }
                    ql.is_empty() || series_name(p).to_lowercase().contains(&ql)
                })
                .cloned()
                .collect();
            let mut toggle: Option<(PathBuf, bool)> = None;
            let mut clear_all = false;
            let mut next_status = status_filter;
            let mut close = false;
            let modal_w =
                (((ctx.content_rect().width() - 48.).clamp(380., 760.)) * 0.5).floor() * 2.;
            let pane_h =
                (((ctx.content_rect().height() - 180.).clamp(300., 460.)) * 0.5).floor() * 2.;
            let header_h = 56.;
            let total_h = header_h + 1. + pane_h;
            let split = modal_w >= 580.;
            let modal = egui::Modal::new(egui::Id::unique("lumo-add-to-collection-modal"))
                .backdrop_color(Color32::from_black_alpha(64))
                .frame(
                    egui::Frame::window(&ctx.global_style())
                        .inner_margin(egui::Margin::ZERO)
                        .corner_radius(12.),
                )
                .show(ctx, |outer| {
                    // Allocate a strictly constant rect so switching tabs never jitters the modal.
                    let (mrect, _) =
                        outer.allocate_exact_size(Vec2::new(modal_w, total_h), Sense::hover());
                    let accent = desktop::accent(outer);
                    let header_rect = Rect::from_min_size(mrect.min, Vec2::new(modal_w, header_h));
                    let hdiv_y = header_rect.bottom();
                    outer.painter().hline(
                        mrect.x_range(),
                        hdiv_y + 0.5,
                        outer.visuals().window_stroke,
                    );
                    let pane_top = hdiv_y + 1.;
                    let left_w = if split { (modal_w * 0.63).floor() } else { modal_w };
                    let left_rect = Rect::from_min_size(
                        Pos2::new(mrect.left(), pane_top),
                        Vec2::new(left_w, pane_h),
                    );
                    let right_rect = Rect::from_min_size(
                        Pos2::new(mrect.left() + left_w + 1., pane_top),
                        Vec2::new((modal_w - left_w - 1.).max(1.), pane_h),
                    );
                    // Header
                    outer.scope_builder(
                        egui::UiBuilder::new().max_rect(Rect::from_min_max(
                            header_rect.min + Vec2::new(20., 0.),
                            header_rect.max - Vec2::new(16., 0.),
                        )),
                        |ui| {
                            ui.horizontal_centered(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.;
                                ui.label(
                                    RichText::new("Curate collection")
                                        .family(desktop::heading_font())
                                        .size(17.),
                                );
                                let bfont = egui::FontId::new(11.5, desktop::heading_font());
                                let btext = ui
                                    .painter()
                                    .layout_no_wrap(col_name.clone(), bfont, accent);
                                let (badge_r, _) = ui.allocate_exact_size(
                                    Vec2::new(btext.size().x + 18., 22.),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    badge_r,
                                    11.,
                                    accent.gamma_multiply(0.16),
                                );
                                ui.painter().rect_stroke(
                                    badge_r,
                                    11.,
                                    egui::Stroke::new(1., accent.gamma_multiply(0.35)),
                                    egui::StrokeKind::Inside,
                                );
                                ui.painter().galley(
                                    badge_r.center() - btext.size() * 0.5,
                                    btext,
                                    accent,
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if desktop::tool(ui, Icon::Close, "Close", false, 28.) {
                                            close = true;
                                        }
                                    },
                                );
                            });
                        },
                    );
                    // Left pane: Search + Status pills + 3-column poster grid
                    let left_inner = left_rect.shrink(16.);
                    let lw = left_inner.width().max(120.);
                    outer.scope_builder(egui::UiBuilder::new().max_rect(left_inner), |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 10.;
                            // Search box with icon
                            egui::Frame::NONE
                                .fill(ui.visuals().extreme_bg_color)
                                .stroke(ui.visuals().window_stroke)
                                .corner_radius(8.)
                                .inner_margin(egui::Margin::symmetric(10, 0))
                                .show(ui, |ui| {
                                    ui.set_width((lw - 20.).max(80.));
                                    ui.set_height(32.);
                                    ui.horizontal_centered(|ui| {
                                        ui.spacing_mut().item_spacing.x = 7.;
                                        let (ir, _) = ui.allocate_exact_size(
                                            Vec2::splat(16.),
                                            Sense::hover(),
                                        );
                                        draw_search_icon(
                                            ui.painter(),
                                            ir.center(),
                                            ui.visuals().weak_text_color(),
                                        );
                                        ui.add_sized(
                                            [(lw - 50.).max(60.), 26.],
                                            egui::TextEdit::singleline(&mut add_query)
                                                .frame(egui::Frame::NONE)
                                                .hint_text("Search covers…")
                                                .align(egui::Align2::LEFT_CENTER),
                                        );
                                    });
                                });
                            // Status pills: All, Reading, Completed, Plan to read, On hold, Dropped
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6., 6.);
                                for (code, label) in [
                                    (0usize, "All"),
                                    (1, "Reading"),
                                    (2, "Completed"),
                                    (4, "Plan to read"),
                                    (3, "On hold"),
                                    (5, "Dropped"),
                                ] {
                                    let active = next_status == code;
                                    let btn = egui::Button::new(
                                        RichText::new(label).size(11.5).color(if active {
                                            accent
                                        } else {
                                            ui.visuals().text_color()
                                        }),
                                    )
                                    .fill(if active {
                                        accent.gamma_multiply(0.18)
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .stroke(egui::Stroke::new(
                                        1.,
                                        if active {
                                            accent.gamma_multiply(0.6)
                                        } else {
                                            ui.visuals().window_stroke.color
                                        },
                                    ))
                                    .corner_radius(12.)
                                    .min_size(Vec2::new(0., 25.));
                                    if ui.add(btn).clicked() {
                                        next_status = code;
                                    }
                                }
                            });
                            ui.add_space(2.);
                            let grid_top = ui.cursor().top();
                            let grid_rect = Rect::from_min_max(
                                Pos2::new(left_inner.left(), grid_top),
                                left_inner.max,
                            );
                            if filtered.is_empty() {
                                ui.painter().text(
                                    grid_rect.center(),
                                    Align2::CENTER_CENTER,
                                    if series_list.is_empty() {
                                        "No series in your library yet."
                                    } else {
                                        "No series match this filter."
                                    },
                                    egui::FontId::proportional(13.5),
                                    ui.visuals().weak_text_color(),
                                );
                            } else {
                                ui.scope_builder(
                                    egui::UiBuilder::new().max_rect(grid_rect),
                                    |ui| {
                                        let grid_h = grid_rect.height().max(80.);
                                        ui.spacing_mut().scroll.floating = false;
                                        ui.spacing_mut().scroll.bar_width = 5.;
                                        ui.spacing_mut().scroll.bar_inner_margin = 4.;
                                        ui.spacing_mut().scroll.bar_outer_margin = 0.;
                                        ui.spacing_mut().scroll.dormant_handle_opacity = 0.25;
                                        ui.spacing_mut().scroll.dormant_background_opacity = 0.;
                                        egui::ScrollArea::vertical()
                                            .id_salt("curate-poster-grid")
                                            .max_height(grid_h)
                                            .auto_shrink([false, false])
                                            .show(ui, |ui| {
                                                let cols = if lw >= 320. { 3 } else { 2 };
                                                let gap = 12.;
                                                let card_w =
                                                    ((ui.available_width() - gap * (cols as f32 - 1.))
                                                        / cols as f32)
                                                        .max(88.);
                                            let art_h = ((card_w - 10.) * 1.32).round();
                                            let card_h = art_h + 50.;
                                            let rows = filtered.len().div_ceil(cols);
                                            for row in 0..rows {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = gap;
                                                    for folder in filtered
                                                        .iter()
                                                        .skip(row * cols)
                                                        .take(cols)
                                                    {
                                                        let is_sel =
                                                            members.iter().any(|m| m == folder);
                                                        let (r, resp) = ui.allocate_exact_size(
                                                            Vec2::new(card_w, card_h),
                                                            Sense::click(),
                                                        );
                                                        let hov = resp.hovered();
                                                        let fill = if is_sel {
                                                            accent.gamma_multiply(0.10)
                                                        } else if hov {
                                                            ui.visuals()
                                                                .widgets
                                                                .hovered
                                                                .weak_bg_fill
                                                                .gamma_multiply(0.5)
                                                        } else {
                                                            Color32::TRANSPARENT
                                                        };
                                                        ui.painter().rect_filled(r, 9., fill);
                                                        if is_sel || hov {
                                                            ui.painter().rect_stroke(
                                                                r,
                                                                9.,
                                                                egui::Stroke::new(
                                                                    if is_sel { 1.6 } else { 1. },
                                                                    if is_sel {
                                                                        accent
                                                                    } else {
                                                                        ui.visuals()
                                                                            .window_stroke
                                                                            .color
                                                                    },
                                                                ),
                                                                egui::StrokeKind::Inside,
                                                            );
                                                        }
                                                        let art = Rect::from_min_size(
                                                            r.min + Vec2::splat(5.),
                                                            Vec2::new(card_w - 10., art_h),
                                                        );
                                                        ui.painter().rect_filled(
                                                            art,
                                                            6.,
                                                            ui.visuals().extreme_bg_color,
                                                        );
                                                        let ids =
                                                            self.desktop.comics.chapters(folder);
                                                        if let Some(&first_id) = ids.first()
                                                            && let Some(Ok(t)) = self.preview(
                                                                ui.ctx(),
                                                                (usize::MAX, first_id),
                                                                false,
                                                            )
                                                        {
                                                            let sz = t.size_vec2();
                                                            let scale = (art.width() / sz.x)
                                                                .max(art.height() / sz.y);
                                                            let uv = Rect::from_center_size(
                                                                Pos2::new(0.5, 0.5),
                                                                art.size() / (sz * scale),
                                                            );
                                                            ui.painter().add(
                                                                egui::epaint::RectShape::filled(
                                                                    art,
                                                                    6.,
                                                                    Color32::WHITE,
                                                                )
                                                                .with_texture(t.id(), uv),
                                                            );
                                                        } else {
                                                            desktop::glyph(
                                                                ui,
                                                                art.center(),
                                                                Icon::Book,
                                                                22.,
                                                                ui.visuals().weak_text_color(),
                                                            );
                                                        }
                                                        // Corner check badge
                                                        let chk = Rect::from_center_size(
                                                            art.right_top() + Vec2::new(-14., 14.),
                                                            Vec2::splat(20.),
                                                        );
                                                        ui.painter().circle_filled(
                                                            chk.center(),
                                                            10.,
                                                            if is_sel {
                                                                accent
                                                            } else {
                                                                Color32::from_black_alpha(170)
                                                            },
                                                        );
                                                        ui.painter().circle_stroke(
                                                            chk.center(),
                                                            10.,
                                                            egui::Stroke::new(
                                                                1.4,
                                                                if is_sel {
                                                                    accent
                                                                } else {
                                                                    Color32::from_white_alpha(135)
                                                                },
                                                            ),
                                                        );
                                                        if is_sel {
                                                            desktop::glyph(
                                                                ui,
                                                                chk.center(),
                                                                Icon::Check,
                                                                12.,
                                                                accent_ink(accent),
                                                            );
                                                        }
                                                        let name = series_name(folder);
                                                        let book = self.desktop.comics.book(folder);
                                                        let mtype =
                                                            TYPES[book.media_type.min(TYPES.len() - 1)]
                                                                .to_ascii_uppercase();
                                                        let tc = ui.painter().with_clip_rect(
                                                            Rect::from_min_max(
                                                                Pos2::new(
                                                                    art.left(),
                                                                    art.bottom() + 4.,
                                                                ),
                                                                Pos2::new(art.right(), r.bottom()),
                                                            )
                                                            .intersect(ui.clip_rect()),
                                                        );
                                                        let mut title_job =
                                                            egui::text::LayoutJob::simple(
                                                                name.into(),
                                                                egui::FontId::new(
                                                                    12.,
                                                                    desktop::heading_font(),
                                                                ),
                                                                ui.visuals().text_color(),
                                                                (art.width() - 2.).max(20.),
                                                            );
                                                        title_job.wrap.max_rows = 1;
                                                        tc.galley(
                                                            Pos2::new(
                                                                art.left() + 1.,
                                                                art.bottom() + 7.,
                                                            ),
                                                            tc.layout_job(title_job),
                                                            ui.visuals().text_color(),
                                                        );
                                                        tc.text(
                                                            Pos2::new(
                                                                art.left() + 1.,
                                                                art.bottom() + 24.,
                                                            ),
                                                            Align2::LEFT_TOP,
                                                            format!("{} ch. · {mtype}", ids.len()),
                                                            egui::FontId::proportional(10.5),
                                                            ui.visuals().weak_text_color(),
                                                        );
                                                        if resp.on_hover_text(name).clicked() {
                                                            toggle =
                                                                Some((folder.clone(), !is_sel));
                                                        }
                                                    }
                                                });
                                                ui.add_space(6.);
                                            }
                                            });
                                    },
                                );
                            }
                        });
                    });
                    if split {
                        outer.painter().vline(
                            mrect.left() + left_w + 0.5,
                            egui::Rangef::new(pane_top, pane_top + pane_h),
                            outer.visuals().window_stroke,
                        );
                        outer.painter().rect_filled(
                            right_rect,
                            egui::CornerRadius {
                                nw: 0,
                                ne: 0,
                                sw: 0,
                                se: 12,
                            },
                            Color32::from_black_alpha(38),
                        );
                        let right_inner = right_rect.shrink(16.);
                        let rw = right_inner.width().max(120.);
                        outer.scope_builder(egui::UiBuilder::new().max_rect(right_inner), |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 10.;
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "In \u{201c}{col_name}\u{201d} \u{00b7} {}",
                                            members.len()
                                        ))
                                        .size(12.)
                                        .strong()
                                        .color(ui.visuals().weak_text_color()),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if !members.is_empty()
                                                && ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new("Clear")
                                                                .size(11.5)
                                                                .weak(),
                                                        )
                                                        .frame(false),
                                                    )
                                                    .clicked()
                                            {
                                                clear_all = true;
                                            }
                                        },
                                    );
                                });
                                let done_h = 34.;
                                let tray_top = ui.cursor().top();
                                let tray_bottom = (right_inner.bottom() - done_h - 12.).max(tray_top + 60.);
                                let tray_rect = Rect::from_min_max(
                                    Pos2::new(right_inner.left(), tray_top),
                                    Pos2::new(right_inner.right(), tray_bottom),
                                );
                                if members.is_empty() {
                                    ui.painter().text(
                                        tray_rect.center(),
                                        Align2::CENTER_CENTER,
                                        "Click covers on the left to add them.",
                                        egui::FontId::proportional(12.),
                                        ui.visuals().weak_text_color(),
                                    );
                                } else {
                                    ui.scope_builder(
                                        egui::UiBuilder::new().max_rect(tray_rect),
                                        |ui| {
                                            ui.spacing_mut().scroll.floating = false;
                                            ui.spacing_mut().scroll.bar_width = 4.;
                                            ui.spacing_mut().scroll.bar_inner_margin = 4.;
                                            ui.spacing_mut().scroll.bar_outer_margin = 0.;
                                            ui.spacing_mut().scroll.dormant_handle_opacity = 0.25;
                                            ui.spacing_mut().scroll.dormant_background_opacity = 0.;
                                            egui::ScrollArea::vertical()
                                                .id_salt("curate-tray")
                                                .max_height(tray_rect.height())
                                                .auto_shrink([false, false])
                                                .show(ui, |ui| {
                                                    ui.spacing_mut().item_spacing.y = 7.;
                                                    for folder in &members {
                                                        let ids =
                                                            self.desktop.comics.chapters(folder);
                                                        let row_r = egui::Frame::NONE
                                                            .fill(
                                                                ui.visuals()
                                                                    .widgets
                                                                    .inactive
                                                                    .weak_bg_fill
                                                                    .gamma_multiply(0.75),
                                                            )
                                                            .stroke(ui.visuals().window_stroke)
                                                            .corner_radius(8.)
                                                            .inner_margin(egui::Margin::same(6))
                                                            .show(ui, |ui| {
                                                                ui.set_width((rw - 14.).max(100.));
                                                                ui.horizontal(|ui| {
                                                                    ui.spacing_mut()
                                                                        .item_spacing
                                                                        .x = 8.;
                                                                    let (thumb, _) = ui
                                                                        .allocate_exact_size(
                                                                            Vec2::new(26., 36.),
                                                                            Sense::hover(),
                                                                        );
                                                                    ui.painter().rect_filled(
                                                                        thumb,
                                                                        4.,
                                                                        ui.visuals()
                                                                            .extreme_bg_color,
                                                                    );
                                                                    if let Some(&fid) = ids.first()
                                                                        && let Some(Ok(t)) = self
                                                                            .preview(
                                                                                ui.ctx(),
                                                                                (usize::MAX, fid),
                                                                                false,
                                                                            )
                                                                    {
                                                                        let sz = t.size_vec2();
                                                                        let sc = (thumb.width()
                                                                            / sz.x)
                                                                            .max(
                                                                                thumb.height()
                                                                                    / sz.y,
                                                                            );
                                                                        let uv =
                                                                            Rect::from_center_size(
                                                                                Pos2::new(0.5, 0.5),
                                                                                thumb.size()
                                                                                    / (sz * sc),
                                                                            );
                                                                        ui.painter().add(
                                                                            egui::epaint::RectShape::filled(
                                                                                thumb,
                                                                                4.,
                                                                                Color32::WHITE,
                                                                            )
                                                                            .with_texture(
                                                                                t.id(),
                                                                                uv,
                                                                            ),
                                                                        );
                                                                    }
                                                                    ui.vertical(|ui| {
                                                                        ui.spacing_mut()
                                                                            .item_spacing
                                                                            .y = 1.;
                                                                        ui.set_max_width(
                                                                            (rw - 86.).max(40.),
                                                                        );
                                                                        ui.add(
                                                                            egui::Label::new(
                                                                                RichText::new(
                                                                                    series_name(
                                                                                        folder,
                                                                                    ),
                                                                                )
                                                                                .family(
                                                                                    desktop::heading_font(),
                                                                                )
                                                                                .size(12.),
                                                                            )
                                                                            .truncate(),
                                                                        );
                                                                        ui.label(
                                                                            RichText::new(format!(
                                                                                "{} ch.",
                                                                                ids.len()
                                                                            ))
                                                                            .size(11.)
                                                                            .weak(),
                                                                        );
                                                                    });
                                                                    ui.with_layout(
                                                                        egui::Layout::right_to_left(
                                                                            egui::Align::Center,
                                                                        ),
                                                                        |ui| {
                                                                            if desktop::tool(
                                                                                ui,
                                                                                Icon::Close,
                                                                                "Remove",
                                                                                false,
                                                                                22.,
                                                                            ) {
                                                                                toggle = Some((
                                                                                    folder.clone(),
                                                                                    false,
                                                                                ));
                                                                            }
                                                                        },
                                                                    );
                                                                });
                                                            });
                                                        let _ = row_r;
                                                    }
                                                });
                                        },
                                    );
                                }
                                let done_rect = Rect::from_min_size(
                                    Pos2::new(right_inner.left(), right_inner.bottom() - done_h),
                                    Vec2::new(rw, done_h),
                                );
                                ui.scope_builder(
                                    egui::UiBuilder::new().max_rect(done_rect),
                                    |ui| {
                                        if ui
                                            .add_sized(
                                                [rw, done_h],
                                                egui::Button::new(
                                                    RichText::new("Done curating")
                                                        .family(desktop::heading_font())
                                                        .color(accent_ink(accent)),
                                                )
                                                .fill(accent)
                                                .corner_radius(7.),
                                            )
                                            .clicked()
                                        {
                                            close = true;
                                        }
                                    },
                                );
                            });
                        });
                    }
                });
            if let Some((folder, member)) = toggle {
                self.desktop
                    .comics
                    .set_series_collection(&folder, &col_name, member);
                dirty = true;
            }
            if clear_all {
                for f in members {
                    self.desktop
                        .comics
                        .set_series_collection(&f, &col_name, false);
                }
                dirty = true;
            }
            self.desktop.comics.runtime.add_series_status = next_status;
            if close || modal.should_close() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.desktop.comics.runtime.adding_to_collection = None;
                self.desktop.comics.runtime.add_series_query.clear();
                self.desktop.comics.runtime.add_series_status = 0;
            } else {
                self.desktop.comics.runtime.add_series_query = add_query;
            }
        }
        if self.desktop.comics.runtime.advanced_open {
            let visible = self.desktop.comics.searchable_series();
            let mut all_tags = BTreeSet::new();
            let mut titles = Vec::with_capacity(visible.len());
            for folder in &visible {
                titles.push(series_name(folder).to_owned());
                for t in self
                    .desktop
                    .comics
                    .book(folder)
                    .tags
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    all_tags.insert(t.to_owned());
                }
            }
            let focus = std::mem::take(&mut self.desktop.comics.runtime.adv_focus);
            let mut query_text = self.desktop.shelf_query.clone();
            let q_lower = query_text.trim().to_lowercase();
            let matching_count = visible
                .iter()
                .filter(|p| {
                    let book = self.desktop.comics.book(p);
                    let ids = self.desktop.comics.chapters(p);
                    if !self
                        .desktop
                        .comics
                        .runtime
                        .advanced
                        .matches(&book, ids.len())
                    {
                        return false;
                    }
                    if q_lower.is_empty() {
                        return true;
                    }
                    book.tags.to_lowercase().contains(&q_lower)
                        || book.lists.to_lowercase().contains(&q_lower)
                        || series_name(p).to_lowercase().contains(&q_lower)
                        || ids.iter().any(|&i| {
                            self.desktop.comics.paths[i]
                                .to_string_lossy()
                                .to_lowercase()
                                .contains(&q_lower)
                        })
                })
                .count();
            // Live suggestions: matching tags first; otherwise matching title words.
            let tag_suggestions: Vec<String> = if q_lower.is_empty() {
                Vec::new()
            } else {
                all_tags
                    .iter()
                    .filter(|t| t.to_lowercase().contains(&q_lower))
                    .take(8)
                    .cloned()
                    .collect()
            };
            let word_suggestions = if !q_lower.is_empty() && tag_suggestions.is_empty() {
                title_word_suggestions(&titles, &query_text)
            } else {
                Vec::new()
            };
            let mut close = false;
            let mut clear_all = false;
            let mut pick_tag: Option<String> = None;
            let mut pick_word: Option<String> = None;
            let modal_w = (ctx.content_rect().width() - 48.).clamp(360., 660.);
            let modal = egui::Modal::new(egui::Id::unique("lumo-advanced-search-modal"))
                .backdrop_color(Color32::from_black_alpha(64))
                .frame(
                    egui::Frame::window(&ctx.global_style())
                        .inner_margin(egui::Margin::ZERO)
                        .corner_radius(12.),
                )
                .show(ctx, |outer| {
                    outer.set_width(modal_w);
                    outer.set_max_width(modal_w);
                    outer.spacing_mut().item_spacing = Vec2::ZERO;
                    let accent = desktop::accent(outer);
                    let adv = &mut self.desktop.comics.runtime.advanced;
                    let show_all_tags = &mut self.desktop.comics.runtime.adv_show_all_tags;
                    // Top token search bar
                    egui::Frame::NONE
                        .inner_margin(egui::Margin {
                            left: 16,
                            right: 16,
                            top: 14,
                            bottom: 10,
                        })
                        .show(outer, |ui| {
                            let inner_w = modal_w - 32.;
                            ui.set_width(inner_w);
                            egui::Frame::NONE
                                .fill(ui.visuals().extreme_bg_color)
                                .stroke(egui::Stroke::new(1., ui.visuals().window_stroke.color))
                                .corner_radius(8.)
                                .inner_margin(egui::Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.set_width(inner_w - 20.);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(6., 5.);
                                        let (ir, _) = ui
                                            .allocate_exact_size(Vec2::splat(16.), Sense::hover());
                                        draw_search_icon(
                                            ui.painter(),
                                            ir.center(),
                                            ui.visuals().weak_text_color(),
                                        );
                                        // Active type tokens
                                        for (i, name) in TYPES.iter().enumerate() {
                                            let st = adv.type_state[i];
                                            if st != 0 {
                                                let is_inc = st == 1;
                                                let (fg, bg) = if is_inc {
                                                    (
                                                        Color32::from_rgb(66, 214, 146),
                                                        Color32::from_rgba_unmultiplied(
                                                            24, 58, 44, 225,
                                                        ),
                                                    )
                                                } else {
                                                    (
                                                        Color32::from_rgb(255, 118, 118),
                                                        Color32::from_rgba_unmultiplied(
                                                            70, 24, 28, 225,
                                                        ),
                                                    )
                                                };
                                                let tok = egui::Button::new(
                                                    RichText::new(format!(
                                                        "{}type:{} ×",
                                                        if is_inc { "+" } else { "−" },
                                                        name.to_lowercase()
                                                    ))
                                                    .size(11.)
                                                    .strong()
                                                    .color(fg),
                                                )
                                                .fill(bg)
                                                .stroke(egui::Stroke::NONE)
                                                .corner_radius(5.);
                                                if ui
                                                    .add(tok)
                                                    .on_hover_text("Click to remove")
                                                    .clicked()
                                                {
                                                    adv.type_state[i] = 0;
                                                }
                                            }
                                        }
                                        // Active rating tokens
                                        for (i, name) in RATINGS.iter().enumerate() {
                                            let st = adv.rating_state[i];
                                            if st != 0 {
                                                let is_inc = st == 1;
                                                let (fg, bg) = if is_inc {
                                                    (
                                                        Color32::from_rgb(66, 214, 146),
                                                        Color32::from_rgba_unmultiplied(
                                                            24, 58, 44, 225,
                                                        ),
                                                    )
                                                } else {
                                                    (
                                                        Color32::from_rgb(255, 118, 118),
                                                        Color32::from_rgba_unmultiplied(
                                                            70, 24, 28, 225,
                                                        ),
                                                    )
                                                };
                                                let tok = egui::Button::new(
                                                    RichText::new(format!(
                                                        "{}rating:{} ×",
                                                        if is_inc { "+" } else { "−" },
                                                        name.to_lowercase()
                                                    ))
                                                    .size(11.)
                                                    .strong()
                                                    .color(fg),
                                                )
                                                .fill(bg)
                                                .stroke(egui::Stroke::NONE)
                                                .corner_radius(5.);
                                                if ui
                                                    .add(tok)
                                                    .on_hover_text("Click to remove")
                                                    .clicked()
                                                {
                                                    adv.rating_state[i] = 0;
                                                }
                                            }
                                        }
                                        // Active chapter range token
                                        let min_s = adv.min_chapters.trim().to_owned();
                                        let max_s = adv.max_chapters.trim().to_owned();
                                        if !min_s.is_empty() || !max_s.is_empty() {
                                            let rtxt = match (!min_s.is_empty(), !max_s.is_empty())
                                            {
                                                (true, true) => format!("ch:{min_s}–{max_s} ×"),
                                                (true, false) => format!("ch:{min_s}+ ×"),
                                                _ => format!("ch:≤{max_s} ×"),
                                            };
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(rtxt)
                                                            .size(11.)
                                                            .strong()
                                                            .color(accent),
                                                    )
                                                    .fill(accent.gamma_multiply(0.18))
                                                    .stroke(egui::Stroke::NONE)
                                                    .corner_radius(5.),
                                                )
                                                .on_hover_text("Click to clear chapter range")
                                                .clicked()
                                            {
                                                adv.min_chapters.clear();
                                                adv.max_chapters.clear();
                                            }
                                        }
                                        // Active tag tokens
                                        let active_tags: Vec<(String, i8)> = adv
                                            .tag_state
                                            .iter()
                                            .filter(|(_, v)| **v != 0)
                                            .map(|(k, v)| (k.clone(), *v))
                                            .collect();
                                        for (tname, st) in active_tags {
                                            let is_inc = st == 1;
                                            let (fg, bg) = if is_inc {
                                                (
                                                    Color32::from_rgb(66, 214, 146),
                                                    Color32::from_rgba_unmultiplied(
                                                        24, 58, 44, 225,
                                                    ),
                                                )
                                            } else {
                                                (
                                                    Color32::from_rgb(255, 118, 118),
                                                    Color32::from_rgba_unmultiplied(
                                                        70, 24, 28, 225,
                                                    ),
                                                )
                                            };
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(format!(
                                                            "{}tag:{tname} ×",
                                                            if is_inc { "+" } else { "−" }
                                                        ))
                                                        .size(11.)
                                                        .strong()
                                                        .color(fg),
                                                    )
                                                    .fill(bg)
                                                    .stroke(egui::Stroke::NONE)
                                                    .corner_radius(5.),
                                                )
                                                .on_hover_text("Click to remove")
                                                .clicked()
                                            {
                                                adv.tag_state.remove(&tname);
                                            }
                                        }
                                        // Live keyword input (title or tag)
                                        let edit = ui.add_sized(
                                            [ui.available_width().clamp(110., 260.), 22.],
                                            egui::TextEdit::singleline(&mut query_text)
                                                .frame(egui::Frame::NONE)
                                                .hint_text("Type title or tag keyword…")
                                                .align(egui::Align2::LEFT_CENTER),
                                        );
                                        if focus {
                                            edit.request_focus();
                                        }
                                        if (edit.has_focus() || edit.lost_focus())
                                            && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                        {
                                            close = true;
                                        }
                                    });
                                });
                            // Live suggestion strip (tags first, else title words)
                            if !tag_suggestions.is_empty() || !word_suggestions.is_empty() {
                                ui.add_space(7.);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6., 5.);
                                    if !tag_suggestions.is_empty() {
                                        ui.label(
                                            RichText::new("Tag suggestions:").size(11.).weak(),
                                        );
                                        for t in &tag_suggestions {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(format!("+ {t}"))
                                                            .size(11.)
                                                            .color(Color32::from_rgb(66, 214, 146)),
                                                    )
                                                    .fill(Color32::from_rgba_unmultiplied(
                                                        24, 58, 44, 190,
                                                    ))
                                                    .stroke(egui::Stroke::new(
                                                        1.,
                                                        Color32::from_rgb(66, 214, 146)
                                                            .gamma_multiply(0.5),
                                                    ))
                                                    .corner_radius(5.),
                                                )
                                                .clicked()
                                            {
                                                pick_tag = Some(t.clone());
                                            }
                                        }
                                    } else {
                                        ui.label(RichText::new("Title words:").size(11.).weak());
                                        for w in &word_suggestions {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(w).size(11.).color(accent),
                                                    )
                                                    .fill(accent.gamma_multiply(0.14))
                                                    .stroke(egui::Stroke::new(
                                                        1.,
                                                        accent.gamma_multiply(0.4),
                                                    ))
                                                    .corner_radius(5.),
                                                )
                                                .clicked()
                                            {
                                                pick_word = Some(w.clone());
                                            }
                                        }
                                    }
                                });
                            }
                        });
                    // Compact horizontal matrix rows (no box clutter)
                    egui::Frame::NONE
                        .inner_margin(egui::Margin {
                            left: 18,
                            right: 18,
                            top: 8,
                            bottom: 16,
                        })
                        .show(outer, |ui| {
                            let inner_w = modal_w - 36.;
                            ui.set_width(inner_w);
                            ui.spacing_mut().item_spacing.y = 12.;
                            let label_w = 82.;
                            let draw_row_label = |ui: &mut Ui, text: &str| {
                                let (lr, _) =
                                    ui.allocate_exact_size(Vec2::new(label_w, 26.), Sense::hover());
                                ui.painter().text(
                                    lr.left_center(),
                                    Align2::LEFT_CENTER,
                                    text,
                                    egui::FontId::new(12., desktop::heading_font()),
                                    ui.visuals().weak_text_color(),
                                );
                            };
                            // Type
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.;
                                draw_row_label(ui, "Type");
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6., 6.);
                                    for (i, name) in TYPES.iter().enumerate() {
                                        filter_chip(ui, name, &mut adv.type_state[i]);
                                    }
                                });
                            });
                            // Rating
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.;
                                draw_row_label(ui, "Rating");
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6., 6.);
                                    for (i, name) in RATINGS.iter().enumerate() {
                                        let dot = rating_colors(i).0;
                                        filter_chip_dot(
                                            ui,
                                            name,
                                            Some(dot),
                                            &mut adv.rating_state[i],
                                        );
                                    }
                                });
                            });
                            // Chapters
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.;
                                draw_row_label(ui, "Chapters");
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6., 6.);
                                    ui.add_sized(
                                        [56., 26.],
                                        egui::TextEdit::singleline(&mut adv.min_chapters)
                                            .hint_text("Min")
                                            .align(egui::Align2::CENTER_CENTER),
                                    );
                                    ui.weak("–");
                                    ui.add_sized(
                                        [56., 26.],
                                        egui::TextEdit::singleline(&mut adv.max_chapters)
                                            .hint_text("Max")
                                            .align(egui::Align2::CENTER_CENTER),
                                    );
                                    ui.add_space(6.);
                                    ui.label(RichText::new("Preset:").size(11.5).weak());
                                    for (lbl, lo, hi) in [
                                        ("Short", "1", "10"),
                                        ("Medium", "11", "50"),
                                        ("Long", "50", ""),
                                    ] {
                                        let active = adv.min_chapters.trim() == lo
                                            && adv.max_chapters.trim() == hi;
                                        let btn = egui::Button::new(
                                            RichText::new(lbl).size(11.5).color(if active {
                                                accent
                                            } else {
                                                ui.visuals().text_color()
                                            }),
                                        )
                                        .fill(if active {
                                            accent.gamma_multiply(0.18)
                                        } else {
                                            Color32::TRANSPARENT
                                        })
                                        .stroke(egui::Stroke::new(
                                            1.,
                                            if active {
                                                accent.gamma_multiply(0.6)
                                            } else {
                                                ui.visuals().window_stroke.color
                                            },
                                        ))
                                        .corner_radius(12.);
                                        if ui.add(btn).clicked() {
                                            if active {
                                                adv.min_chapters.clear();
                                                adv.max_chapters.clear();
                                            } else {
                                                adv.min_chapters = lo.into();
                                                adv.max_chapters = hi.into();
                                            }
                                        }
                                    }
                                });
                            });
                            // Tags
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.;
                                draw_row_label(ui, "Tags");
                                let tag_list: Vec<_> = all_tags.iter().cloned().collect();
                                if tag_list.is_empty() {
                                    ui.label(RichText::new("No tags added yet.").size(12.).weak());
                                } else {
                                    let limit = if *show_all_tags { tag_list.len() } else { 10 };
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(6., 6.);
                                        for name in tag_list.iter().take(limit) {
                                            let entry =
                                                adv.tag_state.entry(name.clone()).or_insert(0);
                                            filter_chip(ui, name, entry);
                                        }
                                        if tag_list.len() > 10 {
                                            let lbl = if *show_all_tags {
                                                "Show less".into()
                                            } else {
                                                format!("+ {} more…", tag_list.len() - 10)
                                            };
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(lbl).size(11.5).weak(),
                                                    )
                                                    .corner_radius(6.),
                                                )
                                                .clicked()
                                            {
                                                *show_all_tags = !*show_all_tags;
                                            }
                                        }
                                    });
                                }
                            });
                        });
                    // Footer
                    let (_, fdiv) = outer.allocate_space(Vec2::new(modal_w, 1.));
                    outer.painter().hline(
                        fdiv.x_range(),
                        fdiv.center().y,
                        outer.visuals().window_stroke,
                    );
                    let any_active =
                        outer.data(|_| adv.active_count() > 0 || !query_text.trim().is_empty());
                    egui::Frame::NONE
                        .fill(Color32::from_black_alpha(38))
                        .inner_margin(egui::Margin::symmetric(18, 12))
                        .show(outer, |ui| {
                            ui.set_width(modal_w - 36.);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.;
                                ui.label(
                                    RichText::new(format!("{matching_count}"))
                                        .strong()
                                        .color(ui.visuals().text_color()),
                                );
                                ui.label(
                                    RichText::new(format!("of {} series match", visible.len()))
                                        .size(12.)
                                        .weak(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add_sized(
                                                [108., 30.],
                                                egui::Button::new(
                                                    RichText::new("Apply filters")
                                                        .family(desktop::heading_font())
                                                        .color(accent_ink(accent)),
                                                )
                                                .fill(accent)
                                                .corner_radius(7.),
                                            )
                                            .clicked()
                                        {
                                            close = true;
                                        }
                                        ui.add_space(3.);
                                        let clear_resp = ui
                                            .add_enabled_ui(any_active, |ui| {
                                                let (cr, resp) = ui.allocate_exact_size(
                                                    Vec2::new(66., 30.),
                                                    Sense::click(),
                                                );
                                                let hovered = any_active && resp.hovered();
                                                let fill = if hovered {
                                                    ui.visuals().widgets.hovered.weak_bg_fill
                                                } else if any_active {
                                                    ui.visuals().faint_bg_color
                                                } else {
                                                    Color32::TRANSPARENT
                                                };
                                                let stroke = if hovered {
                                                    ui.visuals().widgets.hovered.bg_stroke
                                                } else {
                                                    ui.visuals().window_stroke
                                                };
                                                ui.painter().rect_filled(cr, 7., fill);
                                                ui.painter().rect_stroke(
                                                    cr,
                                                    7.,
                                                    stroke,
                                                    egui::StrokeKind::Inside,
                                                );
                                                let fg = if !any_active {
                                                    ui.visuals().weak_text_color()
                                                } else if hovered {
                                                    ui.visuals().text_color()
                                                } else {
                                                    ui.visuals().text_color().gamma_multiply(0.88)
                                                };
                                                ui.painter().text(
                                                    cr.center(),
                                                    Align2::CENTER_CENTER,
                                                    "Clear",
                                                    egui::FontId::proportional(13.),
                                                    fg,
                                                );
                                                resp
                                            })
                                            .inner;
                                        if clear_resp.clicked() {
                                            clear_all = true;
                                        }
                                    },
                                );
                            });
                        });
                });
            if let Some(t) = pick_tag {
                self.desktop.comics.runtime.advanced.tag_state.insert(t, 1);
                query_text.clear();
            }
            if let Some(w) = pick_word {
                query_text = w;
            }
            if clear_all {
                self.desktop.comics.runtime.advanced.clear();
                query_text.clear();
            }
            self.desktop.shelf_query = query_text;
            if close || modal.should_close() || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.desktop.comics.runtime.advanced_open = false;
            }
        }
        if dirty {
            self.save_library();
        }
    }
    pub(super) fn hero(&mut self, ui: &mut Ui, folder: &Path, ids: &[usize], home: bool) {
        let Some(&first) = ids.first() else { return };
        let book = self.desktop.comics.book(folder);
        let i = self.desktop.comics.suggested(ids, book.last.as_ref());
        let m = self.desktop.comics.mark(i);
        let (path, n) = self.desktop.comics.cover(folder, first);
        let bg = self.blurred(ui.ctx(), path, n);
        let cover = self.preview(ui.ctx(), (usize::MAX, first), false);
        let w = ui.available_width();
        let compact = home || w < 540. || ui.available_height() < 420.;
        let h = if home {
            165.
        } else if compact {
            190.
        } else {
            (ui.available_height() * 0.48)
                .clamp(248., 390.)
                .min(w * 0.41)
        };
        let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        let paint = ui.painter();
        let mut banner = r;
        if !home {
            banner.min -= Vec2::splat(20.);
            banner.max.x += 20.;
        }
        let radius = if home { 10. } else { 0. };
        paint.rect_filled(banner, radius, Color32::from_rgb(39, 53, 74));
        if let Some(t) = bg {
            let sz = t.size_vec2();
            let scale = (banner.width() / sz.x).max(banner.height() / sz.y);
            let uv = Rect::from_center_size(Pos2::new(0.5, 0.5), banner.size() / (sz * scale));
            paint.add(
                egui::epaint::RectShape::filled(banner, radius, Color32::WHITE)
                    .with_texture(t.id(), uv),
            );
        }
        if home {
            let base = ui.visuals().extreme_bg_color;
            let dark = ui.visuals().dark_mode;
            let key = egui::Id::unique(("hero-grad", dark, base.to_array()));
            let tex: egui::TextureHandle = ui
                .ctx()
                .data(|d| d.get_temp::<egui::TextureHandle>(key))
                .unwrap_or_else(|| {
                    let stops: &[(f32, u8)] = &[(0., 92), (0.20, 157), (0.65, 205), (1., 250)];
                    let mut pixels = Vec::with_capacity(64);
                    for i in 0..64 {
                        let t = i as f32 / 63.;
                        let mut alpha = stops[0].1;
                        for w in stops.windows(2) {
                            if t >= w[0].0 && t <= w[1].0 {
                                let k = (t - w[0].0) / (w[1].0 - w[0].0);
                                alpha = (w[0].1 as f32 + (w[1].1 as f32 - w[0].1 as f32) * k)
                                    .round() as u8;
                                break;
                            }
                        }
                        let c = if i >= 60 && dark {
                            Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha)
                        } else if dark {
                            let mix = (t - 0.55).max(0.) / 0.45;
                            let r = (9. + (base.r() as f32 - 9.) * mix).round() as u8;
                            let g = (16. + (base.g() as f32 - 16.) * mix).round() as u8;
                            let b = (30. + (base.b() as f32 - 30.) * mix).round() as u8;
                            Color32::from_rgba_unmultiplied(r, g, b, alpha)
                        } else {
                            Color32::from_rgba_unmultiplied(9, 16, 30, alpha)
                        };
                        pixels.push(c);
                    }
                    let img = egui::ColorImage::new([1, 64], pixels);
                    let handle =
                        ui.ctx()
                            .load_texture("hero-home-grad", img, egui::TextureOptions::LINEAR);
                    ui.ctx().data_mut(|d| d.insert_temp(key, handle.clone()));
                    handle
                });
            paint.add(
                egui::epaint::RectShape::filled(banner, radius, Color32::WHITE)
                    .with_texture(tex.id(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.))),
            );
            paint.rect_stroke(
                banner,
                radius,
                ui.visuals().window_stroke,
                egui::StrokeKind::Inside,
            );
        } else {
            let mut mesh = egui::Mesh::default();
            let base = ui.visuals().extreme_bg_color;
            for (y, alpha) in [(0., 92), (0.20, 157), (0.65, 205), (1., 250)] {
                let color = if y == 1. && ui.visuals().dark_mode {
                    base
                } else {
                    Color32::from_rgba_unmultiplied(9, 16, 30, alpha)
                };
                for x in [banner.left(), banner.right()] {
                    mesh.colored_vertex(Pos2::new(x, banner.top() + y * banner.height()), color);
                }
            }
            for k in [0, 2, 4] {
                mesh.add_triangle(k, k + 1, k + 2);
                mesh.add_triangle(k + 2, k + 1, k + 3);
            }
            paint.add(mesh);
        }
        let (slide_shift, slide_alpha) =
            if home && let Some(t0) = self.desktop.comics.runtime.carousel_anim {
                let p = (t0.elapsed().as_secs_f32() / 0.24).clamp(0., 1.);
                if p < 1. {
                    ui.ctx().request_repaint();
                    let ease = 1. - (1. - p).powi(3);
                    (
                        self.desktop.comics.runtime.carousel_dir * (1. - ease) * 44.,
                        (0.25 + 0.75 * ease).clamp(0., 1.),
                    )
                } else {
                    self.desktop.comics.runtime.carousel_anim = None;
                    (0., 1.)
                }
            } else {
                (0., 1.)
            };
        let pad = if compact {
            12.
        } else {
            (w * 0.016).clamp(12., 22.)
        };
        let cw = ((h - 2. * pad) * 0.7).min(w * 0.26);
        let thumb_base = Rect::from_min_size(r.min + Vec2::splat(pad), Vec2::new(cw, h - 2. * pad));
        let thumb = thumb_base.translate(Vec2::new(slide_shift, 0.));
        if let Some(Ok(t)) = cover {
            let dst = Rect::from_center_size(
                thumb.center(),
                fit_size(t.size_vec2(), cw, thumb.height(), 2),
            );
            let banner_paint = paint.with_clip_rect(banner.intersect(ui.clip_rect()));
            let tint = Color32::from_white_alpha((slide_alpha * 255.) as u8);
            for n in 1..=7 {
                banner_paint.rect_filled(
                    dst.translate(Vec2::new(0., 4.)).expand(n as f32),
                    10.,
                    Color32::from_black_alpha((10. * slide_alpha) as u8),
                );
            }
            banner_paint.add(
                egui::epaint::RectShape::filled(dst, 9., tint)
                    .with_texture(t.id(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.))),
            );
        }
        let x = thumb_base.right() + pad * 1.55;
        let full = (r.right() - pad - x).max(32.);
        let lib = &self.desktop.comics;
        let path = &lib.paths[i];
        let (_, num, name) = label(path, lib.runtime.metadata.get(path));
        let meta = ids
            .iter()
            .filter_map(|&j| lib.runtime.metadata.get(&lib.paths[j]))
            .find(|m| !m.genre.is_empty() || !m.author.is_empty() || !m.status.is_empty());
        let mut details = vec![];
        if let Some(info) = meta {
            for v in [&info.author, &info.genre, &info.status] {
                if !v.is_empty() {
                    details.push(v.clone());
                }
            }
        }
        let read = ids.iter().filter(|&&j| lib.mark(j).read).count();
        let pages = lib.series_pages(ids);
        let progress = pages.map_or(read as f32 / ids.len() as f32, |(done, total)| {
            done as f32 / total as f32
        });
        details.extend(
            book.tags
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(String::from),
        );
        let media_type = book.media_type.min(TYPES.len() - 1);
        let rating = book.rating.min(RATINGS.len() - 1);
        let collection_count = lib.series_collections(folder).len();
        let chapter = if m.count > 0 {
            format!("{name}   ·   Page {} of {}", m.page + 1, m.count)
        } else {
            name
        };
        let path_display = path.display().to_string();
        let top = r.top() + if compact { 12. } else { h * 0.10 };
        let mut body = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(
                    Pos2::new(x + slide_shift, top),
                    Vec2::new(full, r.bottom() - top),
                ))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        body.set_clip_rect(banner.intersect(ui.clip_rect()));
        let ui = &mut body;
        let title = series_name(folder);
        let mut font = if compact {
            19.
        } else {
            (full / 16.).clamp(24., 40.)
        };
        let measured = ui
            .painter()
            .layout_no_wrap(
                title.to_owned(),
                egui::FontId::new(font, desktop::heading_font()),
                Color32::WHITE,
            )
            .size()
            .x;
        if measured > full {
            font = (font * full / measured).max(if compact { 16. } else { 22. });
        }
        ui.add(
            egui::Label::new(
                RichText::new(title)
                    .family(desktop::heading_font())
                    .size(font)
                    .color(Color32::WHITE),
            )
            .truncate(),
        )
        .on_hover_text(title);
        if !home {
            let mut open_tags = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.;
                // Permanent Type badge (MANGA / MANHWA / MANHUA / ONESHOT / COMIC)
                let type_badge = egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(44, 52, 60, 225))
                    .stroke(egui::Stroke::new(1., Color32::from_white_alpha(38)))
                    .corner_radius(4.)
                    .inner_margin(egui::Margin::symmetric(7, 3))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(TYPES[media_type].to_ascii_uppercase())
                                .size(11.)
                                .strong()
                                .color(Color32::from_gray(225)),
                        );
                    });
                let pill_h = type_badge.response.rect.height().max(22.);
                // Permanent Content rating badge (SAFE / SUGGESTIVE / EROTICA / PORNOGRAPHIC)
                let (rfg, rbg) = rating_colors(rating);
                egui::Frame::NONE
                    .fill(rbg)
                    .stroke(egui::Stroke::new(1., rfg.gamma_multiply(0.35)))
                    .corner_radius(4.)
                    .inner_margin(egui::Margin::symmetric(7, 3))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(RATINGS[rating].to_ascii_uppercase())
                                .size(11.)
                                .strong()
                                .color(rfg),
                        );
                    });
                let pen_reserve = pill_h + 6.;
                for value in details
                    .iter()
                    .flat_map(|s| s.split(','))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let width = ui
                        .painter()
                        .layout_no_wrap(
                            value.into(),
                            egui::FontId::proportional(11.5),
                            Color32::WHITE,
                        )
                        .size()
                        .x
                        + 14.;
                    if width + pen_reserve > ui.available_width() {
                        ui.label(RichText::new("…").color(Color32::WHITE))
                            .on_hover_text(details.join(" · "));
                        break;
                    }
                    egui::Frame::NONE
                        .fill(Color32::from_white_alpha(27))
                        .stroke(egui::Stroke::new(1., Color32::from_white_alpha(44)))
                        .corner_radius(4.)
                        .inner_margin(egui::Margin::symmetric(6, 3))
                        .show(ui, |ui| {
                            ui.label(RichText::new(value).size(11.5).color(Color32::WHITE))
                        });
                }
                let (pen_rect, pen_res) =
                    ui.allocate_exact_size(Vec2::splat(pill_h), Sense::click());
                let pen_res = pen_res.on_hover_text("Edit tags, type & rating");
                ui.painter().rect_filled(
                    pen_rect,
                    4.,
                    if pen_res.hovered() {
                        Color32::from_white_alpha(62)
                    } else {
                        Color32::from_white_alpha(24)
                    },
                );
                ui.painter().rect_stroke(
                    pen_rect,
                    4.,
                    egui::Stroke::new(1., Color32::from_white_alpha(44)),
                    egui::StrokeKind::Inside,
                );
                draw_pen(ui.painter(), pen_rect.center(), Color32::WHITE);
                if pen_res.clicked() {
                    open_tags = true;
                }
            });
            if open_tags {
                self.desktop.comics.runtime.editing_tags = Some(folder.to_owned());
                self.desktop.comics.runtime.focus_input = true;
            }
        }
        let y = r.top()
            + if home {
                53.
            } else if compact {
                76.
            } else {
                h * 0.43
            };
        ui.add_space((y - ui.next_widget_position().y).max(0.));
        ui.add(
            egui::Label::new(
                RichText::new(chapter)
                    .family(desktop::heading_font())
                    .size(if compact { 13. } else { 15. })
                    .color(Color32::WHITE),
            )
            .truncate(),
        )
        .on_hover_text(path_display);
        let accent = desktop::accent(ui);
        let (track, _) = ui.allocate_exact_size(Vec2::new(full.min(615.), 18.), Sense::hover());
        let bar = Rect::from_min_size(
            track.left_center() - Vec2::new(0., 4.),
            Vec2::new((track.width() - 74.).max(4.), 8.),
        );
        ui.painter()
            .rect_filled(bar, 4., Color32::from_white_alpha(48));
        if progress > 0. {
            ui.painter().rect_filled(
                Rect::from_min_size(bar.min, Vec2::new(bar.width() * progress, 8.)),
                4.,
                accent,
            );
        }
        ui.painter().text(
            bar.right_center() + Vec2::new(10., 0.),
            Align2::LEFT_CENTER,
            if pages.is_some() {
                format!("{:.0}% read", progress * 100.)
            } else {
                format!("{read}/{} ch.", ids.len())
            },
            egui::FontId::proportional(12.),
            Color32::WHITE,
        );
        if !compact {
            ui.label(
                RichText::new(format!(
                    "{read} of {} chapters completed{}",
                    ids.len(),
                    pages.map_or_else(String::new, |(n, t)| format!("   ·   {n} of {t} pages"))
                ))
                .size(12.)
                .color(Color32::from_gray(200)),
            );
        }
        ui.add_space(
            (r.bottom() - if compact { 50. } else { h * 0.22 } - ui.next_widget_position().y)
                .max(0.),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = if compact { 28. } else { 35. };
            ui.spacing_mut().button_padding = Vec2::new(10., 6.);
            ui.spacing_mut().item_spacing.x = 7.;
            let verb = if m.read {
                "Re-read"
            } else if m.count > 0 {
                "Resume"
            } else {
                "Start"
            };
            let primary = if full > 525. && !num.is_empty() && num.len() <= 5 {
                format!("{verb} Chapter {num}")
            } else {
                format!("{verb}")
            };
            let ink = if accent.r() as u32 * 3 + accent.g() as u32 * 6 + accent.b() as u32 > 1400 {
                Color32::from_rgb(10, 23, 34)
            } else {
                Color32::WHITE
            };
            let start = ui.add(
                egui::Button::new(
                    RichText::new(format!("      {primary}"))
                        .family(desktop::heading_font())
                        .color(ink),
                )
                .fill(accent)
                .corner_radius(6.),
            );
            desktop::glyph(
                ui,
                start.rect.left_center() + Vec2::new(18., 0.),
                Icon::Book,
                15.,
                ink,
            );
            if start.clicked() {
                self.open_entry(i, !m.read);
            }
            if home {
                if ui.button("Chapters").clicked() {
                    self.desktop.comics.selected = Some(folder.to_owned());
                    self.desktop.comics.runtime.jump = true;
                    self.desktop.comics.runtime.filter = 0;
                    self.desktop.shelf_query.clear();
                }
                let reading_n = self.desktop.comics.reading_folders().len();
                if reading_n > 1 {
                    let mut idx = self.desktop.comics.runtime.carousel_idx.min(reading_n - 1);
                    let mut next_dir = None;
                    let ctrl_rect = Rect::from_min_max(
                        Pos2::new((r.right() - 230.).max(r.left() + pad), r.bottom() - 40.),
                        Pos2::new(r.right() - pad, r.bottom() - 12.),
                    );
                    let mut ctrl = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(ctrl_rect)
                            .layout(egui::Layout::right_to_left(egui::Align::Center)),
                    );
                    ctrl.set_clip_rect(banner.intersect(ctrl.clip_rect()));
                    ctrl.spacing_mut().item_spacing.x = 6.;
                    if arrow_button(&mut ctrl, true, true, 26., "Next reading series").clicked() {
                        idx = (idx + 1) % reading_n;
                        next_dir = Some(1.);
                    }
                    if arrow_button(&mut ctrl, false, true, 26., "Previous reading series")
                        .clicked()
                    {
                        idx = (idx + reading_n - 1) % reading_n;
                        next_dir = Some(-1.);
                    }
                    ctrl.add_space(4.);
                    for dot in (0..reading_n.min(8)).rev() {
                        let active = dot == idx;
                        let sz = Vec2::new(if active { 16. } else { 6. }, 6.);
                        let (dr, resp) = ctrl.allocate_exact_size(sz, Sense::click());
                        ctrl.painter().rect_filled(
                            dr,
                            3.,
                            if active {
                                accent
                            } else {
                                Color32::from_white_alpha(if resp.hovered() { 185 } else { 95 })
                            },
                        );
                        if resp.clicked() && dot != idx {
                            next_dir = Some(if dot > idx { 1. } else { -1. });
                            idx = dot;
                        }
                    }
                    if let Some(dir) = next_dir {
                        self.desktop.comics.runtime.carousel_dir = dir;
                        self.desktop.comics.runtime.carousel_anim = Some(Instant::now());
                        ui.ctx().request_repaint();
                    }
                    self.desktop.comics.runtime.carousel_idx = idx;
                }
            } else {
                if full > 355. {
                    let star = self.desktop.comics.stars.contains(folder);
                    let sz = ui.spacing().interact_size.y;
                    let favorite = ui
                        .add(
                            egui::Button::new("")
                                .min_size(Vec2::splat(sz))
                                .selected(star),
                        )
                        .on_hover_text("Favorite series");
                    desktop::glyph(
                        ui,
                        favorite.rect.center(),
                        Icon::Star,
                        17.,
                        if star {
                            desktop::accent(ui)
                        } else {
                            ui.visuals().text_color()
                        },
                    );
                    if favorite.clicked() {
                        if star {
                            self.desktop.comics.stars.remove(folder);
                        } else {
                            let lib = &mut self.desktop.comics;
                            lib.stars.insert(folder.to_owned());
                            if !lib.folders.iter().any(|p| folder.starts_with(p)) {
                                for &i in ids {
                                    lib.files.insert(lib.paths[i].clone());
                                }
                            }
                        }
                        self.save_library();
                    }
                    let btn_h = ui.spacing().interact_size.y;
                    let cur_status = self
                        .desktop
                        .comics
                        .runtime
                        .data
                        .series
                        .get(folder)
                        .map_or(0, |b| b.status.min(STATUS.len() - 1));
                    let status_btn =
                        dropdown_button(ui, STATUS[cur_status], 114., btn_h, false, None);
                    let mut picked_status = None;
                    egui::Popup::from_toggle_button_response(&status_btn)
                        .width(156.)
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                        .show(|ui| {
                            popup_frame(ui, 144., |ui, w| {
                                for (idx, &name) in STATUS.iter().enumerate() {
                                    if popup_select_row(ui, name, cur_status == idx, w).clicked() {
                                        picked_status = Some(idx);
                                    }
                                }
                            });
                        });
                    if let Some(s) = picked_status {
                        self.desktop
                            .comics
                            .runtime
                            .data
                            .series
                            .entry(folder.to_owned())
                            .or_default()
                            .status = s;
                        self.save_library();
                    }

                    let col_label = if collection_count > 0 {
                        format!("Collections ({collection_count})")
                    } else {
                        "Add to Collection".into()
                    };
                    let col_btn = dropdown_button(ui, &col_label, 140., btn_h, false, None)
                        .on_hover_text("Add to or create collections");
                    if col_btn.clicked() {
                        self.desktop.comics.runtime.col_focus = true;
                        self.desktop.comics.runtime.col_creating = false;
                        self.desktop.comics.runtime.col_new_name.clear();
                    }
                    let mut col_dirty = false;
                    let mut col_toggle: Option<(String, bool)> = None;
                    let mut col_create: Option<String> = None;
                    let all_cols: Vec<(String, usize, bool)> = self
                        .desktop
                        .comics
                        .all_collections()
                        .into_iter()
                        .map(|name| {
                            let cnt = self.desktop.comics.collection_count(&name);
                            let member = self
                                .desktop
                                .comics
                                .series_collections(folder)
                                .iter()
                                .any(|v| v == &name);
                            (name, cnt, member)
                        })
                        .collect();
                    egui::Popup::from_toggle_button_response(&col_btn)
                        .width(248.)
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                        .show(|ui| {
                            popup_frame(ui, 236., |ui, w| {
                                let focus =
                                    std::mem::take(&mut self.desktop.comics.runtime.col_focus);
                                let search = ui.add_sized(
                                    [w, 28.],
                                    egui::TextEdit::singleline(
                                        &mut self.desktop.comics.runtime.col_query,
                                    )
                                    .hint_text("Search your collections…")
                                    .align(egui::Align2::LEFT_CENTER),
                                );
                                if focus && !self.desktop.comics.runtime.col_creating {
                                    search.request_focus();
                                }
                                let q = self.desktop.comics.runtime.col_query.trim().to_owned();
                                let ql = q.to_lowercase();
                                ui.add_space(2.);
                                ui.separator();
                                ui.add_space(2.);
                                let matching: Vec<_> = all_cols
                                    .iter()
                                    .filter(|(n, _, _)| {
                                        ql.is_empty() || n.to_lowercase().contains(&ql)
                                    })
                                    .collect();
                                if matching.is_empty() {
                                    ui.add_space(4.);
                                    ui.label(
                                        RichText::new(if q.is_empty() {
                                            "  No collections yet"
                                        } else {
                                            "  No matching collections"
                                        })
                                        .size(12.5)
                                        .weak(),
                                    );
                                    ui.add_space(4.);
                                } else {
                                    egui::ScrollArea::vertical()
                                        .max_height(180.)
                                        .show(ui, |ui| {
                                            for (name, cnt, member) in matching {
                                                if popup_row(
                                                    ui,
                                                    name,
                                                    Some(*member),
                                                    Some(&cnt.to_string()),
                                                    w,
                                                )
                                                .clicked()
                                                {
                                                    col_toggle = Some((name.clone(), !*member));
                                                }
                                            }
                                        });
                                }
                                ui.add_space(2.);
                                ui.separator();
                                ui.add_space(2.);
                                let exact_exists =
                                    all_cols.iter().any(|(n, _, _)| n.eq_ignore_ascii_case(&q));
                                if !q.is_empty() && !exact_exists {
                                    let enter = (search.has_focus() || search.lost_focus())
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                    if popup_action_row(
                                        ui,
                                        Some(Icon::Plus),
                                        &format!("Create “{q}”"),
                                        w,
                                        false,
                                    )
                                    .clicked()
                                        || enter
                                    {
                                        col_create = Some(q);
                                    }
                                } else if self.desktop.comics.runtime.col_creating {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 5.;
                                        let edit = ui.add_sized(
                                            [(w - 58.).max(100.), 28.],
                                            egui::TextEdit::singleline(
                                                &mut self.desktop.comics.runtime.col_new_name,
                                            )
                                            .hint_text("Collection name…")
                                            .align(egui::Align2::LEFT_CENTER),
                                        );
                                        if focus {
                                            edit.request_focus();
                                        }
                                        let enter = (edit.has_focus() || edit.lost_focus())
                                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                        let add_accent = desktop::accent(ui);
                                        let add_ink = if add_accent.r() as u32 * 3
                                            + add_accent.g() as u32 * 6
                                            + add_accent.b() as u32
                                            > 1400
                                        {
                                            Color32::from_rgb(10, 23, 34)
                                        } else {
                                            Color32::WHITE
                                        };
                                        let add_btn = ui.add_sized(
                                            [53., 28.],
                                            egui::Button::new(
                                                RichText::new("Add").strong().color(add_ink),
                                            )
                                            .fill(add_accent)
                                            .corner_radius(5.),
                                        );
                                        if add_btn.clicked() || enter {
                                            let new_name = self
                                                .desktop
                                                .comics
                                                .runtime
                                                .col_new_name
                                                .trim()
                                                .to_owned();
                                            if !new_name.is_empty() {
                                                col_create = Some(new_name);
                                                self.desktop.comics.runtime.col_creating = false;
                                                self.desktop.comics.runtime.col_new_name.clear();
                                            }
                                        }
                                    });
                                } else if popup_action_row(
                                    ui,
                                    Some(Icon::Plus),
                                    "Create new collection",
                                    w,
                                    false,
                                )
                                .clicked()
                                {
                                    self.desktop.comics.runtime.col_creating = true;
                                    self.desktop.comics.runtime.col_focus = true;
                                    self.desktop.comics.runtime.col_new_name.clear();
                                }
                            });
                        });
                    if let Some((name, checked)) = col_toggle {
                        self.desktop
                            .comics
                            .set_series_collection(folder, &name, checked);
                        col_dirty = true;
                    }
                    if let Some(name) = col_create {
                        if self.desktop.comics.create_collection(&name, Some(folder)) {
                            self.desktop.comics.runtime.col_query.clear();
                            col_dirty = true;
                        }
                    }
                    if col_dirty {
                        self.save_library();
                    }
                }
                let more_label = if full > 480. { "More actions" } else { "More" };
                let more_btn = ui.add(
                    egui::Button::new(RichText::new(more_label))
                        .min_size(Vec2::new(0., ui.spacing().interact_size.y))
                        .corner_radius(7.),
                );
                egui::Popup::from_toggle_button_response(&more_btn)
                    .width(220.)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                    .show(|ui| {
                        popup_frame(ui, 208., |ui, w| {
                            if full <= 355. {
                                let cur_s = book.status.min(STATUS.len() - 1);
                                let next_s = (cur_s + 1) % STATUS.len();
                                if popup_action_row(
                                    ui,
                                    Some(Icon::Book),
                                    &format!("Status: {} → {}", STATUS[cur_s], STATUS[next_s]),
                                    w,
                                    false,
                                )
                                .clicked()
                                {
                                    self.desktop
                                        .comics
                                        .runtime
                                        .data
                                        .series
                                        .entry(folder.to_owned())
                                        .or_default()
                                        .status = next_s;
                                    self.save_library();
                                }
                                if popup_action_row(
                                    ui,
                                    Some(Icon::Star),
                                    "Toggle favorite",
                                    w,
                                    false,
                                )
                                .clicked()
                                {
                                    let stars = &mut self.desktop.comics.stars;
                                    if !stars.remove(folder) {
                                        stars.insert(folder.to_owned());
                                    }
                                    self.save_library();
                                }
                                if popup_action_row(ui, Some(Icon::Book), "Collections…", w, false)
                                    .clicked()
                                {
                                    self.desktop.comics.runtime.editing_collections =
                                        Some(folder.to_owned());
                                    self.desktop.comics.runtime.new_collection.clear();
                                    self.desktop.comics.runtime.focus_input = true;
                                    ui.close();
                                }
                                if popup_action_row(ui, Some(Icon::Sliders), "Edit tags…", w, false)
                                    .clicked()
                                {
                                    self.desktop.comics.runtime.editing_tags =
                                        Some(folder.to_owned());
                                    self.desktop.comics.runtime.focus_input = true;
                                    ui.close();
                                }
                                ui.add_space(2.);
                                ui.separator();
                                ui.add_space(2.);
                            }

                            self.hidden_menu(ui, folder, w);
                            ui.add_space(2.);
                            ui.separator();
                            ui.add_space(2.);
                            if popup_action_row(ui, Some(Icon::Detail), "Jump to chapter", w, false)
                                .clicked()
                            {
                                self.desktop.comics.runtime.jump = true;
                                self.desktop.comics.runtime.filter = 0;
                                self.desktop.shelf_query.clear();
                                ui.close();
                            }
                            ui.add_space(2.);
                            ui.separator();
                            ui.add_space(2.);
                            if popup_action_row(ui, Some(Icon::Check), "Mark all read", w, false)
                                .clicked()
                            {
                                for &j in ids {
                                    let p = self.desktop.comics.paths[j].clone();
                                    self.desktop
                                        .comics
                                        .runtime
                                        .data
                                        .chapters
                                        .entry(p)
                                        .or_default()
                                        .read = true;
                                }
                                self.save_library();
                                ui.close();
                            }
                            if popup_action_row(
                                ui,
                                Some(Icon::Image),
                                "Choose cover image…",
                                w,
                                false,
                            )
                            .clicked()
                            {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter("Images", doc::IMAGE_EXTS)
                                    .pick_file()
                                {
                                    self.set_cover(path, 0, folder.to_owned());
                                }
                                ui.close();
                            }
                            if popup_action_row(
                                ui,
                                Some(Icon::Undo),
                                "Restore first-page cover",
                                w,
                                false,
                            )
                            .clicked()
                            {
                                self.desktop
                                    .comics
                                    .runtime
                                    .data
                                    .series
                                    .entry(folder.to_owned())
                                    .or_default()
                                    .cover = None;
                                self.reset_covers();
                                ui.close();
                            }
                            let hide = self.desktop.comics.runtime.hide_thumbs;
                            if popup_action_row(
                                ui,
                                Some(Icon::Images),
                                if hide {
                                    "Show chapter thumbnails"
                                } else {
                                    "Hide chapter thumbnails"
                                },
                                w,
                                false,
                            )
                            .clicked()
                            {
                                self.desktop.comics.runtime.hide_thumbs = !hide;
                                ui.close();
                            }
                        });
                    });
            }
        });
    }
    pub(super) fn series_detail(&mut self, ui: &mut Ui, folder: PathBuf) {
        if let Some(a) = self
            .desktop
            .comics
            .runtime
            .data
            .home
            .activity
            .get_mut(&folder)
            && a.new_count > 0
        {
            a.new_count = 0;
            self.save_library();
        }
        let ids = self.desktop.comics.chapters(&folder);
        self.desktop.comics.fetch_info(&ids, ui.ctx());

        if ids.is_empty() {
            ui.weak("Folder unavailable or empty");
            return;
        }
        self.hero(ui, &folder, &ids, false);

        ui.add_space(10.);
        ui.horizontal_wrapped(|ui| {
            ui.set_min_height(30.);
            ui.spacing_mut().item_spacing.x = 8.;
            ui.horizontal(|ui| {
                ui.set_min_height(30.);
                ui.spacing_mut().item_spacing.x = 6.;
                ui.label(
                    RichText::new("Chapters")
                        .family(desktop::heading_font())
                        .size(19.),
                );
                ui.label(RichText::new(format!("({})", ids.len())).size(16.).weak());
                ui.add_space(4.);
                self.chapter_sort(ui);
            });
            if let Some(summary) = ids
                .iter()
                .filter_map(|&i| {
                    self.desktop
                        .comics
                        .runtime
                        .metadata
                        .get(&self.desktop.comics.paths[i])
                })
                .map(|m| &m.summary)
                .find(|s| !s.is_empty())
            {
                let syn_btn = ui.add(
                    egui::Button::new("Synopsis")
                        .min_size(Vec2::new(0., 30.))
                        .corner_radius(7.),
                );
                egui::Popup::from_toggle_button_response(&syn_btn)
                    .width(360.)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| {
                        popup_frame(ui, 348., |ui, _| {
                            egui::ScrollArea::vertical()
                                .max_height(200.)
                                .show(ui, |ui| {
                                    ui.label(summary);
                                });
                        });
                    });
            }
            let rt = &mut self.desktop.comics.runtime;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.available_width() > 470. {
                    egui::Frame::NONE
                        .fill(ui.visuals().faint_bg_color)
                        .stroke(ui.visuals().window_stroke)
                        .corner_radius(7.)
                        .inner_margin(egui::Margin::same(3))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 2.;
                            ui.spacing_mut().interact_size.y = 22.;
                            for j in (0..5).rev() {
                                ui.selectable_value(&mut rt.filter, j, FILTER[j]);
                            }
                        });
                } else {
                    let fbtn = dropdown_button(ui, FILTER[rt.filter], 124., 30., false, None);
                    let mut next_f = None;
                    egui::Popup::from_toggle_button_response(&fbtn)
                        .width(156.)
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                        .show(|ui| {
                            popup_frame(ui, 144., |ui, w| {
                                for (j, &name) in FILTER.iter().enumerate() {
                                    if popup_select_row(ui, name, rt.filter == j, w).clicked() {
                                        next_f = Some(j);
                                    }
                                }
                            });
                        });
                    if let Some(j) = next_f {
                        rt.filter = j;
                    }
                }
            });
        });
        ui.add_space(8.);
        let query = self.desktop.shelf_query.trim().to_lowercase();
        let lib = &self.desktop.comics;
        let mut volumes: BTreeMap<String, Vec<(usize, String)>> = BTreeMap::new();
        let mut numbers: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
        for &i in &ids {
            let path = &lib.paths[i];
            let (vol, num, title) = label(path, lib.runtime.metadata.get(path));
            if let Ok(n) = num.parse() {
                numbers.entry(vol.clone()).or_default().insert(n);
            }
            let m = lib.mark(i);
            if !(match lib.runtime.filter {
                1 => !m.read && m.count > 0,
                2 => !m.read && m.count == 0,
                3 => m.read,
                4 => m.bookmark,

                _ => true,
            }) {
                continue;
            }
            if !title.to_lowercase().contains(&query)
                && !path.to_string_lossy().to_lowercase().contains(&query)
            {
                continue;
            }
            volumes.entry(vol).or_default().push((i, title));
        }
        let gaps = numbers
            .iter()
            .flat_map(|(v, n)| {
                missing(n).into_iter().map(move |s| {
                    if v.is_empty() {
                        s
                    } else {
                        format!("Vol. {v} · {s}")
                    }
                })
            })
            .take(8)
            .collect::<Vec<_>>();
        if !gaps.is_empty() {
            ui.weak(format!("Possible missing chapters  ·  {}", gaps.join(", ")));
        }
        let mut groups = volumes.into_iter().collect::<Vec<_>>();
        groups.sort_by(|a, b| nat_cmp(&a.0, &b.0));
        if lib.runtime.desc {
            groups.reverse();
            for (_, rows) in &mut groups {
                rows.reverse();
            }
        }
        let last = lib.book(&folder).last;
        let target = last
            .as_ref()
            .map(|_| lib.paths[lib.suggested(&ids, last.as_ref())].clone());
        let first = ids[0];
        let jump = std::mem::take(&mut self.desktop.comics.runtime.jump);
        {
            let scroll = &mut ui.spacing_mut().scroll;
            scroll.floating = false;
            scroll.bar_width = 5.;
            scroll.bar_inner_margin = 6.;
            scroll.bar_outer_margin = 0.;
            scroll.dormant_background_opacity = 0.0;
            scroll.dormant_handle_opacity = 0.25;
        }
        egui::ScrollArea::vertical()
            .id_salt(("chapter-rows", &folder))
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                if groups.is_empty() {
                    ui.weak("No matching chapters");
                }
                for (v, rows) in groups {
                    let expand = jump
                        && rows.iter().any(|(i, _)| {
                            Some(&self.desktop.comics.paths[*i]) == target.as_ref()
                                || target.is_none() && *i == first
                        });
                    let draw = |ui: &mut Ui| {
                        for (i, title) in rows {
                            ui.add_space(8.);
                            let path = self.desktop.comics.paths[i].clone();
                            let active = Some(&path) == target.as_ref();
                            let m = self.desktop.comics.mark(i);
                            let (rect, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width() - 3., 108.),
                                Sense::hover(),
                            );
                            if jump && (active || target.is_none() && i == first) {
                                ui.scroll_to_rect(rect, Some(egui::Align::Center));
                            }
                            if !ui.is_rect_visible(rect) {
                                continue;
                            }
                            let mut click = rect;
                            click.max.x -= 40.;
                            let res = ui.interact(click, ui.scope_id().with(i), Sense::click());
                            let wide = rect.width() > 520.;
                            let accent = desktop::accent(ui);
                            let fill = ui.visuals().panel_fill.lerp_to_gamma(
                                ui.visuals().text_color(),
                                if res.hovered() { 0.12 } else { 0.045 },
                            );
                            let paint = ui.painter().clone();
                            paint.rect_filled(rect, 9., fill);
                            paint.rect_stroke(
                                rect,
                                9.,
                                if res.hovered() || active {
                                    egui::Stroke::new(
                                        1.,
                                        accent.gamma_multiply(if res.hovered() { 1. } else { 0.6 }),
                                    )
                                } else {
                                    ui.visuals().window_stroke
                                },
                                egui::StrokeKind::Inside,
                            );
                            let mut x = rect.left() + 14.;
                            if !self.desktop.comics.runtime.hide_thumbs && rect.width() > 330. {
                                let w = if wide { 148. } else { 84. };
                                if let Some(Ok(tex)) =
                                    self.preview(ui.ctx(), (usize::MAX - 1, i), false)
                                {
                                    let dst = Rect::from_center_size(
                                        Pos2::new(x + w / 2., rect.center().y),
                                        Vec2::new(w, 78.),
                                    );
                                    let size = tex.size_vec2();
                                    let uv = Rect::from_center_size(
                                        Pos2::new(0.5, 0.5),
                                        dst.size() / (size * (w / size.x).max(78. / size.y)),
                                    );
                                    paint.add(
                                        egui::epaint::RectShape::filled(dst, 6., Color32::WHITE)
                                            .with_texture(tex.id(), uv),
                                    );
                                }
                                x += w + 16.;
                            }
                            let info = self.desktop.comics.runtime.metadata.get(&path);
                            let count = if m.count > 0 {
                                m.count
                            } else {
                                info.map_or(0, |v| v.pages)
                            };
                            let mut facts = vec![];
                            if count > 0 {
                                facts.push(format!(
                                    "{count} {}",
                                    if count == 1 { "page" } else { "pages" }
                                ));
                            }
                            if let Some(info) = info.filter(|v| v.bytes > 0) {
                                facts.push(if info.bytes < 1048576 {
                                    format!("{} KB", info.bytes.div_ceil(1024))
                                } else {
                                    format!("{:.1} MB", info.bytes as f64 / 1048576.)
                                });
                            }
                            if m.bookmark {
                                facts.push("Bookmarked".to_string());
                            }
                            let action = if m.read {
                                "Re-read"
                            } else if m.count > 0 {
                                "Resume chapter"
                            } else {
                                "Read"
                            };
                            let right = rect.right() - if wide { 174. } else { 44. };
                            let mut body = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(Rect::from_min_max(
                                        Pos2::new(x, rect.top() + 15.),
                                        Pos2::new(right, rect.bottom()),
                                    ))
                                    .layout(egui::Layout::top_down(egui::Align::Min)),
                            );
                            body.spacing_mut().item_spacing.y = 5.;
                            body.add(
                                egui::Label::new(
                                    RichText::new(title)
                                        .family(desktop::heading_font())
                                        .size(16.),
                                )
                                .truncate(),
                            );
                            body.add(
                                egui::Label::new(
                                    RichText::new(facts.join("   ·   ")).weak().size(12.),
                                )
                                .truncate(),
                            );
                            if m.read {
                                let green = if ui.visuals().dark_mode {
                                    Color32::from_rgb(111, 222, 177)
                                } else {
                                    Color32::from_rgb(16, 114, 81)
                                };
                                egui::Frame::NONE
                                    .fill(green.gamma_multiply(0.12))
                                    .corner_radius(9.)
                                    .inner_margin(egui::Margin::symmetric(7, 2))
                                    .show(&mut body, |ui| {
                                        ui.label(
                                            RichText::new("Completed  ✓").size(12.).color(green),
                                        );
                                    });
                            } else if m.count > 0 {
                                let f = ((m.page + 1) as f32 / m.count as f32).min(1.);
                                body.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "In progress   ·   Page {}/{}   ·   {:.0}%",
                                            m.page + 1,
                                            m.count,
                                            100. * f
                                        ))
                                        .size(12.)
                                        .color(accent),
                                    )
                                    .truncate(),
                                );
                                let (bar, _) = body.allocate_exact_size(
                                    Vec2::new(body.available_width().min(200.), 4.),
                                    Sense::hover(),
                                );
                                paint.rect_filled(
                                    bar,
                                    2.,
                                    ui.visuals().weak_text_color().gamma_multiply(0.25),
                                );
                                paint.rect_filled(
                                    Rect::from_min_size(bar.min, Vec2::new(bar.width() * f, 4.)),
                                    2.,
                                    accent,
                                );
                            } else {
                                body.weak("Unread");
                            }
                            if wide {
                                let width = if m.count > 0 && !m.read { 123. } else { 78. };
                                let button = Rect::from_center_size(
                                    rect.right_center() - Vec2::new(44. + width / 2., 0.),
                                    Vec2::new(width, 34.),
                                );
                                paint.rect_filled(
                                    button,
                                    6.,
                                    if res.hovered() {
                                        ui.visuals().widgets.hovered.weak_bg_fill
                                    } else {
                                        ui.visuals().widgets.inactive.weak_bg_fill
                                    },
                                );
                                paint.rect_stroke(
                                    button,
                                    6.,
                                    ui.visuals().window_stroke,
                                    egui::StrokeKind::Inside,
                                );
                                paint.text(
                                    button.center(),
                                    Align2::CENTER_CENTER,
                                    action,
                                    egui::FontId::proportional(13.),
                                    ui.visuals().text_color(),
                                );
                            }
                            if res.clicked() {
                                self.open_entry(i, !m.read);
                            }
                            let mut menu = ui.new_child(egui::UiBuilder::new().max_rect(
                                Rect::from_center_size(
                                    rect.right_center() - Vec2::new(20., 0.),
                                    Vec2::splat(26.),
                                ),
                            ));
                            menu.push_id(i, |ui| {
                                let button =
                                    ui.add(egui::Button::new("").min_size(Vec2::splat(26.)));
                                for dx in [-5., 0., 5.] {
                                    ui.painter().circle_filled(
                                        button.rect.center() + Vec2::new(dx, 0.),
                                        1.35,
                                        ui.visuals().text_color(),
                                    );
                                }
                                egui::Popup::menu(&button).width(214.).show(|ui| {
                                    popup_frame(ui, 202., |ui, w| {
                                        let mut changed = false;
                                        if popup_action_row(
                                            ui,
                                            Some(Icon::Check),
                                            if m.read { "Mark unread" } else { "Mark read" },
                                            w,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            let mark = self
                                                .desktop
                                                .comics
                                                .runtime
                                                .data
                                                .chapters
                                                .entry(path.clone())
                                                .or_default();
                                            mark.read = !m.read;
                                            if !mark.read {
                                                mark.count = 0;
                                                mark.page = 0;
                                                mark.offset = 0.;
                                                mark.pan = [0.; 2];
                                            }
                                            changed = true;
                                        }
                                        if popup_action_row(
                                            ui,
                                            Some(Icon::Check),
                                            "Mark all previous read",
                                            w,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            for &prev in ids.iter().take_while(|&&j| j != i) {
                                                let p = self.desktop.comics.paths[prev].clone();
                                                self.desktop
                                                    .comics
                                                    .runtime
                                                    .data
                                                    .chapters
                                                    .entry(p)
                                                    .or_default()
                                                    .read = true;
                                            }
                                            changed = true;
                                        }
                                        let is_marked = m.bookmark;
                                        let accent = desktop::accent(ui);
                                        if popup_action_row_custom(
                                            ui,
                                            if is_marked {
                                                "Remove bookmark"
                                            } else {
                                                "Bookmark chapter"
                                            },
                                            w,
                                            false,
                                            true,
                                            |ui, c, col| {
                                                draw_bookmark_icon(
                                                    ui.painter(),
                                                    c,
                                                    if is_marked { accent } else { col },
                                                    is_marked,
                                                );
                                            },
                                        )
                                        .clicked()
                                        {
                                            self.desktop
                                                .comics
                                                .runtime
                                                .data
                                                .chapters
                                                .entry(path.clone())
                                                .or_default()
                                                .bookmark = !m.bookmark;
                                            changed = true;
                                        }
                                        ui.add_space(2.);
                                        ui.separator();
                                        ui.add_space(2.);
                                        if popup_action_row(
                                            ui,
                                            Some(Icon::Open),
                                            "Send to Image",
                                            w,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            let j = self
                                                .docs
                                                .iter()
                                                .position(|d| d.path == path)
                                                .unwrap_or_else(|| {
                                                    self.docs.push(doc::expand(&path));
                                                    self.docs.len() - 1
                                                });
                                            self.desktop.reader_only.remove(&path);
                                            self.desktop.sent_to_image.insert(path.clone());
                                            self.remember_page();
                                            self.leave_layout();
                                            self.desktop.reader = false;
                                            self.desktop.shelf = false;
                                            self.desktop.viewer_position = Some((j, 0));
                                            self.goto(j, 0);
                                            self.reset_view();
                                            ui.close();
                                        }
                                        if popup_action_row(
                                            ui,
                                            Some(Icon::Image),
                                            "Use first page as cover",
                                            w,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            self.set_cover(path.clone(), 0, folder.clone());
                                            ui.close();
                                        }
                                        if popup_action_row(
                                            ui,
                                            Some(Icon::Undo),
                                            "Reset thumbnail",
                                            w,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            self.desktop
                                                .comics
                                                .runtime
                                                .data
                                                .chapters
                                                .entry(path.clone())
                                                .or_default()
                                                .thumb = 0;
                                            self.reset_covers();
                                            ui.close();
                                        }
                                        if changed {
                                            self.desktop.comics.sync_series_status(&folder);
                                            self.save_library();
                                            ui.close();
                                        }
                                    });
                                })
                            });
                        }
                    };
                    if v.is_empty() {
                        draw(ui);
                    } else {
                        egui::CollapsingHeader::new(format!("Volume {v}"))
                            .default_open(true)
                            .open(expand.then_some(true))
                            .show(ui, draw);
                    }
                }
            });
    }
}
fn ui_modal_inner(
    outer: &mut Ui,
    w: f32,
    title: &str,
    subtitle: Option<&str>,
    header_right: &mut impl FnMut(&mut Ui),
    body: impl FnOnce(&mut Ui, f32),
    footer: impl FnOnce(&mut Ui) -> bool,
    closed: &mut bool,
) {
    outer.set_width(w);
    outer.set_max_width(w);
    outer.spacing_mut().button_padding = Vec2::new(10., 5.);
    outer.spacing_mut().interact_size.y = 26.;
    outer.spacing_mut().item_spacing = Vec2::new(8., 6.);
    outer.horizontal(|ui| {
        ui.set_width(w);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.;
            ui.label(
                RichText::new(title)
                    .family(desktop::heading_font())
                    .heading(),
            );
            if let Some(sub) = subtitle {
                ui.label(RichText::new(sub).size(12.).weak());
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if desktop::tool(ui, Icon::Close, "Close", false, 26.) {
                *closed = true;
            }
            header_right(ui);
        });
    });
    outer.separator();
    outer.add_space(2.);
    outer.vertical(|ui| {
        ui.set_width(w);
        ui.set_max_width(w);
        body(ui, w);
    });
    outer.add_space(4.);
    let (_, divider) = outer.allocate_space(Vec2::new(w, 1.));
    outer.painter().hline(
        divider.x_range(),
        divider.center().y,
        outer.visuals().window_stroke,
    );
    outer.add_space(2.);
    outer.horizontal(|ui| {
        ui.set_width(w);
        if footer(ui) {
            *closed = true;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chapter_names() {
        assert_eq!(
            label(Path::new("c004.1_Chapter 4 [Former Part].cbz"), None).2,
            "Chapter 4.1 · Former Part"
        );
        assert_eq!(label(Path::new("v02_c012.cbz"), None).0, "2");
        assert_eq!(missing(&BTreeSet::from([1, 3, 4, 8])), ["2", "5–7"]);
    }
    #[test]
    fn local_metadata() {
        let m=parse_xml("<ComicInfo><Writer>A &amp; B</Writer><Number>7</Number><Title>Home</Title></ComicInfo>").unwrap();
        assert_eq!(m.author, "A & B");
        assert_eq!(label(Path::new("test.cbz"), Some(&m)).2, "Chapter 7 · Home");
    }
}

impl Library {
    pub(super) fn chapter_label(&self, i: usize) -> String {
        let p = &self.paths[i];
        label(p, self.runtime.metadata.get(p)).2
    }
    #[cfg(test)]
    pub(super) fn last_folder(&self) -> Option<PathBuf> {
        self.runtime
            .data
            .last
            .iter()
            .chain(self.runtime.data.history.iter())
            .filter_map(|p| self.series_key(p))
            .find(|f| self.groups.contains_key(f) && !self.is_hidden(f))
    }
    pub(super) fn reading_folders(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for p in self
            .runtime
            .data
            .last
            .iter()
            .chain(self.runtime.data.history.iter())
        {
            if let Some(f) = self.series_key(p)
                && self.groups.contains_key(&f)
                && !self.is_hidden(&f)
                && self.book(&f).status == 1
                && seen.insert(f.clone())
            {
                out.push(f);
            }
        }
        let mut extra: Vec<_> = self
            .groups
            .keys()
            .filter(|f| !self.is_hidden(f) && self.book(f).status == 1 && !seen.contains(*f))
            .cloned()
            .collect();
        extra.sort_by(|a, b| nat_cmp(series_name(a), series_name(b)));
        out.extend(extra);
        out
    }
}
impl Lumo {
    pub(super) fn set_thumbnail(&mut self, path: PathBuf, n: usize) {
        self.desktop
            .comics
            .runtime
            .data
            .chapters
            .entry(path)
            .or_default()
            .thumb = n;
        self.reset_covers();
    }
    pub(super) fn finish_chapter(&mut self) {
        if let Some(p) = self.doc().map(|d| d.path.clone()) {
            self.desktop
                .comics
                .runtime
                .data
                .chapters
                .entry(p)
                .or_default()
                .read = true;
        }
    }
}

#[test]
fn saved_reader_state_round_trip() {
    let mut lib = Library::default();
    let path = PathBuf::from("Series/c002.cbz");
    let m = lib.runtime.data.chapters.entry(path.clone()).or_default();
    m.page = 7;
    m.offset = 0.625;
    m.bookmark = true;
    m.thumb = 3;
    lib.runtime
        .data
        .series
        .entry("Series".into())
        .or_default()
        .status = 3;
    let mut other = Library::default();
    other.parse(&lib.serialize());
    let saved = &other.runtime.data.chapters[&path];
    assert_eq!(
        (saved.page, saved.offset, saved.bookmark, saved.thumb),
        (7, 0.625, true, 3)
    );
    assert_eq!(other.book(Path::new("Series")).status, 3);
}

#[test]
fn completed_continuous_chapter_advances() {
    let mut lib = Library::default();
    for n in ["c1", "c2.1"] {
        lib.index(format!("Book/{n}.cbz").into());
    }
    let p = lib.paths[0].clone();
    lib.runtime.data.chapters.insert(
        p.clone(),
        Mark {
            count: 45,
            page: 44,
            ..Default::default()
        },
    );
    lib.repair_progress();
    assert!(lib.mark(0).read);
    assert_eq!(lib.suggested(&[0, 1], Some(&p)), 1);
    lib.runtime
        .data
        .chapters
        .entry(lib.paths[1].clone())
        .or_default()
        .read = true;
    assert_eq!(lib.suggested(&[0, 1], Some(&p)), 0);
}

#[test]
fn series_progress_weights_pages() {
    let mut lib = Library::default();
    for (file, count, page, read) in [("a.cbz", 45, 44, true), ("b.cbz", 15, 0, false)] {
        let p = PathBuf::from(file);
        lib.index(p.clone());
        lib.runtime.data.chapters.insert(
            p,
            Mark {
                read,
                count,
                page,
                ..Default::default()
            },
        );
    }
    assert_eq!(lib.series_pages(&[0, 1]), Some((46, 60)));
    lib.index("c.cbz".into());
    assert_eq!(lib.series_pages(&[0, 1, 2]), None);
}

#[test]
fn tags_type_rating_and_collections_persist() {
    let mut lib = Library::default();
    let folder = PathBuf::from("Manga/Solo");
    lib.index(folder.join("01.cbz"));
    let book = lib.runtime.data.series.entry(folder.clone()).or_default();
    book.media_type = 1; // Manhwa
    book.rating = 1; // Suggestive
    book.tags = "Action, Fantasy".into();

    assert!(lib.create_collection("Colorized manga only", Some(&folder)));
    assert!(lib.create_collection("Empty shelf", None));
    assert!(!lib.create_collection("   ", None));
    assert_eq!(
        lib.all_collections(),
        BTreeSet::from(["Colorized manga only".into(), "Empty shelf".into()])
    );
    assert_eq!(lib.collection_count("Colorized manga only"), 1);
    assert_eq!(lib.collection_count("Empty shelf"), 0);

    let mut restored = Library::default();
    restored.parse(&lib.serialize());
    restored.index(folder.join("01.cbz"));
    let saved = restored.book(&folder);
    assert_eq!(saved.media_type, 1);
    assert_eq!(saved.rating, 1);
    assert_eq!(saved.tags, "Action, Fantasy");
    assert_eq!(
        restored.series_collections(&folder),
        vec!["Colorized manga only"]
    );
    assert!(restored.all_collections().contains("Empty shelf"));

    restored.list = "Colorized manga only".into();
    restored.delete_collection("Colorized manga only");
    assert!(restored.series_collections(&folder).is_empty());
    assert!(restored.list.is_empty());
}

#[test]
fn advanced_filter_include_exclude_and_chapter_range() {
    let mut book = Book {
        tags: "Action, Comedy".into(),
        media_type: 1, // Manhwa
        rating: 0,     // Safe
        ..Default::default()
    };
    let mut f = AdvancedFilter::default();
    assert_eq!(f.active_count(), 0);
    assert!(f.matches(&book, 12));

    f.type_state[1] = 1; // Include Manhwa
    assert!(f.matches(&book, 12));
    book.media_type = 0; // Manga
    assert!(!f.matches(&book, 12));
    book.media_type = 1;

    f.rating_state[0] = -1; // Exclude Safe
    assert!(!f.matches(&book, 12));
    f.rating_state[0] = 0;

    f.tag_state.insert("action".into(), 1); // Include Action (case-insensitive)
    assert!(f.matches(&book, 12));
    f.tag_state.insert("Comedy".into(), -1); // Exclude Comedy
    assert!(!f.matches(&book, 12));
    f.tag_state.remove("Comedy");

    f.min_chapters = "10".into();
    f.max_chapters = "20".into();
    assert!(f.matches(&book, 12));
    assert!(!f.matches(&book, 5));
    assert!(!f.matches(&book, 25));

    f.clear();
    assert_eq!(f.active_count(), 0);
    assert!(f.matches(&book, 5));
}

#[test]
fn series_status_auto_completes_and_reopens_on_new_chapter() {
    let mut lib = Library::default();
    lib.index("Manga/Test/01.cbz".into());
    lib.index("Manga/Test/02.cbz".into());
    let folder = PathBuf::from("Manga/Test");
    lib.record_arrivals();

    // Start as Reading
    lib.runtime
        .data
        .series
        .entry(folder.clone())
        .or_default()
        .status = 1;
    lib.runtime.data.chapters.insert(
        PathBuf::from("Manga/Test/01.cbz"),
        Mark {
            page: 9,
            count: 10,
            read: true,
            ..Mark::default()
        },
    );
    lib.sync_series_status(&folder);
    assert_eq!(lib.book(&folder).status, 1);

    // Completing the last chapter moves Reading -> Completed
    lib.runtime.data.chapters.insert(
        PathBuf::from("Manga/Test/02.cbz"),
        Mark {
            page: 14,
            count: 15,
            read: false,
            ..Mark::default()
        },
    );
    lib.repair_progress();
    assert_eq!(lib.book(&folder).status, 2);

    // Marking a chapter unread moves Completed -> Reading
    lib.runtime
        .data
        .chapters
        .get_mut(Path::new("Manga/Test/02.cbz"))
        .unwrap()
        .read = false;
    lib.sync_series_status(&folder);
    assert_eq!(lib.book(&folder).status, 1);

    // Re-complete, then discover a new chapter -> moves Completed -> Reading
    lib.runtime
        .data
        .chapters
        .get_mut(Path::new("Manga/Test/02.cbz"))
        .unwrap()
        .read = true;
    lib.sync_series_status(&folder);
    assert_eq!(lib.book(&folder).status, 2);
    lib.index("Manga/Test/03.cbz".into());
    assert!(lib.record_arrivals());
    assert_eq!(lib.book(&folder).status, 1);

    // Manual On hold (3) is preserved even if all chapters are read
    lib.runtime.data.chapters.insert(
        PathBuf::from("Manga/Test/03.cbz"),
        Mark {
            read: true,
            ..Mark::default()
        },
    );
    lib.runtime.data.series.get_mut(&folder).unwrap().status = 3;
    lib.sync_series_status(&folder);
    assert_eq!(lib.book(&folder).status, 3);
}

#[test]
fn title_word_suggestions_rank_prefixes_and_dedup() {
    let titles = vec![
        "Yotaka-kun Chi no Rokushimai".into(),
        "Saijaku Maou no Shinimodori Saiseitan".into(),
        "Another Shinobi Saga".into(),
    ];
    let res = title_word_suggestions(&titles, "shin");
    assert_eq!(res, vec!["Shinobi", "Shinimodori"]);
    assert!(title_word_suggestions(&titles, "   ").is_empty());
    // Exact match word itself is omitted
    assert!(!title_word_suggestions(&titles, "maou").contains(&"Maou".into()));
}

#[test]
fn oneshot_folder_mode_and_reading_carousel() {
    let mut lib = Library::default();
    let root = PathBuf::from("Manga/Oneshots");
    lib.folders.insert(root.clone());
    let a = root.join("Story One.cbz");
    let b = root.join("Story Two.cbz");
    lib.index(a.clone());
    lib.index(b.clone());
    assert_eq!(lib.groups.len(), 1);
    assert!(lib.groups.contains_key(&root));
    assert_eq!(lib.can_split_oneshot(&root), Some(root.clone()));

    lib.set_oneshot_mode(root.clone(), true);
    assert_eq!(lib.groups.len(), 2);
    assert!(lib.groups.contains_key(&a));
    assert!(lib.groups.contains_key(&b));
    assert_eq!(series_name(&a), "Story One");
    assert_eq!(lib.book(&a).media_type, 3);
    assert_eq!(lib.can_split_oneshot(&a), None);

    // Persistence round-trip
    let saved = lib.serialize();
    let mut reloaded = Library::default();
    reloaded.parse(&saved);
    assert!(reloaded.is_oneshot_root(&root));
    reloaded.index(a.clone());
    reloaded.index(b.clone());
    assert_eq!(reloaded.groups.len(), 2);

    // Reading carousel includes only Reading-status visible entries, ordered by history
    reloaded
        .runtime
        .data
        .series
        .entry(a.clone())
        .or_default()
        .status = 1;
    reloaded
        .runtime
        .data
        .series
        .entry(b.clone())
        .or_default()
        .status = 1;
    reloaded.runtime.data.history = vec![b.clone(), a.clone()];
    assert_eq!(reloaded.reading_folders(), vec![b.clone(), a.clone()]);

    reloaded.hidden.insert(b.clone());
    assert_eq!(reloaded.reading_folders(), vec![a.clone()]);

    reloaded
        .runtime
        .data
        .series
        .entry(a.clone())
        .or_default()
        .status = 2;
    assert!(reloaded.reading_folders().is_empty());

    // Switching back merges again
    reloaded.set_oneshot_mode(root.clone(), false);
    assert_eq!(reloaded.groups.len(), 1);
    assert!(reloaded.groups.contains_key(&root));
}
