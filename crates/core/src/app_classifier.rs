//! Deterministic App & File structure classifier.
//!
//! This module never calls AI/VLM/Ollama: it reads the four real layers Windows gives us and
//! maps an item to the best matching fence by a fixed set of multilingual synonyms.
//!
//!   1. `.lnk` / `.url` target, arguments and working directory (read by the platform layer and
//!      handed in through [`ClassifyInput`]); launcher wrappers such as `Update.exe --processStart`,
//!      `steam://rungameid/…`, `epicgames://…` or `javaw.exe -jar …` are unwrapped here.
//!   2. PE version metadata (`CompanyName`, `ProductName`, `FileDescription`,
//!      `OriginalFilename`) read with Win32 `GetFileVersionInfoW` in the platform layer.
//!   3. The install / `Start Menu\Programs` tree, matched against known vendor folders
//!      (`\Steam\steamapps\`, `\Riot Games\`, `\Microsoft VS Code\`, …).
//!   4. A multilingual synonym matcher (English / Vietnamese / Simplified Chinese) with a
//!      confidence score and a fallback chain to the nearest existing fence.

use serde::{Deserialize, Serialize};

/// Every input layer the classifier may look at for one item.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassifyInput {
    /// Display / file name (`Visual Studio Code`, `Steam.lnk`).
    pub file_name: String,
    /// Lower-case extension with the dot (`.lnk`, `.pdf`), empty when unknown.
    pub ext: String,
    /// Resolved `.lnk` target path or `.url` address.
    pub target: Option<String>,
    /// `.lnk` arguments (`--processStart Game.exe`).
    pub arguments: Option<String>,
    /// `.lnk` working directory.
    pub working_dir: Option<String>,
    /// PE `CompanyName`.
    pub company: Option<String>,
    /// PE `ProductName`.
    pub product: Option<String>,
    /// PE `FileDescription`.
    pub description: Option<String>,
    /// PE `OriginalFilename`.
    pub original_filename: Option<String>,
    /// AppUserModelID (`Company.Product.App`), when the shortcut carries one.
    pub app_user_model_id: Option<String>,
    /// Install directory or any path known to point inside the app's folder tree.
    pub install_path: Option<String>,
    pub is_folder: bool,
}

/// The theme a classified item belongs to; each maps onto zero or more user fences by title.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Development,
    Browsers,
    Ai,
    Communication,
    Games,
    Media,
    Office,
    Utilities,
    Downloads,
    Documents,
    Images,
    Music,
    Video,
    Other,
}

impl Category {
    /// Stable short key, used in the CLI's `organize` output and in tests.
    pub fn key(self) -> &'static str {
        match self {
            Self::Development => "development",
            Self::Browsers => "browsers",
            Self::Ai => "ai",
            Self::Communication => "communication",
            Self::Games => "games",
            Self::Media => "media",
            Self::Office => "office",
            Self::Utilities => "utilities",
            Self::Downloads => "downloads",
            Self::Documents => "documents",
            Self::Images => "images",
            Self::Music => "music",
            Self::Video => "video",
            Self::Other => "other",
        }
    }

    /// The category to fall back to when no fence names this one directly: the nearest broader
    /// theme, or `None` when there is none (the item then stays where it is).
    fn fallback(self) -> Option<Category> {
        match self {
            Self::Development => Some(Self::Office),
            Self::Ai => Some(Self::Browsers),
            Self::Browsers => Some(Self::Utilities),
            Self::Communication => Some(Self::Browsers),
            Self::Documents => Some(Self::Office),
            Self::Images | Self::Music | Self::Video => Some(Self::Media),
            Self::Media => Some(Self::Utilities),
            Self::Games | Self::Office | Self::Utilities | Self::Downloads | Self::Other => None,
        }
    }

    /// Substrings (already lower-case) a fence title may contain to claim this category.
    fn title_synonyms(self) -> &'static [&'static str] {
        match self {
            Self::Development => &[
                "dev",
                "develop",
                "code",
                "program",
                "project",
                "terminal",
                "lập trình",
                "phát triển",
                "开发",
                "编程",
            ],
            Self::Browsers => &["browser", "web", "internet", "trình duyệt", "浏览"],
            Self::Ai => &["ai", "artificial", "trí tuệ", "智能"],
            Self::Communication => &[
                "chat",
                "communicat",
                "message",
                "zalo",
                "discord",
                "trò chuyện",
                "聊天",
                "通讯",
            ],
            Self::Games => &[
                "game",
                "gaming",
                "trò chơi",
                "giải trí",
                "entertainment",
                "娱乐",
                "游戏",
            ],
            Self::Media => &["media", "phương tiện", "媒体"],
            Self::Office => &[
                "study",
                "work",
                "office",
                "product",
                "học",
                "công việc",
                "学习",
                "工作",
                "办公",
            ],
            Self::Utilities => &[
                "app",
                "system",
                "tool",
                "utility",
                "ứng dụng",
                "hệ thống",
                "应用",
                "系统",
                "工具",
            ],
            Self::Downloads => &["download", "temp", "tải về", "下载", "临时"],
            Self::Documents => &["document", "doc", "tài liệu", "文档"],
            Self::Images => &["image", "photo", "picture", "hình", "图片", "照片"],
            Self::Music => &["music", "audio", "nhạc", "音乐"],
            Self::Video => &["video", "phim", "视频"],
            Self::Other => &[],
        }
    }
}

