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
            Self::Documents => Some(Self::Office),
            Self::Images | Self::Music | Self::Video => Some(Self::Media),
            _ => None,
        }
    }

    /// Whole words or phrases in a normalized title.
    fn title_synonyms(self) -> &'static [&'static str] {
        match self {
            Self::Development => &[
                "dev",
                "development",
                "developer",
                "developers",
                "coding",
                "programming",
                "ide",
                "code",
                "project",
                "terminal",
                "lap trinh",
                "phat trien",
                "开发",
                "编程",
            ],
            Self::Browsers => &["browser", "web", "internet", "trinh duyet", "浏览"],
            Self::Ai => &["ai", "artificial intelligence", "tri tue", "智能"],
            Self::Communication => &[
                "chat",
                "communication",
                "social",
                "messaging",
                "lien lac",
                "mang xa hoi",
                "nhan tin",
                "message",
                "zalo",
                "discord",
                "tro chuyen",
                "聊天",
                "通讯",
            ],
            Self::Games => &[
                "game",
                "gaming",
                "tro choi",
                "giai tri",
                "entertainment",
                "娱乐",
                "游戏",
            ],
            Self::Media => &[
                "media",
                "multimedia",
                "design",
                "creative",
                "phuong tien",
                "do hoa",
                "thiet ke",
                "媒体",
                "设计",
            ],
            Self::Office => &[
                "study",
                "work",
                "office",
                "productivity",
                "hoc",
                "cong viec",
                "van phong",
                "学习",
                "工作",
                "办公",
            ],
            Self::Utilities => &[
                "system",
                "tool",
                "utility",
                "utilities",
                "tien ich",
                "cong cu",
                "he thong",
                "系统",
                "工具",
            ],
            Self::Downloads => &["download", "temp", "tai ve", "下载", "临时"],
            Self::Documents => &["document", "doc", "tai lieu", "文档"],
            Self::Images => &["image", "photo", "picture", "hinh", "anh", "图片", "照片"],
            Self::Music => &["music", "audio", "nhac", "音乐"],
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
    for part in [
        input.target.as_deref(),
        input.working_dir.as_deref(),
        input.install_path.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        push(part);
    }
    s.replace('/', "\\")
}

fn normalized(text: &str) -> String {
    let mut words = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ'
            | 'ẩ' | 'ẫ' | 'ậ' => 'a',
            'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => {
                'e'
            }
            'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
            'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ'
            | 'ở' | 'ỡ' | 'ợ' => 'o',
            'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => {
                'u'
            }
            'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
            'đ' => 'd',
            '\u{300}'..='\u{36f}' => continue,
            c if c.is_alphanumeric() => c,
            _ if words.is_empty() || words.ends_with(' ') => continue,
            _ => ' ',
        };
        words.push(c);
    }
    words.trim_end().to_owned()
}

fn matches_term(text: &str, term: &str) -> bool {
    if !term.is_ascii() {
        return text.contains(term);
    }
    text.match_indices(term).any(|(at, _)| {
        let tail = &text[at + term.len()..];
        (at == 0 || text.as_bytes()[at - 1] == b' ')
            && (tail.is_empty()
                || tail.starts_with(' ')
                || (term.len() >= 3 && (tail == "s" || tail.starts_with("s "))))
    })
}

const PRODUCTS: &[(Category, &[&str])] = &[
    (
        Category::Ai,
        &[
            "chatgpt",
            "openai",
            "claude",
            "gemini",
            "deepseek",
            "copilot",
            "ollama",
            "lm studio",
            "perplexity",
        ],
    ),
    (
        Category::Development,
        &[
            "visual studio",
            "vscode",
            "github",
            "git bash",
            "gitlab",
            "jetbrains",
            "pycharm",
            "intellij",
            "docker",
            "postman",
            "android studio",
            "cursor",
            "sublime text",
            "powershell",
            "opencode",
        ],
    ),
    (
        Category::Communication,
        &[
            "discord",
            "telegram",
            "slack",
            "teams",
            "zoom",
            "zalo",
            "whatsapp",
            "wechat",
            "messenger",
            "skype",
            "signal",
            "outlook",
            "thunderbird",
            "gmail",
            "facebook",
        ],
    ),
    (
        Category::Games,
        &[
            "steam",
            "epic games",
            "epicgameslauncher",
            "riot client",
            "roblox",
            "minecraft",
            "valorant",
            "battle net",
            "xbox",
            "garena",
        ],
    ),
    (
        Category::Office,
        &[
            "excel",
            "winword",
            "microsoft word",
            "powerpoint",
            "powerpnt",
            "onenote",
            "notion",
            "obsidian",
            "libreoffice",
            "wps office",
            "google docs",
        ],
    ),
    (
        Category::Media,
        &[
            "spotify",
            "vlc",
            "obs studio",
            "obs64",
            "photoshop",
            "illustrator",
            "premiere pro",
            "capcut",
            "figma",
            "canva",
            "blender",
            "audacity",
            "youtube",
            "davinci resolve",
        ],
    ),
    (
        Category::Browsers,
        &[
            "chrome",
            "microsoft edge",
            "msedge",
            "firefox",
            "brave",
            "vivaldi",
            "coc coc",
            "coccoc",
            "opera",
        ],
    ),
    (
        Category::Utilities,
        &[
            "7 zip",
            "winrar",
            "everything",
            "powertoys",
            "unikey",
            "evkey",
            "sharex",
            "anydesk",
            "teamviewer",
        ],
    ),
];

