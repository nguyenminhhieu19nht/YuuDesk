//! 速览 (Space preview): PecoFence's own preview window, shown when Space is pressed on a
//! focused item and neither Seer nor QuickLook runs (`fence_window::handler::keyboard`). It
//! shows pictures, text and code, the file's facts, and a way to open the file with its program;
//! a kind it does not draw says so and offers that. Everything is read locally, offline.
//!
//! The window is the settings host's page machinery (`crate::settings_host::SettingsHost`) with
//! `ui/preview.html`. The page can pull only this picture and submit an encoded copy. The
//! native folder picker and the host, never a page-provided path, determine where that goes.

use super::*;
use crate::settings_host::{HostKind, SettingsHost};
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// The window while it is open.
pub(super) struct Preview {
    pub(super) host: SettingsHost,
    /// What it shows: pressing Space on the same item closes it again.
    pub(super) path: PathBuf,
    session: String,
    source: Option<Picture>,
    editable: bool,
    export: Option<Export>,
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
                self.preview = Some(Preview {
                    host,
                    path,
                    session: uuid::Uuid::new_v4().to_string(),
                    source: None,
                    editable: false,
                    export: None,
                });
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
        if json.len() > CHUNK * 2 + 1024 {
            return;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
            return;
        };
        let Some(kind) = v.get("type").and_then(|t| t.as_str()) else {
            return;
        };
        let Some(preview) = self.preview.as_mut() else {
            return;
        };
        if kind != "ready" && v["session"].as_str() != Some(preview.session.as_str()) {
            return;
        }
        match kind {
            "ready" if !preview.host.ready => {
                preview.host.ready = true;
                let path = preview.path.clone();
                let session = preview.session.clone();
                let (payload, image) = self.preview_json(&path, &session);
                if let Some(p) = &mut self.preview {
                    p.source = image;
                    p.host.post_json(&payload);
                }
            }
            "readImage" => preview.read_image(),
            "export" if preview.editable => preview.export_chunk(&v),
            "abortExport" => preview.export = None,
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

    /// Only small metadata crosses in this message. The page requests the picture in pieces.
    fn preview_json(&self, path: &Path, session: &str) -> (String, Option<Picture>) {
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
            match Picture::open(path, &ext) {
                Ok(image) => (Some(image), None, false, None),
                Err(note) => (None, None, false, Some(note)),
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
        let payload = json!({
            "type": "preview",
            "session": session,
            "name": name,
            "image": image.as_ref().map(|i| json!({"mime": i.mime, "size": i.remaining})),
            "text": text,
            "code": code,
            "note": note,
            "openable": meta.is_some(),
            "meta": facts,
            "light": self.theme_mode != ThemeMode::Dark,
            "accent": accent,
        })
        .to_string();
        (payload, image)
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

// One message in flight at a time: no full-image base64 or UTF-16 copy in either process.
const CHUNK: usize = 384 * 1024;
const IMAGE_LIMIT: usize = 64 << 20;

struct Picture {
    file: std::fs::File,
    remaining: usize,
    mime: &'static str,
}

impl Picture {
    fn open(path: &Path, ext: &str) -> std::result::Result<Self, &'static str> {
        let bad = "这张图片读不出来";
        let file = std::fs::File::open(path).map_err(|_| bad)?;
        let meta = file.metadata().map_err(|_| bad)?;
        if !meta.is_file() || meta.len() == 0 {
            return Err(bad);
        }
        if meta.len() > IMAGE_LIMIT as u64 {
            return Err("图片超过 64 MB，请用默认程序打开。");
        }
        let mime = match ext {
            "png" => "image/png",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "bmp" => "image/bmp",
            "ico" => "image/x-icon",
            "tif" | "tiff" => "image/tiff",
            "avif" => "image/avif",
            _ => "image/jpeg",
        };
        Ok(Self {
            file,
            remaining: meta.len() as usize,
            mime,
        })
    }

    fn next(&mut self) -> io::Result<String> {
        let mut bytes = vec![0; self.remaining.min(CHUNK)];
        self.file.read_exact(&mut bytes)?;
        self.remaining -= bytes.len();
        Ok(pecofence_core::page_csp::base64(&bytes))
    }
}

impl Preview {
    fn read_image(&mut self) {
        let Some(mut image) = self.source.take() else {
            return;
        };
        let data = image.next().ok();
        if data.is_some() {
            if image.remaining > 0 {
                self.source = Some(image);
            } else {
                self.editable = true;
            }
        }
        self.host
            .post_json(&json!({"type":"imageChunk", "data":data}).to_string());
    }

    fn export_chunk(&mut self, request: &Value) {
        let mut reply = json!({"type":"exportResult", "status":"error"});
        if let Some(export) = Export::append(self.export.take(), request) {
            if export.bytes.len() < export.size {
                reply = json!({"type":"exportNext", "offset":export.bytes.len()});
                self.export = Some(export);
            } else if export.matches_format() {
                let title = pecofence_core::i18n::text("选择保存图片副本的文件夹");
                match pecofence_platform::filedialog::pick_folder(Some(self.host.hwnd()), title) {
                    Ok(Some(folder)) => match export.save_in(&folder, &self.path) {
                        Ok(name) => {
                            reply = json!({"type":"exportResult", "status":"saved", "name":name})
                        }
                        Err(e) => tracing::warn!(error = %e, "preview copy could not be saved"),
                    },
                    Ok(None) => reply["status"] = json!("cancelled"),
                    Err(e) => tracing::warn!(error = %e, "preview folder picker failed"),
                }
            }
        }
        self.host.post_json(&reply.to_string());
    }
}

/// Buffer only encoded bytes; a cancellation, bad chunk or closed window leaves no partial file.
struct Export {
    ext: &'static str,
    size: usize,
    bytes: Vec<u8>,
}

impl Export {
    fn append(current: Option<Self>, request: &Value) -> Option<Self> {
        let size = usize::try_from(request["size"].as_u64()?).ok()?;
        let ext = match request["mime"].as_str()? {
            "image/png" => "png",
            "image/jpeg" => "jpg",
            "image/webp" => "webp",
            _ => return None,
        };
        if !(12..=IMAGE_LIMIT).contains(&size) {
            return None;
        }
        let mut out = current.unwrap_or_else(|| Self {
            ext,
            size,
            bytes: Vec::new(),
        });
        if request["offset"].as_u64()? != out.bytes.len() as u64
            || out.size != size
            || out.ext != ext
        {
            return None;
        }
        let expected = (size - out.bytes.len()).min(CHUNK);
        let data = request["data"].as_str()?;
        if data.len() != expected.div_ceil(3) * 4 {
            return None;
        }
        let bytes = pecofence_core::folder_write::decode_base64(data)?;
        if bytes.len() != expected {
            return None;
        }
        out.bytes.try_reserve_exact(size - out.bytes.len()).ok()?;
        out.bytes.extend(bytes);
        Some(out)
    }

    fn matches_format(&self) -> bool {
        let data = &self.bytes;
        match self.ext {
            "png" => {
                data.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
                    && data.ends_with(b"IEND\xaeB`\x82")
            }
            "jpg" => data.starts_with(b"\xff\xd8\xff") && data.ends_with(b"\xff\xd9"),
            "webp" => {
                data.starts_with(b"RIFF")
                    && data.get(4..8) == Some(&((self.size - 8) as u32).to_le_bytes()[..])
                    && data.get(8..15) == Some(b"WEBPVP8")
            }
            _ => false,
        }
    }

    fn save_in(&self, folder: &Path, original: &Path) -> io::Result<String> {
        // A single safe component, even for an ADS, a device name or a very long source name.
        let stem: String = original
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
            .take(85)
            .collect();
        let stem = if stem.trim().is_empty() {
            "Image"
        } else {
            stem.trim()
        };
        for index in 1..=999 {
            let suffix = if index == 1 {
                String::new()
            } else {
                format!(" ({index})")
            };
            let name = format!("{stem} - Edit{suffix}.{}", self.ext);
            let path = folder.join(&name);
            match std::fs::File::create_new(&path) {
                Ok(mut file) => {
                    if let Err(error) = file.write_all(&self.bytes).and_then(|_| file.sync_all()) {
                        drop(file);
                        let _ = std::fs::remove_file(path);
                        return Err(error);
                    }
                    return Ok(name);
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }
}

/// The first `TEXT_LIMIT` bytes of a text file, as text (invalid sequences are replaced).
fn read_text(path: &Path) -> Option<String> {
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
    fn picture_stream_round_trips_to_unique_copies_only() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&dir).unwrap();
        let source = dir.join("Đà Lạt.jpg");
        let mut bytes = vec![0xff, 0xd8, 0xff];
        bytes.resize(CHUNK + 3, 1);
        bytes.extend([0xff, 0xd9]);
        std::fs::write(&source, &bytes).unwrap();
        let mut picture = Picture::open(&source, "jpg").unwrap();
        let mut upload = None;
        while picture.remaining > 0 {
            let offset = bytes.len() - picture.remaining;
            let request = json!({"mime":picture.mime,"size":bytes.len(),"offset":offset,
                "data":picture.next().unwrap(),"path":"../ignore.exe"});
            upload = Export::append(upload, &request);
            assert!(upload.is_some());
        }
        drop(picture);
        let upload = upload.unwrap();
        assert!(upload.matches_format());
        let first = dir.join(upload.save_in(&dir, &source).unwrap());
        assert_eq!(first, dir.join("Đà Lạt - Edit.jpg"));
        std::fs::write(&first, b"keep me").unwrap();
        let second = dir.join(upload.save_in(&dir, &source).unwrap());
        assert_eq!(std::fs::read(&source).unwrap(), bytes);
        assert_eq!(std::fs::read(first).unwrap(), b"keep me");
        assert_eq!(std::fs::read(second).unwrap(), bytes);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rejects_bad_export_protocol_and_mismatched_format() {
        let request = json!({"mime":"image/png","size":12,"offset":0,"data":"AAAAAAAAAAAAAAAA"});
        assert!(!Export::append(None, &request).unwrap().matches_format());
        for (field, value) in [
            ("mime", json!("image/svg+xml")),
            ("mime", json!("../escape.jpg")),
            ("offset", json!(1)),
            ("data", json!("!AAAAAAAAAAAAAAA")),
            ("size", json!(13)),
            ("size", json!(IMAGE_LIMIT + 1)),
        ] {
            let mut bad = request.clone();
            bad[field] = value;
            assert!(Export::append(None, &bad).is_none());
        }
    }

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
