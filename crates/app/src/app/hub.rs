//! PecoFence Shortcut: the Quick Control Hub window (`--hub`, the Hub's shortcut, the tray
//! menu's 「打开快捷面板」, `pecofence-cli hub open|toggle`). It is the settings host's page
//! machinery (`crate::settings_host::SettingsHost`) with a page of its own (`ui/hub.html`).
//!
//! Page messages (`Command::HubMessage`): `ready`, `drawn`, `toggle {feature}` (a switch),
//! `value {feature, value}` (a choice), `action {name}` (one of the buttons) and `close`. The
//! host sends `state` (every switch the Hub shows), `toast` and `featureState`.
//!
//! Every switch goes through the same road as the settings page's `patchSettings`: one value of
//! `Settings`, applied at once and saved like any other change. A switch the Hub cannot draw
//! from `settings` alone is a command of the App (`action`): 「一键智能整理」, 「文件夹门户」,
//! 「快速截图」, 「智能动态栅栏」, 「配置备份」.

use super::*;
use crate::settings_host::{HostKind, SettingsHost};
use pecofence_core::{Config, Fence, Settings, Snapshot, i18n};
use pecofence_platform::HWND;
use serde_json::{Value, json};
use uuid::Uuid;

/// The Hub's window, while it is open.
pub(super) struct Hub {
    pub(super) host: SettingsHost,
    /// Opaque, window-local handles. Never recycle a handle after a layout change.
    boxes: RefCell<Vec<FenceId>>,
}

impl Hub {
    pub(super) fn hwnd(&self) -> HWND {
        self.host.hwnd()
    }
}

/// Project the public directory separately from anonymous lock controls. Neither an open
/// box nor a locked one contributes to search, counts or the list of fence options.
fn directory(
    fences: &[Fence],
    handles: &mut Vec<FenceId>,
    count: impl Fn(&Fence) -> usize,
) -> (Vec<Value>, Vec<Value>) {
    let mut public = Vec::new();
    let mut boxes = Vec::new();
    for f in fences {
        if let Some(vault) = &f.private_box {
            let slot = handles
                .iter()
                .position(|id| *id == f.id)
                .unwrap_or_else(|| {
                    handles.push(f.id);
                    handles.len() - 1
                });
            boxes.push(json!({ "slot": slot, "locked": vault.locked }));
            continue;
        }
        let kind = if f.is_loose_area() {
            "loose"
        } else if f.tool.is_some() {
            "tool"
        } else if f.smart.is_some() {
            "smart"
        } else if f.kind == FenceKind::FolderPortal {
            "portal"
        } else {
            "group"
        };
        public.push(json!({
            "id": f.id, "title": f.title, "kind": kind,
            "count": f.holds_items().then(|| count(f)),
        }));
    }
    (public, boxes)
}

/// Only the newest layout can be restored here. Never replace a current vault (even one
/// on another monitor layout) or bring back vaults, imported texts or script fences.
fn quick_restore(config: &Config) -> Option<&Snapshot> {
    let latest = config.snapshots.last()?;
    if latest.layouts.is_empty()
        || !latest.notes.is_empty()
        || !latest.scripts.is_empty()
        || config
            .layouts
            .iter()
            .chain(&latest.layouts)
            .flat_map(|l| &l.fences)
            .any(|f| f.private_box.is_some())
        || latest
            .layouts
            .iter()
            .flat_map(|l| &l.fences)
            .any(|f| f.tool == Some(pecofence_core::model::FenceTool::Script))
        || config
            .snapshots
            .iter()
            .filter(|s| s.id == latest.id)
            .count()
            != 1
    {
        return None;
    }
    Some(latest)
}

