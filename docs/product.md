# Jot (code name): product definition

## In one sentence

A quick-notes notebook you summon with a shortcut: the input field is both the search field and the new note's title;
you share the notebook with your AI apps (Claude, Cursor, Codex, …), so they can write into it and read from it too.

## Why

- Notational Velocity / nvALT's interaction (searching is creating) still has users, and its author shipped a new
  release in 2026-10, but it is Mac-only; there is nothing comparable on Windows, Linux or phones.
- Scratchpads such as Heynote are Electron apps, criticized for their size and memory use, and have no phone version.
- AI assistants start from zero in every session. A small local notebook they can write, search and read gives you
  and them a shared memory.

## Core interaction

1. Double-press ⌥ to summon a centered floating panel; press it again or Esc to hide it (⌥Space is often taken by
   launchers). Double-pressing ⌥ needs Accessibility access; without it, Jot falls back to a fallback shortcut you can
   change.
2. The input field sits at the top of the panel. Typing filters notes by title and body as you type: title matches
   first, then the rest, most recently modified first within each. Chinese titles are found by their pinyin too
   (`fwq` or `fuwuqi` for 服务器).
3. ↑↓ select, Return opens; a note found by its body opens with the matching word selected and in view. When nothing
   matches, Return creates a note with what you typed as its title.
