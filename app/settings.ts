// Jot's settings: each a signal, kept in NSH's Storage under its own key
// (`jot.*`), and applied the moment it changes: the language (`setLocale`),
// the appearance and the themes (one for light, one for dark), the reminders' channels and their default
// time, dictation's hold key and language, Jot's sound effects, its icon in the menu bar, and the
// shortcut that captures the selection of any app. The notes folder is the store's (`jot.dir`, `app/store.ts`).
// Whether AI apps may move notes to the Trash and rewrite them lives in a file `jot-mcp` reads too (`AiAccess`).
import { batch, signal, Storage, untracked } from "nsh";
import { setLocale } from "nsh/i18n";
import { AiAccess } from "jot/native";
import { applyAppearance, applyTheme, RETIRED, themeFromStored, type Appearance, type Mode, type ThemeName } from "./ui/themes";
import { LANGUAGES, shownLanguage, type Language } from "./i18n";

/** "system": the user's language; otherwise one of Jot's. */
export type LanguageChoice = "system" | Language;

/** The settings' storage keys. */
export const KEYS = {
  language: "jot.language",
  appearance: "jot.appearance",
  /** The light appearance's theme (the one theme earlier versions kept). */
  theme: "jot.theme",
  /** The dark appearance's theme; absent, it is the stored `jot.theme`. */
  darkTheme: "jot.theme.dark",
  notifications: "jot.notifications",
  island: "jot.island",
  defaultTime: "jot.defaultTime",
  holdToTalk: "jot.voice.hold",
  speechLanguage: "jot.voice.language",
  soundEffects: "jot.soundEffects",
  captureShortcut: "jot.capture.shortcut",
  menuBarIcon: "jot.menuBarIcon",
} as const;

/** The language Jot shows in. */
export const language = signal<LanguageChoice>("system");
/** Light, dark, or the system's. */
export const appearance = signal<Appearance>("system");
/** The theme of each appearance: `light` in light, `dark` in dark. */
export const themes = { light: signal<ThemeName>("default"), dark: signal<ThemeName>("default") } as const;
/** Due to-dos show a system notification. */
export const notificationsOn = signal(true);
/** Due to-dos and Claude's notes show at the notch (macOS). */
export const islandOn = signal(true);
/** Holding ⌥ dictates (in the panel and the note), and a double press held does anywhere (macOS). */
export const holdToTalk = signal(true);
/** Jot plays its sound effects (a to-do ticked: `app/sounds.ts`); the reminders' notifications sound as the system says. */
export const soundEffectsOn = signal(true);
/** Jot's icon shows in the menu bar. Hidden, the summon keys still show the panel, and opening Jot again opens the settings (App.tsx). */
export const menuBarIconOn = signal(true);
/** The language dictation listens for: "auto" follows the input source (`app/speechlang.ts`), else one of `SPEECH_LANGUAGES`. */
export const speechLanguage = signal<SpeechLanguageChoice>("auto");

/** The languages dictation offers, as the recognizer names them, each in itself. */
export const SPEECH_LANGUAGES = [
  { value: "en-US", name: "English (US)" },
  { value: "zh-CN", name: "简体中文（中国大陆）" },
  { value: "zh-TW", name: "繁體中文（台灣）" },
  { value: "ja-JP", name: "日本語" },
] as const;
export type SpeechLanguageChoice = "auto" | (typeof SPEECH_LANGUAGES)[number]["value"];

/** The global shortcut that files the text selected in any app in the inbox (`keymap`'s form, "ctrl+alt+c"); `null`, off (the default). */
export const captureShortcut = signal<string | null>(null);

/** The settings' recorder waits for the capture shortcut's new keys: the shortcut is given back meanwhile, so they reach it. */
export const recordingCapture = signal(false);

/** AI apps may move notes to the Trash and rewrite whole notes (`trash_note`, `replace_note`). Off until the user turns it on. */
export const aiTrashAndRewrite = signal(false);

/** The time a reminder written with a date alone ("明天") is due, `HH:mm`. */
export const defaultTime = signal("09:00");

const isLanguage = (v: string | null): v is LanguageChoice => v === "system" || LANGUAGES.some((l) => l.value === v);
const isAppearance = (v: string | null): v is Appearance => v === "system" || v === "light" || v === "dark";
const isTime = (v: string | null): v is string => v !== null && /^([01]\d|2[0-3]):[0-5]\d$/.test(v);
const isSpeechLanguage = (v: string | null): v is SpeechLanguageChoice => v === "auto" || SPEECH_LANGUAGES.some((l) => l.value === v);
const flag = (v: string | null, fallback: boolean) => (v === null ? fallback : v === "1");