impl App {
    /// The Hub's hotkey: registered while the Hub is on and a shortcut is chosen, and given up
    /// when it is switched off. Called wherever the settings change and at the start.
    pub(super) fn sync_hub_hotkey(&mut self) {
        let hub = &self.state.config.settings.hub;
        let want = (hub.enabled).then(|| hub.chosen_hotkey()).flatten();
        if want == self.hub_hotkey {
            return;
        }
        if self.hotkeys_paused {
            return;
        }
        let hwnd = self.control.hwnd();
        if self.hub_hotkey.is_some() {
            hotkey::unregister(hwnd, super::HOTKEY_HUB);
            self.hub_hotkey = None;
        }
        if let Some(h) = want {
            if hotkey::register(
                hwnd,
                super::HOTKEY_HUB,
                h.mods | hotkey::mods::NOREPEAT,
                h.vk,
            ) {
                self.hub_hotkey = Some(h);
                tracing::info!(hotkey = %h, "hub hotkey registered");
            } else {
                tracing::warn!(hotkey = %h, "hub hotkey taken; the Hub stays on the tray menu");
            }
        }
        self.apply_tray_wanted("hub shortcut");
        self.push_settings_state();
        self.push_hub_state();
    }

    /// Opens the Hub, or brings the open one to the front. `toggle`: a second press hides it.
    pub(super) fn open_hub(&mut self, toggle: bool) {
        if let Some(hub) = &self.hub {
            if toggle || desktop::foreground_window() == hub.hwnd() {
                tracing::info!("hub: hidden by its own shortcut");
                self.close_hub("shortcut");
                return;
            }
            window::show_normal(hub.hwnd());
            window::claim_foreground(hub.hwnd());
            self.push_hub_state();
            tracing::info!("hub: the open window is asked to the front");
            return;
        }
        pecofence_core::usage::event_named("hub", "open");
        let frame = SettingsHost::open(
            &self.hub_class,
            self.theme_mode,
            self.ctx.theme.borrow().liquid_glass,
            self.queue.clone(),
            HostKind::Hub,
            pecofence_core::i18n::text("YuuDesk 快捷面板"),
            None,
            None,
        );
        match frame {
            Ok(mut host) => {
                self.set_host_icons(&mut host);
                host.show_frame();
                self.own_window_opened();
                tracing::info!("hub: the window is open");
                self.hub = Some(Hub {
                    host,
                    boxes: RefCell::default(),
                });
                self.load_hosts();
            }
            Err(e) => {
                tracing::error!(error = %e, "hub window failed");
                if let Some(t) = &self.tray {
                    t.show_info(
                        "YuuDesk",
                        pecofence_core::i18n::text(
                            "没能打开快捷面板：需要 Microsoft Edge WebView2 运行时，请安装后再试。",
                        ),
                        true,
                    );
                }
            }
        }
    }

    /// Closes the Hub at once (its ×, Esc, the shortcut).
    pub(super) fn close_hub(&mut self, why: &'static str) {
        if let Some(hub) = self.hub.take() {
            tracing::info!(why, "hub closed");
            hub.host.close();
        }
    }

    /// The Hub is not the Settings page. Do not forward rule targets, paths, snapshot
    /// names, tool data or arbitrary Settings fields to the WebView.
    fn hub_state_json(&self, hub: &Hub) -> String {
        let config = &self.state.config;
        let (fences, boxes) = directory(self.state.fences(), &mut hub.boxes.borrow_mut(), |f| {
            self.state.own_item_count(f)
        });
        let latest = quick_restore(config).map(|s| json!({ "id": s.id, "ts": s.ts }));
        let shortcut = self.hub_hotkey.map(super::peek::hotkey_label);
        let [r, g, b] = self.ctx.theme.borrow().accent_rgb8();
        let accent = format!("#{r:02X}{g:02X}{b:02X}");
        serde_json::json!({
            "type": "state",
            "settings": hub_controls(&config.settings),
            "rules": {"keepUpdated": config.rules.keep_updated},
            "themeMode": if self.theme_mode == ThemeMode::Dark { "dark" } else { "light" },
            "accent": accent,
            "fences": fences,
            "boxes": boxes,
            "snapshotCount": config.snapshots.len(),
            "latest": latest,
            "shortcut": shortcut,
            "desktopShortcut": config.settings.hub.desktop_shortcut,
        })
        .to_string()
    }

