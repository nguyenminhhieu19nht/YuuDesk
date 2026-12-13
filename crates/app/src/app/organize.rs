//! Deterministic Auto-Organizer and Deep Classifier orchestration (no AI).
//!
//! The pure geometry and classification live in `pecofence_core::{auto_organize, app_classifier}`;
//! this module reads the real Windows data (shortcut target/arguments/working dir, PE version
//! strings) through `pecofence_platform::appinfo`, files the items into the best fence, and
//! lays the fences out on an even grid. Both `Auto-Organize Everything` and the
//! `Auto-Sort Apps` action always take a `before-auto-organize` snapshot first, so a single
//! `Ctrl+Z` / `snapshot restore` puts everything back.

use super::*;
use pecofence_core::app_classifier::{ClassifyInput, best_fence, classify};
use pecofence_core::auto_organize::{FenceBox, OrganizeOptions, WorkDip, arrange_geometry};
use pecofence_ipc::Rect;
use pecofence_platform::shell;
use uuid::Uuid;

impl App {
    /// The widget/tool fences (note, clock, script; a smart fence) gathered by `arrange_widgets`.
    fn organize_widget_ids(&self) -> HashSet<FenceId> {
        self.state
            .fences()
            .iter()
            .filter(|f| f.tool.is_some() || f.smart.is_some())
            .map(|f| f.id)
            .collect()
    }

    /// The counts `fit_dimensions` needs: how many icons each fence shows (a widget and a
    /// folder portal show none).
    fn organize_item_counts(&self) -> Vec<(FenceId, usize)> {
        self.state
            .fences()
            .iter()
            .filter(|f| f.holds_items())
            .map(|f| (f.id, self.state.own_item_count(f)))
            .collect()
    }

    /// Builds a classifier input for one desktop entry from the real Windows layers.
    fn classify_entry(&self, entry: &shell::DesktopEntry) -> ClassifyInput {
        let mut input = ClassifyInput {
            file_name: entry.file_name.clone(),
            ext: pecofence_core::rules::ext_of(&entry.file_name),
            is_folder: entry.is_folder,
            ..Default::default()
        };
        if entry.is_folder {
            return input;
        }
        let lower = entry.file_name.to_lowercase();
        if lower.ends_with(".lnk") {
            if let Some((target, arguments, working_dir)) =
                pecofence_platform::appinfo::shortcut_targets(&entry.path)
            {
                input.target = Some(target.clone());
                input.arguments = arguments;
                input.working_dir = working_dir.clone();
                // Layers 2 and 3: the target's PE strings and its folder tree.
                let target_path = std::path::Path::new(&target);
                if target_path.is_file() {
                    let (company, product, description, original) =
                        pecofence_platform::appinfo::pe_version_strings(target_path);
                    input.company = company;
                    input.product = product;
                    input.description = description;
                    input.original_filename = original;
                    input.install_path = Some(
                        pecofence_platform::appinfo::install_dir_of(target_path)
                            .display()
                            .to_string(),
                    );
                }
            }
        } else if lower.ends_with(".url") {
            input.target = shell::url_shortcut_target(&entry.path);
        } else {
            // A plain program: read its PE version strings and install folder directly.
            if lower.ends_with(".exe") {
                let (company, product, description, original) =
                    pecofence_platform::appinfo::pe_version_strings(&entry.path);
                input.company = company;
                input.product = product;
                input.description = description;
                input.original_filename = original;
                input.install_path = Some(
                    pecofence_platform::appinfo::install_dir_of(&entry.path)
                        .display()
                        .to_string(),
                );
            }
        }
        input
    }

