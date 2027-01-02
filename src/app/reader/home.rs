use super::*;
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Home {
    pub(super) activity: BTreeMap<PathBuf, Arrival>,
    batch: u64,
    list_view: bool,
    size: u16,
    sort: usize,
    disabled: [bool; 4],
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Arrival {
    added: u64,
    updated: u64,
    pub(super) new_count: usize,
    chapters: BTreeSet<PathBuf>,
}

impl Library {
    // Record one complete discovery batch. Reopening the same library is a no-op.
    pub(super) fn record_arrivals(&mut self) -> bool {
        let home = &mut self.runtime.data.home;
        let batch = home.batch + 1;
        let mut changed = false;
        for (folder, ids) in &self.groups {
            let a = home.activity.entry(folder.clone()).or_default();
            let before = a.chapters.len();
            for &i in ids {
                if let Ok(path) = self.paths[i].strip_prefix(folder) {
                    if !a.chapters.contains(path) {
                        a.chapters.insert(path.to_owned());
                    }
                }
            }
            let delta = a.chapters.len() - before;
            if delta == 0 {
                continue;
            }
            changed = true;
            if before == 0 {
                a.added = batch;
            } else {
                a.new_count += delta;
                a.updated = batch;
                if let Some(book) = self.runtime.data.series.get_mut(folder)
                    && book.status == 2
                {
                    book.status = 1;
                }
            }
        }
        if changed {
            home.batch = batch;
        }
        changed
    }
}

fn heading(ui: &mut Ui, title: &str, n: usize) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(title)
                .family(desktop::heading_font())
                .size(17.),
        );
        if n > 0 {
            ui.weak(n.to_string());
        }
    });
    ui.add_space(3.);
}
fn names(raw: &str) -> impl Iterator<Item = &str> {
    raw.split(',').map(str::trim).filter(|s| !s.is_empty())
}
struct Tile {
    label: String,
    caption: String,
    ids: Vec<usize>,
    folder: Option<PathBuf>,
    progress: Option<(usize, usize)>,
}

