import { LoomElement, component, styles, css, reactive, inject, on, watch, mount, interval, app } from "@toyz/loom";
import { LoomRouter, RouteChanged } from "@toyz/loom/router";
import { t } from "../tokens";
import {
  REPO,
  DOCS,
  WALLPAPERS,
  chosen,
  wallpaper,
  theme,
  shownTheme,
  readMail,
  seenNews,
  STANDING_MAIL,
  sfxEnabled,
  reducedMotion,
  isReducedMotion,
} from "../data";
import { Releases } from "../releases";
import { Cairns } from "../cairns";
import { playTone } from "../sound";
import { groups } from "virtual:guide";
import { APP_LIST, APPS, appForPath, type AppId } from "./apps";
import "../parts/gate";
import "../parts/icon3d";

/**
 * IMOQ ALTIMIT OS shell for imoq.dev:
 * - Lands directly on The World (`/` and `/world`) so Download, Launcher & 4 Volumes are ready immediately
 * - Stationary 6-icon 3D rotating track on the left; the sliding diamond cursor stays locked on the active app
 *   (hovering an icon gently perks up its 3D sculpture without hijacking the cursor, screen, or background)
 * - Dark slate surfaces matching piney-launcher (#0b1421 / #101b2b) with crisp IMOQ amber & cyan accents
 */

const fmt = new Intl.NumberFormat("en");

