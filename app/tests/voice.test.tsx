// Dictation, headless: `nsh-extra`'s fake recognizer stands in for the
// microphone (`hear` says the transcript so far, `endSpeech` ends the session).
// The panel's microphone types into the search field and Escape takes it
// back; the note's microphone types at its caret and saves the final words;
// a quick note is filed as a to-do when it says a time, else in the inbox
// (the filing is a pure function: the double press held is native, so the
// test calls what its end calls). Simplified Chinese, Jot's reference copy.
// The input source is a stand-in too (`InputSource.language`, Pinyin unless a
// test says otherwise); which language a session listens for is a pure
// function, tested alone.
import { expect, open, test } from "nsh/test";
import { Notes } from "jot/native";
import { fileQuickNote, todoText } from "../quicknote";
import { chooseSpeechLang, inputSpeechLang, nextSpeechLang, speechLangMark } from "../speechlang";
import { joinSpoken } from "../spoken";
import { STAND_INS, pastWelcome } from "./native";

/** A fresh, empty notes folder. */
const folder = (name: string) => `/tmp/jot-voice-${name}-${Date.now()}-${Math.floor(Math.random() * 1e6)}`;

const openJot = async (
  dir: string,
  storage: Record<string, string> = {},
  options: { input?: string | null; locale?: string; languages?: string[]; appKey?: (key: string) => void } = {},
) => {
  const app = await pastWelcome(open("../App.tsx", {
    platform: "macos",
    width: 1200,
    height: 800,
    reducedMotion: true,
    locale: options.locale ?? "zh-CN",
    localeSettings: { hourCycle: "h23", ...(options.languages ? { languages: options.languages } : {}) },
    storage: { "jot.dir": dir, ...storage },
    modules: {
      "jot/native": {
        ...STAND_INS,
        "Summon.onDoubleTapHold": null,
        "InputSource.language": options.input === undefined ? "zh-Hans" : options.input,
        ...(options.appKey ? { "Summon.onAppKey": options.appKey } : {}),
      },
    },
  }), storage);
  // The apps a test opens share the fake recognizer: this one's sessions are those after what it found.
  heardBefore.set(app, (await requests(app)).length);
  return app;
};

type JotApp = Awaited<ReturnType<typeof open>>;

/** `nsh-extra`'s fake recognizer, in place of the microphone. */
const SPEECH = "nsh-extra/speech";
/** The sessions the fake recognizer was asked for, every app's, in order. */
const requests = async (app: JotApp) => (await app.fake(SPEECH, "requests")) as { lang: string; interim: boolean }[];
/** How many sessions had been asked for when each app opened. */
const heardBefore = new WeakMap<JotApp, number>();
/** The user says `text`, the whole transcript so far. */
const hear = (app: JotApp, text: string) => app.fake(SPEECH, "hear", [text]);
/** The session ends: with `error`, or as when the user stops. */
const endSpeech = (app: JotApp, error?: string) => app.fake(SPEECH, "end", error === undefined ? [] : [error]);

/** The session the app started last, once it has started `count`. */
const started = async (app: JotApp, count: number) => {
  const before = heardBefore.get(app) ?? 0;
  for (let tries = 0; ; tries++) {
    const own = (await requests(app)).slice(before);
    if (own.length === count) return own[count - 1];
    if (tries === 50) throw new Error(`${own.length} speech sessions started, not ${count}`);
    await app.wait(100);
  }
};

test("the field's microphone: the words appear as they are heard, stay when it ends, and Return makes the note", async () => {
  const dir = folder("field");
  const app = await openJot(dir);
  await app.waitFor("id:voice-mic");

  await app.press("id:voice-mic");
  await app.waitFor("id:voice-pulse");
  expect(await started(app, 1)).toMatchObject({ lang: "zh-CN", interim: true });

  await hear(app, "京都的");
  expect(app.value("id:search")).toBe("京都的");
  await hear(app, "京都的拉面");
  expect(app.value("id:search")).toBe("京都的拉面");

  await endSpeech(app);
  await app.waitUntil(() => !app.shows("id:voice-pulse"));
  expect(app.value("id:search")).toBe("京都的拉面");

  await app.submit("id:search");
  await app.waitFor("id:paper-title");
  expect(new Notes(dir).read("京都的拉面")).not.toBeNull();
  app.dispose();
});

