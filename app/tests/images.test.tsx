// Images in a note, headless: ⌘V with an image on the clipboard saves it in
// the notes folder's `attachments` folder and links it at the caret; ⌘V with
// text is the editor's paste; an image file dropped on the note is saved and
// linked too. Each image shows under its line, in a block of the editor's
// (several on a line stack in order), as large as its size allows; a press on
// one goes to its line; in the text, off the caret, a link is a chip of its
// name. A locked note takes no image and says so.
import { expect, open, test } from "nsh/test";
import { Notes } from "jot/native";
import { STAND_INS, pastWelcome } from "./native";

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

/** The start of a PNG `width` by `height` pixels (its header alone): the store reads its size, as it does a real one's. */
function png(width: number, height: number): string {
  const be = (n: number) => [(n >>> 24) & 255, (n >>> 16) & 255, (n >>> 8) & 255, n & 255];
  const bytes = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, 0x49, 0x48, 0x44, 0x52, ...be(width), ...be(height), 8, 6, 0, 0, 0, 0, 0, 0, 0];
  return `data:image/png;base64,${btoa(String.fromCharCode(...bytes))}`;
}

/** A note whose images are saved by the store first: `body` with each `{name}` the link to the image `images[name]`. */
function withImages(title: string, body: string, images: Record<string, string>) {
  return (n: Notes) => {
    let text = body;
    for (const [name, data] of Object.entries(images)) text = text.split(`{${name}}`).join(n.saveImage(title, data));
    n.write(title, text);
  };
}

/** Where `selector` is, and how large: it must show. */
const box = (app: Awaited<ReturnType<typeof openNote>>["app"], selector: string) => {
  const layout = app.layout(selector);
  expect(layout).toBeTruthy();
  return layout!;
};

const folder = () => `/tmp/jot-images-${Date.now()}-${Math.floor(Math.random() * 1e6)}`;

/** Opens Jot on a fresh folder holding the note `title`, opens the note and puts the caret at its end. */
async function openNote(title: string, body: string, options: { nsh?: ReturnType<typeof clipboard>; text?: string; setUp?: (notes: Notes) => void } = {}) {
  const dir = folder();
  const notes = new Notes(dir);
  notes.create(title, body);
  options.setUp?.(notes);
  const app = await pastWelcome(open("../App.tsx", {
    platform: "macos",
    width: 1200,
    height: 800,
    reducedMotion: true,
    locale: "en-US",
    clipboard: options.text ?? null,
    storage: { "jot.dir": dir },
    modules: { "jot/native": { ...STAND_INS }, ...(options.nsh ? { nsh: options.nsh } : {}) },
  }));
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

test("⌘V with an image saves it in attachments and links it at the caret; it shows under its line", async () => {
  const { app, notes } = await openNote("Trip", "Beach day\n", { nsh: clipboard({ image: PIXEL }) });
  await app.keyboard.press("mod+v");
  await app.wait(1000);
  const body = notes.read("Trip")?.body ?? "";
  expect(body).toMatch(new RegExp(`^Beach day\\n${LINK("Trip").source}$`));
  const link = body.split("\n")[1].slice(4, -1);
  expect(notes.image(link)).toEqual({ src: PIXEL, width: 1, height: 1 });
  // The picture under its line, named after its file.
  const name = decodeURIComponent(link.slice("attachments/".length));
  await app.waitFor(`id:paper-picture:${name}`);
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
  const body = notes.read("Dropped")?.body ?? "";
  expect(body).toMatch(new RegExp(`^Look:\\n${LINK("Dropped").source}$`));
  await app.waitFor(`id:paper-picture:${decodeURIComponent(body.split("\n")[1].slice("![](attachments/".length, -1))}`);
});

test("an image shows under its line, as large as its size allows, between the lines around it", async () => {
  const { app } = await openNote("Sizes", "", {
    setUp: withImages("Sizes", "top\n![Wide]({wide})\nmiddle\n![Tall]({tall})\n![Small]({small})\nbottom", {
      wide: png(1800, 600),
      tall: png(300, 1200),
      small: png(40, 20),
    }),
  });
  await app.keyboard.press("mod+up");
  await app.waitFor("id:paper-picture:Wide");
  // No wider than the text (459 points), no taller than 320, its shape kept; a small one as it is.
  const wide = box(app, "id:paper-picture:Wide");
  expect([wide.width, wide.height]).toEqual([459, 153]);
  const tall = box(app, "id:paper-picture:Tall");
  expect([tall.width, tall.height]).toEqual([80, 320]);
  const small = box(app, "id:paper-picture:Small");
  expect([small.width, small.height]).toEqual([40, 20]);
  // Under its own line, above the next: the text moves down to make room.
  const top = box(app, "text:top");
  const middle = box(app, "text:middle");
  expect(wide.y).toBeGreaterThan(top.y + top.height - 1);
  expect(middle.y).toBeGreaterThan(wide.y + wide.height);
  expect(tall.y).toBeGreaterThan(middle.y + middle.height - 1);
  expect(small.y).toBeGreaterThan(tall.y + tall.height);
});

test("several images on one line stack under it in their order", async () => {
  const { app } = await openNote("Stack", "", {
    setUp: withImages("Stack", "![One]({one}) and ![Two]({two})\nafter", { one: png(200, 100), two: png(100, 50) }),
  });
  await app.waitFor("id:paper-picture:One");
  const one = box(app, "id:paper-picture:One");
  const two = box(app, "id:paper-picture:Two");
  const after = box(app, "text:after");
  expect(two.y).toBeGreaterThan(one.y + one.height);
  expect(after.y).toBeGreaterThan(two.y + two.height);
  // Each in a block of its own: the gap above and below it between them (the paper's inset, 8 points each).
  expect(two.y - (one.y + one.height)).toBe(16);
});

test("a press on a picture puts the caret at the end of its line, where its Markdown shows", async () => {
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
  // The caret is at the end of that line: Return makes a line under it.
  await app.keyboard.press("enter");
  await app.wait(700);
  expect(notes.read("Pictures")?.body).toBe(`intro\n${line}\n\nend`);
});

test("an image not in the folder shows as a box of its name; a remote one, or one in code, is not fetched, nor drawn", async () => {
  const { app, notes } = await openNote("Missing", "![Gone](attachments/gone.png)\n![Web](https://example.com/a.png)\n`![Code](attachments/code.png)`\nend");
  await app.waitFor("id:paper-picture:Gone");
  expect(box(app, "id:paper-picture:Gone").height).toBe(40);
  expect(app.shows("id:paper-picture:Web")).toBe(false);
  expect(app.shows("id:paper-picture:Code")).toBe(false);
  // Once the note links an image the folder has, it shows in its place.
  const link = notes.saveImage("Missing", png(200, 100));
  notes.write("Missing", `![Gone](${link})\n![Web](https://example.com/a.png)\nend`);
  await app.wait(1500);
  expect(box(app, "id:paper-picture:Gone").height).toBe(100);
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
