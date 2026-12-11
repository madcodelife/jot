// The permission to show the reminders' notifications. Jot asks for it as the
// user writes a reminder in a note (app/ui/Paper.tsx) and, failing that, as one
// comes due (App.tsx, `remind`): a reminder an AI app added through `jot-mcp`,
// or one written in another editor or on another Mac, never passes through the
// editor, and without the permission its notification would not show. The
// settings' Reminders page says what the system allows and leads to it
// (app/ui/Settings.tsx): macOS's Notifications page takes no app dragged in, so
// it opens Jot's own page there, where the switch is.
import { Notifications, signal } from "nsh";

/** What the system lets Jot do with notifications: `"default"` (not asked yet), `"granted"`, `"denied"` or `"unavailable"`. */
export type NotifyPermission = Awaited<ReturnType<typeof Notifications.permission>>;

/** The permission as last read (`readNotifyPermission`); null before the first read, or when it could not be read. */
export const notifyPermission = signal<NotifyPermission | null>(null);

/** Jot's page in System Settings › Notifications (macOS opens the app's own page from its bundle identifier, nsh.json's `id`). */
export const NOTIFICATIONS_URL = "x-apple.systempreferences:com.apple.Notifications-Settings.extension?id=com.madcodelife.jot";

/** Reads the permission again into `notifyPermission`: the user may have changed it in System Settings meanwhile. */
export async function readNotifyPermission(): Promise<void> {
  try {
    notifyPermission.set(await Notifications.permission());
  } catch {
    notifyPermission.set(null);
  }
}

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
      (state) => void notifyPermission.set(state),
      () => undefined,
    );
  return asked;
}

/** The settings' "Allow Notifications": the system's prompt, whatever was asked before in this run, then the answer read. */
export async function requestNotify(): Promise<void> {
  try {
    notifyPermission.set(await Notifications.requestPermission());
  } catch {
    await readNotifyPermission();
  }
}