const desktopStyles = css`
  :host {
    position: fixed;
    inset: 0;
    display: grid;
    grid-template-rows: 2.35rem minmax(0, 1fr);
    font-family: ${t.font};
    color: ${t.ink};
    overflow: hidden;
    user-select: none;
  }
  a { color: inherit; }

  /* Solid dark-slate ALTIMIT telemetry bar with subtle amber rule */
  .topbar {
    position: relative;
    z-index: 4;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0 1.1rem;
    background: #09101c;
    border-bottom: 1px solid #263852;
  }
  .brand {
    display: inline-flex;
    align-items: center;
    gap: 0.55rem;
    min-width: 0;
    cursor: pointer;
    background: none;
    border: 0;
    padding: 0.15rem 0;
    color: inherit;
    font: inherit;
    text-align: left;
  }
  .brand:focus-visible { outline: 2px solid ${t.focus}; outline-offset: 2px; }
  .brand-mark { width: 1.3rem; height: 1.3rem; flex-shrink: 0; }
  .brand-text {
    display: flex;
    align-items: baseline;
    gap: 0.5rem;
    min-width: 0;
    white-space: nowrap;
  }
  .os-tag {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.88rem;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    color: #e8a848;
  }
  .site-name { font-weight: 600; font-size: 0.85rem; color: #eef4fa; }
  .site-sub { font-size: 0.74rem; color: #93a4ba; letter-spacing: 0.02em; }

  .telemetry {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex-shrink: 0;
  }
  .top-link {
    display: inline-flex;
    align-items: center;
    height: 1.48rem;
    padding: 0 0.45rem;
    font-size: 0.75rem;
    color: #9bb0c8;
    text-decoration: none;
  }
  .top-link:hover { color: #eef4fa; text-decoration: underline; }
  .pill {
    display: inline-flex;
    align-items: center;
    height: 1.48rem;
    padding: 0 0.52rem;
    font-size: 0.75rem;
    font-variant-numeric: tabular-nums;
    text-decoration: none;
    background: #132136;
    border: 1px solid #2b4466;
    color: #9fd3ff;
  }
  .pill:hover { background: #1a2e4a; border-color: #5a7fa8; }
  .pill:focus-visible { outline: 2px solid ${t.focus}; outline-offset: 1px; }
  .clock {
    font-size: 0.78rem;
    font-variant-numeric: tabular-nums;
    color: #e6edf5;
    padding: 0 0.3rem;
    letter-spacing: 0.04em;
  }
  .icon-btn {
    all: unset;
    box-sizing: border-box;
    display: grid;
    place-items: center;
    width: 1.68rem;
    height: 1.48rem;
    background: #132136;
    border: 1px solid #2b4466;
    color: #dce7f3;
    cursor: pointer;
  }
  .icon-btn:hover { background: #1a2e4a; border-color: #e8a848; color: #fff; }
  .icon-btn[aria-pressed="true"] { border-color: #e8a848; color: #ffe07a; background: #26221a; }
  .icon-btn:focus-visible { outline: 2px solid ${t.focus}; outline-offset: 1px; }
  .icon-btn svg { width: 0.88rem; height: 0.88rem; fill: none; stroke: currentColor; stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round; }

  /* Main desktop shell */
  .shell {
    position: relative;
    display: grid;
    grid-template-columns: 14rem minmax(0, 1fr);
    min-height: 0;
    overflow: hidden;
  }

  /* Left Vertical 3D Icon Coordinate Track */
  .nav-wrap {
    position: relative;
    z-index: 3;
    display: flex;
    align-items: center;
    padding-left: 1.25rem;
    overflow: hidden;
  }

  .track {
    position: relative;
    width: 100%;
    display: flex;
    flex-direction: column;
    --row-h: clamp(58px, calc((100dvh - 5rem) / 7), 72px);
  }

  .track::before {
    content: "";
    position: absolute;
    left: 0.3rem;
    top: 1.1rem;
    bottom: 1.1rem;
    width: 1px;
    background: linear-gradient(to bottom, transparent, rgba(242, 193, 120, 0.38) 12%, rgba(242, 193, 120, 0.38) 88%, transparent);
    pointer-events: none;
  }

  /* Single smooth cursor locked strictly to the ACTIVE route (never hijacked on hover) */
  .cursor-bar {
    position: absolute;
    left: 0;
    top: 0;
    width: calc(100% + 1rem);
    height: var(--row-h);
    pointer-events: none;
    transform: translateY(calc(var(--idx, 0) * var(--row-h)));
    transition: transform 220ms cubic-bezier(0.22, 1, 0.36, 1);
  }
  :host([reduced]) .cursor-bar { transition: none; }
  .cursor-bar::before {
    content: "";
    position: absolute;
    left: 0.3rem;
    right: 0;
    top: 50%;
    height: 2.7rem;
    transform: translateY(-50%);
    background: linear-gradient(90deg, rgba(232, 168, 72, 0.22) 0%, rgba(232, 168, 72, 0.08) 55%, transparent 100%);
    border-top: 1px solid rgba(244, 195, 108, 0.45);
    border-bottom: 1px solid rgba(244, 195, 108, 0.2);
    mask-image: linear-gradient(90deg, #000 0%, #000 62%, transparent 100%);
    -webkit-mask-image: linear-gradient(90deg, #000 0%, #000 62%, transparent 100%);
  }
  .cursor-bar::after {
    content: "";
    position: absolute;
    left: 0;
    top: 50%;
    width: 10px;
    height: 10px;
    transform: translateY(-50%) rotate(45deg);
    background: #f4c36c;
    box-shadow: 0 0 10px rgba(244, 195, 108, 0.65);
  }

  .station {
    all: unset;
    box-sizing: border-box;
    position: relative;
    z-index: 1;
    height: var(--row-h);
    display: grid;
    grid-template-columns: 3.85rem minmax(0, 1fr);
    align-items: center;
    gap: 0.45rem;
    padding-left: 1rem;
    padding-right: 0.5rem;
    cursor: pointer;
  }
  .station:focus-visible { outline: none; }
  .station:focus-visible .st-label {
    text-decoration: underline;
    text-decoration-color: ${t.focus};
    text-underline-offset: 4px;
    text-decoration-thickness: 2px;
  }

  .st-icon {
    position: relative;
    display: grid;
    place-items: center;
    width: 3.65rem;
    height: 3.65rem;
    --icon-size: 56px;
    opacity: 0.78;
    transition: opacity 160ms ease-out;
  }
  .station:hover .st-icon,
  .station.active .st-icon {
    opacity: 1;
  }

  .st-text {
    display: flex;
    flex-direction: column;
    gap: 0.08rem;
    min-width: 0;
  }
  .st-label {
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.96rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    line-height: 1;
    color: #c9d6e6;
    text-shadow: 0 1px 4px #040810;
    white-space: nowrap;
    transition: color 140ms;
  }
  .station:hover .st-label {
    color: #ffffff;
  }
  .station.active .st-label {
    color: #ffe094;
  }
  .st-note {
    font-size: 0.7rem;
    letter-spacing: 0.02em;
    color: #8fa3bc;
    text-shadow: 0 1px 3px #040810;
    white-space: nowrap;
    opacity: 0.72;
    transition: opacity 140ms, color 140ms;
  }
  .station:hover .st-note {
    opacity: 1;
    color: #d6e2f0;
  }
  .station.active .st-note {
    opacity: 1;
    color: #e6d6b8;
  }

  .new-tag {
    position: absolute;
    top: 0.1rem;
    right: -0.22rem;
    padding: 0.04rem 0.25rem;
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.56rem;
    letter-spacing: 0.08em;
    color: #0b1220;
    background: #ffe07a;
    border: 1px solid #0b1220;
  }
  @media (prefers-reduced-motion: no-preference) {
    :host(:not([reduced])) .new-tag {
      animation: newSpin 5.5s ease-in-out infinite;
    }
  }
  @keyframes newSpin {
    0%, 76% { transform: rotateY(0deg); }
    88% { transform: rotateY(360deg); }
    100% { transform: rotateY(720deg); }
  }

  /* Main App Stage */
  .stage {
    position: relative;
    z-index: 2;
    min-width: 0;
    min-height: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 1.25rem 2rem 1.35rem 0.75rem;
    box-sizing: border-box;
  }

  /* Chamfered Dark-Slate IMOQ ALTIMIT App Frame (matches piney-launcher/src/theme.rs) */
  .panel-wrap {
    width: min(63rem, 100%);
    height: min(37.5rem, 100%);
    max-height: 100%;
    display: flex;
    flex-direction: column;
    padding: 1px;
    background: var(--frame-edge, #344c6b);
    clip-path: polygon(16px 0, 100% 0, 100% 100%, 0 100%, 0 16px);
    box-shadow: 0 18px 44px rgba(0, 0, 0, 0.52);
    box-sizing: border-box;
    user-select: text;
    transition: opacity 180ms ease-out;
  }
  .panel-wrap[hidden] { display: none; }
  /* A guide is read for a while: as much of the desktop as there is. */
  .panel-wrap.reading { width: min(80rem, 100%); height: 100%; }

  .panel-inner {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: ${t.page};
    color: ${t.ink};
    clip-path: polygon(15px 0, 100% 0, 100% 100%, 0 100%, 0 15px);
    overflow: hidden;
  }

  .panel-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.5rem 0.9rem 0.5rem 1.25rem;
    background: var(--bar, #0b1421);
    border-bottom: 2px solid var(--accent, #e8a848);
    color: var(--bar-ink, #e6edf5);
    flex-shrink: 0;
  }
  .panel-title-group {
    display: flex;
    align-items: center;
    gap: 0.62rem;
    min-width: 0;
  }
  .panel-icon {
    width: 1.75rem;
    height: 1.75rem;
    flex-shrink: 0;
    display: grid;
    place-items: center;
    background: var(--btn-bg, #121f33);
    border: 1px solid var(--btn-border, #2b4363);
    clip-path: polygon(5px 0, 100% 0, 100% calc(100% - 5px), calc(100% - 5px) 100%, 0 100%, 0 5px);
  }
  .panel-icon .win-ico {
    width: 1.38rem;
    height: 1.38rem;
    display: block;
    overflow: visible;
  }

  /* Clean, calm geometric animations for window header icons */
  @media (prefers-reduced-motion: no-preference) {
    :host(:not([reduced])) .win-ico * {
      transform-box: fill-box;
      transform-origin: center;
    }
    :host(:not([reduced])) .ico-world .w-ring-a { animation: wiOrbitA 9s linear infinite; }
    :host(:not([reduced])) .ico-world .w-ring-b { animation: wiOrbitB 11s linear infinite; }
    :host(:not([reduced])) .ico-world .w-core { animation: wiPulse 3.6s ease-in-out infinite; }

    :host(:not([reduced])) .ico-mailer .m-body { animation: wiFloat 4.2s ease-in-out infinite; }
    :host(:not([reduced])) .ico-mailer .m-seal { animation: wiSeal 2.8s ease-in-out infinite; }

    :host(:not([reduced])) .ico-news .n-head { animation: wiPulse 3.2s ease-in-out infinite; }
    :host(:not([reduced])) .ico-news .n-l1 { animation: wiScan 3.4s ease-in-out 0s infinite; }
    :host(:not([reduced])) .ico-news .n-l2 { animation: wiScan 3.4s ease-in-out 0.35s infinite; }
    :host(:not([reduced])) .ico-news .n-l3 { animation: wiScan 3.4s ease-in-out 0.7s infinite; }
    :host(:not([reduced])) .ico-news .n-l4 { animation: wiScan 3.4s ease-in-out 1.05s infinite; }
    :host(:not([reduced])) .ico-news .n-l5 { animation: wiScan 3.4s ease-in-out 1.4s infinite; }

    :host(:not([reduced])) .ico-accessory .a-cube { animation: wiFloat 4.8s ease-in-out infinite; }
    :host(:not([reduced])) .ico-accessory .a-core { animation: wiPulse 3s ease-in-out infinite; }

    :host(:not([reduced])) .ico-verify .v-ring { animation: wiOrbitA 16s linear infinite; }
    :host(:not([reduced])) .ico-verify .v-left { animation: wiBarA 2.8s ease-in-out infinite; }
    :host(:not([reduced])) .ico-verify .v-right { animation: wiBarB 2.8s ease-in-out infinite; }
    :host(:not([reduced])) .ico-verify .v-core { animation: wiSeal 2.8s ease-in-out infinite; }

    :host(:not([reduced])) .ico-modding .p-part { animation: wiFloat 3.4s ease-in-out infinite; }
    :host(:not([reduced])) .ico-data .d-p1 { animation: wiStack 3.6s ease-in-out 0s infinite; }
    :host(:not([reduced])) .ico-data .d-p2 { animation: wiStack 3.6s ease-in-out 0.3s infinite; }
    :host(:not([reduced])) .ico-data .d-p3 { animation: wiStack 3.6s ease-in-out 0.6s infinite; }
    :host(:not([reduced])) .ico-data .d-p4 { animation: wiStack 3.6s ease-in-out 0.9s infinite; }
  }
  @keyframes wiOrbitA { to { transform: rotate(360deg); } }
  @keyframes wiOrbitB { to { transform: rotate(-360deg); } }
  @keyframes wiPulse {
    0%, 100% { transform: scale(1); opacity: 0.92; }
    50% { transform: scale(1.09); opacity: 1; }
  }
  @keyframes wiSeal {
    0%, 100% { transform: scale(0.95); opacity: 0.88; }
    50% { transform: scale(1.14); opacity: 1; }
  }
  @keyframes wiFloat {
    0%, 100% { transform: translateY(0); }
    50% { transform: translateY(-1.1px); }
  }
  @keyframes wiScan {
    0%, 100% { opacity: 0.48; }
    35% { opacity: 1; }
  }
  @keyframes wiBarA {
    0%, 100% { transform: scaleY(0.92); }
    50% { transform: scaleY(1.08); }
  }
  @keyframes wiBarB {
    0%, 100% { transform: scaleY(1.08); }
    50% { transform: scaleY(0.92); }
  }
  @keyframes wiStack {
    0%, 100% { transform: translateY(0); opacity: 0.84; }
    40% { transform: translateY(-1.2px); opacity: 1; }
  }
  .panel-title {
    margin: 0;
    font-family: ${t.display};
    font-weight: 900;
    font-size: 1.15rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    white-space: nowrap;
  }
  .panel-sub {
    font-size: 0.78rem;
    color: var(--bar-muted, #93a4ba);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .head-actions {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex-shrink: 0;
  }
  .head-btn {
    all: unset;
    box-sizing: border-box;
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    padding: 0.26rem 0.62rem;
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.78rem;
    letter-spacing: 0.07em;
    text-transform: uppercase;
    cursor: pointer;
    color: var(--bar-ink, #e6edf5);
    background: var(--btn-bg, #16253a);
    border: 1px solid var(--btn-border, #2b4363);
    text-decoration: none;
  }
  .head-btn:hover { background: var(--accent, #e8a848); color: #0a101a; border-color: var(--accent, #e8a848); }
  .head-btn:focus-visible { outline: 2px solid ${t.focus}; outline-offset: 1px; }

  .panel-body {
    flex: 1;
    min-height: 0;
    overflow: auto;
    container-type: inline-size;
    color-scheme: var(--scheme, dark);
    background: ${t.page};
    color: ${t.ink};
    scrollbar-width: thin;
    scrollbar-color: ${t.ruleStrong} ${t.column};
  }
  loom-outlet {
    display: block;
    height: 100%;
  }

  /* Optional wallpaper peek pill tucked cleanly in bottom-right corner */
  .peek-restore {
    all: unset;
    position: absolute;
    right: 1.75rem;
    bottom: 1.25rem;
    z-index: 3;
    cursor: pointer;
    padding: 0.45rem 0.9rem;
    font-family: ${t.display};
    font-weight: 900;
    font-size: 0.85rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    background: #0b1421;
    color: #ffe094;
    border: 1px solid #e8a848;
  }
  .peek-restore:hover { background: #e8a848; color: #0b1421; }
  .peek-restore[hidden] { display: none; }

  /* Light Theme tokens (when user chooses Light in Accessory or top bar) */
  :host([theme="light"]) .panel-wrap {
    --scheme: light;
    --frame-edge: #7b9bbf;
    --deep: #dfe8f3;
    --page: #f6f9fc;
    --column: #e9f0f7;
    --tile: #dce6f2;
    --hover: #cfdef0;
    --rule: #c2d1e2;
    --rule-strong: #7b95b2;
    --ink: #0f1f33;
    --text: #253950;
    --muted: #506780;
    --faint: #758ba3;
    --glass: #1558bd;
    --good: #168652;
    --cyan: #0e8fa3;
    --inf: #0e8fa3;
    --mut: #6f4dd4;
    --out: #b86c0e;
    --qua: #c43652;
    --action: #1c66d6;
    --action-hover: #2977ec;
    --bar: #e6eef7;
    --bar-ink: #0f1f33;
    --bar-muted: #4b627c;
    --btn-bg: #ffffff;
    --btn-border: #9cb5d0;
  }

  /* Mobile / narrow screens */
  @media (max-width: 860px) {
    .site-sub, .clock, .top-link { display: none; }
    .shell {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: minmax(0, 1fr) auto;
    }
    .stage {
      order: 1;
      padding: 0.65rem;
      align-items: stretch;
    }
    .nav-wrap {
      order: 2;
      padding: 0;
      background: #09101cf5;
      border-top: 1px solid #263852;
    }
    .track {
      flex-direction: row;
      justify-content: space-around;
      align-items: center;
      padding: 0.25rem 0.2rem calc(0.3rem + env(safe-area-inset-bottom, 0px));
    }
    .track::before, .cursor-bar { display: none; }
    .station {
      flex: 1 1 0;
      height: auto;
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 0.14rem;
      padding: 0.15rem 0.1rem;
      border-top: 2px solid transparent;
    }
    .station.active {
      border-top-color: #e8a848;
      background: rgba(232, 168, 72, 0.1);
    }
    .st-icon {
      width: 2.2rem;
      height: 2.2rem;
      --icon-size: 34px;
    }
    .st-text { align-items: center; }
    .st-label { font-size: clamp(0.53rem, 2.35vw, 0.64rem); letter-spacing: 0; }
    .st-note { display: none; }
    .new-tag { top: -0.1rem; right: -0.15rem; font-size: 0.5rem; padding: 0 0.2rem; }

    .panel-wrap { width: 100%; height: 100%; clip-path: none; }
    .panel-inner { clip-path: none; }
    .panel-head { padding: 0.48rem 0.7rem; }
    .panel-sub { display: none; }
  }
`;

