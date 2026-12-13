# YuuDesk

[English](README.md) | [Tiếng Việt](README.vi.md) | [简体中文](README.zh-CN.md) | [Detailed Docs](docs.md)

Give your Windows desktop a personal touch. Group shortcuts, sort files automatically and keep your wallpaper in view.

YuuDesk builds directly on the architecture and interface of **[PecoFence](https://github.com/DayuanJiang/PecoFence)** by **DayuanJiang**, with a refined interface, faster access to everyday controls and new organizing tools.

## Core features

- Group icons in resizable fences, combine them into tabs or show a live folder.
- Sort new files with rules and tidy existing icons on demand.
- Open the Hub with `Ctrl+Alt+H`, manage private fences in Vault and edit several fences at once.
- Choose Fluent or Liquid Glass and switch between English, Vietnamese and Simplified Chinese.

## What YuuDesk adds to PecoFence

- **Auto-Organizer** matches apps to existing fences by shortcut target and file details, then fits and aligns fences per monitor.
- **Quick Control Hub & Vault** bring common settings together and let you hide a fence behind a password. Files remain unencrypted.
- **Batch Edit & Space preview** let you style selected fences together and preview images or text without a separate viewer.

## Installation & quick setup

1. On **Windows 10 or 11 x64**, install Git, Rust 1.95+ with Cargo (MSVC), Visual Studio Build Tools (Desktop development with C++ and Windows SDK) and the WebView2 Runtime.
2. Build and launch from PowerShell.

```powershell
git clone https://github.com/nguyenminhhieu19nht/YuuDesk.git
cd YuuDesk
cargo build --release --locked
Copy-Item third_party/webview2/WebView2Loader.x64.dll target/release/WebView2Loader.dll
.\target\release\pecofence.exe --portable
```

3. Open **Settings → General** from the tray to pick a language and theme. Choose **New fence** from the tray and drag icons into it.
4. Keep `--portable` to save settings in `target\release\config\config.json`. Omit it to use `%APPDATA%\PecoFence\config.json`.

## More information

[Detailed docs](docs.md) cover shortcuts, backups, configuration and the CLI. · [Apache 2.0](LICENSE)

*This project will continue to be upgraded and improved whenever I have free time.*
