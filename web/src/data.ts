import { Reactive, LocalAdapter } from "@toyz/loom/store";

export const REPO = "https://github.com/Toyz/piney_apples";
export const RELEASES = `${REPO}/releases/latest`;
export const DOCS = "https://toyz.github.io/piney_apples/";
export const SITE = "https://imoq.dev";

export interface Volume {
  key: "inf" | "mut" | "out" | "qua";
  number: number;
  roman: string;
  name: string;
  disc: string;
  color: string;
  /** Where the port stands, matching the README's Status table. */
  status: string;
  carries?: string;
}

export const VOLUMES: Volume[] = [
  {
    key: "inf",
    number: 1,
    roman: "I",
    name: "Infection",
    disc: "SLUS_202.67",
    color: "#3cc8dc",
    status: "The whole story, its bosses, the ending, the staff roll and the save after it.",
  },
  {
    key: "mut",
    number: 2,
    roman: "II",
    name: "Mutation",
    disc: "SLUS_205.62",
    color: "#a88af5",
    status: "All 16 events, its bosses (Innis, Magus, Cubia), the ending and the post-game quest.",
    carries: "Infection",
  },
  {
    key: "out",
    number: 3,
    roman: "III",
    name: "Outbreak",
    disc: "SLUS_205.63",
    color: "#e8a848",
    status: "All 19 events, its bosses (Fidchell, Cubia, Gorre), the ending and the staff roll.",
    carries: "Mutation",
  },
  {
    key: "qua",
    number: 4,
    roman: "IV",
    name: "Quarantine",
    disc: "SLUS_205.64",
    color: "#e06478",
    status: "The whole story, its bosses (Macha, Tarvos, Cubia, Corbenik in all three forms), the ending and its own credits.",
    carries: "Outbreak",
  },
];

/** Active volume index (0..3) tinting the ALTIMIT background, or -1 for neutral. */
export const chosen = new Reactive<number>(-1);

/** Wallpapers available in Accessory, persisted in localStorage. */
export const WALLPAPERS = [
  { key: "network", name: "Root Servers", says: "3D constellation of Δ Mac Anu through Ω Lia Fail." },
  { key: "twilight", name: "ALTIMIT Amber", says: "3D twilight wave terrain & tilted Chaos-Gate astrolabe." },
  { key: "midnight", name: "Chaos Gate", says: "Twisting 3D hyperspace tunnel with streaking photon lanes." },
  { key: "signal", name: "Data Drain", says: "3D harmonic wave topography & tumbling phase icosahedron." },
] as const;
export type Wallpaper = (typeof WALLPAPERS)[number]["key"];
export const wallpaper = new Reactive<Wallpaper>("network", { key: "piney:wall:v4", storage: new LocalAdapter() });

/** Dark (matching piney-launcher) or Light panes; Auto follows OS. */
export const THEMES = [
  { key: "dark", name: "Dark" },
  { key: "light", name: "Light" },
  { key: "auto", name: "Auto" },
] as const;
export type Theme = (typeof THEMES)[number]["key"];
export const theme = new Reactive<Theme>("dark", { key: "piney:theme:v3", storage: new LocalAdapter() });

export function shownTheme(): "light" | "dark" {
  const pick = theme.peek();
  if (pick !== "auto") return pick;
  return matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark";
}

/** Optional scanline overlay and reduced-motion override in Accessory. */
export const scanlines = new Reactive<boolean>(true, { key: "piney:scanlines", storage: new LocalAdapter() });
export const reducedMotion = new Reactive<boolean>(false, { key: "piney:reduced-motion", storage: new LocalAdapter() });