@component("pa-desktop")
@styles(desktopStyles)
export class DesktopShell extends LoomElement {
  @inject(Releases) accessor releases!: Releases;
  @inject(Cairns) accessor cairns!: Cairns;
  @reactive accessor now = new Date();
  @reactive accessor activeApp: AppId = "world";
  @reactive accessor hovered: AppId | null = null;
  @reactive accessor peeking = false;
  @reactive accessor isLight = shownTheme() === "light";

  @watch(Releases, "list")
  onReleases() {}

  @watch(Cairns, "data")
  onCairns() {}

  @watch(readMail)
  onRead() {}

  @watch(seenNews)
  onSeenNews() {}

  @watch(sfxEnabled)
  onSfx() {}

  @watch(wallpaper)
  onWallpaper(w: string) {
    this.setAttribute("wall", w);
  }

  @watch(theme)
  onTheme() {
    const mode = shownTheme();
    this.isLight = mode === "light";
    this.setAttribute("theme", mode);
  }

  @watch(reducedMotion)
  onReduced() {
    this.toggleAttribute("reduced", isReducedMotion());
  }

  @on(matchMedia("(prefers-color-scheme: light)"), "change")
  onSystemTheme() {
    const mode = shownTheme();
    this.isLight = mode === "light";
    this.setAttribute("theme", mode);
  }

