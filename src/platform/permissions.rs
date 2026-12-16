//! The permissions window (`crate::permissions`), AppKit's own, on the main thread: Jot's icon,
//! a title, and a card of the permissions, each with its picture, name, what it is for, and a
//! button or a "Granted" label. It sits beside System Settings' window, gliding there as AppKit
//! animates a frame, and follows it while it moves; it finds the window through the window list
//! (its bounds need no permission), retrying while the pane opens, and without one sits at the
//! right of the screen.
//!
//! The icon drags out as the app bundle's file URL: System Settings' Accessibility list takes an
//! app dropped in. A list entry the system keeps for an earlier build of Jot (an update signs the
//! app anew) shows its switch on and still does not let Jot in; removing it and dropping Jot in
//! again is the way back. While the view says `carry`, a hand carries a faint copy of the icon from
//! the window into the list, over and over (none with Reduce Motion, nor before the pane's window
//! is found), in a transparent window of its own that takes no clicks, as it crosses the window's
//! edge; a hint under the title says to drag it.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{
    AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send,
    sel,
};
use objc2_app_kit::{
    NSAppearance, NSAppearanceNameDarkAqua, NSBackingStoreType, NSBox, NSBoxType, NSButton,
    NSColor, NSCursor, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession,
    NSDraggingSource, NSEvent, NSFont, NSFontAttributeName, NSFontWeightSemibold,
    NSForegroundColorAttributeName, NSImage, NSImageView, NSPanel, NSRunningApplication, NSScreen,
    NSTextAlignment, NSTextField, NSTrackingArea, NSTrackingAreaOptions, NSView, NSWindow,
    NSWindowButton, NSWindowCollectionBehavior, NSWindowDelegate, NSWindowStyleMask,
    NSWindowTitleVisibility, NSWorkspace,
};
use objc2_foundation::{
    NSArray, NSBundle, NSDictionary, NSMutableAttributedString, NSNumber, NSPoint, NSRange, NSRect,
    NSSize, NSString, NSValue,
};
use tokio::sync::mpsc::UnboundedSender;

use super::{_dispatch_main_q, DISPATCH_TIME_NOW, dispatch_after_f, dispatch_time};
use crate::permissions::{PermissionRow, PermissionsView};

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    /// The windows' descriptions, front to back (a CFArray of CFDictionaries, retained: the
    /// Create Rule).
    fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> *mut c_void;
}

/// `kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements`.
const ON_SCREEN_WINDOWS: u32 = 1 | 16;

/// System Settings' bundle identifier.
const SYSTEM_SETTINGS: &str = "com.apple.systempreferences";

/// The window's measures, Rex's permissions window's taken from a screenshot (points): its width
/// and side margins; the icon's frame (the app icon has its own transparent margin) and how far
/// from the top it sits; the title's size and the gaps around it.
const WIDTH: f64 = 490.0;
const PADDING: f64 = 20.0;
const ICON: f64 = 96.0;
const TITLE_BAR: f64 = 33.0;
const TITLE_SIZE: f64 = 28.0;
const TITLE_GAP: f64 = 8.0;
const SECTION_GAP: f64 = 20.0;

/// A row: its top and side margins, the picture's tile (top aligned with the name) and the gap
/// after it, the name's and the detail's sizes, and the action's (a capsule) height and side
/// padding.
const ROW_PADDING: f64 = 12.0;
const SYMBOL: f64 = 34.0;
const SYMBOL_GAP: f64 = 12.0;
const SYMBOL_POINTS: f64 = 18.0;
const NAME_SIZE: f64 = 15.0;
const DETAIL_SIZE: f64 = 13.0;
const ACTION_HEIGHT: f64 = 24.0;
const ACTION_PADDING: f64 = 12.0;

/// Rex's colors (sRGB): the window, the list card and its border and separators, the picture's
/// tile, the action capsule, the granted capsule, and the texts.
const WINDOW_COLOR: u32 = 0x16181a;
const CARD_COLOR: u32 = 0x111417;
const CARD_BORDER: u32 = 0x37383a;
const SEPARATOR: u32 = 0x333434;
const TILE_COLOR: u32 = 0x1f2227;
const ACTION_COLOR: u32 = 0x202429;
const ACTION_HOVER: u32 = 0x2b3036;
const ACTION_PRESSED: u32 = 0x373c43;
const GRANTED_COLOR: u32 = 0x11211b;
const GRANTED_TEXT: u32 = 0x0ebd21;
const TITLE_TEXT: u32 = 0xe7eef5;
const NAME_TEXT: u32 = 0xf5fcfd;
const DETAIL_TEXT: u32 = 0x898e91;
const SYMBOL_TEXT: u32 = 0x868b8b;
const ACTION_TEXT: u32 = 0xedf2f2;
const CLOSE_COLOR: u32 = 0x464848;

/// The close button's size and its distance from the window's top left corner.
const CLOSE: f64 = 18.0;
const CLOSE_INSET: f64 = 7.0;

/// The window's and the carried copy's Spaces: every one, full-screen ones included.
const SPACES: NSWindowCollectionBehavior = NSWindowCollectionBehavior::CanJoinAllSpaces
    .union(NSWindowCollectionBehavior::FullScreenAuxiliary);

/// How long after the window glides beside System Settings the hand starts: AppKit animates the
/// glide for about 0.2 s, and the hand starts from where the window ends up.
const SETTLE: f64 = 0.45;

/// The carried copy: how long the move takes, when it starts in a round, and how long a round
/// lasts with the pause after it; the hand's size.
const MOVE: f64 = 1.3;
const LIFT: f64 = 0.2;
const ROUND: f64 = 2.4;
const HAND: f64 = 32.0;

/// Where in System Settings' window the copy is carried to: from its top right corner, into the
/// pane's list.
const DROP_FROM_RIGHT: f64 = 240.0;
const DROP_FROM_TOP: f64 = 190.0;

/// The gap between System Settings' window and the panel.
const GAP: f64 = 12.0;

/// How often, and how many times, the panel looks for System Settings' window while the pane
/// opens; once it is there, how often the panel looks again to follow it when it moves.
const RETRY: f64 = 0.25;
const TRIES: usize = 16;
const FOLLOW: f64 = 0.4;

