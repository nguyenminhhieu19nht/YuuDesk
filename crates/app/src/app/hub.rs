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
use pecofence_core::model::ThemeSetting;
use pecofence_platform::HWND;

/// The Hub's window, while it is open.
pub(super) struct Hub {
    pub(super) host: SettingsHost,
    /// The private box the Hub's row has chosen; kept while the window is open.
    pub(super) vault: Option<FenceId>,
}

impl Hub {
    pub(super) fn hwnd(&self) -> HWND {
        self.host.hwnd()
    }
}

/// Where the Hub's `<select>` for the private box points: the fences that are private boxes.
fn vault_json(f: &pecofence_core::Fence) -> serde_json::Value {
    serde_json::json!({
        "id": f.id,
        "title": f.title,
        "vault": f.private_box.as_ref().map(|v| serde_json::json!({ "locked": v.locked })),
    })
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
                self.hub = Some(Hub { host, vault: None });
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

    /// What the Hub's page draws from: every switch it owns, the shortcut, the private boxes
    /// and where the window is.
    pub(super) fn hub_state_json(&self) -> String {
        let fences: Vec<serde_json::Value> = self.state.fences().iter().map(vault_json).collect();
        let shortcut = self
            .hub_hotkey
            .or_else(|| self.state.config.settings.hub.chosen_hotkey())
            .map(super::peek::hotkey_label);
        let [r, g, b] = self.ctx.theme.borrow().accent_rgb8();
        let accent = format!("#{r:02X}{g:02X}{b:02X}");
        serde_json::json!({
            "type": "state",
            "settings": self.state.config.settings,
            // The rules' master switch lives beside the settings (`Config::rules`), and the
            // page reads it at the same path the other switches use.
            "rules": self.state.config.rules,
            "themeMode": if self.theme_mode == ThemeMode::Dark { "dark" } else { "light" },
            "accent": accent,
            "fences": fences,
            "shortcut": shortcut,
            "desktopShortcut": self.state.config.settings.hub.desktop_shortcut,
            "where": pecofence_core::i18n::text("设置在桌面右侧"),
        })
        .to_string()
    }

    /// Sends the Hub's page its state, if the window is open and ready.
    pub(super) fn push_hub_state(&self) {
        if let Some(hub) = &self.hub {
            if hub.host.ready {
                hub.host.post_json(&self.hub_state_json());
            }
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
                let state = self.hub_state_json();
                if let Some(hub) = &self.hub {
                    hub.host.post_json(&state);
                }
            }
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
                }
                Some("autoOrganizeEverything") => {
                    let result = self
                        .run_organize(pecofence_core::auto_organize::OrganizeOptions::everything());
                    let routed = result["routed"].as_u64().unwrap_or(0);
                    let text = pecofence_core::i18n::format(
                        "已整理整个桌面，移动了 {0} 个项目；可用 Ctrl+Z 撤销",
                        &[routed.to_string()],
                    );
                    self.hub_toast(&text, false);
                }
                Some("autoSortApps") => {
                    let result = self
                        .run_organize(pecofence_core::auto_organize::OrganizeOptions::sort_apps());
                    let routed = result["routed"].as_u64().unwrap_or(0);
                    let text = pecofence_core::i18n::format(
                        "已把 {0} 个应用归入合适的栅栏；可用 Ctrl+Z 撤销",
                        &[routed.to_string()],
                    );
                    self.hub_toast(&text, false);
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
                    if let Some(fence) = self.hub_vault_fence() {
                        self.vault_toggle(fence, "hub");
                    } else {
                        self.hub_toast(pecofence_core::i18n::text("先选一个保险箱"), false);
                    }
                }
                Some("close") => {
                    self.close_hub("its page");
                }
                Some("pageError") => super::settings::log_page_error(&v),
                _ => {}
            },
            Some("vaultPick") => {
                let fence = v
                    .get("fence")
                    .and_then(|f| f.as_str())
                    .and_then(|f| uuid::Uuid::parse_str(f).ok());
                if let Some(hub) = self.hub.as_mut() {
                    hub.vault = fence;
                }
                self.push_hub_state();
            }
            _ => {}
        }
    }

    /// The Hub's window's centre, as the point a tool it adds goes near.
    fn hub_centre(&self) -> Option<(i32, i32)> {
        let hub = self.hub.as_ref()?;
        let r = window::window_rect(hub.hwnd());
        Some(((r.left + r.right) / 2, (r.top + r.bottom) / 2))
    }

    fn hub_vault_fence(&self) -> Option<FenceId> {
        self.hub.as_ref().and_then(|h| h.vault)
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
        let before = self.state.config.settings.clone();
        let mut settings = before.clone();
        let on = !hub_bool(&settings, feature);
        let changed = hub_set_bool(&mut settings, feature, on);
        if !changed {
            tracing::warn!(feature, "hub: a switch the app does not know");
            return;
        }
        self.apply_settings(settings, "hub");
        let applied = self.state.config.settings.clone();
        // The Hub's page draws its state again: a switch that the app refused (autostart, an
        // Explorer icon state) goes back to the value the file holds.
        if applied == before {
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
            _ => ThemeSetting::FollowWindowsMode,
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

/// The `Settings` value a switch of the Hub shows; paths that are commands are left out.
fn hub_bool(settings: &pecofence_core::Settings, path: &str) -> bool {
    let mut at = serde_json::to_value(settings).unwrap_or_default();
    for part in path.split('.') {
        let Some(next) = at.get(part) else {
            return false;
        };
        at = next.clone();
    }
    at.as_bool().unwrap_or(false)
}

/// Writes one switch into `Settings`; false for a path that is no switch (an action).
fn hub_set_bool(settings: &mut pecofence_core::Settings, path: &str, on: bool) -> bool {
    let mut root = match serde_json::to_value(&*settings) {
        Ok(v) => v,
        Err(_) => return false,
    };
    let parts: Vec<&str> = path.split('.').collect();
    let Some((last, above)) = parts.split_last() else {
        return false;
    };
    let mut at = &mut root;
    for part in above {
        let Some(next) = at.get_mut(part) else {
            return false;
        };
        at = next;
    }
    let Some(slot) = at.get_mut(*last) else {
        return false;
    };
    if !slot.is_boolean() {
        return false;
    }
    *slot = serde_json::json!(on);
    match serde_json::from_value::<pecofence_core::Settings>(root) {
        Ok(s) => {
            *settings = s;
            true
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hubs_switches_are_settings_that_exist_and_flip() {
        let mut s = pecofence_core::Settings::default();
        for path in [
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
            let before = hub_bool(&s, path);
            assert!(
                hub_set_bool(&mut s, path, !before),
                "{path} is not a switch"
            );
            assert_eq!(hub_bool(&s, path), !before, "{path} did not flip");
            assert!(hub_set_bool(&mut s, path, before));
        }
        // A command dressed as a switch is refused, not written anywhere.
        assert!(!hub_set_bool(&mut s, "rules.keepUpdated.nope", true));
        assert!(!hub_set_bool(&mut s, "noSuchSwitch", true));
        assert!(!hub_set_bool(&mut s, "theme", true));
    }
}
