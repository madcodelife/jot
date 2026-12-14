//! macOS: the Accessibility permission, AppKit's event monitors, the
//! main dispatch queue for the hold's timer, and the keyboard input source
//! (Carbon's Text Input Sources), whether iCloud Drive is on, whether
//! interface sound effects are, Apple Notes' notes (its scripting,
//! through `osascript`), and the text selected in the app in front (the
//! Accessibility API, else a copy read from the pasteboard).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2_app_kit::{
    NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSPasteboard, NSPasteboardItem,
    NSPasteboardTypeString, NSRunningApplication, NSWorkspace,
};
use objc2_foundation::{NSArray, NSDictionary, NSFileManager, NSNumber, NSString, NSURL};

use crate::summon::{AppKey, HOLD, Modifiers, SummonKey, Summoner, app_keys};

#[path = "permissions.rs"]
mod permissions;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: *const c_void) -> u8;
    static kAXTrustedCheckOptionPrompt: *const c_void;
    /// The element of the whole system, retained (the Create Rule).
    fn AXUIElementCreateSystemWide() -> CfRef;
    /// An attribute of an element, retained for us; 0 is success.
    fn AXUIElementCopyAttributeValue(element: CfRef, attribute: CfRef, value: *mut CfRef) -> i32;
    /// How long calls through `element` wait for the app to answer; 0 is success.
    fn AXUIElementSetMessagingTimeout(element: CfRef, seconds: f32) -> i32;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    /// An event source of its own state (`kCGEventSourceStatePrivate`), retained.
    fn CGEventSourceCreate(state: i32) -> CfRef;
    /// A key's press or release, retained.
    fn CGEventCreateKeyboardEvent(source: CfRef, key: u16, down: bool) -> CfRef;
    fn CGEventSetFlags(event: CfRef, flags: u64);
    fn CGEventPost(tap: u32, event: CfRef);
}

/// `kCGEventSourceStatePrivate`: the posted keys carry only the flags set on them, not the keys the user holds.
const EVENT_SOURCE_PRIVATE: i32 = -1;
/// `kCGHIDEventTap`: where the system's own key events enter.
const HID_EVENT_TAP: u32 = 0;
/// `kCGEventFlagMaskCommand`.
const FLAG_COMMAND: u64 = 1 << 20;
/// `kVK_ANSI_C`, the C key's virtual key code.
const KEY_C: u16 = 8;
/// How long the app in front may take to answer the Accessibility API, and to put its copy on the pasteboard.
const ASK_FOR: f32 = 0.5;
const COPY_WITHIN: std::time::Duration = std::time::Duration::from_millis(600);

/// A Core Foundation object (`CFTypeRef`).
type CfRef = *const c_void;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    /// The selected keyboard input source, retained (the Create Rule).
    fn TISCopyCurrentKeyboardInputSource() -> CfRef;
    /// One of a source's properties, not retained (the Get Rule).
    fn TISGetInputSourceProperty(source: CfRef, key: CfRef) -> CfRef;
    /// The key of a source's languages: a CFArray of CFStrings, BCP 47 tags,
    /// the one it is most used for first.
    static kTISPropertyInputSourceLanguages: CfRef;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: CfRef);
    fn CFGetTypeID(object: CfRef) -> usize;
    fn CFArrayGetTypeID() -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFArrayGetCount(array: CfRef) -> isize;
    fn CFArrayGetValueAtIndex(array: CfRef, index: isize) -> CfRef;
    /// A boolean preference of `app` (or of every app); `valid` says whether
    /// it is there and a boolean.
    fn CFPreferencesGetAppBooleanValue(key: CfRef, app: CfRef, valid: *mut u8) -> u8;
    /// The domain of every app (the global one, `defaults read -g`).
    static kCFPreferencesAnyApplication: CfRef;
}

