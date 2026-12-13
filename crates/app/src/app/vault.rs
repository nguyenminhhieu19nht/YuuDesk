//! 私人保险箱 (Private Box): a fence whose contents are hidden until its password is typed.
//! The hash lives in the fence (`Fence::private_box`, `crates/core/src/vault.rs`); this file is
//! the App's side: the password prompt, the lock state, and what a locked fence shows.
//!
//! The password never leaves the computer and is never written: only the salted, iterated
//! SHA-256 of it is kept, in `config.json`, so a snapshot or an export carries the lock. The
//! prompt is a small native window (a line, a password `EDIT` and two buttons) on the thread of
//! the windows, because an Edit control must be made there.

use super::*;
use crate::commands::Command;
use pecofence_platform::edit::{self, EditControl};
use pecofence_platform::paint::{self, Paint};
use pecofence_platform::window::{self, ClassOptions, Window, WindowBuilder, style};
use pecofence_platform::{HWND, RECT, monitors, msg};
use std::cell::RefCell;

/// The class of the password prompt.
const VAULT_CLASS: &str = "PecoFence.Vault";
/// Button ids in the prompt's message.
const OK_BUTTON: usize = 1;
const CANCEL_BUTTON: usize = 2;

/// What the prompt asks of the App when it is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VaultAsk {
    /// Make the fence a private box with the password typed.
    Create,
    /// Change the password of an existing box.
    Change,
    /// Open a locked box with the password typed.
    Unlock,
}

thread_local! {
    /// The prompt that is open (one at a time), with its fence and what it asks.
    static PROMPT: RefCell<Option<OpenPrompt>> = const { RefCell::new(None) };
}

struct OpenPrompt {
    window: Window,
    edit: EditControl,
    caption: String,
    line: String,
    ok: String,
    fence: FenceId,
    ask: VaultAsk,
    dark: bool,
}

impl OpenPrompt {
    fn hwnd(&self) -> HWND {
        self.window.hwnd()
    }
}

/// The password prompt is open: its window, for `WindowGone` and for a second ask.
pub(super) fn prompt_hwnd() -> Option<HWND> {
    PROMPT.with(|p| p.borrow().as_ref().map(OpenPrompt::hwnd))
}

/// The caption, the line above the box and the OK button's label, per ask.
fn prompt_texts(ask: VaultAsk, title: &str) -> (String, String, String) {
    use pecofence_core::i18n;
    match ask {
        VaultAsk::Create => (
            i18n::text("设为私人保险箱").to_string(),
            i18n::format(
                "给“{0}”设一个密码。密码忘了就打不开了。",
                &[title.to_string()],
            ),
            i18n::text("设好并锁定").to_string(),
        ),
        VaultAsk::Change => (
            i18n::text("更改密码").to_string(),
            i18n::format("给“{0}”换一个新密码。", &[title.to_string()]),
            i18n::text("保存").to_string(),
        ),
        VaultAsk::Unlock => (
            i18n::text("打开保险箱").to_string(),
            i18n::format("输入“{0}”的密码。", &[title.to_string()]),
            i18n::text("打开").to_string(),
        ),
    }
}

impl App {
    /// 「设为私人保险箱…」, 「更改密码…」, 「打开」: the password prompt.
    pub(super) fn vault_prompt(&mut self, fence: FenceId, ask: VaultAsk, by: &str) {
        let Some(title) = self.state.fence(fence).map(|f| f.title.clone()) else {
            return;
        };
        tracing::info!(%fence, ?ask, by, "vault: the password window asked for");
        if let Some(hwnd) = prompt_hwnd() {
            window::show_normal(hwnd);
            window::bring_to_front(hwnd);
            return;
        }
        let dark = self.theme_mode == ThemeMode::Dark;
        let (caption, line, ok) = prompt_texts(ask, &title);
        match PromptWindow::open(fence, ask, caption, line, ok, dark, self.queue.clone()) {
            Some(prompt) => {
                self.own_window_opened();
                PROMPT.with(|p| p.borrow_mut().replace(prompt));
                if let Some(hwnd) = prompt_hwnd() {
                    window::show_normal(hwnd);
                    window::claim_foreground(hwnd);
                }
            }
            None => tracing::warn!(%fence, "vault: the password window failed"),
        }
    }

