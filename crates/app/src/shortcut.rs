//! PecoFence Shortcut's Windows side: the `.lnk` the Hub's button puts on the desktop, and
//! Windows' own snipping tool for 「快速截图」. Everything the shortcut needs is in
//! `crates/platform/src/shell.rs` (`create_named_shortcut`); this file decides what it points
//! at and with which arguments.

use std::path::{Path, PathBuf};
use windows_core::Result;

/// The name of the shortcut the Hub puts on the desktop (`PecoFence Shortcut.lnk`). Windows
/// shows the name without `.lnk`; a user may rename it afterwards, and the pin button then
/// finds the one it made by the record in the settings (`hub.desktopShortcut`).
pub const SHORTCUT_NAME: &str = "PecoFence Shortcut";

/// The arguments of the shortcut: the Hub's window, and `--portable` for a copy that keeps its
/// configuration beside the program.
pub fn shortcut_arguments(portable: bool) -> String {
    if portable {
        "--hub --portable".into()
    } else {
        "--hub".into()
    }
}

/// Makes or removes the desktop shortcut; returns the `.lnk`'s path when it was made.
pub fn set_desktop_shortcut(desktop: &Path, on: bool, portable: bool) -> Result<PathBuf> {
    let path = desktop.join(format!("{SHORTCUT_NAME}.lnk"));
    if !on {
        // Only the shortcut this button made: a `.lnk` of that name is PecoFence's own, and
        // the app leaves every other file alone.
        if path.exists() {
            std::fs::remove_file(&path).map_err(windows_core::Error::from)?;
        }
        return Ok(path);
    }
    let exe = std::env::current_exe().map_err(windows_core::Error::from)?;
    pecofence_platform::shell::create_named_shortcut(
        desktop,
        SHORTCUT_NAME,
        &exe,
        &shortcut_arguments(portable),
    )
}

/// 「快速截图」: Windows 11's snipping tool (`ms-screenclip:`) opens its own overlay, and the
/// shot it takes lands in the clipboard (and in the Pictures folder when the tool saves it).
/// The address is Windows' own, not a program PecoFence starts: nothing of another program's
/// code runs in PecoFence.
pub fn open_screenshot_tool() -> Result<()> {
    pecofence_platform::shell::shell_execute(Path::new("ms-screenclip:"), None, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shortcut_carries_the_hub_and_portable_only_where_it_belongs() {
        assert_eq!(shortcut_arguments(false), "--hub");
        assert_eq!(shortcut_arguments(true), "--hub --portable");
        assert_eq!(SHORTCUT_NAME, "PecoFence Shortcut");
    }
}