// libdispatch, part of libSystem.
unsafe extern "C" {
    /// The main queue (`dispatch_get_main_queue()` is a macro for its
    /// address).
    static _dispatch_main_q: c_void;
    fn dispatch_time(when: u64, delta: i64) -> u64;
    fn dispatch_after_f(
        when: u64,
        queue: *const c_void,
        context: *mut c_void,
        work: extern "C" fn(*mut c_void),
    );
}

/// `DISPATCH_TIME_NOW`.
const DISPATCH_TIME_NOW: u64 = 0;

/// The Accessibility pane of System Settings.
const ACCESSIBILITY_PANE: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";

thread_local! {
    /// The event monitors, installed by the first listener and kept (main
    /// thread).
    static MONITORS: RefCell<Vec<Retained<AnyObject>>> = const { RefCell::new(Vec::new()) };
    /// The gestures' recognizers and listeners (main thread).
    static SUMMONER: RefCell<Option<Summoner>> = const { RefCell::new(None) };
    /// Whether this run asked for the permission already (main thread).
    static PROMPTED: Cell<bool> = const { Cell::new(false) };
}

/// Whether the app has the Accessibility permission.
pub(crate) fn is_trusted() -> bool {
    // SAFETY: a plain query without arguments, callable from any thread.
    unsafe { AXIsProcessTrusted() != 0 }
}

/// Asks for the Accessibility permission (main thread): the system's prompt,
/// which also lists the app in the pane; the pane itself when this run
/// asked before (the system prompts once per app, so a second request
/// would show nothing).
pub(crate) fn request_trust() {
    if is_trusted() {
        return;
    }
    if PROMPTED.replace(true) {
        open_accessibility_pane();
        return;
    }
    // SAFETY: the framework's constant, a CFString, which is toll-free
    // bridged to NSString and lives as long as the process.
    let key = unsafe { &*kAXTrustedCheckOptionPrompt.cast::<NSString>() };
    let yes = NSNumber::new_bool(true);
    let options = NSDictionary::from_slices(&[key], &[&*yes]);
    // SAFETY: `options` is a valid NSDictionary (a CFDictionary, toll-free
    // bridged) that outlives the call.
    unsafe { AXIsProcessTrustedWithOptions(Retained::as_ptr(&options).cast()) };
}

pub(crate) use permissions::{
    hide as hide_permissions, show as show_permissions, update as update_permissions,
};

fn open_accessibility_pane() {
    if let Some(url) = NSURL::URLWithString(&NSString::from_str(ACCESSIBILITY_PANE)) {
        NSWorkspace::sharedWorkspace().openURL(&url);
    }
}

/// Calls `on_tap` (on the main thread) when `key` is tapped twice, in any
/// app; replaces the earlier listener. Main thread only.
pub(crate) fn watch_double_tap(key: SummonKey, on_tap: Box<dyn Fn() + Send>) {
    with_summoner(|summoner| summoner.set_tap(key, on_tap));
}

/// Calls `on_start` (on the main thread) when `key` is tapped, then pressed
/// again and held, in any app, and `on_end` when the hold ends (cancelled
/// or not); replaces the earlier listeners. Main thread only.
pub(crate) fn watch_double_tap_hold(
    key: SummonKey,
    on_start: Box<dyn Fn() + Send>,
    on_end: Box<dyn Fn(bool) + Send>,
) {
    with_summoner(|summoner| summoner.set_hold(key, on_start, on_end));
}

/// The watched key's listener in the app's own windows (main thread), and the modifiers last seen there.
type AppKeys = (SummonKey, Box<dyn Fn(AppKey)>, Modifiers);

thread_local! {
    /// `watch_app_keys`' listener (main thread).
    static APP_KEYS: RefCell<Option<AppKeys>> = const { RefCell::new(None) };
    /// Its local monitor, installed by the first listener and kept (main thread).
    static APP_KEYS_MONITOR: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}