  @on(matchMedia("(prefers-reduced-motion: reduce)"), "change")
  onSystemMotion() {
    this.toggleAttribute("reduced", isReducedMotion());
  }

  @on(RouteChanged)
  onRoute(e: RouteChanged) {
    this.syncRoute(e.path);
  }

  @on(window, "pa-peek")
  onPeekRequest() {
    this.peeking = true;
    playTone("gate");
  }

  @on(window, "keydown")
  onKeyDown(e: KeyboardEvent) {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const tag = (e.composedPath()[0] as HTMLElement | undefined)?.tagName;
    if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;

    if (e.key === "Escape" && this.peeking) {
      e.preventDefault();
      this.peeking = false;
      playTone("confirm");
      return;
    }
    if (/^[1-7]$/.test(e.key)) {
      const pick = APP_LIST[Number(e.key) - 1];
      if (pick) {
        e.preventDefault();
        this.openApp(pick.id);
      }
    }
  }

  @mount
  boot() {
    this.setAttribute("wall", wallpaper.peek());
    const mode = shownTheme();
    this.isLight = mode === "light";
    this.setAttribute("theme", mode);
    this.toggleAttribute("reduced", isReducedMotion());
    this.syncRoute(location.pathname);
  }

  @interval(15_000)
  tick() {
    this.now = new Date();
  }