    /// `vaultToggle` of the Hub and the fence menu: a locked box asks for its password, an open
    /// one locks; a fence that is no box yet becomes one.
    pub(super) fn vault_toggle(&mut self, fence: FenceId, by: &str) {
        let state = self
            .state
            .fence(fence)
            .and_then(|f| f.private_box.as_ref())
            .map(|b| b.locked);
        match state {
            None => self.vault_prompt(fence, VaultAsk::Create, by),
            Some(true) => self.vault_prompt(fence, VaultAsk::Unlock, by),
            Some(false) => {
                self.set_vault_locked(fence, true, by);
            }
        }
    }

    /// Locks or opens `fence` (opening writes the state only: the password was checked first).
    pub(super) fn set_vault_locked(&mut self, fence: FenceId, locked: bool, by: &str) -> bool {
        let changed = {
            let Some(f) = self.state.fence_mut(fence) else {
                return false;
            };
            let Some(v) = f.private_box.as_mut() else {
                return false;
            };
            if v.locked == locked {
                return false;
            }
            v.locked = locked;
            self.state.mark_dirty();
            true
        };
        tracing::info!(%fence, locked, by, "vault: the lock state changed");
        self.vault_changed(fence);
        changed
    }

    /// Checks `password` against `fence`'s box, and opens it when it matches.
    pub(super) fn unlock_vault(&mut self, fence: FenceId, password: &str) -> bool {
        let ok = self
            .state
            .fence(fence)
            .and_then(|f| f.private_box.as_ref())
            .is_some_and(|b| b.verify(password));
        if ok {
            self.set_vault_locked(fence, false, "password");
        } else {
            tracing::info!(%fence, "vault: the password did not match");
        }
        ok
    }

    /// Makes `fence` a private box with `password`, or changes its password. False for an empty
    /// password (a box anyone can open is no box).
    pub(super) fn set_vault_password(&mut self, fence: FenceId, password: &str, by: &str) -> bool {
        if password.is_empty() {
            return false;
        }
        let changed = {
            let Some(f) = self.state.fence_mut(fence) else {
                return false;
            };
            match f.private_box.as_mut() {
                Some(b) => b.set_password(password),
                None => f.private_box = Some(pecofence_core::vault::PrivateBox::new(password)),
            }
            self.state.mark_dirty();
            true
        };
        tracing::info!(%fence, by, "vault: the password is set");
        self.vault_changed(fence);
        changed
    }

    /// Makes `fence` an ordinary fence again; its password goes with the box.
    pub(super) fn remove_vault(&mut self, fence: FenceId, by: &str) -> bool {
        let changed = {
            let Some(f) = self.state.fence_mut(fence) else {
                return false;
            };
            if f.private_box.take().is_none() {
                return false;
            }
            self.state.mark_dirty();
            true
        };
        tracing::info!(%fence, by, "vault: the fence is ordinary again");
        self.vault_changed(fence);
        changed
    }

    /// A box's lock state or password changed: the fence's content follows and the file saves.
    fn vault_changed(&mut self, fence: FenceId) {
        self.refresh_fence(fence);
        self.apply_vault_view(fence);
        self.schedule_save();
        self.push_hub_state();
    }

    /// What a locked fence shows: no items, a lock and the row that asks for the password.
    /// An open one is left to `refresh_fence`.
    pub(super) fn apply_vault_view(&self, fence: FenceId) {
        let host = self.state.host_of(fence);
        if self.state.active_tab_of(host) != fence {
            return;
        }
        let Some(w) = self.fences.get(&host) else {
            return;
        };
        let locked = self
            .state
            .fence(fence)
            .and_then(|f| f.private_box.as_ref())
            .is_some_and(|b| b.locked);
        if !locked {
            return;
        }
        let empty = pecofence_core::i18n::text("保险箱已锁定");
        w.set_items(Vec::new());
        // A rolled-up box keeps its count; this one has none to show.
        w.set_status_view(
            Some(empty),
            Some(pecofence_core::i18n::text("输入密码打开")),
            None,
        );
        w.set_refuses_drops(true);
    }

    /// The prompt answered: `password` None = cancelled.
    pub(super) fn vault_answered(&mut self, fence: FenceId, password: Option<&str>, unlock: bool) {
        let Some(password) = password.filter(|p| !p.is_empty()) else {
            tracing::info!(%fence, "vault: the prompt was cancelled");
            return;
        };
        if unlock {
            if !self.unlock_vault(fence, password) {
                if let Some(w) = self.fences.get(&self.state.host_of(fence)) {
                    w.set_status_view(
                        Some(pecofence_core::i18n::text("密码不对")),
                        Some(pecofence_core::i18n::text("输入密码打开")),
                        None,
                    );
                }
            }
        } else {
            self.set_vault_password(fence, password, "password window");
        }
    }