    /// Sends the Hub's page its state, if the window is open and ready.
    pub(super) fn push_hub_state(&self) {
        if let Some(hub) = &self.hub
            && hub.host.ready
        {
            hub.host.post_json(&self.hub_state_json(hub));
        }
    }

    /// A message from the Hub's page.
    pub(super) fn on_hub_message(&mut self, json: &str) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
            return;
        };
        let Some(hub) = self.hub.as_mut() else {
            return;
        };
        let feature = v.get("feature").and_then(|f| f.as_str());
        match v.get("type").and_then(|t| t.as_str()) {
            Some("ready") => {
                let first = !hub.host.ready;
                hub.host.ready = true;
                let ms = first.then(|| hub.host.opened.elapsed().as_millis() as u64);
                tracing::info!(ms, "hub: page ready");
                self.push_hub_state();
            }
            Some("refresh") => self.push_hub_state(),
            Some("close") => self.close_hub("its page"),
            Some("drawn") => {
                if let Some(hub) = self.hub.as_mut().filter(|h| !h.host.drawn) {
                    hub.host.drawn = true;
                    hub.host.reveal();
                }
            }
            Some("toggle") => {
                if let Some(feature) = feature {
                    self.hub_toggle(feature);
                }
            }
            Some("value") => {
                let (Some(feature), Some(value)) =
                    (feature, v.get("value").and_then(|x| x.as_str()))
                else {
                    return;
                };
                self.hub_value(feature, value);
            }
            Some("action") => match v.get("name").and_then(|n| n.as_str()) {
                Some("fenceOptions") => {
                    if let Some(id) = message_id(&v)
                        && self
                            .state
                            .fence(id)
                            .is_some_and(|f| f.private_box.is_none())
                    {
                        self.close_hub("fence options");
                        self.open_fence_options(id);
                    } else {
                        self.push_hub_state();
                    }
                }
                Some("saveSnapshot") => self.hub_snapshot(None),
                Some("restoreSnapshot") => {
                    if let Some(id) = message_id(&v) {
                        self.hub_snapshot(Some(id));
                    }
                }
                Some("desktopShortcut") => self.hub_pin_shortcut(),
                Some("openSettings") => {
                    self.close_hub("settings");
                    self.open_settings();
                }
                Some("openPeek") => {
                    self.close_hub("peek");
                    self.toggle_peek();
                }
                Some("oneClickOrganize") => {
                    // Rules can refile even existing members. Do not pull items out of a box.
                    if self.state.fences().iter().any(|f| f.private_box.is_some()) {
                        self.hub_toast(
                            i18n::text("当前布局有私人保险箱，快捷面板未应用整理规则。"),
                            true,
                        );
                        return;
                    }
                    let (moved, _step) = self.apply_rules_now();
                    let text = if moved == 0 {
                        pecofence_core::i18n::text("没有需要整理的项目，图标都已按规则放好。")
                            .to_string()
                    } else {
                        pecofence_core::i18n::format(
                            "已按规则整理 {0} 个项目",
                            &[moved.to_string()],
                        )
                    };
                    self.hub_toast(&text, false);
                    self.push_hub_state();
                }
                Some(action @ ("autoOrganizeEverything" | "autoSortApps")) => {
                    use pecofence_core::auto_organize::OrganizeOptions;
                    let options = if action == "autoSortApps" {
                        OrganizeOptions::sort_apps()
                    } else {
                        OrganizeOptions::everything()
                    };
                    let result = self.run_organize(options);
                    if result.get("error").is_some() {
                        self.hub_toast(
                            i18n::text("无法保存快照，未整理桌面。请检查布局与备份。"),
                            true,
                        );
                    } else {
                        let routed = result["routed"].as_u64().unwrap_or(0);
                        self.hub_toast(
                            &i18n::format(
                                "已归类 {0} 项，调整 {1} 个栅栏。还有 {2} 个应用未匹配。可从快照恢复。",
                                &[routed.to_string(), result["arranged"].to_string(), result["looseApps"].to_string()],
                            ),
                            false,
                        );
                    }
                    self.push_hub_state();
                }
                Some("folderPortal") => {
                    if let Some((x, y)) = self.hub_centre() {
                        self.show_folder_command(0, x, y, None);
                        self.hub_toast(
                            pecofence_core::i18n::text("选择要放到桌面上的文件夹"),
                            false,
                        );
                    }
                }
                Some("quickScreenshot") => {
                    self.hub_screenshot();
                }
                Some("smartFences") => {
                    if let Some((x, y)) = self.hub_centre() {
                        self.queue.push(Command::OpenSmartEditor {
                            fence: None,
                            x,
                            y,
                            by: "hub",
                        });
                    }
                }
                Some("multiPage") => {
                    self.close_hub("settings");
                    self.open_settings_page("general", Some("perDesktopCard"));
                }
                Some("backup") => {
                    self.close_hub("settings");
                    self.open_settings_page("layout", None);
                }
                // The three rows that have no global switch of their own: the page that sets
                // them opens instead (a per-fence lock, the title bars, the tab bar).
                Some("lockedLayout") => {
                    self.close_hub("settings");
                    self.open_settings_page("fences", None);
                }
                Some("showTitleBars") | Some("tabbedFences") => {
                    self.close_hub("settings");
                    self.open_settings_page("general", None);
                }
                Some("vaultToggle") => {
                    let slot = v["slot"].as_u64().and_then(|n| usize::try_from(n).ok());
                    let selected = slot.and_then(|i| hub.boxes.borrow().get(i).copied());
                    if let Some(fence) = selected
                        && let Some(vault) =
                            self.state.fence(fence).and_then(|f| f.private_box.as_ref())
                        && Some(vault.locked) == v["locked"].as_bool()
                    {
                        self.vault_toggle(fence, "hub");
                    } else {
                        self.push_hub_state();
                        self.hub_toast(i18n::text("先选一个保险箱"), false);
                    }
                }
                Some("close") => {
                    self.close_hub("its page");
                }
                Some("pageError") => super::settings::log_page_error(&v),
                _ => {}
            },
            _ => {}
        }
    }

    /// The Hub's window's centre, as the point a tool it adds goes near.
    fn hub_centre(&self) -> Option<(i32, i32)> {
        let hub = self.hub.as_ref()?;
        let r = window::window_rect(hub.hwnd());
        Some(((r.left + r.right) / 2, (r.top + r.bottom) / 2))
    }

    fn hub_snapshot(&mut self, restore: Option<Uuid>) {
        let config = &self.state.config;
        let previous = config.snapshots.last().map(|s| s.id);
        if self.state.locked_config.is_some()
            || self.state.saves_held
            || self.fileops_running != 0
            || restore.is_some_and(|id| quick_restore(config).map(|s| s.id) != Some(id))
        {
            self.hub_toast(
                i18n::text("布局或快照已变更，或正在忙。请刷新后重试。"),
                true,
            );
        } else {
            // Construct the message here, never proxy web input. Settings handles snapshot
            // limits, the protected backup, migrations, re-layout and scheduling the save.
            let request = match restore {
                Some(id) => json!({"type":"action", "name":"restoreSnapshot", "id":id}),
                None => json!({"type":"action", "name":"saveSnapshot"}),
            };
            self.on_settings_message(&request.to_string());
            if previous == self.state.config.snapshots.last().map(|s| s.id) {
                self.hub_toast(
                    &i18n::format(
                        "请删除不需要的快照：快照已达上限（{0} 个），未保存新快照。",
                        &[pecofence_core::MAX_SNAPSHOTS.to_string()],
                    ),
                    true,
                );
            } else if restore.is_some() {
                self.hub_toast(i18n::text("已恢复快照"), false);
            } else {
                self.hub_toast(i18n::text("已保存快照"), false);
            }
        }
        self.push_hub_state();
    }

    fn hub_toast(&self, text: &str, error: bool) {
        if let Some(hub) = &self.hub {
            hub.host.post_json(
                &serde_json::json!({ "type": "toast", "text": text, "error": error }).to_string(),
            );
        }
    }

    /// One switch of the Hub: the settings path it names changes in `Settings`, which is
    /// applied like a change of the settings page (the engine follows, and the file is saved).
    fn hub_toggle(&mut self, feature: &str) {
        // The rules' master switch lives beside the settings (`Config::rules`), not in them.
        if feature == "rules.keepUpdated" {
            let on = !self.state.config.rules.keep_updated;
            self.queue.push(Command::RulesKeepUpdated(on));
            return;
        }
        let mut settings = self.state.config.settings.clone();
        if !flip_control(&mut settings, feature) {
            return;
        }
        let before = hub_controls(&self.state.config.settings);
        self.apply_settings(settings, "hub");
        // The Hub's page draws its state again: a switch that the app refused (autostart, an
        // Explorer icon state) goes back to the value the file holds.
        if hub_controls(&self.state.config.settings) == before {
            self.hub_toast(
                pecofence_core::i18n::text("这一项没能改变，原因在“设置”里有说明。"),
                true,
            );
        }
        self.push_hub_state();
    }

    /// A choice of the Hub: the light / dark mode.
    fn hub_value(&mut self, feature: &str, value: &str) {
        if feature != "theme" {
            tracing::warn!(feature, "hub: a choice the app does not know");
            return;
        }
        let theme = match value {
            "light" => ThemeSetting::Light,
            "dark" => ThemeSetting::Dark,
            "followWindowsMode" => ThemeSetting::FollowWindowsMode,
            "followAppMode" => ThemeSetting::FollowAppMode,
            _ => return,
        };
        let mut settings = self.state.config.settings.clone();
        if settings.theme == theme {
            return;
        }
        settings.theme = theme;
        self.apply_settings(settings, "hub");
        self.push_hub_state();
    }

    /// 「把快捷方式固定到桌面」: makes or removes `PecoFence Shortcut.lnk` on the desktop.
    fn hub_pin_shortcut(&mut self) {
        let Some(desktop) = pecofence_platform::shell::user_desktop() else {
            self.hub_toast(pecofence_core::i18n::text("找不到桌面文件夹"), true);
            return;
        };
        let pinned = self.state.config.settings.hub.desktop_shortcut;
        match crate::shortcut::set_desktop_shortcut(&desktop, !pinned, self.portable) {
            Ok(path) => {
                let mut settings = self.state.config.settings.clone();
                settings.hub.desktop_shortcut = !pinned;
                self.apply_settings(settings, "hub");
                let text = if pinned {
                    pecofence_core::i18n::text("已从桌面移除快捷方式").to_string()
                } else {
                    pecofence_core::i18n::format(
                        "已在桌面放好快捷方式：{0}",
                        &[path.to_string_lossy().into_owned()],
                    )
                };
                self.hub_toast(&text, false);
                self.push_hub_state();
            }
            Err(e) => {
                tracing::warn!(error = %e, "hub: the shortcut could not be written");
                self.hub_toast(
                    &pecofence_core::i18n::format("没能放好快捷方式：{0}", &[e.to_string()]),
                    true,
                );
            }
        }
    }

    /// 「快速截图」: Windows' own snipping, then the shot lands in the Pictures folder.
    fn hub_screenshot(&mut self) {
        tracing::info!("hub: the screenshot asked of Windows");
        match crate::shortcut::open_screenshot_tool() {
            Ok(()) => self.hub_toast(
                pecofence_core::i18n::text("截图工具已打开：截好的图会存进图片文件夹"),
                false,
            ),
            Err(e) => {
                tracing::warn!(error = %e, "hub: the screenshot tool did not start");
                self.hub_toast(pecofence_core::i18n::text("没能打开截图工具"), true);
            }
        }
    }
}

