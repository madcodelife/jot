// Jotting something down without opening a note, headless. ⌥↩ in the
// panel's field files what is typed as a spoken quick note is (a line of
// the inbox, or a to-do when it says a time), clears the field and keeps the
// panel, and the footer says where with Undo, which takes exactly that line
// back. The capture shortcut, recorded in the settings, files the text
// selected in another app in the inbox, quoted under the time and the
// app's name (`fileCapture`; the selection itself is the platform's).
import { expect, open, test } from "nsh/test";
import { Capture, Notes } from "jot/native";
import { fileCapture } from "../quicknote";
import { canonicalKeystroke, keystrokeOf } from "../ui/tokens";
import { STAND_INS, pastWelcome } from "./native";

const folder = (name: string) => `/tmp/jot-capture-${name}-${Date.now()}-${Math.floor(Math.random() * 1e6)}`;

const openJot = (dir: string, storage: Record<string, string> = {}, platform: "macos" | "linux" = "macos") =>
  pastWelcome(open("../App.tsx", {
    platform,
    width: 1200,
    height: 800,
    reducedMotion: true,
    locale: "zh-CN",
    localeSettings: { hourCycle: "h23" },
    storage: { "jot.dir": dir, ...storage },
    modules: { "jot/native": { ...STAND_INS } },
  }), storage);

/** `HH:mm` now, as an inbox line starts. */
const hhmm = () => {
  const d = new Date();
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
};

test("⌥↩ files the query in the inbox, clears the field, keeps the panel; Undo takes the line back", async () => {
  const dir = folder("inbox");
  new Notes(dir).create("收件箱", "- 08:00 旧的一条\n");
  const app = await openJot(dir);
  await app.waitFor("id:search");
  await app.type("id:search", "买一个新键盘");
  await app.waitFor("id:row:create");

  const before = hhmm();
  await app.keyboard.press("alt+enter");
  await app.waitFor("id:filed-bar");
  const body = new Notes(dir).read("收件箱")?.body ?? "";
  expect([`- 08:00 旧的一条\n\n- ${before} 买一个新键盘\n`, `- 08:00 旧的一条\n\n- ${hhmm()} 买一个新键盘\n`]).toContain(body);
  expect(app.value("id:search")).toBe("");
  expect(app.texts()).toContain("已记进收件箱");
  expect(app.shows("id:panel")).toBe(true);
  expect(app.shows("id:filed-undo")).toBe(true);

  // ⌘Z: the line goes, and what was typed comes back to the field.
  await app.keyboard.press("mod+z");
  await app.waitUntil(() => !app.shows("id:filed-bar"));
  expect(new Notes(dir).read("收件箱")?.body).toBe("- 08:00 旧的一条\n");
  expect(app.value("id:search")).toBe("买一个新键盘");
  app.dispose();
});

test("⌥↩ files a query that says a time as a to-do with its reminder; Undo takes the to-do back", async () => {
  const dir = folder("todo");
  const app = await openJot(dir);
  await app.waitFor("id:search");
  await app.type("id:search", "明天上午9点交房租");
  await app.keyboard.press("alt+enter");
  await app.waitFor("id:filed-bar");
  const notes = new Notes(dir);
  expect(notes.read("待办")?.body ?? "").toMatch(/^- \[ \] 交房租 ⏰ \d{4}-\d\d-\d\d 09:00\n$/);
  expect(notes.read("收件箱")).toBeNull();
  expect(app.texts().some((text) => text.startsWith("已加待办 · "))).toBe(true);
  expect(app.value("id:search")).toBe("");

  // The footer's Undo: the to-do goes, and the note the filing made with it.
  await app.press("id:filed-undo");
  await app.waitUntil(() => !app.shows("id:filed-bar"));
  expect(new Notes(dir).read("待办")).toBeNull();
  app.dispose();
});

test("Undo leaves a line the user changed meanwhile, and says so", async () => {
  const dir = folder("changed");
  const app = await openJot(dir);
  await app.waitFor("id:search");
  await app.type("id:search", "给猫买粮");
  await app.keyboard.press("alt+enter");
  await app.waitFor("id:filed-bar");
  const notes = new Notes(dir);
  const edited = (notes.read("收件箱")?.body ?? "").replace("给猫买粮", "给猫买罐头");
  notes.write("收件箱", edited);
  await app.press("id:filed-undo");
  await app.waitFor("text:没能撤销：笔记已经改过了。");
  expect(new Notes(dir).read("收件箱")?.body).toBe(edited);
  app.dispose();
});

test("⌥↩ in the to-do view, or with nothing typed, files nothing", async () => {
  const dir = folder("none");
  const app = await openJot(dir);
  await app.waitFor("id:search");
  await app.keyboard.press("alt+enter");
  await app.type("id:search", "待办");
  await app.keyboard.press("alt+enter");
  await app.wait(100);
  expect(app.shows("id:filed-bar")).toBe(false);
  expect(new Notes(dir).list()).toHaveLength(0);
  expect(app.value("id:search")).toBe("待办");
  app.dispose();
});

test("the New row names ⌥↩ in the footer and its actions", async () => {
  const dir = folder("discover");
  const app = await openJot(dir);
  await app.waitFor("id:search");
  await app.type("id:search", "周末去爬山");
  await app.waitFor("id:footer-file");
  expect(app.texts()).toContain("记进收件箱");
  await app.keyboard.press("mod+k");
  await app.waitFor("id:action:file");
  // From the action panel it files as ⌥↩ does.
  await app.press("id:action:file");
  await app.waitFor("id:filed-bar");
  expect(new Notes(dir).read("收件箱")?.body ?? "").toContain(" 周末去爬山");
  app.dispose();
});

