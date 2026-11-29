// Jot's state: the notes folder, the panel's stage (hidden, the capsule, the
// list, a note open), the query and the selection, and what the user does
// with them. Components read these signals; only the functions below write
// them, so every change goes through one place.
import { batch, computed, platform, signal, Storage, untracked } from "nsh";
import { t } from "nsh/i18n";
import { ActivityLog, Folder, Notes, Reminders, Summon, VersionHistory, type AgentActivity, type DueEvent, type ICloudDrive, type MovedNotes, type Note, type NoteMeta, type Todo, type TrashedNote } from "jot/native";
import { morphNext } from "./ui/motion";
import { T } from "./ui/tokens";
import { syncClients } from "./connections";
import { tn, todoKeyword, todoKeywords } from "./i18n";
import { linkable } from "./markdown";
import { groupOf, parseDue, todaySummary, type TodoGroup } from "./time";
import { fileQuickNote, type FiledLines } from "./quicknote";
import { whenOptions } from "./settings";

/** Where the panel is: hidden, the summoned capsule, the list, or a note open beside the list. */
export type Stage = "hidden" | "capsule" | "list" | "editor";

/** A row of the list. */
export type Row =
  | { kind: "summary" }
  | { kind: "note"; meta: NoteMeta; snippet: string; terms: string[]; bodyHit: boolean }
  | { kind: "create"; title: string };

/** A note row's way to open: a search's hit in its body opens with the first query term there selected. */
const openingOf = (row: Extract<Row, { kind: "note" }>) => (row.bodyHit ? { find: row.terms } : {});

/** A row as the list shows it: `index` is its place in `rows` (what the keys and the selection count); a row `leaving`
 * (a note just moved to the trash, playing its exit) has none and takes no input. */
export type ListRow = { row: Row; index: number; leaving: boolean };

/** An item of the to-do view: a group's header, or a to-do. */
export type TodoItem =
  | { kind: "header"; group: TodoGroup; count: number }
  | { kind: "todo"; todo: Todo; group: TodoGroup; key: string; index: number };

/** How many notes the list holds, recent or found; it shows `T.size.listRows` of them and scrolls to the rest. */
const LIMIT = 100;

/** Storage keys: the notes folder (the user may move it), and whether Jot was shown once. */
const DIR_KEY = "jot.dir";
const WELCOMED_KEY = "jot.welcomed";

/** The notes folder, once it is open. */
export const notes = signal<Notes | null>(null);
/** The folder's absolute path, and as people read it (`~/Documents/Jot`): the footer and the settings show it. */
export const folderPath = signal<string | null>(null);
export const folderShown = signal<string>(T.folder.shown);
/** Why the folder could not be opened. */
export const folderError = signal<string | null>(null);
/** Bumped whenever the folder changes (on disk, or by Jot): what reads the notes reads it. */
export const revision = signal(0);
/** The time, a tick a minute: relative times and due groups follow it. */
export const now = signal(Date.now());

/** Whether the double press works (macOS asks for the Accessibility permission); without it the fallback shortcut summons Jot. */
export const trusted = signal(Summon.isTrusted());

export const stage = signal<Stage>("hidden");
export const query = signal("");
export const selected = signal(0);
/** The note open in the editor; `token` changes on each opening (the editor reloads), `line` is where its caret goes,
 * `find` the query terms whose first one in the body gets selected (a search's hit in the body). */
export const opened = signal<{ title: string; line: number | null; find: string[] | null; focus: boolean; token: number } | null>(null);
/** A row that just arrived from an AI app (a new note whose `source` is an app's, from this Mac or synced from another): it drops in once. */
export const arriving = signal<string | null>(null);
/** A short message in the footer (a title the folder cannot take). */
export const notice = signal<string | null>(null);
/** Asks the panel to focus the search field or the editor (a new object each time). */
export const focusRequest = signal<{ target: "field" | "editor" }>({ target: "field" }, { equals: false });
/** Notes that just appeared in the folder or came back from the trash: their rows drop in once (`turn` changes each time). */
export const dropIn = signal<{ titles: ReadonlySet<string>; turn: number }>({ titles: new Set(), turn: 0 });
/** True for the rest of the turn that set `dropIn`: rows made for it drop in, rows a search brings in later do not. */
let dropTurn = false;
export const dropping = () => dropTurn;
/** Drops in the rows of `titles` (those the list shows now). */
function startDrop(titles: readonly string[]) {
  dropIn.update((d) => ({ titles: new Set(titles), turn: d.turn + 1 }));
  dropTurn = true;
  setTimeout(() => {
    dropTurn = false;
  }, 0);
}
/** Bumped as the list opens: rows made then drop in one after another. */
export const listEntrance = signal(0);
/** True for the rest of the turn that started the list's entrance: rows made for it drop in too, rows a search adds later do not. */
let entranceTurn = false;
export const entering = () => entranceTurn;
/** Starts the list's entrance (the panel summoned, the to-do view opened): every row drops in. */
function startEntrance() {
  listEntrance.update((n) => n + 1);
  entranceTurn = true;
  setTimeout(() => {
    entranceTurn = false;
  }, 0);
}
/** To-dos being ticked in the to-do view: they stay, checked, until their row folds away. */
export const checking = signal<ReadonlySet<string>>(new Set());
/** The notes moved to the trash while "Moved to the trash" shows, the last one on top: the undo key takes them back one by one. */
export const trashed = signal<readonly TrashedNote[]>([]);
/** Bumped as a note goes to the trash or one comes back: the footer's countdown starts over. */
export const trashCountdown = signal(0);
/** A short message over the open note's foot, where the footer is not (the note's paper shows it once, then clears it). */
export const paperMessage = signal<string | null>(null);
/** A short confirmation in the footer ("Copied"), gone after a moment. */
export const flash = signal<string | null>(null);
/**
 * What ⌥↩ just filed from the field, while the footer says where ("Added to Inbox") with Undo: the lines it wrote,
 * the query it came from (Undo puts it back), and whether the filing made the note.
 */