/// Calls `listener` (on the main thread) as `key` goes down and comes up in
/// this app's windows, and as another key or modifier goes down there,
/// whatever has the focus: a local monitor sees the events before the first
/// responder (a field's editor too) gets them. Replaces the earlier
/// listener. Main thread only.
pub(crate) fn watch_app_keys(key: SummonKey, listener: Box<dyn Fn(AppKey) + Send>) {
    let now = modifiers(NSEvent::modifierFlags_class());
    APP_KEYS.with_borrow_mut(|keys| *keys = Some((key, listener, now)));
    if APP_KEYS_MONITOR.with_borrow(Option::is_some) {
        return;
    }
    let local = RcBlock::new(|event: NonNull<NSEvent>| -> *mut NSEvent {
        // SAFETY: AppKit passes a valid event for the call.
        let borrowed = unsafe { event.as_ref() };
        APP_KEYS.with_borrow_mut(|keys| {
            let Some((key, listener, last)) = keys else {
                return;
            };
            if borrowed.r#type() == NSEventType::FlagsChanged {
                let now = modifiers(borrowed.modifierFlags());
                for change in app_keys(*key, *last, now) {
                    listener(change);
                }
                *last = now;
            } else if !borrowed.isARepeat() {
                listener(AppKey::other());
            }
        });
        // Passed on unchanged: the app's windows still get every key.
        event.as_ptr()
    });
    let mask = NSEventMask::FlagsChanged | NSEventMask::KeyDown;
    // SAFETY: the block returns the event it got, a valid pointer.
    let monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local) };
    APP_KEYS_MONITOR.with_borrow_mut(|kept| *kept = monitor);
}

/// Runs `f` on the summoner, installing the event monitors the first time.
fn with_summoner(f: impl FnOnce(&mut Summoner)) {
    SUMMONER.with_borrow_mut(|summoner| f(summoner.get_or_insert_with(Summoner::new)));
    if MONITORS.with_borrow(Vec::is_empty) {
        install_monitors();
    }
}

/// Feeds the keyboard's and mouse's events to the summoner.
///
/// A global monitor hears the events sent to other apps (with the
/// Accessibility permission), a local one those sent to this app's own
/// windows, which the global one never gets. A modifier's release is a
/// `FlagsChanged` event like its press, so no key-up events are needed.
fn install_monitors() {
    let handle: Rc<dyn Fn(&NSEvent)> = Rc::new(|event: &NSEvent| {
        let kind = event.r#type();
        let armed = SUMMONER.with_borrow_mut(|summoner| {
            let summoner = summoner.as_mut()?;
            if kind == NSEventType::FlagsChanged {
                summoner.modifiers(modifiers(event.modifierFlags()), event.timestamp())
            } else if kind == NSEventType::KeyDown {
                summoner.key_down();
                None
            } else {
                summoner.button_down();
                None
            }
        });
        if let Some(press) = armed {
            after_hold(press);
        }
    });
    let mask = NSEventMask::FlagsChanged
        | NSEventMask::KeyDown
        | NSEventMask::LeftMouseDown
        | NSEventMask::RightMouseDown
        | NSEventMask::OtherMouseDown;
    let global = {
        let handle = handle.clone();
        // SAFETY (deref): AppKit passes a valid event for the call.
        RcBlock::new(move |event: NonNull<NSEvent>| handle(unsafe { event.as_ref() }))
    };
    let local = {
        let handle = handle.clone();
        RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
            // SAFETY: AppKit passes a valid event for the call.
            handle(unsafe { event.as_ref() });
            // Passed on unchanged: the app's windows still get every key.
            event.as_ptr()
        })
    };
    let mut installed = Vec::new();
    if let Some(monitor) = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global) {
        installed.push(monitor);
    }
    // SAFETY: the block returns the event it got, a valid pointer.
    if let Some(monitor) =
        unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local) }
    {
        installed.push(monitor);
    }
    MONITORS.with_borrow_mut(|monitors| *monitors = installed);
}