/** Reads the stored settings and applies them, before the app shows anything. */
export async function loadSettings() {
  const [lang, look, palette, darkPalette, notify, island, time, hold, speech, effects, capture, menuBar] = await Promise.all([
    Storage.getItem(KEYS.language),
    Storage.getItem(KEYS.appearance),
    Storage.getItem(KEYS.theme),
    Storage.getItem(KEYS.darkTheme),
    Storage.getItem(KEYS.notifications),
    Storage.getItem(KEYS.island),
    Storage.getItem(KEYS.defaultTime),
    Storage.getItem(KEYS.holdToTalk),
    Storage.getItem(KEYS.speechLanguage),
    Storage.getItem(KEYS.soundEffects),
    Storage.getItem(KEYS.captureShortcut),
    Storage.getItem(KEYS.menuBarIcon),
  ]);
  batch(() => {
    if (isLanguage(lang)) language.set(lang);
    if (isAppearance(look)) appearance.set(look);
    themes.light.set(themeFromStored(palette));
    themes.dark.set(themeFromStored(darkPalette ?? palette));
    notificationsOn.set(flag(notify, true));
    islandOn.set(flag(island, true));
    if (isTime(time)) defaultTime.set(time);
    holdToTalk.set(flag(hold, true));
    if (isSpeechLanguage(speech)) speechLanguage.set(speech);
    soundEffectsOn.set(flag(effects, true));
    captureShortcut.set(capture || null);
    menuBarIconOn.set(flag(menuBar, true));
    aiTrashAndRewrite.set(AiAccess.allowsTrashAndRewrite());
  });
  applyLanguage(untracked(language));
  applyAppearance(untracked(appearance), { animate: false });
  applyTheme(currentThemes(), { animate: false });
  // A retired theme is stored as its successor from now on. A name Jot does not know (a later version's theme)
  // shows as the default but stays stored, so that version still finds it.
  const kept = (stored: string) => (Object.prototype.hasOwnProperty.call(RETIRED, stored) ? RETIRED[stored] : stored);
  if (palette !== null && kept(palette) !== palette) void Storage.setItem(KEYS.theme, kept(palette));
  // The dark theme is always stored, apart from the light one, so a change of the light one never moves it: an
  // earlier version's one theme carries over to both appearances, and with none stored it is the default.
  const dark = darkPalette ?? palette ?? "default";
  if (darkPalette === null || kept(dark) !== dark) void Storage.setItem(KEYS.darkTheme, kept(dark));
}

const currentThemes = () => ({ light: untracked(themes.light), dark: untracked(themes.dark) });

function applyLanguage(choice: LanguageChoice) {
  setLocale(choice === "system" ? null : choice);
}

/** Shows Jot in `choice` from now on (the menus and the open windows at once). */
export function setLanguage(choice: LanguageChoice) {
  language.set(choice);
  applyLanguage(choice);
  void Storage.setItem(KEYS.language, choice);
  // `jot-mcp` names a rewritten note's previous version in the language shown.
  if (untracked(aiTrashAndRewrite)) {
    try {
      AiAccess.set(true, untracked(shownLanguage));
    } catch {
      // Kept as it was: the name is in the language before, nothing more.
    }
  }
}

/** Lets AI apps move notes to the Trash and rewrite them, or stops them; `jot-mcp` follows at its next call. Throws when it cannot be saved (the switch stays as it was). */
export function setAiTrashAndRewrite(on: boolean) {
  AiAccess.set(on, untracked(shownLanguage));
  aiTrashAndRewrite.set(on);
}

export function setAppearance(value: Appearance) {
  appearance.set(value);
  applyAppearance(value);
  void Storage.setItem(KEYS.appearance, value);
}

/** Shows theme `value` in appearance `mode` from now on; the other appearance keeps its own. */
export function setThemeName(mode: Mode, value: ThemeName) {
  themes[mode].set(value);
  applyTheme(currentThemes());
  void Storage.setItem(mode === "light" ? KEYS.theme : KEYS.darkTheme, value);
}

export function setNotifications(on: boolean) {
  notificationsOn.set(on);
  void Storage.setItem(KEYS.notifications, on ? "1" : "0");
}

export function setIsland(on: boolean) {
  islandOn.set(on);
  void Storage.setItem(KEYS.island, on ? "1" : "0");
}

export function setMenuBarIcon(on: boolean) {
  menuBarIconOn.set(on);
  void Storage.setItem(KEYS.menuBarIcon, on ? "1" : "0");
}

export function setDefaultTime(value: string) {
  if (!isTime(value)) return;
  defaultTime.set(value);
  void Storage.setItem(KEYS.defaultTime, value);
}

export function setHoldToTalk(on: boolean) {
  holdToTalk.set(on);
  void Storage.setItem(KEYS.holdToTalk, on ? "1" : "0");
}

export function setSoundEffects(on: boolean) {
  soundEffectsOn.set(on);
  void Storage.setItem(KEYS.soundEffects, on ? "1" : "0");
}

/** Sets the capture shortcut (`null` turns it off); App.tsx registers it at once. */
export function setCaptureShortcut(value: string | null) {
  captureShortcut.set(value);
  if (value) void Storage.setItem(KEYS.captureShortcut, value);
  else void Storage.removeItem(KEYS.captureShortcut);
}

export function setSpeechLanguage(value: SpeechLanguageChoice) {
  speechLanguage.set(value);
  void Storage.setItem(KEYS.speechLanguage, value);
}

/** What the time phrases are read with: the language shown (the words it knows, its labels) and the default time of a date alone. */
export const whenOptions = () => ({ locale: untracked(shownLanguage), defaultTime: untracked(defaultTime) });