impl Lumo {
    pub(in crate::app) fn home_sort(&mut self, ui: &mut Ui) {
        let labels = [
            "Title A–Z",
            "Title Z–A",
            "Recently added",
            "Last updated",
            "Most chapters",
        ];
        let home = &mut self.desktop.comics.runtime.data.home;
        home.sort = home.sort.min(labels.len() - 1);
        let btn = dropdown_button(ui, labels[home.sort], 138., 28., false, None);
        let mut picked = None;
        egui::Popup::from_toggle_button_response(&btn)
            .width(164.)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
            .show(|ui| {
                popup_frame(ui, 152., |ui, w| {
                    for (i, &label) in labels.iter().enumerate() {
                        if popup_select_row(ui, label, home.sort == i, w).clicked() {
                            picked = Some(i);
                        }
                    }
                });
            });
        if let Some(i) = picked {
            self.desktop.comics.runtime.data.home.sort = i;
            self.save_library();
        }
    }
    fn home_cover(&mut self, ui: &Ui, id: usize, r: Rect) -> Rect {
        if !ui.is_rect_visible(r) {
            return r;
        }
        let p = ui.painter();
        p.rect_filled(r, 5., ui.visuals().extreme_bg_color);
        if let Some(Ok(t)) = self.preview(ui.ctx(), (usize::MAX, id), false) {
            let dst = Rect::from_center_size(
                r.center(),
                fit_size(t.size_vec2(), r.width(), r.height(), 2),
            );
            p.add(
                egui::epaint::RectShape::filled(dst, 4., Color32::WHITE)
                    .with_texture(t.id(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.))),
            );
            dst
        } else {
            desktop::glyph(
                ui,
                r.center(),
                Icon::Book,
                18.,
                ui.visuals().weak_text_color(),
            );
            r
        }
    }
    fn home_strip(&mut self, ui: &mut Ui, title: &str, tiles: Vec<Tile>) {
        if tiles.is_empty() {
            return;
        }
        let view_w = ui.available_width();
        let card_w = 224.;
        let gap = 10.;
        let total_w = tiles.len() as f32 * card_w + (tiles.len().saturating_sub(1)) as f32 * gap;
        let max_scroll = (total_w - view_w).max(0.);
        let scroll_id = egui::Id::unique(("strip-scroll", title));
        let mut cur_x = ui
            .ctx()
            .data(|d| d.get_temp::<f32>(scroll_id))
            .unwrap_or(0.)
            .clamp(0., max_scroll);
        let mut apply_x = None;
        let step = ((view_w / (card_w + gap)).floor().max(1.) * (card_w + gap)).max(card_w + gap);

        ui.horizontal(|ui| {
            heading(ui, title, tiles.len());
            if max_scroll > 1. {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    let next_en = cur_x + 1. < max_scroll;
                    let prev_en = cur_x > 1.;
                    if ui
                        .add_enabled(
                            next_en,
                            egui::Button::new(RichText::new("›").size(15.))
                                .min_size(Vec2::splat(24.))
                                .corner_radius(6.),
                        )
                        .on_hover_text("Scroll right")
                        .clicked()
                    {
                        cur_x = (cur_x + step).min(max_scroll);
                        apply_x = Some(cur_x);
                    }
                    if ui
                        .add_enabled(
                            prev_en,
                            egui::Button::new(RichText::new("‹").size(15.))
                                .min_size(Vec2::splat(24.))
                                .corner_radius(6.),
                        )
                        .on_hover_text("Scroll left")
                        .clicked()
                    {
                        cur_x = (cur_x - step).max(0.);
                        apply_x = Some(cur_x);
                    }
                });
            }
        });
        let mut area = egui::ScrollArea::horizontal()
            .id_salt(title)
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
        if let Some(x) = apply_x {
            area = area.horizontal_scroll_offset(x);
        }
        let accent = desktop::accent(ui);
        let out = area.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for tile in tiles {
                    let (r, res) = ui.allocate_exact_size(Vec2::new(card_w, 88.), Sense::click());
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let hover = res.hovered();
                    ui.painter().rect_filled(
                        r,
                        8.,
                        if hover {
                            ui.visuals().widgets.hovered.weak_bg_fill
                        } else {
                            ui.visuals().widgets.inactive.weak_bg_fill
                        },
                    );
                    ui.painter().rect_stroke(
                        r,
                        8.,
                        if hover {
                            egui::Stroke::new(1., accent)
                        } else {
                            ui.visuals().window_stroke
                        },
                        egui::StrokeKind::Inside,
                    );
                    let mut front_dst = None;
                    for (j, &id) in tile.ids.iter().enumerate().rev() {
                        let dst = self.home_cover(
                            ui,
                            id,
                            Rect::from_min_size(
                                r.min + Vec2::new(8. + j as f32 * 6., 8.),
                                Vec2::new(50., 72.),
                            ),
                        );
                        if j == 0 {
                            front_dst = Some(dst);
                        }
                    }
                    if let Some(dst) = front_dst {
                        draw_card_progress(ui.painter(), dst, tile.progress, accent);
                    }
                    let x = if tile.folder.is_some() { 68. } else { 79. };
                    let mut job = egui::text::LayoutJob::simple(
                        tile.label.clone(),
                        egui::FontId::new(14., desktop::heading_font()),
                        ui.visuals().text_color(),
                        r.width() - x - 9.,
                    );
                    job.wrap.max_rows = 2;
                    ui.painter().galley(
                        r.min + Vec2::new(x, 14.),
                        ui.painter().layout_job(job),
                        ui.visuals().text_color(),
                    );
                    ui.painter().text(
                        r.min + Vec2::new(x, 57.),
                        Align2::LEFT_TOP,
                        &tile.caption,
                        egui::FontId::proportional(12.),
                        if title == "Updated series" {
                            accent
                        } else {
                            ui.visuals().weak_text_color()
                        },
                    );
                    if res.on_hover_text(&tile.label).clicked() {
                        if let Some(folder) = tile.folder {
                            self.desktop.comics.selected = Some(folder);
                        } else {
                            self.desktop.comics.tag.clear();
                            self.desktop.comics.list = tile.label;
                        }
                    }
                }
            });
        });
        let saved_x = apply_x
            .unwrap_or_else(|| out.state.clamped_offset().x)
            .clamp(0., max_scroll);
        ui.ctx().data_mut(|d| d.insert_temp(scroll_id, saved_x));
        ui.add_space(13.);
    }

    pub(super) fn homepage(&mut self, ui: &mut Ui) {
        let pane_rect = ui.available_rect_before_wrap();
        let query = self.desktop.shelf_query.trim().to_lowercase();
        let lib = &self.desktop.comics;
        let main = lib.list.is_empty()
            && !self.desktop.starred_only
            && self.desktop.shelf_status == 0
            && query.is_empty();
        let hidden_view = lib.show_hidden && self.desktop.shelf_status == 7;
        let title = if !query.is_empty() {
            "Search results"
        } else if !lib.list.is_empty() {
            &lib.list
        } else if self.desktop.starred_only {
            "Favorites"
        } else if hidden_view {
            "Hidden"
        } else if self.desktop.shelf_status > 0 {
            series::STATUS[self.desktop.shelf_status]
        } else {
            "Library"
        }
        .to_owned();
        let mut entries = Vec::new();
        let mut tags = BTreeSet::new();
        let mut collections: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let source = if !query.is_empty() {
            lib.searchable_series()
        } else {
            lib.filtered_series(hidden_view)
        };
        for folder in source {
            let book = lib.book(&folder);
            let ids = &lib.groups[&folder];
            if !hidden_view && !lib.is_hidden(&folder) {
                for list in names(&book.lists) {
                    collections.entry(list.into()).or_default().push(ids[0]);
                }
            }
            if !lib.is_hidden(&folder) || lib.show_hidden {
                tags.extend(names(&book.tags).map(String::from));
            }
            if (!lib.list.is_empty() && !names(&book.lists).any(|v| v == lib.list))
                || (self.desktop.starred_only && !lib.stars.contains(&folder))
                || (!hidden_view
                    && self.desktop.shelf_status != 0
                    && book.status != self.desktop.shelf_status)
            {
                continue;
            }
            if !query.is_empty()
                && !book.tags.to_lowercase().contains(&query)
                && !book.lists.to_lowercase().contains(&query)
                && !ids.iter().any(|&i| {
                    lib.paths[i]
                        .to_string_lossy()
                        .to_lowercase()
                        .contains(&query)
                })
            {
                continue;
            }
            entries.push(folder);
        }
        let home = &lib.runtime.data.home;
        match home.sort {
            1 => entries.reverse(),
            2 => entries
                .sort_by_key(|p| std::cmp::Reverse(home.activity.get(p).map_or(0, |a| a.added))),
            3 => entries.sort_by_key(|p| {
                std::cmp::Reverse(home.activity.get(p).map_or(0, |a| a.updated.max(a.added)))
            }),
            4 => entries.sort_by_key(|p| std::cmp::Reverse(lib.groups[p].len())),
            _ => {}
        }
        let mut changed = false;
        let mut flip_hidden = false;
        let mut folder_toggle: Option<(PathBuf, bool)> = None;
        let folders_snapshot: Vec<_> = self.desktop.comics.folders.iter().cloned().collect();
        let hidden_snapshot = self.desktop.comics.hidden.clone();
        let show_hidden_now = self.desktop.comics.show_hidden;
        let active_collection =
            (!self.desktop.comics.list.is_empty()).then(|| self.desktop.comics.list.clone());
        let collection_is_empty = active_collection
            .as_ref()
            .is_some_and(|name| self.desktop.comics.collection_count(name) == 0);
        egui::Frame::NONE
            .inner_margin(egui::Margin {
                left: 20,
                right: 20,
                top: 20,
                bottom: 0,
            })
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(&title)
                            .family(desktop::heading_font())
                            .size(20.),
                    );
                    if let Some(ref col_name) = active_collection
                        && !collection_is_empty
                    {
                        if ui
                            .button("+ Add series")
                            .on_hover_text("Add or remove series in this collection")
                            .clicked()
                        {
                            self.desktop.comics.runtime.adding_to_collection =
                                Some(col_name.clone());
                        }
                    }
                    let home = &mut self.desktop.comics.runtime.data.home;
                    if home.size == 0 {
                        home.size = 156;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        const CTRL_H: f32 = 30.;
                        let cust_btn = dropdown_button(
                            ui,
                            "Customize",
                            118.,
                            CTRL_H,
                            false,
                            Some(Icon::Sliders),
                        );
                        egui::Popup::from_toggle_button_response(&cust_btn)
                            .width(236.)
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                            .show(|ui| {
                                popup_frame(ui, 224., |ui, w| {
                                    ui.add_space(2.);
                                    ui.label(
                                        RichText::new("  Homepage sections")
                                            .size(11.5)
                                            .color(ui.visuals().weak_text_color())
                                            .strong(),
                                    );
                                    ui.add_space(2.);
                                    for (i, name) in [
                                        "Continue reading",
                                        "Recently added",
                                        "My collections",
                                        "Updated series",
                                    ]
                                    .iter()
                                    .enumerate()
                                    {
                                        let enabled = !home.disabled[i];
                                        if popup_row(ui, name, Some(enabled), None, w).clicked() {
                                            home.disabled[i] = enabled;
                                            changed = true;
                                        }
                                    }
                                    ui.add_space(2.);
                                    ui.separator();
                                    ui.add_space(2.);
                                    if popup_action_row(
                                        ui,
                                        Some(Icon::Undo),
                                        "Restore layout",
                                        w,
                                        false,
                                    )
                                    .clicked()
                                    {
                                        home.disabled = [false; 4];
                                        home.size = 156;
                                        home.list_view = false;
                                        changed = true;
                                    }
                                    ui.add_space(2.);
                                    ui.separator();
                                    ui.add_space(2.);
                                    let hidden_label = if show_hidden_now {
                                        "Hide hidden items"
                                    } else {
                                        "Show hidden items"
                                    };
                                    if popup_action_row(
                                        ui,
                                        Some(Icon::Focus),
                                        hidden_label,
                                        w,
                                        false,
                                    )
                                    .on_hover_text(
                                        "Reveal or conceal hidden series and folders for this session",
                                    )
                                    .clicked()
                                    {
                                        flip_hidden = true;
                                    }
                                    if show_hidden_now && !folders_snapshot.is_empty() {
                                        ui.add_space(4.);
                                        ui.label(
                                            RichText::new("  Folders")
                                                .size(11.5)
                                                .color(ui.visuals().weak_text_color())
                                                .strong(),
                                        );
                                        ui.add_space(2.);
                                        for root in &folders_snapshot {
                                            let concealed = hidden_snapshot.contains(root);
                                            let row_label = format!(
                                                "{} {}",
                                                if concealed { "Show" } else { "Hide" },
                                                series_name(root)
                                            );
                                            if popup_action_row(
                                                ui,
                                                Some(Icon::Focus),
                                                &row_label,
                                                w,
                                                false,
                                            )
                                            .on_hover_text(root.display().to_string())
                                            .clicked()
                                            {
                                                folder_toggle = Some((root.clone(), !concealed));
                                            }
                                        }
                                    }
                                });
                            });
                        egui::Frame::NONE
                            .fill(ui.visuals().faint_bg_color)
                            .stroke(ui.visuals().window_stroke)
                            .corner_radius(7.)
                            .inner_margin(egui::Margin::same(3))
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.x = 2.;
                                let seg_h = CTRL_H - 8.;
                                for (is_list, text) in [(true, "List"), (false, "Grid")] {
                                    let active = home.list_view == is_list;
                                    let w = if is_list { 60. } else { 62. };
                                    let (r, resp) =
                                        ui.allocate_exact_size(Vec2::new(w, seg_h), Sense::click());
                                    let v = ui.style().interact_selectable(&resp, active);
                                    if active || resp.hovered() {
                                        ui.painter().rect_filled(r, 5., v.weak_bg_fill);
                                    }
                                    let fg = if active {
                                        desktop::accent(ui)
                                    } else {
                                        ui.visuals().text_color()
                                    };
                                    let icon_c = r.left_center() + Vec2::new(14., 0.);
                                    if is_list {
                                        draw_list_icon(ui.painter(), icon_c, fg);
                                    } else {
                                        draw_grid_icon(ui.painter(), icon_c, fg);
                                    }
                                    ui.painter().text(
                                        r.left_center() + Vec2::new(26., 0.),
                                        Align2::LEFT_CENTER,
                                        text,
                                        egui::FontId::proportional(13.),
                                        fg,
                                    );
                                    if resp.clicked() {
                                        home.list_view = is_list;
                                        changed = true;
                                    }
                                }
                            });
                        if !home.list_view && ui.available_width() > 115. {
                            let accent = desktop::accent(ui);
                            ui.scope(|ui| {
                                ui.spacing_mut().slider_width = 96.;
                                ui.visuals_mut().selection.bg_fill = accent;
                                changed |= ui
                                    .add(
                                        egui::Slider::new(&mut home.size, 130..=220)
                                            .show_value(false)
                                            .trailing_fill(true),
                                    )
                                    .on_hover_text("Cover size")
                                    .changed();
                            });
                        }
                    });
                });
            });
        if changed {
            self.save_library();
        }
        if flip_hidden {
            self.toggle_show_hidden();
        }
        if let Some((root, concealed)) = folder_toggle {
            self.set_hidden(root, concealed);
        }
        if let Some(col_name) = active_collection
            && collection_is_empty
            && query.is_empty()
        {
            let mut delete_col = false;
            let rem = ui.available_rect_before_wrap();
            ui.allocate_rect(rem, Sense::hover());
            let card_w = (pane_rect.width() - 48.).clamp(280., 444.);
            let desc =
                "This collection is empty. Add series from your library to organize them here.";
            centered_empty_card(ui, "empty-collection-card", pane_rect, rem, card_w, |ui| {
                let (badge, _) = ui.allocate_exact_size(Vec2::splat(52.), Sense::hover());
                let accent = desktop::accent(ui);
                ui.painter()
                    .circle_filled(badge.center(), 26., accent.gamma_multiply(0.14));
                desktop::glyph(ui, badge.center(), Icon::Book, 24., accent);
                ui.add_space(10.);
                ui.label(
                    RichText::new(&col_name)
                        .family(desktop::heading_font())
                        .size(21.),
                );
                ui.add_space(4.);
                ui.weak(desc);
                ui.add_space(18.);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("+ Add series…")
                                .family(desktop::heading_font())
                                .color(accent_ink(accent)),
                        )
                        .fill(accent)
                        .min_size(Vec2::new(150., 34.))
                        .corner_radius(6.),
                    )
                    .clicked()
                {
                    self.desktop.comics.runtime.adding_to_collection = Some(col_name.clone());
                }
                ui.add_space(10.);
                let row_w = 248.;
                ui.allocate_ui_with_layout(
                    Vec2::new(row_w, 28.),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 8.;
                        if ui
                            .add_sized([116., 28.], egui::Button::new("Browse library"))
                            .clicked()
                        {
                            self.desktop.comics.list.clear();
                            self.desktop.shelf_status = 0;
                            self.desktop.starred_only = false;
                        }
                        if ui
                            .add_sized(
                                [124., 28.],
                                egui::Button::new(
                                    RichText::new("Delete collection")
                                        .color(Color32::from_rgb(245, 110, 110)),
                                ),
                            )
                            .clicked()
                        {
                            delete_col = true;
                        }
                    },
                );
            });
            if delete_col {
                self.desktop.comics.delete_collection(&col_name);
                self.save_library();
            }
            return;
        }
        {
            let lib = &self.desktop.comics;
            let selected = &lib.tag;
            let type_filter = lib.type_filter;
            let rating_filter = lib.rating_filter;
            let adv = &lib.runtime.advanced;
            if !selected.is_empty() {
                entries.retain(|p| names(&lib.book(p).tags).any(|v| v == selected));
            }
            if let Some(t) = type_filter {
                entries.retain(|p| lib.book(p).media_type.min(series::TYPES.len() - 1) == t);
            }
            if let Some(r) = rating_filter {
                entries.retain(|p| lib.book(p).rating.min(series::RATINGS.len() - 1) == r);
            }
            if adv.active_count() > 0 {
                entries.retain(|p| adv.matches(&lib.book(p), lib.groups[p].len()));
            }
        }
        if !query.is_empty() && entries.is_empty() {
            let rem = ui.available_rect_before_wrap();
            ui.allocate_rect(rem, Sense::hover());
            let q_trimmed = self.desktop.shelf_query.trim().to_owned();
            let desc = format!("No series or chapters matched \u{201c}{q_trimmed}\u{201d}.");
            let card_w = (pane_rect.width() - 48.).clamp(280., 420.);
            let mut reset_all = false;
            centered_empty_card(ui, "empty-search-card", pane_rect, rem, card_w, |ui| {
                let (badge, _) = ui.allocate_exact_size(Vec2::splat(52.), Sense::hover());
                let accent = desktop::accent(ui);
                ui.painter()
                    .circle_filled(badge.center(), 26., accent.gamma_multiply(0.14));
                draw_search_icon(ui.painter(), badge.center(), accent);
                ui.add_space(10.);
                ui.label(
                    RichText::new("No matching series")
                        .family(desktop::heading_font())
                        .size(20.),
                );
                ui.add_space(4.);
                ui.weak(desc);
                ui.add_space(18.);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Show all comics")
                                .family(desktop::heading_font())
                                .color(accent_ink(accent)),
                        )
                        .fill(accent)
                        .min_size(Vec2::new(146., 34.))
                        .corner_radius(6.),
                    )
                    .clicked()
                {
                    reset_all = true;
                }
            });
            if reset_all {
                self.desktop.starred_only = false;
                self.desktop.shelf_status = 0;
                self.desktop.comics.list.clear();
                self.desktop.comics.tag.clear();
                self.desktop.comics.type_filter = None;
                self.desktop.comics.rating_filter = None;
                self.desktop.comics.runtime.advanced.clear();
                self.desktop.shelf_query.clear();
            }
            return;
        }
        ui.add_space(9.);
        let disabled = self.desktop.comics.runtime.data.home.disabled;
        let key = (
            self.desktop.shelf_status,
            self.desktop.starred_only,
            self.desktop.comics.list.clone(),
            query.is_empty(),
        );
        {
            let scroll = &mut ui.spacing_mut().scroll;
            scroll.floating = true;
            scroll.floating_allocated_width = 0.;
            scroll.bar_outer_margin = 4.;
            scroll.bar_width = 6.;
            scroll.floating_width = 6.;
            scroll.dormant_background_opacity = 0.0;
            scroll.dormant_handle_opacity = 0.0;
        }
        egui::ScrollArea::vertical()
            .id_salt(("home", key))
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                egui::Frame::NONE
                    .inner_margin(egui::Margin {
                        left: 20,
                        right: 22,
                        top: 2,
                        bottom: 20,
                    })
                    .show(ui, |ui| {
                        if main {
                            if !disabled[0] {
                                let reading = self.desktop.comics.reading_folders();
                                if !reading.is_empty() {
                                    let n = reading.len();
                                    let idx = self.desktop.comics.runtime.carousel_idx.min(n - 1);
                                    self.desktop.comics.runtime.carousel_idx = idx;
                                    let folder = reading[idx].clone();
                                    let ids = self.desktop.comics.chapters(&folder);
                                    if !ids.is_empty() {
                                        heading(ui, "Continue reading", if n > 1 { n } else { 0 });
                                        self.desktop.comics.fetch_info(&ids, ui.ctx());
                                        self.hero(ui, &folder, &ids, true);
                                        ui.add_space(14.);
                                    }
                                }
                            }
                            for updated in [false, true] {
                                if updated && !disabled[2] {
                                    let cards = collections
                                        .iter()
                                        .map(|(name, ids)| Tile {
                                            label: name.clone(),
                                            caption: format!("{} series", ids.len()),
                                            ids: ids.iter().take(3).copied().collect(),
                                            folder: None,
                                            progress: None,
                                        })
                                        .collect();
                                    self.home_strip(ui, "My collections", cards);
                                }
                                if disabled[if updated { 3 } else { 1 }] {
                                    continue;
                                }
                                let lib = &self.desktop.comics;
                                let activity = &lib.runtime.data.home.activity;
                                let mut ordered: Vec<_> = entries
                                    .iter()
                                    .filter_map(|p| {
                                        let a = activity.get(p)?;
                                        if updated && a.new_count == 0 {
                                            return None;
                                        }
                                        Some((
                                            if updated { a.updated } else { a.added },
                                            p,
                                            a.new_count,
                                        ))
                                    })
                                    .collect();
                                ordered.sort_by_key(|v| std::cmp::Reverse(v.0));
                                let tiles = ordered
                                    .into_iter()
                                    .take(if updated { usize::MAX } else { 10 })
                                    .map(|(_, p, new)| {
                                        let ids = &lib.groups[p];
                                        let n = if updated { new } else { ids.len() };
                                        Tile {
                                            label: series_name(p).into(),
                                            caption: format!(
                                                "{n} {}chapter{}",
                                                if updated { "new " } else { "" },
                                                if n == 1 { "" } else { "s" }
                                            ),
                                            ids: vec![ids[0]],
                                            folder: Some(p.clone()),
                                            progress: lib.series_pages(ids),
                                        }
                                    })
                                    .collect();
                                self.home_strip(
                                    ui,
                                    if updated {
                                        "Updated series"
                                    } else {
                                        "Recently added"
                                    },
                                    tiles,
                                );
                            }
                        }
                        let lib = &self.desktop.comics;
                        let selected = lib.tag.clone();
                        let type_filter = lib.type_filter;
                        let rating_filter = lib.rating_filter;
                        ui.horizontal(|ui| {
                            heading(
                                ui,
                                if main { "All comics" } else { "Series" },
                                entries.len(),
                            );
                            if query.is_empty() {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let rating_text = rating_filter
                                            .and_then(|i| series::RATINGS.get(i).copied())
                                            .unwrap_or("All ratings");
                                        let rf_btn = dropdown_button(
                                            ui,
                                            rating_text,
                                            106.,
                                            28.,
                                            rating_filter.is_some(),
                                            None,
                                        );
                                        let mut next_rating = None;
                                        egui::Popup::from_toggle_button_response(&rf_btn)
                                            .width(148.)
                                            .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                                            .show(|ui| {
                                                popup_frame(ui, 136., |ui, w| {
                                                    if popup_select_row(
                                                        ui,
                                                        "All ratings",
                                                        rating_filter.is_none(),
                                                        w,
                                                    )
                                                    .clicked()
                                                    {
                                                        next_rating = Some(None);
                                                    }
                                                    for (i, name) in
                                                        series::RATINGS.iter().enumerate()
                                                    {
                                                        if popup_select_row(
                                                            ui,
                                                            name,
                                                            rating_filter == Some(i),
                                                            w,
                                                        )
                                                        .clicked()
                                                        {
                                                            next_rating = Some(Some(i));
                                                        }
                                                    }
                                                });
                                            });
                                        if let Some(v) = next_rating {
                                            self.desktop.comics.rating_filter = v;
                                        }

                                        let type_text = type_filter
                                            .and_then(|i| series::TYPES.get(i).copied())
                                            .unwrap_or("All types");
                                        let tf_btn = dropdown_button(
                                            ui,
                                            type_text,
                                            98.,
                                            28.,
                                            type_filter.is_some(),
                                            None,
                                        );
                                        let mut next_type = None;
                                        egui::Popup::from_toggle_button_response(&tf_btn)
                                            .width(140.)
                                            .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                                            .show(|ui| {
                                                popup_frame(ui, 128., |ui, w| {
                                                    if popup_select_row(
                                                        ui,
                                                        "All types",
                                                        type_filter.is_none(),
                                                        w,
                                                    )
                                                    .clicked()
                                                    {
                                                        next_type = Some(None);
                                                    }
                                                    for (i, name) in
                                                        series::TYPES.iter().enumerate()
                                                    {
                                                        if popup_select_row(
                                                            ui,
                                                            name,
                                                            type_filter == Some(i),
                                                            w,
                                                        )
                                                        .clicked()
                                                        {
                                                            next_type = Some(Some(i));
                                                        }
                                                    }
                                                });
                                            });
                                        if let Some(v) = next_type {
                                            self.desktop.comics.type_filter = v;
                                        }

                                        if !tags.is_empty() || !selected.is_empty() {
                                            let tag_label = if selected.is_empty() {
                                                "All tags"
                                            } else {
                                                &selected
                                            };
                                            let tg_btn = dropdown_button(
                                                ui,
                                                tag_label,
                                                100.,
                                                28.,
                                                !selected.is_empty(),
                                                None,
                                            );
                                            let mut next_tag = None;
                                            egui::Popup::from_toggle_button_response(&tg_btn)
                                                .width(168.)
                                                .close_behavior(
                                                    egui::PopupCloseBehavior::CloseOnClick,
                                                )
                                                .show(|ui| {
                                                    popup_frame(ui, 156., |ui, w| {
                                                        egui::ScrollArea::vertical()
                                                            .max_height(220.)
                                                            .show(ui, |ui| {
                                                                if popup_select_row(
                                                                    ui,
                                                                    "All tags",
                                                                    selected.is_empty(),
                                                                    w,
                                                                )
                                                                .clicked()
                                                                {
                                                                    next_tag = Some(String::new());
                                                                }
                                                                for name in tags {
                                                                    if popup_select_row(
                                                                        ui,
                                                                        &name,
                                                                        selected == name,
                                                                        w,
                                                                    )
                                                                    .clicked()
                                                                    {
                                                                        next_tag = Some(name);
                                                                    }
                                                                }
                                                            });
                                                    });
                                                });
                                            if let Some(t) = next_tag {
                                                self.desktop.comics.tag = t;
                                            }
                                        }
                                    },
                                );
                            }
                        });
                        ui.add_space(6.);
                        if entries.is_empty() {
                            let rem = ui.available_rect_before_wrap();
                            let card_w = (rem.width() - 24.).clamp(260., 380.);
                            let mut reset_all = false;
                            centered_empty_card(ui, "empty-filter-card", rem, rem, card_w, |ui| {
                                ui.label(
                                    RichText::new("No matching series")
                                        .family(desktop::heading_font())
                                        .size(18.),
                                );
                                ui.add_space(4.);
                                ui.weak("No series match the current view or filters.");
                                ui.add_space(14.);
                                if ui
                                    .add_sized([132., 30.], egui::Button::new("Show all comics"))
                                    .clicked()
                                {
                                    reset_all = true;
                                }
                            });
                            if reset_all {
                                self.desktop.starred_only = false;
                                self.desktop.shelf_status = 0;
                                self.desktop.comics.list.clear();
                                self.desktop.comics.tag.clear();
                                self.desktop.comics.type_filter = None;
                                self.desktop.comics.rating_filter = None;
                                self.desktop.comics.runtime.advanced.clear();
                                self.desktop.shelf_query.clear();
                            }
                            return;
                        }
                        let home = &self.desktop.comics.runtime.data.home;
                        let list = home.list_view;
                        let width = ui.available_width();
                        let cols = if list {
                            1
                        } else {
                            ((width + 12.) / (home.size.clamp(130, 220) as f32 + 12.))
                                .floor()
                                .max(1.) as usize
                        };
                        let w = if list {
                            width
                        } else {
                            ((width + 12.) / cols as f32 - 12.).min(home.size as f32 * 1.2)
                        };
                        let h = if list { 84. } else { w * 1.22 + 62. };
                        let rows = entries.len().div_ceil(cols);
                        let (area, _) = ui.allocate_exact_size(
                            Vec2::new(width, rows as f32 * (h + 12.)),
                            Sense::hover(),
                        );
                        let start = ((ui.clip_rect().top() - area.top()) / (h + 12.)) as usize;
                        let end = (((ui.clip_rect().bottom() - area.top()) / (h + 12.)).ceil()
                            as usize)
                            .min(rows);
                        for row in start..end {
                            for (col, p) in entries.iter().skip(row * cols).take(cols).enumerate() {
                                let r = Rect::from_min_size(
                                    area.min
                                        + Vec2::new(col as f32 * (w + 12.), row as f32 * (h + 12.)),
                                    Vec2::new(w, h),
                                );
                                self.home_card(ui, p, r, list);
                            }
                        }
                    });
            });
    }

    fn home_card(&mut self, ui: &mut Ui, p: &Path, r: Rect, list: bool) {
        let lib = &self.desktop.comics;
        let Some(ids) = lib.groups.get(p) else { return };
        let id = ids[0];
        let count = ids.len();
        let marked = lib.stars.contains(p);
        let is_hidden = lib.is_hidden(p);
        let stats = lib.series_pages(ids);
        let book = lib.book(p);
        let base = ui.scope_id().with(p);
        let y = if list { r.center().y } else { r.bottom() - 18. };
        let dots = Rect::from_center_size(Pos2::new(r.right() - 18., y), Vec2::splat(26.));
        let star = dots.translate(Vec2::new(-28., 0.));
        let hit = ui.interact(r, base, Sense::click());
        let fav = ui
            .interact(star, base.with("fav"), Sense::click())
            .on_hover_text(if marked {
                "Remove favorite"
            } else {
                "Favorite series"
            });
        let menu = ui
            .interact(dots, base.with("more"), Sense::click())
            .on_hover_text("Series options");
        let hover = ui.rect_contains_pointer(r);
        let paint = ui.painter();
        let accent = desktop::accent(ui);
        paint.rect_filled(
            r,
            8.,
            if hover {
                ui.visuals().widgets.hovered.weak_bg_fill
            } else {
                ui.visuals().widgets.inactive.weak_bg_fill
            },
        );
        if hover {
            paint.rect_stroke(
                r,
                8.,
                egui::Stroke::new(1.5, accent),
                egui::StrokeKind::Inside,
            );
        }
        let cover = if list {
            Rect::from_min_size(r.min + Vec2::splat(7.), Vec2::new(52., 70.))
        } else {
            Rect::from_min_max(r.min + Vec2::splat(5.), r.max - Vec2::new(5., 58.))
        };
        let cover_dst = self.home_cover(ui, id, cover);
        draw_card_progress(paint, cover_dst, stats, accent);
        if is_hidden && !list {
            let pill = Rect::from_min_size(cover.min + Vec2::splat(6.), Vec2::new(48., 19.));
            paint.rect_filled(pill, 4., Color32::from_black_alpha(190));
            paint.text(
                pill.center(),
                Align2::CENTER_CENTER,
                "Hidden",
                egui::FontId::proportional(10.5),
                accent,
            );
        }
        let x = if list {
            cover.right() + 13.
        } else {
            r.left() + 9.
        };
        let right = if list {
            star.left() - 8.
        } else {
            r.right() - 8.
        };
        let title = series_name(p);
        let text = paint.with_clip_rect(ui.clip_rect().intersect(Rect::from_min_max(
            Pos2::new(x, r.top()),
            Pos2::new(right, r.bottom()),
        )));
        text.text(
            Pos2::new(
                x,
                if list {
                    r.top() + 10.
                } else {
                    cover.bottom() + 6.
                },
            ),
            Align2::LEFT_TOP,
            title,
            egui::FontId::new(if list { 15. } else { 13. }, desktop::heading_font()),
            ui.visuals().text_color(),
        );
        let mut desc = format!(
            "{count} {}",
            if count == 1 { "chapter" } else { "chapters" }
        );
        if list {
            if let Some((read, total)) = stats {
                desc.push_str(&format!("   ·   {read}/{total} pages"));
            }
            text.text(
                Pos2::new(x, r.top() + 55.),
                Align2::LEFT_TOP,
                if is_hidden {
                    format!(
                        "Hidden   ·   {}   {}",
                        series::STATUS[book.status.min(5)],
                        book.tags
                    )
                } else {
                    format!("{}   {}", series::STATUS[book.status.min(5)], book.tags)
                },
                egui::FontId::proportional(12.),
                accent,
            );
        }
        text.with_clip_rect(text.clip_rect().intersect(Rect::from_min_max(
            r.min,
            Pos2::new(star.left(), r.bottom()),
        )))
        .text(
            Pos2::new(x, y),
            Align2::LEFT_CENTER,
            desc,
            egui::FontId::proportional(12.),
            ui.visuals().weak_text_color(),
        );
        if hit.on_hover_text(title).clicked() {
            self.desktop.comics.selected = Some(p.to_owned());
            self.desktop.shelf_query.clear();
        }
        for (rect, over) in [(star, fav.hovered()), (dots, menu.hovered())] {
            if over {
                paint.rect_filled(rect, 5., accent.gamma_multiply(0.18));
            }
        }
        desktop::glyph(
            ui,
            star.center(),
            Icon::Star,
            15.,
            if marked {
                accent
            } else {
                ui.visuals().text_color()
            },
        );
        if fav.clicked() {
            let lib = &mut self.desktop.comics;
            if !lib.stars.remove(p) {
                lib.stars.insert(p.to_owned());
                if !lib.folders.iter().any(|f| p.starts_with(f)) {
                    for i in lib.chapters(p) {
                        lib.files.insert(lib.paths[i].clone());
                    }
                }
            }
            self.save_library();
        }
        for dx in [-5., 0., 5.] {
            paint.circle_filled(
                dots.center() + Vec2::new(dx, 0.),
                1.35,
                ui.visuals().text_color(),
            );
        }
        egui::Popup::menu(&menu).width(204.).show(|ui| {
            popup_frame(ui, 192., |ui, w| {
                if popup_action_row(ui, Some(Icon::Sliders), "Edit tags…", w, false).clicked() {
                    self.desktop.comics.runtime.editing_tags = Some(p.to_owned());
                    self.desktop.comics.runtime.focus_input = true;
                    ui.close();
                }
                if popup_action_row(ui, Some(Icon::Book), "Collections…", w, false).clicked() {
                    self.desktop.comics.runtime.editing_collections = Some(p.to_owned());
                    self.desktop.comics.runtime.new_collection.clear();
                    self.desktop.comics.runtime.focus_input = true;
                    ui.close();
                }
                ui.add_space(2.);
                ui.separator();
                ui.add_space(2.);
                self.hidden_menu(ui, p, w);
                ui.add_space(2.);
                ui.separator();
                ui.add_space(2.);
                if popup_action_row(ui, Some(Icon::Close), "Remove from library", w, true)
                    .on_hover_text("Keeps files on disk")
                    .clicked()
                {
                    self.desktop.comics.remove_series(p);
                    self.save_library();
                    ui.close();
                }
            });
        });
    }
}