test("Escape while dictating into the field puts back what was typed, and the panel stays", async () => {
  const app = await openJot(folder("escape"));
  await app.waitFor("id:voice-mic");
  await app.type("id:search", "旧");

  await app.press("id:voice-mic");
  await started(app, 1);
  await hear(app, "新的");
  expect(app.value("id:search")).toBe("旧新的");

  await app.keyboard.press("escape");
  await app.waitUntil(() => app.value("id:search") === "旧");
  expect(app.shows("id:voice-pulse")).toBe(false);
  expect(app.shows("id:panel")).toBe(true);
  app.dispose();
});

test("a failed session says why in the footer and keeps the field as it was", async () => {
  const app = await openJot(folder("denied"));
  await app.waitFor("id:voice-mic");
  await app.type("id:search", "旧");
  await app.press("id:voice-mic");
  await started(app, 1);
  await endSpeech(app, "not-allowed");
  await app.waitFor("id:notice");
  expect(app.texts()).toContain("没有麦克风或语音识别权限");
  expect(app.value("id:search")).toBe("旧");
  app.dispose();
});

test("the note's microphone types at the caret, and the final words are saved", async () => {
  const dir = folder("editor");
  new Notes(dir).create("周记", "第一行");
  const app = await openJot(dir);
  await app.waitFor("id:search");
  await app.type("id:search", "周记");
  await app.waitFor("id:row:周记");
  await app.submit("id:search");
  await app.waitFor("id:paper-mic");

  await app.press("id:paper-mic");
  await app.waitFor("id:paper-listening");
  await started(app, 1);
  await app.waitFor("id:paper-lang");
  await hear(app, "今天很开心");
  await endSpeech(app);
  await app.waitUntil(() => !app.shows("id:paper-listening"));
  await app.waitUntil(() => (new Notes(dir).read("周记")?.body ?? "").includes("今天很开心"));
  const body = new Notes(dir).read("周记")!.body;
  expect(body).toContain("第一行");
  expect(body.replace("第一行", "")).toBe("今天很开心");
  app.dispose();
});

// The field has the focus nearly always, and a focused input reports no key to the views around it: the panel hears ⌥
// from the native side (`Summon.onAppKey`), which hears Jot's windows whatever has the focus. A stand-in's arguments
// reach the test as JSON, without the listener, so what it does with the keys is the native side's test
// (`src/summon.rs`, `app_keys`) and the app's; here, that the panel asks for ⌥.
test("the panel listens for ⌥ in Jot's windows, whatever has the focus there", async () => {
  const asked: string[] = [];
  const app = await openJot(folder("hold"), {}, { appKey: (key) => void asked.push(key) });
  await app.waitFor("id:search");
  await app.waitUntil(() => asked.length > 0);
  expect(asked).toEqual(["option"]);
  app.dispose();
});

test("the settings' Voice page: holding ⌥ to talk is on, and turning it off is kept", async () => {
  const app = await openJot(folder("settings"));
  await app.waitFor("id:search");
  await app.keyboard.press("mod+,");
  await app.press("id:settings-tab:voice");
  await app.waitFor("id:settings-voice");
  expect(app.texts()).toContain("按住 ⌥ 说话");
  expect(app.texts()).toContain("跟随当前输入法");
  await app.press("id:settings-voice-hold");
  await app.waitUntil(() => app.storage()["jot.voice.hold"] === "0");
  app.dispose();
});

