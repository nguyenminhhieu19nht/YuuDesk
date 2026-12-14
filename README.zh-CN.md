# YuuDesk 2.0.0-beta

[下载 Windows x64 ZIP](https://github.com/nguyenminhhieu19nht/YuuDesk/releases/tag/v2.0.0-beta) · [打开 Pocket](https://nguyenminhhieu19nht.github.io/YuuDesk/)

解压后运行 `pecofence.exe`。打开「设置 → 栅栏 → 布局工作室」，预览五种排列、固定栅栏并检查重叠。也可以用手机扫码编辑布局，导出 JSON 后在电脑上导入预览。选中图片按空格可编辑并保存副本。

[English](README.md) | [Tiếng Việt](README.vi.md) | [简体中文](README.zh-CN.md) | [详细文档](docs.md)

![布局工作室示例](docs/images/studio-v2.png)

## 概览

按自己的喜好装点 Windows 桌面。将快捷方式分组，让文件自动归类，给壁纸留出更多空间。

YuuDesk 直接基于 **DayuanJiang** 开发的 **[PecoFence](https://github.com/DayuanJiang/PecoFence)** 的架构和界面，在此基础上优化了界面与操作体验，并新增了多种桌面整理工具。

## 核心功能

- 用可调整大小的栅栏归拢图标，将栅栏合并为标签页，或实时显示文件夹内容。
- 按规则自动归类新文件，随时整理已有图标。
- 按 `Ctrl+Alt+H` 打开快捷面板（Hub），管理私人保险箱（Vault），也可批量编辑栅栏。
- 可选 Fluent 或 Liquid Glass 外观，支持简体中文、英语和越南语。

## 相比 PecoFence 的新增功能

- **自动整理** 点击后重新扫描个人和公共桌面，根据栅栏名称、快捷方式目标和手动放入的应用来匹配已有栅栏。可以只归类应用，也可以按显示器调整大小、对齐栅栏。
- **快捷面板与私人保险箱** 集中常用设置，支持用密码隐藏栅栏内容。磁盘上的文件不会被加密。
- **批量编辑与空格预览** 可一次修改多个选中栅栏的外观，按空格键即可预览图片或文本。

## 安装与快速设置

1. 在 **Windows 10 或 11 x64** 上安装 Git、Rust 1.95+ 和 Cargo（MSVC）、Visual Studio 生成工具（使用 C++ 的桌面开发及 Windows SDK）以及 WebView2 运行时。
2. 在 PowerShell 中下载源码、编译并启动应用。

```powershell
git clone https://github.com/nguyenminhhieu19nht/YuuDesk.git
cd YuuDesk
cargo build --release --locked
Copy-Item third_party/webview2/WebView2Loader.x64.dll target/release/WebView2Loader.dll
.\target\release\pecofence.exe --portable
```

3. 从系统托盘打开**设置 → 常规**，选择语言和外观。点击**新建栅栏**，将图标拖入栅栏。
4. 保留 `--portable` 时，配置保存在 `target\release\config\config.json`。去掉该参数则使用 `%APPDATA%\PecoFence\config.json`。

## 了解更多

请参阅[详细文档](docs.md)，了解快捷键、备份、配置和命令行用法。 · [Apache 2.0 许可证](LICENSE)

*本项目将在我空闲时持续进行升级与完善。*
