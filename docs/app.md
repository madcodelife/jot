# The app

The app's Rust face (`jot/native`), the island, the list's rows and their motion, the to-do view's motion and Jot's
sounds, the themes of light and dark and their settings, the open note's keys and live preview, links between notes,
images pasted and dropped into it, a note's emoji, row actions, jotting without opening a note (quick notes, ⌥↩ and the capture shortcut), importing from Apple Notes,
updates and packaging. Part of [the architecture](architecture.md).

## The app's Rust face (`jot/native`, src/)

What App.tsx imports; the TypeScript is generated from these types. Platform code lives in `src/platform/<os>.rs`
behind one interface; App.tsx never checks the platform for these.

```ts
class Notes {                                   // wraps jot_store::Store
  constructor(dir: string);                     // creates the folder; throws on failure
  readonly dir: string;
  list(): NoteMeta[];
  search(query: string, limit: number): SearchHit[];
  read(title: string): Note | null;
  write(title: string, body: string): NoteMeta; // the editor's autosave
  create(title: string, body: string): NoteMeta;
  append(title: string, text: string): NoteMeta;   // after one blank line; creates the note (source "user") if missing
  removeLines(title: string, line: number, text: string): NoteMeta;  // the lines `text` spans from `line`, if still exactly those (else ERR_JOT_CHANGED), with the blank line `append` put before them: Undo of a filing
  rename(from: string, to: string): NoteMeta;
  delete(title: string): void;                  // for good; the app uses trash
  trash(title: string): TrashedNote;            // to the system trash; ERR_JOT_NOT_FOUND
  restore(token: number): NoteMeta;             // ERR_JOT_ALREADY_EXISTS (token stays good), ERR_JOT_NOT_FOUND (unknown / used token)
  path(title: string): string | null;           // the note's file (Folder.reveal shows it)
  watch(onChange: () => void): void;            // folder changed (debounced); replaces the previous listener
  watchActivity(log: string, listener: (activity: AgentActivity) => void): void;  // AI apps' writes to this folder from now on (the log: ActivityLog.path()); replaces the previous listener
  conflicts(title: string): Conflict[];         // iCloud's conflict versions, newest first
  resolveConflict(title: string, id: string, choice: "mine" | "theirs" | "both", copyTitle?: string | null): ResolvedConflict;  // ERR_JOT_CHANGED
  lock(title: string): NoteMeta;                // locked: true + the file's flag, mtime kept
  unlock(title: string): NoteMeta;
  settleLocks(): string[];                      // the missing half of each lock put back (folder opened / changed)
  setIcon(title: string, icon: string): NoteMeta;  // its emoji (`icon: "🍕"`), mtime kept; TypeError unless one emoji
  clearIcon(title: string): NoteMeta;           // its emoji taken away, mtime kept
  pin(title: string): NoteMeta;                 // pinned: true, mtime kept; ERR_JOT_LOCKED
  unpin(title: string): NoteMeta;               // its `pinned` lines out, mtime kept
  todos(): Todo[];
  setTodoDone(note: string, line: number, text: string, done: boolean): NoteMeta;
  setTodoDue(note: string, line: number, text: string, due: string | null /* "YYYY-MM-DDTHH:mm", else TypeError; null removes */): NoteMeta;  // ERR_JOT_CHANGED
  addTodo(text: string, due?: string | null /* "YYYY-MM-DDTHH:mm", else TypeError */, note?: string | null /* "待办" */): Todo;
  keepHistory(folder: string): void;            // keeps the notes' earlier versions there (VersionHistory.path()); none until called
  versions(title: string): NoteVersion[];       // its version history, newest first (storage.md)
  saveVersion(title: string): NoteVersion;      // keeps its text now, whenever the last version was kept
  restoreVersion(title: string, id: string): NoteMeta;  // the version's body back, the text now kept first; ERR_JOT_LOCKED, ERR_JOT_NOT_FOUND
  saveImage(note: string, image: string /* a base64 data: URL, Clipboard.readImage's */): string;  // saved in attachments/, the link back ("attachments/Trip%202026-11-28%2009.15.03.png"); TypeError unless an image
  attachFile(note: string, file: string /* a file: URL or a path */): string;  // a copy of an image file, as saveImage; TypeError unless an image (by its extension)
  image(link: string): string | null;           // the image a note's relative link points to, as a data: URL; null when not on this Mac (asked for), missing or outside the folder
}
interface NoteVersion { id: string; saved: number /* ms since epoch, kept at */; modified: number /* its text is from */; body: string }
interface NoteMeta { title: string; modified: number /* ms since epoch */; source: string | null /* null: the user; else the AI app's name, "Cursor" */; preview: string; downloading: boolean /* not on this Mac yet: read-only, empty */; locked: boolean /* read-only till unlocked */; icon?: string | null /* its emoji, "🍕" */; pinned: boolean /* at the top of the list */ }
interface Conflict { id: string; device: string | null; modified: number; body: string }
interface ResolvedConflict { note: NoteMeta; copy: NoteMeta | null }
// Errors also: ERR_JOT_NOT_DOWNLOADED (the note is not on this Mac yet; nothing was changed), ERR_JOT_LOCKED (the note
// is locked; nothing was changed).
interface Note { meta: NoteMeta; body: string }
interface SearchHit { meta: NoteMeta; snippet: string; titleMatch: boolean; pinyinMatch: boolean /* the title by pinyin (storage.md, Search) */ }
interface TrashedNote { title: string; token: number }   // the last 64 trashed per folder can be restored
interface Todo { note: string; line: number; text: string; done: boolean; due: string | null /* "2026-11-14T09:00" */; doneOn: string | null }

module ActivityLog {                            // the log jot-mcp records AI apps' writes in (src/activity.rs; mcp.md, The activity log)
  path(): string | null;                        // ~/Library/Application Support/Jot/activity.jsonl; null without a home folder
  append(path: string, activity: AgentActivity): void;  // a line, as jot-mcp writes it (tests)
}
interface AgentActivity { at: string /* local, "2026-11-26T14:30:05" */; dir: string; agent: string /* "Claude Code" */; action: "create" | "append" | "edit" | "todo" | "complete" | "reschedule" | "replace" | "trash"; title: string; previous?: string | null; inTrash?: string | null }
// watchActivity starts at the log's end and reads only the lines added (a rotated log followed), keeping those whose
// `dir` is the folder's, links resolved and, on the Mac, case aside.

module VersionHistory {                         // where the notes' earlier versions are kept (src/version_history.rs; storage.md)
  path(): string | null;                        // ~/Library/Application Support/Jot/history; null without a home folder
}

module When {                                   // phrases of every language are read whatever the locale
  parse(text: string, options?: WhenOptions): { start: number; end: number; due: string; label: string } | null;   // start/end: UTF-16 offsets
  normalizeLine(line: string, options?: WhenOptions): string | null;
}
interface WhenOptions {
  locale?: string;       // the label's language: "zh-Hans" (default), "zh-Hant", "en", "ja"; others label in English
  defaultTime?: string;  // "HH:mm" a date alone means, default "09:00"; anything else throws a TypeError
}

class Reminders {                               // fires at due times while the app runs
  constructor(notes: Notes);
  start(onDue: (event: { todos: Todo[]; missed: boolean }) => void): void;  // missed: they came due while the Mac slept
  snooze(note: string, line: number, minutes: number): void;               // in memory: fires again later
}
// The reminders' thread reads the folder again when it changes: a to-do given a new time fires at that time, and a
// snooze of it is dropped (the new time is the reminder now); one whose time was removed fires no more.

module Folder {                                 // the settings' notes folder (src/folder.rs)
  choose(start: string, button: string): Promise<string | null>;
  reveal(path: string): Promise<void>;
  showInTrash(path?: string | null): Promise<void>;  // a trashed note's file selected in Finder; without one (or gone), the Trash opened
  shown(path: string): string;                  // "~/Documents/Jot"
  icloud(): { path: string | null; available: boolean };   // Jot's folder in iCloud Drive; on = signed in + Drive on
  moveNotes(from: string, to: string): Promise<MovedNotes>; // Store::move_into, off the engine thread
}
interface MovedNotes { moved: string[]; renamed: { from: string; to: string }[]; same: string[]; failed: { title: string; error: string }[] }

module Summon {                                 // gestures of a modifier, system-wide
  isTrusted(): boolean;                         // macOS: Accessibility granted
  requestTrust(): void;                         // shows the system prompt / opens the pane
  onDoubleTap(key: "option" | "control", listener: () => void): void;      // replaces the previous listener
  // Tap, then press again and hold 250 ms: start; released: end. Another key or modifier pressed meanwhile ends it
  // with cancelled: true (mouse buttons do not). A second press released sooner is a double tap, never both.
  // Replaces the previous handlers; the key may differ from onDoubleTap's.
  onDoubleTapHold(key: "option" | "control", handlers: { start: () => void; end: (event: { cancelled: boolean }) => void }): void;
  // In Jot's own windows only, whatever has the focus there (the field and the note's text too, which report no key
  // to the views around them): `key` going down and up ("Alt" / "Control", as onKeyDown names it), and any other key
  // or modifier going down ("other"). No permission needed; replaces the previous listener.
  onAppKey(key: "option" | "control", listener: (event: { key: string; down: boolean }) => void): void;
}

module Connections {                            // the AI apps jot-mcp is registered with (src/connect.rs, src/connections.rs)
  server(): string | null;                      // jot-mcp: beside the executable (Jot.app/Contents/MacOS), else (debug builds only) this checkout's target/{release,debug}
  translocated(): boolean;                      // Jot runs from App Translocation's temporary path: nothing is connected (move it to Applications)
  clients(dir: string): Promise<AiClient[]>;    // every known app, its state for the notes folder `dir`
  connect(id: string, dir: string): Promise<AiClient>;     // registers `jot-mcp --dir <dir>`; rejects with why
  disconnect(id: string, dir: string): Promise<AiClient>;  // takes the `jot` entry out
  sync(dir: string): Promise<AiClient[]>;       // the folder changed: re-registers every connected app Jot can write (one it cannot stays connected elsewhere, `manual` saying why)
  generic(dir: string): { command: string; json: string }; // for any other app: the command line, the mcpServers JSON
}
interface AiClient {
  id: string;            // "claude-code" | "claude-desktop" | "cursor" | "vscode" | "windsurf" | "codex" | "gemini" | "zed"
  name: string;          // "Claude Code", "Claude", …
  installed: boolean;    // its app bundle or its settings folder is there
  connected: boolean;    // its configuration has `jot`
  current: boolean;      // … with this folder and this jot-mcp
  manual: "no-cli" | "unreadable" | "unsupported" | null;  // why Jot cannot do it itself (then: copy `snippet`)
  config: string;        // "~/.cursor/mcp.json"
  snippet: string;       // Claude Code's command, else the entry its file takes
  error: string | null;  // sync's failure for it
}
// One table (`connect::CLIENTS`) lists the apps: id, name, markers under ~ and app bundles that say it is installed,
// its configuration file and its form: Claude Code through its CLI (`claude mcp remove/add --scope user`; when `add`
// fails after `remove`, the old entry is put back with `claude mcp add-json` and the error says whether it was;
// `claude` looked for in ~/.local/bin, ~/.claude/local, /opt/homebrew/bin, /usr/local/bin, ~/.npm-global/bin,
// ~/.bun/bin, run with a PATH that has node, its output read as it runs, 30 s at most), JSON files (`mcpServers` /
// VS Code's `servers` with "type": "stdio" / Zed's `context_servers`, read only), Codex's TOML (`[mcp_servers.jot]`,
// edited with toml_edit, layout and comments kept). Writes change the `jot` entry only (an entry there keeps its other
// keys); a JSON file is written out again keeping its data, key order, indentation, CRLF and final newline, not its
// other formatting. A file that does not parse strictly, or whose servers are not an object / table, is refused (JSON
// with comments is read for the state, never written). Before Jot's first change the file is copied to
// `<file>.jot.bak` (kept from then on: copied again only when the file has no `jot`, or the backup is gone); the new
// file is a temporary one of its own beside it (`create_new`, the old permissions) renamed over it (a symlink is
// followed; a hard link is not kept). One change at a time per process (a lock around connect, disconnect, sync).
// A translocated Jot connects nothing; sync then keeps each app's command and moves the folder only. Tests run on a
// temporary home (`Env`).

module AiAccess {                                // the AI apps' permission (src/ai_access.rs): ai.json, which jot-mcp reads
  allowsTrashAndRewrite(): boolean;             // off when the file is missing
  set(allowTrashAndRewrite: boolean, language: string): void;  // throws when it cannot be written
}

module AppleNotes {                             // the settings' import from Apple Notes (src/apple_notes.rs; below)
  available(): boolean;                         // Apple Notes is here (macOS); asks the system nothing
  import(dir: string): Promise<AppleNotesImport>;  // reads every note of Notes, then Store::import into `dir`, off the engine thread
  // Rejects with ERR_JOT_NOT_AUTHORIZED (Jot may not control Notes), ERR_JOT_TIMED_OUT (Notes not read within
  // 10 minutes; nothing imported), ERR_JOT_UNSUPPORTED (no Apple Notes), else why.
}
interface AppleNotesImport { imported: number /* renamed ones too */; renamed: { from: string; to: string }[]; already: number; locked: number; deleted: number /* in Recently Deleted */; waiting: number /* a note of the title not downloaded */; failed: { title: string; error: string }[] }

module NativeBuild {                            // what the installed app was built from (src/native_build.rs)
  fingerprint(): string;                        // its native fingerprint, 16 hex digits; "dev" for a build without one (Updates, below)
}

module InputSource {                            // the keyboard input source selected now
  // Its first language, BCP 47 ("zh-Hans" for Pinyin, "ja", "en"); null where the platform does not say.
  // macOS: Carbon's Text Input Sources, read on the main thread (a promise for the hop).
  language(): Promise<string | null>;
}

module SoundEffects {                           // the system's setting for interface sounds (src/sound_effects.rs)
  // macOS: "Play user interface sound effects" (System Settings → Sound), the global preference
  // com.apple.sound.uiaudio.enabled read with CFPreferences (absent: on); no permission. true elsewhere.
  systemAllows(): boolean;
}

module Capture {                                // the capture shortcut (src/capture.rs; Jotting without a note, below)
  // The text selected in the app in front and its name (null for Jot itself); null when nothing is selected, without
  // the Accessibility permission, or off macOS. Off the engine thread (it waits on the app).
  selection(): Promise<CapturedText | null>;
  // The inbox entry of captured text: "- HH:mm <from>", then each line quoted under it ("  > …"); null for blank text.
  entry(text: string, time: string /* "HH:mm" */, from: string | null /* "from Safari", in Jot's language */): string | null;
}
interface CapturedText { text: string; app?: string | null }

module Permissions {                            // the permissions window, macOS (src/permissions.rs, src/platform/permissions.rs)
  // Shows the window beside System Settings saying `view` (or says it, when it shows); `listener` hears a row's id when
  // the row or its button is pressed, "close" when the window closes. Replaces the listener of an earlier call.
  show(view: PermissionsView, listener: (id: string) => void): void;
  update(view: PermissionsView): void;           // the states, or the row chosen, changed
  hide(): void;
}
interface PermissionsView {
  title: string; hint: string; granted: string;  // "Manage Permissions", the drag hint, "Granted"
  rows: PermissionRow[];
  selected: string;                              // the row chosen last (no highlight)
  carry: boolean;                                // the hand carries Jot's icon into System Settings' list, the hint shows
}
interface PermissionRow { id: string; symbol: string /* SF Symbol */; title: string; detail: string; granted: boolean; action: string }
```

