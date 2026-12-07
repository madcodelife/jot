// Jot's themes: each a palette with a light and a dark half (`themes.json`,
// over the base in `theme.json`, which is "default"). Besides the default (macOS
// system blue) and the high-contrast one, they take their colours from popular VS Code
// themes (GitHub, One Dark Pro and Atom One Light, Dracula and Alucard, Tokyo
// Night, Catppuccin, Gruvbox; all MIT), picked for a notes panel rather than
// an editor and held to WCAG AA. The appearance (light,
// dark or the system's) picks the half, and the user picks a theme for each
// (GitHub's light half in light, Dracula's dark half in dark): the pair is
// applied at run time with `setTheme`, the light theme's light half with the
// dark theme's dark half. A change crossfades: for a moment the surfaces carry a
// colour transition (`fade()`), so the new colours ease in instead of
// snapping, in one frame on the native side.
import { colorScheme, computed, setColorScheme, setTheme, signal, untracked } from "nsh";
import base from "./theme.json";
import palettes from "./themes.json";

/** A theme's name, as the settings store it. */
export type ThemeName = "default" | "github" | "one" | "dracula" | "tokyo" | "catppuccin" | "gruvbox" | "contrast";

/** The themes, in the order the settings show them. */
export const THEMES: readonly ThemeName[] = ["default", "github", "one", "dracula", "tokyo", "catppuccin", "gruvbox", "contrast"];

/** The themes earlier versions had, each with the one that took its place. */
export const RETIRED: Readonly<Record<string, ThemeName>> = { paper: "gruvbox", dusk: "dracula", coral: "catppuccin", moss: "default" };

/** The theme a stored name means: itself, a retired theme's successor, else the default. */
export function themeFromStored(stored: string | null): ThemeName {
  if (stored === null) return "default";
  if (THEMES.includes(stored as ThemeName)) return stored as ThemeName;
  return Object.prototype.hasOwnProperty.call(RETIRED, stored) ? RETIRED[stored] : "default";
}

/** Light, dark, or the system's. */
export type Appearance = "system" | "light" | "dark";

/** A half of a theme: the colours it shows in light or in dark. */
export type Mode = "light" | "dark";

/** The theme chosen for each appearance. */
export type ThemePair = Readonly<Record<Mode, ThemeName>>;

type Vars = Record<string, string>;
interface Palette {
  /** No glass: opaque surfaces (high contrast). */
  solid: boolean;
  /** The theme card's surface per appearance: the panel's colour, opaque. */
  swatch: { light: string; dark: string };
  light: Vars;
  dark: Vars;
}

const PALETTES = palettes as unknown as Record<ThemeName, Palette>;

/**
 * The selected row's words (on its light accent fill), and the colours each is by default. A palette names one only
 * where its default reads below WCAG AA on the fill (a deeper shade); else it is the palette's own default, never the
 * base's.
 */
const SELECTED: Readonly<Record<string, string>> = {
  "selected-ink": "accent-ink",
  "selected-muted": "glass-muted",
  "selected-agent": "agent-ink",
  "selected-late": "late",
};

/** A half of the theme: the base's tokens with the palette's over them, the selected row's words following the palette's. */
function half(baseVars: Vars, own: Vars): Vars {
  const vars = { ...baseVars, ...own };
  for (const [token, from] of Object.entries(SELECTED)) {
    if (own[token] === undefined && own[from] !== undefined) vars[token] = own[from];
  }
  return vars;
}

/** The theme as `setTheme` takes it: the base's tokens with the palette's over them. */
export function themeVars(name: ThemeName) {
  const p = PALETTES[name];
  return {
    cssVars: {
      theme: base.cssVars.theme,
      light: half(base.cssVars.light as Vars, p.light),
      dark: half(base.cssVars.dark as Vars, p.dark),
    },
  };
}

/** The theme as `setTheme` takes it for `pair`: the light theme's light half and the dark theme's dark half. */
export function pairVars(pair: ThemePair) {
  return {
    cssVars: {
      theme: base.cssVars.theme,
      light: themeVars(pair.light).cssVars.light,
      dark: themeVars(pair.dark).cssVars.dark,
    },
  };
}

