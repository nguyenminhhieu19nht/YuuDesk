//! Deterministic Auto-Organizer and Deep Classifier orchestration (no AI).
//!
//! The pure geometry and classification live in `pecofence_core::{auto_organize, app_classifier}`;
//! this module reads the real Windows data (shortcut target/arguments/working dir, PE version
//! strings) through `pecofence_platform::appinfo`, files the items into the best fence, and
//! lays the fences out on an even grid. Both `Auto-Organize Everything` and the
//! `Auto-Sort Apps` action always take a `before-auto-organize` snapshot first, so a single
//! `snapshot restore` puts the layout back.

use super::*;
use pecofence_core::AssignedBy;
use pecofence_core::app_classifier::{ClassifyInput, FenceProfile, classify, destination, is_app};
use pecofence_core::auto_organize::OrganizeOptions;
use pecofence_core::rules::{Cond, Decision, TypeCategory};
use pecofence_platform::shell;
use uuid::Uuid;

impl AppState {
    fn organizer_allowed(&self, f: &pecofence_core::Fence) -> bool {
        !f.locked
            && f.private_box.is_none()
            && self.on_current_desktop(f.id)
            && f.tab_host.is_none_or(|host| {
                self.fence(host)
                    .is_some_and(|h| !h.locked && h.private_box.is_none())
            })
    }

    /// A specific user rule wins. The broad first-run Programs and Documents rules
    /// are landing places from which the organizer can refine a category.
    fn broad_rule(&self, id: Uuid) -> bool {
        use TypeCategory::*;
        self.config.rules.list.iter().find(|r| r.id == id).is_some_and(|r| {
            matches!(&r.all_of[..], [Cond::Type(types)] if types.as_slice() == [Programs,Shortcuts] || types.as_slice() == [Documents, Images, Music, Video, Archives])
        })
    }

    pub(crate) fn organize_entries(
        &mut self,
        entries: &[shell::DesktopEntry],
        apps_only: bool,
    ) -> (usize, usize) {
        let mut profiles = Vec::new();
        let mut owners = HashMap::new();
        for f in self.fences() {
            let allowed = self.organizer_allowed(f) && f.holds_items();
            let loose = f.kind == FenceKind::Inbox || f.is_loose_area();
            let index = (allowed && !loose).then(|| {
                profiles.push(FenceProfile::new(f.id, &f.title));
                profiles.len() - 1
            });
            for r in &f.items {
                owners.insert(r.item_id, (allowed, index, &r.assigned_by));
            }
        }
        let mut pending = Vec::new();
        let mut seen = HashSet::new();
        for entry in entries {
            if entry.is_folder || entry.origin == shell::EntryOrigin::Namespace {
                continue;
            }
            let Some(id) = self.live_item_by_path(&entry.path) else {
                continue;
            };
            if !seen.insert(id) {
                continue;
            }
            let current = match owners.get(&id).copied() {
                Some((false, _, _)) => continue,
                Some((_, Some(i), AssignedBy::User)) => {
                    let input = Self::classify_entry(entry);
                    if is_app(&input) {
                        profiles[i].observe(classify(&input).category);
                    }
                    continue;
                }
                Some((_, Some(i), AssignedBy::Rule(rule))) if self.broad_rule(*rule) => {
                    Some(profiles[i].id)
                }
                Some((_, Some(_), _)) => continue,
                _ => None,
            };
            let input = Self::classify_entry(entry);
            let app = is_app(&input);
            if apps_only && !app {
                continue;
            }
            if entry.size == 0 && matches!(input.ext.as_str(), ".lnk" | ".url") {
                continue;
            }
            let mut facts = Self::plain_facts(
                entry,
                self.config.items[&id].last_opened,
                pecofence_core::now_unix(),
            );
            facts.shortcut_target_ext = input
                .target
                .as_deref()
                .map(pecofence_core::rules::target_ext);
            facts.shortcut_target.clone_from(&input.target);
            let rule = match self.config.rules.evaluate(&facts) {
                Decision::Skip
                | Decision::Route {
                    target: Target::Inbox,
                    ..
                } => continue,
                Decision::Route {
                    target: Target::Fence(to),
                    rule,
                } if !self.broad_rule(rule) => {
                    if !profiles.iter().any(|f| f.id == to) {
                        continue;
                    }
                    Some((to, AssignedBy::Rule(rule)))
                }
                _ => None,
            };
            pending.push((id, current, app, classify(&input).category, rule));
        }
        let mut moved = 0;
        let mut remaining = 0;
        for (id, current, app, category, rule) in pending {
            let target = rule.or_else(|| {
                destination(category, app, &profiles, current)
                    .filter(|(_, score)| current.is_none() || *score >= 30)
                    .map(|(to, _)| (to, AssignedBy::Migration))
            });
            if let Some((to, by)) = target {
                if current != Some(to) {
                    moved += self.assign_items(&[id], to, by);
                }
            } else if current.is_none() && app {
                remaining += 1;
            }
        }
        (moved, remaining)
    }