**The permissions window** (app/permissions.ts, `openPermissions`; Rex's, copied from screenshots: its measures, its
colors, a dark appearance whatever the system's). Beside System Settings, it lists what Jot needs of the system:
Accessibility (the double press, capturing the selection) and notifications (the reminders), each with a "Granted"
capsule or a "Grant…" button. A row pressed anywhere switches System Settings to its pane: Accessibility's, with a hand
carrying a faint copy of Jot's icon from the window into the pane's list, over and over, and a hint above the list to
drag the icon there (the icon drags out as the app bundle's file URL); notifications', which asks first when the system
was never asked (the prompt is what lists Jot there), else opens Jot's own page (`NOTIFICATIONS_URL`), where the switch
is. While it shows, the states are read again every second, as they change in System Settings: a granted row turns
"Granted" and the hand stops. The settings' "Grant…" for the double press, "Grant…" under Reminders and the tray's
"Turn On Double-Press ⌥…" open it on their permission.

Why a drag for Accessibility: its list takes an app dropped in, and an entry the system keeps for an earlier build of
Jot (an update signs the app anew; ad hoc, a build is its code's hash) shows its switch on and still does not let Jot
in, and dropping Jot in again keeps that entry: it has to be removed with "−" first, as the hint says. Notifications'
page lists only the apps that asked, so it gets no drag.

How it is drawn: AppKit's own window (NSH drags files into a view but not out of one, and the window follows another
app's). It finds System Settings' biggest window in the window list (bounds need no permission; the Touch ID or
password prompt is a smaller window of it, which the panel must not jump beside), glides to its right (its left at the
screen's edge) and follows it, polling while it shows. The hand draws in a transparent window of its own one level
above the panel (a press in the panel brings the panel to the front of its level), which takes no clicks; it starts
once the window settled (0.45 s after it moves, its delegate hears every move), from where the icon is then. Both
windows show on every Space. Reduce Motion: no hand.
Dictation listens with `nsh-extra`'s `Speech` (`import { Speech } from "nsh-extra"`; `Cargo.toml` turns on its
`speech` feature, which brings the macOS microphone entitlement); headless tests speak through its fake,
`app.fake("nsh-extra/speech", …)`.
Dictation's language (`app/speechlang.ts`, pure): switched to while listening (the language tag, ⌘L: 中 → EN → 日 →
繁, kept for the run) › chosen in the settings › on "auto", the input source's when it is Chinese or Japanese › the
first of the user's languages that is Chinese, Japanese or English with a region › Jot's language in its usual region.
Holding ⌥ in the panel (`HOLD_MS`, 350 ms, alone: another key before it is ⌥ typing a character or a shortcut)
dictates into the open note when its text has the focus, else into the field, until ⌥ is let go. The panel hears ⌥
through `Summon.onAppKey` while its window has the focus, not its own `onKeyDown`: the field or the note's text has
the focus nearly always, and a focused input reports no key to the views around it.
The notch comes from NSH: `displays()` → `cutouts` (`nsh/desktop`). The island is on the primary display and hangs
from its notch; where it has none (an external display), from its top, only as tall as its content
([below](#where-the-island-is-placement-and-shape)). Settings let it be turned on and off on any display.

## The island and AI apps' writes (app/ui/Island.tsx)

The island says what an AI app writes to the notes folder on this Mac, from `jot-mcp`'s activity log
(`Notes.watchActivity`; [mcp.md](mcp.md#the-activity-log-storesrcactivityrs-mcp)), never from the folder: a note that
appears there may come from another Mac through iCloud Drive, and says nothing then. The list's rows still drop in for
any new note ([The list's motion](#the-lists-motion-appuinotelisttsx)), and an AI app's glows in the agents' orange
(`arriving`, from the note's `source`, wherever it was written): the list shows the folder as it is, and the rows need
nothing the log adds. The island shows only while Settings keep it on (`islandOn`).

How much it shows follows what was done:

- **A new note** (`create`): the island opens inside a glow of flowing colors (the theme's `island-aurora-*`) with a
  thin edge of the same colors; the app's avatar falls out of the notch and bounces to rest, and the title's letters
  rise in one after another. While the note is written (`T.timing.islandSheen`, 1.3 s) a sheen sweeps the title. Then
  the colors give way to a green flash, the label says the note is saved, the avatar hops and the check pops in; after
  `T.timing.islandHold` the content lifts out and the island closes. Each step waits for the one before.
- **Any other write**, said at once with no glow and no letters: "Claude · Added to" (`append`), "Edited" (`edit`),
  "Added a to-do to" (`todo`), "Completed a to-do in" (`complete`), "Changed a reminder in" (`reschedule`), each over
  the note's title; the avatar falls, the check pops in as it lands, and the island closes after
  `T.timing.islandLightHold`. A rewrite (`replace`) says "Rewrote · the old version is in Version History" and stays
  `T.timing.islandReplaceHold`; a note moved to the Trash (`trash`) says "Moved to the Trash".
- **Several writes in a row** of one app to one note, each within `T.timing.islandMerge` (3 s) of the one before, are
  one island: one showing says the latest and its hold starts again (a new note still being written goes on), one
  waiting takes the latest in. A new note stays a new note; a note moved to the Trash says so.

A new note sounds as the island opens on it (`assets/new.wav`), a completed to-do as its check pops in
(`assets/done.wav`); every other write is silent. Once per island: writes merged into one do not play it again, and
one that turns into a completed to-do after its check is in plays then, once
([Jot's sounds](#jots-sounds-for-ai-apps-writes-appsoundsts)).

A click on the island while a write shows opens that note in the panel (summoned as from the tray's menu); on a
rewritten note with its version history over it ([below](#a-notes-version-history-apphistoryts-appuihistoryviewtsx)),
Escape going back to the note; on a trashed note it shows the file in the Trash, selected in Finder (`Folder.showInTrash`), or the Trash itself when the
log has no path. Either way the island closes. While a write shows, the island's window, room and all, takes clicks,
as for a reminder. A reminder shares the fall, the hop and the lift-out (below); dictation keeps its own motion.

**The avatar** is Jot's mark, in Jot's colors whatever the theme: a circle of the brand's indigo (`#2B2F8F`,
design/logo/loop) with a lighter indigo highlight up and to the left (a radial gradient, `island-logo-light` into
`island-logo`), and Jot's logo on it in white (`island-logo-ink`). These three tokens are in `theme.json`'s base, the
same in light and dark, and no theme sets them. The agents' orange (`agent`) stays on the rows and the note's "By …"
tag. For every write, a new note included, the pen writes the logo as the avatar falls (`Logo`): the stroke of
`tray.svg` from its start to its end, then the dot, with the tray icon's pen
([below](#the-trays-icon-appinkts-apptrayinkts)) at its own pace. It starts as the content does (`CONTENT_IN`) and
takes 480 ms (340 for the stroke, 140 for the dot), so the dot is in about as the avatar lands. Then the logo stays
whole, through the hop. The logo is 28 points square in the
46-point circle (its strokes about 23 across), decoded at three times that so it stays sharp. Its frames are made once
for its color and kept (`inkFrames`); one is shown per display frame while the pen writes, and once the logo is whole
it does not change. With reduced motion it is whole at once.

Everything runs natively: the avatar's fall and hop are physics frames computed once in JS and played as
`Animated.keyframes`. NSH draws no blur on a view, so the glow is drawn as a blurred box would look: a turning conic
gradient seen through two nested `maskImage`s whose stops follow a blurred edge's falloff, one across and one down. The
sheen is a full-white copy of the title in a masked band that moves across while the copy in it moves back as much. The
island's window leaves room around it for the glow; it takes no clicks unless an AI app's write or a reminder shows.
With reduced motion nothing falls, grows, turns, moves or loops: the glow, the title and the check only fade (and
every wait of the island is 600 ms at most).

### Where the island is (`placement` and `Shape`)

`placement` takes the primary display; the window's top is the screen's, centered on the notch or, with none, on the
display. The island's open height (`Shape`) follows the notch, and its window's height, the glow and the reminder's
halo follow that:

- **From a notch**: closed, the island is the notch's size; open, it is `T.size.islandWidth` by `T.size.islandHeight`
  (93), the notch's black above the content.
- **With no notch** (an external display): closed, it is out of sight; open, it hangs from the menu bar's middle as tall
  as its content with 15 above and below it (76), as there is no notch to hide above it.

Either way its bottom corners are round (`T.size.islandRadius`), the glow's box reaches off the screen above it, the
halo grows down from its top, and the avatar and the bell fall 66 points from above its top.

## The island's reminder (app/ui/Island.tsx)

A to-do comes due: the island opens, as wide as for an AI app's write or a quick note (`T.size.islandWidth`), and the
bell's disc falls out of the notch as an AI app's avatar does (`useDrop`, the same frames); the label, the title and the
checkbox rise in after it, `T.timing.remind.riseStagger` apart. Once the disc lands the bell swings about a point near
its top, a pendulum dying out (16° · e^(−4.2t) · sin 7πt over `remind.swing`, sampled into keyframes), while two sound
waves pulse out beside the disc: arcs of a circle, cut out of its ring with `clipPath: inset(…)` (NSH draws no partial
strokes). While it waits, a halo (an outline of the island in the accent, behind it in the window's room) pulses out
twice as it opens and then every `remind.ring`, the checkbox breathes a ring out every `remind.breathe`, and the bell
rings again with a short wiggle. There is no countdown.

Ticking it: the checkbox ticks as in the to-do view (below; white, the check in the accent), a line strikes the title
through and it dims, the label flips to "Done" (`FlipText`), the disc hops, and every loop stops (its values settle
rather than jump). After `remind.doneHold` the content lifts out and the island closes, as for an AI app's note. A
locked note's to-do is not ticked: the label says so, nothing bursts, the loops stop, and the island closes as before.
Unticked, it closes after `remind.hold`; its loops stop with it. With reduced motion nothing falls, swings, pulses,
breathes or bursts: the content and the check only fade.

**Its sound.** The island plays nothing as it shows a reminder, nor as it is ticked there (Jot's own sounds are for
AI apps' writes: [below](#jots-sounds-for-ai-apps-writes-appsoundsts)); a reminder's sound is its notification's
(App.tsx, `remind`). Each to-do's
notification, and the one for reminders missed while the Mac slept, plays Jot's chime (`assets/reminder.wav`, as
`Notifications.show`'s `sound`) in place of the system's. So the system decides whether it sounds, as for any app's
notifications: System Settings → Notifications → Jot ("Play sound for notification"), and a Focus that silences Jot.
With notifications off in Jot's settings, the island shows a reminder without a sound. Why not a sound of the app's own
(`Sound`): it would play through a Focus and past the user's notification settings, and twice with the notification's.
Neither NSH nor `jot/native` reads whether a Focus is on; it would take `INFocusStatusCenter`, the Communication
Notifications entitlement and a permission prompt. Settings › General › Sound Effects does not touch it: that switch is
for the sounds the app plays itself.

**The permission to notify** (app/notify.ts, `askToNotify`). The system's prompt comes when a reminder needs it, at
most once a run: as the user writes a reminder time in a note (app/ui/Paper.tsx: a time phrase turned into its `⏰`, or
one picked), and, when the system was never asked, as a reminder comes due (App.tsx, `remind`), whose notifications
show once the prompt is answered. The second is for the reminders that never pass through Jot's editor: one an AI
app added through `jot-mcp` (`add_todo`, `reschedule_todo`), or one written in another editor or on another Mac; with
only the first, a user who sets every reminder through an AI app would never be asked, and the system would drop
every notification. Without the permission the island still shows the reminder.

Settings › Reminders says what the system allows, under "Desktop Notifications" while that is on (app/ui/Settings.tsx,
read again each time the settings window comes to the front, as the user may have just changed it): not allowed (not
asked yet, or denied), a hint and "Grant…", which opens the permissions window on notifications (below, "The permissions
window"); allowed, a status. Where the platform has no permission (`"unavailable"`), the row is not shown.

The chime is a glass struck lightly three times, E6, G♯6 and B6 rising 110 ms apart, each ringing about half a second;
1.1 s in all, at −9 dBFS; mono 16-bit 22.05 kHz WAV, 48 KB. All of Jot's sounds share that voice: a sine
frequency-modulated at 3.5 times its pitch (inharmonic, so it sounds like glass), the modulation dying within tens of
milliseconds, and a twin 2 Hz above whose beating makes the ring shimmer as it fades. `design/sound/build.py` makes
it, and the sounds of AI apps' writes, with Python's standard library alone. `nsh package` copies a WAV the app imports into the
bundle's `Contents/Resources`, where macOS finds a notification's sound by its file name; an OTA package cannot put it
there, so `assets/` is in the native fingerprint ([Updates](#updates-appupdatests)).

## The panel's glass (app/ui/tokens.ts, app/ui/themes.ts)

On macOS 26 and later the floating layers (the panel, the action panel, the time picker, the emoji picker) are Liquid
Glass. A theme of its own draws its surface over it (`glass-fill`, `drawsSurface`); the default theme lets the glass be
its surface. Bare, the glass takes on what is behind it: measured on a Mac, the light glass on a black backdrop comes
to a mid grey (`#8a8a8a`), and so does the dark glass on a white one (`#7b7b7b`), where the theme's words, set for a
light and a dark panel, read poorly. So the default theme lays a partly clear veil over the glass (`glass-veil`,
`materialFill`): white at 62% in light, the dark card's color at 69% in dark. Where the glass is light (or dark)
already the veil all but vanishes; on the worst backdrop every word on the panel still reads at WCAG AA (4.5:1), which
needed the colored words a shade deeper in light (lighter in dark): `agent-ink`, `selected-ink`, `selected-agent` and
`selected-late` in light, `agent-ink`, `late` and `selected-ink` in dark. app/tests/settings.test.tsx checks the worst
glass (`GLASS_WORST`, the dark one as measured under the veil, since the glass lightens what is drawn in it a little)
as well as the cards' colors. Without native glass (earlier macOS), the blur and `glass-fill` stay as they were.

## Themes per appearance (app/ui/themes.ts, app/settings.ts, app/ui/Settings.tsx)

Each theme has a light and a dark half (`themes.json` over `theme.json`), and the user picks one theme for light and
one for dark (GitHub when light, Dracula when dark). They are kept apart: `jot.theme` the light one (the one theme
earlier versions kept), `jot.theme.dark` the dark one. Without `jot.theme.dark`, the dark one is the stored
`jot.theme`, so an earlier choice carries over to both, and it is stored as `jot.theme.dark` at once, so it stays the
dark one when the light one changes; with neither stored (a new user), `jot.theme.dark` is stored as the default. A retired name is stored as its successor in either key (`RETIRED`); a name Jot
does not know (a later version's theme) shows as the default and stays stored.

`setTheme` takes the light theme's light half and the dark theme's dark half (`pairVars`; none while both are the
default), so the system's switch between light and dark changes the colors with nothing else to do. What a theme
decides beyond its colors follows the theme of the appearance shown (`shownTheme`, from `colorScheme()`, which follows
the appearance chosen or the system's): a solid surface without glass (`solidTheme`, high contrast), a tint of the
glass (`tintedGlass`), its own fill over the glass (`materialFill`) and the hairline edge (`materialEdge`). A choice
crossfades as before (`fade()`).

Settings → Appearance, after macOS's own: a group with a caption ("Color scheme") over the three appearances, each a
thumbnail of a coloured wallpaper with a small Jot panel on it, light or dark (the automatic one split across, light
to the upper left), ringed in the system's accent when chosen. Under it a group per appearance, "Light Mode" and "Dark
Mode", the one shown marked "— Active". In each, under the captions "Default" and "Built-in", the default theme's
card (unnamed: its caption names it), a hairline, then the other themes in a row that scrolls sideways card by card (a whole card at its left edge,
never a sliver) and opens on the fewest steps that show the chosen card whole. A card
draws its appearance's half of its theme whichever appearance is shown: the panel's surface (`swatch().surface`), "Aa"
in its text color, a chip of a note's paper with a to-do box in the accent's ink beside a bar of the accent, and a row
of overlapping dots of its palette (text, accent, AI apps, overdue, done, headings, secondary text, each opaque on the
surface). The chosen card is ringed in the system's accent, its name in medium weight; a card sets only its
appearance's theme.

## The panel's window (app/ui/Panel.tsx)

The panel lives in one transparent popup window, as large as the panel grows (a note open) plus room for its shadow,
so the panel changes shape inside it and the window never resizes. Around the panel the window is empty: it is
`pointerEvents: "box-none"`, and so is the view that fills it, so a press there goes to the window below, as a press
anywhere else outside the panel does, and the panel loses the focus and hides. Only the panel's views and what opens
over them (the action panel and its backdrop, the reminder time and emoji pickers) take the pointer. NSH lets a
`box-none` window's presses through on every desktop; it needs the `windows` capability's `overlay`, which `nsh.json`
grants for the island.

The first run shows the welcome (app/ui/Welcome.tsx), a window of its own: Jot's icon and line, what an AI app does
once it is connected to the notes, and two buttons. "Open Settings" closes it and opens the settings on their AI page,
where an app is connected in a press; "Later" closes it and summons the panel. The empty list's "Connect an AI App…"
opens that page afterwards.

## The list's rows (app/ui/NoteList.tsx)

A row is words alone, no icon, in two lines: a note's semibold title over its snippet, "New “…”" over its hint. A
note with an emoji shows it before its title, in the title's line ("🍕 Dinner": a space after it, only its own width; a
note without one starts with its title); a search marks the title's words, never the emoji. What tells a note apart
sits at the end of the title's line, which gives way to it: an AI app's note has a dot and the app's name in the
agents' colors (`agent`, `agent-ink`), a pinned one a pin and a locked one a padlock (both 12 points, muted, in every
list: the recent one, a search's, the sidebar), then the time (`T.type.meta`, muted, tabular figures; under a date
group's header today's and yesterday's are the clock time alone, the header naming the day, while "2 min ago" and the
dates of earlier notes stay as they are, as do a search's rows and the pinned notes', whose header names no day).
The snippet has the row's whole width under them; a note not downloaded says "Downloading…" for it. A row is
`T.size.row` (52) tall; in the sidebar beside an open note, `T.size.sidebarRow`, with the title (and pin, padlock) alone.

The selected row (macOS, `T.selection` `"fill"`) has a light accent fill (`bg-primary/12`) and its title in the
accent's ink; the snippet, the time and the AI app's name keep their colors, and a search's marks keep the
highlighter's fill, which reads clearly on it. Its words take the theme's `selected-ink`, `selected-muted`,
`selected-agent` (and on today's card `selected-late`): each is the palette's `accent-ink`, `glass-muted`, `agent-ink`
or `late`, and a palette names a deeper shade (a lighter one in dark) only where its own reads below WCAG AA (4.5:1) on
the fill over its panel (`themeVars` in app/ui/themes.ts fills in the rest; app/tests/settings.test.tsx checks every
theme). The sidebar's rows and the to-do view's do the same. The action panel and the reminder time picker, menus, keep a solid accent fill. Windows' bar and GNOME's neutral
fill are unchanged.

Today's to-dos are a card at the top (not in the sidebar, where it is a row like the others): a faint accent wash
(`bg-primary/6`) in a hairline (`glass-line`), `T.radius.card`, `T.size.cardGap` above the first note. Its semibold
title says what is left today (or what is overdue), its second line what is overdue (in `selected-late`) and what is next, in `selected-muted`. A
ring at its end fills clockwise from the top with today's done to-dos out of all of today's (a `Canvas` arc), the
number left inside; with none due today (only overdue ones) there is no ring.

The recent list (no query) has the pinned notes first, newest first among them, under their own header, Pinned
(below today's card, which stays at the very top), then falls into date groups by the day a note last changed: Today,
Yesterday, This Week (from the week's first day, `localeSettings().firstDayOfWeek`) and Earlier (`dayGroup` in
app/time.ts). A group's header (`T.size.daySection`, `T.type.meta`, semibold, muted) sits above its first note; today's
card is in no group. Headers are not rows: the arrow keys and the pointer pass over them, and the selection and its
index count the rows alone (`listItems` lays the rows and the headers out; `rows` in app/store.ts puts the pinned notes
first). A search's results rank a pinned note as any other (it keeps its pin); they and the sidebar have no groups,
though the sidebar keeps the recent list's order, pinned notes first.

## The list's motion (app/ui/NoteList.tsx)

The list holds up to 100 notes (the pinned ones, however old, and the latest others, or a search's best), shows `T.size.listRows` (six; today's card counts as
one) with the date groups' headers among them, and scrolls to the rest; fewer when the headers would make the panel
taller than with a note open, so no row shows cut (`noteListHeight`). With a note open the sidebar holds the same rows
and scrolls in its height. ↑↓ go through every row, wrapping at the ends, and keep the selected one in view (with its
group's header when it is the group's first), set at once as the to-do view's are (a held key steps faster than a
scroll animation); a hover does not scroll. A note pinned or unpinned moves, the selection with it, and is kept in view
the same way, the list's new height counted (the Pinned header comes or goes). A new search, or the list summoned
again, starts at the top.

As the list opens, its rows drop in one after another: each `T.timing.stagger` after the row above, from 9 points above
on `T.spring.drop`, fading in over `T.timing.dropFade`, a date group's header with the row under it; the rows below the
ones it shows are there at once. A note that appears later drops in the same way on its own while
the rows below make room: a note new in the folder (written by another program, synced from another Mac, or an AI
app's, which also glows) and one brought back from the trash by ⌘Z, which ends selected (`dropIn` in app/store.ts).
Rows a search brings in show at once: typing never animates the list. Pinning or unpinning a note moves its row to its
new place on `T.spring.collapse` (`morphNext`) while the others make room, and the selection follows it.

A note moved to the trash goes at once (the file, the undo stack, the footer), but its row stays for
`T.timing.trashExit` to leave: it slides 24 points left (a ticked to-do slides right), shrinks to 0.96 and fades out;
then the store takes it out of the list (`listRows` keeps it meanwhile, and its group's header with it) and the rows
below close the gap on `T.spring.collapse`, the header too when it was its group's last note. A row leaving takes no input: the selection and the keys are on the rows that stay (`rows`), so ⌃X
again trashes the next note; ⌘Z while it leaves turns the same row back and drops it in. While it leaves, the note that
would take its place at the list's end waits for it to go.

With reduced motion nothing moves or scales: rows only fade in and out where they are.

## The to-do view's motion (app/ui/TodoView.tsx, app/ui/parts.tsx)

Opening the to-do view (from today's row, or summoned on it), its headers and rows rise in one after another, as the
list's rows drop in: each `T.timing.stagger` after the item above, from 10 points below on `T.spring.rise`, fading in
over `T.timing.riseFade`. Items made later (a search, a tick, a new time) show at once.

Ticking a to-do (its checkbox or ⌘↩): `TodoCheck` is pressed in and springs back, its fill grows from the center and
the check is drawn from the left (a window sliding over it, NSH having no stroke drawing); a ring grows out of the
checkbox and ten sparks fly out of it, past the row (`Burst`, decoration only). A line strikes the text through from
its left as the text and its note dim; after a pause the row slides right while it fades, and only then does the store
fold it away (`checkTodo` waits `tickFoldAfter()`): the rows below close the gap, the group's count flips
(`FlipText`: the old number lifts out, the new one springs up from below) and a header whose group emptied folds
with it. A locked note's to-do never shows ticked. The user's tick makes no sound (Jot's sounds, below, are for AI
apps' writes).

A new due time (the picker, or ⌘K's "Remove Reminder"): the chip's label flips to the new time, and the row moves to
its new group on `T.spring.regroup`, lifted while it moves (above the other rows, on a glass of its own with a soft
shadow, which fade in as it leaves and out once it lands: `regrouping` in app/due.ts). Both groups' counts flip.

The springs and timings are `T.spring` and `T.timing` (`tick`, `flip`, `remind`; Windows and Linux take the same
responses without overshoot). With reduced motion nothing moves, scales or loops: the check and the fill fade in,
the line fades in whole, the row fades out where it is, and labels only fade.

## Jot's sounds for AI apps' writes (app/sounds.ts)

Jot's own sounds are for what AI apps do, as the island says it, never for the user's own actions: ticking a to-do in
the to-do view, the open note or the island's reminder is silent. Two of an AI app's writes sound
([the island](#the-island-and-ai-apps-writes-appuiislandtsx)):

- a new note (`create`): a bright glass tap (`assets/new.wav`) as the island opens on it, with the glow (`next`);
- a completed to-do (`complete`): a soft one (`assets/done.wav`) as its check pops in, once the avatar has landed.

Every other write (`append`, `edit`, `todo`, `reschedule`, `replace`, `trash`) is silent. Each island plays at most once
(`sound` in Island.tsx, `sounded`): writes merged into it do not play it again; one that turns from another write into
a completed to-do plays as it does if its check is already in, else when the check pops in, and never twice however it
turns after. Nothing plays where nothing calls the island: with the island off in Settings (`islandOn`), on platforms
without it, and for notes arriving from another Mac (the island follows only this Mac's activity log). A to-do a
notification's "Done" completes is silent too.

They are the app's own `Sound`s, decoded as Jot starts (`loadSounds` in `App`), so `play()` starts at once, with the
island's motion. Where nothing plays sound, the load fails and the island stays silent. `nsh.json` grants `"audio"`.

They play while Settings › General › Sound Effects is on (`soundEffectsOn`, `jot.soundEffects`, on by default) and
macOS's "Play user interface sound effects" is (`SoundEffects.systemAllows`, read at each sound). Neither touches the
reminders' chime, which is their notifications' and the system's to govern (above).

Both in the chime's glass, struck twice and short. The new note's: B6 then E7 a fourth up, 40 ms apart, dying out in
100 ms; 0.3 s in all, at −18 dBFS; 13 KB. The completed to-do's: E6 then B6 a fifth up, 60 ms apart, dying out in
120 ms; 0.35 s in all, at −16 dBFS; 15 KB. Both well under the chime; mono 16-bit 22.05 kHz WAV, made by
`design/sound/build.py` with the chime. Tests: app/tests/sounds.test.tsx (`app.audio()`).

## Opening a note from a search (app/store.ts, app/ui/Paper.tsx)

A search's row whose hit is in the note's body (neither `titleMatch` nor `pinyinMatch`: some term matched only the
body) opens, by Return, a press or the arrow keys beside an open note, with the first query term the body holds (in
the query's order, case aside) selected at its first occurrence and scrolled to the middle of the view
(`editor.setSelections`, `editor.revealPosition`); typing replaces it. A title's hit, as written or by pinyin, a note
opened without a query, a new note and a to-do's note open as before (a to-do's with the caret at the end of its
line). Tests: app/tests/search-jump.test.tsx.

## The open note's Return and ⌘↩ (app/ui/Paper.tsx)

NSH's `Editor` binds Return (a line break) and ⌘↩ (a line below) itself while it has the focus, before the app's
bindings; Jot takes them with `keymap.bind`'s `overFocused`, bound while the editor has the focus (`onFocus` /
`onBlur`). ⌘↩ opens the link to another note the caret is in ([Links between notes](#links-between-notes), not with
the caret at either end of it), else ticks or unticks the caret's to-do, and does nothing on another line (the panel's
own ⌘↩, which does the same while the note's text has no focus, is in app/ui/Panel.tsx). Return is bound only while the
caret is on a list item, a to-do or a quote line outside fenced code with nothing selected, and no link is being typed
(`[[`: Return is the suggestions' then) (`continuation` in app/markdown.ts says what it
does there), so a line break elsewhere is the editor's own; it writes the line and the next item's start as one
`editor.edit`, which one undo takes back, and falls back to the editor's `newline` command when the caret has left
such a line before the key arrives. ⇧↩ is never bound: a plain break. While an input method composes (pinyin), NSH
gives the bindings no key, so Return commits the letters.

## The open note's live preview (app/markdown.ts, app/ui/Paper.tsx)

The note's text is NSH's `Editor` on the file's Markdown, drawn as Typora draws it: the words as they render, the
syntax hidden, and the syntax back where the caret is. Nothing of the file changes: a hidden range is an
`EditorDecoration` with `label: ""` (shown in place of its text), a stand-in one with a label of its own, and a size a
decoration's `fontSize` / `fontFamily`. `lineMarks(line, touched)` (pure, app/markdown.ts) works out a line's marks and
labels from what of the line the carets and selections cover; Paper.tsx turns them into decorations. While the editor
has no focus, no caret counts: everything shows rendered.

- **Leading syntax**: a heading's `#` and its space, a quote's `>`, a list's `-` / `*` / `+`: shown, muted, while a
  caret or a selection is on the line; hidden otherwise. A bullet then stands for a muted `•`; an ordered item's `1.`
  stays, muted. A heading with no words keeps its `#`.
- **Inline syntax**: emphasis's `**` / `__` / `*` / `_` / `~~`, code's backticks, a link's `[` and `](target)` (an
  image's `![` too), a link to another note's `[[` and `]]` (and its title and `|` when it shows other words): both
  marks of a span show while a caret or a selection is in it or at either end; hidden otherwise. Its words: bold,
  italic, struck through, in the link colour (an image shows its alt words, its picture under its line; a link to a
  note no one has made yet is muted and underlined), code in the code font on a faint fill.
- **Headings**: levels 1 to 3 at 1.5, 1.3 and 1.15 times the body (`T.type.headings`), bold, in the heading colour;
  4 to 6 bold at the body's size. The row grows with its text (NSH grows the line height in proportion).
- **To-dos**: `- [ ]` (dash to bracket) is a drawn box, `- [x]` a filled one with a tick (`labelStyle`); its text
  shows only while a caret or a selection touches it (the caret before the words is past the space, so typing a to-do
  keeps its box). A press on the box lands at its front or its end: either ticks it, as ⌘↩ does, and the caret goes
  before the words. The reminder (⏰) and the done stamp (✅) are drawn as before.
- **Fenced code**: the block's rows tinted (`lineClass`), its text in the code font (`ui-monospace`, NSH's name for
  the system's monospaced font, at `T.type.code`), coloured by the built-in highlighter. Its fences show while a caret
  or a selection is in the block; otherwise the opening fence is its language's name (small, muted) or nothing, and
  the closing one nothing.
- **Quotes**: the row tinted (`lineClass`). A rule (`---`) stays as written, muted: the editor draws no line across.
- **Tables** (GFM's: a header row, a delimiter row of as many cells, `| --- | :---: | ---: |`, then rows up to a
  blank line or a line with no pipe, in the same quote; the pipes at either end may be left out; none in fenced code:
  `tableBlocks`): while no caret or selection touches any of its rows, each cell (its words with the pipe before it,
  the first from the line's start) is a label of its words in a box of its column's width (`labelStyle`'s `width`),
  the pipe ending a row hidden and the delimiter row a faint rule as wide as the table (`tableMarks`). A cell's words
  are plain text: its inline Markdown's marks dropped, `\|` a pipe, `<br>` a space (`cellText`); the header's bold;
  each column set left, centered or right as its delimiter cell says (`:---`, `:---:`, `---:`). A column is as wide
  as its widest words, 20 points (1.25 em) apart: the editor cannot measure text, so `textWidth` reckons it, a CJK
  character an em, Latin by its letters in San Francisco's widths, bold 6% wider, an emoji 1.25 em. A table wider
  than the paper's text (`TABLE_ROOM`: the panel with a note open, less the sidebar, the insets and margins) keeps its
  narrow columns and shares the rest among the wide ones, whose words end in an ellipsis; one whose columns would be
  narrower than three ems shows as written, its pipes muted. A row with fewer cells leaves the rest empty, one with
  more has columns of its own. Touched anywhere, the whole table shows as written, every row's syntax muted, as a
  fenced block's fences do, so its columns do not move while it is edited.

- **Images** (`![words](path)` to an image file of the notes folder, `imageLinks`): each shows under the line that
  links it, in a block of the editor's (NSH's `Editor` `blocks` / `renderBlock`: room between two lines holding the
  app's content, which is no text: the caret moves past it, selections and copies leave it out). Several on one line
  stack under it in their order. A block's height is given with it (the editor measures nothing), so it comes from
  the image's size as the store reads it from the file's header (`Notes.image`: a `data:` URL, the app reads no file
  itself, and its width and height, a turned photo's sides swapped): as wide as its pixels but no wider than the
  text, and no taller than 320 points, its shape kept (`pictureSize`; one whose size the file does not say, as wide
  as the text at 4:3), the paper's inset above and below, the action's corners. A block's `id` is the image's target
  and how many links to it come before (`attachments/a.png#0`), not its line, so typing above it or on its line
  keeps its content; a block whose line moves is rendered again (NSH renders a block again whenever the app changes
  it), its image served from NSH's cache of decoded images. Only the blocks in view are made. A press on one puts the
  caret at the end of its line, where its Markdown shows. In the text, off the caret, the whole link is a faint chip
  of its words, or of its file's name (`Trip 2026-11-28 09.15.03.png`); with the caret in it or at either end, its
  Markdown as written, its words in the link colour. One not on this Mac yet, or missing, is a box of its name, 40
  points tall, until it is here (looked for again as the folder changes). A remote image (`https:`) is not fetched:
  its words in the link colour, as a link's, and no block; so is one in code.

Selected text is inked by more decorations over the selection (`SELECTED`); they carry a class alone, so labels and
sizes stay as they are, and a line a selection covers shows its syntax anyway. Labelled ranges never overlap (NSH
shows the first of two that do), which `lineMarks` keeps. Dictation's interim words and the time phrase chip are
drawn as before.

## Links between notes

`[[Title]]` (or `[[Title|words]]`) in a note links the note of that title, as in Notational Velocity, nvALT and
Obsidian; what is a link and which note it names is jot-store's ([storage.md](storage.md#links-between-notes-storesrclinksrs)),
and `noteLinks` in app/markdown.ts reads the same. In the open note:

- **Drawn** in the live preview (above): the title, or the words after `|`, in the link colour, the brackets hidden;
  one whose title no note has (`linkKey`, the title as the folder compares titles: in any case, `/` `\` `:` as `-`) is
  muted and underlined. Holding ⌘ over a link underlines its words with a pointing hand (the editor's definition link:
  `onDefinitionRequest`, trigger `hover`, answered with `presentDefinitionLink`).
- **Followed** with a ⌘-click on it (`onTextPress` with `modifiers.platform`; a plain click only places the caret, as
  on a Markdown link), ⌘↩ with the caret in it, or "Open Link" in ⌘K (shown while the caret is in one: `caretLink`).
  `openLink` in app/store.ts saves the open note, then opens the note the link names, the list narrowed to it when it
  does not show it; a note no one has made yet is made, empty, with the link's title, then opened.
- **Typed**: `[[` asks the editor for completions (NSH's `Editor` `completion`, `[[` its trigger), and so does every
  word typed after it until a `]`, `[` or `|`: the answer (`complete` in Paper.tsx) is the titles holding every word
  typed since the `[[` (`linkTitles`: the store's search, its title matches only, the latest first; all notes, the
  latest first, right after `[[`), but the open note's own and titles no link can hold, at most 50. It is `incomplete`,
  so each word typed asks again; a space closes the editor's list and the next letter opens it, narrowed by all the
  words. ↑↓ choose, Return or Tab puts the title in place of what was typed after `[[`, with `]]` (unless one follows
  already), Escape closes it, and so does a click elsewhere. The list is the editor's own, under the caret. Anywhere
  else (no `[[` before the caret, fenced code, a code span) the answer is empty and nothing shows; no inline
  completion is ever given.
- **Renamed**: renaming a note (⌘R, a press on its title) calls `Notes.renameLinks` after `rename`
  ([storage.md](storage.md#links-between-notes-storesrclinksrs)): every note's `[[Old]]` and `[[Old|…]]` take the new title, but
  in locked notes. The footer says "Updated 2 links to “New”", or "2 links in locked notes kept the old title"; with a
  note open (no footer then) the open note's foot says it (`paperMessage`), the open note following its new name first.

Backlinks (which notes link this one) are not shown.

## Pasting and dropping images into the open note (app/ui/Paper.tsx)

- **⌘V** is Jot's while the note's text has the focus (`keymap`, `overFocused`, as ⌘↩ is). It asks the clipboard
  whether it holds an image (`Clipboard.hasImage`: its kinds only, no paste); with none, the editor pastes as ever
  (`run("paste")`). With one: files copied in Finder (`Clipboard.readFiles`, which also carry their icons as images)
  that are images are copied in (`Notes.attachFile`), other files pasted as the editor does (their names); else the
  image itself (`Clipboard.readImage`, PNG for a screenshot) is saved (`Notes.saveImage`).
- **A drop** of files on the paper (`onFileDrop`): the images among them are copied in; other files are left alone.
- Each saved image's link, `![](attachments/…)`, goes in at the caret, over the selection, one per line, as one edit
  undo takes back; the caret goes after it (on its line, so its Markdown shows) and the note saves as after typing.
  Undo leaves the file in `attachments/` (docs/storage.md). The store names and writes the file
  ([storage.md](storage.md#images-in-notes-storesrcattachmentrs)).
- A locked note takes no image: the store refuses it (`ERR_JOT_LOCKED`) and the note's foot says to unlock it first
  (`lock.image`; another failure says why, `paper.image_failed`), as the footer is not there with a note open. Its
  text cannot have the focus, so a paste never gets that far; a drop does.

## A note's emoji (app/ui/Emoji.tsx, app/ui/Paper.tsx)

The emoji is the note's frontmatter's `icon` ([storage.md](storage.md#a-notes-emoji-storesrciconrs)), so it travels with
the note and never moves it in the list. It is chosen in NSH's `EmojiPicker` (`nsh/base`), inside Jot's window and in
the theme's colors. From the list it takes the list's place in the panel, as the action panel does (`EmojiPane`, the
note's title at its head; the panel takes its height); beside an open note it is a glass card like the action panel's
(`EmojiPopover`, an `Overlay` placed by the panel as the reminder time picker is) under the note's row in the sidebar,
or under the open note's title and date, at the title's left edge. Its search field has the keys: typing searches (the
emoji's English names: NSH's data has no others unless the app gives them), the arrows move the highlight, Return or a
press makes the emoji the note's (`pickEmoji` in app/store.ts, then `Notes.setIcon`) and closes it. Escape clears the
search, then closes it, as a press outside it does; the focus goes back to the search field, or to the open note's text.
The emoji the folder's notes have come first ("Used in Your Notes", `usedIcons`: no list of its own to keep); a note
with one has "Remove Emoji", at the pane's head beside the title, at the card's foot. Emoji newer than 15.1 are left out
(`emojiVersion`): macOS 14.4's font draws no later ones. While it shows, the list's keys and the actions wait
(`editingInPlace`); hiding the panel, summoning it again, or opening or closing a note closes it, so nothing is left
waiting.

The picker is a feature of NSH's runtime (`emoji-picker`), which `nsh package` keeps for an app whose TSX imports it.
The app's crate turns it on too (`nsh-base` in `Cargo.toml`): the headless runner `nsh test` builds has it off, and
in the native fingerprint ([Updates](#updates-appupdatests)) it keeps a package that uses the picker from an app built
without it.

- **The open note's header**: the emoji before the title, at the title's size; a press on it opens the picker. In the
  paper's top margin, above the title, a faint button ("Add Emoji", or "Remove Emoji" when it has one), clear under
  the pointer. A locked note or one not downloaded shows its emoji and no button.
- **The actions** (⌘K, a right click): "Set Emoji…" opens the picker in the list's place (under the title for the
  open note, under its row in the sidebar for another), "Remove Emoji" shows for a note with one. A locked note has
  neither.

## Row actions (app/actions.ts)

One list of actions per row kind drives the action panel (⌘K / Ctrl+K, and a right click on a row:
`app/ui/ActionPanel.tsx`), the footer's primary action (what Return does) and the actions' own keys, which work with the
panel closed. A note: open ↩, create the query ⌘↩ (in a search that has a "New" row: what that row does, run by the
panel's own ⌘↩, `createFromQuery`), show in Finder ⇧⌘F, rename ⌘R (in place: in its row, or in the open note's title for the open note, which a press on the title edits too; Return or leaving the field renames, Escape keeps the old title, and the note's text has the keys again), copy title ⇧⌘C, copy text ⇧⌘A,
set / remove its emoji (no key; [above](#a-notes-emoji-appuiemojitsx-appuipapertsx)), its version history (no key;
[below](#a-notes-version-history-apphistoryts-appuihistoryviewtsx)), pin / unpin ⇧⌘P (`pinned: true`
in its frontmatter, [storage.md](storage.md#pinned-notes-storesrcpinrs); the footer says "Pinned “…”" for a moment),
lock / unlock (no key), move to trash ⌃X (Windows / Linux Ctrl+D; keys in `app/ui/tokens.ts`). A locked note has
"Unlock" for "Lock" and no rename, emoji, pin / unpin (a note pinned before it was locked stays pinned) or reminder time; ⌃X on it says to unlock it first (`ERR_JOT_LOCKED`). "New" row:
create (its second line names no key: "A new, empty note"; its ⌘↩ keycap shows while another row is selected, and
selected itself, the footer's "Create ↩" says it) and add to the inbox ⌥↩ (the footer shows it beside "Create ↩"; a
note's actions in a search list it too: [Jotting without a note](#jotting-without-a-note-appquicknotets-srccapturers)); today's row: show to-dos; a to-do: open its note, tick ⌘↩, its
reminder time ⇧⌘D (and "Remove Reminder" when it has one); in the open note, the caret's to-do's reminder time ⇧⌘D,
and "Open Link" ⌘↩ with the caret in a link to another note ([Links between notes](#links-between-notes)).
The action panel sits on the footer at the panel's right and grows up; over a short list it rises into the search
field, and the field's microphone steps aside while it is open (its top edge would cut across it).
⌘↩ with the action panel open closes it first, then does what it does with the panel closed. Nothing but a note can be
trashed. Moving to the trash slides the row out to the left before the rows below close the gap ([The list's
motion](#the-lists-motion-appuinotelisttsx)) and turns the footer into "Moved to the Trash" with Undo for
5 s (`T.timing.undoFor`); while it shows, ⌘Z takes the trashed notes back one at a time, the last first (an undo stack);
then ⌘Z is the search field's again. The footer offers one undo at a time: moving a note to the Trash ends the undo
of a filing (⌥↩), and a filing ends the Trash's. With the note's text focused, Ctrl+D stays the editor's (select the next
occurrence); macOS's ⌃X is no text key.

The footer (app/ui/Panel.tsx) is Raycast's: no rule above it, a round settings button on the left (a notice or
"Copied" beside it while one shows, else a downloaded update's "Update ready · Restart":
[Updates](#updates-appupdatests)) and on the right a capsule of the primary action and "Actions ⌘K", each a button
that does what its keys do.

## A note's version history (app/history.ts, app/ui/HistoryView.tsx)

"Version History…" (⌘K on a note, a right click on its row, ⌘K in the open note; no key of its own) shows the note's
earlier versions ([storage.md](storage.md#a-notes-version-history-storesrchistoryrs)) in the panel, which grows to a
note's width: on the left the versions, newest first, each with when its text is from (`versionTime`: "Today 14:30",
"Yesterday 09:05", the weekday within the week, then the date) and a line of what differs from the note now
(`versionHint`: the first line the version has that the note no longer has, else "3 lines fewer than now", "Same as
now" or "Only the spacing differs"); on the right, on the paper, the selected version's text, read-only, as written
(no live preview), and "Restore This Version" with its ↩. ↑↓ (and a press) select, Return restores, Escape goes back
where it opened: the list, or the open note. ⌘K, the actions' keys and ⌘↩ wait while it shows; typing in the field
goes back to the list, as over an open note. With no versions yet it says so ("No earlier versions yet").

The open note stays under the history, hidden (`display: none`), so it keeps its text, its caret and its undo. Restoring
puts the version's body back as the note's text, its frontmatter kept: in the open note the editor's pending edits are
saved, its text now is kept in its history (`saveVersion`), and the whole text is replaced as one `editor.edit`, saved at
once, which one ⌘Z takes back once the history has closed and the keys are the note's again; the caret goes to its end
(a selection the edit carried would grow over all of the new text and show all of its Markdown as written);
elsewhere it is `restoreVersion`, which keeps the text now first. The footer then says "Restored the version from
Today 14:30". A locked note's history can be read; its Restore is disabled, saying "Unlock the note to restore". A click on the
island's "Rewrote" opens the note with its history over it. The app gives `Notes.keepHistory` the history folder as
it opens a notes folder (`VersionHistory.path()`); the tests' stand-in gives none, and app/tests/history.test.tsx a
folder of its own.

## Jotting without a note (app/quicknote.ts, src/capture.rs)

Three ways put something in the notes without opening one; `app/quicknote.ts` decides where it goes, so they file
alike.

- **A quick note** (the double press of ⌥ held, in any app, while dictation is on): what is said goes, when it ends, to `fileQuickNote`. With a time phrase (`When.parse`), it is a to-do with that reminder in
  the to-do note (`Notes.addTodo`; the phrase and a lead-in such as "remind me to" taken out); else a line of the inbox
  note (`voice.inbox`: "Inbox", 收件箱), `- HH:mm text`, after a blank line (`Notes.append`, which makes the note the
  first time). The island says where.
- **⌥↩ in the panel's field** (`T.keys.file`; `fileQuery` in app/store.ts): what is typed is filed as a quick note is,
  the field is cleared and the panel stays, ready for the next. The footer says where ("Added to Inbox", "Added a
  to-do · tomorrow 09:00") with Undo for `T.timing.undoFor`, as after a note went to the Trash: Undo (or ⌘Z) takes out
  exactly the lines it wrote (`Notes.removeLines`, which refuses lines changed since: the footer says it could not
  undo), and the note too when the filing made it and it is empty again, and puts what was typed back in an empty
  field. Only for a query: with nothing typed, or the to-do view's word, ⌥↩ does nothing; in the note's text, a
  title being renamed, the reminder time picker and while dictating, the key is theirs. A locked inbox (or to-do note)
  files nothing and the footer says so. The "New" row shows "Add to Inbox ⌥↩" in the footer beside "Create ↩", and the
  action panel of a search lists it ([Row actions](#row-actions-appactionsts)).
- **The capture shortcut** (Settings › Summon & Shortcuts › Capture Selection; off until recorded): from any app, the
  text selected there goes to the inbox, never read for a time, as the inbox's lines start, with where it came from,
  each of its lines quoted under it (`Capture.entry`; the user's line breaks kept, trailing spaces and extra blank lines
  dropped):

  ```markdown
  - 14:30 from Safari
    > The selected text,
    > line by line.
  ```

  The quote keeps the entry one item of the inbox's list and the text out of Jot's reading: a `- [ ]` in it is no
  to-do. The island confirms it as it confirms a quick note ("From Safari · Saved to Inbox", the first line, the check;
  a quote for the microphone), or says "Nothing selected", that Jot needs Accessibility access (asked for at once), or
  that the note is locked. `Capture.selection` reads the selection on macOS through the Accessibility API: the
  system-wide element's `AXFocusedUIElement`, then its `AXSelectedText`, waiting on the app 0.5 s at most. When that
  gives nothing (many web views and Electron apps say nothing), it posts ⌘C (a private event source, so the user's
  held keys do not mix in) and waits up to 600 ms for the pasteboard to change; the text copied is read and the
  pasteboard gets back every item and type it had. Nothing changed: nothing selected. Both need the Accessibility
  permission the double press of ⌥ needs. Elsewhere `selection` is `null`.

  The shortcut is any key with ⌃, ⌥ or ⌘ (Shift alone would take a letter from typing), recorded in place
  (`ShortcutField` in app/ui/controls.tsx): pressed, it waits ("Type Shortcut") and takes the next such key by its
  physical key (`keystrokeOf`, so ⌥C is `alt+c`, not "ç"); Escape stops waiting, Delete turns it off; the fallback
  shortcut is refused. It is kept as `jot.capture.shortcut` (`keymap`'s form) and registered with `GlobalShortcut`
  (App.tsx, `watchCaptureShortcut`); while the recorder waits it is given back, so its own keys reach the recorder.
  Another app holding it: the row says so ("Another app uses this shortcut").

## The tray's icon (app/ink.ts, app/trayink.ts)

Settings › General › Menu Bar › "Show in Menu Bar" (`menuBarIconOn`, `jot.menuBarIcon`, on by default) takes the icon
out (`Tray.set(null)`) and puts it back at once. Without it the summon keys still show the panel, ⌘, in it opens the
settings, and opening Jot again (Launchpad, Spotlight, the Finder: `Application.on("reopen")`) opens them too, whether
the icon shows or not.

A click on the tray's icon summons or hides Jot, and the icon writes itself again: the stroke of `app/ui/tray.svg` is
drawn from its start to its end at a pen's pace (420 ms, slow in and out), then the dot lands, a touch too big, and
settles (160 ms). Each frame is that SVG as a `data:` URL with the stroke dashed up to where the pen is, so it stays a
template the menu bar paints in its text color; at rest the icon is `tray.svg` itself. A click while it writes starts it
again; with reduced motion the icon does not move. The pen is app/ink.ts (`inkFrame`, `inkFrames`, `playInk`), which
the island's avatar also writes with ([above](#the-island-and-ai-apps-writes-appuiislandtsx)): the frames are made once
for each color, size and pace, and played at one per display frame. `inkFrame` copies the SVG's markup, so a change to
`tray.svg` changes it too (and the stroke's length, `LENGTH`, when the path changes).

## Updates (app/updates.ts)

A packaged Jot updates itself from the GitHub releases (`nsh/updater`, `nsh.json`'s `"updater"`: `github`, the key
that signs the manifest, the roots that certify the packages' release keys). It checks once it has started, then
whenever a check is due while it runs: an hour after the last one started (`CHECK_EVERY`), or 15 minutes after a
failed one (`RETRY_AFTER`). It looks whether one is due every 5 minutes (`TICK`) rather than waiting out the hour on a
timer, as timers do not run while the Mac sleeps: after a night asleep the check comes within minutes of waking.
Showing the panel, however it was summoned, also checks when the last check is older than 15 minutes
(`CHECK_ON_SHOW`), so a release is usually downloaded by the next time the user opens Jot. "Check for Updates" in
About checks at once, whenever the last one was. Each check goes in this order:

1. **A package of the code** (`checkForPackage`, an OTA update of the TSX, the theme and the translations): taken only
   when it was published for this app's native code, its version's build metadata `+native.<fingerprint>` naming the
   fingerprint built into the app (`NativeBuild.fingerprint()`). It downloads (`downloadPackage`) and runs from Jot's
   next start, or at once on a restart (`restartToPackage`).
2. **Else the whole app** (`checkForUpdate`): it downloads (`downloadUpdate`, a patch from the version before when the
   release has one) and is staged to replace Jot when it quits (`installOnQuit`); a restart installs it at once
   (`installAndRestart`). An update whose `shell` is true is skipped: the running package is already that release's
   code, so it was published for this native code and the app would bring nothing new. One that this copy cannot
   install (it sits where the user cannot write) is offered as a download page in About.

What waits is offered quietly, never in a dialog: "Update ready · Restart" in the panel's footer (when no notice or
"Copied" shows), "Restart to Update to <version>" in the tray's menu, and a Restart button in Settings → About, which
also shows the version that runs (a package's, else the app's: `runningPackage()`, `shellInfo()`), where the updates
stand and "Check for Updates". A check finding what already waits does not download it again. A failed check or
download is logged (`console.warn`, the unified log) and shown only in About's caption; the next check tries again. A
development run (`nsh run`: `shellInfo().version` is null) checks nothing.

**Why the fingerprint.** NSH offers a package to any app whose build is lower and whose runtime is new enough
(`minRuntime`); it knows nothing of Jot's own Rust. A release that changed `jot/native`, jot-store or jot-mcp would
otherwise send its TSX to apps with the old Rust, and jot-mcp, which is not in a package, would never update. The
fingerprint (`scripts/native-fingerprint.sh`) is a SHA-256, cut to 16 hex digits, of what a package cannot carry: the
Rust (`src/`, `store/`, `mcp/`, `build.rs`, `Cargo.toml`, `Cargo.lock`, which also pins the NSH runtime), `nsh.lock`,
`nsh.json` without `version` and `build`, `assets/` (the icon, the reminders' chime, which the bundle carries for
notifications, and the sounds of AI apps' writes) and the packaging scripts. `scripts/package-macos.sh` builds the
app with it (`JOT_NATIVE_FINGERPRINT`, read by `option_env!`; a build without it says "dev" and takes no package), and
the release publishes the package as `<version>+native.<fingerprint>`. The app compares the two itself, so a copy any
number of releases behind takes a package only when no release since its own changed native code, and the whole app
otherwise.

`build` in `nsh.json` is one counter for apps and packages: an app runs a package only of a higher build, and an app
update of a higher build drops a package of a lower one. How a release is made:
[CONTRIBUTING.md](../CONTRIBUTING.md#releasing).

## Importing from Apple Notes (app/importing.ts, src/apple_notes.rs)

Settings › General › Import: the "Apple Notes" row (shown where `AppleNotes.available()`, macOS) and its "Import…"
button, the only thing in Jot that reaches Notes: nothing at launch or in use sends Notes an Apple Event, so the
system's "“Jot” wants access to control “Notes”" prompt shows only when the user presses it (the first time; its text
is nsh.json's `NSAppleEventsUsageDescription`). While it runs the button says "Importing…" and is disabled, and so
are the notes folder's "Change…" and "Move to iCloud Drive" (the import writes into the folder open when it started;
the other way round, no import while the notes move). Meanwhile the footnote says how far it is (`progressText`, from
the `onProgress` callback `AppleNotes.import` takes): "Reading Notes…" until Notes says how many folders there are
(the system's prompt may come first), then "Reading Notes… 5/15" (folders whose notes' text is read), then
"Writing… 12/53" (notes written or left out). Then the footnote says what it did ("Imported 132 notes · 5 already imported · 3 locked notes skipped"), or why it failed; refused
(`ERR_JOT_NOT_AUTHORIZED`), it says where to allow it and a button opens System Settings › Privacy & Security ›
Automation; too slow (`ERR_JOT_TIMED_OUT`), that Notes did not answer within 10 minutes. Before an import, the
footnote says that importing again skips the notes imported before but brings back one deleted in Jot.

- **Reading** (`platform::read_apple_notes`, macOS): `/usr/bin/osascript -l JavaScript` runs
  `src/platform/apple-notes.js`, which prints every folder of every account (nested ones with their path) and its
  notes as JSON. Each request to Notes is an Apple Event, and one can take seconds on a busy Mac, so their number
  does not grow with the folders more than it must: nine requests for whole collections read every account (ids,
  names), every folder, nested ones included (ids, names, containers) and every note (ids, names, dates, locks), and
  the script builds the tree from the folders' containers (a folder's is its parent folder, or its account for a
  top-level one). A note's container cannot be read that way (Notes answers null for each), so each folder is asked
  for its notes' ids, which places them. Then the text, folder by folder: one request a folder (its bodies, in the
  order of the ids just read), or one a note in a folder with a locked note (asking a folder with one for all its
  bodies fails), or when that failed; none for a locked note or Recently Deleted. For 15 folders and 54 notes:
  about 35 requests, about a second on an idle Mac, where reading folder by folder and walking the tree took about
  170. A note no folder lists is kept, in a folder with no path (imported without `folder`); a folder whose parent it did not
  list is a top-level one. Recently Deleted is a top-level folder of that name (Notes' scripting has no other mark of
  it, `sdef` gives a folder a name, an id, `shared` and its container only), and a folder in it is deleted too. The
  names are generated from macOS's own Notes (`NotesShared.framework`'s `Localizable.loctable`, every language; the
  script says how to regenerate),
  plus a few earlier names an older macOS may give, so a user's own top-level folder named as Recently Deleted in some language ("Eliminate", "Apagadas") is left out
  too. Images' data (`src="data:…"`) is cut from the HTML there. The JSON it prints is ASCII alone (every other
  character `\uXXXX`, lone surrogates U+FFFD first), so it reads the same whatever encoding `osascript` writes in.
  Reading may take 10 minutes at most (`apple_notes::READ_LIMIT`, the system's prompt included): past that
  `osascript` is killed and it is `ReadError::TimedOut`. Apple Events' -1743 / -1744 is `ReadError::NotAuthorized`.
  **Progress**: the script writes `progress <done> <total>` to stderr (JXA's `console.log` writes there; stdout is
  only the JSON) before the first folder's text and after each; `apple_notes::output_within` reads stderr line by
  line as it comes, hands those lines on and keeps the rest for the error. `AppleNotes.import` works on a blocking
  thread and sends its steps (progress, then the result) over a channel to its task on the engine thread, which
  posts each progress to the callback (`Callback::post`) before it settles; writing reports each note done
  (`Store::import_with_progress`).
  A note Notes gives no id or no text for is among `failed`, with why. `osascript` is a process of Jot's, so the system asks for Jot (from a
  terminal's `nsh run`, for the terminal). The packaged app is signed with `com.apple.security.automation.apple-events`
  (nsh.json `macos.entitlements`), which the hardened runtime needs to send Apple Events.
- **Converting** (`apple_notes::html`, the same on every platform; html5ever, which NSH's rich editor builds
  already): a `<div>` is a line and `<div><br></div>` a blank one, as Notes writes them; the spaces, tabs and
  non-breaking spaces a line's text starts with stay (indenting by hand; the source's line breaks between tags are not
  indent, and a heading or a list item takes none); `<h1>`–`<h3>` are `#`–`###`; bold, italic and struck words `**`,
  `*`, `~~`, runs of one style side by side one run (`**ab**`, not `**a****b**`; underline has no Markdown and goes);
  lists, nested inside an item or beside the items, indented under their parent's words; links `[words](url)` (just
  the address when the words are it; Notes' data detectors keep the words); a line all monospaced (`<tt>`, `<pre>`, a
  Menlo or Courier font) is code, a run of them one fenced block, other monospaced words inline code; block quotes
  `>`; tables (Notes puts them in an `<object>`) Markdown tables, the first row the header, a cell on one line (its
  lines joined by spaces, `|` escaped); an image `[image not imported]`, any other attachment (an `<object>` without a
  table too) `[attachment not imported]`. A heading inside a list item is the item's words, no `#`s (they would end
  the list). HTML nested more than 200 deep (blocks or inline elements; never Notes' own) is the text under that
  depth on one line, so the walk cannot overflow the stack. Checklists come as plain list items: the HTML does not say which were
  ticked. The title goes when it starts the note (Notes repeats it there; in Jot the file's name is the title),
  whitespace aside: the first line, or the whole first `<div>` when its headings and plain lines say it together (Notes
  may split a title over several headings).
- **Writing**: `Store::import_with_progress` ([storage.md](storage.md#importing-storesrcimportrs)): newest first, so of two notes
  with one title the newer keeps it.

To check against a real Notes (it asks the terminal to control Notes, and only reads):
`osascript -l JavaScript src/platform/apple-notes.js > /tmp/apple-notes.json`, then import that into a folder of its
own: `JOT_APPLE_NOTES_JSON=/tmp/apple-notes.json JOT_IMPORT_DIR=/tmp/jot-import cargo test -p nsh-app-jot
apple_notes_from_a_capture -- --ignored --nocapture`. Without Notes, `node scripts/apple-notes-fake.mjs` runs the
script against an invented Notes and counts its requests; `cargo test -p nsh-app-jot apple_notes_script_under_node --
--ignored` reads what it gives (not in CI: it needs Node).

## Packaging (scripts/package-macos.sh)

NSH's `nsh package` bundles its runner and the app's assets only, so the script builds `jot-mcp` (in cargo's
`target_directory` from `cargo metadata`; lipo'd for `--arch universal`), removes `<out>/<name>.app` (`--name`, else
nsh.json's), runs `nsh package --target macos` with its options (paths taken from the caller's folder; no ENTRY: it
packages this checkout; `--arch` is `arm64`, `x86_64` or `universal`), copies `jot-mcp` to
`<name>.app/Contents/MacOS/jot-mcp`, signs it, signs the bundle again keeping its entitlements (nsh.json
`macos.entitlements`, which `nsh package` signed in: Apple Events, for the import from Apple Notes), and verifies
(`codesign --verify --deep --strict`). With `"updater"` in nsh.json, nsh also wrote the update archives
(`<name>-<version>-macos-<aarch64|x86_64>.tar.gz`) before `jot-mcp` was in, so the script archives the signed bundle
again under those names (`tar` with `COPYFILE_DISABLE`, as nsh does). It builds the app's Rust with the native
fingerprint ([Updates](#updates-appupdatests)): `JOT_NATIVE_FINGERPRINT`, or `scripts/native-fingerprint.sh` when it
is not set. `NSH` picks the CLI, which must be the NSH `Cargo.toml`'s `nsh-core` names (a commit of NSH's repository,
`rev`, which a nightly CLI's `--version` names; or a crates.io release; it warns otherwise), `SIGN_IDENTITY` the
identity: ad hoc by default; any other signs both with `--timestamp --options runtime`, as notarization asks.
