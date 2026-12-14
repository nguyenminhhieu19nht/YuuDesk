//! Reads the four Windows layers the deep classifier feeds on: a shortcut's target, arguments
//! and working directory, and a program's PE version strings (`CompanyName`, `ProductName`,
//! `FileDescription`, `OriginalFilename`). No AI: only COM `IShellLinkW` and Win32 version APIs.

use crate::bindings::*;
use crate::wide::to_wide;
use std::path::{Path, PathBuf};
use windows_core::{BOOL, Interface, PCWSTR, PWSTR};

/// `(target, arguments, working_dir)` of a `.lnk`; arguments and working directory are `None`
/// when empty. `None` when the file cannot be read as a shortcut.
pub fn shortcut_targets(path: &Path) -> Option<(String, Option<String>, Option<String>)> {
    let w = to_wide(&path.to_string_lossy());
    // SAFETY: standard IShellLink usage; the path is NUL-terminated and outlives the call.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let persist: IPersistFile = link.cast().ok()?;
        persist
            .Load(PCWSTR(w.as_ptr()), STGM_READ as u32)
            .ok()
            .ok()?;
        let mut target = [0u16; 1024];
        link.GetPath(
            PWSTR(target.as_mut_ptr()),
            target.len() as i32,
            core::ptr::null_mut(),
            SLGP_RAWPATH,
        )
        .ok()
        .ok()?;
        let target = crate::wide::from_wide(&target);
        if target.is_empty() {
            return None;
        }
        let mut args = [0u16; 1024];
        let arguments = link
            .GetArguments(PWSTR(args.as_mut_ptr()), args.len() as i32)
            .ok()
            .ok()
            .map(|_| crate::wide::from_wide(&args).trim().to_string())
            .filter(|a| !a.is_empty());
        let mut dir = [0u16; 1024];
        let working_dir = link
            .GetWorkingDirectory(PWSTR(dir.as_mut_ptr()), dir.len() as i32)
            .ok()
            .ok()
            .map(|_| crate::wide::from_wide(&dir).trim().to_string())
            .filter(|d| !d.is_empty());
        Some((target, arguments, working_dir))
    }
}

windows_core::link!("version.dll" "system" fn GetFileVersionInfoSizeW(filename: PCWSTR, handle: *mut u32) -> u32);
windows_core::link!("version.dll" "system" fn GetFileVersionInfoW(filename: PCWSTR, handle: u32, len: u32, data: *mut core::ffi::c_void) -> BOOL);
windows_core::link!("version.dll" "system" fn VerQueryValueW(block: *const core::ffi::c_void, sub_block: PCWSTR, buffer: *mut *mut core::ffi::c_void, len: *mut u32) -> BOOL);

/// The four PE version strings of the program at `path`, each `None` when the file has no
/// version resource or the value is empty. `(CompanyName, ProductName, FileDescription,
/// OriginalFilename)`.
pub fn pe_version_strings(
    path: &Path,
) -> (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
) {
    let w = to_wide(&path.to_string_lossy());
    // SAFETY: standard version-info usage; buffers are sized and live across the calls.
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(w.as_ptr()), core::ptr::null_mut());
        if size == 0 {
            return (None, None, None, None);
        }
        let mut data = vec![0u8; size as usize];
        if !GetFileVersionInfoW(PCWSTR(w.as_ptr()), 0, size, data.as_mut_ptr().cast()).as_bool() {
            return (None, None, None, None);
        }
        let translations = query_translation(&data).unwrap_or_default();
        let read = |key: &str| -> Option<String> {
            for (lang, codepage) in &translations {
                let key_w = to_wide(&format!(
                    "\\StringFileInfo\\{lang:04x}{codepage:04x}\\{key}"
                ));
                if let Some(value) = query_value(&data, &key_w) {
                    if !value.trim().is_empty() {
                        return Some(value.trim().to_string());
                    }
                }
            }
            None
        };
        (
            read("CompanyName"),
            read("ProductName"),
            read("FileDescription"),
            read("OriginalFilename"),
        )
    }
}

/// `\VarFileInfo\Translation` entries: `(language, code_page)`.
fn query_translation(data: &[u8]) -> Option<Vec<(u16, u16)>> {
    let key = to_wide("\\VarFileInfo\\Translation");
    let (ptr, len) = query_block(data, &key)?;
    let count = len as usize / 4;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        // SAFETY: the block is `count` pairs of u16 (lang, codepage).
        let pair = unsafe { (ptr as *const u16).add(i * 2) };
        let (lang, codepage) = unsafe { (*pair, *pair.add(1)) };
        out.push((lang, codepage));
    }
    Some(out)
}

fn query_value(data: &[u8], key: &[u16]) -> Option<String> {
    let (ptr, len) = query_block(data, key)?;
    if len == 0 {
        return None;
    }
    // SAFETY: StringFileInfo returns a count of UTF-16 units (unlike binary Translation).
    let slice = unsafe { core::slice::from_raw_parts(ptr as *const u16, len as usize) };
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    Some(String::from_utf16_lossy(&slice[..end]))
}

fn query_block(data: &[u8], key: &[u16]) -> Option<(*mut core::ffi::c_void, u32)> {
    let mut ptr: *mut core::ffi::c_void = core::ptr::null_mut();
    let mut len = 0u32;
    // SAFETY: `data` is the version-info buffer; `key` is NUL-terminated and outlives the call.
    let ok = unsafe {
        VerQueryValueW(
            data.as_ptr().cast(),
            PCWSTR(key.as_ptr()),
            &mut ptr,
            &mut len,
        )
    };
    (ok.as_bool() && !ptr.is_null()).then_some((ptr, len))
}

/// The install directory an exe sits in (`C:\Program Files\…\App\App.exe` → that folder), used
/// as a path hint for the classifier's install-tree layer.
pub fn install_dir_of(exe: &Path) -> PathBuf {
    exe.parent().map(Path::to_path_buf).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_strings_are_not_cut_in_half() {
        let path =
            std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("explorer.exe");
        let (_, _, _, original) = super::pe_version_strings(&path);
        let original = original.unwrap().to_ascii_lowercase();
        assert!(matches!(
            original.as_str(),
            "explorer.exe" | "explorer.exe.mui"
        ));
    }
}