  private syncRoute(path: string) {
    const id = appForPath(path);
    this.activeApp = id;
    this.peeking = false;
    if (id !== "data") chosen.set(-1);
    const spec = APPS[id];
    document.title = id === "world" ? "piney apples — .hack//IMOQ engine rebuild" : `${spec.title} — piney apples`;
  }

  private openApp(id: AppId) {
    this.peeking = false;
    if (this.activeApp === id) return;
    playTone(id === "world" ? "gate" : "confirm");
    void app.get(LoomRouter).go(APPS[id].path);
  }

  private fresh(id: AppId): boolean {
    if (id === "mailer") {
      const seen = new Set(readMail.value);
      const ids = [...STANDING_MAIL, ...(this.releases.list.value ?? []).map((r) => r.tag_name)];
      return ids.some((m) => !seen.has(m));
    }
    if (id === "news") {
      const latestNum = this.cairns.data.value.latest[0]?.number ?? 0;
      return latestNum > 0 && seenNews.value < latestNum;
    }
    return false;
  }

  private shortMeta(id: AppId): string {
    switch (id) {
      case "world": return "4/4 volumes";
      case "mailer": {
        const seen = new Set(readMail.value);
        const ids = [...STANDING_MAIL, ...(this.releases.list.value ?? []).map((r) => r.tag_name)];
        const unread = ids.filter((m) => !seen.has(m)).length;
        return unread ? `${unread} unread` : `${ids.length} mails`;
      }
      case "news": return `${fmt.format(this.cairns.data.value.count)} entries`;
      case "accessory": return WALLPAPERS.find((w) => w.key === wallpaper.value)?.name ?? wallpaper.value;
      case "verification": return "1,200+ tests";
      case "data": return "I · II · III · IV";
      case "modding": return `${groups.reduce((n, g) => n + g.pages.length, 0)} pages`;
    }
  }

