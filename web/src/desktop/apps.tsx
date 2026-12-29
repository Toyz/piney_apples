/**
 * The six classic IMOQ ALTIMIT OS applications, mapped to piney apples, and one more:
 * 1. The World    -> Download, Launcher tour & Quick Start
 * 2. Mailer       -> Welcome, setup guides & GitHub releases
 * 3. News         -> The live cairns engineering worklog
 * 4. Accessory    -> Live 3D wallpaper studio, theme, scanlines & chimes
 * 5. Verification -> Parity harnesses, engine specs, cairns reference & open unknowns
 * 6. Data         -> The 4 playable volumes (Infection, Mutation, Outbreak, Quarantine)
 * 7. Modding      -> The guide for people who make mods, and the example mods
 *
 * Interactive 3D sidebar icons live in `parts/icon3d.tsx`.
 * `icon()` renders a crisp, subtly animated 2D geometric vector twin of each 3D sculpture
 * for every window's header bar (keyframes live in `desktop/desktop.tsx` and respect reduced-motion).
 */

export type AppId = "world" | "mailer" | "news" | "accessory" | "verification" | "data" | "modding";

export interface AppSpec {
  id: AppId;
  index: number;
  label: string;
  title: string;
  subtitle: string;
  summary: string;
  path: string;
  color: string;
  icon: () => Node;
}

/** Clean, subtly animated 2D geometric vector twins of each 3D sculpture in `parts/icon3d.tsx`. */
const worldIcon = () => (
  <svg class="win-ico ico-world" viewBox="0 0 28 28" aria-hidden="true">
    <g class="w-ring-a">
      <ellipse cx={14} cy={14} rx={11.2} ry={4.4} transform="rotate(-28 14 14)" fill="none" stroke="#3cc8dc" stroke-width="1.3" stroke-opacity="0.9" />
      <circle cx={23.2} cy={9.6} r={1.35} fill="#a88af5" />
    </g>
    <g class="w-ring-b">
      <ellipse cx={14} cy={14} rx={9.6} ry={3.7} transform="rotate(34 14 14)" fill="none" stroke="#e8a848" stroke-width="1.15" stroke-opacity="0.82" />
      <circle cx={5.1} cy={18.6} r={1.35} fill="#e06478" />
    </g>
    <g class="w-core">
      <polygon points="14,5.4 20,14 14,22.6 8,14" fill="#3cc8dc" fill-opacity="0.28" stroke="#dff6ff" stroke-width="1.3" stroke-linejoin="round" />
      <line x1={14} y1={5.4} x2={14} y2={22.6} stroke="#dff6ff" stroke-width="0.85" stroke-opacity="0.7" />
      <line x1={8} y1={14} x2={20} y2={14} stroke="#dff6ff" stroke-width="0.85" stroke-opacity="0.7" />
    </g>
  </svg>
);

const mailerIcon = () => (
  <svg class="win-ico ico-mailer" viewBox="0 0 28 28" aria-hidden="true">
    <g class="m-body">
      <polygon points="3.5,8.2 21.5,5.6 24.5,8.2 24.5,20.5 6.5,22.6 3.5,20.2" fill="#194370" fill-opacity="0.75" stroke="#9fe0ff" stroke-width="1.25" stroke-linejoin="round" />
      <polyline points="4.2,8.8 14.2,14.8 24,8.6" fill="none" stroke="#c8f2ff" stroke-width="1.3" stroke-linejoin="round" />
      <line x1={4.5} y1={19.6} x2={10.8} y2={14.8} stroke="#7fd4ff" stroke-width="0.95" stroke-opacity="0.65" />
      <line x1={23.6} y1={19.8} x2={17.5} y2={14.8} stroke="#7fd4ff" stroke-width="0.95" stroke-opacity="0.65" />
    </g>
    <polygon class="m-seal" points="14.2,11.6 17.2,14.6 14.2,17.6 11.2,14.6" fill="#3cc8dc" stroke="#e8fbff" stroke-width="1.1" />
  </svg>
);