/// The window and what draws the carried copy, made at the first show and kept.
struct Helper {
    panel: Retained<NSPanel>,
    content: Retained<Flipped>,
    icon: Retained<DragIcon>,
    overlay: Retained<NSWindow>,
    ghost: Retained<AnyObject>,
    /// System Settings' window where the panel last went beside it.
    beside: Cell<Option<NSRect>>,
    /// Whether the hand carries the copy, and which start of it is the latest (an earlier one that
    /// fires after a later was asked for does nothing).
    carrying: Cell<bool>,
    carry_start: Cell<usize>,
    /// Hears the window move (its delegate, which AppKit keeps weakly).
    _watcher: Retained<MoveWatcher>,
    /// What the window says, and the buttons' targets (a button keeps its target weakly).
    view: RefCell<Option<PermissionsView>>,
    targets: RefCell<Vec<Retained<RowTarget>>>,
    /// Where the presses go (App.tsx's listener), until the window closes.
    presses: RefCell<Option<UnboundedSender<String>>>,
}

thread_local! {
    /// The helper (main thread).
    static HELPER: RefCell<Option<Helper>> = const { RefCell::new(None) };
}

define_class!(
    /// A view measured from its top: the window's content is laid out top to bottom.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "JotFlippedView"]
    struct Flipped;

    impl Flipped {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl Flipped {
    fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        // SAFETY: NSView's designated initializer.
        unsafe { msg_send![Self::alloc(mtm), initWithFrame: frame] }
    }
}

define_class!(
    /// A row's button's target: a press reports the row's id.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "JotPermissionTarget"]
    #[ivars = String]
    struct RowTarget;

    impl RowTarget {
        #[unsafe(method(press:))]
        fn press(&self, _sender: Option<&AnyObject>) {
            report(self.ivars().clone());
        }
    }
);

impl RowTarget {
    fn new(mtm: MainThreadMarker, id: String) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(id);
        // SAFETY: NSObject's initializer.
        unsafe { msg_send![super(this), init] }
    }
}

define_class!(
    /// A row of the card: a press anywhere on it reports its id, as its button's does.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "JotPermissionRow"]
    #[ivars = String]
    struct RowView;

    impl RowView {
        // The window never takes the focus from System Settings: the first press counts.
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDownCanMoveWindow))]
        fn mouse_down_can_move_window(&self) -> bool {
            false
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _event: &NSEvent) {
            report(self.ivars().clone());
        }

        // A press on the row's texts or picture is a press on the row: only its button keeps its
        // own presses.
        #[unsafe(method(hitTest:))]
        fn hit_test(&self, point: NSPoint) -> *mut NSView {
            // SAFETY: NSView's documented method, called on the superclass; the view it answers
            // lives in this one's tree, which outlives the call.
            let hit: *mut NSView = unsafe { msg_send![super(self), hitTest: point] };
            match unsafe { hit.as_ref() } {
                None => hit,
                Some(view) if view.isKindOfClass(class!(NSButton)) => hit,
                Some(_) => (self as *const Self).cast::<NSView>().cast_mut(),
            }
        }
    }
);

define_class!(
    /// The window's delegate: when it moves (the user drags it, or it glides beside System
    /// Settings), the carried copy stops at once and starts again from the icon where the window
    /// ends up, so it never starts from where the window was.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "JotPermissionsMoveWatcher"]
    struct MoveWatcher;

    unsafe impl NSObjectProtocol for MoveWatcher {}

    unsafe impl NSWindowDelegate for MoveWatcher {}

    impl MoveWatcher {
        #[unsafe(method(windowWillMove:))]
        fn will_move(&self, _notification: &AnyObject) {
            moved();
        }

        #[unsafe(method(windowDidMove:))]
        fn did_move(&self, _notification: &AnyObject) {
            moved();
        }
    }
);

impl MoveWatcher {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        // SAFETY: NSObject's initializer.
        unsafe { msg_send![Self::alloc(mtm), init] }
    }
}

/// The window moved: restarts the carried copy, after the current event (AppKit may report the
/// move while the helper is being changed).
fn moved() {
    extern "C" fn fire(_context: *mut c_void) {
        let window = HELPER.with_borrow(|helper| {
            let helper = helper.as_ref()?;
            if !helper.carrying.get() {
                return None;
            }
            helper.beside.get()
        });
        if let Some(window) = window {
            carry_to(window);
        }
    }
    // SAFETY: plain libdispatch calls; `fire` ignores its context.
    unsafe {
        let when = dispatch_time(DISPATCH_TIME_NOW, 0);
        dispatch_after_f(
            when,
            &raw const _dispatch_main_q,
            std::ptr::null_mut(),
            fire,
        );
    }
}

define_class!(
    /// A capsule button, as Rex's "Grant…": a shade lighter while the pointer is over it, and
    /// lighter still while it is pressed.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "JotCapsuleButton"]
    #[ivars = CapsuleState]
    struct CapsuleButton;

    impl CapsuleButton {
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        // NSButton tracks the press until the release (and sends its action then): pressed
        // meanwhile.
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.ivars().pressed.set(true);
            self.repaint();
            // SAFETY: NSResponder's documented method, called on the superclass.
            let () = unsafe { msg_send![super(self), mouseDown: event] };
            self.ivars().pressed.set(false);
            self.repaint();
        }

        #[unsafe(method(updateTrackingAreas))]
        fn update_tracking_areas(&self) {
            // SAFETY: NSView's documented method, called on the superclass.
            let () = unsafe { msg_send![super(self), updateTrackingAreas] };
            if self.trackingAreas().count() == 0 {
                let options = NSTrackingAreaOptions::MouseEnteredAndExited
                    | NSTrackingAreaOptions::ActiveAlways
                    | NSTrackingAreaOptions::InVisibleRect;
                // SAFETY: the owner is this view, which outlives its own tracking area.
                let area = unsafe {
                    NSTrackingArea::initWithRect_options_owner_userInfo(
                        NSTrackingArea::alloc(),
                        NSRect::ZERO,
                        options,
                        Some(self),
                        None,
                    )
                };
                self.addTrackingArea(&area);
                // A button made under the pointer (the window lays its rows out again after a
                // press) hears no "entered": it starts hovered.
                if let Some(window) = self.window() {
                    let point = self.convertPoint_fromView(window.mouseLocationOutsideOfEventStream(), None);
                    self.ivars().hovered.set(self.mouse_inRect(point, self.bounds()));
                    self.repaint();
                }
            }
        }

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &NSEvent) {
            self.ivars().hovered.set(true);
            self.repaint();
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            self.ivars().hovered.set(false);
            self.repaint();
        }
    }
);