  update() {
    const active = APPS[this.activeApp];
    const latest = this.releases.latest;
    const time = this.now.toLocaleTimeString("en", { hour: "2-digit", minute: "2-digit" });
    const isLight = this.isLight;

    return (
      <>
        <header class="topbar">
          <button
            class="brand"
            aria-label="piney apples ALTIMIT OS"
            onClick={() => this.openApp("world")}
          >
            <img class="brand-mark" src="/favicon.svg" alt="" />
            <span class="brand-text">
              <span class="os-tag">ALTIMIT OS</span>
              <span class="site-name">piney apples</span>
              <span class="site-sub">// .hack IMOQ rebuild</span>
            </span>
          </button>

          <div class="telemetry">
            <a class="top-link" href={REPO} target="_blank" rel="noopener">GitHub</a>
            <a class="top-link" href={DOCS} target="_blank" rel="noopener">Docs</a>
            {latest ? (
              <a class="pill" href={latest.html_url} target="_blank" rel="noopener" title="Latest GitHub release">
                {latest.tag_name}
              </a>
            ) : null}
            <button
              class="icon-btn"
              aria-pressed={String(sfxEnabled.value)}
              aria-label={sfxEnabled.value ? "Mute UI tones" : "Enable ALTIMIT UI tones"}
              title={sfxEnabled.value ? "UI tones: On" : "UI tones: Muted"}
              onClick={() => {
                const next = !sfxEnabled.peek();
                sfxEnabled.set(next);
                if (next) playTone("confirm", true);
              }}
            >
              {sfxEnabled.value ? (
                <svg viewBox="0 0 16 16" aria-hidden="true">
                  <path d="M2.5 6h2.8L9 3v10L5.3 10H2.5z" />
                  <path d="M11.5 5.5a3.5 3.5 0 0 1 0 5M13.3 3.8a6 6 0 0 1 0 8.4" />
                </svg>
              ) : (
                <svg viewBox="0 0 16 16" aria-hidden="true">
                  <path d="M2.5 6h2.8L9 3v10L5.3 10H2.5z" />
                  <path d="M11.5 6l3 4M14.5 6l-3 4" />
                </svg>
              )}
            </button>
            <button
              class="icon-btn"
              aria-label={`Switch panes to ${isLight ? "dark" : "light"} theme`}
              title={isLight ? "Switch to dark panes" : "Switch to light panes"}
              onClick={() => {
                theme.set(isLight ? "dark" : "light");
                playTone("move");
              }}
            >
              {isLight ? (
                <svg viewBox="0 0 16 16" aria-hidden="true">
                  <circle cx={8} cy={8} r={3} />
                  <path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4" />
                </svg>
              ) : (
                <svg viewBox="0 0 16 16" aria-hidden="true">
                  <path d="M11.5 10.5A5 5 0 0 1 5.5 4.5a5 5 0 1 0 6 6Z" />
                </svg>
              )}
            </button>
            <span class="clock" aria-label="Local time">{time}</span>
          </div>
        </header>

        <div class="shell">
          <pa-gate wall={wallpaper.value}></pa-gate>

          {/* Left 3D Icon Coordinate Track — cursor locked to active route, calm hover */}
          <nav
            class="nav-wrap"
            aria-label="ALTIMIT OS applications"
            onMouseLeave={() => (this.hovered = null)}
          >
            <div class="track">
              <div
                class="cursor-bar"
                aria-hidden="true"
                style={`--idx: ${active.index}`}
              />
              {APP_LIST.map((a) => {
                const isActive = this.activeApp === a.id;
                const isHover = this.hovered === a.id;
                return (
                  <button
                    loom-key={a.id}
                    class={isActive ? "station active" : "station"}
                    aria-current={isActive ? "page" : undefined}
                    aria-label={a.label}
                    onMouseEnter={() => {
                      this.hovered = a.id;
                    }}
                    onClick={() => this.openApp(a.id)}
                  >
                    <span class="st-icon">
                      <pa-icon3d kind={a.id} active={isActive} focused={isHover}></pa-icon3d>
                      {this.fresh(a.id) ? <span class="new-tag" aria-hidden="true">NEW</span> : null}
                    </span>
                    <span class="st-text" aria-hidden="true">
                      <span class="st-label">{a.label}</span>
                      <span class="st-note">{this.shortMeta(a.id)}</span>
                    </span>
                  </button>
                );
              })}
            </div>
          </nav>

          <main class="stage">
            <section
              class={this.activeApp === "modding" ? "panel-wrap reading" : "panel-wrap"}
              hidden={this.peeking}
              style={`--accent: ${active.color}`}
              aria-label={active.title}
            >
              <div class="panel-inner">
                <header class="panel-head">
                  <div class="panel-title-group">
                    <span class="panel-icon" aria-hidden="true">{active.icon()}</span>
                    <h1 class="panel-title">{active.title}</h1>
                    <span class="panel-sub">{active.subtitle}</span>
                  </div>
                  <div class="head-actions">
                    <button
                      class="head-btn"
                      title="Hide panel to view desktop wallpaper"
                      onClick={() => {
                        this.peeking = true;
                        playTone("back");
                      }}
                    >
                      Desktop
                    </button>
                  </div>
                </header>
                <div class="panel-body">
                  <loom-outlet></loom-outlet>
                </div>
              </div>
            </section>

            <button
              class="peek-restore"
              hidden={!this.peeking}
              onClick={() => {
                this.peeking = false;
                playTone("confirm");
              }}
            >
              Show {active.title}
            </button>
          </main>
        </div>
      </>
    );
  }
}