/// Calls the summoner's `tick` with `press` on the main thread `HOLD`
/// later. The press's time travels as the context pointer's bits, so
/// nothing is allocated; a timer whose press was released or followed by
/// other input finds nothing to start.
fn after_hold(press: f64) {
    extern "C" fn fire(context: *mut c_void) {
        let press = f64::from_bits(context as usize as u64);
        SUMMONER.with_borrow_mut(|summoner| {
            if let Some(summoner) = summoner {
                summoner.tick(press);
            }
        });
    }
    // Pointers are 64 bits on every Mac.
    let context = press.to_bits() as usize as *mut c_void;
    // SAFETY: plain libdispatch calls: `dispatch_time` takes any values;
    // `_dispatch_main_q` is the main queue, which lives as long as the
    // process; `fire` takes the context as a number and never dereferences it.
    unsafe {
        let when = dispatch_time(DISPATCH_TIME_NOW, (HOLD * 1e9) as i64);
        dispatch_after_f(when, &raw const _dispatch_main_q, context, fire);
    }
}

fn modifiers(flags: NSEventModifierFlags) -> Modifiers {
    Modifiers {
        shift: flags.contains(NSEventModifierFlags::Shift),
        control: flags.contains(NSEventModifierFlags::Control),
        alt: flags.contains(NSEventModifierFlags::Option),
        command: flags.contains(NSEventModifierFlags::Command),
    }
}

/// The first language of the keyboard input source selected now (`zh-Hans`
/// for Pinyin, `ja` for Kana, `en` for ABC), `None` for a source naming
/// none. Main thread: Text Input Sources belong to it in an AppKit app
/// (`InputSource.language` hops there).
pub(crate) fn input_language() -> Option<String> {
    // SAFETY: a plain query; the source it returns is retained for us and
    // released below, after the last use of what it holds.
    let source = unsafe { TISCopyCurrentKeyboardInputSource() };
    if source.is_null() {
        return None;
    }
    // SAFETY: `source` is a valid input source; the key is the framework's
    // constant, which lives as long as the process.
    let languages = unsafe { TISGetInputSourceProperty(source, kTISPropertyInputSourceLanguages) };
    let first = first_string(languages);
    // SAFETY: `source` came from a Copy function, so it is ours to release,
    // once; `languages` (owned by it) is not used after.
    unsafe { CFRelease(source) };
    first
}

/// `array`'s first element as a string, when `array` is a non-empty CFArray
/// whose first element is a CFString.
fn first_string(array: CfRef) -> Option<String> {
    // SAFETY: `array` is null or a valid CF object (a property of a live
    // source), so its type may be asked, and an array's count and elements
    // read; its elements are valid CF objects, not retained (the Get Rule),
    // and live as long as the array.
    unsafe {
        if array.is_null() || CFGetTypeID(array) != CFArrayGetTypeID() || CFArrayGetCount(array) < 1
        {
            return None;
        }
        let first = CFArrayGetValueAtIndex(array, 0);
        if first.is_null() || CFGetTypeID(first) != CFStringGetTypeID() {
            return None;
        }
        // A CFString is toll-free bridged to NSString; borrowed for the copy.
        let tag = (*first.cast::<NSString>()).to_string();
        (!tag.is_empty()).then_some(tag)
    }
}

/// iCloud Drive's root folder, and whether it is on: its folder is there and the user is signed in to iCloud
/// (`ubiquityIdentityToken`, which needs no entitlement). `NSFileManager`'s shared instance may be called from
/// any thread.
pub(crate) fn icloud_drive() -> crate::folder::Drive {
    let root = std::env::var_os("HOME").map(|home| {
        std::path::PathBuf::from(home).join("Library/Mobile Documents/com~apple~CloudDocs")
    });
    let on = root.as_ref().is_some_and(|root| root.is_dir())
        && NSFileManager::defaultManager()
            .ubiquityIdentityToken()
            .is_some();
    crate::folder::Drive { root, on }
}

/// The user's trash, which Finder opens: `~/.Trash`.
pub(crate) fn trash_folder() -> Option<std::path::PathBuf> {
    std::env::home_dir().map(|home| home.join(".Trash"))
}

