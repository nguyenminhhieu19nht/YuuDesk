//! 速览 (Space preview): PecoFence's own preview window, shown when Space is pressed on a
//! focused item and neither Seer nor QuickLook runs (`fence_window::handler::keyboard`). It
//! shows pictures, text and code, the file's facts, and a way to open the file with its program;
//! a kind it does not draw says so and offers that. Everything is read locally, offline.
//!
//! The window is the settings host's page machinery (`crate::settings_host::SettingsHost`) with
//! `ui/preview.html`. Page messages (`Command::PreviewMessage`): `ready`, `drawn`, `close` and
//! `open`.

use super::*;
use crate::settings_host::{HostKind, SettingsHost};
use std::path::{Path, PathBuf};

/// The window while it is open.
pub(super) struct Preview {
    pub(super) host: SettingsHost,
    /// What it shows: pressing Space on the same item closes it again.
    pub(super) path: PathBuf,
}

/// At most this many bytes of a text file are read for the preview: a huge log must not make
/// the window wait for the disk.
const TEXT_LIMIT: u64 = 256 * 1024;

/// The picture kinds Windows decodes and the page draws without a program of its own.
const IMAGE_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "jfif", "gif", "webp", "bmp", "ico", "tif", "tiff", "avif",
];
/// Text kinds, shown as they are (code and markup included).
const TEXT_EXTS: &[&str] = &[
    "txt",
    "md",
    "markdown",
    "log",
    "json",
    "jsonc",
    "js",
    "mjs",
    "cjs",
    "ts",
    "tsx",
    "jsx",
    "css",
    "scss",
    "html",
    "htm",
    "xml",
    "svg",
    "yml",
    "yaml",
    "toml",
    "ini",
    "cfg",
    "conf",
    "ps1",
    "bat",
    "cmd",
    "sh",
    "py",
    "rs",
    "c",
    "h",
    "cpp",
    "hpp",
    "cs",
    "java",
    "kt",
    "go",
    "rb",
    "php",
    "sql",
    "lua",
    "gitignore",
    "env",
];

impl App {
    /// Space on the focused item of `fence`: shows the preview, or closes the one that shows
    /// the same item (the toggle the previewers have).
    pub(super) fn space_preview(&mut self, fence: FenceId) {
        // The same item Seer or QuickLook would be shown: the focused one while it is
        // selected, else the first selected one.
        let path = self
            .fences
            .get(&self.state.host_of(fence))
            .and_then(|w| w.preview_path());
        let Some(path) = path else {
            return;
        };
        if self.preview.as_ref().is_some_and(|p| p.path == path) {
            self.close_preview("Space");
            return;
        }
        self.open_preview(path);
    }

    /// Opens the preview of `path`, replacing one that is open.
    pub(super) fn open_preview(&mut self, path: PathBuf) {
        if !self.state.config.settings.space_preview {
            return;
        }
        pecofence_core::usage::event_named("preview", "open");
        self.close_preview("another item");
        let frame = SettingsHost::open(
            &self.preview_class,
            self.theme_mode,
            self.ctx.theme.borrow().liquid_glass,
            self.queue.clone(),
            HostKind::Preview,
            pecofence_core::i18n::text("YuuDesk 速览"),
            None,
            None,
        );
        match frame {
            Ok(mut host) => {
                self.set_host_icons(&mut host);
                host.show_frame();
                self.own_window_opened();
                self.preview = Some(Preview { host, path });
                self.load_hosts();
            }
            Err(e) => tracing::error!(error = %e, "preview window failed"),
        }
    }

    /// Closes the preview at once, if one is open.
    pub(super) fn close_preview(&mut self, why: &'static str) {
        if let Some(p) = self.preview.take() {
            tracing::debug!(why, "preview closed");
            p.host.close();
        }
    }