    /// `WindowGone` for the prompt's window: it is dropped.
    pub(super) fn vault_prompt_gone(&mut self, hwnd: HWND) {
        let ours = PROMPT.with(|p| p.borrow().as_ref().is_some_and(|p| p.hwnd() == hwnd));
        if ours {
            PROMPT.with(|p| p.borrow_mut().take());
        }
    }
}

/// The prompt's window: made per ask, destroyed when it goes.
struct PromptWindow;

impl PromptWindow {
    #[allow(clippy::too_many_arguments)]
    fn open(
        fence: FenceId,
        ask: VaultAsk,
        caption: String,
        line: String,
        ok: String,
        dark: bool,
        queue: CommandQueue,
    ) -> Option<OpenPrompt> {
        let class = window::WindowClass::register(
            VAULT_CLASS,
            ClassOptions {
                double_clicks: false,
                background: Some(edit::back_color(dark)),
                drop_shadow: true,
            },
        )
        .ok()?;
        // 420 x 190 DIP, in the middle of the work area the pointer is on.
        let pt = window::cursor_pos();
        let (cursor_x, cursor_y) = (pt.x, pt.y);
        let mons = monitors::enumerate();
        let mon = mons
            .iter()
            .find(|m| {
                let r = m.work_area;
                cursor_x >= r.left && cursor_x < r.right && cursor_y >= r.top && cursor_y < r.bottom
            })
            .or_else(|| mons.first())?;
        let scale = mon.scale();
        let px = |dip: f32| (dip * scale).round() as i32;
        let (w, h) = (px(420.0), px(190.0));
        let work = mon.work_area;
        let (x, y) = (
            work.left + ((work.right - work.left) - w) / 2,
            work.top + ((work.bottom - work.top) - h) / 2,
        );
        let handler: window::MessageHandler = {
            let queue = queue.clone();
            Box::new(
                move |hwnd: HWND, message: u32, wparam: usize, _lparam: isize| -> Option<isize> {
                    match message {
                        msg::WM_ERASEBKGND => Some(1),
                        msg::WM_COMMAND if wparam == OK_BUTTON => {
                            let typed = PROMPT.with(|p| {
                                p.borrow().as_ref().map(|p| (p.fence, p.ask, p.edit.text()))
                            });
                            if let Some((fence, ask, password)) = typed {
                                queue.push(Command::VaultAnswered {
                                    fence,
                                    password: Some(password),
                                    unlock: ask == VaultAsk::Unlock,
                                });
                            }
                            window::send_message(hwnd, msg::WM_CLOSE, 0, 0);
                            Some(0)
                        }
                        msg::WM_COMMAND if wparam == CANCEL_BUTTON => {
                            let fence = PROMPT.with(|p| p.borrow().as_ref().map(|p| p.fence));
                            if let Some(fence) = fence {
                                queue.push(Command::VaultAnswered {
                                    fence,
                                    password: None,
                                    unlock: false,
                                });
                            }
                            window::send_message(hwnd, msg::WM_CLOSE, 0, 0);
                            Some(0)
                        }
                        msg::WM_CLOSE | msg::WM_DESTROY => Some(0),
                        msg::WM_PAINT => {
                            let painted = PROMPT.with(|p: &RefCell<Option<OpenPrompt>>| {
                                let Ok(p) = p.try_borrow() else {
                                    return false;
                                };
                                match p.as_ref().filter(|p| p.hwnd() == hwnd) {
                                    Some(p) => {
                                        paint_prompt(hwnd, &p.caption, &p.line, &p.ok, p.dark);
                                        true
                                    }
                                    None => false,
                                }
                            });
                            if !painted {
                                PAINT_FALLBACK.with(|f| {
                                    let f = f.borrow();
                                    paint_prompt(hwnd, &f.0, &f.1, &f.2, f.3);
                                });
                            }
                            Some(0)
                        }
                        msg::WM_KEYDOWN if wparam == msg::VK_ESCAPE as usize => {
                            window::send_message(hwnd, msg::WM_COMMAND, CANCEL_BUTTON, 0);
                            Some(0)
                        }
                        _ => None,
                    }
                },
            )
        };
        PAINT_FALLBACK
            .with(|f| *f.borrow_mut() = (caption.clone(), line.clone(), ok.clone(), dark));
        let win = WindowBuilder::new(&class)
            .title(&caption)
            .style(style::POPUP | style::CLIPCHILDREN)
            .ex_style(style::EX_TOOLWINDOW)
            .bounds(x, y, w, h)
            .create(handler)
            .ok()?;
        let hwnd = win.hwnd();
        let _ = pecofence_platform::dwm::set_corner_preference(
            hwnd,
            pecofence_platform::dwm::CornerPreference::RoundSmall,
        );
        let _ = pecofence_platform::dwm::set_immersive_dark_mode(hwnd, dark);
        let dpi = monitors::dpi_for_window(hwnd).max(96);
        let ctl =
            EditControl::create(hwnd, px(384.0), px(28.0), dpi, 14.0, "", dark, prompt_key).ok()?;
        ctl.set_bounds(px(18.0), px(64.0), px(384.0), px(28.0));
        ctl.set_limit(128);
        Some(OpenPrompt {
            window: win,
            edit: ctl,
            caption,
            line,
            ok,
            fence,
            ask,
            dark,
        })
    }
}