fn product(text: &str) -> Option<Category> {
    PRODUCTS
        .iter()
        .find(|(_, names)| names.iter().any(|n| matches_term(text, n)))
        .map(|(cat, _)| *cat)
}

/// Reject document and folder shortcuts in the apps-only command. Store shortcuts
/// often have no file target, and game launchers can use an Internet shortcut.
pub fn is_app(input: &ClassifyInput) -> bool {
    if input.is_folder {
        return false;
    }
    match input.ext.to_ascii_lowercase().as_str() {
        ".lnk" => input.target.as_deref().is_none_or(|p| {
            matches!(
                crate::rules::target_ext(p).as_str(),
                ".exe" | ".cmd" | ".bat" | ".appref-ms" | ".com" | ".jar"
            ) || p.contains("://")
                || p.to_ascii_lowercase().starts_with("shell:appsfolder")
        }),
        ".exe" => !["setup", "install"]
            .iter()
            .any(|s| input.file_name.to_lowercase().contains(s)),
        ".url" | ".website" | ".appref-ms" | ".cmd" | ".bat" | ".com" | ".jar" => true,
        _ => false,
    }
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
    if target.starts_with("epicgames://")
        || target.starts_with("com.epicgames.launcher://")
        || args.contains("-applaunch ") && target.ends_with("steam.exe")
    {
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
        let jar = args.split_once("-jar")?.1.trim().trim_start_matches('"');
        return product(&normalized(basename(jar.split_once(".jar")?.0)))
            .map(|cat| (cat, "JAR launcher"));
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
    if !is_app(input)
        && let Some(file) = classify_extension(&input.ext, &input.file_name)
    {
        return file;
    }
    if let Some((category, reason)) = unwrap_launchers(input) {
        return Classification {
            category,
            confidence: 0.9,
            reason: reason.into(),
        };
    }
    // A browser-hosted app has its own name. Don't file it as the browser itself.
    let name = normalized(&input.file_name);
    if (input.ext.eq_ignore_ascii_case(".url")
        || input
            .arguments
            .as_deref()
            .is_some_and(|a| a.contains("--app")))
        && let Some(category) = product(&name)
    {
        return Classification {
            category,
            confidence: 0.9,
            reason: "web app".into(),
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
    let words = normalized(&name_haystack(input));
    if let Some(category) = product(&words) {
        return Classification {
            category,
            confidence: 0.9,
            reason: "product name".into(),
        };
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
    let mut best: Option<(Category, f32, String)> = None;
    for category in [
        Category::Development,
        Category::Browsers,
        Category::Ai,
        Category::Communication,
        Category::Games,
        Category::Media,
        Category::Office,
        Category::Utilities,
        Category::Downloads,
    ] {
        for syn in category.title_synonyms() {
            if matches_term(&words, syn) {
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
    if is_app(input) && !input.ext.eq_ignore_ascii_case(".url") {
        return Classification {
            category: Category::Other,
            confidence: 0.0,
            reason: "unknown program".into(),
        };
    }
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

/// Only deliberate placements teach a fence. Freeze the examples for the whole run so
/// two shortcuts in the same batch cannot reinforce a bad guess.
pub struct FenceProfile {
    pub id: uuid::Uuid,
    title: String,
    examples: std::collections::HashMap<Category, u32>,
    total: u32,
}

impl FenceProfile {
    pub fn new(id: uuid::Uuid, title: &str) -> Self {
        Self {
            id,
            title: normalized(title),
            examples: Default::default(),
            total: 0,
        }
    }

    pub fn observe(&mut self, category: Category) {
        if category != Category::Other {
            *self.examples.entry(category).or_default() += 1;
            self.total += 1;
        }
    }

    pub fn general_apps(&self) -> bool {
        [
            "app",
            "application",
            "program",
            "software",
            "shortcut",
            "ung dung",
            "chuong trinh",
            "phan mem",
            "loi tat",
            "应用",
            "程序",
            "软件",
            "快捷方式",
        ]
        .iter()
        .any(|term| matches_term(&self.title, term))
            && ![
                Category::Development,
                Category::Games,
                Category::Browsers,
                Category::Ai,
                Category::Communication,
                Category::Media,
                Category::Office,
            ]
            .iter()
            .any(|cat| self.names(*cat))
    }

    fn names(&self, cat: Category) -> bool {
        cat.title_synonyms()
            .iter()
            .any(|term| matches_term(&self.title, term))
    }

    fn score(&self, cat: Category, app: bool) -> u32 {
        let examples = self.examples.get(&cat).copied().unwrap_or(0);
        let bonus = examples.min(5);
        if self.names(cat) {
            return 40 + bonus;
        }
        if examples >= 2 && examples * 3 >= self.total * 2 {
            return 30 + bonus;
        }
        if cat.fallback().is_some_and(|broader| self.names(broader)) {
            return 20 + bonus;
        }
        if app && self.general_apps() {
            return 10 + bonus;
        }
        0
    }
}

/// Ambiguous matches stay loose unless one of the tied fences already holds the icon.
pub fn destination(
    category: Category,
    app: bool,
    fences: &[FenceProfile],
    current: Option<uuid::Uuid>,
) -> Option<(uuid::Uuid, u32)> {
    let mut best = None;
    let mut high = 0;
    for f in fences {
        let score = f.score(category, app);
        if score > high || (score == high && score > 0 && current == Some(f.id)) {
            best = Some(f.id);
            high = score;
        } else if score == high && best != current {
            best = None;
        }
    }
    best.map(|id| (id, high))
}

/// Title-only matcher for callers without a desktop inventory.
pub fn best_fence(
    category: Category,
    fences: impl IntoIterator<Item = (uuid::Uuid, String)>,
) -> Option<(uuid::Uuid, u32)> {
    let fences: Vec<_> = fences
        .into_iter()
        .map(|(id, title)| FenceProfile::new(id, &title))
        .collect();
    let app = matches!(
        category,
        Category::Development
            | Category::Browsers
            | Category::Ai
            | Category::Games
            | Category::Communication
            | Category::Media
            | Category::Office
            | Category::Utilities
    );
    destination(category, app, &fences, None)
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
        for (name, ext, expected) in [
            ("Report.pdf", ".pdf", Category::Documents),
            ("backup.zip", ".zip", Category::Downloads),
            ("shot.png", ".png", Category::Images),
        ] {
            let file = ClassifyInput {
                file_name: name.into(),
                ext: ext.into(),
                ..Default::default()
            };
            assert_eq!(classify(&file).category, expected);
        }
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
        assert_eq!(best_fence(Category::Games, [(dev, "Dev".into())]), None);
    }

    #[test]
    fn titles_match_whole_words_and_vietnamese_without_accents() {
        let id = uuid::Uuid::new_v4();
        for (cat, title) in [
            (Category::Development, "💻 LAP-TRINH"),
            (Category::Browsers, "Trình duyệt"),
            (Category::Communication, "Mạng xã hội"),
            (Category::Games, "我的游戏"),
            (Category::Other, "Chương trình"),
        ] {
            assert_eq!(
                destination(cat, true, &[FenceProfile::new(id, title)], None)
                    .unwrap()
                    .0,
                id
            );
        }
        for (cat, title) in [
            (Category::Ai, "Mail"),
            (Category::Development, "Devices"),
            (Category::Office, "Network"),
            (Category::Games, "AI Apps"),
        ] {
            assert_eq!(best_fence(cat, [(id, title.into())]), None);
        }
    }

    #[test]
    fn two_examples_can_identify_a_custom_fence_but_ties_stay_put() {
        let a = uuid::Uuid::new_v4();
        let b = uuid::Uuid::new_v4();
        let mut profiles = [
            FenceProfile::new(a, "Daily"),
            FenceProfile::new(b, "Favorites"),
        ];
        let pick = |p: &[FenceProfile], current| {
            destination(Category::Games, true, p, current).map(|v| v.0)
        };
        profiles[0].observe(Category::Games);
        assert_eq!(pick(&profiles, None), None);
        profiles[0].observe(Category::Games);
        assert_eq!(pick(&profiles, None), Some(a));
        for _ in 0..2 {
            profiles[1].observe(Category::Games);
        }
        assert_eq!(pick(&profiles, None), None);
        assert_eq!(pick(&profiles, Some(b)), Some(b));
    }

    #[test]
    fn app_identity_beats_publisher_and_documents_stay_documents() {
        let mut app = input("Excel.lnk", "EXCEL.EXE");
        app.company = Some("Microsoft Corporation".into());
        app.ext = ".lnk".into();
        assert_eq!(classify(&app).category, Category::Office);
        assert!(is_app(&app));
        app.target = Some(r"C:\Docs\Excel.pdf".into());
        assert!(!is_app(&app));
        let mut pwa = input("ChatGPT.lnk", r"C:\Google\Chrome\chrome.exe");
        pwa.arguments = Some("--app-id=123".into());
        assert_eq!(classify(&pwa).category, Category::Ai);
        let doc = ClassifyInput {
            file_name: "AI Game Design.pdf".into(),
            ext: ".pdf".into(),
            ..Default::default()
        };
        assert_eq!(classify(&doc).category, Category::Documents);
        assert_eq!(
            classify(&input("Mail.lnk", "mail.exe")).category,
            Category::Other
        );
    }
}