fn centered_empty_card(
    ui: &mut Ui,
    salt: &str,
    center_in: Rect,
    bounds: Rect,
    card_w: f32,
    body: impl FnOnce(&mut Ui),
) {
    let id = egui::Id::unique(salt);
    let prev_h = ui.ctx().data(|d| d.get_temp::<f32>(id)).unwrap_or(210.);
    let min_top = bounds.top() + 12.;
    let max_top = (bounds.bottom() - prev_h - 12.).max(min_top);
    let top = (center_in.center().y - prev_h * 0.5).clamp(min_top, max_top);
    let slot = Rect::from_min_size(
        Pos2::new(center_in.center().x - card_w * 0.5, top),
        Vec2::new(card_w, (bounds.bottom() - top).max(80.)),
    );
    let inner = ui
        .scope_builder(egui::UiBuilder::new().max_rect(slot), |ui| {
            egui::Frame::NONE
                .fill(ui.visuals().widgets.inactive.weak_bg_fill)
                .stroke(ui.visuals().window_stroke)
                .corner_radius(12.)
                .inner_margin(egui::Margin::same(32))
                .show(ui, |ui| {
                    ui.set_width((card_w - 64.).max(120.));
                    ui.vertical_centered(body);
                })
                .response
                .rect
                .height()
        })
        .inner;
    if (inner - prev_h).abs() > 0.5 {
        ui.ctx().data_mut(|d| d.insert_temp(id, inner));
        ui.ctx().request_repaint();
    }
}