export function isReducedMotion(): boolean {
  return reducedMotion.peek() || matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/** Synthesised UI chimes in Audio; off until toggled on by the visitor. */
export const sfxEnabled = new Reactive<boolean>(false, { key: "piney:sfx", storage: new LocalAdapter() });

/** Mails opened in Mailer, kept in this browser. */
export const readMail = new Reactive<string[]>([], { key: "piney:read", storage: new LocalAdapter() });
export const STANDING_MAIL = ["welcome", "start", "deck"];

/** Highest worklog entry number seen in News, so the NEW tag clears once viewed. */
export const seenNews = new Reactive<number>(0, { key: "piney:news-seen", storage: new LocalAdapter() });

export interface TourPage {
  name: string;
  image: string;
  alt: string;
  says: string;
}

/** Real launcher screenshots, matching its own navigation pages. */
export const TOUR: TourPage[] = [
  {
    name: "Library",
    image: "/images/tour-library.png",
    alt: "The Library: Infection and Mutation ready, Outbreak not built yet, Quarantine with no disc",
    says: "Drop your disc images on the window. Each one is verified by its own data and named; each part gets a Play button once built.",
  },
  {
    name: "Building",
    image: "/images/tour-building.png",
    alt: "The build running, its progress across the top of the Library",
    says: "One shared build holds all four parts, made from your discs in a few minutes each. After that the images can move or go.",
  },
  {
    name: "Rules",
    image: "/images/tour-rules.png",
    alt: "The Rules page: the bundled rules, each with a switch, all off",
    says: "Optional changes to play, such as dungeons that remember their opened chests. All off until you turn them on.",
  },
  {
    name: "Settings",
    image: "/images/tour-settings.png",
    alt: "Settings: sections listed down the column, each row a switch, a choice or a slider",
    says: "Display, sound, controls and saves, each configurable from a gamepad or keyboard as easily as a mouse.",
  },
  {
    name: "Logs and help",
    image: "/images/tour-help.png",
    alt: "Logs and help: Copy bug report, Report on GitHub, and the logs",
    says: "Copy bug report gathers what a report needs with your username stripped out; Report on GitHub opens the form pre-filled.",
  },
  {
    name: "Steam Deck",
    image: "/images/tour-deck-find-discs.png",
    alt: "Find discs in Game Mode: the .hack discs found on the Deck, each added with A",
    says: "In Game Mode it fills the screen and runs on the Deck's controls. Find discs scans beside the AppImage, Downloads, Games and SD cards.",
  },
];

export interface Feature {
  title: string;
  text: string;
}

export const FEATURES: Feature[] = [
  {
    title: "One program, one memory card",
    text: "All four volumes in one build, sharing one card, opening on the four-part selector Outbreak's disc carries but never uses.",
  },
  {
    title: "Save states, rewind, fast-forward",
    text: "Anywhere in the game, from keyboard or gamepad, on the Steam Deck too.",
  },
  {
    title: "Every run repeatable",
    text: "The same input gives the same game. Type pad_log and the run since power-on writes out, ready to replay frame for frame.",
  },
  {
    title: "A console into the game",
    text: "Items and gold, warps to any Root Town, anyone in the party, story flags, and a restart at any story event.",
  },
  {
    title: "In-launcher game database",
    text: "Look up items, Chaos Gate keywords, dungeon floors, enemies, Data Drains, Spring of Myst ladders and PC trades straight from your build.",
  },
  {
    title: "Mods, and rules to switch on",
    text: "Mods bring people, places, models, music and scripts in Lua or Rhai: the guide is in Modding. With all of it off it behaves like the PS2 game.",
  },
];

export const ENGINE_SPECS: [string, string][] = [
  ["Type", "Engine rebuild. Not an emulator, not a static recompilation — the engine is rewritten in Rust, subsystem by subsystem."],
  ["Language", "Rust, organised across 25 workspace crates"],
  ["Verification", "Over 1,200 tests and 85 parity harnesses running the game's own functions in an EE interpreter beside the native port"],
  ["Graphics", "The game's draw lists through a faithful GS model on wgpu (Vulkan, DirectX 12, or Metal)"],
  ["Sound", "Native ports of the IOP sequencer and synthesizer, with an SPU2 mixer at 48 kHz"],
  ["Movies", "Dedicated MPEG-2 decoder verified frame-exact against ffmpeg"],
  ["BIOS", "None needed. Zero PlayStation 2 firmware runs."],
  ["Game data", "None shipped. Built locally on your machine from your own North American discs."],
  ["Licence", "Dual-licensed MIT or Apache-2.0"],
];