/// A classification with its confidence in `0.0..=1.0` and a short human reason.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Classification {
    pub category: Category,
    pub confidence: f32,
    pub reason: String,
}

impl Category {
    fn category_serde_key(self) -> &'static str {
        self.key()
    }
}

// serde for `Category` as its stable string key (keeps the CLI JSON readable).
impl Serialize for Category {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.category_serde_key())
    }
}

impl<'de> Deserialize<'de> for Category {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let key = String::deserialize(deserializer)?;
        Ok(match key.as_str() {
            "development" => Self::Development,
            "browsers" => Self::Browsers,
            "ai" => Self::Ai,
            "communication" => Self::Communication,
            "games" => Self::Games,
            "media" => Self::Media,
            "office" => Self::Office,
            "utilities" => Self::Utilities,
            "downloads" => Self::Downloads,
            "documents" => Self::Documents,
            "images" => Self::Images,
            "music" => Self::Music,
            "video" => Self::Video,
            _ => Self::Other,
        })
    }
}

/// Known install-tree tokens (lower-case) and the category they prove; a hit is high confidence.
const PATH_TOKENS: &[(&str, Category)] = &[
    ("\\steam\\steamapps\\", Category::Games),
    ("\\riot games\\", Category::Games),
    ("\\epic games\\", Category::Games),
    ("\\roblox", Category::Games),
    ("\\battle.net\\", Category::Games),
    ("\\gog galaxy\\", Category::Games),
    ("\\ubisoft\\", Category::Games),
    ("\\electronic arts\\", Category::Games),
    ("\\microsoft vs code\\", Category::Development),
    ("\\visual studio\\", Category::Development),
    ("\\jetbrains\\", Category::Development),
    ("\\github desktop\\", Category::Development),
    ("\\git\\", Category::Development),
    ("\\docker\\", Category::Development),
    ("\\nodejs\\", Category::Development),
    ("\\python", Category::Development),
    ("\\android studio\\", Category::Development),
    ("\\antigravity\\", Category::Development),
    ("\\google\\chrome\\", Category::Browsers),
    ("\\microsoft\\edge\\", Category::Browsers),
    ("\\mozilla firefox\\", Category::Browsers),
    ("\\bravesoftware\\", Category::Browsers),
    ("\\opera\\", Category::Browsers),
    ("\\coccoc\\", Category::Browsers),
    ("\\onlyoffice\\", Category::Office),
    ("\\microsoft office\\", Category::Office),
    ("\\libreoffice\\", Category::Office),
    ("\\discord\\", Category::Communication),
    ("\\zalo\\", Category::Communication),
    ("\\telegram", Category::Communication),
    ("\\slack\\", Category::Communication),
    ("\\nvidia corporation\\", Category::Utilities),
    ("\\revo uninstaller\\", Category::Utilities),
    ("\\everything\\", Category::Utilities),
    ("\\proton\\vpn\\", Category::Utilities),
    ("\\malwarebytes\\", Category::Utilities),
    ("\\lm studio\\", Category::Ai),
    ("\\ollama\\", Category::Ai),
];