4. Below is the editor, with a live Markdown preview and autosave as you type; there is no save button. The Markdown
   reads as it renders (large headings, bold words, a link's words, code in a monospaced font, a checkbox for a to-do)
   while its syntax hides; the syntax comes back where the caret is, so the file stays plain Markdown and there is no
   separate preview mode.
5. Notes link each other as in Notational Velocity, nvALT and Obsidian: `[[Title]]` (or `[[Title|words]]`) reads as
   the title in the link colour, and a ⌘-click or ⌘↩ on it opens that note, making it if there is none yet (such a
   link is muted until then). Typing `[[` lists the notes' titles to pick from. Renaming a note updates the links to
   it in every note, but in locked ones, which Jot says. There are no backlinks.
6. A screenshot or an image pasted (⌘V) or dropped into a note is saved beside the notes and linked from it; the
   note shows each image under the line that links it, and a press on one goes to that line.
7. Notes an AI app wrote carry its name in the list (Claude, Cursor, …); while the app is open, new notes appear
   immediately.
8. A note the user comes back to often can be pinned (⌘K → "Pin", or ⇧⌘P): with nothing typed, pinned notes come
   first under "Pinned", however old, each with a small pin; a search ranks them as any other. A locked note can be
   neither pinned nor unpinned.
9. Jotting something down needs no note open. Double-press and hold ⌥ in any app and say it; or type it in the field
   and press ⌥↩, and the panel stays for the next. It goes where a quick thought belongs: a to-do with its reminder
   when it says a time ("明天 9 点交房租"), else a line of the Inbox note with the time (`- 14:30 buy a keyboard`).
   The footer says where, with Undo.
10. Text selected in any app goes to the Inbox with a shortcut the user records in Settings (off by default): quoted
   under the time and the app it came from ("from Safari"), never read for a time; the notch island confirms it, or
   says nothing was selected. Jot reads the selection through Accessibility, the permission the double press of ⌥
   already has.

## To-dos and reminders

Jot is still a notebook: to-dos live in notes, not in a separate task manager.

- `- [ ] text` in any note is a to-do. Click its checkbox or press ⌘↩ on its line to check it off; it becomes `- [x]`,
  with the completion date at the end of the line: `✅ 2026-11-14`. Checking one off yourself makes no sound: Jot's
  sounds are for what AI apps do (below).
- Writing a time makes it a reminder: `- [ ] 交房租 明天 9:00` ("pay rent tomorrow 9:00"). On save, the relative time
  is replaced by an absolute one in the file: `- [ ] 交房租 ⏰ 2026-11-14 09:00`
  ("tomorrow" stops being true the next day, so the file only stores absolute times; `⏰ YYYY-MM-DD HH:mm` is the same
  form as Obsidian's Reminder plugin). The interface draws it as a time chip.
  Phrases understood: 今天 / 明天 / 后天 (today / tomorrow / the day after tomorrow), 周一 to 周日 (Monday to Sunday),
  下周五 (next Friday), 11月20日 (Nov 20), 20号 (the 20th), 9点 / 9:30 / 下午3点 (9 o'clock / 9:30 / 3 pm),
  半小时后 / 2小时后 (in half an hour / in 2 hours); a date without a time means 9:00. English and Japanese phrases
  work too (`tomorrow 9am`, `next friday`, `明日 9時`).
- A to-do can repeat, simply: `- [ ] 交房租 每月1号` ("pay rent on the 1st of every month") is saved as
  `- [ ] 交房租 ⏰ 2026-12-01 09:00 🔁 every month` (Obsidian Tasks' wording, in English in every language). Every day,
  every weekday, every week (`每周一`, `every monday`), every month, every year; nothing more. Checking one off writes
  the next one right above it, due at its next time (one, however late it was checked); the checked line stays as a
  record. The note shows the rule as a small chip ("↻ 每月"), the to-do view after the time; the time picker's "Remove
  Repeat" takes it off, and removing the time removes it too.
- Changing a time needs no typing: click the time chip in a note or the time in the to-do view, or press ⇧⌘D on a
  to-do ("Reminder Time…" in ⌘K), and a time picker opens: first "In an hour / This evening / Tomorrow morning / Next
  Monday" (past ones are left out), then a calendar and a time, set with ⌘↩; when there is a time, "Remove Reminder".
  A change in a note is one edit that ⌘Z takes back; a reminder whose time changed fires at the new time, and an
  earlier "in 10 minutes" snooze is dropped.
- When it comes due: a system notification on the desktop (the to-do as the title, its note as the body, Jot's own
  soft chime as its sound, which the system's notification settings and Focus govern) with the buttons "Done", "In 10
  Minutes" and "Open"; on the Mac, the notch island also pops out "Reminder · Pay rent", and a click checks it off.
  Reminders missed while the computer slept are merged into one on waking: "You missed 2 reminders".
- The to-do view: typing "todo" (待办 in Chinese, or `/todo`) in the search field lists every open to-do, grouped as
  overdue, today, tomorrow, later and without a time; each shows the note it is in. When the panel has just been
  summoned and nothing is typed yet, the top of the list has a row "3 to-dos today" (or "1 overdue to-do") while
  something is left today or overdue, and none when nothing is due; Return on it opens the to-do view.
- AI apps: say "remind me to send the weekly report on Friday" and the app writes a to-do with a time ("every Friday"
  and it repeats); ask "what do I have to do today" and it lists them; say "move paying rent to Friday" and it changes
  its time.

Not doing: projects, priorities, tag-style contexts, complex recurrence rules, assigning to other people.

## Storage

- Notes are `.md` files in a folder; the file name is the title. The folder is changeable; by default it is `iCloud
  Drive/Jot` where iCloud Drive is on, so notes reach the user's other devices and outlive the Mac without a setup
  step, else `~/Documents/Jot`. A Mac that ran Jot before keeps `~/Documents/Jot`, and the folder chosen on the first
  run is remembered: turning iCloud Drive off or on later never moves Jot.
- YAML frontmatter at the top records the source: `source: claude`, `source: cursor`, `source: "agent:<name>"`. Notes
  the user writes get none, and a `source` the user wrote (a clipped page's URL) still means the user. A locked note
  also has `locked: true` (below), a pinned one `pinned: true`, so a pin travels with the note too.
- Images live in the folder's `attachments` folder, named after their note and when they came in, and a note links to
  them with plain relative Markdown (`![](attachments/…)`), so other editors show them too. The folder is not a note;
  moving the notes into iCloud Drive takes it along. A locked note takes no image. Moving a note to the Trash leaves
  its images (no clean-up yet). Images on the web are not fetched.
- Jot does no syncing of its own; iCloud Drive, Dropbox or Syncthing handle it. Settings can move the notes into
  iCloud Drive in one step (asking first; nothing there is overwritten). A synced folder must never lose a note:
  one iCloud moved off the Mac is still listed and searchable by title, downloads when needed and is read-only till
  then; nothing waits on a download. A note changed on two devices at once shows both versions' choice: keep this
  Mac's, use the other, or keep both.
- Every note has a version history on this Mac: before a change of its text (typed, an AI app's, another device's
  version taken in a conflict) Jot keeps the text it had, at most one version per 10 minutes of typing, always before
  a whole-note rewrite or a restore; versions go after 30 days, and a note keeps at most 50. "Version History…" (⌘K)
  lists them, newest first, with what each has that the note no longer has, shows one read-only, and restores it
  ("Restore This Version"); in the open note that is one edit ⌘Z takes back. A locked note's history can be read,
  not restored. The history is kept outside the notes folder and is not synced: it is a safety net on this Mac, not
  a second copy of the notes.
- Notes from Apple Notes come in from Settings in one step (macOS): every account and folder, each note a Markdown
  file with its date, and importing again adds only the new ones (and brings back one deleted in Jot), changing
  nothing already in Jot. Nothing touches Notes until the user asks. Not imported: locked notes (their text is
  encrypted), images and attachments (a line says one was there), whether a checklist item was ticked (Notes' HTML
  does not say; they come as plain list items), and the folders themselves (Jot's folder is flat; a note keeps its
  Notes folder in its frontmatter).

## MCP for AI apps

`jot-mcp`: a stdio MCP server (Rust) that reads and writes the notes folder directly, so it works whether or not the
app is running.

Its instructions tell the model to search the notes not only when the user asks about them, but also before guessing
at or asking for a fact about the user's own things that the conversation does not give: which machine, its address
or login, an account, an earlier decision. "Check my Ubuntu machine" should find the note with its login before the
model tries usernames. They also say how to change what a note holds: `edit_note` to correct or update a fact where
it is, `append_note` to add something new, `replace_note` only for a whole rewrite the user asked for.

| Tool | What it does |
|---|---|
| `search_notes(query, limit?)` | Searches titles and bodies; returns titles, snippets and modified times |
| `read_note(title)` | Reads a note's full text |
| `recent_notes(limit?)` | Lists the most recently modified notes |
| `create_note(title, body)` | Creates a note, marked with the app's name; fails if the title exists, suggesting `append_note` instead |
| `append_note(title, text)` | Appends a paragraph to the end of an existing note |
| `edit_note(title, old_text, new_text)` | Changes one passage of a note's body: `old_text`, which must occur in it exactly once, becomes `new_text` (empty removes it); the frontmatter is never touched. For correcting a fact in place (a machine's new IP) instead of appending a line that contradicts it; an ordinary write, needing no permission |
| `add_todo(text, due?, note?, repeat?)` | Adds a to-do; `due` is an ISO time, and without `note` it goes to the note "待办" (To-dos); `repeat` (day, weekday, week, month, year) makes it repeat |
| `list_todos(range?)` | Lists open to-dos: `overdue` / `today` / `upcoming` / `all`, with their times and notes |
| `complete_todo(note, text)` | Checks off a to-do (only its checkbox changes; nothing is deleted); a repeating one gets its next one |
| `reschedule_todo(note, text, due)` | Changes the reminder time of an open to-do (only its `⏰` part); `due` is an ISO time or a phrase such as 周五 9点 ("Friday 9 o'clock"), `null` removes the reminder |
| `trash_note(title)` | Moves a note to the system Trash (not a permanent delete); needs the user's permission |
| `replace_note(title, body)` | Rewrites a note's whole body, its frontmatter kept; the note as it was goes to its version history in Jot first; needs the user's permission |

The first version offered no delete or overwrite. Now an AI app may take something away, on two conditions:

- **The user allows it.** Settings → AI Apps → "Allow AI apps to move notes to the Trash and rewrite notes", off by
  default. While off, the two tools are listed but refuse, saying where to turn them on; the change applies to every
  connected app at its next call. The MCP instructions say how the setting stands, and tell the model to use the
  tools only when asked and, before removing many notes at once ("全部清掉"), to list them and ask the user.
- **Nothing is lost.** A note a tool takes away goes to the Trash (`trash_note`), and the user gets it back from
  there; the note as it was before a rewrite (`replace_note`) goes to the note's version history, and the user
  restores it from "Version History…" in Jot. No tool deletes for good.

Notes the user locked stay out of reach of every tool, whatever the setting.

## Locked notes

The user locks a note they want kept as it is (a contract, a password hint, a list they finished): ⌘K → "Lock". A
locked note:

- is read-only in Jot: its header shows a padlock and "Locked" (a click unlocks it, no confirmation, as locking asks
  none), the list shows a small padlock, ⌘K offers "Unlock" instead of "Lock" and no "Rename", ⌃X says to unlock it
  first; its reminders still come due, but the island cannot tick them ("Locked · unlock the note in Jot to check
  this off") and the to-do view says to unlock it;
- can be read, searched and listed by AI apps (marked "locked"), but every tool that changes it refuses ("the user
  unlocks it in Jot first"); there is no tool to unlock one;
- is locked for every other program too: it is macOS's own "Locked" (Finder's Get Info; the `uchg` flag), so the
  system refuses to change, rename, move or delete it, `rm -f` in an AI app's shell included.

The lock travels as `locked: true` in the note, since iCloud Drive does not sync the flag (it clears it when it
uploads the note's new text): Jot puts the flag back on a note that says so, and writes `locked: true` into a note
locked in Finder. Unlocking takes both away; unlocking in Finder alone does not last while the note still says
`locked: true`.

What a lock does not stop, said as it is: the file's owner can clear the flag (Finder, `chflags nouchg`), and so can
any program running as the user that sets out to, or one with administrator rights. The lock guards against
mistakes and against tools that respect it, not against a program determined to change the file.

Setup is one click: Settings → AI Apps lists the AI apps installed on the Mac (Claude Code, Claude, Cursor, VS Code,
Windsurf, Codex, Gemini CLI; Zed by hand) with their state, and connects or disconnects each; `jot-mcp` ships inside
Jot.app. Jot edits only its own entry in each app's configuration, keeps the file as it was before Jot beside it, and
never rewrites a file it cannot parse (it offers the entry to copy instead). Run from a temporary location (opened
from Downloads), it connects nothing and asks to be moved to Applications. Changing the notes folder updates every connected app. For
any other MCP app the page gives the command and the JSON entry to copy; by hand,
`claude mcp add --scope user jot -- <path to jot-mcp> --dir <notes folder>`. The first run's welcome leads there ("Open
Settings"; "Later" summons the panel instead), and the empty list has a "Connect an AI App…" button to it.

A note an AI app creates records which app it was (`source: cursor`, from the name the app gives when it connects), and
the list and the note show that name: "By Cursor". The notch island says what an AI app does on this Mac, by name: a new
note is written and saved ("Claude · Saved to Jot"), and, more lightly, text added to a note, a to-do added, completed or
given a new time, a note rewritten (its old version in its version history) or moved to the Trash; a click on it opens
the note (a rewritten one with its version history), or shows the trashed one in the Trash. Two of these make a short, soft sound as the island says them, quieter than the
reminder's chime: a new note, a bright tap as the island opens on it, and a completed to-do, a softer one as its check
pops in. Everything else an AI app does is silent, and so is everything the user does. Settings › General › Sound
Effects turns them off (on by default), as does the system's "Play user interface sound effects"; the reminders' sound
is the notifications' and stays the system's to govern.

## What the first version does and doesn't do

Does: the macOS desktop (NSH's AppKit backend), resident in the tray (Settings › General › Menu Bar hides its icon:
the summon keys still show the panel, and opening Jot again opens the settings), the floating panel summoned by double-pressing ⌥,
search-to-create, jotting into the Inbox or a to-do without opening a note (said, typed with ⌥↩, or another app's
selection captured), editing with autosave and a local version history, images pasted or dropped into notes, watching the folder for changes, to-dos and desktop reminders, `jot-mcp`
and one-click connection to the AI apps on the Mac, light and dark themes (one chosen for each appearance), locked
notes, (allowed in Settings) AI apps moving notes to the Trash and rewriting them, and importing from Apple Notes.

Not yet: Windows, Linux and phones (the next step, from the same code; due reminders on phones wait for scheduled
notifications in NSH), syncing of its own, tags and nested folders, rich text, scratch blocks and inline calculation.

## Design tone

Modeled on Bear, Things and Raycast's floating panel: restrained, generous whitespace, careful typography; both the
light and dark palettes finely tuned. The panel is about 680×440, with rounded corners, and hides itself when it
loses focus.

## Acceptance

- From pressing the shortcut to being able to type, there is no perceptible delay.
- Saying "save this command to Jot" in Claude Code makes the note appear in the app's list at once, marked "Claude Code".
- Asking "did I save the wifi password in Jot?" in Claude Code, it finds it and reads it out.
- Settings → AI Apps → Connect on Cursor (or any listed app) makes Jot's tools available there after a restart of the
  app, and changing the notes folder moves the connection along.
