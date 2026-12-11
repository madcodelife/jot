//! `Permissions`: the window that leads to the permissions Jot needs (macOS), beside System
//! Settings as it shows each one's pane. It lists them, each with what it is for and whether the
//! system grants it, a button for those it does not; a row is pressed whole, or by its button. app/permissions.ts says what the window says and what a press
//! does: System Settings' pane for that permission, and, for one whose list takes an app dragged
//! in (Accessibility), the hand carrying Jot's icon into it. The icon at the top of the window is
//! the one to drag.
//!
//! The window is AppKit's own (`platform::permissions`): NSH drags files into a view but not out
//! of one, and the window follows another app's window. Elsewhere there is nothing to show.

use nsh_core::prelude::*;

use crate::platform;
use crate::relay::relay;

/// The permissions window.
#[module]
pub struct Permissions;

#[module]
impl Permissions {
    /// Shows the window beside System Settings saying `view`, or says `view` in it when it
    /// shows; `listener` hears the presses: a row's `id` when its button is pressed, `"close"`
    /// when the window is closed. Replaces the listener of an earlier call.
    pub fn show(view: PermissionsView, listener: Callback<String>, cx: CallCx<'_>) {
        let presses = relay(cx, move |id: String| listener.post(id));
        // Every call goes through a task started in order with the calls before it, so an `update` right after
        // `show` reaches the main thread after it.
        cx.start(async move {
            let _ = run_on_main_thread(move || platform::show_permissions(view, presses)).await;
        });
    }

    /// Says `view` in the window, if it shows: the rows' states, or the one chosen, changed.
    pub fn update(view: PermissionsView, cx: CallCx<'_>) {
        cx.start(async move {
            let _ = run_on_main_thread(move || platform::update_permissions(view)).await;
        });
    }

    /// Closes the window, if it shows.
    pub fn hide(cx: CallCx<'_>) {
        cx.start(async move {
            let _ = run_on_main_thread(platform::hide_permissions).await;
        });
    }
}

/// What the window says.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct PermissionsView {
    /// Its title: "Manage Permissions".
    pub title: String,
    /// The hint while the hand carries the icon: drag it into the list.
    pub hint: String,
    /// The label of a granted permission.
    pub granted: String,
    /// The permissions, top to bottom.
    pub rows: Vec<PermissionRow>,
    /// The id of the row chosen last (no highlight, as Rex's: what it says is in `carry`).
    pub selected: String,
    /// Whether the hand carries Jot's icon from the window into System Settings' list, the hint
    /// saying to drag it there.
    pub carry: bool,
}

/// A permission in the window.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct PermissionRow {
    /// What a press of its button reports.
    pub id: String,
    /// An SF Symbol's name, its picture.
    pub symbol: String,
    /// Its name.
    pub title: String,
    /// What it is for.
    pub detail: String,
    /// Whether the system grants it: a label in place of the button.
    pub granted: bool,
    /// The button's label.
    pub action: String,
}
