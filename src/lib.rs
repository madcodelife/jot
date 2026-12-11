//! The app's Rust code: what `App.tsx` imports from `jot/native`. Their
//! TypeScript declarations are generated from these types into
//! `.nsh/types/jot/native.d.ts`.
//!
//! - [`Notes`]: the notes folder (`jot_store::Store`) as a class, with its
//!   to-dos and a listener for changes made outside the app.
//! - [`When`]: the time phrases of a to-do line.
//! - [`Reminders`]: fires at the to-dos' due times while the app runs.
//! - [`Summon`]: a system-wide double tap of a modifier key.
//! - [`Folder`]: the system's folder dialog, and a folder shown in Finder.
//! - [`InputSource`]: the language of the keyboard input source, which
//!   dictation listens for.
//! - [`Connections`]: the AI apps Jot's MCP server is registered with
//!   (`connect`: one table of apps, their configuration files edited in
//!   place).
//! - [`AiAccess`]: whether AI apps may move notes to the Trash and rewrite
//!   them, in a file `jot-mcp` reads too.
//! - [`ActivityLog`]: the log where `jot-mcp` records what AI apps wrote,
//!   which `Notes::watch_activity` follows for the island.
//! - [`AppleNotes`]: importing the user's Apple Notes into the notes
//!   folder (the settings' "Import from Apple Notes").
//! - [`NativeBuild`]: the fingerprint of the app's native code, which an
//!   OTA package must have been published for.
//! - [`SoundEffects`]: whether the system lets apps play interface sound
//!   effects.
//! - [`VersionHistory`]: where the notes' earlier versions are kept, which
//!   `Notes::keep_history` takes.
//! - [`Capture`]: the text selected in the app in front, and the inbox
//!   entry it becomes (the capture shortcut).
//! - [`Permissions`]: the window beside System Settings that leads to the
//!   permissions Jot needs.
//!
//! Platform code lives in `platform/<os>.rs` behind one interface, so
//! `App.tsx` never checks the platform for these.

mod activity;
mod ai_access;
mod apple_notes;
mod capture;
mod connect;
mod connections;
mod folder;
mod input_source;
mod native_build;
mod notes;
mod permissions;
#[cfg(target_os = "macos")]
#[path = "platform/macos.rs"]
mod platform;
#[cfg(not(target_os = "macos"))]
#[path = "platform/other.rs"]
mod platform;
mod relay;
mod reminders;
mod sound_effects;
mod summon;
mod version_history;
mod when;

// `nsh-extra` is here for TSX (dictation's `Speech`), `nsh-base` for its `EmojiPicker` feature; no Rust uses them.
use nsh_base as _;
use nsh_core::prelude::*;
use nsh_extra as _;

pub use activity::{ActivityLog, AgentAction, AgentActivity};
pub use ai_access::AiAccess;
pub use apple_notes::{AppleNotes, AppleNotesImport};
pub use capture::{Capture, CapturedText};
pub use connections::{AiClient, Connections, GenericSetup, ManualReason};
pub use folder::{FailedNote, Folder, ICloudDrive, MovedNotes, RenamedNote};
pub use input_source::InputSource;
pub use native_build::NativeBuild;
pub use notes::{
    Conflict, ConflictChoice, Note, NoteImage, NoteMeta, NoteVersion, Notes, RenamedLinks,
    ResolvedConflict, SearchHit, Todo, TrashedNote,
};
pub use permissions::{PermissionRow, Permissions, PermissionsView};
pub use reminders::{DueEvent, Reminders};
pub use sound_effects::SoundEffects;
pub use summon::{Summon, SummonKey};
pub use version_history::VersionHistory;
pub use when::{When, WhenMatch};

/// The crate's UI set (`nsh.json` `"rust"`).
#[native_module("jot/native")]
fn native(registry: &mut Registry) {
    registry
        .class::<Notes>()
        .class::<Reminders>()
        .module::<When>()
        .module::<Summon>()
        .module::<Folder>()
        .module::<InputSource>()
        .module::<Connections>()
        .module::<ActivityLog>()
        .module::<AiAccess>()
        .module::<AppleNotes>()
        .module::<NativeBuild>()
        .module::<SoundEffects>()
        .module::<VersionHistory>()
        .module::<Capture>()
        .module::<Permissions>();
}