/// Whether "Play user interface sound effects" (System Settings → Sound) is on: the global preference
/// `com.apple.sound.uiaudio.enabled`, absent (on) until the user first turns it off. Any thread; it reads the
/// preferences' cache, which the system keeps current.
pub(crate) fn ui_sounds_on() -> bool {
    let key = NSString::from_str("com.apple.sound.uiaudio.enabled");
    let mut valid = 0u8;
    // SAFETY: `key` is a valid NSString (a CFString, toll-free bridged) that outlives the call; the domain is the
    // framework's constant, which lives as long as the process; `valid` is a live `Boolean`.
    let on = unsafe {
        CFPreferencesGetAppBooleanValue(
            Retained::as_ptr(&key).cast(),
            kCFPreferencesAnyApplication,
            &mut valid,
        )
    };
    valid == 0 || on != 0
}

/// Apple Notes is here.
pub(crate) const APPLE_NOTES: bool = true;

/// Notes' scripting, run by `osascript` (src/platform/apple-notes.js).
const APPLE_NOTES_SCRIPT: &str = include_str!("apple-notes.js");

/// Every note of Apple Notes as JSON (`apple_notes::parse` reads it), through Notes' scripting run by `osascript`
/// (JavaScript for Automation). The first time, the system asks the user to let Jot control Notes, and this waits
/// for the answer; a refusal is `NotAuthorized` (Apple Events' -1743). Blocks while Notes answers, for
/// `apple_notes::READ_LIMIT` at most (then `TimedOut`, `osascript` killed): off the engine thread only. Calls
/// `on_progress` with the folders whose text is read, and of how many, as the script says it on stderr.
pub(crate) fn read_apple_notes(
    on_progress: impl FnMut(u32, u32) + Send + 'static,
) -> Result<String, crate::apple_notes::ReadError> {
    use crate::apple_notes::{READ_LIMIT, ReadError, output_within};

    let mut command = std::process::Command::new("/usr/bin/osascript");
    command.args(["-l", "JavaScript", "-e", APPLE_NOTES_SCRIPT]);
    let output = output_within(command, READ_LIMIT, on_progress)
        .map_err(|error| ReadError::Failed(format!("cannot run osascript: {error}")))?
        .ok_or(ReadError::TimedOut)?;
    if output.status.success() {
        return String::from_utf8(output.stdout)
            .map_err(|_| ReadError::Failed("Notes gave text that is not UTF-8".to_owned()));
    }
    Err(ReadError::of_osascript(&String::from_utf8_lossy(
        &output.stderr,
    )))
}

/// The text selected in the app in front, and its name: the focused element's selected text (the Accessibility API,
/// `kAXFocusedUIElement` → `kAXSelectedText`); when that gives none (an app that does not say, such as many web
/// views), a copy (⌘C, posted) read from the pasteboard, whose contents are put back after. `None` without the
/// Accessibility permission (neither works then), or when neither gives text. Off the main thread: it waits on the
/// app.
pub(crate) fn selected_text() -> Option<crate::capture::Selected> {
    if !is_trusted() {
        return None;
    }
    let text = accessibility_selection()
        .filter(|text| !text.trim().is_empty())
        .or_else(copied_selection)
        .filter(|text| !text.trim().is_empty())?;
    Some(crate::capture::Selected {
        text,
        app: front_app(),
    })
}

/// The name of the app in front ("Safari"); `None` for Jot itself or an app without one.
fn front_app() -> Option<String> {
    if NSRunningApplication::currentApplication().isActive() {
        return None;
    }
    let name = NSWorkspace::sharedWorkspace()
        .frontmostApplication()?
        .localizedName()?
        .to_string();
    (!name.trim().is_empty()).then_some(name)
}

/// `element`'s attribute `name`, retained for the caller (who releases it); `None` when the app gives none.
fn ax_attribute(element: CfRef, name: &str) -> Option<CfRef> {
    let name = NSString::from_str(name);
    let mut value: CfRef = std::ptr::null();
    // SAFETY: `element` is a live AXUIElement; `name` is a valid NSString (a CFString, toll-free bridged) that
    // outlives the call; `value` is a live out pointer, which the call fills with a retained object on success.
    let error = unsafe {
        AXUIElementCopyAttributeValue(element, Retained::as_ptr(&name).cast(), &mut value)
    };
    (error == 0 && !value.is_null()).then_some(value)
}

