/**
 * The modding guide, made from the repository when the site is built: the
 * pages of `docs/port/` that are for people who make mods, an index of the
 * names in them, and the example mods of `mods/`. Nothing is written twice,
 * so a push that changes a page changes the site.
 */
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { resolve } from "node:path";
import type { Plugin } from "vite";
import { anchors, sections, slug } from "./src/sections";

const REPO = resolve(__dirname, "..");
const DOCS = resolve(REPO, "docs/port");
const MODS = resolve(REPO, "mods");

/** A page by its file's name, what it is called here, and what one does with it. */
type Entry = [file: string, name: string, says: string];

const GROUPS: { name: string; pages: Entry[] }[] = [
  {
    name: "Begin",
    pages: [
      ["mods", "Mods", "A first mod, its manifest, and every hook, action and question a script has."],
      ["toolset", "The toolset", "A window on the running world: fly through it, point at a thing, take its name."],
      ["mods-together", "Mods together", "Need another mod, call its rules, send it word."],
      ["cheats", "Cheats", "The largest mod there is, and how it is put together."],
    ],
  },
  {
    name: "How things look",
    pages: [
      ["models", "Models", "Characters, foes and weapons from Blender, hats, armour that shows, a body for each class."],
      ["moves", "Movements", "Animations made in Blender, or another person's in their place."],
      ["textures", "Textures", "Pictures in place of the game's, and sharper ones."],
      ["icons", "Icons", "Small pictures for mails, items, rows and the mod itself."],
      ["air", "Fog and light", "The sky, the fog and the light of a place."],
    ],
  },
  {
    name: "The world",
    pages: [
      ["areas", "Areas", "What three keywords lead to."],
      ["spots", "Spots and things", "Signs, buildings, trees: things that stand, are walked on and are examined."],
      ["people", "People", "Someone to meet, with a look, lines and a way to go."],
      ["walkers", "Walkers", "Players going about a town by ways of yours."],
      ["foes", "Foes", "Foes of your own, and the game's made stronger or weaker."],
      ["encounters", "Encounters", "What portals bring, chests, and what waits at a statue."],
      ["ranches", "Ranches", "A Grunty to raise in a town that had none."],
      ["town-maps", "Town maps", "The map of a town, drawn by you."],
      ["lia-fail", "Lia Fail", "A whole town made by a mod, from its ground to its shops."],
      ["eye", "The flying eye", "Look at a place from anywhere, with what is solid laid over it."],
    ],
  },
  {
    name: "Play",
    pages: [
      ["blows", "Blows", "Who does how much harm, and how fast they swing."],
      ["classes", "Classes", "Make Kite a Heavy Blade while the game runs, and himself again."],
      ["healing", "Healing", "What spells and items give back."],
      ["orders", "Orders", "Tell the party what to do."],
      ["carrying", "Carrying", "How much of what goes in a bag."],
      ["counters", "Shops and trades", "Goods, prices and trades, and the pages behind the game's counters."],
    ],
  },
  {
    name: "On the screen",
    pages: [
      ["screen", "The display", "Texts, boxes and pictures, and the game's own display moved or hidden."],
      ["menus", "Menus", "Rows, lists and questions of your own."],
      ["buttons", "Buttons", "Keys in place of the pad's buttons, wherever they are shown."],
      ["text", "Words", "The game in another language, or in other words."],
    ],
  },
  {
    name: "Sound",
    pages: [
      ["music", "Music a mod plays", "Recordings for a place, its battles, or a moment."],
      ["sounds", "Music and voices replaced", "Recordings in place of the game's."],
      ["voices", "Voices for silent lines", "A voice for lines that never had one."],
    ],
  },
  {
    name: "Numbers and files",
    pages: [
      ["tables", "Tables", "Weapons, items, foes, keywords: every number and list the game is made of."],
      ["files", "Files of the disc", "Any scene file in a version of yours, as a patch."],
    ],
  },
];