    /// `route_items`: file every desktop item outside the fences into the best matching fence
    /// by the deep classifier. Items the user filed by hand stay put, as do items whose best
    /// fence is the one they are already in. Returns how many moved.
    fn organize_route_items(&mut self) -> usize {
        let entries = shell::enumerate_desktop();
        let inbox = self.state.inbox_id();
        // Candidate fences and their titles, for the title matcher.
        let candidates: Vec<(FenceId, String)> = self
            .state
            .fences()
            .iter()
            .filter(|f| f.holds_items())
            .map(|f| (f.id, f.title.clone()))
            .collect();
        if candidates.is_empty() {
            return 0;
        }
        let mut by_fence: std::collections::HashMap<FenceId, Vec<ItemId>> =
            std::collections::HashMap::new();
        for entry in &entries {
            if entry.origin == shell::EntryOrigin::Namespace {
                continue;
            }
            let Some(id) = self.state.item_id_at_path(&entry.path.to_string_lossy()) else {
                continue;
            };
            // The fence it is in now (and whether the user put it there by hand).
            let current = self.state.fences().iter().find(|f| f.contains_item(id));
            if let Some(f) = current
                && f.items
                    .iter()
                    .any(|r| r.item_id == id && r.assigned_by == pecofence_core::AssignedBy::User)
            {
                continue;
            }
            let input = self.classify_entry(entry);
            let classification = classify(&input);
            let Some((to, _hits)) = best_fence(classification.category, candidates.clone()) else {
                continue;
            };
            if current.map(|f| f.id) == Some(to) || Some(to) == inbox {
                continue;
            }
            by_fence.entry(to).or_default().push(id);
        }
        let mut moved = 0;
        for (to, ids) in by_fence {
            if self.state.move_target_folder(to).is_some() {
                continue; // portals show a folder, never desktop membership
            }
            moved += self.state.move_items(&ids, to);
        }
        if moved > 0 {
            self.refresh_all();
        }
        moved
    }

    /// `sort_contents`: order each app fence's icons (folders first, then by the sort mode it
    /// already has; a fence set to manual gets name order so a fresh sort is visible).
    fn organize_sort_contents(&mut self) {
        let ids: Vec<FenceId> = self
            .state
            .fences()
            .iter()
            .filter(|f| f.holds_items() && f.tool.is_none() && f.smart.is_none())
            .map(|f| f.id)
            .collect();
        for id in ids {
            let sort = self
                .state
                .fence(id)
                .map(|f| f.view.sort)
                .unwrap_or(pecofence_core::SortMode::Manual);
            let sort = if sort == pecofence_core::SortMode::Manual {
                pecofence_core::SortMode::Name
            } else {
                sort
            };
            self.state.set_sort(id, sort);
            if self.state.fence(id).is_none_or(|f| !f.view.folders_first) {
                self.state.set_folders_first(id, true);
            }
            self.refresh_fence(id);
        }
        self.schedule_save();
    }