export type FiledQuery = { message: string; lines: FiledLines | null; query: string; created: boolean };
export const filedQuery = signal<FiledQuery | null>(null);
/** The capture shortcut could not be registered: another app holds it (Settings says so). */
export const captureTaken = signal(false);
/** Bumped as a query is filed: the footer's countdown starts over. */
export const filedCountdown = signal(0);
/** Where a note's title is edited in place: in its row of the list or the sidebar, or the open note's own title. */
export type RenamePlace = "row" | "paper";
/** The note whose title is being edited in place, and where (the action panel's "Rename", a press on the open note's title). */
export const renaming = signal<{ title: string; place: RenamePlace } | null>(null);
/** Where a note's emoji picker shows: in the list's place in the panel (from the list), under its row in the sidebar
 * beside an open note, or under the open note's title and date. */
export type EmojiPlace = "list" | "row" | "paper";
/** The note whose emoji is being chosen, and where ("Set Emoji…", the header's emoji or its button). */
export const emojiPicking = signal<{ title: string; place: EmojiPlace } | null>(null);
/** The note whose version history shows in the panel ("Version History…", app/history.ts). */
export const history = signal<{ title: string } | null>(null);
/** A row's title or emoji, or the header's emoji, is being edited in place: the list's keys and the actions wait. Tracked. */
export const editingInPlace = () => renaming() !== null || emojiPicking() !== null;

/**
 * Rows of notes just moved to the trash, kept in the list for `T.timing.trashExit` while they play their exit (the
 * file is in the trash already). Each stays where it was: before the row that followed it then (`before`, its key),
 * else at `at`; only under the query it was trashed under.
 */
type Leaving = { row: Extract<Row, { kind: "note" }>; before: string | null; at: number; query: string };
const leaving = signal<readonly Leaving[]>([]);

/** Notes Jot itself created this run: not an AI app's arrivals. */
const createdHere = new Set<string>();
/** What Jot last wrote per note: the folder's echo of its own saves is not an outside change. */
export const lastWritten = new Map<string, string>();
/** The notes as last seen, to tell new ones apart. */
let known = new Set<string>();
let openings = 0;
/** The query Escape goes back to from a note opened out of the to-do view. */
let backQuery: string | null = null;
/** Notes moved to the trash (lowercase titles): a late autosave of the editor never brings one back. */
const gone = new Set<string>();
/** Saves the open note's pending edits now (the editor sets it while a note is open). */
let flushEditor: (() => void) | null = null;
let trashTimer: ReturnType<typeof setTimeout> | undefined;
let filedTimer: ReturnType<typeof setTimeout> | undefined;

let flashTimer: ReturnType<typeof setTimeout> | undefined;

/** Shows `text` in the footer for a moment. */
export function showFlash(text: string) {
  flash.set(text);
  clearTimeout(flashTimer);
  flashTimer = setTimeout(() => flash.set(null), T.timing.savedFor);
}

/** The editor's way to save its pending edits at once, before its note goes to the trash; `null` as it closes. */
export function setEditorFlush(flush: (() => void) | null) {
  flushEditor = flush;
}

/** Saves the open note's pending edits now (before its history is read, or a version put back). */
export function flushOpenNote() {
  flushEditor?.();
}

/** The platform's own words (the trash's name, the file manager's) come in one form per desktop. */
export const desktopOs = platform.os === "windows" ? "windows" : platform.os === "linux" ? "linux" : "macos";
/** The system trash as this platform names it (废纸篓, 回收站). */
export const binName = () => t(`trash.bin.${desktopOs}`);

/** The `code` of an error `jot/native` threw (`ERR_JOT_*`, or Node's errno codes for I/O). */
export const errorCode = (error: unknown): string | undefined =>
  typeof error === "object" && error !== null && "code" in error ? String((error as { code: unknown }).code) : undefined;

/** An error's message, for a notice. */
export const errorMessage = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** The to-do view's word in the language shown ("待办", "todo", "やること"), or "/todo". */
export const isTodoQuery = (q: string) => todoKeywords().includes(q.trim().toLowerCase());
export const todoMode = computed(() => isTodoQuery(query()));

/** Whether the note titled `title` is locked (in Jot, in Finder or on another Mac): read-only until it is unlocked. Tracked. */
export const isLocked = (title: string) => allNotes().some((m) => m.title === title && m.locked);

/** Whether the note titled `title` is pinned: the recent list shows it at the top. Tracked. */
export const isPinned = (title: string) => allNotes().some((m) => m.title === title && m.pinned);

/** The emoji the note titled `title` shows before its title, or null. Tracked. */
export const iconOf = (title: string) => allNotes().find((m) => m.title === title)?.icon ?? null;

/** The title of the link to another note the open note's caret is in (`[[Title]]`): the action panel offers "Open Link". */
export const caretLink = signal<string | null>(null);

/** Every note, newest first. */
export const allNotes = computed<NoteMeta[]>(() => {
  revision();
  const list = notes()?.list() ?? [];
  if (list.some((m) => m.downloading)) checkDownloads();
  return list;
});

/** The emoji the folder's notes have, those of the latest notes first, each once: the emoji picker's "recent" group. */
export const usedIcons = computed<string[]>(() => [...new Set(allNotes().flatMap((m) => (m.icon ? [m.icon] : [])))].slice(0, 24));

let downloadTimer: ReturnType<typeof setTimeout> | undefined;

/** Notes are downloading (iCloud Drive moved them off the Mac, and Jot asked for them): the folder is read again in a
 * moment, and again while one still is. The watcher reports most of them landing; a file filled in place may slip by. */
function checkDownloads() {
  if (downloadTimer !== undefined) return;
  downloadTimer = setTimeout(() => {
    downloadTimer = undefined;
    refresh();
  }, T.timing.downloadPoll);
}

/** Every to-do of every note. */
export const allTodos = computed<Todo[]>(() => {
  revision();
  return notes()?.todos() ?? [];
});

