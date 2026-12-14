//! In-app updates for the installer and ZIP editions (the Store updates the app itself):
//! choose a published YuuDesk release and its exact assets. The network and the hand-off
//! to setup live in the app.

use serde::Deserialize;
use std::cmp::Ordering;

pub const REPOSITORY: &str = "nguyenminhhieu19nht/YuuDesk";

/// The list includes releases marked as prereleases, which `/latest` omits.
pub fn releases_url() -> String {
    format!("https://api.github.com/repos/{REPOSITORY}/releases")
}

/// GitHub's newest published release; drafts and prereleases are never "latest".
pub fn latest_release_url() -> String {
    format!("{}/latest", releases_url())
}

/// The manual download fallback must also show prereleases.
pub fn releases_page() -> String {
    format!("https://github.com/{REPOSITORY}/releases")
}

/// Where the release files of this repository are downloaded from.
pub fn download_base() -> String {
    format!("{}/download/", releases_page())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub version: String,
    /// The validated tag as published, including `v` only when present.
    pub tag: String,
    /// The release page, constructed from the validated tag.
    pub page: String,
    /// The release notes' first sentence (the card's line when it is in the UI's language);
    /// empty when they have none.
    pub summary: String,
    /// The first point of the release's Store notes in the UI's language (the card's line),
    /// filled in by the app once a newer version is found.
    pub store_line: Option<String>,
    /// The setup EXE, when the release has one.
    pub setup: Option<SetupAsset>,
    /// The portable zip, which the ZIP edition replaces its own files with (`zip_update`).
    pub zip: Option<ZipAsset>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZipAsset {
    pub url: String,
    /// The size the release lists: a download of another size is not unpacked.
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SetupAsset {
    pub name: String,
    pub url: String,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// The first sentence of release notes in Markdown: the first line with words that is no
/// heading (list marks, links, code marks and bold taken off), up to its first full stop.
pub fn first_sentence(notes: &str) -> String {
    let line = notes
        .lines()
        .map(str::trim)
        // Headings are titles, not sentences.
        .filter(|l| !l.starts_with('#'))
        .map(|l| plain_text(l.trim_start_matches(['-', '*', '>', ' '])))
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default();
    let end = line
        .char_indices()
        .find(|(_, c)| matches!(c, '。' | '！' | '？'))
        .map(|(i, c)| i + c.len_utf8())
        .or_else(|| line.find(". ").map(|i| i + 1))
        .unwrap_or(line.len());
    line[..end].trim().to_string()
}

/// A line of Markdown as plain text: a link `[text](url)` (or image) keeps its text, code
/// marks and bold go.
fn plain_text(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let link = rest[open..].find(']').map(|i| open + i).and_then(|close| {
            let url = rest[close + 1..].strip_prefix('(')?;
            let end = url.find(')')?;
            Some((close, rest.len() - url.len() + end + 1))
        });
        match link {
            Some((close, after)) => {
                let before = &rest[..open];
                out.push_str(before.strip_suffix('!').unwrap_or(before));
                out.push_str(&rest[open + 1..close]);
                rest = &rest[after..];
            }
            None => {
                out.push_str(&rest[..=open]);
                rest = &rest[open + 1..];
            }
        }
    }
    out.push_str(rest);
    out.replace("**", "").replace('`', "")
}

/// The update card's line from the notes' first sentence: only when it is in the UI's language
/// (Simplified Chinese text for the zh-CN UI, other text for English; the notes are written in
/// one of them), cut after about `max_chars` characters at a word with "…". None: the card
/// says something general instead.
pub fn card_line(summary: &str, ui_language: &str, max_chars: usize) -> Option<String> {
    let han = summary
        .chars()
        .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
    // The notes are Simplified Chinese: a zh-TW UI gets its line from its own Store notes.
    let fits = if han {
        ui_language == "zh-CN"
    } else {
        ui_language == "en"
    };
    if summary.trim().is_empty() || !fits {
        return None;
    }
    Some(shorten(summary, max_chars))
}

/// `text` cut after about `max_chars` characters with "…" (at a word in text with spaces).
pub fn shorten(text: &str, max_chars: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let cut: String = text.chars().take(max_chars).collect();
    let cut = match cut.rfind(' ') {
        Some(i) if i > max_chars / 2 => &cut[..i],
        _ => &cut[..],
    };
    format!(
        "{}…",
        cut.trim_end_matches([',', ';', ' ', '，', '；', '、'])
    )
}

/// Where the raw files of a tag are (`<base><repository>/<tag>/<path>`).
pub const RAW_BASE: &str = "https://raw.githubusercontent.com/";

/// The Store notes of release `tag` for the UI language `ui_language` (the files of
/// `docs/store/v2-i18n`); English is `en.json`, Vietnamese `vi.json`, Simplified Chinese
/// `zh-CN.json`, and a language that ships no notes reads the English ones.
pub fn store_notes_url(raw_base: &str, tag: &str, ui_language: &str) -> Option<String> {
    parse_version(tag.strip_prefix('v').unwrap_or(tag))?;
    let file = match ui_language {
        "vi" => "vi",
        "zh-CN" => "zh-CN",
        _ => "en",
    };
    Some(format!(
        "{raw_base}{REPOSITORY}/{tag}/docs/store/v2-i18n/{file}.json"
    ))
}

/// The first point of a Store notes file's `releaseNotes`: the first line after its heading
/// (「本次更新：」, "What's new:"), without the bullet mark.
pub fn store_notes_line(json: &str) -> Option<String> {
    let file: serde_json::Value = serde_json::from_str(json).ok()?;
    file.get("releaseNotes")?
        .as_str()?
        .lines()
        .skip(1)
        .map(|l| {
            l.trim()
                .trim_start_matches(['·', '•', '・', '-', '*'])
                .trim()
        })
        .find(|l| !l.is_empty())
        .map(str::to_string)
}

pub fn setup_name(version: &str) -> String {
    format!("YuuDesk-{version}-x64-setup.exe")
}

pub fn zip_name(version: &str) -> String {
    format!("YuuDesk-{version}-x64.zip")
}

/// Parses one GitHub release. Files only count at their exact place under `download_base`
/// (`<base><tag>/<name>`), so an unexpected response cannot point setup somewhere else; the
/// release page is built from the tag rather than taken from the response.
pub fn parse_release(json: &str, download_base: &str) -> Result<Release, String> {
    let api = serde_json::from_str(json).map_err(|e| e.to_string())?;
    release(&api, download_base)
}

fn release(api: &ApiRelease, download_base: &str) -> Result<Release, String> {
    if api.draft {
        return Err("unpublished release".into());
    }
    let version = api.tag_name.strip_prefix('v').unwrap_or(&api.tag_name);
    if parse_version(version).is_none() {
        return Err(format!("unexpected release tag {}", api.tag_name));
    }
    let name = setup_name(version);
    let asset = |wanted: &str| {
        let url = format!("{download_base}{}/{wanted}", api.tag_name);
        api.assets
            .iter()
            .find(|a| a.name == wanted && a.browser_download_url == url)
            .map(|a| (url, a.size))
    };
    let setup = asset(&name).map(|(url, _)| SetupAsset { name, url });
    let zip = asset(&zip_name(version))
        .filter(|(_, size)| *size > 0)
        .map(|(url, size)| ZipAsset { url, size });
    Ok(Release {
        version: version.to_string(),
        tag: api.tag_name.clone(),
        summary: first_sentence(api.body.as_deref().unwrap_or("")),
        store_line: None,
        page: format!("{}/tag/{}", releases_page(), api.tag_name),
        setup,
        zip,
    })
}

/// A single release (`/latest`) or a list (`/releases`). Do not rely on publication
/// order: a patch on an older branch may have been published more recently.
pub fn available_update(
    json: &str,
    download_base: &str,
    current: &str,
) -> Result<Option<Release>, String> {
    let current = version_parts(current).ok_or("invalid running version")?;
    let releases: Vec<ApiRelease> = if json.trim_start().starts_with('[') {
        serde_json::from_str(json).map_err(|e| e.to_string())?
    } else {
        vec![serde_json::from_str(json).map_err(|e| e.to_string())?]
    };
    // Check the running copy's channel once, not the channel of the best match so far.
    let best = releases
        .iter()
        .filter_map(|api| {
            let version = version_parts(api.tag_name.strip_prefix('v').unwrap_or(&api.tag_name))?;
            if api.draft || (api.prerelease && current.1.is_none()) || !newer(version, current) {
                return None;
            }
            Some((api, version))
        })
        .max_by(|(_, a), (_, b)| precedence(*a, *b));
    best.map(|(api, _)| release(api, download_base)).transpose()
}

fn numeric(id: &str) -> bool {
    id.bytes().all(|b| b.is_ascii_digit())
}

fn identifiers(s: &str, prerelease: bool) -> bool {
    s.split('.').all(|id| {
        !id.is_empty()
            && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && !(prerelease && id.len() > 1 && id.starts_with('0') && numeric(id))
    })
}

type Version<'a> = ([u64; 3], Option<&'a str>);

/// SemVer's build metadata is validated but has no effect on precedence.
fn version_parts(version: &str) -> Option<Version<'_>> {
    let version = match version.split_once('+') {
        Some((v, build)) if identifiers(build, false) => v,
        Some(_) => return None,
        None => version,
    };
    let (numbers, prerelease) = match version.split_once('-') {
        Some((v, pre)) if identifiers(pre, true) => (v, Some(pre)),
        Some(_) => return None,
        None => (version, None),
    };
    let mut parts = numbers.split('.').map(|p| {
        if !numeric(p) || (p.len() > 1 && p.starts_with('0')) {
            return None;
        }
        p.parse::<u64>().ok()
    });
    let parsed = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some((parsed, prerelease))
}