/** `#rrggbb` of `fg` (`#rrggbb` or `#rrggbbaa`) drawn over the opaque `bg`. */
function over(fg: string, bg: string): string {
  const ch = (h: string, i: number) => Number.parseInt(h.slice(1 + i * 2, 3 + i * 2), 16);
  const alpha = fg.length === 9 ? ch(fg, 3) / 255 : 1;
  const mix = (i: number) => Math.round(ch(fg, i) * alpha + ch(bg, i) * (1 - alpha));
  return `#${[0, 1, 2].map((i) => mix(i).toString(16).padStart(2, "0")).join("")}`;
}

/**
 * A theme's colours for its card in the settings, in one half: the surface, the text, the paper and its to-do box,
 * the accent, and the palette its dots show, opaque on the surface (the text, the accent, an AI app, overdue, done, a
 * heading, the secondary text).
 */
export function swatch(name: ThemeName, dark: boolean) {
  const vars = themeVars(name).cssVars[dark ? "dark" : "light"];
  const surface = PALETTES[name].swatch[dark ? "dark" : "light"];
  const dots = [vars["glass-fg"], vars.primary, vars.agent, vars.late, vars.ok, vars.heading, vars["glass-muted"]];
  return {
    surface,
    ink: vars["glass-fg"],
    paper: vars.paper,
    box: vars["accent-ink"],
    accent: vars.primary,
    palette: dots.map((c) => over(c, surface)),
  };
}

/** The themes shown, one per appearance. */
export const activeThemes = signal<ThemePair>({ light: "default", dark: "default" });

/** The theme of the appearance shown (`colorScheme()`, which follows the appearance chosen or the system's). */
export const shownTheme = computed(() => activeThemes()[colorScheme()]);

/** The theme shown draws without glass: opaque surfaces and hard edges. */
export const solidTheme = computed(() => PALETTES[shownTheme()].solid);

/** Theme `name` tints the glass (its `glass-tint` is not clear). */
const tints = (name: ThemeName) => !/00$/i.test((PALETTES[name].light["glass-tint"] ?? "#00000000").slice(-2));

/**
 * Theme `name` draws its own surface (`glass-fill`) on the floating layer: always without native glass, and over it
 * for a solid theme or one that tints it. The tint alone comes out all but grey on Liquid Glass, so a coloured theme
 * without its fill changed nothing but the accent. Only the default theme lets the glass be its surface, under a
 * partly clear veil (`glass-veil`, `materialFill` in tokens.ts) that keeps it light (or dark) over any backdrop.
 */
export const drawsSurface = (name: ThemeName, nativeGlass: boolean) => !nativeGlass || PALETTES[name].solid || tints(name);

/** The theme shown tints the native glass. */
export const tintedGlass = computed(() => tints(shownTheme()));

/** A colour change is under way: surfaces ease into the new colours. */
const fading = signal(false);
let fadeTimer: ReturnType<typeof setTimeout> | undefined;

/** The classes a surface takes so a theme or appearance change crossfades on it; none the rest of the time (selection and hover stay instant). */
export const fade = () => (fading() ? "transition-colors duration-200" : "");

/** Runs `change` once the surfaces carry their transition, then takes the transition away. */
function crossfade(change: () => void) {
  fading.set(true);
  clearTimeout(fadeTimer);
  // The transition is mounted in this commit; the colours change in the next, so they animate.
  setTimeout(() => {
    change();
    fadeTimer = setTimeout(() => fading.set(false), 260);
  }, 0);
}

/** Shows the themes of `pair`, each in its appearance; `animate: false` at launch, before anything shows. */
export function applyTheme(pair: ThemePair, options: { animate?: boolean } = {}) {
  const apply = () => {
    activeThemes.set({ light: pair.light, dark: pair.dark });
    setTheme(pair.light === "default" && pair.dark === "default" ? null : pairVars(pair));
  };
  const now = untracked(activeThemes);
  if (options.animate === false || (now.light === pair.light && now.dark === pair.dark)) apply();
  else crossfade(apply);
}

/** Shows the app light, dark or as the system is. */
export function applyAppearance(appearance: Appearance, options: { animate?: boolean } = {}) {
  if (options.animate === false) setColorScheme(appearance);
  else crossfade(() => setColorScheme(appearance));
}
