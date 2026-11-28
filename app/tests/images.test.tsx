// Images in a note, headless: ⌘V with an image on the clipboard saves it in
// the notes folder's `attachments` folder and links it at the caret; ⌘V with
// text is the editor's paste; an image file dropped on the note is saved and
// linked too. The note's images show as pictures under its text, a press on
// one going to its line; in the text, off the caret, a link is a chip of its
// name. A locked note takes no image and says so.
import { expect, open, test } from "nsh/test";
import { Notes } from "jot/native";
import { STAND_INS } from "./native";

/** A PNG of one pixel, as `Clipboard.readImage` gives an image. */
const PIXEL = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

/** The clipboard as `Clipboard` reads it: an image, files copied in Finder, or neither. */
function clipboard(holds: { image?: string; files?: string[] }) {
  return {
    "Clipboard.hasImage": async () => !!holds.image || !!holds.files?.length,
    "Clipboard.readImage": async () => (holds.image ? { url: holds.image, size: { width: 1, height: 1 } } : null),
    "Clipboard.readFiles": async () => holds.files ?? [],
  };
}

const folder = () => `/tmp/jot-images-${Date.now()}-${Math.floor(Math.random() * 1e6)}`;

/** Opens Jot on a fresh folder holding the note `title`, opens the note and puts the caret at its end. */
async function openNote(title: string, body: string, options: { nsh?: ReturnType<typeof clipboard>; text?: string; setUp?: (notes: Notes) => void } = {}) {
  const dir = folder();
  const notes = new Notes(dir);
  notes.create(title, body);
  options.setUp?.(notes);
  const app = await open("../App.tsx", {
    platform: "macos",
    width: 1200,
    height: 800,
    reducedMotion: true,
    locale: "en-US",
    clipboard: options.text ?? null,
    storage: { "jot.dir": dir },
    modules: { "jot/native": { ...STAND_INS }, ...(options.nsh ? { nsh: options.nsh } : {}) },
  });
  await app.waitFor("id:search");
  await app.type("id:search", title);
  await app.submit("id:search");
  await app.waitFor("id:paper");
  await app.wait(500);
  await app.keyboard.press("mod+down");
  return { app, notes, dir };
}

/** The link the store made for an image of `title`: `attachments/<title> <date>.png`, spaces as `%20`. */
const LINK = (title: string) => new RegExp(`!\\[\\]\\(attachments/${title}%20\\d{4}-\\d\\d-\\d\\d%20\\d\\d\\.\\d\\d\\.\\d\\d\\.png\\)`);

test("⌘V with an image saves it in attachments and links it at the caret; it shows under the text", async () => {
  const { app, notes } = await openNote("Trip", "Beach day\n", { nsh: clipboard({ image: PIXEL }) });
  await app.keyboard.press("mod+v");
  await app.wait(1000);
  const body = notes.read("Trip")?.body ?? "";
  expect(body).toMatch(new RegExp(`^Beach day\\n${LINK("Trip").source}$`));
  const link = body.split("\n")[1].slice(4, -1);
  expect(notes.image(link)).toBe(PIXEL);
  // The picture under the text, named after its file.
  await app.waitFor("id:paper-pictures");
  const name = decodeURIComponent(link.slice("attachments/".length));
  expect(app.shows(`id:paper-picture:${name}`)).toBe(true);
  // Off its line, the link is a chip of the file's name; on it, the Markdown.
  expect(app.texts()).toContain(`![](${link})`);
  await app.keyboard.press("up");
  await app.wait(300);
  expect(app.texts()).not.toContain(`![](${link})`);
  expect(app.texts()).toContain(name);
});

test("⌘V with text on the clipboard is the editor's own paste", async () => {
  const { app, notes } = await openNote("Paste", "a", { text: "pasted words", nsh: clipboard({}) });
  await app.keyboard.press("mod+v");
  await app.wait(1000);
  expect(notes.read("Paste")?.body).toBe("apasted words");
  expect(app.shows("id:paper-pictures")).toBe(false);
});

test("⌘V with image files copied in Finder saves copies of them; other files are pasted as the editor does", async () => {
  const dir = folder();
  const source = new Notes(dir);
  source.create("x", "");
  const link = source.saveImage("x", PIXEL);
  const file = `file://${dir}/${link}`;
  const { app, notes } = await openNote("Copied", "", { nsh: clipboard({ files: [file] }) });
  await app.keyboard.press("mod+v");
  await app.wait(1000);
  expect(notes.read("Copied")?.body).toMatch(new RegExp(`^${LINK("Copied").source}$`));
});

test("an image file dropped on the note is saved and linked at the caret; another file is left alone", async () => {
  const dir = folder();
  const source = new Notes(dir);
  source.create("x", "");
  const file = `file://${dir}/${source.saveImage("x", PIXEL)}`;
  const { app, notes } = await openNote("Dropped", "Look:\n");
  await app.dropFiles("id:paper", [`file://${dir}/x.md`]);
  await app.wait(500);
  expect(notes.read("Dropped")?.body).toBe("Look:\n");
  await app.dropFiles("id:paper", [file]);
  await app.wait(1000);
  expect(notes.read("Dropped")?.body).toMatch(new RegExp(`^Look:\\n${LINK("Dropped").source}$`));
  await app.waitFor("id:paper-pictures");
});

test("a press on a picture puts the caret on its line, where its Markdown shows", async () => {
  const { app, notes } = await openNote("Pictures", "intro\n![Sea](attachments/sea.png)\nend", {
    setUp: (n) => {
      const link = n.saveImage("Pictures", PIXEL);
      n.write("Pictures", `intro\n![Sea](${link})\nend`);
    },
  });
  const body = notes.read("Pictures")?.body ?? "";
  const line = body.split("\n")[1];
  await app.waitFor("id:paper-picture:Sea");
  // A long line wraps: its rows read together.
  const screen = () => app.texts().join("");
  expect(app.texts()).toContain("Sea");
  expect(screen()).not.toContain(line);
  await app.press("id:paper-picture:Sea");
  await app.wait(300);
  expect(screen()).toContain(line);
});

test("an image not in the folder shows as a box of its name; a remote one is not fetched, nor drawn", async () => {
  const { app } = await openNote("Missing", "![Gone](attachments/gone.png)\n![Web](https://example.com/a.png)\n");
  await app.waitFor("id:paper-picture:Gone");
  expect(app.shows("id:paper-picture:Web")).toBe(false);
});

test("a locked note takes no image: nothing is saved, and the note's foot says to unlock it", async () => {
  const dir = folder();
  const source = new Notes(dir);
  source.create("x", "");
  const file = `file://${dir}/${source.saveImage("x", PIXEL)}`;
  const { app, notes } = await openNote("Passport", "E123", {
    nsh: clipboard({ image: PIXEL }),
    setUp: (n) => n.lock("Passport"),
  });
  await app.dropFiles("id:paper", [file]);
  await app.wait(500);
  expect(notes.read("Passport")?.body).toBe("E123");
  expect(app.texts()).toContain("“Passport” is locked. Unlock it to add images");
  // ⌘V finds no image to add either.
  await app.keyboard.press("mod+v");
  await app.wait(500);
  expect(notes.read("Passport")?.body).toBe("E123");
  notes.unlock("Passport");
});