/**
 * The list's rows for the query: while it is empty, today's row first when something is left today or overdue (none
 * when nothing is due: the to-do view is a "todo" away), then the pinned notes, then the latest others (pinned notes
 * are there however old, the others fill the rest of `LIMIT`); a search ranks pinned notes as any other, with a "new
 * note" row last while no note has that title.
 */
export const rows = computed<Row[]>(() => {
  const n = notes();
  const q = query().trim();
  revision();
  if (!n || isTodoQuery(q)) return [];
  // A row leaving still takes its place: the note that would fill it shows once it has gone.
  const going = leaving().filter((l) => l.query === q);
  const limit = Math.max(0, LIMIT - going.length);
  if (!q) {
    const all = allNotes();
    const pinned = all.filter((m) => m.pinned);
    const recent = [...pinned, ...all.filter((m) => !m.pinned).slice(0, Math.max(0, limit - pinned.length))];
    const due = todaySummary(allTodos(), new Date(now()));
    const head: Row[] = due.left || due.late ? [{ kind: "summary" }] : [];
    return [...head, ...recent.map((meta): Row => ({ kind: "note", meta, snippet: meta.preview, terms: [], bodyHit: false }))];
  }
  const terms = q.split(/\s+/).filter(Boolean);
  const hits = limit ? n.search(q, limit) : [];
  // Matched in the title as written or by its pinyin, or (some term) only in the body.
  const out: Row[] = hits.map((h) => ({ kind: "note", meta: h.meta, snippet: h.snippet, terms, bodyHit: !h.titleMatch && !h.pinyinMatch }));
  const named = (title: string) => title.toLowerCase() === q.toLowerCase();
  if (!hits.some((h) => named(h.meta.title)) && !going.some((l) => named(l.row.meta.title))) out.push({ kind: "create", title: q });
  return out;
});

/** A row's key in the list: a note's by its title, so a note's row stays the same view as it leaves or comes back. */
export const rowKey = (r: Row) => (r.kind === "note" ? `n:${r.meta.title}` : r.kind);

/** The rows as the list shows them: `rows`, with the rows still playing their exit in their places. */
export const listRows = computed<ListRow[]>(() => {
  const out: ListRow[] = rows().map((row, index) => ({ row, index, leaving: false }));
  const q = query().trim();
  const going = leaving().filter((l) => l.query === q);
  // The last trashed first: a row trashed before it may stand before it.
  for (const l of [...going].reverse()) {
    const key = rowKey(l.row);
    if (out.some((r) => rowKey(r.row) === key)) continue;
    const before = l.before === null ? -1 : out.findIndex((r) => rowKey(r.row) === l.before);
    const at = before >= 0 ? before : l.before === null ? out.length : Math.min(l.at, out.length);
    out.splice(at, 0, { row: l.row, index: -1, leaving: true });
  }
  return out;
});

const stamp = (t: Todo) => `${t.note}\u0000${t.line}`;

/** The to-do view: open to-dos by group (overdue, today, tomorrow, later, no time), each group by due time. */
export const todoItems = computed<TodoItem[]>(() => {
  const at = new Date(now());
  const ticking = checking();
  const groups = new Map<TodoGroup, Todo[]>();
  for (const t of allTodos()) {
    if (t.done && !ticking.has(stamp(t))) continue;
    const g = groupOf(parseDue(t.due), at);
    groups.set(g, [...(groups.get(g) ?? []), t]);
  }
  const out: TodoItem[] = [];
  let index = 0;
  for (const g of ["late", "today", "tomorrow", "later", "none"] as const) {
    const list = groups.get(g);
    if (!list) continue;
    list.sort((a, b) => (parseDue(a.due)?.getTime() ?? 0) - (parseDue(b.due)?.getTime() ?? 0));
    out.push({ kind: "header", group: g, count: list.length });
    for (const todo of list) out.push({ kind: "todo", todo, group: g, key: stamp(todo), index: index++ });
  }
  return out;
});

/** How many rows the arrow keys move through. */
const selectable = () => (todoMode() ? todoItems().filter((i) => i.kind === "todo").length : rows().length);

/**
 * The notes folder of a Mac with none chosen yet: Jot's folder in iCloud Drive when iCloud Drive is on here, so the
 * notes reach the user's other devices and outlive this Mac from the start; else ~/Documents/Jot. A Mac that ran
 * Jot before (welcomed) keeps ~/Documents/Jot, the folder its notes are in.
 */
export function defaultFolder(welcomed: boolean, drive: ICloudDrive): string {
  // `Notes` expands a leading "~/" itself.
  const local = `~/${T.folder.path}`;
  if (welcomed) return local;
  return drive.available && drive.path ? drive.path : local;
}

/** Opens the notes folder (Storage's `jot.dir`, else the default one, then remembered) and watches it. */
export async function openFolder(): Promise<Notes | null> {
  const stored = await Storage.getItem(DIR_KEY);
  const dir = stored ?? defaultFolder(!!(await Storage.getItem(WELCOMED_KEY)), Folder.icloud());
  try {
    const n = useFolder(new Notes(dir));
    // Remembered, so the folder stays put when iCloud Drive is turned off or on later.
    if (stored == null) void Storage.setItem(DIR_KEY, dir);
    return n;
  } catch (error) {
    folderError.set(errorMessage(error));
    return null;
  }
}

/** Makes `n` the notes folder: watched, its reminders running; the folder before it lets go of its watchers. */
function useFolder(n: Notes): Notes {
  const before = untracked(notes);
  keepHistory(n);
  settleLocks(n);
  known = new Set(n.list().map((m) => m.title));
  createdHere.clear();
  lastWritten.clear();
  gone.clear();
  clearTimeout(trashTimer);
  n.watch(folderChanged);
  watchActivity(n);
  batch(() => {
    notes.set(n);
    folderPath.set(n.dir);
    folderShown.set(Folder.shown(n.dir));
    folderError.set(null);
    opened.set(null);
    if (untracked(stage) === "editor") stage.set("list");
    selected.set(0);
    trashed.set([]);
    leaving.set([]);
    renaming.set(null);
    emojiPicking.set(null);
    history.set(null);
  });
  if (before && before !== n) before.dispose();
  restartReminders();
  refresh();
  return n;
}

