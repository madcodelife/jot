//! Platforms without a native implementation yet: no permission is
//! needed, double taps and holds are not heard, the input source's
//! language is unknown, there is no iCloud Drive or Apple Notes, nothing
//! turns interface sounds off, and another app's selection is not read.

use crate::summon::SummonKey;

/// No permission to grant here.
pub(crate) fn is_trusted() -> bool {
    true
}

/// Nothing to ask for here.
pub(crate) fn request_trust() {}

/// No permissions to lead to, so no window.
pub(crate) fn show_permissions(
    _view: crate::permissions::PermissionsView,
    _presses: tokio::sync::mpsc::UnboundedSender<String>,
) {
}

pub(crate) fn update_permissions(_view: crate::permissions::PermissionsView) {}

pub(crate) fn hide_permissions() {}

/// Not heard here yet: `on_tap` is dropped.
pub(crate) fn watch_double_tap(_key: SummonKey, _on_tap: Box<dyn Fn() + Send>) {}

/// Not heard here yet: the listeners are dropped.
pub(crate) fn watch_double_tap_hold(
    _key: SummonKey,
    _on_start: Box<dyn Fn() + Send>,
    _on_end: Box<dyn Fn(bool) + Send>,
) {
}

/// Not heard here yet: the listener is dropped.
pub(crate) fn watch_app_keys(
    _key: SummonKey,
    _listener: Box<dyn Fn(crate::summon::AppKey) + Send>,
) {
}

/// Not known here: dictation falls back to the user's languages.
pub(crate) fn input_language() -> Option<String> {
    None
}

/// No iCloud Drive here.
pub(crate) fn icloud_drive() -> crate::folder::Drive {
    crate::folder::Drive {
        root: None,
        on: false,
    }
}

/// No trash folder to open here (the freedesktop.org trash and the Recycle Bin are not opened yet).
pub(crate) fn trash_folder() -> Option<std::path::PathBuf> {
    None
}

/// No system setting for interface sounds here: Jot's own setting decides.
pub(crate) fn ui_sounds_on() -> bool {
    true
}

/// No Apple Notes here.
pub(crate) const APPLE_NOTES: bool = false;

/// No Apple Notes to read here.
pub(crate) fn read_apple_notes(
    _on_progress: impl FnMut(u32, u32) + Send + 'static,
) -> Result<String, crate::apple_notes::ReadError> {
    Err(crate::apple_notes::ReadError::Unsupported)
}

/// Not read here yet: the capture shortcut finds nothing selected.
pub(crate) fn selected_text() -> Option<crate::capture::Selected> {
    None
}