    /// `fit_dimensions` + `align_grid` + `arrange_widgets`: recompute the boxes of every fence on
    /// one monitor and apply them. Fences stay on their monitor; the inbox (when arranged like
    /// the desktop) and hosted tabs are left alone.
    fn organize_layout(&mut self, opts: &OrganizeOptions) {
        // Fences we may move: their own window, not the loose inbox, not a tab.
        let movable: Vec<FenceId> = self
            .state
            .fences()
            .iter()
            .filter(|f| f.tab_host.is_none() && !f.is_loose_area())
            .map(|f| f.id)
            .collect();
        if movable.is_empty() {
            return;
        }
        // Group by monitor: each monitor's work area is its own grid.
        let mut monitors: std::collections::HashMap<String, Vec<FenceId>> =
            std::collections::HashMap::new();
        for id in &movable {
            if let Some(f) = self.state.fence(*id) {
                monitors
                    .entry(f.geometry.monitor.clone())
                    .or_default()
                    .push(*id);
            }
        }
        let widgets = self.organize_widget_ids();
        let counts = self.organize_item_counts();
        let gap_dip = self.state.config.settings.snapping.gap_px as f32;
        for (monitor, ids) in monitors {
            let Some(work) = self
                .state
                .work_areas
                .iter()
                .find(|w| w.device_path == monitor)
                .cloned()
            else {
                continue;
            };
            let work_dip = WorkDip::new(work.width_dip(), work.height_dip());
            let scale = work.scale();
            let mut boxes: Vec<FenceBox> = ids
                .iter()
                .filter_map(|id| {
                    let f = self.state.fence(*id)?;
                    Some(FenceBox {
                        id: *id,
                        x: f.geometry.x,
                        y: f.geometry.y,
                        w: f.geometry.w,
                        h: f.geometry.h,
                    })
                })
                .collect();
            let icon_size = boxes
                .iter()
                .filter_map(|b| self.state.fence(b.id).map(|f| f.view.icon_size as f32))
                .fold(48.0, f32::max);
            // `fit` computes in DIP; `arrange_geometry` too.
            arrange_geometry(
                &mut boxes, &counts, &widgets, icon_size, opts, work_dip, gap_dip,
            );
            // Apply each box, in device px, through the same path the CLI's `fence setBounds` uses.
            for b in &boxes {
                let rect = Rect {
                    x: work.left + (b.x * scale).round() as i32,
                    y: work.top + (b.y * scale).round() as i32,
                    w: (b.w * scale).round() as i32,
                    h: (b.h * scale).round() as i32,
                };
                let _ = self.set_bounds_from_cli(&b.id.to_string(), rect, false);
            }
        }
    }

    /// `compact_secondary`: roll up the secondary/transient fences (`Downloads & Temp` and the
    /// like; matched by title), leaving the app fences open.
    fn organize_compact_secondary(&mut self) {
        let ids: Vec<FenceId> = self
            .state
            .fences()
            .iter()
            .filter(|f| {
                if f.tab_host.is_some() || f.is_loose_area() || f.rolled_up {
                    return false;
                }
                let t = f.title.to_lowercase();
                ["download", "temp", "tải về", "下载", "临时"]
                    .iter()
                    .any(|s| t.contains(s))
            })
            .map(|f| f.id)
            .collect();
        for id in ids {
            self.set_roll(id, true);
        }
        if !self.state.fences().is_empty() {
            self.push_settings_state();
        }
    }

    /// Runs the organizer for the ticked steps. Always saves a `before-auto-organize` snapshot
    /// first (the way back). Returns what changed for the CLI reply.
    pub(super) fn run_organize(&mut self, opts: OrganizeOptions) -> serde_json::Value {
        let snapshot = self.auto_snapshot_named("before-auto-organize");
        let mut routed = 0;
        let mut rolled = 0;
        if opts.route_items {
            routed = self.organize_route_items();
        }
        if opts.sort_contents {
            self.organize_sort_contents();
        }
        if opts.fit_dimensions || opts.align_grid || opts.arrange_widgets {
            self.organize_layout(&opts);
        }
        if opts.compact_secondary {
            rolled = self.state.fences().iter().filter(|f| f.rolled_up).count();
            self.organize_compact_secondary();
            rolled = self.state.fences().iter().filter(|f| f.rolled_up).count() - rolled;
        }
        self.schedule_save();
        self.push_settings_state();
        serde_json::json!({
            "routed": routed,
            "compact": rolled,
            "snapshotId": snapshot.map(|id| id.to_string()),
        })
    }

    /// A user-visible snapshot under `name` (not pruned like the `auto-cli-*` ones), keeping the
    /// newest few, or `None` when the list is full of the user's own snapshots.
    fn auto_snapshot_named(&mut self, name: &str) -> Option<Uuid> {
        if !super::settings::snapshot_room(&mut self.state.config.snapshots, None) {
            self.ipc_warnings.push(
                "snapshot list is full of snapshots you saved; no automatic snapshot taken"
                    .to_string(),
            );
            return None;
        }
        Some(self.state.save_snapshot(name))
    }
}
