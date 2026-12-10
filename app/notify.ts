// The permission to show the reminders' notifications. Jot asks for it as the
// user writes a reminder in a note (app/ui/Paper.tsx) and, failing that, as one
// comes due (App.tsx, `remind`): a reminder an AI app added through `jot-mcp`,
// or one written in another editor or on another Mac, never passes through the
// editor, and without the permission its notification would not show.
import { Notifications } from "nsh";

/** The one ask of this run: the system's prompt at most once, however many reminders want it. */
let asked: Promise<void> | null = null;

/**
 * Asks for the permission when the system has not been asked yet, and settles once it is decided (at once when it
 * already was). It never rejects: without the permission, or on a platform with none, the notifications just do not
 * show.
 */
export function askToNotify(): Promise<void> {
  asked ??= Notifications.permission()
    .then((state) => (state === "default" ? Notifications.requestPermission() : state))
    .then(
      () => undefined,
      () => undefined,
    );
  return asked;
}