/**
 * Moves the notes into the folder `dir` (the settings' "Move to iCloud Drive"), never over a note there, then makes
 * it the notes folder (the AI apps follow). The open note's last edits go along. Rejects, the folder unchanged, when
 * the notes cannot be moved; throws when the new folder cannot be opened.
 */
export async function moveNotesTo(dir: string): Promise<MovedNotes> {
  const from = untracked(folderPath);
  if (!from) throw new Error(untracked(folderError) ?? "no notes folder");
  flushEditor?.();
  const moved = await Folder.moveNotes(from, dir);
  changeFolder(dir);
  return moved;
}

/** Moves Jot to the folder at `dir` (the settings' "Change…"): opened, watched, remembered. Throws when it cannot be opened. */
export function changeFolder(dir: string) {
  const n = new Notes(dir);
  useFolder(n);
  void Storage.setItem(DIR_KEY, dir);
  // The AI apps connected to the old folder follow.
  void syncClients(n.dir);
}

/** What fires when to-dos come due (App.tsx's), and the folder's reminders running it. */
let onDue: ((event: DueEvent) => void) | null = null;
let reminders: Reminders | null = null;

/** Fires `listener` at the to-dos' due times, in whichever folder is open (again after the folder changes). */
export function startReminders(listener: (event: DueEvent) => void) {
  onDue = listener;
  restartReminders();
}

function restartReminders() {
  const n = untracked(notes);
  const listener = onDue;
  reminders?.dispose();
  reminders = null;
  if (!n || !listener) return;
  try {
    const next = new Reminders(n);
    next.start(listener);
    reminders = next;
  } catch (error) {
    folderError.set(t("notify.reminders_failed", { error: errorMessage(error) }));
  }
}

/** Whether this is Jot's first run (it then shows itself once, so the user meets it). */
export async function firstRun(): Promise<boolean> {
  if (await Storage.getItem(WELCOMED_KEY)) return false;
  await Storage.setItem(WELCOMED_KEY, "1");
  return true;
}

/** Listeners to what AI apps write to the notes folder on this Mac (the island shows it). */
/**
 * Keeps the notes' earlier versions (`VersionHistory`, outside the notes folder, where `jot-mcp` keeps them too):
 * before a change of a note's text, its text as it was goes there. Without a home folder there is none.
 */
function keepHistory(n: Notes) {
  const folder = VersionHistory.path();
  if (folder) n.keepHistory(folder);
}

const activities = new Set<(activity: AgentActivity) => void>();
export function onAgentActivity(listener: (activity: AgentActivity) => void): () => void {
  activities.add(listener);
  return () => activities.delete(listener);
}

/**
 * Follows the activity log `jot-mcp` writes (every write of an AI app's, `ActivityLog`) for the folder `n`: the only
 * word of what an app did, since a note appearing in the folder may come from another Mac through iCloud Drive.
 */
function watchActivity(n: Notes) {
  const log = ActivityLog.path();
  if (!log) return;
  try {
    n.watchActivity(log, (activity) => {
      for (const l of activities) l(activity);
    });
  } catch (error) {
    // Without it the island says nothing of AI apps; the notes work as ever.
    console.warn(`cannot watch the AI apps' activity: ${errorMessage(error)}`);
  }
}

/**
 * Puts back the half of a lock that went missing: the file's locked flag on a note whose frontmatter says locked
 * (synced from another Mac, or cleared by iCloud Drive as it uploaded the note), `locked: true` on a note locked in
 * Finder. Its own writes come back through the watcher with nothing left to do.
 */
function settleLocks(n: Notes) {
  try {
    n.settleLocks();
  } catch {
    // Not now (a file busy, the folder gone): the folder's next change tries again.
  }
}

/**
 * The folder changed on disk: read it again, and drop in the rows of notes new in it (written by another program, or
 * synced from another Mac); one an AI app made (here or on another Mac) also glows. What the island says comes from
 * the activity log instead (`onAgentActivity`).
 */
function folderChanged() {
  const n = notes();
  if (!n) return;
  settleLocks(n);
  const list = n.list();
  const fresh = list.filter((m) => !known.has(m.title) && !createdHere.has(m.title));
  const byAgent = fresh.filter((m) => m.source !== null);
  known = new Set(list.map((m) => m.title));
  if (fresh.length && untracked(stage) === "list" && !untracked(query).trim()) morphNext(T.spring.drop);
  if (byAgent.length) {
    arriving.set(byAgent[0].title);
    setTimeout(() => arriving.set(null), 1600);
  }
  batch(() => {
    if (fresh.length) startDrop(fresh.map((m) => m.title));
    revision.update((r) => r + 1);
  });
}

/** Jot changed the folder itself: read it again now, rather than at the watcher's echo. */
export function refresh() {
  revision.update((r) => r + 1);
}

/** Shows the panel: one motion, the glass and its rows together (no capsule step). */
export function summon(start: { query?: string } = {}) {
  if (untracked(stage) !== "hidden") {
    if (start.query !== undefined) setQuery(start.query);
    focusRequest.set({ target: "field" });
    return;
  }
  batch(() => {
    query.set(start.query ?? "");
    selected.set(0);
    opened.set(null);
    notice.set(null);
    // Nothing is being edited in place in a new panel: the list's keys and ⌘K are its own (`editingInPlace`).
    renaming.set(null);
    emojiPicking.set(null);
    history.set(null);
    startEntrance();
    stage.set("list");
  });
  focusRequest.set({ target: "field" });
}