/// Whether the pointer is over a capsule button, and whether it is pressed.
#[derive(Default)]
struct CapsuleState {
    hovered: Cell<bool>,
    pressed: Cell<bool>,
}

impl CapsuleButton {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(CapsuleState::default());
        // SAFETY: NSObject's initializer, which NSButton's designated one follows.
        unsafe { msg_send![super(this), init] }
    }

    fn repaint(&self) {
        let state = self.ivars();
        let color = if state.pressed.get() {
            ACTION_PRESSED
        } else if state.hovered.get() {
            ACTION_HOVER
        } else {
            ACTION_COLOR
        };
        paint_capsule(self, color);
    }
}

define_class!(
    /// Rex's close button: a gray circle with a cross, top left; the window's own is hidden.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "JotPermissionsClose"]
    struct CloseView;

    impl CloseView {
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDownCanMoveWindow))]
        fn mouse_down_can_move_window(&self) -> bool {
            false
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _event: &NSEvent) {
            hide();
        }
    }
);

impl CloseView {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let frame = NSRect::new(
            NSPoint::new(CLOSE_INSET, CLOSE_INSET),
            NSSize::new(CLOSE, CLOSE),
        );
        // SAFETY: NSView's designated initializer.
        let this: Retained<Self> = unsafe { msg_send![Self::alloc(mtm), initWithFrame: frame] };
        this.setWantsLayer(true);
        paint_capsule(&this, CLOSE_COLOR);
        // The cross as two bars crossing at the circle's center: a symbol image carries its own
        // insets and sits a little off center.
        let length = CLOSE * 0.44;
        let thickness = 1.5;
        // SAFETY: documented CALayer methods on the layer-backed view's layer and new sublayers;
        // the color is NSColor's documented CGColor.
        unsafe {
            let layer: Option<Retained<AnyObject>> = msg_send![&*this, layer];
            if let Some(layer) = layer {
                let color: *const c_void = msg_send![&*srgb(NAME_TEXT), CGColor];
                for angle in [std::f64::consts::FRAC_PI_4, -std::f64::consts::FRAC_PI_4] {
                    let bar: Retained<AnyObject> = msg_send![class!(CALayer), layer];
                    let () = msg_send![&*bar, setBounds: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(length, thickness))];
                    let () = msg_send![&*bar, setPosition: NSPoint::new(CLOSE / 2.0, CLOSE / 2.0)];
                    let () = msg_send![&*bar, setBackgroundColor: color];
                    let () = msg_send![&*bar, setCornerRadius: thickness / 2.0];
                    let () = msg_send![&*bar, setValue: &*NSNumber::new_f64(angle), forKeyPath: &*NSString::from_str("transform.rotation.z")];
                    let () = msg_send![&*layer, addSublayer: &*bar];
                }
            }
        }
        this
    }
}

impl RowView {
    fn new(mtm: MainThreadMarker, frame: NSRect, id: String) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(id);
        // SAFETY: NSView's designated initializer.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }
}

define_class!(
    /// The app's icon, which a press drags out as the app bundle's file URL.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "JotDragIcon"]
    #[ivars = Retained<NSImage>]
    struct DragIcon;

    unsafe impl NSObjectProtocol for DragIcon {}

    unsafe impl NSDraggingSource for DragIcon {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn operation_mask(&self, _session: &NSDraggingSession, _context: NSDraggingContext) -> NSDragOperation {
            NSDragOperation::Copy
        }
    }

    impl DragIcon {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.ivars().drawInRect(self.bounds());
        }

        // The panel never takes the focus from System Settings: the first press already drags.
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDownCanMoveWindow))]
        fn mouse_down_can_move_window(&self) -> bool {
            false
        }

        // A press alone does nothing; the drag starts as the pointer moves, as AppKit's own drags
        // do (`beginDraggingSession` with the press's event can be refused).
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _event: &NSEvent) {}

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            let bundle = NSBundle::mainBundle().bundleURL();
            let item = NSDraggingItem::initWithPasteboardWriter(
                NSDraggingItem::alloc(),
                ProtocolObject::from_ref(&*bundle),
            );
            let icon: &AnyObject = self.ivars().as_ref();
            // SAFETY: `contents` is an NSImage, which a dragging item takes as its image.
            unsafe { item.setDraggingFrame_contents(self.bounds(), Some(icon)) };
            let items = NSArray::from_retained_slice(&[item]);
            let source: &ProtocolObject<dyn NSDraggingSource> = ProtocolObject::from_ref(self);
            // SAFETY: the documented method; AppKit may refuse the drag and answer nil, which the
            // generated binding would panic on, so the answer is taken as optional here.
            let _session: Option<Retained<NSDraggingSession>> = unsafe {
                msg_send![self, beginDraggingSessionWithItems: &*items, event: event, source: source]
            };
        }
    }
);