pub fn parse_version(version: &str) -> Option<([u64; 3], bool)> {
    version_parts(version).map(|(numbers, pre)| (numbers, pre.is_some()))
}

fn precedence((a, a_pre): Version, (b, b_pre): Version) -> Ordering {
    // Numeric identifiers sort first and can exceed u64. With no leading zeros,
    // comparing length then digits gives their numeric order.
    let key = |id: &str| if numeric(id) { id.len() } else { usize::MAX };
    a.cmp(&b).then_with(|| match (a_pre, b_pre) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(x), Some(y)) => x
            .split('.')
            .map(|s| (key(s), s))
            .cmp(y.split('.').map(|s| (key(s), s))),
    })
}

fn newer(candidate: Version, current: Version) -> bool {
    (candidate.1.is_none() || current.1.is_some()) && precedence(candidate, current).is_gt()
}

/// Stable copies never opt into prereleases, even those of a later version.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (version_parts(candidate), version_parts(current)) {
        (Some(new), Some(old)) => newer(new, old),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "https://github.com/nguyenminhhieu19nht/YuuDesk/releases/download/";

    fn release_json(tag: &str, assets: &[(&str, &str)]) -> String {
        let assets: Vec<_> = assets
            .iter()
            .map(|(name, url)| serde_json::json!({ "name": name, "browser_download_url": url, "size": 5_000_000 }))
            .collect();
        serde_json::json!({
            "tag_name": tag,
            "html_url": "file:///C:/Windows/System32/calc.exe",
            "assets": assets,
        })
        .to_string()
    }

    #[test]
    fn versions_compare_numerically_and_prereleases_come_first() {
        assert!(is_newer("0.1.4", "0.1.3"));
        assert!(is_newer("0.1.10", "0.1.9"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(is_newer("0.2.0", "0.2.0-beta.1"));
        assert!(is_newer("0.3.0-beta.1", "0.2.0-beta.1"));
        assert!(is_newer("2.0.0-beta.1", "2.0.0-beta"));
        assert!(is_newer("2.0.0-beta.10", "2.0.0-beta.2"));
        assert!(is_newer("2.0.0-rc.1", "2.0.0-beta.10"));
        assert!(is_newer(
            "2.0.0-beta.x",
            "2.0.0-beta.9999999999999999999999"
        ));
        assert!(!is_newer("2.0.0-beta+build.2", "2.0.0-beta+build.1"));
        for invalid in [
            "02.0.0",
            "2.0.0-01",
            "2.0.0-beta..1",
            "2.0.0+",
            "2.0.0+../x",
        ] {
            assert!(parse_version(invalid).is_none(), "{invalid}");
        }
        assert!(!is_newer("0.1.3", "0.1.3"));
        assert!(!is_newer("0.1.2", "0.1.3"));
        assert!(!is_newer("0.2.0-beta.1", "0.2.0"));
        // Release copies are never offered a prerelease, even a higher one.
        assert!(!is_newer("0.3.0-beta.1", "0.2.0"));
        assert!(!is_newer("0.2.0-../../x", "0.1.0-a"));
        assert!(!is_newer("0.2.0-", "0.1.0-a"));
        assert!(!is_newer("0.1", "0.0.1"));
        assert!(!is_newer("0.1.4.1", "0.1.3"));
        assert!(!is_newer("latest", "0.1.3"));
    }

    #[test]
    fn picks_the_setup_from_this_repository() {
        let exe = format!("{BASE}v0.1.4/YuuDesk-0.1.4-x64-setup.exe");
        let json = release_json(
            "v0.1.4",
            &[
                ("YuuDesk-0.1.4-x64.zip", "https://example.invalid/zip"),
                ("YuuDesk-0.1.4-x64-setup.exe", &exe),
            ],
        );
        let release = parse_release(&json, BASE).unwrap();
        assert_eq!(release.version, "0.1.4");
        // Not the response's html_url: that is never opened.
        assert_eq!(
            release.page,
            "https://github.com/nguyenminhhieu19nht/YuuDesk/releases/tag/v0.1.4"
        );
        assert_eq!(
            release.setup,
            Some(SetupAsset {
                name: "YuuDesk-0.1.4-x64-setup.exe".into(),
                url: exe,
            })
        );
        // The zip listed there is somewhere else: not offered.
        assert_eq!(release.zip, None);
    }

    /// The ZIP edition's file: the release's portable zip at its place, with the listed size.
    #[test]
    fn picks_the_portable_zip_with_its_size() {
        let name = "YuuDesk-2.0.0-beta-x64.zip";
        let zip = format!("{BASE}v2.0.0-beta/{name}");
        let json = release_json("v2.0.0-beta", &[(name, &zip)]);
        let release = available_update(&format!("[{json}]"), BASE, "1.0.1-beta")
            .unwrap()
            .unwrap();
        assert_eq!(release.version, "2.0.0-beta");
        assert_eq!(release.page, format!("{}/tag/v2.0.0-beta", releases_page()));
        assert_eq!(
            release.zip,
            Some(ZipAsset {
                url: zip.clone(),
                size: 5_000_000
            })
        );
        assert_eq!(release.setup, None);
        // An answer without a size gives no zip to check the download against.
        let sizeless = json.replace(r#""size":5000000"#, r#""size":0"#);
        assert_eq!(parse_release(&sizeless, BASE).unwrap().zip, None);
        for other in [
            format!("https://github.com/other/repo/releases/download/v2.0.0-beta/{name}"),
            format!("{BASE}v2.0.0/{name}"),
            format!("{zip}?redirect=1"),
        ] {
            let wrong = release_json("v2.0.0-beta", &[(name, &other)]);
            assert_eq!(parse_release(&wrong, BASE).unwrap().zip, None);
        }
        let old = "pecofence-v2.0.0-beta-x64-portable.zip";
        let wrong = release_json("v2.0.0-beta", &[(old, &format!("{BASE}v2.0.0-beta/{old}"))]);
        assert_eq!(parse_release(&wrong, BASE).unwrap().zip, None);
        let stable = json.replace("2.0.0-beta", "2.0.0");
        assert_eq!(
            available_update(&stable, BASE, "2.0.0-beta")
                .unwrap()
                .unwrap()
                .zip
                .unwrap()
                .url,
            format!("{BASE}v2.0.0/YuuDesk-2.0.0-x64.zip")
        );
    }

    #[test]
    fn a_setup_from_elsewhere_is_not_offered() {
        assert_eq!(
            parse_release(&release_json("v0.1.4", &[]), BASE)
                .unwrap()
                .setup,
            None
        );
        let elsewhere = release_json(
            "v0.1.4",
            &[(
                "YuuDesk-0.1.4-x64-setup.exe",
                "https://example.invalid/setup.exe",
            )],
        );
        assert_eq!(parse_release(&elsewhere, BASE).unwrap().setup, None);
        let escaping = format!("{BASE}../../../other/repo/releases/download/v0.1.4/");
        let climbing = release_json(
            "v0.1.4",
            &[(
                "YuuDesk-0.1.4-x64-setup.exe",
                &format!("{escaping}YuuDesk-0.1.4-x64-setup.exe"),
            )],
        );
        assert_eq!(parse_release(&climbing, BASE).unwrap().setup, None);
        assert!(parse_release(&release_json("nightly", &[]), BASE).is_err());
        assert!(parse_release("not json", BASE).is_err());
    }

    #[test]
    fn only_yuudesk_is_used_for_checks_and_manual_downloads() {
        assert_eq!(
            releases_url(),
            "https://api.github.com/repos/nguyenminhhieu19nht/YuuDesk/releases"
        );
        assert_eq!(latest_release_url(), format!("{}/latest", releases_url()));
        assert_eq!(
            releases_page(),
            "https://github.com/nguyenminhhieu19nht/YuuDesk/releases"
        );
        assert_eq!(download_base(), BASE);
        assert!(available_update(r#"{"version":"3.0.0","zip":4321}"#, BASE, "2.0.0").is_err());
    }

    #[test]
    fn picks_highest_published_version_on_the_running_channel() {
        let json = r#"[
            {"tag_name":"v9.0.0","draft":true},
            {"tag_name":"v8.0.0-../../x"},
            {"tag_name":"nightly"},
            {"tag_name":"v2.0.0"},
            {"tag_name":"v2.1.0-beta.10","prerelease":true},
            {"tag_name":"v2.1.0-beta.2"},
            {"tag_name":"v2.0.1","prerelease":true},
            {"tag_name":"v1.0.0"}
        ]"#;
        let offered = |current| {
            available_update(json, BASE, current)
                .unwrap()
                .map(|r| r.version)
        };
        assert_eq!(offered("2.0.0-beta").as_deref(), Some("2.1.0-beta.10"));
        assert_eq!(offered("1.0.0").as_deref(), Some("2.0.0"));
        assert_eq!(offered("2.0.0"), None);
        assert_eq!(offered("2.1.0-beta.10"), None);
        assert_eq!(available_update("[]", BASE, "2.0.0-beta").unwrap(), None);
    }

    /// The card's line: the notes' first sentence in the UI's language, cut when long.
    #[test]
    fn the_card_takes_the_notes_first_sentence_in_the_ui_language() {
        assert_eq!(
            first_sentence("## 0.3.3\n\n这一版修好了速览卡顿。还有别的。"),
            "这一版修好了速览卡顿。"
        );
        assert_eq!(
            first_sentence("PecoFence 0.3.3 fixes the Peek. It also checks for updates."),
            "PecoFence 0.3.3 fixes the Peek."
        );
        assert_eq!(first_sentence(""), "");
        // Links keep their text; code marks and bold go.
        assert_eq!(
            first_sentence(
                "- See [the manual](https://x.io/m.html) for `pecofence-cli`, **Peek** and ![](i.png)[x] marks. More."
            ),
            "See the manual for pecofence-cli, Peek and [x] marks."
        );
        assert_eq!(
            first_sentence("* 新增 [智能栅栏](https://x.io/a)，用 `Ctrl+F` 筛选。还有。"),
            "新增 智能栅栏，用 Ctrl+F 筛选。"
        );
        assert_eq!(
            card_line("修好了卡顿。", "zh-CN", 110).as_deref(),
            Some("修好了卡顿。")
        );
        // The notes are Simplified Chinese: none of the shipped UIs reads them.
        assert_eq!(card_line("修好了卡顿。", "vi", 110), None);
        assert_eq!(card_line("修好了卡顿。", "en", 110), None);
        assert_eq!(card_line("Fixes the Peek.", "zh-CN", 110), None);
        assert_eq!(
            card_line("Fixes the Peek.", "en", 110).as_deref(),
            Some("Fixes the Peek.")
        );
        assert_eq!(card_line("Fixes the Peek.", "vi", 110), None);
        let long = "PecoFence 0.3.2 lets the icons outside your fences stay wherever you put them on the desktop, adds smart fences";
        let cut = card_line(long, "en", 60).unwrap();
        assert!(
            cut.ends_with('…') && cut.chars().count() <= 61 && !cut.contains("  "),
            "{cut}"
        );
        assert!(long.starts_with(cut.trim_end_matches('…')), "{cut}");
    }

    /// The card's line from the Store notes: the first point after the heading, for the UI
    /// language's file. The text is 0.3.2's zh-CN.json.
    #[test]
    fn the_card_takes_the_store_notes_first_point() {
        let zh = r#"{"releaseNotes": "本次更新：\n· 「自由摆放」：不在栅栏里的图标，拖到桌面哪里就留在哪里，和 Windows 桌面一样。在其中一个图标上点右键，选「自由摆放」就能打开。\n· 新增智能栅栏：显示一个搜索的最新结果，比如「最近 7 天下载」。在托盘菜单选「新建智能栅栏…」就能新建。\n· 在文件夹栅栏或智能栅栏里按 Ctrl+F，边打字边筛选。\n· 每个虚拟桌面可以有自己的栅栏：右键点栅栏，在「在哪个虚拟桌面显示」里选。\n· 速览搜索多了类型标签，比如「文档」「图片」。每个结果都能右键打开菜单。\n· 把文件拖到栅栏里的程序上，就用这个程序打开。\n· 「适应内容大小」让栅栏的高度正好放下图标。Ctrl+Z 能撤销移动或删除栅栏。\n· 资源管理器忙的时候，栅栏不再卡住。在较慢的电脑上，滚动更流畅。\n修复：\n· 刚登录或刚切换虚拟桌面时，双击桌面又能隐藏栅栏了。\n· 指向文件夹的快捷方式按「快捷方式」规则整理，不再混进程序里。\n· 改了显示缩放以后，栅栏不再叠在一起。\n· 启动时如果杀毒软件正占用配置文件，布局不会再被换成默认的栅栏。"}"#;
        assert_eq!(
            store_notes_line(zh).as_deref(),
            Some(
                "「自由摆放」：不在栅栏里的图标，拖到桌面哪里就留在哪里，和 Windows 桌面一样。在其中一个图标上点右键，选「自由摆放」就能打开。"
            )
        );
        assert_eq!(
            shorten(
                "「自由摆放」：不在栅栏里的图标，拖到桌面哪里就留在哪里，和 Windows 桌面一样。在其中一个图标上点右键，选「自由摆放」就能打开。",
                110
            ),
            "「自由摆放」：不在栅栏里的图标，拖到桌面哪里就留在哪里，和 Windows 桌面一样。在其中一个图标上点右键，选「自由摆放」就能打开。"
        );
        let en = r#"{"releaseNotes":"What's new:\n· Typing Chinese in the Peek search no longer stutters.\n· More."}"#;
        assert_eq!(
            store_notes_line(en).as_deref(),
            Some("Typing Chinese in the Peek search no longer stutters.")
        );
        assert_eq!(store_notes_line(r#"{"releaseNotes":"Heading only"}"#), None);
        assert_eq!(store_notes_line("not json"), None);
        assert_eq!(
            store_notes_url(RAW_BASE, "v0.3.3", "en").as_deref(),
            Some(
                "https://raw.githubusercontent.com/nguyenminhhieu19nht/YuuDesk/v0.3.3/docs/store/v2-i18n/en.json"
            )
        );
        assert_eq!(
            store_notes_url("http://127.0.0.1:8721/", "0.3.3", "vi").as_deref(),
            Some(
                "http://127.0.0.1:8721/nguyenminhhieu19nht/YuuDesk/0.3.3/docs/store/v2-i18n/vi.json"
            )
        );
        // A language this copy no longer ships reads the English notes.
        assert_eq!(
            store_notes_url(RAW_BASE, "v0.5.6", "tr").as_deref(),
            Some(
                "https://raw.githubusercontent.com/nguyenminhhieu19nht/YuuDesk/v0.5.6/docs/store/v2-i18n/en.json"
            )
        );
        assert!(store_notes_url(RAW_BASE, "0.3.3", "system").is_some());
    }

    /// Every display language has Store notes the update card can read: a language added to
    /// `i18n::SUPPORTED` without its file in `docs/store/v2-i18n` showed the card's general
    /// sentence.
    #[test]
    fn every_display_language_has_store_notes_with_a_first_line() {
        let folder =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/store/v2-i18n");
        for &language in crate::i18n::SUPPORTED {
            let tag = language.tag();
            let url = store_notes_url(RAW_BASE, "v2.0.0-beta", tag)
                .unwrap_or_else(|| panic!("no Store notes address for {tag}"));
            let name = url.rsplit('/').next().unwrap();
            // The files are read where the sources are (the dev box, CI); the test boxes get
            // the test programs alone, and there the addresses above are the whole check.
            if !folder.is_dir() {
                continue;
            }
            let json = std::fs::read_to_string(folder.join(name))
                .unwrap_or_else(|e| panic!("docs/store/v2-i18n/{name}: {e}"));
            assert!(
                store_notes_line(&json).is_some(),
                "docs/store/v2-i18n/{name} has no first line under its heading"
            );
        }
        // The folder keeps no notes for a language the app does not show.
        if folder.is_dir() {
            let mut names: Vec<String> = std::fs::read_dir(&folder)
                .unwrap()
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(".json"))
                .collect();
            names.sort();
            assert_eq!(names, ["en.json", "vi.json", "zh-CN.json"]);
        }
    }
}