const newsIcon = () => (
  <svg class="win-ico ico-news" viewBox="0 0 28 28" aria-hidden="true">
    <polygon points="6.5,4.2 19.5,3 22,5.4 22,23.2 9,24.8 6.5,22.5" fill="#113742" fill-opacity="0.88" stroke="#7cf0be" stroke-width="1.25" stroke-linejoin="round" />
    <rect class="n-head" x={8.8} y={6.6} width={5.2} height={4.4} fill="#3fb97a" stroke="#d6ffea" stroke-width="0.9" />
    <line class="n-l1" x1={15.6} y1={7.8} x2={19.6} y2={7.4} stroke="#9ef7cf" stroke-width="1.5" stroke-linecap="square" />
    <line class="n-l2" x1={15.6} y1={10.4} x2={19.6} y2={10} stroke="#9ef7cf" stroke-width="1.5" stroke-linecap="square" />
    <line class="n-l3" x1={9} y1={14.4} x2={19.6} y2={13.4} stroke="#7fd4ff" stroke-width="1.6" stroke-linecap="square" />
    <line class="n-l4" x1={9} y1={17.6} x2={18.2} y2={16.7} stroke="#7fd4ff" stroke-width="1.5" stroke-linecap="square" />
    <line class="n-l5" x1={9} y1={20.6} x2={15.6} y2={20} stroke="#7fd4ff" stroke-width="1.4" stroke-linecap="square" />
  </svg>
);

const accessoryIcon = () => (
  <svg class="win-ico ico-accessory" viewBox="0 0 28 28" aria-hidden="true">
    <g class="a-cube">
      <polygon points="14,3 23.5,8.4 23.5,19.6 14,25 4.5,19.6 4.5,8.4" fill="#3e2a14" fill-opacity="0.48" stroke="#f4c06c" stroke-width="1.25" stroke-linejoin="round" />
      <polyline points="4.5,8.4 14,13.8 23.5,8.4" fill="none" stroke="#f4c06c" stroke-width="0.9" stroke-opacity="0.6" />
      <line x1={14} y1={13.8} x2={14} y2={25} stroke="#f4c06c" stroke-width="0.9" stroke-opacity="0.6" />
    </g>
    <g class="a-core">
      <polygon points="14,7.6 19.2,14 14,20.4 8.8,14" fill="#e8a848" fill-opacity="0.92" stroke="#fff0cf" stroke-width="1.15" stroke-linejoin="round" />
      <line x1={14} y1={7.6} x2={14} y2={20.4} stroke="#fff0cf" stroke-width="0.8" stroke-opacity="0.7" />
    </g>
  </svg>
);

const verifyIcon = () => (
  <svg class="win-ico ico-verify" viewBox="0 0 28 28" aria-hidden="true">
    <polygon class="v-ring" points="14,2.8 23.8,8.4 23.8,19.6 14,25.2 4.2,19.6 4.2,8.4" fill="none" stroke="#3fb97a" stroke-width="1.2" stroke-opacity="0.85" stroke-linejoin="round" />
    <rect class="v-left" x={7.6} y={8.2} width={4.2} height={11.6} fill="#2d7cc8" fill-opacity="0.88" stroke="#c8ecff" stroke-width="1" />
    <rect class="v-right" x={16.2} y={8.2} width={4.2} height={11.6} fill="#2ca86c" fill-opacity="0.88" stroke="#c8ffe4" stroke-width="1" />
    <line x1={6.4} y1={14} x2={21.6} y2={14} stroke="#d6fff0" stroke-width="1" stroke-opacity="0.85" />
    <polygon class="v-core" points="14,10.2 17.8,14 14,17.8 10.2,14" fill="#3fb97a" stroke="#e6fff2" stroke-width="1.15" />
  </svg>
);

const dataIcon = () => (
  <svg class="win-ico ico-data" viewBox="0 0 28 28" aria-hidden="true">
    <polygon class="d-p4" points="14,18 23,21.2 14,24.4 5,21.2" fill="#e06478" fill-opacity="0.9" stroke="#eef7ff" stroke-width="0.95" stroke-linejoin="round" />
    <polygon class="d-p3" points="14,13.6 23,16.8 14,20 5,16.8" fill="#e8a848" fill-opacity="0.9" stroke="#eef7ff" stroke-width="0.95" stroke-linejoin="round" />
    <polygon class="d-p2" points="14,9.2 23,12.4 14,15.6 5,12.4" fill="#a88af5" fill-opacity="0.9" stroke="#eef7ff" stroke-width="0.95" stroke-linejoin="round" />
    <polygon class="d-p1" points="14,4.8 23,8 14,11.2 5,8" fill="#3cc8dc" fill-opacity="0.94" stroke="#eef7ff" stroke-width="0.95" stroke-linejoin="round" />
  </svg>
);

