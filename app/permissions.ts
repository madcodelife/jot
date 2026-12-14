// The permissions window (jot/native's `Permissions`, AppKit's own): beside System Settings, it
// lists what Jot needs of the system, Accessibility (the double press of ⌥, capturing the
// selection) and notifications (the reminders), each granted or with a button that switches
// System Settings to its pane. Accessibility's list takes an app dragged in, so pressing its
// button also has a hand carry Jot's icon into the list; notifications' page lists only the apps
// that asked, so its button asks first, and opens Jot's own page there once the system has an
// answer. While the window shows, the states are read again every second, as they change in
// System Settings, outside Jot.
import { openUrl } from "nsh";
import { t } from "nsh/i18n";
import { Permissions, Summon, type PermissionsView } from "jot/native";
import { NOTIFICATIONS_URL, notifyPermission, readNotifyPermission, requestNotify } from "./notify";
import { T } from "./ui/tokens";

/** A permission the window lists. */
export type PermissionId = "accessibility" | "notifications";

/** System Settings' Accessibility pane. */
export const ACCESSIBILITY_URL = "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";

/** The window's poll of the states while it shows, the row chosen, and what the window says now. */
let poll: ReturnType<typeof setInterval> | null = null;
let selected: PermissionId = "accessibility";
let shown = "";

/**
 * What the window says, from the states now: the hand carries the icon while Accessibility is chosen and not
 * granted.
 */
function view(): PermissionsView {
  const trusted = Summon.isTrusted();
  const notify = notifyPermission();
  return {
    title: t("permissions.title"),
    hint: t("permissions.drag"),
    granted: t("permissions.granted"),
    selected,
    carry: selected === "accessibility" && !trusted,
    rows: [
      {
        id: "accessibility",
        symbol: "accessibility",
        title: t("permissions.accessibility.title"),
        detail: t("permissions.accessibility.detail", { key: T.keys.summonCaps[0] }),
        granted: trusted,
        action: t("permissions.grant"),
      },
      {
        id: "notifications",
        symbol: "bell.badge",
        title: t("permissions.notifications.title"),
        detail: t("permissions.notifications.detail"),
        granted: notify === "granted",
        action: notify === "default" ? t("permissions.allow") : t("permissions.grant"),
      },
    ],
  };
}

/** Says the states in the window, if what it says changed. */
async function refresh() {
  await readNotifyPermission();
  const next = view();
  const text = JSON.stringify(next);
  if (text === shown) return;
  shown = text;
  Permissions.update(next);
}

/** Switches System Settings to `id`'s pane: notifications not asked yet asks instead, which lists Jot there. */
function openPane(id: PermissionId) {
  if (id === "accessibility") void openUrl(ACCESSIBILITY_URL).catch(() => {});
  else if (notifyPermission() === "default") void requestNotify().then(refresh);
  else void openUrl(NOTIFICATIONS_URL).catch(() => {});
}

/** A press in the window: a row or its button chooses it and switches System Settings to it; or its close button. */
function press(id: string) {
  if (id === "close") {
    if (poll !== null) clearInterval(poll);
    poll = null;
    shown = "";
    return;
  }
  if (id !== "accessibility" && id !== "notifications") return;
  selected = id;
  void refresh();
  openPane(id);
}

/**
 * Opens the permissions window beside System Settings on `focus` (the settings' and the tray's buttons say which),
 * and switches System Settings to its pane; without one, on the first permission not granted.
 */
export async function openPermissions(focus?: PermissionId) {
  await readNotifyPermission();
  selected = "accessibility";
  const first = focus ?? (view().rows.find((row) => !row.granted)?.id as PermissionId | undefined) ?? "accessibility";
  selected = first;
  const now = view();
  shown = JSON.stringify(now);
  Permissions.show(now, press);
  if (poll === null) poll = setInterval(() => void refresh(), 1000);
  openPane(first);
}