#[test]
fn arrivals_persist_and_skip_unchanged_rescans() {
    let mut lib = Library::default();
    for file in ["A/1.cbz", "A/2.cbz"] {
        lib.index(file.into());
    }
    assert!(lib.record_arrivals());
    assert!(!lib.record_arrivals());
    let mut restored = Library::default();
    restored.parse(&lib.serialize());
    for file in ["A/1.cbz", "A/2.cbz", "A/3.cbz", "B/1.cbz"] {
        restored.index(file.into());
    }
    assert!(restored.record_arrivals());
    let a = &restored.runtime.data.home.activity;
    assert_eq!(a[Path::new("A")].new_count, 1);
    assert_eq!(a[Path::new("B")].new_count, 0);
    assert!(a[Path::new("B")].added > a[Path::new("A")].added);
}

#[test]
fn layout_survives_library_reload() {
    let mut lib = Library::default();
    let h = &mut lib.runtime.data.home;
    h.disabled = [true, false, true, false];
    h.list_view = true;
    h.sort = 3;
    h.size = 178;
    let mut restored = Library::default();
    restored.parse(&lib.serialize());
    let saved = restored.runtime.data.home;
    assert_eq!(
        (saved.disabled, saved.list_view, saved.sort, saved.size),
        ([true, false, true, false], true, 3, 178)
    );
}