const moddingIcon = () => (
  <svg class="win-ico ico-modding" viewBox="0 0 28 28" aria-hidden="true">
    <polygon points="14,9.6 23,14.4 23,20.4 14,25.4 5,20.4 5,14.4" fill="#35265e" fill-opacity="0.85" stroke="#c9b6ff" stroke-width="1.2" stroke-linejoin="round" />
    <polyline points="5,14.4 14,19.4 23,14.4" fill="none" stroke="#c9b6ff" stroke-width="0.95" stroke-opacity="0.7" />
    <line x1={14} y1={19.4} x2={14} y2={25.4} stroke="#c9b6ff" stroke-width="0.95" stroke-opacity="0.7" />
    <polygon class="p-part" points="14,2.6 19.4,5.6 19.4,9.4 14,12.4 8.6,9.4 8.6,5.6" fill="#e8a848" fill-opacity="0.95" stroke="#fff0cf" stroke-width="1.1" stroke-linejoin="round" />
  </svg>
);

export const APP_LIST: AppSpec[] = [
  {
    id: "world",
    index: 0,
    label: "The World",
    title: "The World",
    subtitle: "download, launcher & quick start",
    summary: "Rust engine rebuild of .hack//IMOQ for Windows, Linux and Steam Deck, built locally from your own discs.",
    path: "/",
    color: "#e8a848",
    icon: worldIcon,
  },
  {
    id: "mailer",
    index: 1,
    label: "Mailer",
    title: "Mailer",
    subtitle: "welcome, guides & release dispatches",
    summary: "Standing guides on how piney apples works, Steam Deck setup, and every GitHub release note as it ships.",
    path: "/mailer",
    color: "#3cc8dc",
    icon: mailerIcon,
  },
  {
    id: "news",
    index: 2,
    label: "News",
    title: "News",
    subtitle: "engineering worklog & notes",
    summary: "Every subsystem documented as it was uncovered, verified against the PlayStation 2 engine and rewritten in Rust.",
    path: "/news",
    color: "#3fb97a",
    icon: newsIcon,
  },
  {
    id: "accessory",
    index: 3,
    label: "Accessory",
    title: "Accessory",
    subtitle: "wallpaper, theme & display tuning",
    summary: "Switch geometric wallpapers, dark or light panes, CRT scanlines, and reduced-motion preferences.",
    path: "/accessory",
    color: "#e8a848",
    icon: accessoryIcon,
  },
  {
    id: "verification",
    index: 4,
    label: "Verification",
    title: "Verification",
    subtitle: "parity harnesses, tests & engine spec",
    summary: "Over 1,200 tests and 85 EE interpreter parity harnesses checking the 25-crate Rust engine against the PS2 games.",
    path: "/verification",
    color: "#3fb97a",
    icon: verifyIcon,
  },
  {
    id: "data",
    index: 5,
    label: "Data",
    title: "Data",
    subtitle: "four playable volumes",
    summary: "Playable status, disc serials, save carry-over chain and build details for all four North American PS2 volumes.",
    path: "/data",
    color: "#e06478",
    icon: dataIcon,
  },
  {
    id: "modding",
    index: 6,
    label: "Modding",
    title: "Modding",
    subtitle: "the guide to making mods",
    summary: "Make mods for piney apples: scripts in Lua or Rhai, models and movements from Blender, places, people, foes, music and menus.",
    path: "/modding",
    color: "#a88af5",
    icon: moddingIcon,
  },
];

export const APPS = Object.fromEntries(APP_LIST.map((a) => [a.id, a])) as Record<AppId, AppSpec>;

/** Resolve a URL path (`/`, `/world`, `/news`, `/verification`, `/data/qua`) to an AppId. */
export function appForPath(path: string): AppId {
  const clean = path.split("?")[0].replace(/\/+$/, "") || "/";
  if (clean === "/" || clean === "/world") return "world";
  if (clean === "/audio") return "verification";
  if (clean === "/data" || clean.startsWith("/data/")) return "data";
  if (clean === "/modding" || clean.startsWith("/modding/")) return "modding";
  return APP_LIST.find((a) => a.path === clean)?.id ?? "world";
}