/** Hides the panel, and the emoji picker with it (the picker's own views may go before they could close it). */
export function dismiss() {
  if (untracked(stage) === "hidden") return;
  batch(() => {
    emojiPicking.set(null);
    stage.set("hidden");
  });
}

/** The summon keys: shows the panel, or hides it when it shows. */
export function toggle() {
  if (untracked(stage) === "hidden") summon();
  else dismiss();
}

/** Escape: from a note back to the list, from the to-do view back to the notes, else hides the panel. */
export function back() {
  const s = untracked(stage);
  if (s === "editor") {
    morphNext(T.spring.open);
    const to = backQuery;
    backQuery = null;
    batch(() => {
      opened.set(null);
      stage.set("list");
      if (to !== null) {
        query.set(to);
        selected.set(0);
      }
    });
    focusRequest.set({ target: "field" });
  } else if (untracked(todoMode)) {
    setQuery("");
  } else {
    dismiss();
  }
}

/** The query changed: a new search, the first row selected; typing over an open note goes back to the list. */
export function setQuery(value: string) {
  const s = untracked(stage);
  backQuery = null;
  if (s === "editor") morphNext(T.spring.open);
  batch(() => {
    query.set(value);
    selected.set(0);
    notice.set(null);
    // Typing over a note's history goes back to the list, as typing over an open note does.
    history.set(null);
    if (s === "capsule" || s === "editor") {
      opened.set(null);
      stage.set("list");
    }
  });
}

/** The arrow keys: the next or previous row (wrapping); with a note open, that row's note opens. */
/**
 * Bumped by every arrow-key step, and as the selection follows a row to a new place (a note pinned or unpinned, a
 * to-do's new time), so a scrolling list brings the selected row into view (a hover does not scroll).
 */
export const keySteps = signal(0);

export function move(delta: number) {
  const count = untracked(selectable);
  if (!count) return;
  const s = untracked(stage);
  if (s === "capsule") stage.set("list");
  const next = (untracked(selected) + delta + count) % count;
  selected.set(next);
  keySteps.update((n) => n + 1);
  if (s === "editor") {
    const row = untracked(rows)[next];
    if (row?.kind === "note") open(row.meta.title, { ...openingOf(row), focus: false });
  }
}

/** Return: opens the selected row (a note, today's to-dos, a new note, a to-do's note). */
export function activate(index = untracked(selected)) {
  if (untracked(todoMode)) {
    // A to-do opens its note with the search narrowed to that note, so the
    // sidebar shows where it came from and Escape goes back to the notes.
    const item = untracked(todoItems).find((i) => i.kind === "todo" && i.index === index);
    if (item?.kind !== "todo") return;
    morphNext(T.spring.open);
    const from = untracked(query);
    batch(() => {
      query.set(item.todo.note);
      selected.set(0);
    });
    open(item.todo.note, { line: item.todo.line });
    backQuery = from;
    return;
  }
  const row = untracked(rows)[index];
  if (!row) return;
  selected.set(index);
  if (row.kind === "summary") {
    morphNext(T.spring.expand);
    setQuery(todoKeyword());
    startEntrance();
  } else if (row.kind === "note") open(row.meta.title, openingOf(row));
  else create(row.title);
}

/** ⌘↩ in the list: a new note titled as the query (the note of that title when there is one). */
export function createFromQuery() {
  const all = untracked(rows);
  const last = all.length - 1;
  if (last >= 0 && all[last].kind === "create") activate(last);
  else if (all.some((r) => r.kind === "note")) activate(all.findIndex((r) => r.kind === "note"));
}

/** Creates a note titled `title` and opens it with the caret in its body. */
export function create(title: string) {
  const n = untracked(notes);
  if (!n) return;
  try {
    const meta = n.create(title, "");
    gone.delete(meta.title.toLowerCase());
    createdHere.add(meta.title);
    known.add(meta.title);
    lastWritten.set(meta.title, "");
    batch(() => {
      query.set("");
      selected.set(0);
      refresh();
    });
    open(meta.title);
  } catch (error) {
    // A title the folder already has opens that note; one it cannot take says why.
    const code = errorCode(error);
    const existing = code === "ERR_JOT_ALREADY_EXISTS" ? n.read(title) : null;
    if (existing) open(existing.meta.title);
    else if (code === "ERR_JOT_INVALID_TITLE") notice.set(t("note.invalid_title", { title }));
    else notice.set(t("note.create_failed", { title, error: errorMessage(error) }));
  }
}

/** Opens `title` in the editor beside the list, its caret on `line`, or on the first of the `find` terms in its body
 * (selected), or at the end. */
export function open(title: string, options: { line?: number; find?: string[]; focus?: boolean } = {}) {
  backQuery = null;
  if (untracked(stage) !== "editor") morphNext(T.spring.open);
  const index = untracked(rows).findIndex((r) => r.kind === "note" && r.meta.title === title);
  batch(() => {
    if (index >= 0 && !untracked(todoMode)) selected.set(index);
    opened.set({ title, line: options.line ?? null, find: options.find ?? null, focus: options.focus ?? true, token: ++openings });
    stage.set("editor");
  });
}

/**
 * A link to another note followed (⌘-click, ⌘↩, "Open Link"): the note it names opens (its title matched as the
 * folder matches titles, in any case), the list narrowed to it when it does not show it; a note no one has made yet is
 * made, empty, with that title. The open note's last edits are saved first.
 */
export function openLink(title: string) {
  const n = untracked(notes);
  if (!n) return;
  flushEditor?.();
  let existing: Note | null = null;
  try {
    existing = n.read(title);
  } catch {
    // A title the folder cannot take: `create` says so.
  }
  if (!existing) {
    create(title);
    return;
  }
  const to = existing.meta.title;
  if (!untracked(rows).some((r) => r.kind === "note" && r.meta.title === to)) query.set(to);
  open(to);
}

/**
 * The titles a link being typed may take (the `[[` suggestions): the notes whose titles hold every word of `query`, as
 * the search finds them (only title matches), the latest first; all notes, the latest first, when nothing is typed.
 * Not `except` (the open note), nor a title that cannot be a link's.
 */