/// The selected text of the focused element, through the Accessibility API.
fn accessibility_selection() -> Option<String> {
    // SAFETY: a plain constructor; the element is ours to release, once, below.
    let system = unsafe { AXUIElementCreateSystemWide() };
    if system.is_null() {
        return None;
    }
    // SAFETY: `system` is a live element. A slow app makes the calls below give up rather than wait the default 6 s.
    unsafe { AXUIElementSetMessagingTimeout(system, ASK_FOR) };
    let focused = ax_attribute(system, "AXFocusedUIElement");
    let text = focused.and_then(|focused| {
        let selected = ax_attribute(focused, "AXSelectedText");
        // SAFETY: `focused` came from a Copy function: ours to release, once, and not used after.
        unsafe { CFRelease(focused) };
        let selected = selected?;
        // SAFETY: `selected` is a valid CF object, retained for us; a CFString is toll-free bridged to NSString,
        // borrowed for the copy, then released once and not used after.
        unsafe {
            let text = (CFGetTypeID(selected) == CFStringGetTypeID())
                .then(|| (*selected.cast::<NSString>()).to_string());
            CFRelease(selected);
            text
        }
    });
    // SAFETY: `system` came from a Create function: ours to release, once, and not used after.
    unsafe { CFRelease(system) };
    text
}

/// The pasteboard's items, each type's data copied out, to put back after.
fn pasteboard_items(pasteboard: &NSPasteboard) -> Vec<Retained<NSPasteboardItem>> {
    let Some(items) = pasteboard.pasteboardItems() else {
        return Vec::new();
    };
    items
        .iter()
        .map(|item| {
            let copy = NSPasteboardItem::new();
            for kind in item.types().iter() {
                if let Some(data) = item.dataForType(&kind) {
                    copy.setData_forType(&data, &kind);
                }
            }
            copy
        })
        .collect()
}

/// The selection copied by the app in front (⌘C posted to it) and read from the pasteboard, which then has what it
/// had before again. `None` when the app copied nothing within `COPY_WITHIN` (nothing selected, or no Copy there).
fn copied_selection() -> Option<String> {
    let pasteboard = NSPasteboard::generalPasteboard();
    let before = pasteboard.changeCount();
    let kept = pasteboard_items(&pasteboard);
    post_copy();
    let deadline = std::time::Instant::now() + COPY_WITHIN;
    while pasteboard.changeCount() == before {
        if std::time::Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    // SAFETY: the framework's constant, which lives as long as the process.
    let text = pasteboard
        .stringForType(unsafe { NSPasteboardTypeString })
        .map(|text| text.to_string());
    pasteboard.clearContents();
    if !kept.is_empty() {
        let items: Vec<Retained<ProtocolObject<dyn objc2_app_kit::NSPasteboardWriting>>> = kept
            .into_iter()
            .map(ProtocolObject::from_retained)
            .collect();
        pasteboard.writeObjects(&NSArray::from_retained_slice(&items));
    }
    text
}

/// Posts ⌘C, a press and a release of C with Command alone, to the app in front.
fn post_copy() {
    // SAFETY: plain CoreGraphics calls; each object made here is ours to release, once, after its last use. A null
    // source is allowed (the events then have the default source); a null event is not posted.
    unsafe {
        let source = CGEventSourceCreate(EVENT_SOURCE_PRIVATE);
        for down in [true, false] {
            let event = CGEventCreateKeyboardEvent(source, KEY_C, down);
            if event.is_null() {
                continue;
            }
            CGEventSetFlags(event, FLAG_COMMAND);
            CGEventPost(HID_EVENT_TAP, event);
            CFRelease(event);
        }
        if !source.is_null() {
            CFRelease(source);
        }
    }
}