/// A company / product name (lower-case) that names its theme regardless of the fence titles.
const VENDOR_NAMES: &[(&str, Category)] = &[
    ("microsoft corporation", Category::Utilities),
    ("google llc", Category::Browsers),
    ("mozilla", Category::Browsers),
    ("jetbrains", Category::Development),
    ("steam", Category::Games),
    ("valve", Category::Games),
    ("riot games", Category::Games),
    ("discord inc", Category::Communication),
    ("spotify", Category::Media),
    ("onlyoffice", Category::Office),
];

fn haystack(input: &ClassifyInput) -> String {
    let mut s = String::new();
    let mut push = |v: &str| {
        if !v.is_empty() {
            s.push_str(&v.to_lowercase());
            s.push(' ');
        }
    };
    push(&input.file_name);
    for part in [
        input.target.as_deref(),
        input.arguments.as_deref(),
        input.working_dir.as_deref(),
        input.company.as_deref(),
        input.product.as_deref(),
        input.description.as_deref(),
        input.original_filename.as_deref(),
        input.app_user_model_id.as_deref(),
        input.install_path.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        push(part);
    }
    s
}

/// The last path component of `p` (`…\Microsoft VS Code\Code.exe` → `Code.exe`), lower-cased.
fn basename(p: &str) -> &str {
    p.rsplit(['\\', '/']).next().unwrap_or(p)
}

/// The name-ish fields only, without install paths (which contain `Program Files` and would
/// otherwise trip the `program`/`code` synonyms). Used by the synonym matcher.
fn name_haystack(input: &ClassifyInput) -> String {
    let mut s = String::new();
    let mut push = |v: &str| {
        if !v.is_empty() {
            s.push_str(&v.to_lowercase());
            s.push(' ');
        }
    };
    push(&input.file_name);
    for part in [
        input.product.as_deref(),
        input.description.as_deref(),
        input.original_filename.as_deref(),
        input.company.as_deref(),
        input.app_user_model_id.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        push(part);
    }
    if let Some(target) = input.target.as_deref() {
        push(basename(target));
    }
    if let Some(dir) = input.working_dir.as_deref() {
        push(basename(dir));
    }
    s
}

/// Unwraps well-known launcher wrappers in the target/arguments so the real program's name is
/// what the synonyms see: `Update.exe --processStart Game.exe`, `steam://rungameid/…`,
/// `epicgames://…`, `javaw.exe -jar App.jar`.
fn unwrap_launchers(input: &ClassifyInput) -> Option<(Category, &'static str)> {
    let target = input.target.as_deref().unwrap_or("").to_lowercase();
    let args = input.arguments.as_deref().unwrap_or("").to_lowercase();
    if target.starts_with("steam://") {
        return Some((Category::Games, "steam:// launcher"));
    }
    if target.starts_with("epicgames://") {
        return Some((Category::Games, "epicgames:// launcher"));
    }
    if target.contains("riotclient") || target.contains("riot client") {
        return Some((Category::Games, "Riot Client"));
    }
    if target.ends_with("update.exe") && args.contains("--processstart") {
        // Squirrel launcher (Discord, Teams, …): the process it starts names the app.
        let name = args
            .split("--processstart")
            .nth(1)
            .unwrap_or("")
            .trim()
            .trim_matches('"')
            .to_lowercase();
        if name.contains("discord") {
            return Some((Category::Communication, "Squirrel → Discord"));
        }
        if name.contains("slack") || name.contains("teams") {
            return Some((Category::Communication, "Squirrel → chat"));
        }
        if name.contains("code") {
            return Some((Category::Development, "Squirrel → editor"));
        }
    }
    if target.ends_with("javaw.exe") && args.contains("-jar") {
        // A JAR app: fall back to its file name; nothing more is known here.
        return None;
    }
    None
}

