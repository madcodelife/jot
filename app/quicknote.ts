// A quick note said anywhere (the double press of ⌥ held) or typed in the
// panel's field (⌥↩): where it is filed. With a time in it, a to-do that
// reminds then (in the to-do note),
// repeating when it says so ("每天9点吃药"); without, a line in the inbox note with
// the time it was said. Text selected in another app and captured (the
// capture shortcut) goes to the inbox as it is, quoted under the time and
// the app's name, never read for a time. Pure: the notes, the inbox's name
// and the time phrases' options come in, so tests call it on a folder of
// their own.
import { Capture, When, type CapturedText, type Notes, type WhenOptions } from "jot/native";

/** The lines a filing wrote: what Undo takes back (`Notes.removeLines`). */
export type FiledLines = { note: string; line: number; text: string };

/** Where a quick note went, and the lines it wrote (`null` when they could not be found again). */
export type Filed =
  | { kind: "todo"; text: string; label: string; note: string; lines: FiledLines | null }
  | { kind: "inbox"; text: string; note: string; lines: FiledLines | null };

/** Words people put before a reminder that the to-do does not need ("提醒我交房租" is "交房租"). */
const LEAD_IN = /^(?:请|請)?(?:提醒我|提醒|记得|記得|别忘了|別忘了|remind me to|remind me|don't forget to|リマインド|忘れずに)[\s,，、:：]*/i;
/** Punctuation the phrase leaves at either end ("明天，交房租。" → "交房租"). */
const EDGES = /^[\s,，、.。:：;；!！?？]+|[\s,，、.。:：;；!！?？]+$/g;

/** `HH:mm`, 24-hour, as the inbox's lines start. */
export const clock = (d: Date) => `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;

/** The to-do's text: the phrase taken out, the lead-in and stray punctuation gone; the whole text when nothing is left. */
export function todoText(text: string, start: number, end: number): string {
  const rest = `${text.slice(0, start)} ${text.slice(end)}`.replace(/\s+/g, " ").replace(EDGES, "");
  const bare = rest.replace(LEAD_IN, "").replace(EDGES, "");
  return bare || rest || text.trim();
}

/** Files `text` in `notes`: a to-do when it says a time (`When.parse` reads one), else a line of `inbox`. Throws what the store throws. */
export function fileQuickNote(notes: Notes, text: string, options: { inbox: string; when: WhenOptions; now: Date }): Filed {
  const said = text.trim();
  const match = When.parse(said, options.when);
  if (match) {
    const todo = notes.addTodo(todoText(said, match.start, match.end), match.due, null, match.repeat ?? null);
    const line = bodyLines(notes, todo.note)?.[todo.line];
    const lines = line === undefined ? null : { note: todo.note, line: todo.line, text: line };
    return { kind: "todo", text: todo.text, label: match.label, note: todo.note, lines };
  }
  const entry = `- ${clock(options.now)} ${said}`;
  const meta = notes.append(options.inbox, entry);
  return { kind: "inbox", text: said, note: meta.title, lines: appended(notes, meta.title, entry) };
}

/** Files text selected in another app in `inbox`: quoted under the time and, from `from` ("from Safari"), the app (`Capture.entry`). `null` for blank text. Throws what the store throws. */
export function fileCapture(notes: Notes, captured: CapturedText, options: { inbox: string; from: string | null; now: Date }): Filed | null {
  const entry = Capture.entry(captured.text, clock(options.now), options.from);
  if (entry === null) return null;
  const meta = notes.append(options.inbox, entry);
  const first = captured.text.split(/\r\n|[\r\n\u2028\u2029]/).find((line) => line.trim())?.trim() ?? "";
  return { kind: "inbox", text: first, note: meta.title, lines: appended(notes, meta.title, entry) };
}

/** A note's body as lines (without their line breaks), as the store counts them; `null` when it is gone. */
function bodyLines(notes: Notes, title: string): string[] | null {
  const body = notes.read(title)?.body;
  return body === undefined ? null : body.split("\n").map((line) => line.replace(/\r$/, ""));
}

/** Where `entry`, just appended, is in `title`: its last lines, when they are it. */
function appended(notes: Notes, title: string, entry: string): FiledLines | null {
  const all = bodyLines(notes, title);
  if (!all) return null;
  while (all.length && all[all.length - 1] === "") all.pop();
  const added = entry.split("\n");
  const line = all.length - added.length;
  return line >= 0 && all.slice(line).join("\n") === entry ? { note: title, line, text: entry } : null;
}