test("a quick note with a time is a to-do with its reminder; the lead-in and the phrase go", () => {
  const n = new Notes(folder("quick-todo"));
  const filed = fileQuickNote(n, "明天上午9点提醒我交房租", { inbox: "收件箱", when: { locale: "zh-Hans" }, now: new Date() });
  expect(filed).toMatchObject({ kind: "todo", text: "交房租" });
  expect(n.read("待办")?.body ?? "").toMatch(/- \[ \] 交房租 ⏰ \d{4}-\d\d-\d\d 09:00/);
  expect(n.read("收件箱")).toBeNull();
});

test("a quick note that says a rule is a repeating to-do", () => {
  const n = new Notes(folder("quick-repeat"));
  const filed = fileQuickNote(n, "每天早上8点提醒我吃药", { inbox: "收件箱", when: { locale: "zh-Hans" }, now: new Date() });
  expect(filed).toMatchObject({ kind: "todo", text: "吃药" });
  expect(filed.kind === "todo" ? filed.label : "").toMatch(/ · 每天$/);
  expect(n.read("待办")?.body ?? "").toMatch(/^- \[ \] 吃药 ⏰ \d{4}-\d\d-\d\d 08:00 🔁 every day\n$/);
  expect(n.todos()[0]?.repeat).toBe("day");
});

test("a quick note without a time is a line of the inbox, with when it was said", () => {
  const n = new Notes(folder("quick-inbox"));
  const at = new Date(2026, 10, 14, 8, 5);
  fileQuickNote(n, "买一个新键盘", { inbox: "收件箱", when: { locale: "zh-Hans" }, now: at });
  fileQuickNote(n, "给猫买粮", { inbox: "收件箱", when: { locale: "zh-Hans" }, now: at });
  const body = n.read("收件箱")?.body ?? "";
  expect(body).toContain("- 08:05 买一个新键盘");
  expect(body).toContain("- 08:05 给猫买粮");
  expect(n.todos()).toHaveLength(0);
});

test("spoken words join what is there as typed: a space between Latin words, none in CJK", () => {
  expect(joinSpoken("buy", "milk")).toBe("buy milk");
  expect(joinSpoken("buy ", "milk")).toBe("buy milk");
  expect(joinSpoken("旧", "新的")).toBe("旧新的");
  expect(joinSpoken("Jot", "笔记")).toBe("Jot笔记");
  expect(joinSpoken("", "hello")).toBe("hello");
  expect(todoText("明天，交房租。", 0, 2)).toBe("交房租");
  expect(todoText("remind me to call mom tomorrow", 22, 30)).toBe("call mom");
});

test("English shown, Pinyin typed: the session listens for Chinese; an English layout falls back to the user's languages", async () => {
  const pinyin = await openJot(folder("lang-pinyin"), {}, { locale: "en-CN", languages: ["en-CN", "zh-Hans-CN"], input: "zh-Hans" });
  await pinyin.waitFor("id:voice-mic");
  await pinyin.press("id:voice-mic");
  expect((await started(pinyin, 1)).lang).toBe("zh-CN");
  pinyin.dispose();

  const abc = await openJot(folder("lang-abc"), {}, { locale: "en-CN", languages: ["en-CN", "zh-Hans-CN"], input: "en" });
  await abc.waitFor("id:voice-mic");
  await abc.press("id:voice-mic");
  expect((await started(abc, 1)).lang).toBe("en-CN");
  abc.dispose();
});

test("a language chosen in the settings wins over the input source", async () => {
  const app = await openJot(folder("lang-chosen"), { "jot.voice.language": "ja-JP" });
  await app.waitFor("id:voice-mic");
  await app.press("id:voice-mic");
  expect((await started(app, 1)).lang).toBe("ja-JP");
  app.dispose();
});