/// Classifies one item. Deterministic; the same input always yields the same answer.
pub fn classify(input: &ClassifyInput) -> Classification {
    if input.is_folder {
        return Classification {
            category: Category::Other,
            confidence: 0.0,
            reason: "folder".into(),
        };
    }
    if let Some((category, reason)) = unwrap_launchers(input) {
        return Classification {
            category,
            confidence: 0.9,
            reason: reason.into(),
        };
    }
    let hay = haystack(input);

    // Layer 3: a known install-tree token.
    for (token, category) in PATH_TOKENS {
        if hay.contains(token) {
            return Classification {
                category: *category,
                confidence: 0.95,
                reason: format!("path {token}"),
            };
        }
    }
    // Layer 2: PE metadata that names a known vendor.
    let vendor = [input.company.as_deref(), input.product.as_deref()]
        .into_iter()
        .flatten()
        .map(str::to_lowercase)
        .collect::<Vec<_>>();
    for (name, category) in VENDOR_NAMES {
        if vendor.iter().any(|v| v == name) {
            return Classification {
                category: *category,
                confidence: 0.9,
                reason: format!("vendor {name}"),
            };
        }
    }
    // Layer 4: synonyms against the name-ish fields (name, target's base name, metadata).
    let hay = name_haystack(input);
    let mut best: Option<(Category, f32, String)> = None;
    for category in [
        Category::Development,
        Category::Browsers,
        Category::Ai,
        Category::Communication,
        Category::Games,
        Category::Office,
        Category::Utilities,
        Category::Downloads,
    ] {
        for syn in category.title_synonyms() {
            if !syn.is_empty() && hay.contains(syn) {
                let score = 0.7;
                if best.as_ref().is_none_or(|(_, s, _)| score > *s) {
                    best = Some((category, score, format!("name {syn}")));
                }
                break;
            }
        }
    }
    if let Some((category, confidence, reason)) = best {
        return Classification {
            category,
            confidence,
            reason,
        };
    }
    // File-type categories from the extension.
    classify_extension(&input.ext, &input.file_name).unwrap_or(Classification {
        category: Category::Other,
        confidence: 0.0,
        reason: "unrecognized".into(),
    })
}

/// Documents / images / music / video / downloads from the extension, when it is a plain file.
pub fn classify_extension(ext: &str, file_name: &str) -> Option<Classification> {
    let ext = ext.to_lowercase();
    let e = ext.trim_start_matches('.');
    let (category, why) = match e {
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "rtf" | "csv"
        | "odt" | "ods" | "odp" | "md" => (Category::Documents, "document extension"),
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "tif" | "tiff" | "heic" => {
            (Category::Images, "image extension")
        }
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" => {
            (Category::Music, "music extension")
        }
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" => {
            (Category::Video, "video extension")
        }
        "zip" | "rar" | "7z" | "tar" | "gz" | "iso" | "msi" | "msix" | "appx" | "exe" => {
            (Category::Downloads, "archive/installer extension")
        }
        _ => {
            // A `.crdownload`/`.part` download in flight, or nothing recognizable.
            if pecofence_ext::is_partial(file_name) {
                (Category::Downloads, "partial download")
            } else {
                return None;
            }
        }
    };
    Some(Classification {
        category,
        confidence: 0.5,
        reason: why.into(),
    })
}

/// Small helpers that keep the extension test readable without pulling in the rules crate.
mod pecofence_ext {
    pub fn is_partial(file_name: &str) -> bool {
        let f = file_name.to_lowercase();
        [
            ".crdownload",
            ".part",
            ".partial",
            ".download",
            ".opdownload",
        ]
        .iter()
        .any(|ext| f.ends_with(ext))
    }
}