export function linkTitles(query: string, except: string | null, limit = 50): string[] {
  const n = untracked(notes);
  if (!n) return [];
  const blank = !query.trim();
  return n
    .search(query, limit + 1)
    .filter((h) => (blank || h.titleMatch) && h.meta.title !== except && linkable(h.meta.title))
    .slice(0, limit)
    .map((h) => h.meta.title);
}

/** Saves the editor's text (the editor calls it after a pause in typing). */
export function save(title: string, body: string) {
  const n = untracked(notes);
  if (!n || gone.has(title.toLowerCase())) return;
  lastWritten.set(title, body);
  n.write(title, body);
  refresh();
}

/** From a to-do ticked in the to-do view until its row folds away: its checkbox bursts, a line strikes it through, and
 * after a pause its row slides out while it fades; the fold follows the fade (`TodoRow` runs the rest). */
export function tickFoldAfter(): number {
  const tick = T.timing.tick;
  return tick.strikeAfter + tick.strike + tick.slideAfter + tick.fadeAfter + tick.fade;
}

/** Ticks a to-do in the to-do view: it shows checked and slides out, then its row folds away. A locked note's stays as
 * it is, unticked. A repeating one's next one (written above it, the store's `set_todo_done`) shows in its group. */
export function checkTodo(todo: Todo) {
  const n = untracked(notes);
  if (!n) return;
  if (untracked(checking).has(stamp(todo))) return;
  // The store puts a repeating to-do's next one on its line: the ticked one is the line below then.
  const key = todo.repeat && todo.due ? stamp({ ...todo, line: todo.line + 1 }) : stamp(todo);
  if (untracked(checking).has(key)) return;
  try {
    n.setTodoDone(todo.note, todo.line, todo.text, true);
  } catch (error) {
    // A locked note keeps its to-dos as they are (the row never shows ticked); one that changed under it (`Changed`)
    // shows as it is now.
    if (errorCode(error) === "ERR_JOT_LOCKED") {
      notice.set(t("lock.todo", { note: todo.note }));
      return;
    }
  }
  batch(() => {
    checking.update((s) => new Set([...s, key]));
    refresh();
  });
  setTimeout(() => {
    // The rows below close the gap as the group's count flips (and its header folds when it empties).
    morphNext(T.spring.collapse);
    checking.update((s) => {
      const next = new Set(s);
      next.delete(key);
      return next;
    });
  }, tickFoldAfter());
}

/** ⌘↩ in the to-do view: ticks the selected to-do. */
export function checkSelected() {
  const item = untracked(todoItems).find((i) => i.kind === "todo" && i.index === untracked(selected));
  if (item?.kind === "todo") checkTodo(item.todo);
}

/** Keeps the selection on a row that exists as the rows change. */
export function clampSelection() {
  const count = selectable();
  if (untracked(selected) >= count) selected.set(Math.max(0, count - 1));
}

/** Moves `title` to the system trash; "Moved to the trash" shows, with the undo key, for a few seconds. */
export function trashNote(title: string) {
  const n = untracked(notes);
  if (!n) return;
  const wasOpen = untracked(stage) === "editor" && untracked(opened)?.title.toLowerCase() === title.toLowerCase();
  // The note's last edits go with it to the trash, and no autosave after brings it back.
  if (wasOpen) flushEditor?.();
  let note: TrashedNote;
  try {
    note = n.trash(title);
  } catch (error) {
    notice.set(
      errorCode(error) === "ERR_JOT_LOCKED"
        ? t("lock.trash", { title, bin: binName() })
        : t("trash.failed", { title, error: errorMessage(error), bin: binName() }),
    );
    return;
  }
  gone.add(note.title.toLowerCase());
  known.delete(note.title);
  lastWritten.delete(note.title);
  // Its row stays where it is while it slides out (`ListRow`), then the rows below close the gap.
  const exit = leaveRow(note.title);
  morphNext(T.spring.collapse);
  batch(() => {
    if (wasOpen) {
      backQuery = null;
      opened.set(null);
      stage.set("list");
    }
    notice.set(null);
    filedQuery.set(null);
    trashed.update((list) => [...list, note]);
    if (exit) leaving.update((list) => [...list, exit]);
    refresh();
  });
  if (exit) {
    setTimeout(() => {
      // Gone already when it came back meanwhile (`undoTrash`), or the folder changed.
      if (!untracked(leaving).includes(exit)) return;
      // Only when it shows: a search typed meanwhile hid it, and its commit must not move.
      if (exit.query === untracked(query).trim()) morphNext(T.spring.collapse);
      leaving.update((list) => list.filter((l) => l !== exit));
    }, T.timing.trashExit);
  }
  if (wasOpen) focusRequest.set({ target: "field" });
  restartTrashCountdown();
}

/** The row of `title` as it leaves the list, where it is now; `null` when the list does not show it. */
function leaveRow(title: string): Leaving | null {
  const shown = untracked(listRows);
  const at = shown.findIndex((r) => r.row.kind === "note" && r.row.meta.title.toLowerCase() === title.toLowerCase());
  const row = shown[at]?.row;
  if (row?.kind !== "note") return null;
  const next = shown[at + 1];
  return { row, before: next ? rowKey(next.row) : null, at, query: untracked(query).trim() };
}

