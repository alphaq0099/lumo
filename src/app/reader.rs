use super::*;
use egui::Ui;

pub(super) const MODES: &[&str] = &["Continuous", "Single page", "Double page"];

fn spread(index: usize, cover: bool) -> usize {
    if index == 0 {
        return 0;
    }
    let first = cover as usize;
    first + (index - first) / 2 * 2
}
impl Lumo {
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
            if forward {
                self.next_doc()
            } else {
                self.prev_doc()
            }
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
                    let scale = (slot / size.x).min(bounds.height() / size.y);
                    let rect = Rect::from_center_size(center, size * scale);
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
    pub(super) fn menu_reader(&mut self, ui: &mut Ui) {
        Self::menu_button(ui, "Reader", |ui| {
            if desktop::item(
                ui,
                icons::Icon::Book,
                if self.desktop.reader {
                    "Exit Reader"
                } else {
                    "Enter Reader"
                },
                222.,
                false,
                false,
            )
            .clicked()
            {
                self.toggle_reader();
                ui.close();
            }
            ui.separator();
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
            if self.desktop.reader {
                ui.separator();
                style::option(
                    ui,
                    &mut self.desktop.pages,
                    "Show pages",
                    icons::Icon::Monitor,
                );
                style::option(
                    ui,
                    &mut self.desktop.settings,
                    "Reading settings",
                    icons::Icon::Monitor,
                );
                if desktop::item(ui, icons::Icon::Width, "Fit width", 222., false, false).clicked()
                {
                    self.desktop.width = 1.;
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
    pub(super) fn remember_page(&self) {
        if !self.prefs.resume || !self.desktop.reader {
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
        if !self.prefs.resume || !self.desktop.reader {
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