    /// Build a classifier input only after excluding protected items and fences.
    fn classify_entry(entry: &shell::DesktopEntry) -> ClassifyInput {
        let mut input = ClassifyInput {
            file_name: entry.file_name.clone(),
            ext: pecofence_core::rules::ext_of(&entry.file_name),
            is_folder: entry.is_folder,
            ..Default::default()
        };
        if !shell::is_on_fixed_drive(&entry.path) || entry.attributes & 0x1000 != 0 {
            return input;
        }
        match input.ext.as_str() {
            ".lnk" => {
                if let Some((target, args, dir)) =
                    pecofence_platform::appinfo::shortcut_targets(&entry.path)
                {
                    input.target = Some(target);
                    input.arguments = args;
                    input.working_dir = dir;
                }
            }
            ".url" | ".website" => input.target = shell::url_shortcut_target(&entry.path),
            _ => {}
        }
        let exe = if input.ext == ".exe" {
            Some(entry.path.as_path())
        } else {
            input
                .target
                .as_deref()
                .filter(|s| s.to_ascii_lowercase().ends_with(".exe"))
                .map(std::path::Path::new)
        };
        if let Some(path) = exe.filter(|p| p.is_absolute() && shell::is_on_fixed_drive(p)) {
            (
                input.company,
                input.product,
                input.description,
                input.original_filename,
            ) = pecofence_platform::appinfo::pe_version_strings(path);
            input.install_path = Some(
                pecofence_platform::appinfo::install_dir_of(path)
                    .display()
                    .to_string(),
            );
        }
        input
    }
}

impl App {
    /// The widget/tool fences (note, clock, script; a smart fence) gathered by `arrange_widgets`.
    pub(super) fn organize_widget_ids(&self) -> HashSet<FenceId> {
        self.state
            .fences()
            .iter()
            .filter(|f| f.tool.is_some() || f.smart.is_some())
            .map(|f| f.id)
            .collect()
    }

    /// `sort_contents`: order each app fence's icons (folders first, then by the sort mode it
    /// already has; a fence set to manual gets name order so a fresh sort is visible).
    fn organize_sort_contents(&mut self) -> usize {
        let ids: Vec<FenceId> = self
            .state
            .fences()
            .iter()
            .filter(|f| {
                f.holds_items()
                    && self.state.organizer_allowed(f)
                    && !f.is_loose_area()
                    && (f.view.sort == SortMode::Manual || !f.view.folders_first)
            })
            .map(|f| f.id)
            .collect();
        let n = ids.len();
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
        n
    }

    /// `compact_secondary`: roll up the secondary/transient fences (`Downloads & Temp` and the
    /// like; matched by title), leaving the app fences open.
    fn organize_compact_secondary(&mut self) {
        let ids: Vec<FenceId> = self
            .state
            .fences()
            .iter()
            .filter(|f| {
                if f.tab_host.is_some()
                    || f.is_loose_area()
                    || f.rolled_up
                    || !self.state.organizer_allowed(f)
                {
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
        let Some(snapshot) = self.auto_snapshot_named("before-auto-organize") else {
            return serde_json::json!({"error":"snapshot", "changed":false});
        };
        let mut arranged = 0;
        let (mut routed, mut remaining) = (0, 0);
        let mut sorted = 0;
        let mut discovered = 0;
        let mut rolled = 0;
        if opts.route_items {
            let (report, entries) = self.sync_with_listing("organize");
            discovered = report.added;
            (routed, remaining) = self.state.organize_entries(&entries, opts.apps_only);
            if report.changed() || routed > 0 {
                self.refresh_all();
            }
        }
        if opts.sort_contents {
            sorted = self.organize_sort_contents();
        }
        if opts.fit_dimensions || opts.align_grid || opts.arrange_widgets {
            arranged = self.organize_layout(&opts);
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
            "sorted": sorted,
            "looseApps": remaining,
            "discovered": discovered,
            "compact": rolled,
            "arranged": arranged,
            "snapshotId": snapshot.to_string(),
        })
    }

    /// Rotate automatic snapshots only. Never evict a user snapshot to make room.
    pub(super) fn auto_snapshot_named(&mut self, name: &str) -> Option<Uuid> {
        if self.state.locked_config.is_some() {
            return None;
        }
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