    /// A message from the preview's page.
    pub(super) fn on_preview_message(&mut self, json: &str) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
            return;
        };
        let Some(kind) = v.get("type").and_then(|t| t.as_str()) else {
            return;
        };
        let Some(preview) = self.preview.as_mut() else {
            return;
        };
        match kind {
            "ready" => {
                preview.host.ready = true;
                let path = preview.path.clone();
                let payload = self.preview_json(&path);
                if let Some(p) = &self.preview {
                    p.host.post_json(&payload);
                }
            }
            "drawn" => {
                if let Some(p) = self.preview.as_mut().filter(|p| !p.host.drawn) {
                    p.host.drawn = true;
                    p.host.reveal();
                }
            }
            "close" => self.close_preview("its page"),
            "open" => {
                let path = preview.path.clone();
                self.close_preview("opened");
                // The generic launch of a path: the shell opens it as a double-click would.
                let at = self.control.hwnd();
                let owner = super::items::open_owner(at, None);
                let _sta = pecofence_platform::com::OleGuard::init();
                let _ = pecofence_platform::shell::shell_execute(&path, None, Some(owner.hwnd()));
            }
            _ => {}
        }
    }

    /// What the preview's page draws: the picture as a data URI, the text, the facts and
    /// whether a program can open it.
    fn preview_json(&self, path: &Path) -> String {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let meta = std::fs::metadata(path).ok();
        let mut facts: Vec<(String, String)> = Vec::new();
        facts.push(("类型".into(), self.kind_label(&ext)));
        if let Some(m) = &meta {
            if m.is_file() {
                facts.push(("大小".into(), human_size(m.len())));
            }
            if let Ok(modified) = m.modified() {
                facts.push((
                    "修改日期".into(),
                    pecofence_platform::fileinfo::format_local_datetime(
                        modified
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis() as i64)
                            .unwrap_or(0),
                    ),
                ));
            }
        }
        if let Some(dir) = path.parent() {
            facts.push(("位置".into(), dir.to_string_lossy().into_owned()));
        }
        let (image, text, code, note) = if meta.as_ref().is_some_and(|m| m.is_dir()) {
            (
                None,
                None,
                false,
                Some("文件夹：用默认程序打开，或在栅栏里双击"),
            )
        } else if IMAGE_EXTS.contains(&ext.as_str()) {
            match picture_data_uri(path) {
                Some(uri) => (Some(uri), None, false, None),
                None => (None, None, false, Some("这张图片读不出来")),
            }
        } else if TEXT_EXTS.contains(&ext.as_str()) {
            match read_text(path) {
                Some(t) => (None, Some(t), true, None),
                None => (None, None, false, Some("这个文件读不出来，或者不是文本")),
            }
        } else {
            (None, None, false, None)
        };
        let [r, g, b] = self.ctx.theme.borrow().accent_rgb8();
        let accent = format!("#{r:02X}{g:02X}{b:02X}");
        serde_json::json!({
            "type": "preview",
            "name": name,
            "kindLabel": "",
            "image": image,
            "text": text,
            "code": code,
            "note": note,
            "openable": meta.is_some(),
            "meta": facts,
            "light": self.theme_mode != ThemeMode::Dark,
            "accent": accent,
        })
        .to_string()
    }

    fn kind_label(&self, ext: &str) -> String {
        if IMAGE_EXTS.contains(&ext) {
            pecofence_core::i18n::text("图片").to_string()
        } else if TEXT_EXTS.contains(&ext) {
            pecofence_core::i18n::text("文本").to_string()
        } else if ext.is_empty() {
            pecofence_core::i18n::text("文件").to_string()
        } else {
            ext.to_ascii_uppercase()
        }
    }
}

/// `data:image/...;base64,...` for a picture file, or None when it cannot be read or is too
/// big for the page (16 MB; a bigger picture is opened with its program instead).
fn picture_data_uri(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > 16 << 20 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let mime = match path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("ico") => "image/x-icon",
        Some("tif" | "tiff") => "image/tiff",
        Some("avif") => "image/avif",
        _ => "image/jpeg",
    };
    Some(format!(
        "data:{mime};base64,{}",
        pecofence_core::page_csp::base64(&bytes)
    ))
}

/// The first `TEXT_LIMIT` bytes of a text file, as text (invalid sequences are replaced).
fn read_text(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    let mut limited = (&mut file).take(TEXT_LIMIT);
    limited.read_to_end(&mut buf).ok()?;
    if buf.iter().take(4096).any(|b| *b == 0) {
        return None;
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit + 1 < UNITS.len() {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_as_people_read_them() {
        assert_eq!(human_size(900), "900 B");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(3 << 20), "3.0 MB");
    }

    #[test]
    fn a_text_file_is_read_and_a_binary_one_is_not() {
        let dir = std::env::temp_dir().join("pecofence-preview-test");
        let _ = std::fs::create_dir_all(&dir);
        let text = dir.join("note.txt");
        std::fs::write(&text, "hello 你好").unwrap();
        assert_eq!(read_text(&text).as_deref(), Some("hello 你好"));
        let binary = dir.join("data.bin");
        std::fs::write(&binary, [0u8, 1, 2, 3]).unwrap();
        assert!(read_text(&binary).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