/** ⌘Z (Ctrl+Z) while "Moved to the trash" shows: the last note trashed comes back where it was, selected. */
export function undoTrash() {
  const n = untracked(notes);
  const list = untracked(trashed);
  const note = list[list.length - 1];
  if (!n || !note) return;
  const rest = list.slice(0, -1);
  let meta: NoteMeta;
  try {
    meta = n.restore(note.token);
  } catch (error) {
    // A note took its title meanwhile: this one stays in the trash, where the system's trash still has it.
    batch(() => {
      trashed.set(rest);
      notice.set(
        errorCode(error) === "ERR_JOT_ALREADY_EXISTS"
          ? t("trash.restore_taken", { title: note.title, bin: binName() })
          : t("trash.restore_failed", { title: note.title, error: errorMessage(error) }),
      );
    });
    restartTrashCountdown();
    return;
  }
  gone.delete(meta.title.toLowerCase());
  // Back from the trash is no AI app's arrival, whoever wrote it.
  known.add(meta.title);
  createdHere.add(meta.title);
  morphNext(T.spring.drop);
  batch(() => {
    trashed.set(rest);
    notice.set(null);
    // Still sliding out (undone at once): the same row turns back and drops in.
    leaving.update((list) => list.filter((l) => l.row.meta.title.toLowerCase() !== meta.title.toLowerCase()));
    startDrop([meta.title]);
    refresh();
  });
  selectNote(meta.title);
  restartTrashCountdown();
}

/** Selects the row of `title`; when the query hides it, the search narrows to it. */
function selectNote(title: string) {
  const find = () => untracked(rows).findIndex((r) => r.kind === "note" && r.meta.title === title);
  let index = find();
  if (index < 0) {
    query.set(title);
    index = find();
  }
  selected.set(Math.max(0, index));
}

/** "Moved to the trash" stays `T.timing.undoFor` after the last change, then the footer and ⌘Z are theirs again. */
function restartTrashCountdown() {
  clearTimeout(trashTimer);
  if (!untracked(trashed).length) {
    trashTimer = undefined;
    return;
  }
  trashCountdown.update((c) => c + 1);
  trashTimer = setTimeout(() => {
    trashTimer = undefined;
    trashed.set([]);
  }, T.timing.undoFor);
}

/**
 * ⌥↩ with something typed in the field (not the to-do view's word): it is filed as a spoken quick note is
 * (app/quicknote.ts: a to-do with its reminder when it says a time, else a line of the inbox), the field is cleared,
 * and the footer says where, with Undo, for `T.timing.undoFor`. The panel stays.
 */
export function fileQuery() {
  const n = untracked(notes);
  const q = untracked(query).trim();
  if (!n || !q || untracked(todoMode)) return;
  const known = new Set(untracked(allNotes).map((m) => m.title.toLowerCase()));
  let filed;
  try {
    filed = fileQuickNote(n, q, { inbox: t("voice.inbox"), when: whenOptions(), now: new Date() });
  } catch (error) {
    notice.set(
      errorCode(error) === "ERR_JOT_LOCKED"
        ? t("capture.locked")
        : t("capture.failed", { error: errorMessage(error) }),
    );
    return;
  }
  const message = filed.kind === "todo" ? t("capture.added_todo", { when: filed.label }) : t("capture.added_inbox", { note: filed.note });
  batch(() => {
    setQuery("");
    // The last thing done is what the footer offers to undo.
    trashed.set([]);
    filedQuery.set({ message, lines: filed.lines, query: q, created: !known.has(filed.note.toLowerCase()) });
    refresh();
  });
  clearTimeout(trashTimer);
  restartFiledCountdown();
}

/** Undo (⌘Z, or the footer's button) while "Added to Inbox" shows: the lines go from the note, and what was typed comes back to an empty field. */
export function undoFiled() {
  const n = untracked(notes);
  const filed = untracked(filedQuery);
  if (!n || !filed) return;
  filedQuery.set(null);
  clearTimeout(filedTimer);
  const lines = filed.lines;
  if (!lines) {
    notice.set(t("capture.undo_failed"));
    return;
  }
  try {
    n.removeLines(lines.note, lines.line, lines.text);
    // A note the filing made, empty again: it goes too (nothing is in it).
    if (filed.created && n.read(lines.note)?.body.trim() === "") n.delete(lines.note);
  } catch {
    // The note changed meanwhile (or was locked): it stays as it is.
    notice.set(t("capture.undo_failed"));
    return;
  }
  refresh();
  if (!untracked(query)) setQuery(filed.query);
}

/** "Added to Inbox" stays `T.timing.undoFor` after the filing, then the footer and ⌘Z are theirs again. */
function restartFiledCountdown() {
  clearTimeout(filedTimer);
  filedCountdown.update((c) => c + 1);
  filedTimer = setTimeout(() => {
    filedTimer = undefined;
    filedQuery.set(null);
  }, T.timing.undoFor);
}

/** "Rename", or a press on the open note's title: its title becomes a field, at the head of the open note when it is
 * the open one, else in its row. */
export function startRename(title: string) {
  notice.set(null);
  emojiPicking.set(null);
  const paper = untracked(stage) === "editor" && untracked(opened)?.title === title;
  renaming.set({ title, place: paper ? "paper" : "row" });
}

/**
 * Leaves the title field: Return or leaving it renames the note (`to` trimmed), Escape keeps the old title. The links
 * to it in every note (`[[Old]]`, `[[Old|words]]`) take the new title, but in locked notes, which the footer says.
 */
export function finishRename(to: string | null) {
  const editing = untracked(renaming);
  if (editing === null) return;
  const from = editing.title;
  renaming.set(null);
  const title = to?.trim();
  const n = untracked(notes);
  if (!n || !title || title === from) return;
  const wasOpen = untracked(opened)?.title === from;
  // The editor's pending edits land in the file before it is renamed, not in a new file of the old name; and the open
  // note's links, another note's, change on disk with nothing of its own unsaved.
  flushEditor?.();
  let meta: NoteMeta;
  try {
    meta = n.rename(from, title);
  } catch (error) {
    const code = errorCode(error);
    notice.set(
      code === "ERR_JOT_ALREADY_EXISTS"
        ? t("note.rename_taken", { title })
        : code === "ERR_JOT_INVALID_TITLE"
          ? t("note.invalid_title", { title })
          : code === "ERR_JOT_LOCKED"
            ? t("lock.rename", { title: from })
            : t("note.rename_failed", { title: from, error: errorMessage(error) }),
    );
    return;
  }
  // The new name is no AI app's note arriving.
  known.delete(from);
  known.add(meta.title);
  createdHere.add(meta.title);
  const written = lastWritten.get(from);
  lastWritten.delete(from);
  if (written !== undefined) lastWritten.set(meta.title, written);
  batch(() => {
    refresh();
    if (untracked(query).trim()) query.set(meta.title);
    // The open note follows its new name (a new editor on the same text), which has the keys when its title was edited.
    if (wasOpen) opened.set({ title: meta.title, line: null, find: null, focus: editing.place === "paper", token: ++openings });
  });
  selectNote(meta.title);
  // After the open note follows its new name, so what is said of the links goes to its paper.
  renameLinks(n, from, meta.title);
}

