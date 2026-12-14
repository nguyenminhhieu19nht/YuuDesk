# YuuDesk guide

[YuuDesk 2.0 · Studio, Pocket and image editing · Tiếng Việt / English](docs/YUUDESK-2.md)

[English](README.md) | [Tiếng Việt](README.vi.md) | [简体中文](README.zh-CN.md) | [Detailed Docs](docs.md)

YuuDesk groups Windows desktop icons into panels called **fences**. You can keep project shortcuts together, show a folder as a panel or give new downloads a predictable place. A regular fence records which icons belong together. A folder portal points to a real directory, so dropping files into it can move them on disk.

[Build](#build-and-first-launch) · [Fences](#working-with-fences) · [Sorting](#organizing-a-desktop) · [Hub and Vault](#hub-and-vault) · [Appearance](#appearance-and-batch-editing) · [Shortcuts](#shortcuts) · [Configuration](#configuration-and-recovery) · [CLI](#command-line) · [Architecture](#architecture) · [Comparison](#changes-from-pecofence)

## Build and first launch

Use **Windows 10 or 11 x64**. Install [Git](https://git-scm.com/downloads/win), [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with **Desktop development with C++** and the Windows SDK, [Rust via rustup](https://rustup.rs/) and the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). The [workspace](Cargo.toml) requires Rust 1.95 or newer. Open a fresh PowerShell window after installation.

```powershell
git clone https://github.com/nguyenminhhieu19nht/YuuDesk.git
cd YuuDesk
rustup update stable
rustc -vV
cargo build --release --locked
Copy-Item third_party/webview2/WebView2Loader.x64.dll target/release/WebView2Loader.dll
.\target\release\pecofence.exe --portable
```

Check that `rustc -vV` reports `x86_64-pc-windows-msvc` as the host. If needed, install that toolchain and build with `cargo +stable-x86_64-pc-windows-msvc build --release --locked`. A missing `link.exe` usually means the C++ workload or SDK is missing.

The executable names still use the upstream package names. Keep `pecofence.exe`, `pecofence-cli.exe`, `pecofence-shell.exe`, `pecofence-watchdog.exe` and `WebView2Loader.dll` together. The loader is needed at startup. The Runtime displays Settings, the Hub and the built-in preview. If running a debug build, use `cargo build --locked` and copy the loader into `target\debug` instead.

1. Exit any running copy from the tray before changing launch modes. Launching a second copy may contact the existing instance.
2. Open **Settings → General** from the tray. Select the display language, light or dark mode and a material style. New profiles follow the Windows display language. Select **Tiếng Việt**, **English** or **简体中文** to override it.
3. Choose **New fence** from the tray, name it **Documents** and drag a few icons into it. Add a second fence called **Games** to try classification or batch editing.
4. Save a layout snapshot under **Layout & backups** before reorganizing. For a full configuration backup, use the export workflow below.

Portable mode keeps settings next to the executable. For long-term use, place the runtime files in a writable folder outside `target` before starting. `cargo clean` removes build output, including a portable profile stored there.

## Working with fences

| Kind | How to use it | What changes |
| --- | --- | --- |
| Regular fence | Drag icons in, move the title bar and resize the edges. | Membership and layout change. Grouping leaves the files in place. |
| Folder portal | Choose **Show a folder on the desktop** and select a directory. Double-click a subfolder to enter it. | The view follows disk contents. Moves, renames and deletions can change real files. |
| Smart fence | Create a saved search, such as recent downloads. Use a folder, time range or file filters to narrow results. | Matching items appear as the search changes. Some search options require Everything. |
| Tabs | Drop one title bar onto another. Drag a tab away to detach it. | Multiple fences share one window while keeping their contents separate. |
| Tools | Add a note, clock or script fence. A note line starting with `[ ]` is a task. | A script fence runs the selected local script and displays its output. Only select scripts you trust. |

Double-click a title to roll a fence up or expand it. Enable hover expansion for quick access. A position lock keeps a panel from moving during normal dragging. **Peek** brings fences above other apps temporarily. Use the search field to locate an item, then open it or dismiss Peek. Layouts can vary by monitor configuration, and virtual desktop options control where fences appear.

## Organizing a desktop

**Choose rules for predictable destinations.** For example, create a PDF rule targeting Documents. Enable automatic sorting to handle new files. Use **Apply sorting rules now** in the tray or **One-click organize** in the Hub to run existing rules once. Preview the result first with `rule apply --dry-run` in the CLI.

**Choose Auto-Organizer for a mixed desktop.** Go to **Settings → Fences**. Use **Sort apps only** to classify apps and files while keeping fence geometry intact. **Auto-organize everything** runs the selected stages in order. The first five are selected initially.

| Stage | Behavior |
| --- | --- |
| Route items | Read names, extensions, shortcut targets, arguments, working directories, install paths and available Windows executable metadata. Match categories to existing fence titles using English, Vietnamese and Simplified Chinese terms. |
| Sort contents | Use the fence's current sort mode, changing manual order to name order and putting folders first. Smart and tool fences are skipped in this stage. |
| Fit sizes | Adjust heights using item counts and available space. |
| Align grid | Lay out windows within each monitor's work area using the configured spacing. Hosted tabs and the loose desktop area do not get independent grid positions. |
| Gather widgets | Group tool panels as part of the layout pass. |
| Compact secondary fences | Optionally roll up secondary panels identified by titles such as Downloads or Temp. This step is off in the standard full run. |

The classifier uses local rules and metadata without an AI service. It recognizes common launcher patterns, including Steam links and `Update.exe` wrappers. It skips manually assigned items and Windows namespace entries. It does not create a new category fence for every file. An unmatched item may stay put. Give existing fences descriptive titles such as **Games**, **Documents** or **Images**.

The organizer saves `before-auto-organize` first. If the snapshot list is full of user snapshots the operation stops. Check `snapshotId` in the CLI result or the snapshot list. Restore a saved layout to reverse a reorganization. Snapshots cannot recover files moved or deleted on disk.

## Hub and Vault

Press **Ctrl+Alt+H**, use the tray menu or launch `pecofence.exe --hub` to open the **Quick Control Hub**. Add `--portable` when starting a portable profile. Search for a feature, read its usage hint or open the full Settings page. The Hub groups controls for visibility, roll-up behavior, themes, rules, portals, backups and private boxes. Its screenshot action opens the Windows snipping tool. You can pin a desktop shortcut from the Hub.

**Vault** is the private-box feature on a fence. Open the fence menu, choose **Make it a private box**, enter a password and lock it. Select the box in the Hub to lock or open it again. Use the fence menu to change the password or remove the private-box setting. Unlocking restores the contents in the panel.

**Vault hides the panel's contents. Files remain accessible through Windows and are not encrypted.** The fence stores a salted, iterated SHA-256 password hash and lock state. Exported configurations and snapshots can carry that information. Keep them private.

## Appearance and batch editing

In **Settings → General**, choose **Fluent** or **Liquid Glass** independently of light and dark mode. Adjust tint, opacity, title visibility and icon spacing per fence. For a custom theme, open the themes folder from General, copy an example JSON file, edit the copy and select its name in Settings. The [theme format](docs/THEMES.md) covers materials, fonts, colors, shadows and examples.

In **Settings → Fences**, select at least two fences. Select individually, by kind, on the current screen or all at once. Mixed values show that the selections differ. Change only the fields you want to share. The panel sends the chosen property changes for each selected ID together.

- Set icon size, spacing, opacity, tint, tab color, title-on-hover, layout, sort order or folders-first behavior.
- Roll up, expand, lock or unlock the selected panels together. This lock controls position and size. Use Vault for privacy.
- **Reset look** clears appearance overrides. Check the selection count first. The organizer below this panel has its own scope and does not use the batch selection.

## Shortcuts

| Key or gesture | Context and action |
| --- | --- |
| `Ctrl+Alt+H` | Toggle the Hub with its default global shortcut. Use the tray if another app has registered it. |
| `Ctrl+Alt+Space` | Default Peek shortcut. Double Ctrl is an optional alternative in Peek settings. |
| `Space` | Preview a focused file. With Space preview enabled, the built-in viewer handles supported images, text and code when QuickLook or Seer is not running. Text reads are limited to the first 256 KiB. Other formats can show file details and an Open action. |
| `Ctrl+F` | Filter items in a fence. |
| `Ctrl+Tab` | Cycle through a tab group. |
| `Backspace` | Go up in a navigated folder view. |
| `Ctrl+Z` | Undo a supported recent layout action. Use a snapshot for a known restore point. |
| `Esc` | Dismiss the Hub or preview. |
| Double-click empty desktop space | Hide or show fences when quick hide is enabled. |

## Configuration and recovery

| Mode | Configuration file |
| --- | --- |
| Normal launch | `%APPDATA%\PecoFence\config.json` |
| `--portable` | `config\config.json` beside the running executable |
| Logs and crash information | `%LOCALAPPDATA%\PecoFence` |

The default directory is shared with the upstream application. Use portable mode in a separate folder to keep profiles apart. Run `pecofence-cli.exe paths` while the app is running to confirm the active location. Without a reply the CLI reports the default location. The `themes` and `backups` directories sit beside the configuration file.

The app owns `config.json`. It includes `schemaVersion`, `settings`, `items`, `layouts`, `rules` and `snapshots`. Use Settings or the CLI for live changes. To edit JSON, export a copy, preserve the original and validate the edited file before importing. This **excerpt** shows selected keys inside an export. It is not a complete import file.

```json
{
  "settings": {
    "language": "vi",
    "theme": "followWindowsMode",
    "themeStyle": "fluent",
    "hub": {
      "enabled": true,
      "hotkey": "Ctrl+Alt+H",
      "desktopShortcut": false,
      "shortcutPortable": false
    },
    "spacePreview": true
  }
}
```

`language` accepts `system`, `en`, `vi` and `zh-CN`. System mode maps Vietnamese and Chinese display languages to their matching interfaces and falls back to English. `theme` accepts `followWindowsMode`, `followAppMode`, `light` and `dark`. `themeStyle` accepts `fluent` and `liquidGlass`. Use `describe --schema Settings` to inspect the schema for your build.

**Backups serve different purposes.** A snapshot captures a layout, including fence geometry and membership. Export the full profile to keep settings and rules too. `backup list` shows daily backups. Restore a listed backup with its exact path. None of these operations backs up the contents of the files shown on your desktop.

**Network settings.** The source build retains upstream update and service addresses. Automatic checks and usage statistics default to on. Review **Settings → About** or set `autoCheckUpdates` and `usageStats` to `false` with the CLI. The [update code](crates/core/src/updates.rs) checks upstream releases. To stay on YuuDesk, update from this repository and rebuild. See [usage statistics](docs/USAGE_STATS.md) before sharing diagnostics. Keep exports and logs out of public issues because they can include local names and paths.

## Command line

Run PowerShell from the repository root. `$cli` below is the path to the built executable. Most commands talk to the running desktop app over a Windows named pipe. `describe`, `skill`, `paths`, `log` and `config check` can run without it.

```powershell
$cli = '.\target\release\pecofence-cli.exe'
& $cli --help
& $cli describe --schema Settings
& $cli paths
& $cli status
& $cli fence list --pretty
& $cli settings get language
```

### A reversible first cleanup

Choose a private directory for the export. The example uses the Windows Documents folder. Skip `fence create` if you already have a Documents fence. Review the dry run before applying the rule.

```powershell
$backup = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'YuuDesk-before.json'
& $cli config export $backup
& $cli config check $backup
& $cli snapshot save before-cleanup
& $cli fence create --title Documents
& $cli rule add --name PDFs --ext pdf --to Documents --index 0
& $cli rule apply --dry-run
```

```powershell
& $cli rule apply
& $cli item list
& $cli snapshot list
```

For a layout rollback, replace `ID` with the snapshot ID from the list. Run `& $cli snapshot restore ID --dry-run`, then `& $cli snapshot restore ID`. To revert the rule and settings as well, import the saved full profile with `& $cli config import $backup`.

### YuuDesk controls

Use these examples individually. `organize --sort-apps` only routes items. `organize --all` also sorts, fits, aligns and gathers widgets. Omitting both flags runs the full pass. The optional compact step is available in Settings.

```powershell
& $cli hub open
& $cli hub toggle
& $cli organize --sort-apps
& $cli organize --all
& $cli fence set --fences 'Documents,Games' iconSize 48
& $cli settings set language vi
& $cli settings set theme dark
& $cli settings set themeStyle liquidGlass
& $cli settings set spacePreview true
& $cli settings set usageStats false
& $cli settings set autoCheckUpdates false
```

`vault set FENCE` creates a private box or changes its password. `vault lock FENCE`, `vault unlock FENCE` and `vault remove FENCE` operate on the selected box. `set` and `unlock` accept `--password` or read `PECOFENCE_PASSWORD` from the process environment. Prefer the interactive desktop prompt to keep passwords out of command history.

### Command reference

Append `--help` to a command or subcommand for its positional arguments, choices and examples. The [CLI parser](crates/cli/src/cli.rs) and [extended reference](docs/CLI.md) detail filters, events, rules, plugins and geometry.

| Command | Subcommands or flags | Purpose |
| --- | --- | --- |
| `status`, `monitor list`, `virtual-desktop list` | `--fields` for selected output | Inspect the running instance, displays and desktops. |
| `describe`, `skill` | `describe --schema Settings` | Inspect command metadata, schemas or the bundled automation guide. |
| `fence` | `list`, `get`, `create`, `delete`, `rename`, `refresh`, `open-options` | Inspect and manage panels. `create` accepts `--portal`, `--smart`, `--tool` or `--script` for special panels. |
| `fence` | `move`, `fit`, `resize`, `set`, `roll`, `unroll`, `dock-top`, `merge`, `detach` | Change geometry, appearance, grouping or roll-up state. `set` accepts a selector, `--all` or `--fences` with a comma-separated list. |
| `fence` | `open-folder`, `up`, `forward`, `hide-all`, `show-all` | Navigate folders or change visibility. |
| `item` | `list`, `rename`, `move` | Inspect or modify items. Preview `move` with `--dry-run`, especially for a folder portal. |
| `settings` | `get`, `set`, `open-ui` | Read a dotted camelCase path or set one value. Use `--string` to force a literal string. |
| `rule` | `list`, `add`, `remove`, `enable`, `disable`, `move`, `import`, `apply` | Define conditions, choose a destination and control evaluation order. |
| `snapshot` | `list`, `save`, `restore`, `delete` | Manage layout restore points. |
| `config`, `backup` | `config export`, `config import`, `config check`, `backup list`, `backup restore` | Validate or recover a profile. |
| `peek`, `windows-desktop` | `start`, `end` | Temporarily bring up fences or the Windows desktop. |
| `hub`, `vault`, `organize` | `hub open`, `hub toggle`, `vault set/lock/unlock/remove`, `organize --all` or `--sort-apps` | Access the quick panel, private boxes and classifier. |
| `watch` | `--events`, `--fence`, `--once`, `--heartbeat` | Stream changes or wait for one matching event. |
| `paths`, `log` | `log -n 50`, `log -f` | Locate data files or read and follow the plain-text log. |

Select a fence by ID, unique ID prefix or exact title. Prefer IDs when names overlap. Output is usually JSON. Use `--pretty`, `--compact`, `--ascii` or `--fields` to shape it. `--instance NAME` targets a named instance and `--timeout MS` changes the 15,000 ms default. In PowerShell, check `$LASTEXITCODE` after each call. Codes are `0` for success, `1` for a failed operation or partial batch, `2` for invalid usage, `3` for no running app and `4` for a timeout. After a timeout inspect the current state before retrying.

## Architecture

The native Rust application owns the desktop state. The tray, fence windows, embedded WebView2 pages and CLI send actions to that application. The app applies changes and schedules persistence. The CLI communicates through IPC instead of writing to the live configuration.

| Path | Responsibility |
| --- | --- |
| [crates/app](crates/app) | Window lifecycle, tray, input, drag and drop, Settings host, Hub, Vault prompts, preview and organizer orchestration. |
| [crates/core](crates/core) | Data model, rules, configuration storage, snapshots, language resolution, classification, layout calculations and private-box data. |
| [crates/platform](crates/platform) and [crates/render](crates/render) | Windows integration, shortcut and executable metadata, monitor and shell access, drawing and visual effects. |
| [crates/cli](crates/cli) and [crates/ipc](crates/ipc) | Argument parsing, output, command dispatch and the typed protocol shared with the app. |
| [crates/shellhost](crates/shellhost) and [crates/watchdog](crates/watchdog) | Shell operations in a helper process and recovery of desktop icon visibility if the application exits unexpectedly. |
| [crates/plugin-host](crates/plugin-host) and [crates/plugin-check](crates/plugin-check) | Plugin hosting and package validation. |
| [ui](ui) | `settings.html`, `hub.html`, `preview.html`, shared `design-tokens.css`, `icons.svg` and `i18n.js`. The host embeds assets into the pages. |
| [locales](locales) | English and Vietnamese JSON dictionaries. Simplified Chinese uses the original message keys directly. |
| [scripts](scripts), [packaging](packaging) and [docs](docs) | Developer checks, packaging and specialist references. Some release and website instructions describe upstream infrastructure. |

For documentation and localization changes run `python scripts/check-readme-translations.py` and `python scripts/check-locales.py`. The [development guide](docs/DEVELOPMENT.md) describes the Windows and browser tests.

## Changes from PecoFence

This comparison uses [upstream `0f8f73ee`](https://github.com/DayuanJiang/PecoFence/tree/0f8f73ee) and [YuuDesk `4423c80a`](https://github.com/nguyenminhhieu19nht/YuuDesk/tree/4423c80a). It describes these revisions so later upstream releases do not change the meaning of the comparison.

| Area | PecoFence baseline | YuuDesk changes |
| --- | --- | --- |
| Desktop foundation | Native fences, tabs, folder portals, smart searches, widgets, Peek, rules and snapshots. | Keeps those workflows and exposes common actions through a searchable [Hub](ui/hub.html) with usage hints. |
| Quick access | Tray, Settings and Peek shortcuts. | Adds `Ctrl+Alt+H`, `--hub`, a pinnable Windows shortcut and the snipping tool action through [Hub commands](crates/app/src/app/hub.rs). |
| Sorting | User-defined rules, manual filing and per-fence sort modes. | Adds a [deterministic classifier](crates/core/src/app_classifier.rs) using [Windows metadata](crates/platform/src/appinfo.rs), launcher patterns and multilingual fence titles. Rule application remains a separate action. |
| Layout | Manual positioning, snapping and individual sizing. | Adds a [per-monitor layout pass](crates/core/src/auto_organize.rs), widget grouping, optional secondary roll-up and a [pre-run snapshot attempt](crates/app/src/app/organize.rs). |
| Editing | Per-fence controls and CLI operations on all fences. | Adds a [multi-selection panel](ui/settings.html) with mixed values, selection by screen or kind, shared changes and `fence set --fences` for subsets. |
| Privacy | Locking position and size keeps a panel in place. | Adds an independent [private-box state](crates/core/src/vault.rs), [native password prompt](crates/app/src/app/vault.rs), Hub controls and Vault commands. |
| Preview | Space can hand preview to QuickLook or Seer. | Adds a local [preview window](crates/app/src/app/preview.rs) and [preview page](ui/preview.html) for machines without either viewer running. |
| Appearance | Fluent, Liquid Glass and custom themes. | Adds [shared UI tokens](ui/design-tokens.css), embedded icons, reduced-motion styling and consistent controls for the new pages. |
| Languages | Simplified Chinese source text plus 11 translation catalogs. | Focuses the UI on English, Vietnamese and Simplified Chinese. Adds Vietnamese display detection and English fallback, with matching [locale handling](crates/core/src/i18n.rs) and release-note lookup. |
| Automation | Named-pipe CLI, JSON output, configuration export and restore. | Extends the [protocol](crates/ipc/src/lib.rs) and [CLI dispatch](crates/cli/src/run.rs) for Hub, Vault, organization and targeted editing. |
| Identity and distribution | Upstream branding, binaries, data paths, release workflows and online services. | Updates user-facing strings and welcome text. Keeps compatible executable and data names. The upstream publishing workflows are absent from this checkout, and upstream service addresses still appear in the source. |

## Origin and license

YuuDesk is built directly on the architecture and user interface of **[PecoFence](https://github.com/DayuanJiang/PecoFence)** by **DayuanJiang**. The original contributors retain their copyright. The project uses the [Apache License 2.0](LICENSE). See [NOTICE](NOTICE) and [third-party licenses](third_party/README.md) for attribution and redistribution details.

This project will continue to be upgraded and improved whenever I have free time.