impl DragIcon {
    fn new(mtm: MainThreadMarker, frame: NSRect, icon: Retained<NSImage>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(icon);
        // SAFETY: NSView's designated initializer.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }
}

/// Shows the window beside System Settings saying `view`, its presses going to `presses` (main
/// thread).
pub(crate) fn show(view: PermissionsView, presses: UnboundedSender<String>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let panel = HELPER.with_borrow_mut(|helper| {
        let helper = helper.get_or_insert_with(|| make(mtm));
        *helper.presses.borrow_mut() = Some(presses);
        helper.panel.clone()
    });
    // Already showing, it already follows System Settings' window.
    let showing = panel.isVisible();
    update(view);
    if !showing {
        panel.setFrameOrigin(fallback_origin(mtm, panel.frame().size));
    }
    panel.orderFrontRegardless();
    if !showing {
        place(0);
    }
}

/// Says `view` in the window, if it was made, and starts or stops the hand as it says (main
/// thread).
pub(crate) fn update(view: PermissionsView) {
    let start = HELPER.with_borrow(|helper| {
        let helper = helper.as_ref()?;
        let was = helper.carrying.replace(view.carry);
        let on = view.carry;
        *helper.view.borrow_mut() = Some(view);
        lay_out(helper);
        (was != on).then_some((on, helper.beside.get()))
    });
    match start {
        Some((true, Some(window))) => carry_to(window),
        Some((false, _)) => stop_carrying(),
        _ => {}
    }
}

/// Closes the window and stops the carried copy, if they show, and says so once (main thread).
pub(crate) fn hide() {
    let presses = HELPER.with_borrow(|helper| {
        let helper = helper.as_ref()?;
        helper.panel.orderOut(None);
        helper.beside.set(None);
        helper.carrying.set(false);
        helper.presses.borrow_mut().take()
    });
    stop_carrying();
    if let Some(presses) = presses {
        let _ = presses.send("close".to_owned());
    }
}

/// Reports a press to App.tsx's listener.
fn report(id: String) {
    HELPER.with_borrow(|helper| {
        if let Some(presses) = helper.as_ref().and_then(|h| h.presses.borrow().clone()) {
            let _ = presses.send(id);
        }
    });
}

fn make(mtm: MainThreadMarker) -> Helper {
    let size = NSSize::new(WIDTH, 320.0);
    // A transparent title bar over the content, with only its close button.
    let style = NSWindowStyleMask::Titled
        | NSWindowStyleMask::Closable
        | NSWindowStyleMask::FullSizeContentView
        | NSWindowStyleMask::NonactivatingPanel;
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        NSRect::new(NSPoint::new(0.0, 0.0), size),
        style,
        NSBackingStoreType::Buffered,
        false,
    );
    panel.setTitlebarAppearsTransparent(true);
    // Rex's near black, whatever the system's appearance: the window is dark, its text light.
    panel.setBackgroundColor(Some(&srgb(WINDOW_COLOR)));
    // SAFETY: AppKit's appearance name, and NSAppearanceCustomization's documented setter.
    unsafe {
        let dark = NSAppearance::appearanceNamed(NSAppearanceNameDarkAqua);
        let () = msg_send![&*panel, setAppearance: dark.as_deref()];
    }
    panel.setTitleVisibility(NSWindowTitleVisibility::Hidden);
    for button in [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ] {
        if let Some(button) = panel.standardWindowButton(button) {
            button.setHidden(true);
        }
    }
    panel.setMovableByWindowBackground(true);
    panel.setFloatingPanel(true);
    // On every Space, beside System Settings over a full-screen app too: a panel ordered front
    // otherwise stays on the Space it first showed on, and a second "Grant…" from another Space
    // showed nothing.
    panel.setCollectionBehavior(SPACES);
    // Jot is in the background while System Settings is in front: the window stays.
    panel.setHidesOnDeactivate(false);
    panel.setBecomesKeyOnlyIfNeeded(true);
    // SAFETY: kept in `HELPER`, so closing it with its button must not release it.
    unsafe { panel.setReleasedWhenClosed(false) };
    let content = Flipped::new(mtm, NSRect::new(NSPoint::new(0.0, 0.0), size));
    panel.setContentView(Some(&content));

    let path = NSBundle::mainBundle().bundlePath();
    let image = NSWorkspace::sharedWorkspace().iconForFile(&path);
    // The icon comes 32 points wide. Drawn into a rectangle it picks its sharpest picture, but a drag's image and a
    // layer's contents are made at the image's own size and then stretched: at its shown size they stay sharp.
    image.setSize(NSSize::new(ICON, ICON));
    let frame = NSRect::new(
        NSPoint::new((WIDTH - ICON) / 2.0, TITLE_BAR),
        NSSize::new(ICON, ICON),
    );
    let icon = DragIcon::new(mtm, frame, image.clone());

    // The carried copy's window: transparent, shadowless, above the panel, and clicks go through.
    // SAFETY: NSWindow's designated initializer; it is kept in `HELPER` (not released on close).
    let overlay = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            NSRect::new(NSPoint::new(0.0, 0.0), size),
            NSWindowStyleMask::Borderless,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    overlay.setOpaque(false);
    overlay.setBackgroundColor(Some(&NSColor::clearColor()));
    overlay.setHasShadow(false);
    overlay.setIgnoresMouseEvents(true);
    overlay.setCollectionBehavior(SPACES);
    overlay.setHidesOnDeactivate(false);
    // SAFETY: kept in `HELPER`; its level is just above the panel's.
    unsafe {
        overlay.setReleasedWhenClosed(false);
        // One level above the window: a press in the window brings it to the front of its level,
        // and the copy crossing it must stay in sight.
        let () = msg_send![&*overlay, setLevel: panel.level() + 1];
    }
    let scale = NSScreen::mainScreen(mtm).map_or(2.0, |screen| screen.backingScaleFactor());
    let hand = NSCursor::closedHandCursor().image();
    // SAFETY: documented CALayer methods; a layer takes an NSImage as its contents on macOS.
    let ghost: Retained<AnyObject> = unsafe {
        let ghost: Retained<AnyObject> = msg_send![class!(CALayer), layer];
        let () = msg_send![&*ghost, setContents: &*image];
        let () = msg_send![&*ghost, setContentsScale: scale];
        let () = msg_send![&*ghost, setBounds: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(ICON, ICON))];
        let () = msg_send![&*ghost, setOpacity: 0.0f32];
        let grip: Retained<AnyObject> = msg_send![class!(CALayer), layer];
        let () = msg_send![&*grip, setContents: &*hand];
        let () = msg_send![&*grip, setContentsScale: scale];
        let () = msg_send![&*grip, setFrame: NSRect::new(NSPoint::new((ICON - HAND) / 2.0, (ICON - HAND) / 2.0), NSSize::new(HAND, HAND))];
        let () = msg_send![&*ghost, addSublayer: &*grip];
        ghost
    };
    if let Some(view) = overlay.contentView() {
        view.setWantsLayer(true);
        // SAFETY: the layer-backed content view's layer.
        unsafe {
            let root: Option<Retained<AnyObject>> = msg_send![&*view, layer];
            if let Some(root) = root {
                let () = msg_send![&*root, addSublayer: &*ghost];
            }
        }
    }
    // Last: a move AppKit reports from now on finds the helper made.
    let watcher = MoveWatcher::new(mtm);
    panel.setDelegate(Some(ProtocolObject::from_ref(&*watcher)));
    Helper {
        panel,
        content,
        icon,
        overlay,
        ghost,
        beside: Cell::new(None),
        carrying: Cell::new(false),
        carry_start: Cell::new(0),
        _watcher: watcher,
        view: RefCell::new(None),
        targets: RefCell::new(Vec::new()),
        presses: RefCell::new(None),
    }
}

