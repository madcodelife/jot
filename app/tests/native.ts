// The stand-ins every test gives `jot/native`, so no test reaches the machine's own Jot: the double press stands in as
// granted, nothing reads or writes `~/Library/Application Support/Jot` (the AI apps' setting, `ai.json`, their
// activity log, `activity.jsonl`, and the notes' version history, `history/`: none is kept), the system lets apps play
// interface sounds, whatever this Mac's setting, nothing asks Apple Notes for the user's notes (the import is there,
// and fails), and nothing reads the selection of the app in front (no ⌘C is posted to it): nothing is selected. A test
// that needs one of these spreads its own after them (app/tests/island.test.tsx gives a log of its own,
// app/tests/history.test.tsx a history).
export const STAND_INS = {
  "Summon.isTrusted": true,
  "Summon.requestTrust": null,
  "Permissions.show": null,
  "Permissions.update": null,
  "Permissions.hide": null,
  "Summon.onDoubleTap": null,
  "Summon.onAppKey": null,
  "AiAccess.allowsTrashAndRewrite": false,
  "AiAccess.set": null,
  "ActivityLog.path": null,
  "VersionHistory.path": null,
  "SoundEffects.systemAllows": true,
  "AppleNotes.available": true,
  "AppleNotes.import": async () => {
    throw new Error("not in tests");
  },
  "Capture.selection": async () => null,
};

/** What `pastWelcome` needs of an opened app. */
type Opened = {
  storage(): Record<string, string>;
  waitFor(selector: string, options?: { timeout?: number | null } | null): Promise<void>;
  press(selector: string): Promise<void>;
};

/**
 * The opened app past the first run's welcome (app/ui/Welcome.tsx): its "Later" summons the panel the tests start
 * from. A run that stored `jot.welcomed` before it opened has no welcome.
 */
export async function pastWelcome<A extends Opened>(opening: Promise<A>, storage: Record<string, string> = {}): Promise<A> {
  const app = await opening;
  if (storage["jot.welcomed"]) return app;
  await app.waitFor("id:welcome-later");
  await app.press("id:welcome-later");
  return app;
}