/** A page as it is read here: without what only the port's own authors need. */
function page(file: string): { title: string; text: string; port: boolean } {
  const raw = readFileSync(resolve(DOCS, `${file}.md`), "utf8").replace(/\r/g, "");
  const title = /^title:\s*(.*)$/m.exec(raw)?.[1] ?? file;
  const body = raw.replace(/^---\n[\s\S]*?\n---\n/, "").replace(/^\s*# .*\n+/, "");
  const all = sections(body);
  const kept = all.filter((s) => s.title !== "For the port");
  return { title, text: kept.map((s) => s.text).join("\n").trim(), port: kept.length < all.length };
}

/** Something to be found: a name of the scripts', or a heading. */
type Found = [name: string, page: string, anchor: string, says: string];

/** Cells of a table's row, without what marks them up. */
function plain(cell: string): string {
  return cell
    .replace(/ \(\[[\w-]+\.md\]\([^)]*\)\)/g, "")
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
    .replace(/[`*]/g, "")
    .replace(/\s+/g, " ")
    .trim();
}

function shortened(text: string): string {
  return text.length > 96 ? text.slice(0, 96).replace(/\s\S*$/, "") + " ..." : text;
}

/** What `text`, the page `file`, has to be found: its headings, and each name its tables explain. */
function found(file: string, text: string): Found[] {
  const out: Found[] = [];
  for (const s of anchors(text)) {
    if (s.title) out.push([s.title, file, s.anchor, ""]);
    // Which column says what the name is for: the last, but for the hooks'.
    let from = -2;
    for (const line of s.text.split("\n")) {
      if (/^\|.*\| *`e` *\|$/.test(line)) from = 2;
      if (!/^\| *`/.test(line)) continue;
      const cells = line.split(/(?<!\\)\|/).map((c) => c.trim());
      const says = shortened(plain(cells.at(from) ?? ""));
      for (const [, name] of cells[1].matchAll(/`([a-z][a-z_]{2,})(?=[`({])/g)) out.push([name, file, s.anchor, says]);
    }
  }
  return out;
}

/** What a mod brings, by the files and folders in it. */
const BRINGS: [string, string][] = [
  ["models", "models"],
  ["moves", "movements"],
  ["textures", "pictures"],
  ["sounds", "sounds"],
  ["text", "words"],
  ["tables", "tables"],
  ["disc", "a patch"],
];

function example(folder: string) {
  const at = resolve(MODS, folder);
  const manifest = readFileSync(resolve(at, "mod.toml"), "utf8");
  const said = (key: string) => new RegExp(`^${key} = "(.*)"`, "m").exec(manifest)?.[1].replace(/\\"/g, '"') ?? "";
  const files = readdirSync(at, { recursive: true }).map(String);
  const has = [
    ...(files.some((f) => f.endsWith(".lua")) ? ["Lua"] : []),
    ...(files.some((f) => f.endsWith(".rhai")) ? ["Rhai"] : []),
    ...BRINGS.filter(([dir]) => files.includes(dir)).map(([, what]) => what),
  ];
  return { folder, name: said("name"), about: said("about"), has };
}

const ID = "virtual:guide";

export function guide(): Plugin {
  const groups = GROUPS.map((g) => ({ ...g, pages: g.pages.filter(([f]) => existsSync(resolve(DOCS, `${f}.md`))) }));
  const files = groups.flatMap((g) => g.pages.map(([file]) => file));
  return {
    name: "guide",
    resolveId: (id) => (id === ID || id.startsWith(`${ID}/`) ? "\0" + id : undefined),
    buildStart() {
      const known = new Map(files.map((f) => [f, new Set(anchors(page(f).text).map((s) => s.anchor))]));
      for (const f of files) {
        this.addWatchFile(resolve(DOCS, `${f}.md`));
        for (const [, to, anchor] of page(f).text.matchAll(/\]\(([\w-]*)(?:\.md)?#([^)]+)\)/g)) {
          const there = known.get(to || f);
          if (there && !there.has(slug(anchor))) this.warn(`${f}.md: nothing is at ${to || f}.md#${anchor}`);
        }
      }
      for (const [f] of GROUPS.flatMap((g) => g.pages)) if (!files.includes(f)) this.warn(`docs/port/${f}.md is not there`);
    },
    load(id) {
      if (id === `\0${ID}`) {
        const of = ([file, name, says]: Entry) => ({ file, name, says, title: page(file).title, port: page(file).port });
        const data = groups.map((g) => ({ name: g.name, pages: g.pages.map(of) }));
        const examples = readdirSync(MODS)
          .filter((f) => statSync(resolve(MODS, f)).isDirectory())
          .sort()
          .map(example);
        const read = files.map((f) => `${JSON.stringify(f)}: () => import("${ID}/${f}")`).join(",");
        return `export const groups = ${JSON.stringify(data)};
export const examples = ${JSON.stringify(examples)};
export const pages = {${read}};
export const names = () => import("${ID}/names");`;
      }
      if (id === `\0${ID}/names`) {
        return `export default ${JSON.stringify(files.flatMap((f) => found(f, page(f).text)))};`;
      }
      if (id.startsWith(`\0${ID}/`)) {
        return `export default ${JSON.stringify(page(id.slice(ID.length + 2)).text)};`;
      }
    },
  };
}