/// Lays the content out again from the view: the icon, the title, the hint while carrying, and
/// the card of rows; the window's height follows, its top staying where it was.
fn lay_out(helper: &Helper) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let view = helper.view.borrow();
    let Some(view) = view.as_ref() else { return };
    let content = &helper.content;
    for subview in content.subviews().iter() {
        subview.removeFromSuperview();
    }
    let mut targets = helper.targets.borrow_mut();
    targets.clear();
    let inner = WIDTH - PADDING * 2.0;

    content.addSubview(&helper.icon);
    content.addSubview(&CloseView::new(mtm));
    let mut y = TITLE_BAR + ICON + TITLE_GAP;
    let title = NSTextField::labelWithString(&NSString::from_str(&view.title), mtm);
    title.setSelectable(false);
    title.setFont(Some(&NSFont::boldSystemFontOfSize(TITLE_SIZE)));
    title.setTextColor(Some(&srgb(TITLE_TEXT)));
    title.setAlignment(NSTextAlignment::Center);
    let height = title.fittingSize().height;
    title.setFrame(NSRect::new(
        NSPoint::new(PADDING, y),
        NSSize::new(inner, height),
    ));
    content.addSubview(&title);
    y += height + SECTION_GAP;

    // The hint while the hand carries the icon, as Rex's: its first sentence bold, the rest
    // regular, light on a deep navy callout (both fixed, so it reads the same in either mode).
    if helper.carrying.get() {
        let hint = NSTextField::wrappingLabelWithString(&NSString::new(), mtm);
        hint.setSelectable(false);
        hint.setAttributedStringValue(&hint_text(&view.hint));
        hint.setAlignment(NSTextAlignment::Center);
        hint.setPreferredMaxLayoutWidth(inner - 40.0);
        let height = hint.fittingSize().height;
        let callout = card(
            mtm,
            NSRect::new(NSPoint::new(PADDING, y), NSSize::new(inner, height + 24.0)),
        );
        callout.setCornerRadius(10.0);
        callout.setFillColor(&srgb(0x18263d));
        callout.setBorderColor(&NSColor::clearColor());
        hint.setFrame(NSRect::new(
            NSPoint::new(20.0, 12.0),
            NSSize::new(inner - 40.0, height),
        ));
        add_to(&callout, &hint);
        content.addSubview(&callout);
        y += height + 24.0 + SECTION_GAP;
    }

    let rows: Vec<(Retained<RowView>, f64)> = view
        .rows
        .iter()
        .map(|row| {
            let (made, target) = row_view(mtm, row, &view.granted, inner);
            if let Some(target) = target {
                targets.push(target);
            }
            made
        })
        .collect();
    let total: f64 = rows.iter().map(|(_, height)| height).sum::<f64>();
    let list = card(
        mtm,
        NSRect::new(NSPoint::new(PADDING, y), NSSize::new(inner, total)),
    );
    let mut top = 0.0;
    for (ix, (row, height)) in rows.iter().enumerate() {
        let frame = NSRect::new(
            NSPoint::new(0.0, total - top - height),
            NSSize::new(inner, *height),
        );
        row.setFrame(frame);
        add_to(&list, row);
        if ix > 0 {
            let line = card(
                mtm,
                NSRect::new(
                    NSPoint::new(ROW_PADDING, total - top),
                    NSSize::new(inner - ROW_PADDING * 2.0, 1.0),
                ),
            );
            line.setCornerRadius(0.0);
            line.setBorderWidth(0.0);
            line.setFillColor(&srgb(SEPARATOR));
            add_to(&list, &line);
        }
        top += height;
    }
    content.addSubview(&list);
    y += total + PADDING;

    let mut frame = helper.panel.frame();
    let top_edge = frame.origin.y + frame.size.height;
    frame.size.height = y;
    frame.origin.y = top_edge - y;
    helper.panel.setFrame_display(frame, true);
}

/// The hint's text: 13 pt, its first sentence (up to the first "。" or ". ") bold, the rest
/// regular, in Rex's light blue-white.
fn hint_text(hint: &str) -> Retained<NSMutableAttributedString> {
    let split = hint
        .find('。')
        .map(|ix| ix + '。'.len_utf8())
        .or_else(|| hint.find(". ").map(|ix| ix + 1))
        .unwrap_or(hint.len());
    let text = NSMutableAttributedString::initWithString(
        NSMutableAttributedString::alloc(),
        &NSString::from_str(hint),
    );
    let units = |part: &str| part.encode_utf16().count();
    let all = NSRange::new(0, units(hint));
    let bold = NSRange::new(0, units(&hint[..split]));
    let color = srgb(0xe6edf3);
    // SAFETY: AppKit's attribute keys, with a font and a color as their values.
    unsafe {
        text.addAttribute_value_range(NSFontAttributeName, &NSFont::systemFontOfSize(13.0), all);
        text.addAttribute_value_range(NSForegroundColorAttributeName, &color, all);
        text.addAttribute_value_range(
            NSFontAttributeName,
            &NSFont::boldSystemFontOfSize(13.0),
            bold,
        );
    }
    text
}

/// An opaque sRGB color from its hex value, `0xRRGGBB`.
fn srgb(hex: u32) -> Retained<NSColor> {
    let channel = |shift: u32| f64::from((hex >> shift) & 0xff) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(channel(16), channel(8), channel(0), 1.0)
}

/// A rounded card (an NSBox of the custom kind) at `frame`.
fn card(mtm: MainThreadMarker, frame: NSRect) -> Retained<NSBox> {
    let card = NSBox::new(mtm);
    card.setBoxType(NSBoxType::Custom);
    card.setTitlePosition(objc2_app_kit::NSTitlePosition::NoTitle);
    card.setCornerRadius(12.0);
    card.setBorderWidth(1.0);
    card.setBorderColor(&srgb(CARD_BORDER));
    card.setFillColor(&srgb(CARD_COLOR));
    card.setContentViewMargins(NSSize::new(0.0, 0.0));
    card.setFrame(frame);
    card
}

/// Adds `view` to the content of `card`.
fn add_to(card: &NSBox, view: &NSView) {
    if let Some(content) = card.contentView() {
        content.addSubview(view);
    }
}