/**
 * Points the links to `from` at `to`, its new title, and says how many changed, or how many a lock kept: in the footer,
 * or over the open note's foot while a note is open (the footer is not shown then).
 */
function renameLinks(n: Notes, from: string, to: string) {
  const editing = untracked(stage) === "editor";
  const warn = (text: string) => (editing ? paperMessage.set(text) : notice.set(text));
  try {
    const done = n.renameLinks(from, to);
    if (done.links > 0) refresh();
    if (done.lockedLinks > 0) warn(tn("note.links_locked", done.lockedLinks));
    else if (done.links > 0) {
      const text = tn("note.links_renamed", done.links, { title: to });
      if (editing) paperMessage.set(text);
      else showFlash(text);
    }
  } catch (error) {
    warn(t("note.links_failed", { title: to, error: errorMessage(error) }));
  }
}

/** The action panel's "Show in Finder": the note's file, selected in the file manager. */
export function revealNote(title: string) {
  const path = untracked(notes)?.path(title);
  if (path) void Folder.reveal(path).catch((error: unknown) => notice.set(errorMessage(error)));
}

/**
 * Locks the note (`lock`) or unlocks it: the open note's last edits are saved first, so they are in what is locked.
 * Locking makes it read-only, in Jot, in AI apps and for any other program (the file's locked flag). The footer says
 * so for a moment.
 */
export function setLocked(title: string, lock: boolean) {
  const n = untracked(notes);
  if (!n) return;
  if (lock && untracked(opened)?.title.toLowerCase() === title.toLowerCase()) flushEditor?.();
  let meta: NoteMeta;
  try {
    meta = lock ? n.lock(title) : n.unlock(title);
  } catch (error) {
    notice.set(t(lock ? "lock.failed" : "lock.unlock_failed", { title, error: errorMessage(error) }));
    return;
  }
  // The frontmatter Jot wrote is no outside change of the open note.
  const body = n.read(meta.title)?.body;
  if (body !== undefined) lastWritten.set(meta.title, body);
  notice.set(null);
  refresh();
  showFlash(t(lock ? "lock.done" : "lock.undone", { title: meta.title }));
}

/**
 * Pins the note (`pinned: true` in its frontmatter; no change of the note) or unpins it: the recent list shows pinned
 * notes at the top. The selection follows the note to its new place; the footer says so for a moment.
 */
export function setPinned(title: string, pin: boolean) {
  const n = untracked(notes);
  if (!n) return;
  let meta: NoteMeta;
  try {
    meta = pin ? n.pin(title) : n.unpin(title);
  } catch (error) {
    notice.set(
      errorCode(error) === "ERR_JOT_LOCKED" ? t("pin.locked", { title }) : t(pin ? "pin.failed" : "pin.unpin_failed", { title, error: errorMessage(error) }),
    );
    return;
  }
  // The frontmatter Jot wrote is no outside change of the open note.
  const body = n.read(meta.title)?.body;
  if (body !== undefined) lastWritten.set(meta.title, body);
  morphNext(T.spring.collapse);
  batch(() => {
    notice.set(null);
    refresh();
  });
  // The selection follows the note to its new place, which the list scrolls into view as for an arrow key.
  const index = untracked(rows).findIndex((r) => r.kind === "note" && r.meta.title === meta.title);
  if (index >= 0) {
    selected.set(index);
    keySteps.update((n) => n + 1);
  }
  showFlash(t(pin ? "pin.done" : "pin.undone", { title: meta.title }));
}

/** "Set Emoji…": the emoji picker opens under the open note's title when it is the open one, under its row in the
 * sidebar beside another open note, else in the list's place. */
export function startEmoji(title: string) {
  notice.set(null);
  renaming.set(null);
  const editor = untracked(stage) === "editor";
  emojiPicking.set({ title, place: !editor ? "list" : untracked(opened)?.title === title ? "paper" : "row" });
}

/** Closes the emoji picker with nothing chosen (Escape, a press outside it). */
export function cancelEmoji() {
  emojiPicking.set(null);
}

/** The emoji chosen in the picker becomes the note's, and the picker closes. */
export function pickEmoji(emoji: string) {
  const title = untracked(emojiPicking)?.title;
  if (title === undefined) return;
  emojiPicking.set(null);
  writeIcon(title, emoji);
}

/** "Remove Emoji": the note's title goes back to its words alone. */
export function removeEmoji(title: string) {
  emojiPicking.set(null);
  writeIcon(title, null);
}

/** Sets or clears the note's emoji (its frontmatter's `icon`; no change of the note: it keeps its place in the list). */
function writeIcon(title: string, icon: string | null) {
  const n = untracked(notes);
  if (!n) return;
  let meta: NoteMeta;
  try {
    meta = icon === null ? n.clearIcon(title) : n.setIcon(title, icon);
  } catch (error) {
    notice.set(errorCode(error) === "ERR_JOT_LOCKED" ? t("emoji.locked", { title }) : t("emoji.failed", { title, error: errorMessage(error) }));
    return;
  }
  // The frontmatter Jot wrote is no outside change of the open note.
  const body = n.read(meta.title)?.body;
  if (body !== undefined) lastWritten.set(meta.title, body);
  notice.set(null);
  refresh();
}