/// Picks the fence whose title names `category` best, walking the fallback chain when none does.
/// Returns the fence id and the number of title hits (higher is surer), or `None`.
pub fn best_fence(
    category: Category,
    fences: impl IntoIterator<Item = (uuid::Uuid, String)>,
) -> Option<(uuid::Uuid, u32)> {
    let fences: Vec<(uuid::Uuid, String)> = fences
        .into_iter()
        .map(|(id, title)| (id, title.to_lowercase()))
        .collect();
    let mut current = Some(category);
    while let Some(cat) = current {
        let mut best: Option<(uuid::Uuid, u32)> = None;
        let synonyms = cat.title_synonyms();
        for (id, lower) in &fences {
            let hits = synonyms.iter().filter(|s| lower.contains(*s)).count() as u32;
            if hits > 0 && best.as_ref().is_none_or(|(_, b)| hits > *b) {
                best = Some((*id, hits));
            }
        }
        if best.is_some() {
            return best;
        }
        current = cat.fallback();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(name: &str, target: &str) -> ClassifyInput {
        ClassifyInput {
            file_name: name.into(),
            target: Some(target.into()),
            ..Default::default()
        }
    }

    #[test]
    fn dev_editors_and_terminals_read_as_development() {
        let vs = classify(&input(
            "Visual Studio Code",
            r"C:\Users\me\AppData\Local\Programs\Microsoft VS Code\Code.exe",
        ));
        assert_eq!(vs.category, Category::Development);
        assert!(vs.confidence >= 0.9);
        let git = classify(&input("Git Bash", r"C:\Program Files\Git\git-bash.exe"));
        assert_eq!(git.category, Category::Development);
        let terminal = classify(&input("Windows Terminal", "wt.exe"));
        assert_eq!(terminal.category, Category::Development);
    }

    #[test]
    fn browsers_match_their_install_tree() {
        let chrome = classify(&input(
            "Google Chrome",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        ));
        assert_eq!(chrome.category, Category::Browsers);
        let edge = classify(&input(
            "Microsoft Edge",
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        ));
        assert_eq!(edge.category, Category::Browsers);
    }

    #[test]
    fn launchers_are_unwrapped() {
        let steam = classify(&input("Drunken Goddess", "steam://rungameid/12345"));
        assert_eq!(steam.category, Category::Games);
        let mut discord = input("Discord", r"C:\Users\me\AppData\Local\Discord\Update.exe");
        discord.arguments = Some("--processStart Discord.exe".into());
        assert_eq!(classify(&discord).category, Category::Communication);
    }

    #[test]
    fn plain_files_classify_by_extension() {
        let mut pdf = ClassifyInput::default();
        pdf.file_name = "Report.pdf".into();
        pdf.ext = ".pdf".into();
        assert_eq!(classify(&pdf).category, Category::Documents);
        let mut zip = ClassifyInput::default();
        zip.file_name = "backup.zip".into();
        zip.ext = ".zip".into();
        assert_eq!(classify(&zip).category, Category::Downloads);
        let mut png = ClassifyInput::default();
        png.file_name = "shot.png".into();
        png.ext = ".png".into();
        assert_eq!(classify(&png).category, Category::Images);
    }

    #[test]
    fn best_fence_names_the_category_then_falls_back() {
        let dev = uuid::Uuid::from_u128(1);
        let apps = uuid::Uuid::from_u128(2);
        let list = || {
            vec![
                (dev, "Dev & Projects".to_string()),
                (apps, "Apps & System".to_string()),
            ]
        };
        // A dev item goes to the dev fence…
        assert_eq!(
            best_fence(Category::Development, list()).map(|(id, _)| id),
            Some(dev)
        );
        // …a browser item has no browser fence, so it falls back to Apps & System.
        assert_eq!(
            best_fence(Category::Browsers, list()).map(|(id, _)| id),
            Some(apps)
        );
        // When neither the category nor a fallback is named, None.
        assert_eq!(best_fence(Category::Games, list()), None);
    }
}