/// A row of the card (measured from its bottom, as an NSBox's content is): its picture, name,
/// what it is for, and its button or "Granted"; with its height, and the button's target.
fn row_view(
    mtm: MainThreadMarker,
    row: &PermissionRow,
    granted: &str,
    width: f64,
) -> ((Retained<RowView>, f64), Option<Retained<RowTarget>>) {
    // The action first: the text runs up to it.
    let target = (!row.granted).then(|| RowTarget::new(mtm, row.id.clone()));
    let action = match &target {
        Some(target) => capsule_button(mtm, &row.action, target),
        None => granted_capsule(mtm, granted),
    };
    let action_size = action.frame().size;
    let text_x = ROW_PADDING + SYMBOL + SYMBOL_GAP;
    let text_width = width - text_x - ROW_PADDING - action_size.width - 16.0;
    let name = NSTextField::labelWithString(&NSString::from_str(&row.title), mtm);
    name.setSelectable(false);
    name.setFont(Some(&NSFont::systemFontOfSize_weight(NAME_SIZE, unsafe {
        NSFontWeightSemibold
    })));
    name.setTextColor(Some(&srgb(NAME_TEXT)));
    let name_height = name.fittingSize().height;
    let detail = NSTextField::wrappingLabelWithString(&NSString::from_str(&row.detail), mtm);
    detail.setSelectable(false);
    detail.setFont(Some(&NSFont::systemFontOfSize(DETAIL_SIZE)));
    detail.setTextColor(Some(&srgb(DETAIL_TEXT)));
    detail.setPreferredMaxLayoutWidth(text_width);
    let detail_height = detail.fittingSize().height;
    let text_height = name_height + 2.0 + detail_height;
    let height = text_height.max(SYMBOL) + ROW_PADDING * 2.0;
    let view = RowView::new(
        mtm,
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, height)),
        row.id.clone(),
    );
    // Measured from the bottom (an NSBox's content): everything hangs from the row's top.
    let top = height - ROW_PADDING;
    name.setFrame(NSRect::new(
        NSPoint::new(text_x, top - name_height),
        NSSize::new(text_width, name_height),
    ));
    detail.setFrame(NSRect::new(
        NSPoint::new(text_x, top - name_height - 2.0 - detail_height),
        NSSize::new(text_width, detail_height),
    ));
    view.addSubview(&name);
    view.addSubview(&detail);

    let tile = card(
        mtm,
        NSRect::new(
            NSPoint::new(ROW_PADDING, top - SYMBOL),
            NSSize::new(SYMBOL, SYMBOL),
        ),
    );
    tile.setCornerRadius(8.0);
    tile.setBorderWidth(0.0);
    tile.setFillColor(&srgb(TILE_COLOR));
    if let Some(image) = symbol_image(&row.symbol, SYMBOL_POINTS) {
        let picture = NSImageView::imageViewWithImage(&image, mtm);
        picture.setContentTintColor(Some(&srgb(SYMBOL_TEXT)));
        // The symbol's own size: an image view draws a symbol at the size it was made at, not
        // its frame's.
        let inset = (SYMBOL - SYMBOL_POINTS * 1.2) / 2.0;
        picture.setFrame(NSRect::new(
            NSPoint::new(inset, inset),
            NSSize::new(SYMBOL - inset * 2.0, SYMBOL - inset * 2.0),
        ));
        add_to(&tile, &picture);
    }
    view.addSubview(&tile);

    // The action's middle on the name's.
    action.setFrameOrigin(NSPoint::new(
        width - ROW_PADDING - action_size.width,
        top - name_height / 2.0 - action_size.height / 2.0,
    ));
    view.addSubview(&action);
    ((view, height), target)
}

/// A capsule button saying `label`, whose press reports to `target`, as Rex's "Grant…".
fn capsule_button(mtm: MainThreadMarker, label: &str, target: &RowTarget) -> Retained<NSView> {
    let button = CapsuleButton::new(mtm);
    // SAFETY: the target answers `press:`, and `HELPER` keeps it while the button shows.
    unsafe {
        button.setTarget(Some(target));
        button.setAction(Some(sel!(press:)));
    }
    button.setBordered(false);
    button.setAttributedTitle(&styled(label, NSFont::systemFontOfSize(14.0), ACTION_TEXT));
    let width = button.fittingSize().width + ACTION_PADDING * 2.0;
    button.setFrame(NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(width, ACTION_HEIGHT),
    ));
    button.setWantsLayer(true);
    button.repaint();
    Retained::into_super(Retained::into_super(Retained::into_super(button)))
}

/// The green capsule of a granted permission: a check in a circle, then `label`.
fn granted_capsule(mtm: MainThreadMarker, label: &str) -> Retained<NSView> {
    let text = NSTextField::labelWithString(&NSString::new(), mtm);
    text.setSelectable(false);
    text.setAttributedStringValue(&styled(label, NSFont::systemFontOfSize(14.0), GRANTED_TEXT));
    let text_size = text.fittingSize();
    let mark = 15.0;
    let width = ACTION_PADDING + mark + 5.0 + text_size.width + ACTION_PADDING;
    let view = NSView::initWithFrame(
        NSView::alloc(mtm),
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, ACTION_HEIGHT)),
    );
    view.setWantsLayer(true);
    paint_capsule(&view, GRANTED_COLOR);
    if let Some(image) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str("checkmark.circle"),
        None,
    ) {
        let check = NSImageView::imageViewWithImage(&image, mtm);
        check.setContentTintColor(Some(&srgb(GRANTED_TEXT)));
        check.setFrame(NSRect::new(
            NSPoint::new(ACTION_PADDING, (ACTION_HEIGHT - mark) / 2.0),
            NSSize::new(mark, mark),
        ));
        view.addSubview(&check);
    }
    text.setFrame(NSRect::new(
        NSPoint::new(
            ACTION_PADDING + mark + 5.0,
            (ACTION_HEIGHT - text_size.height) / 2.0,
        ),
        text_size,
    ));
    view.addSubview(&text);
    view
}

/// The SF Symbol `name` drawn at `points`, regular weight.
fn symbol_image(name: &str, points: f64) -> Option<Retained<NSImage>> {
    let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(name),
        None,
    )?;
    // SAFETY: NSImageSymbolConfiguration's documented constructor (the weight is an
    // NSFontWeight, 0 for regular) and NSImage's documented method taking it.
    unsafe {
        let config: Retained<AnyObject> = msg_send![
            class!(NSImageSymbolConfiguration),
            configurationWithPointSize: points,
            weight: 0.0f64
        ];
        msg_send![&*image, imageWithSymbolConfiguration: &*config]
    }
}