fn message_id(v: &Value) -> Option<Uuid> {
    v["id"].as_str()?.parse().ok()
}

fn hub_controls(s: &Settings) -> Value {
    json!({
        "theme": s.theme, "autostart": s.autostart, "quickHide": { "enabled": s.quick_hide.enabled },
        "inboxFence": s.inbox_fence, "rollUp": { "hoverPeek": s.roll_up.hover_peek },
        "spacePreview": s.space_preview, "autoSaveLayout": s.auto_save_layout,
        "tools": { "enabled": s.tools.enabled, "dialogJump": s.tools.dialog_jump },
        "perDesktopFences": s.per_desktop_fences, "iconTint": s.icon_tint,
    })
}

/// Only these switches can be changed here, never arbitrary boolean Settings paths.
fn flip_control(s: &mut Settings, path: &str) -> bool {
    let slot = match path {
        "autostart" => &mut s.autostart,
        "quickHide.enabled" => &mut s.quick_hide.enabled,
        "inboxFence" => &mut s.inbox_fence,
        "rollUp.hoverPeek" => &mut s.roll_up.hover_peek,
        "spacePreview" => &mut s.space_preview,
        "autoSaveLayout" => &mut s.auto_save_layout,
        "tools.enabled" => &mut s.tools.enabled,
        "tools.dialogJump" => &mut s.tools.dialog_jump,
        "perDesktopFences" => &mut s.per_desktop_fences,
        "iconTint" => &mut s.icon_tint,
        _ => return false,
    };
    *slot = !*slot;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hubs_switches_are_settings_that_exist_and_flip() {
        let mut s = pecofence_core::Settings::default();
        for path in [
            "autostart",
            "quickHide.enabled",
            "inboxFence",
            "rollUp.hoverPeek",
            "spacePreview",
            "autoSaveLayout",
            "tools.enabled",
            "perDesktopFences",
            "tools.dialogJump",
            "iconTint",
        ] {
            let pointer = format!("/{}", path.replace('.', "/"));
            let read = |s: &Settings| {
                hub_controls(s)
                    .pointer(&pointer)
                    .unwrap()
                    .as_bool()
                    .unwrap()
            };
            let before = read(&s);
            assert!(flip_control(&mut s, path));
            assert_eq!(read(&s), !before, "{path} did not flip");
            assert!(flip_control(&mut s, path));
        }
        assert!(!flip_control(&mut s, "hub.enabled"));
        assert!(!flip_control(&mut s, "hideRealIcons"));
        assert!(!flip_control(&mut s, "theme"));
        assert!(hub_controls(&s).get("hub").is_none());
    }

    fn private_fence() -> Fence {
        let mut f = Fence::new(
            "never send",
            FenceKind::Virtual,
            pecofence_core::NormGeometry {
                monitor: String::new(),
                x: 0.,
                y: 0.,
                w: 200.,
                h: 200.,
                work_w: 1000.,
                work_h: 800.,
                anchor: pecofence_core::Anchor::LeftTop,
            },
        );
        f.private_box = Some(pecofence_core::vault::PrivateBox::new("test"));
        f
    }

    #[test]
    fn both_lock_states_stay_out_of_search_and_counts() {
        let mut f = private_fence();
        let mut handles = Vec::new();
        for locked in [true, false] {
            f.private_box.as_mut().unwrap().locked = locked;
            let (public, boxes) = directory(std::slice::from_ref(&f), &mut handles, |_| {
                panic!("counted a vault")
            });
            assert!(public.is_empty());
            assert_eq!(boxes, [json!({"slot": 0, "locked": locked})]);
        }
        assert_eq!(handles, [f.id]);
    }

    #[test]
    fn quick_restore_cannot_erase_or_reintroduce_a_vault() {
        let mut config = Config::default();
        let layout = pecofence_core::Layout {
            shown: 0,
            fingerprint: vec![],
            fences: vec![private_fence()],
        };
        config.snapshots.push(Snapshot {
            id: Uuid::new_v4(),
            name: String::new(),
            ts: 0,
            layouts: vec![layout.clone()],
            notes: Default::default(),
            scripts: Default::default(),
        });
        assert!(quick_restore(&config).is_none());
        config.snapshots[0].layouts[0].fences[0].private_box = None;
        assert!(quick_restore(&config).is_some());
        config.layouts.push(layout);
        assert!(quick_restore(&config).is_none());
    }
}
