//! Windows display language (not the region/date-format preference).

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
}

/// PecoFence ships English (the default), Vietnamese and Simplified Chinese: every other
/// Windows display language reads `en`.
pub fn ui_language() -> &'static str {
    // A debug build takes it from a test: the language of a first start cannot be set any
    // other way before its first card shows (`scripts/wintest/tests/found-layout-cards.ps1`).
    #[cfg(debug_assertions)]
    if let Ok(tag) = pecofence_core::brand::var("PECOFENCE_TEST_UI_LANGUAGE") {
        return pecofence_core::i18n::Language::from_locale(&tag).tag();
    }
    // SAFETY: no arguments or pointers; available on every supported Windows version.
    let id = unsafe { GetUserDefaultUILanguage() };
    match id & 0x3ff {
        0x2a => "vi",
        0x04 => "zh-CN",
        _ => "en",
    }
}