/// Fills `view`'s layer with `color`, rounded to a capsule.
fn paint_capsule(view: &NSView, color: u32) {
    let height = view.frame().size.height;
    // SAFETY: the layer-backed view's layer, and NSColor's documented CGColor.
    unsafe {
        let layer: Option<Retained<AnyObject>> = msg_send![view, layer];
        if let Some(layer) = layer {
            let cg: *const c_void = msg_send![&*srgb(color), CGColor];
            let () = msg_send![&*layer, setBackgroundColor: cg];
            let () = msg_send![&*layer, setCornerRadius: height / 2.0];
        }
    }
}

/// `text` in `font` and the sRGB `color`.
fn styled(text: &str, font: Retained<NSFont>, color: u32) -> Retained<NSMutableAttributedString> {
    let string = NSMutableAttributedString::initWithString(
        NSMutableAttributedString::alloc(),
        &NSString::from_str(text),
    );
    let all = NSRange::new(0, text.encode_utf16().count());
    // SAFETY: AppKit's attribute keys, with a font and a color as their values.
    unsafe {
        string.addAttribute_value_range(NSFontAttributeName, &font, all);
        string.addAttribute_value_range(NSForegroundColorAttributeName, &srgb(color), all);
    }
    string
}

/// Starts the hand carrying the copy into `window`'s list, from where the panel goes beside it.
fn carry_to(_window: NSRect) {
    // The copy goes now, and comes back from where the window ends up once it settled there.
    stop_carrying();
    let Some(start) = HELPER.with_borrow(|helper| {
        let helper = helper.as_ref()?;
        let start = helper.carry_start.get().wrapping_add(1);
        helper.carry_start.set(start);
        Some(start)
    }) else {
        return;
    };
    extern "C" fn fire(context: *mut c_void) {
        let start = context as usize;
        let Some(ready) = HELPER.with_borrow(|helper| {
            let helper = helper.as_ref()?;
            let current = helper.carry_start.get() == start && helper.carrying.get();
            let window = helper.beside.get()?;
            current.then(|| (helper.panel.frame().origin, window))
        }) else {
            return;
        };
        let (panel, window) = ready;
        carry(
            panel,
            NSPoint::new(
                window.origin.x + window.size.width - DROP_FROM_RIGHT,
                window.origin.y + window.size.height - DROP_FROM_TOP,
            ),
        );
    }
    // SAFETY: plain libdispatch calls; `fire` takes the context as a number and never
    // dereferences it.
    unsafe {
        let when = dispatch_time(DISPATCH_TIME_NOW, (SETTLE * 1e9) as i64);
        dispatch_after_f(
            when,
            &raw const _dispatch_main_q,
            start as *mut c_void,
            fire,
        );
    }
}

/// Stops the carried copy and hides its window.
fn stop_carrying() {
    HELPER.with_borrow(|helper| {
        if let Some(helper) = helper {
            // SAFETY: a documented CALayer method.
            let () = unsafe { msg_send![&*helper.ghost, removeAllAnimations] };
            helper.overlay.orderOut(None);
        }
    });
}

/// Carries the icon's copy from the icon of the panel at `panel` (its origin, screen
/// coordinates) to `to` over and over: the overlay window covers both, and the copy appears,
/// moves and fades out in each round.
fn carry(panel: NSPoint, to: NSPoint) {
    HELPER.with_borrow(|helper| {
        let Some(helper) = helper else { return };
        // SAFETY: a documented NSWorkspace property.
        let reduce_motion: bool = unsafe {
            msg_send![&*NSWorkspace::sharedWorkspace(), accessibilityDisplayShouldReduceMotion]
        };
        // SAFETY: a documented CALayer method.
        let () = unsafe { msg_send![&*helper.ghost, removeAllAnimations] };
        if reduce_motion {
            helper.overlay.orderOut(None);
            return;
        }
        // The icon's center: the content is measured from the window's top.
        let size = helper.panel.frame().size;
        let from = NSPoint::new(panel.x + WIDTH / 2.0, panel.y + size.height - TITLE_BAR - ICON / 2.0);
        let (left, bottom) = (from.x.min(to.x) - ICON, from.y.min(to.y) - ICON);
        let (right, top) = (from.x.max(to.x) + ICON, from.y.max(to.y) + ICON);
        let area = NSRect::new(NSPoint::new(left, bottom), NSSize::new(right - left, top - bottom));
        helper.overlay.setFrame_display(area, false);
        let local = |p: NSPoint| NSPoint::new(p.x - left, p.y - bottom);
        let (start, end) = (local(from), local(to));
        // SAFETY: documented Core Animation classes and methods: in each round the copy appears
        // on the icon, moves to the list and fades out there; repeated until the panel closes.
        unsafe {
            let ghost = &*helper.ghost;
            let () = msg_send![ghost, setPosition: start];
            let path = NSString::from_str("position");
            let carry: Retained<AnyObject> = msg_send![class!(CABasicAnimation), animationWithKeyPath: &*path];
            let () = msg_send![&*carry, setFromValue: &*NSValue::valueWithPoint(start)];
            let () = msg_send![&*carry, setToValue: &*NSValue::valueWithPoint(end)];
            let () = msg_send![&*carry, setBeginTime: LIFT];
            let () = msg_send![&*carry, setDuration: MOVE];
            let () = msg_send![&*carry, setFillMode: &*NSString::from_str("both")];
            let ease: Retained<AnyObject> = msg_send![class!(CAMediaTimingFunction), functionWithName: &*NSString::from_str("easeInEaseOut")];
            let () = msg_send![&*carry, setTimingFunction: &*ease];
            let fade: Retained<AnyObject> = msg_send![class!(CAKeyframeAnimation), animationWithKeyPath: &*NSString::from_str("opacity")];
            let values = NSArray::from_retained_slice(&[
                NSNumber::new_f64(0.0),
                NSNumber::new_f64(0.85),
                NSNumber::new_f64(0.85),
                NSNumber::new_f64(0.0),
            ]);
            let times = NSArray::from_retained_slice(&[
                NSNumber::new_f64(0.0),
                NSNumber::new_f64(0.1),
                NSNumber::new_f64(0.85),
                NSNumber::new_f64(1.0),
            ]);
            let () = msg_send![&*fade, setValues: &*values];
            let () = msg_send![&*fade, setKeyTimes: &*times];
            let () = msg_send![&*fade, setDuration: LIFT + MOVE + 0.3];
            let group: Retained<AnyObject> = msg_send![class!(CAAnimationGroup), animation];
            let animations = NSArray::from_retained_slice(&[carry, fade]);
            let () = msg_send![&*group, setAnimations: &*animations];
            let () = msg_send![&*group, setDuration: ROUND];
            let () = msg_send![&*group, setRepeatCount: f32::INFINITY];
            let () = msg_send![ghost, addAnimation: &*group, forKey: &*NSString::from_str("carry")];
        }
        helper.overlay.orderFrontRegardless();
    });
}