test("the language tag switches while listening: the session restarts in the next language, the words stay, and the run remembers it", async () => {
  const app = await openJot(folder("lang-switch"));
  await app.waitFor("id:voice-mic");
  await app.press("id:voice-mic");
  expect((await started(app, 1)).lang).toBe("zh-CN");
  await app.waitFor("id:voice-lang");
  expect(app.texts()).toContain("中");
  await hear(app, "会议改到");

  await app.press("id:voice-lang");
  expect((await started(app, 2)).lang).toBe("en-US");
  await app.waitUntil(() => app.texts().includes("EN"));
  expect(app.value("id:search")).toBe("会议改到");
  await hear(app, "Friday");
  expect(app.value("id:search")).toBe("会议改到Friday");

  // ⌘L: the next one, the words kept again.
  await app.keyboard.press("mod+l");
  expect((await started(app, 3)).lang).toBe("ja-JP");
  await hear(app, "です");
  expect(app.value("id:search")).toBe("会议改到Fridayです");

  await endSpeech(app);
  await app.waitUntil(() => !app.shows("id:voice-pulse"));
  expect(app.value("id:search")).toBe("会议改到Fridayです");

  // The next session starts in the language switched to; the settings still say "auto".
  await app.clear("id:search");
  await app.press("id:voice-mic");
  expect((await started(app, 4)).lang).toBe("ja-JP");
  expect(app.storage()["jot.voice.language"]).toBeUndefined();
  await app.keyboard.press("escape");
  app.dispose();
});

test("the speech language: switched, chosen, the input source's, the user's languages, then Jot's", () => {
  const base = { choice: "auto" as const, switched: null, input: null, languages: [] as string[], shown: "en" as const };
  // The reported case: English system first, Chinese second, typing with WeType's Pinyin.
  expect(chooseSpeechLang({ ...base, input: "zh-Hans", languages: ["en-CN", "zh-Hans-CN"] })).toBe("zh-CN");
  expect(chooseSpeechLang({ ...base, input: "zh-Hant", languages: ["en-US"] })).toBe("zh-TW");
  expect(chooseSpeechLang({ ...base, input: "yue-Hant", languages: ["en-US"] })).toBe("zh-HK");
  expect(chooseSpeechLang({ ...base, input: "ja", languages: ["en-US"] })).toBe("ja-JP");
  // An English layout, or none read: the first of the user's languages with a region, whichever Jot shows.
  expect(chooseSpeechLang({ ...base, input: "en", languages: ["en-CN", "zh-Hans-CN"] })).toBe("en-CN");
  expect(chooseSpeechLang({ ...base, languages: ["fr-FR", "zh-Hant-HK"], shown: "en" })).toBe("zh-HK");
  expect(chooseSpeechLang({ ...base, input: "fr", languages: ["ja"], shown: "ja" })).toBe("ja-JP");
  expect(chooseSpeechLang({ ...base, languages: [], shown: "zh-Hans" })).toBe("zh-CN");
  // Chosen in the settings, or switched to while listening.
  expect(chooseSpeechLang({ ...base, choice: "en-US", input: "zh-Hans" })).toBe("en-US");
  expect(chooseSpeechLang({ ...base, choice: "en-US", switched: "ja-JP", input: "zh-Hans" })).toBe("ja-JP");

  expect(inputSpeechLang("zh-Hans")).toBe("zh-CN");
  expect(inputSpeechLang("zh-Hant-HK")).toBe("zh-HK");
  expect(inputSpeechLang("en")).toBeNull();
  expect(["zh-CN", "en-US", "ja-JP", "zh-TW"].map(nextSpeechLang)).toEqual(["en-US", "ja-JP", "zh-TW", "zh-CN"]);
  expect(nextSpeechLang("en-CN")).toBe("ja-JP");
  expect(["zh-CN", "en-GB", "ja-JP", "zh-TW", "zh-HK"].map(speechLangMark)).toEqual(["中", "EN", "日", "繁", "粵"]);
});