// The recorder hears the keys as a focused view does (`onKeyDown`); the headless macOS platform sends a pressed key to
// the app's shortcuts and inputs only, the Linux one to a focused view too, so this runs as Linux (its keys are
// written as words, and its fallback shortcut is Super+J).
test("the capture shortcut is off until recorded in Settings › Summon & Shortcuts, and Delete turns it off", async () => {
  const dir = folder("settings");
  const app = await openJot(dir, {}, "linux");
  await app.waitFor("id:search");
  await app.keyboard.press("mod+,");
  await app.waitFor("id:settings");
  await app.press("id:settings-tab:summon");
  await app.waitFor("id:settings-capture");
  expect(app.texts()).toContain("收录选中的文字");
  expect(app.texts()).toContain("录制快捷键");
  expect(app.storage()["jot.capture.shortcut"]).toBeUndefined();

  await app.press("id:settings-capture");
  await app.waitFor("text:请按下快捷键");
  // A key without Ctrl, Alt or Super is no shortcut: the recorder still waits.
  await app.keyboard.press("shift+c");
  await app.wait(50);
  expect(app.shows("text:请按下快捷键")).toBe(true);
  await app.keyboard.press("ctrl+alt+c");
  await app.waitUntil(() => app.storage()["jot.capture.shortcut"] === "ctrl+alt+c");
  expect(app.texts()).toContain("Ctrl+Alt+C");

  // Escape stops waiting and keeps it.
  await app.press("id:settings-capture");
  await app.waitFor("text:请按下快捷键");
  await app.keyboard.press("escape");
  await app.waitFor("text:Ctrl+Alt+C");
  expect(app.storage()["jot.capture.shortcut"]).toBe("ctrl+alt+c");

  // Delete turns it off.
  await app.press("id:settings-capture");
  await app.waitFor("text:请按下快捷键");
  await app.keyboard.press("backspace");
  await app.waitUntil(() => app.storage()["jot.capture.shortcut"] === undefined);
  expect(app.texts()).toContain("录制快捷键");
  app.dispose();
});

test("a stored capture shortcut shows as its keys", async () => {
  const app = await openJot(folder("stored"), { "jot.capture.shortcut": "cmd+shift+s" });
  await app.waitFor("id:search");
  await app.keyboard.press("mod+,");
  await app.press("id:settings-tab:summon");
  await app.waitFor("id:settings-capture");
  expect(app.texts()).toContain("⇧⌘S");
  app.dispose();
});

test("a key pressed in the recorder is a shortcut only with ⌃, ⌥ or ⌘, named by the physical key", () => {
  const mods = (m: Partial<{ control: boolean; alt: boolean; shift: boolean; platform: boolean }>) => ({ control: false, alt: false, shift: false, platform: false, ...m });
  expect(keystrokeOf({ key: "ç", code: "KeyC", modifiers: mods({ control: true, alt: true }) })).toBe("ctrl+alt+c");
  expect(keystrokeOf({ key: "S", code: "KeyS", modifiers: mods({ shift: true, platform: true }) })).toBe("shift+cmd+s");
  expect(keystrokeOf({ key: "1", code: "Digit1", modifiers: mods({ alt: true }) })).toBe("alt+1");
  expect(keystrokeOf({ key: "F5", code: "F5", modifiers: mods({ control: true }) })).toBe("ctrl+f5");
  expect(keystrokeOf({ key: " ", code: "Space", modifiers: mods({ alt: true }) })).toBe("alt+space");
  expect(keystrokeOf({ key: "c", code: "", modifiers: mods({ control: true }) })).toBe("ctrl+c");
  expect(keystrokeOf({ key: "C", code: "KeyC", modifiers: mods({ shift: true }) })).toBeNull();
  expect(keystrokeOf({ key: "Alt", code: "AltLeft", modifiers: mods({ alt: true }) })).toBeNull();
  // Jot's own fallback shortcut, however it is written, is the same keys the recorder makes of it.
  expect(canonicalKeystroke("Control+Option+J")).toBe("ctrl+alt+j");
  expect(canonicalKeystroke("super+j")).toBe("cmd+j");
  expect(canonicalKeystroke("shift+cmd+s")).toBe(keystrokeOf({ key: "S", code: "KeyS", modifiers: mods({ shift: true, platform: true }) }));
});

test("captured text goes to the inbox quoted under the time and the app, never read for a time", () => {
  const n = new Notes(folder("captured"));
  const at = new Date(2026, 10, 28, 14, 30);
  const filed = fileCapture(n, { text: "明天 9 点开会\r\n\n  - [ ] 不是待办\n", app: "Safari" }, { inbox: "收件箱", from: "来自 Safari", now: at });
  expect(filed).toMatchObject({ kind: "inbox", text: "明天 9 点开会", note: "收件箱" });
  expect(n.read("收件箱")?.body).toBe("- 14:30 来自 Safari\n  > 明天 9 点开会\n  >\n  >   - [ ] 不是待办\n");
  expect(n.todos()).toHaveLength(0);

  // Without an app (Jot's own selection), the time alone heads it; blank text files nothing.
  fileCapture(n, { text: "第二段", app: null }, { inbox: "收件箱", from: null, now: at });
  expect(n.read("收件箱")?.body).toContain("\n\n- 14:30\n  > 第二段\n");
  expect(fileCapture(n, { text: " \n ", app: "Safari" }, { inbox: "收件箱", from: "来自 Safari", now: at })).toBeNull();
  expect(Capture.entry("a", "09:00", "from Notes")).toBe("- 09:00 from Notes\n  > a");
});