/// Moves the panel beside System Settings' window, gliding there as AppKit animates a frame, and
/// keeps it there while the window moves; while the window is not there yet, looks again in a
/// moment. Stops once the panel is closed (which `hide` reports), or the window has been gone for a
/// while.
fn place(tries: usize) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some((panel, last, carrying)) = HELPER.with_borrow(|helper| {
        helper
            .as_ref()
            .map(|h| (h.panel.clone(), h.beside.get(), h.carrying.get()))
    }) else {
        return;
    };
    // Closed with its button: say so, and the carried copy goes with it.
    if !panel.isVisible() {
        hide();
        return;
    }
    match settings_window(mtm) {
        Some(window) => {
            if last != Some(window) {
                HELPER.with_borrow(|helper| {
                    if let Some(helper) = helper {
                        helper.beside.set(Some(window));
                    }
                });
                let mut frame = panel.frame();
                frame.origin = beside(mtm, window, frame.size);
                panel.setFrame_display_animate(frame, true, true);
                if carrying {
                    carry_to(window);
                }
            }
            after(FOLLOW, 0);
        }
        None if tries < TRIES => after(RETRY, tries + 1),
        None => {}
    }
}

/// Calls [`place`] with `tries` after `seconds`, on the main queue.
fn after(seconds: f64, tries: usize) {
    extern "C" fn fire(context: *mut c_void) {
        place(context as usize);
    }
    // SAFETY: plain libdispatch calls; `fire` takes the context as a number and never dereferences it.
    unsafe {
        let when = dispatch_time(DISPATCH_TIME_NOW, (seconds * 1e9) as i64);
        dispatch_after_f(
            when,
            &raw const _dispatch_main_q,
            tries as *mut c_void,
            fire,
        );
    }
}

/// System Settings' frontmost window, in AppKit's coordinates (from the bottom of the main screen).
fn settings_window(mtm: MainThreadMarker) -> Option<NSRect> {
    let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(
        SYSTEM_SETTINGS,
    ));
    let app = apps.firstObject()?;
    // SAFETY: a documented property, a `pid_t`.
    let pid: i32 = unsafe { msg_send![&*app, processIdentifier] };
    // SAFETY: a plain query; the array it returns is retained for us (the Create Rule), and a CFArray of
    // CFDictionaries is toll-free bridged to an NSArray of NSDictionaries.
    let list = unsafe {
        let raw = CGWindowListCopyWindowInfo(ON_SCREEN_WINDOWS, 0);
        Retained::from_raw(raw.cast::<NSArray<NSDictionary<NSString, AnyObject>>>())?
    };
    let number = |info: &NSDictionary<NSString, AnyObject>, key: &str| {
        info.objectForKey(&NSString::from_str(key))
            .and_then(|value| value.downcast::<NSNumber>().ok())
            .map(|n| n.doubleValue())
    };
    // Its biggest window: the main one. The Touch ID or password prompt that unlocking a pane
    // shows is a window of System Settings too, in front, and the panel must not jump beside it.
    let area = |bounds: &NSDictionary<NSString, AnyObject>| {
        number(bounds, "Width").unwrap_or(0.0) * number(bounds, "Height").unwrap_or(0.0)
    };
    let bounds = list
        .iter()
        .filter_map(|info| {
            let owner = number(&info, "kCGWindowOwnerPID")?;
            let layer = number(&info, "kCGWindowLayer")?;
            if owner as i32 != pid || layer != 0.0 {
                return None;
            }
            let value = info.objectForKey(&NSString::from_str("kCGWindowBounds"))?;
            // SAFETY: a plain NSObject query; then checked to be a dictionary, whose keys the window list makes strings.
            let dictionary: bool =
                unsafe { msg_send![&*value, isKindOfClass: class!(NSDictionary)] };
            dictionary.then(|| unsafe {
                Retained::cast_unchecked::<NSDictionary<NSString, AnyObject>>(value)
            })
        })
        .max_by(|a, b| area(a).total_cmp(&area(b)))?;
    let (x, y) = (number(&bounds, "X")?, number(&bounds, "Y")?);
    let (width, height) = (number(&bounds, "Width")?, number(&bounds, "Height")?);
    // The window list measures from the top of the main screen, AppKit from its bottom.
    let main_height = NSScreen::screens(mtm).firstObject()?.frame().size.height;
    Some(NSRect::new(
        NSPoint::new(x, main_height - y - height),
        NSSize::new(width, height),
    ))
}

/// Where the panel goes beside `window`: at its top right, or at its top left when the screen
/// ends first.
fn beside(mtm: MainThreadMarker, window: NSRect, panel: NSSize) -> NSPoint {
    let top = window.origin.y + window.size.height - panel.height;
    let right = window.origin.x + window.size.width + GAP;
    let visible = NSScreen::mainScreen(mtm).map(|screen| screen.visibleFrame());
    match visible {
        Some(area) if right + panel.width > area.origin.x + area.size.width => NSPoint::new(
            (window.origin.x - GAP - panel.width).max(area.origin.x),
            top,
        ),
        _ => NSPoint::new(right, top),
    }
}

/// Where the panel goes before System Settings' window is found: at the right of the screen, halfway down.
fn fallback_origin(mtm: MainThreadMarker, panel: NSSize) -> NSPoint {
    match NSScreen::mainScreen(mtm).map(|screen| screen.visibleFrame()) {
        Some(area) => NSPoint::new(
            area.origin.x + area.size.width - panel.width - GAP * 4.0,
            area.origin.y + (area.size.height - panel.height) / 2.0,
        ),
        None => NSPoint::new(0.0, 0.0),
    }
}
