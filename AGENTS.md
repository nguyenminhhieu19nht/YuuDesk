# AGENTS.md — PecoFence (working notes for AI agents)

PecoFence is a free, open-source Stardock **Fences** alternative for Windows 11/10: it hides
the real desktop icons and draws glass "fence" panels on a Composition (Direct2D + Windows
Composition) surface, with an offline WebView2 **Settings** page and a `pecofence-cli` that
lets AI agents configure a running instance. Rust workspace, version `1.0.1-beta`, edition 2024,
minimum Rust `1.95` (MSVC toolchain). Windows-only.

## Architecture (workspace crates — see docs/DEVELOPMENT.md)

| Crate | Responsibility |
|---|---|
| `crates/core` | Platform-independent models, `config.json` schema, rules, geometry, **i18n** |
| `crates/platform` | Win32/shell/desktop integration, display-language detection (`locale.rs`) |
| `crates/render` | Direct2D/Composition drawing, motion, glass |
| `crates/app` | Native windows, input, app state, Settings IPC (`ipc_server.rs`) |
| `crates/watchdog` | Restores desktop icons after an abnormal exit |
| `crates/shellhost` | `pecofence-shell.exe`: runs other programs' shell extensions out-of-process |
| `crates/ipc` | Wire protocol/DTOs shared by app and CLI |
| `crates/cli` | `pecofence-cli.exe`: console front end over a named pipe |
| `ui/` | `settings.html` (single-file Settings page), `i18n.js`, `themes/*.json` |
| `locales/` | `*.json` translation catalogs (keys = original Simplified-Chinese message) |
| `docs/store/v2-i18n/` | Store listing copy per language (`releaseNotes` first line used by update card) |

Binaries: `pecofence.exe`, `pecofence-watchdog.exe`, `pecofence-shell.exe`,
`pecofence-cli.exe`, `WebView2Loader.dll` (must sit next to the exe). `vendor/` carries
patched `windows-composition` / `windows-canvas` / `windows-webview`; keep their licenses.

## Build & test (from repo root)

```powershell
cargo build --release                 # optimized build
cargo test --workspace                # all Rust tests
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
python scripts/check-locales.py       # every source message covered in every language
node scripts/test-settings-ui.mjs     # serves a browser regression suite on http://127.0.0.1:43190
python scripts/test-language-smoke.py # (needs built binaries) live language switching
powershell -File scripts/cli-smoke.ps1
```

The dev box needs VS Build Tools (Desktop C++ + Windows SDK), Rust MSVC, Node, Python 3,
WebView2 Runtime. After a fresh build copy `third_party/webview2/WebView2Loader.x64.dll`
to `target/<profile>/WebView2Loader.dll`.

The `node scripts/test-settings-ui.mjs` suite's **"motion" block** (transition/animation
timing) needs a real compositor; a headless run leaves the page's `ready` class stuck and those
~11–14 timing tests fail regardless of code changes — the functional, layout and **language**
tests (~174) pass. Judge regressions by comparing failure *names*, not the raw count.

The suite is browser-driven (open the printed URL); a headless run is possible with
`msedge.exe --headless=new --virtual-time-budget=20000 --screenshot=out.png "<url>/?only=<test name>"`.
The server inlines `ui/design-tokens.css` at `__DESIGN_TOKENS__` exactly as `settings_host.rs`
does, so a Settings class that collides with a token class (the bug behind the mangled toggle:
the page wrapper was `class="switch"`, the Hub's pill) shows up in the suite too. Keep it that
way — serving the raw file hides the whole inline token sheet.

## Configuration

- Default: `%APPDATA%\PecoFence\config.json` (+ `notices.json`, `themes\`).
- Portable (`--portable`): `config\config.json` beside the exe; writes no autostart entry by
  itself, but the Settings "Start with Windows" toggle writes an `HKCU\...\Run` entry that
  launches the exe with `--portable`.
- `config.json` is owned by the app — never hand-edit it; use `pecofence-cli` (it talks to a
  running instance over a named pipe and prints JSON).

## Invariants — do not break

1. **Never move/modify real files by grouping.** Auto-sorting rules change fence *membership*
   only; only user-initiated file ops or folder "portal" moves touch disk.
2. **i18n:** PecoFence ships **exactly three** display languages: `en` (English, the default),
   `vi` (Tiếng Việt) and `zh-CN` (简体中文). Catalogs are keyed by the Simplified-Chinese source
   string; `zh-CN` shows the bare key (it has no catalog file), while `en.json` and `vi.json`
   hold every key. A new string in the UI (`settings.html` inline text / `t(...)`) or native code
   (`i18n::text`/`format`/`text_in`) MUST be added to **all** `locales/*.json`; `check-locales.py`
   enforces coverage + placeholders (`{0}`, `%1`). Adding a language would mean touching:
   `crates/core/src/i18n.rs` (enum, `from_locale`, `tag`, `SUPPORTED`, `set_language`/`language`
   byte map, `catalog`), `crates/platform/src/locale.rs`, `crates/core/src/updates.rs`
   `store_notes_url`, `ui/settings.html` `<select id="language">`, `scripts/check-locales.py`,
   `scripts/test-settings-ui.mjs` (`languageTags`), plus a `docs/store/v2-i18n/<tag>.json` (test
   `every_display_language_has_store_notes_with_a_first_line`). Windows UI language `0x2a` → `vi`,
   `0x04` → `zh-CN`, anything else → `en`. Notification strings must fit Windows' banner (≤130
   half-width chars; CJK counts 2).
3. **Portable** keeps all state in the project/config folder; `--no-hide-icons` and
   `--exit-after` are for isolated test runs. Real config/desktop must not be touched by tests.
4. Snapshot before bulk layout changes (`pecofence-cli snapshot save`); snapshots cover layouts
   only, not settings/rules/files.
5. Don't regenerate Win32 bindings by hand; `cargo run -p tool_bindgen`.

## Display languages

Three, exactly: `en` (English, the default), `vi` (Tiếng Việt) and `zh-CN` (简体中文). `zh-CN`
is the source language (its UI shows the bare Chinese key), so `locales/` holds only `en.json`
and `vi.json` plus the `docs/store/v2-i18n/en.json`, `vi.json`, `zh-CN.json` store copies. See the
i18n invariant above for the code/test/doc touch-points. The new deterministic features
(**Batch fence edit**, **Auto-Organizer**, **Deep App & File Classifier**) add their strings to
both catalogs too; see `crates/core/src/{auto_organize,app_classifier}.rs`.