thread_local! {
    /// What the prompt paints with until it is in `PROMPT` (its own first frame).
    static PAINT_FALLBACK: RefCell<(String, String, String, bool)> =
        const { RefCell::new((String::new(), String::new(), String::new(), false)) };
}

/// Enter in the box is 「设好并锁定」/「保存」/「打开」.
fn prompt_key(vk: u32) -> bool {
    if vk == msg::VK_RETURN {
        if let Some(hwnd) = prompt_hwnd() {
            window::send_message(hwnd, msg::WM_COMMAND, OK_BUTTON, 0);
        }
        return true;
    }
    false
}

/// The prompt's own paint: the caption, the line and the two buttons.
fn paint_prompt(hwnd: HWND, caption: &str, line: &str, ok: &str, dark: bool) {
    let dpi = monitors::dpi_for_window(hwnd).max(96);
    let px = |dip: f32| (dip * dpi as f32 / 96.0).round() as i32;
    let p = Paint::begin(hwnd);
    let (w, h) = window::window_rect_size(hwnd);
    let bg = edit::back_color(dark);
    let fg = if dark { 0x00FF_FFFF } else { 0x001B_1B1B };
    let dim = if dark { 0x00C5_C5C5 } else { 0x005F_5F5F };
    let all = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };
    p.fill(all, bg);
    let face = pecofence_platform::fonts::text_face();
    let title_font = paint::Font::new(face, 14.5, dpi);
    let body = paint::Font::new(face, 12.5, dpi);
    p.text(
        RECT {
            left: px(18.0),
            top: px(16.0),
            right: w - px(18.0),
            bottom: px(40.0),
        },
        caption,
        &title_font,
        fg,
        paint::Align::Left,
    );
    p.text(
        RECT {
            left: px(18.0),
            top: px(42.0),
            right: w - px(18.0),
            bottom: px(62.0),
        },
        line,
        &body,
        dim,
        paint::Align::Left,
    );
    let (bw, bh) = (px(96.0), px(30.0));
    let bottom = h - px(18.0);
    let cancel = RECT {
        left: w - px(18.0) - bw * 2 - px(8.0),
        top: bottom - bh,
        right: w - px(18.0) - bw,
        bottom,
    };
    let apply = RECT {
        left: w - px(18.0) - bw,
        top: bottom - bh,
        right: w - px(18.0),
        bottom,
    };
    let (plain, border) = if dark {
        (0x0035_3535, 0x0050_5050)
    } else {
        (0x00E8_E8E8, 0x00C8_C8C8)
    };
    let accent = pecofence_platform::theme::accent_palette().map_or(0x00C2_6B00, |c| {
        let rgb = if dark { c.light2 } else { c.dark1 };
        u32::from_le_bytes([rgb[0], rgb[1], rgb[2], 0])
    });
    p.round_rect(cancel, px(6.0), plain, border);
    p.round_rect(apply, px(6.0), accent, 0);
    p.text(
        cancel,
        pecofence_core::i18n::text("取消"),
        &body,
        fg,
        paint::Align::Center,
    );
    p.text(apply, ok, &body, 0x00FF_FFFF, paint::Align::Center);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prompt_names_the_fence_and_asks_what_it_is_for() {
        let (caption, line, ok) = prompt_texts(VaultAsk::Unlock, "Vault");
        assert!(!caption.is_empty() && !ok.is_empty());
        assert!(line.contains("Vault"));
        let (create, _, _) = prompt_texts(VaultAsk::Create, "Vault");
        assert_ne!(caption, create);
    }
}
